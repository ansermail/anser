use super::{Result, BAD_PACKAGE};
use reqwest::Url;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const WEB_TAG_PERMISSIONS: [&str; 2] = ["web.session.request", "mail.tags.project"];

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct WebTagProvider {
    pub account_types: Vec<AccountType>,
    pub domains: Vec<String>,
    pub session_query_key: String,
    pub session_cookie_names: Vec<String>,
    pub requests: Vec<RequestRule>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct AccountType {
    pub provider: String,
    pub login_url: String,
    #[serde(default)]
    pub email_logins: BTreeMap<String, String>,
    #[serde(default)]
    pub login_presentation: Option<LoginPresentation>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LoginPresentation {
    #[serde(default)]
    pub reset: Vec<String>,
    #[serde(default)]
    pub hide: Vec<String>,
    #[serde(default)]
    pub layout: Vec<String>,
    pub card: String,
    #[serde(default)]
    pub hide_when_qr_open: Vec<String>,
    #[serde(default)]
    pub card_content: Option<String>,
    #[serde(default)]
    pub card_min_height: Option<u16>,
    #[serde(default)]
    pub qr: Option<LoginQrPresentation>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct LoginQrPresentation {
    pub trigger: String,
    pub panel: String,
    #[serde(default)]
    pub close: Option<String>,
    #[serde(default)]
    pub overlay: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct RequestRule {
    pub method: String,
    pub path: String,
    pub query: BTreeMap<String, String>,
}

impl WebTagProvider {
    pub fn validate(&self, permissions: &[String]) -> Result<()> {
        if permissions.len() != WEB_TAG_PERMISSIONS.len()
            || !WEB_TAG_PERMISSIONS
                .iter()
                .all(|key| permissions.iter().any(|p| p == key))
            || !(1..=8).contains(&self.account_types.len())
            || !(1..=8).contains(&self.domains.len())
            || !self.domains.iter().all(|domain| valid_domain(domain))
            || !(1..=8).contains(&self.session_cookie_names.len())
            || !self
                .session_cookie_names
                .iter()
                .all(|name| valid_token(name))
            || !valid_token(&self.session_query_key)
            || !(1..=16).contains(&self.requests.len())
        {
            return Err(BAD_PACKAGE.into());
        }
        let mut providers = HashSet::new();
        for account in &self.account_types {
            if !valid_token(&account.provider)
                || !providers.insert(&account.provider)
                || account.email_logins.len() > 16
                || !account
                    .email_logins
                    .keys()
                    .all(|domain| valid_domain(domain))
                || !std::iter::once(&account.login_url)
                    .chain(account.email_logins.values())
                    .all(|value| Url::parse(value).is_ok_and(|url| self.allows_url(&url)))
                || account
                    .login_presentation
                    .as_ref()
                    .is_some_and(|presentation| !presentation.valid())
            {
                return Err(BAD_PACKAGE.into());
            }
        }
        if !self.requests.iter().all(|rule| {
            matches!(rule.method.as_str(), "GET" | "POST")
                && valid_path(&rule.path)
                && !rule.query.is_empty()
                && rule.query.len() <= 8
                && rule.query.iter().all(|(key, value)| {
                    key != &self.session_query_key
                        && valid_token(key)
                        && !value.is_empty()
                        && value.len() <= 100
                        && !value.chars().any(char::is_control)
                })
        }) {
            return Err(BAD_PACKAGE.into());
        }
        Ok(())
    }

    pub fn allows_url(&self, url: &Url) -> bool {
        url.scheme() == "https"
            && url.port().is_none()
            && url.username().is_empty()
            && url.password().is_none()
            && url.host_str().is_some_and(|host| {
                self.domains.iter().any(|domain| {
                    host == domain
                        || host
                            .strip_suffix(domain)
                            .is_some_and(|prefix| prefix.ends_with('.'))
                })
            })
    }

    pub fn allows_request(
        &self,
        method: &str,
        path: &str,
        query: &BTreeMap<String, String>,
    ) -> bool {
        !query
            .keys()
            .any(|key| key.eq_ignore_ascii_case(&self.session_query_key))
            && self.requests.iter().any(|rule| {
                rule.method == method
                    && rule.path == path
                    && rule
                        .query
                        .iter()
                        .all(|(key, value)| query.get(key) == Some(value))
            })
    }
}

impl LoginPresentation {
    fn valid(&self) -> bool {
        valid_selector(&self.card)
            && self
                .card_content
                .as_deref()
                .is_none_or(|selector| valid_selector(selector))
            && self
                .card_min_height
                .is_none_or(|height| (120..=640).contains(&height))
            && [
                &self.reset,
                &self.hide,
                &self.layout,
                &self.hide_when_qr_open,
            ]
            .into_iter()
            .all(|selectors| {
                selectors.len() <= 24 && selectors.iter().all(|selector| valid_selector(selector))
            })
            && self.qr.as_ref().is_none_or(|qr| {
                valid_selector(&qr.trigger)
                    && valid_selector(&qr.panel)
                    && qr.close.as_deref().is_none_or(valid_selector)
            })
    }
}

fn valid_domain(value: &str) -> bool {
    value.len() <= 100
        && value.contains('.')
        && value
            .rsplit('.')
            .next()
            .is_some_and(|tld| tld.len() >= 2 && tld.bytes().all(|c| c.is_ascii_lowercase()))
        && value.split('.').all(|part| {
            !part.is_empty()
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part
                    .bytes()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
        })
}

fn valid_token(value: &str) -> bool {
    !value.is_empty()
        && value.len() <= 64
        && value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_' | b'.'))
}

fn valid_path(path: &str) -> bool {
    path.len() <= 128
        && path.starts_with('/')
        && path[1..]
            .split('/')
            .all(|part| valid_token(part) && part != "." && part != "..")
}

fn valid_selector(selector: &str) -> bool {
    !selector.trim().is_empty()
        && selector.len() <= 200
        && selector.bytes().all(|character| {
            character.is_ascii_alphanumeric()
                || matches!(
                    character,
                    b' ' | b'-'
                        | b'_'
                        | b'.'
                        | b'#'
                        | b'['
                        | b']'
                        | b'='
                        | b'"'
                        | b'\''
                        | b':'
                        | b'>'
                        | b'+'
                        | b'~'
                        | b','
                        | b'('
                        | b')'
                )
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{json, Value};

    fn configuration(presentation: Value) -> Value {
        json!({
            "accountTypes": [{
                "provider": "example",
                "loginUrl": "https://mail.example.test/",
                "loginPresentation": presentation
            }],
            "domains": ["example.test"],
            "sessionQueryKey": "sid",
            "sessionCookieNames": ["sid"],
            "requests": [{
                "method": "GET",
                "path": "/api/tags",
                "query": { "action": "tags" }
            }]
        })
    }

    fn permissions() -> Vec<String> {
        WEB_TAG_PERMISSIONS
            .iter()
            .map(|value| value.to_string())
            .collect()
    }

    #[test]
    fn login_presentation_accepts_declarative_layout_and_rejects_style_injection() {
        let valid: WebTagProvider = serde_json::from_value(configuration(json!({
            "reset": [".page"],
            "hide": [".header", ".footer"],
            "layout": [".main"],
            "card": "#loginform",
            "cardContent": ".card-body",
            "cardMinHeight": 376,
            "qr": {
                "trigger": "#loginform #scan",
                "panel": "#qr",
                "close": "#qr-close",
                "overlay": true
            }
        })))
        .unwrap();
        valid.validate(&permissions()).unwrap();

        let injected: WebTagProvider = serde_json::from_value(configuration(json!({
            "card": "#loginform} body { display:none",
            "qr": { "trigger": "#scan", "panel": "#qr" }
        })))
        .unwrap();
        assert!(injected.validate(&permissions()).is_err());
    }
}
