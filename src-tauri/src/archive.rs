use crate::models::*;
use base64::{engine::general_purpose::STANDARD, Engine};
use mailparse::{MailHeaderMap, ParsedMail};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, OpenOptions},
    io::Write,
    path::Path,
};
pub fn digest(raw: &[u8]) -> String {
    format!("{:x}", Sha256::digest(raw))
}
pub fn atomic_write(path: &Path, data: &[u8]) -> Result<()> {
    let parent = path.parent().ok_or("无效路径")?;
    fs::create_dir_all(parent).map_err(err)?;
    let temp = parent.join(format!(".{}.tmp", uuid::Uuid::new_v4()));
    let write = || -> Result<()> {
        let mut f = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temp)
            .map_err(err)?;
        f.write_all(data).map_err(err)?;
        f.sync_all().map_err(err)?;
        drop(f);
        fs::rename(&temp, path).map_err(err)?;
        crate::durable_file::sync_directory(parent).map_err(err)?;
        Ok(())
    };
    let result = write();
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
}

#[cfg(test)]
mod publication_tests {
    #[test]
    fn publishing_and_replacing_unicode_files_preserves_complete_bytes() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("邮件.eml");
        for data in [
            b"first message".as_slice(),
            b"replacement message".as_slice(),
        ] {
            super::atomic_write(&file, data).unwrap();
            assert_eq!(std::fs::read(&file).unwrap(), data);
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }
}
pub fn store_raw(root: &Path, raw: &[u8]) -> Result<String> {
    let runtime = crate::archive_location::runtime(root);
    let _guard = runtime.gate.read().map_err(err)?;
    let actual = crate::archive_location::physical_root(root)?;
    let root = actual.as_path();
    let hash = digest(raw);
    let path = root.join("archive").join(format!("{hash}.eml"));
    if path.exists() {
        if digest(&fs::read(&path).map_err(err)?) != hash {
            return Err("已存档文件校验失败，请从备份恢复".into());
        }
    } else {
        atomic_write(&path, raw)?;
    }
    Ok(hash)
}
// A private staging file is discarded when a late/cancelled save cannot be
// published. The expensive write/hash precedes the SQLite writer; publication
// only renames the already fsynced bytes. Callers hold Store::archive_gate.
pub(crate) struct StagedRaw {
    hash: String,
    destination: std::path::PathBuf,
    temporary: Option<std::path::PathBuf>,
}
impl StagedRaw {
    pub fn hash(&self) -> &str {
        &self.hash
    }
    pub fn publish(&self) -> Result<()> {
        if let Some(temporary) = &self.temporary {
            if self.destination.exists() {
                return Err("原件已由其他任务保存，请重新核对后重试".into());
            }
            fs::rename(temporary, &self.destination).map_err(err)?;
            crate::durable_file::sync_directory(self.destination.parent().ok_or("无效存档路径")?)
                .map_err(err)?;
        }
        Ok(())
    }
}
impl Drop for StagedRaw {
    fn drop(&mut self) {
        if let Some(path) = &self.temporary {
            let _ = fs::remove_file(path);
        }
    }
}
pub(crate) fn stage_raw(root: &Path, raw: &[u8]) -> Result<StagedRaw> {
    let runtime = crate::archive_location::runtime(root);
    let _guard = runtime.gate.read().map_err(err)?;
    let actual = crate::archive_location::physical_root(root)?;
    let hash = digest(raw);
    let folder = actual.join("archive");
    let destination = folder.join(format!("{hash}.eml"));
    let temporary = if destination.exists() {
        if digest(&fs::read(&destination).map_err(err)?) != hash {
            return Err("已存档文件校验失败，请从备份恢复".into());
        }
        None
    } else {
        let path = folder.join(format!(".save-{}", uuid::Uuid::new_v4()));
        atomic_write(&path, raw)?;
        Some(path)
    };
    Ok(StagedRaw {
        hash,
        destination,
        temporary,
    })
}
enum LocalRead {
    Found(Vec<u8>),
    Missing,
    Failed(String),
    Unavailable(String),
}

fn read_local(root: &Path, hash: &str) -> LocalRead {
    let runtime = crate::archive_location::runtime(root);
    let _guard = match runtime.gate.read() {
        Ok(guard) => guard,
        Err(_) => return LocalRead::Failed("无法获取存档位置锁".into()),
    };
    let actual = match crate::archive_location::physical_root(root) {
        Ok(actual) => actual,
        Err(error) => return LocalRead::Unavailable(error),
    };
    let path = actual.join("archive").join(format!("{hash}.eml"));
    match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() => {}
        Ok(_) => return LocalRead::Failed("存档原件不是普通文件".into()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return LocalRead::Missing,
        Err(error) => return LocalRead::Failed(format!("存档原件无法读取：{error}")),
    }
    let raw = match fs::read(&path) {
        Ok(raw) => raw,
        Err(error) => return LocalRead::Failed(format!("存档原件无法读取：{error}")),
    };
    if digest(&raw) != hash {
        return LocalRead::Failed("存档内容校验失败".into());
    }
    LocalRead::Found(raw)
}

// The outbox checks availability. Reading or exporting an original still
// verifies its contents with read_raw.
pub(crate) fn original_available(
    root: &Path,
    db: &rusqlite::Connection,
    hash: &str,
    expected_size: Option<u64>,
) -> bool {
    if hash.len() != 64 || !hash.bytes().all(|x| x.is_ascii_hexdigit()) {
        return false;
    }
    let local = || {
        let runtime = crate::archive_location::runtime(root);
        let _guard = runtime.gate.read().ok()?;
        let actual = crate::archive_location::physical_root(root).ok()?;
        let path = actual.join("archive").join(format!("{hash}.eml"));
        match fs::symlink_metadata(&path) {
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            _ => Some(original_file_available(&path, expected_size)),
        }
    };
    local().unwrap_or_else(|| {
        crate::archive_tier::original_available(root, db, hash, expected_size)
            || local().unwrap_or(false)
    })
}

pub(crate) fn original_file_available(path: &Path, expected_size: Option<u64>) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| {
        metadata.is_file()
            && metadata.len() > 0
            && expected_size.is_none_or(|size| metadata.len() == size)
            && crate::eml_input::open(path).is_ok()
    })
}

pub fn read_raw(root: &Path, hash: &str) -> Result<Vec<u8>> {
    if hash.len() != 64 || !hash.bytes().all(|x| x.is_ascii_hexdigit()) {
        return Err("无效存档标识".into());
    }
    let (missing, unavailable) = match read_local(root, hash) {
        LocalRead::Found(raw) => return Ok(raw),
        LocalRead::Failed(error) => return Err(error),
        LocalRead::Missing => (true, String::new()),
        LocalRead::Unavailable(error) => (false, error),
    };
    let tier_error = match crate::archive_tier::read_raw(root, hash) {
        Ok(raw) => return Ok(raw),
        Err(error) => error,
    };
    // Retrieval may have published the local copy after the first lookup.
    match read_local(root, hash) {
        LocalRead::Found(raw) => return Ok(raw),
        LocalRead::Failed(error) => return Err(error),
        LocalRead::Missing | LocalRead::Unavailable(_) => {}
    }
    if !unavailable.is_empty() {
        if tier_error.contains("附加存档盘未连接") || tier_error.contains("标识不匹配")
        {
            return Err(format!("{unavailable}；附加存档：{tier_error}"));
        }
        return Err(unavailable);
    }
    if missing {
        return Err(tier_error);
    }
    Err(tier_error)
}
pub fn leaves<'a>(part: &'a ParsedMail<'a>, out: &mut Vec<&'a ParsedMail<'a>>) {
    if part.subparts.is_empty() {
        out.push(part)
    } else {
        for child in &part.subparts {
            leaves(child, out)
        }
    }
}
fn filename(p: &ParsedMail) -> Option<String> {
    p.get_content_disposition()
        .params
        .get("filename")
        .cloned()
        .or_else(|| p.ctype.params.get("name").cloned())
}
fn is_pgp_wrapper_part(p: &ParsedMail) -> bool {
    p.ctype
        .mimetype
        .eq_ignore_ascii_case("application/pgp-signature")
        || p.ctype
            .mimetype
            .eq_ignore_ascii_case("application/pgp-encrypted")
}
fn is_pgp_encrypted_envelope(parsed: &ParsedMail) -> bool {
    parsed
        .ctype
        .mimetype
        .eq_ignore_ascii_case("multipart/encrypted")
        && parsed
            .ctype
            .params
            .get("protocol")
            .is_some_and(|p| p.eq_ignore_ascii_case("application/pgp-encrypted"))
}
fn is_attachment(p: &ParsedMail) -> bool {
    if is_pgp_wrapper_part(p) {
        return false;
    }
    filename(p).is_some()
        || p.get_content_disposition().disposition == mailparse::DispositionType::Attachment
}
// Repair only well-defined Base64 variants; never discard arbitrary symbols
// from damaged attachments, since that could silently change their bytes.
pub fn decoded_bytes(p: &ParsedMail<'_>) -> Result<Vec<u8>> {
    p.get_body_raw().map_err(err).or_else(|original| {
        let mailparse::body::Body::Base64(body) = p.get_body_encoded() else {
            return Err(original);
        };
        let compact: Vec<u8> = body
            .get_raw()
            .iter()
            .copied()
            .filter(|b| !b.is_ascii_whitespace())
            .collect();
        let normalized: Vec<u8> = compact
            .iter()
            .map(|b| match b {
                b'-' => b'+',
                b'_' => b'/',
                other => *other,
            })
            .collect();
        let engine = base64::engine::general_purpose::GeneralPurpose::new(
            &base64::alphabet::STANDARD,
            base64::engine::general_purpose::GeneralPurposeConfig::new()
                .with_decode_padding_mode(base64::engine::DecodePaddingMode::Indifferent),
        );
        engine.decode(normalized).map_err(|_| original)
    })
}
fn decoded_text(p: &ParsedMail<'_>) -> Result<String> {
    if let Ok(text) = p.get_body() {
        return Ok(text);
    }
    let bytes = decoded_bytes(p)?;
    let encoding =
        encoding_rs::Encoding::for_label(p.ctype.charset.as_bytes()).unwrap_or(encoding_rs::UTF_8);
    Ok(encoding.decode(&bytes).0.into_owned())
}
// Some older servers send raw 8-bit header names using the body's charset.
// UTF-8 and RFC 2047 encoded words keep their normal mailparse decoding.
fn header(parsed: &ParsedMail, parts: &[&ParsedMail], name: &str) -> Option<String> {
    let h = parsed.headers.get_first_header(name)?;
    let raw = h.get_value_raw();
    if std::str::from_utf8(raw).is_ok() {
        return Some(h.get_value());
    }
    for part in std::iter::once(parsed).chain(parts.iter().copied()) {
        if is_attachment(part) {
            continue;
        }
        let Some(label) = part.ctype.params.get("charset") else {
            continue;
        };
        let Some(encoding) = encoding_rs::Encoding::for_label(label.as_bytes()) else {
            continue;
        };
        if let Some(decoded) = encoding.decode_without_bom_handling_and_without_replacement(raw) {
            let line = format!("{name}: {decoded}");
            if let Ok((decoded_header, _)) = mailparse::parse_header(line.as_bytes()) {
                return Some(decoded_header.get_value());
            }
        }
    }
    Some(h.get_value())
}
pub fn addresses(value: &str) -> Result<Vec<Address>> {
    let parsed = mailparse::addrparse(value).map_err(err)?;
    let mut out = Vec::new();
    let mut push = |item: &mailparse::SingleInfo| {
        out.push(Address {
            name: item.display_name.clone().unwrap_or_default(),
            email: item.addr.clone(),
        });
    };
    for item in parsed.iter() {
        match item {
            mailparse::MailAddr::Single(item) => push(item),
            mailparse::MailAddr::Group(group) => {
                for item in &group.addrs {
                    push(item);
                }
            }
        }
    }
    Ok(out)
}
// `Sender` names the mailbox that submitted the message. Only surface it when
// it differs from `From`; matching values are redundant and would claim a
// delegation that did not happen.
pub fn sender_on_behalf_of(from: &str, sender: &str) -> String {
    let sender = sender.trim();
    if sender.is_empty() || from.trim().is_empty() {
        return String::new();
    }
    let address = |value: &str| {
        addresses(value)
            .ok()
            .and_then(|list| list.into_iter().next())
            .map(|item| item.email)
    };
    let different = match (address(from), address(sender)) {
        (Some(from), Some(sender)) => !from.eq_ignore_ascii_case(&sender),
        _ => !from.trim().eq_ignore_ascii_case(sender),
    };
    if different {
        sender.into()
    } else {
        String::new()
    }
}
pub fn reply_addresses(
    raw: &[u8],
) -> Result<(Vec<Address>, Vec<Address>, Vec<Address>, Vec<Address>)> {
    let projection = crate::mail_formats::mime(raw)?;
    let parsed = mailparse::parse_mail(&projection).map_err(err)?;
    let mut parts = Vec::new();
    leaves(&parsed, &mut parts);
    let get =
        |name| addresses(&header(&parsed, &parts, name).unwrap_or_default()).unwrap_or_default();
    let mut reply = get("Reply-To");
    if reply.is_empty() {
        reply = get("From");
    }
    // Bcc stays separate from reply routing but remains visible when the
    // original headers contain it.
    Ok((reply, get("To"), get("Cc"), get("Bcc")))
}

// Use only bracketed, printable IDs; never turn malformed header text into
// an outgoing header or a subject-based conversation key.
pub fn message_ids(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    for segment in value.split('<').skip(1) {
        let Some((id, _)) = segment.split_once('>') else {
            continue;
        };
        if !id.is_empty()
            && id.len() <= 900
            && id.contains('@')
            && id
                .bytes()
                .all(|c| c.is_ascii_graphic() && c != b'<' && c != b'>')
        {
            let id = format!("<{id}>");
            if !out.contains(&id) {
                out.push(id);
            }
        }
    }
    out
}

fn html_text(html: &str) -> String {
    let doc = scraper::Html::parse_document(html);
    doc.root_element()
        .descendants()
        .filter_map(|node| {
            let text = node.value().as_text()?;
            if node.ancestors().any(|parent| {
                parent.value().as_element().is_some_and(|el| {
                    matches!(
                        el.name(),
                        "head" | "style" | "script" | "noscript" | "template"
                    )
                })
            }) {
                return None;
            }
            let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
            (!text.is_empty()).then_some(text)
        })
        .collect::<Vec<_>>()
        .join("\n")
}
pub fn parse(
    raw: &[u8],
    account: &Account,
    folder: &str,
) -> Result<(Mail, String, Vec<AttachmentInfo>)> {
    let projection = crate::mail_formats::mime(raw)?;
    let parsed = mailparse::parse_mail(&projection).map_err(err)?;
    let mut parts = Vec::new();
    leaves(&parsed, &mut parts);
    let mut text = String::new();
    let mut html = String::new();
    let mut attachments = Vec::new();
    let mut warnings = Vec::new();
    let pgp_encrypted_outer = is_pgp_encrypted_envelope(&parsed);
    for (i, p) in parts.iter().enumerate() {
        if !pgp_encrypted_outer && is_attachment(p) {
            let name = filename(p).unwrap_or_else(|| format!("附件-{}", i + 1));
            let (size, error) = match decoded_bytes(p) {
                Ok(bytes) => (bytes.len(), String::new()),
                Err(error) => {
                    warnings.push(format!("附件「{name}」无法解码：{error}"));
                    (0, format!("附件编码损坏，原始邮件已保留：{error}"))
                }
            };
            attachments.push(AttachmentInfo {
                index: i,
                name,
                size,
                mime: p.ctype.mimetype.clone(),
                error,
            });
        } else if matches!(p.ctype.mimetype.as_str(), "text/plain" | "text/html") {
            match decoded_text(p) {
                Ok(body) if p.ctype.mimetype == "text/html" => html.push_str(&body),
                Ok(body) => {
                    text.push_str(&body);
                    text.push('\n');
                }
                Err(error) => {
                    warnings.push(format!("{} 正文片段无法解码：{error}", p.ctype.mimetype))
                }
            }
        }
    }
    for p in &parts {
        if ["image/png", "image/jpeg", "image/gif", "image/webp"]
            .contains(&p.ctype.mimetype.as_str())
        {
            if let Some(cid) = p.headers.get_first_value("Content-ID") {
                let cid = cid.trim_matches(['<', '>']);
                if !cid.is_empty() {
                    match decoded_bytes(p) {
                        Ok(bytes) => {
                            html = html.replace(
                                &format!("cid:{cid}"),
                                &format!(
                                    "data:{};base64,{}",
                                    p.ctype.mimetype,
                                    STANDARD.encode(bytes)
                                ),
                            )
                        }
                        Err(error) => warnings.push(format!("内嵌图片无法解码：{error}")),
                    }
                }
            }
        }
    }
    if text.trim().is_empty() {
        // Parse HTML entities and ignore stylesheet/script text in search/replies.
        text = html_text(&html);
    }
    let now = chrono::Utc::now().to_rfc3339();
    let date = message_date(&parsed).unwrap_or_default();
    let sender = header(&parsed, &parts, "From").unwrap_or_default();
    let mail = Mail {
        parse_warnings: warnings,
        id: uuid::Uuid::new_v4().to_string(),
        account_id: account.id.clone(),
        account_email: account.email.clone(),
        sender_on_behalf_of: sender_on_behalf_of(
            &sender,
            &header(&parsed, &parts, "Sender").unwrap_or_default(),
        ),
        sender,
        recipients: header(&parsed, &parts, "To").unwrap_or_default(),
        cc: header(&parsed, &parts, "Cc").unwrap_or_default(),
        priority: priority_of(&parsed.headers),
        subject: header(&parsed, &parts, "Subject").unwrap_or_else(|| "（无主题）".into()),
        preview: text
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(140)
            .collect(),
        body: text.trim().to_string(),
        date,
        is_read: false,
        starred: false,
        tags: Vec::new(),
        remote_tags: Vec::new(),
        local_read_override: None,
        local_star_override: None,
        local_folder: "全部存档".into(),
        trashed: false,
        has_attachments: !attachments.is_empty(),
        attachment_metadata_known: account.save_locally
            || projection
                .windows(4)
                .position(|p| p == b"\r\n\r\n")
                .is_some_and(|p| p + 4 < raw.len()),
        header_metadata_known: true,
        hash: digest(raw),
        size: raw.len() as u64,
        saved_at: now,
        saved_locally: true,
        server_date: String::new(),
        source_folder: folder.into(),
        server_message_id: String::new(),
        message_id: message_ids(
            &parsed
                .headers
                .get_first_value("Message-ID")
                .unwrap_or_default(),
        )
        .into_iter()
        .next()
        .unwrap_or_default(),
        in_reply_to: message_ids(
            &parsed
                .headers
                .get_first_value("In-Reply-To")
                .unwrap_or_default(),
        ),
        references: message_ids(
            &parsed
                .headers
                .get_first_value("References")
                .unwrap_or_default(),
        ),
        conversation_id: String::new(),
        conversation_count: 0,
    };
    Ok((mail, html, attachments))
}
pub(crate) fn preview_attachment(raw: &[u8], index: usize) -> Result<(String, String, Vec<u8>)> {
    let projection = crate::mail_formats::mime(raw)?;
    let parsed = mailparse::parse_mail(&projection).map_err(err)?;
    let mut parts = Vec::new();
    leaves(&parsed, &mut parts);
    let part = parts
        .get(index)
        .filter(|part| is_attachment(part))
        .ok_or("附件不存在")?;
    let name = filename(part).unwrap_or_else(|| format!("附件-{}", index + 1));
    let bytes =
        decoded_bytes(part).map_err(|error| format!("附件编码损坏，原始邮件已保留：{error}"))?;
    Ok((name, part.ctype.mimetype.clone(), bytes))
}

pub fn attachment(raw: &[u8], index: usize) -> Result<Vec<u8>> {
    let projection = crate::mail_formats::mime(raw)?;
    let p = mailparse::parse_mail(&projection).map_err(err)?;
    let mut parts = Vec::new();
    leaves(&p, &mut parts);
    decoded_bytes(parts.get(index).ok_or("附件不存在")?)
        .map_err(|e| format!("附件编码损坏，无法导出有效文件：{e}"))
}

// Download time is never an email timestamp. Missing Date can use a delivery
// trace or IMAP INTERNALDATE, otherwise the UI explicitly shows unknown time.
pub fn parse_date(value: &str) -> Option<String> {
    let value = value.trim();
    if let Ok(date) = chrono::DateTime::parse_from_rfc3339(value) {
        return Some(date.to_rfc3339());
    }
    if let Ok(date) = chrono::DateTime::parse_from_rfc2822(value) {
        return Some(date.to_rfc3339());
    }
    // mailparse tolerates legacy date syntax, but also accepts incomplete junk
    // as an epoch date. Require an actual month and time before that fallback.
    if !value.contains(':')
        || !value
            .to_ascii_lowercase()
            .split_ascii_whitespace()
            .any(|w| {
                [
                    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov",
                    "dec",
                ]
                .contains(&w)
            })
    {
        return None;
    }
    mailparse::dateparse(value)
        .ok()
        .and_then(|s| chrono::DateTime::from_timestamp(s, 0))
        .map(|d| d.to_rfc3339())
}
fn message_date(mail: &ParsedMail<'_>) -> Option<String> {
    mail.headers
        .get_first_value("Date")
        .and_then(|s| parse_date(&s))
        .or_else(|| {
            mail.headers
                .get_all_values("Received")
                .iter()
                .filter_map(|value| {
                    value
                        .rsplit_once(';')
                        .and_then(|(_, date)| parse_date(date))
                })
                .next()
        })
}
/// Version of the derived mail record written by [`parse`]. Bump it when the
/// parser starts filling a new field so stored archives are updated once on
/// the next launch instead of silently keeping the old shape.
pub const PARSER_VERSION: i64 = 7;
/// Normalized importance of a message: `high`, `normal` or `low`. Mail clients
/// disagree on the header and values, so `X-Priority`, `Priority` and
/// `Importance` are all accepted and reduced to these three buckets.
pub fn priority_of(headers: &[mailparse::MailHeader<'_>]) -> String {
    for name in ["X-Priority", "Priority", "Importance"] {
        for value in headers.get_all_values(name) {
            if let Some(priority) = priority_value(&value) {
                return priority.into();
            }
        }
    }
    "normal".into()
}
fn priority_value(value: &str) -> Option<&'static str> {
    let lower = value.trim().to_ascii_lowercase();
    let token = lower
        .split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | ';' | ','))
        .find(|part| !part.is_empty())?;
    match token {
        "1" | "2" | "high" | "highest" | "urgent" => Some("high"),
        "4" | "5" | "low" | "lowest" | "non-urgent" => Some("low"),
        "3" | "normal" | "medium" => Some("normal"),
        _ => None,
    }
}
/// Read only the header block of an archived original. Used to backfill
/// fields for records written by an older parser without decoding bodies or
/// attachments again.
pub fn header_metadata(raw: &[u8]) -> Result<(String, String, String)> {
    let projection = crate::mail_formats::mime(raw)?;
    let (headers, _) = mailparse::parse_headers(&projection).map_err(err)?;
    Ok((
        headers.get_first_value("Cc").unwrap_or_default(),
        priority_of(&headers),
        sender_on_behalf_of(
            &headers.get_first_value("From").unwrap_or_default(),
            &headers.get_first_value("Sender").unwrap_or_default(),
        ),
    ))
}

/// Read attachment metadata from an archived original without decoding
/// message bodies or modifying the archive.
pub(crate) fn attachment_metadata(raw: &[u8]) -> Result<Vec<AttachmentInfo>> {
    let projection = crate::mail_formats::mime(raw)?;
    let parsed = mailparse::parse_mail(&projection).map_err(err)?;
    if is_pgp_encrypted_envelope(&parsed) {
        return Ok(Vec::new());
    }
    let mut parts = Vec::new();
    leaves(&parsed, &mut parts);
    let mut attachments = Vec::new();
    for (i, part) in parts.iter().enumerate() {
        if !is_attachment(part) {
            continue;
        }
        let name = filename(part).unwrap_or_else(|| format!("附件-{}", i + 1));
        let (size, error) = match decoded_bytes(part) {
            Ok(bytes) => (bytes.len(), String::new()),
            Err(error) => (0, format!("附件编码损坏，原始邮件已保留：{error}")),
        };
        attachments.push(AttachmentInfo {
            index: i,
            name,
            size,
            mime: part.ctype.mimetype.clone(),
            error,
        });
    }
    Ok(attachments)
}
