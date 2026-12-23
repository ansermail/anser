//! 邮件列表退订（RFC 2369 List-Unsubscribe / RFC 8058 List-Unsubscribe-Post）。
//! 只产生派生数据：按需解析不可变的存档 MIME 原件，绝不改写存档。
//! https 链接拒绝 userinfo（@ 出现在主机前）、非 https 方案与空白/控制字符；
//! mailto 仅用于草稿预填，绝不自动发信。

use serde::Serialize;

#[derive(Debug, Default, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnsubscribeInfo {
    pub https_url: Option<String>,
    pub mailto: Option<String>,
    pub one_click: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UnsubscribeOutcome {
    /// "unsubscribed" | "manual" | "mailto-only"
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub https_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mailto: Option<String>,
}

/// 从原始 MIME 提取退订头。解析失败或无相关头时返回空信息。
pub fn parse(raw: &[u8]) -> UnsubscribeInfo {
    use mailparse::MailHeaderMap;
    let mut info = UnsubscribeInfo::default();
    let Ok(parsed) = mailparse::parse_mail(raw) else {
        return info;
    };
    let list = parsed.headers.get_all_values("List-Unsubscribe").join(",");
    for entry in list.split(',') {
        let entry = entry
            .trim()
            .trim_start_matches('<')
            .trim_end_matches('>')
            .trim();
        if entry.is_empty() || entry.chars().any(|c| c.is_whitespace() || c.is_control()) {
            continue;
        }
        let lower = entry.to_ascii_lowercase();
        if lower.starts_with("https://") {
            if info.https_url.is_none() && valid_https(entry) {
                info.https_url = Some(entry.to_string());
            }
        } else if lower.starts_with("mailto:") && info.mailto.is_none() {
            // 只取地址部分（?subject= 等头字段不进草稿预填）。
            let address = entry["mailto:".len()..]
                .split('?')
                .next()
                .unwrap_or("")
                .trim();
            if !address.is_empty() && address.contains('@') {
                info.mailto = Some(address.to_string());
            }
        }
    }
    let post = parsed
        .headers
        .get_all_values("List-Unsubscribe-Post")
        .join(",");
    info.one_click = post
        .to_ascii_lowercase()
        .contains("list-unsubscribe=one-click");
    info
}

/// https 校验：scheme 必须 https、主机必须存在、拒绝 userinfo（@ 出现在主机前）。
/// 保留原始条目字符串（路径大小写与令牌逐字节不变），不用规范化后的 URL。
fn valid_https(entry: &str) -> bool {
    let Ok(url) = url::Url::parse(entry) else {
        return false;
    };
    url.scheme() == "https"
        && url.host_str().is_some_and(|host| !host.is_empty())
        && url.username().is_empty()
        && url.password().is_none()
}

/// 日志只允许出现主机名：退订 URL 可能携带令牌，绝不整条落日志。
pub fn host(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|parsed| parsed.host_str().map(str::to_owned))
        .unwrap_or_else(|| "unknown".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mime(headers: &str) -> Vec<u8> {
        format!(
            "From: list@example.com\r\nTo: reader@example.com\r\nSubject: Weekly digest\r\n\
             MIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n{headers}\r\nHello.\r\n"
        )
        .into_bytes()
    }

    #[test]
    fn parses_https_mailto_and_one_click() {
        let info = parse(&mime(
            "List-Unsubscribe: <https://list.example.com/unsub?t=token>, <mailto:leave@list.example.com>\r\n\
             List-Unsubscribe-Post: List-Unsubscribe=One-Click\r\n",
        ));
        assert_eq!(
            info.https_url.as_deref(),
            Some("https://list.example.com/unsub?t=token")
        );
        assert_eq!(info.mailto.as_deref(), Some("leave@list.example.com"));
        assert!(info.one_click);
    }

    #[test]
    fn parses_mailto_only_without_one_click() {
        let info = parse(&mime(
            "List-Unsubscribe: <mailto:leave@list.example.com>\r\n",
        ));
        assert_eq!(info.https_url, None);
        assert_eq!(info.mailto.as_deref(), Some("leave@list.example.com"));
        assert!(!info.one_click);
    }

    #[test]
    fn no_headers_yield_empty_info() {
        let info = parse(&mime(""));
        assert_eq!(info.https_url, None);
        assert_eq!(info.mailto, None);
        assert!(!info.one_click);
    }

    #[test]
    fn rejects_userinfo_non_https_and_whitespace_urls() {
        for entry in [
            "<https://user:pass@list.example.com/unsub>",
            "<https://user@list.example.com/unsub>",
            "<http://list.example.com/unsub>",
            "<ftp://list.example.com/unsub>",
            "<https://list.example.com/un sub>",
            "<https://list.example.com/un\rsub>",
            "<https://>",
        ] {
            let info = parse(&mime(&format!("List-Unsubscribe: {entry}\r\n")));
            assert_eq!(info.https_url, None, "entry {entry:?} must be rejected");
        }
    }

    #[test]
    fn multiple_entries_keep_first_https_and_first_mailto() {
        let info = parse(&mime(
            "List-Unsubscribe: <mailto:first@list.example.com>, <http://insecure.example.com/u>,\r\n \
             <https://first.example.com/u>, <mailto:second@list.example.com>, <https://second.example.com/u>\r\n",
        ));
        assert_eq!(
            info.https_url.as_deref(),
            Some("https://first.example.com/u")
        );
        assert_eq!(info.mailto.as_deref(), Some("first@list.example.com"));
    }

    #[test]
    fn one_click_marker_is_case_insensitive_and_needs_no_https() {
        let info = parse(&mime(
            "List-Unsubscribe: <mailto:leave@list.example.com>\r\n\
             List-Unsubscribe-Post: list-unsubscribe=one-click\r\n",
        ));
        assert!(info.one_click);
        assert_eq!(info.https_url, None);
    }

    #[test]
    fn unrelated_post_header_does_not_enable_one_click() {
        let info = parse(&mime(
            "List-Unsubscribe: <https://list.example.com/u>\r\n\
             List-Unsubscribe-Post: something-else\r\n",
        ));
        assert!(!info.one_click);
    }

    #[test]
    fn mailto_query_headers_are_stripped_for_draft_prefill() {
        let info = parse(&mime(
            "List-Unsubscribe: <mailto:leave@list.example.com?subject=unsubscribe>\r\n",
        ));
        assert_eq!(info.mailto.as_deref(), Some("leave@list.example.com"));
    }

    #[test]
    fn malformed_mime_yields_empty_info() {
        let info = parse(b"\xff\xfe not a mime message \x00");
        assert_eq!(info.https_url, None);
        assert_eq!(info.mailto, None);
    }

    #[test]
    fn host_extraction_never_returns_path_or_query() {
        assert_eq!(
            host("https://list.example.com/unsub?t=token"),
            "list.example.com"
        );
        assert_eq!(host("not a url"), "unknown");
    }
}
