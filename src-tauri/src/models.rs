fn default_true() -> bool {
    true
}
use serde::{Deserialize, Serialize};
pub type Result<T> = std::result::Result<T, String>;
pub fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub id: String,
    pub name: String,
    pub email: String,
    pub provider: String,
    pub protocol: String,
    pub incoming_host: String,
    pub incoming_port: u16,
    pub incoming_tls: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_tls: String,
    pub username: String,
    pub smtp_username: String,
    pub auth: String,
    #[serde(default)]
    pub oauth_client_id: String,
    pub enabled: bool,
    #[serde(default = "default_true")]
    pub save_locally: bool,
    #[serde(default)]
    pub server_retention_days: Option<u32>,
    #[serde(default)]
    pub last_sync: Option<String>,
    #[serde(default)]
    pub error: Option<String>,
    /// Full https EWS endpoint (path included) for `protocol == "ews"`.
    #[serde(default)]
    pub ews_url: String,
}
impl Account {
    pub fn same_connection(&self, other: &Self) -> bool {
        self.id == other.id
            && self.email == other.email
            && self.provider == other.provider
            && self.protocol == other.protocol
            && self.incoming_host == other.incoming_host
            && self.incoming_port == other.incoming_port
            && self.incoming_tls == other.incoming_tls
            && self.smtp_host == other.smtp_host
            && self.smtp_port == other.smtp_port
            && self.smtp_tls == other.smtp_tls
            && self.username == other.username
            && self.smtp_username == other.smtp_username
            && self.auth == other.auth
            && self.oauth_client_id == other.oauth_client_id
            && self.ews_url == other.ews_url
    }
    pub fn validate(&self) -> Result<()> {
        if self
            .server_retention_days
            .is_some_and(|days| days == 0 || days > 3650)
        {
            return Err("服务器保留期请填写 1–3650 天，未知时留空".into());
        }
        if self.email.parse::<lettre::Address>().is_err() {
            return Err("请输入有效的邮箱地址".into());
        }
        if !["imap", "pop3", "ews"].contains(&self.protocol.as_str()) {
            return Err("收件协议无效".into());
        }
        if !["password", "oauth"].contains(&self.auth.as_str()) {
            return Err("认证方式无效".into());
        }
        if self.protocol == "ews" {
            // EWS uses a single https endpoint; the incoming/smtp fields are
            // display-only placeholders and never open IMAP/SMTP connections.
            let Some(rest) = self.ews_url.strip_prefix("https://") else {
                return Err("EWS URL 无效：需 https 完整地址".into());
            };
            let host = rest.split(['/', '?', '#']).next().unwrap_or("");
            // userinfo（@ 前的凭据段）会把密码明文带进 URL 与日志，入库前拒绝。
            if host.is_empty()
                || host.contains('@')
                || host.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                return Err("EWS URL 无效：需 https 完整地址".into());
            }
        } else {
            for (kind, host, port, tls) in [
                (
                    if self.protocol == "imap" {
                        Some((993, 143))
                    } else {
                        Some((995, 110))
                    },
                    &self.incoming_host,
                    self.incoming_port,
                    &self.incoming_tls,
                ),
                (
                    Some((465, 587)),
                    &self.smtp_host,
                    self.smtp_port,
                    &self.smtp_tls,
                ),
            ] {
                if host.is_empty() || host.contains(['\r', '\n', '/', ' ', '\t']) || port == 0 {
                    return Err("请检查服务器地址与端口".into());
                }
                if !["tls", "starttls"].contains(&tls.as_str()) {
                    return Err("请选择 TLS 或 STARTTLS 加密".into());
                }
                let (implicit_tls_port, explicit_tls_port) = kind.unwrap_or((0, 0));
                if (implicit_tls_port == port && tls != "tls")
                    || (explicit_tls_port == port && tls != "starttls")
                {
                    return Err(
                        "加密方式与服务器端口不匹配：TLS 使用 993/465（POP3 为 995），STARTTLS 使用 143/587（POP3 为 110）".into(),
                    );
                }
            }
        }
        if self.username.is_empty()
            || self.username.contains(['\r', '\n'])
            || self.smtp_username.contains(['\r', '\n'])
        {
            return Err("请检查登录用户名".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ProxyConfig {
    pub name: String,
    pub kind: String,
    pub host: String,
    pub port: u16,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub direct_on_failure: bool,
}
impl ProxyConfig {
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty()
            || self.name.len() > 80
            || !["socks5", "http", "https"].contains(&self.kind.as_str())
            || self.host.trim().is_empty()
            || !self
                .host
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | ':'))
            || self.port == 0
            || self.username.contains(['\r', '\n', ':'])
        {
            return Err("请检查代理名称、类型、服务器地址、端口和用户名".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Mail {
    #[serde(default)]
    pub parse_warnings: Vec<String>,
    pub id: String,
    pub account_id: String,
    pub account_email: String,
    pub sender: String,
    /// RFC 5322 `Sender` when it names a different mailbox than `From`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub sender_on_behalf_of: String,
    pub recipients: String,
    #[serde(default)]
    pub cc: String,
    #[serde(default)]
    pub priority: String,
    pub subject: String,
    pub preview: String,
    pub body: String,
    pub date: String,
    pub is_read: bool,
    pub starred: bool,
    #[serde(default)]
    pub tags: Vec<String>,
    /// Read-only tags mirrored from a provider web session, currently Netease.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub remote_tags: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_read_override: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_star_override: Option<bool>,
    pub local_folder: String,
    pub trashed: bool,
    pub has_attachments: bool,
    #[serde(default)]
    pub attachment_metadata_known: bool,
    /// False for records whose original headers were never archived. Cc and
    /// priority rules wait for the full message instead of treating the
    /// missing header as an empty value.
    #[serde(default)]
    pub header_metadata_known: bool,
    pub hash: String,
    pub size: u64,
    pub saved_at: String,
    #[serde(default = "default_true")]
    pub saved_locally: bool,
    #[serde(default)]
    pub server_date: String,
    pub source_folder: String,
    #[serde(default)]
    pub message_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub server_message_id: String,
    #[serde(default)]
    pub in_reply_to: Vec<String>,
    #[serde(default)]
    pub references: Vec<String>,
    #[serde(default)]
    pub conversation_id: String,
    #[serde(default)]
    pub conversation_count: usize,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Condition {
    pub field: String,
    pub operator: String,
    pub value: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub id: String,
    pub name: String,
    pub account_id: String,
    pub enabled: bool,
    pub mode: String,
    pub conditions: Vec<Condition>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub actions: Vec<RuleAction>,
    pub action: String,
    pub destination: String,
    #[serde(default)]
    pub source_folder: String,
    pub stop: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleAction {
    pub action: String,
    #[serde(default)]
    pub destination: String,
    #[serde(default)]
    pub source_folder: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Query {
    pub view: String,
    pub account_id: String,
    pub search: String,
    pub folder: String,
    pub limit: u32,
    #[serde(default)]
    pub remote_folder: String,
    #[serde(default)]
    pub remote_folder_tree: bool,
    #[serde(default)]
    pub remote_folder_delimiter: String,
    #[serde(default)]
    pub unread_only: bool,
    #[serde(default)]
    pub starred_only: bool,
    #[serde(default)]
    pub attachments_only: bool,
    #[serde(default)]
    pub exclude_sent: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub exclude_drafts: bool,
    #[serde(default)]
    pub search_field: String,
    #[serde(default)]
    pub tag: String,
    #[serde(default)]
    pub list_mode: ListMode,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ListMode {
    #[default]
    Conversations,
    Messages,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Stats {
    pub total: u64,
    pub unread: u64,
    pub saved: u64,
    pub bytes: u64,
    #[serde(default)]
    pub index_bytes: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub accounts: Vec<Account>,
    pub messages: Vec<Mail>,
    pub rules: Vec<Rule>,
    pub folders: Vec<String>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub external_tags: Vec<crate::plugins::tag_projection::CatalogTag>,
    pub stats: Stats,
    pub logs: Vec<String>,
    pub data_dir: String,
    pub matched: u64,
    pub remote_folders: Vec<RemoteFolder>,
    #[serde(default)]
    pub remote_folder_unread: Vec<RemoteFolderUnread>,
    #[serde(default)]
    pub account_starred_unread: Vec<AccountUnread>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteFolderUnread {
    pub account_id: String,
    pub name: String,
    pub direct: u64,
    pub tree: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountUnread {
    pub account_id: String,
    pub unread: u64,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentInfo {
    #[serde(default)]
    pub error: String,
    pub index: usize,
    pub name: String,
    pub size: usize,
    pub mime: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Detail {
    #[serde(default)]
    pub original_hash: String,
    pub mail: Mail,
    pub html: String,
    pub attachments: Vec<AttachmentInfo>,
    pub reply_to: Vec<Address>,
    pub to: Vec<Address>,
    pub cc: Vec<Address>,
    /// Only what the original headers contain. Never inferred from To/Cc.
    #[serde(default)]
    pub bcc: Vec<Address>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pgp: Option<crate::openpgp::PgpMessageInfo>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct QuotedMail {
    pub kind: String,
    pub included: bool,
    pub sender: String,
    pub recipients: String,
    pub date: String,
    pub subject: String,
    pub body: String,
    pub html: String,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Compose {
    #[serde(default)]
    pub forward_source: Option<ForwardSource>,
    #[serde(default)]
    pub external_forward_token: Option<String>,
    #[serde(default)]
    pub forward_files: Vec<ForwardFile>,
    #[serde(default)]
    pub signature: Option<crate::signatures::ComposeSignature>,
    pub id: String,
    pub account_id: String,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub body: String,
    #[serde(default)]
    pub html: String,
    #[serde(default)]
    pub format: String,
    #[serde(default)]
    pub source: String,
    pub attachments: Vec<String>,
    #[serde(default)]
    pub in_reply_to: String,
    #[serde(default)]
    pub reply_anchor_id: String,
    #[serde(default)]
    pub references: Vec<String>,
    #[serde(default)]
    pub quote: Option<QuotedMail>,
    #[serde(default)]
    pub delivery_body: Option<String>,
    #[serde(default)]
    pub delivery_html: Option<String>,
    #[serde(default)]
    pub pgp_sign: bool,
    #[serde(default)]
    pub pgp_encrypt: bool,
    #[serde(default)]
    pub pgp_attach_public_key: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardSource {
    pub id: String,
    pub hash: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ForwardFile {
    pub id: String,
    pub name: String,
    pub mime: String,
    pub size: usize,
    pub included: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Address {
    pub name: String,
    pub email: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Contact {
    pub id: String,
    pub name: String,
    pub email: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OutboxRecord {
    pub id: String,
    pub status: String,
    pub draft: Compose,
    pub error: String,
    pub updated_at: String,
    pub archived: bool,
    pub scheduled_at: String,
    pub send_kind: String,
    pub server_copy: Option<crate::sent_uploads::SentUpload>,
    #[serde(default)]
    pub server_copy_available: bool,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Preferences {
    #[serde(default = "default_true")]
    pub show_workbench: bool,
    #[serde(default = "default_true")]
    pub ai_enabled: bool,
    #[serde(default = "default_true")]
    pub new_mail_notifications: bool,
    #[serde(default = "default_true")]
    pub send_result_notifications: bool,
    #[serde(default)]
    pub do_not_disturb: bool,
    pub sync_interval_minutes: u32,
    #[serde(default)]
    pub proxy: Option<ProxyConfig>,
    #[serde(default = "default_reading_cache_days")]
    pub reading_cache_days: u32,
    #[serde(default = "default_reading_cache_limit_mb")]
    pub reading_cache_limit_mb: u64,
    #[serde(default)]
    pub english_quote_header: bool,
    #[serde(default)]
    pub mail_tabs_enabled: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            sync_interval_minutes: 5,
            show_workbench: true,
            ai_enabled: true,
            new_mail_notifications: true,
            send_result_notifications: true,
            do_not_disturb: false,
            proxy: None,
            reading_cache_days: default_reading_cache_days(),
            reading_cache_limit_mb: default_reading_cache_limit_mb(),
            english_quote_header: false,
            mail_tabs_enabled: false,
        }
    }
}
fn default_reading_cache_days() -> u32 {
    30
}
fn default_reading_cache_limit_mb() -> u64 {
    1024
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveProblem {
    pub mail_id: String,
    pub subject: String,
    pub error: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveHealth {
    pub checked: usize,
    pub healthy: usize,
    pub problems: Vec<ArchiveProblem>,
    pub checked_at: String,
    #[serde(default)]
    pub mode: String,
    #[serde(default)]
    pub running: bool,
    #[serde(default)]
    pub total: usize,
    #[serde(default)]
    pub completed: bool,
    #[serde(default)]
    pub cancelled: bool,
    #[serde(default)]
    pub started_at: String,
    #[serde(default)]
    pub problem_count: usize,
    #[serde(default)]
    pub error: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteFolder {
    pub account_id: String,
    pub name: String,
    pub display_name: String,
    pub delimiter: Option<String>,
    pub selectable: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sync_error: Option<String>,
    #[serde(default)]
    pub roles: Vec<FolderRole>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detected_roles: Option<Vec<FolderRole>>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderMapping {
    pub role: FolderRole,
    // None explicitly disables a role; an absent mapping uses discovery.
    pub folder: Option<String>,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FolderSettings {
    pub folders: Vec<RemoteFolder>,
    pub mappings: Vec<FolderMapping>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FolderRole {
    Inbox,
    Sent,
    Drafts,
    Trash,
    Junk,
    Archive,
    All,
    Flagged,
    Important,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account() -> Account {
        Account {
            id: "fixture".into(),
            name: "Fixture".into(),
            email: "fixture@example.com".into(),
            provider: "custom".into(),
            protocol: "imap".into(),
            incoming_host: "imap.example.com".into(),
            incoming_port: 993,
            incoming_tls: "tls".into(),
            smtp_host: "smtp.example.com".into(),
            smtp_port: 465,
            smtp_tls: "tls".into(),
            username: "fixture@example.com".into(),
            smtp_username: String::new(),
            auth: "password".into(),
            oauth_client_id: String::new(),
            enabled: true,
            save_locally: true,
            server_retention_days: None,
            last_sync: None,
            error: None,
            ews_url: String::new(),
        }
    }

    #[test]
    fn standard_ports_require_the_matching_encryption_mode() {
        let valid = account();
        assert!(valid.validate().is_ok());

        let mut invalid = valid.clone();
        invalid.incoming_tls = "starttls".into();
        assert!(invalid
            .validate()
            .unwrap_err()
            .contains("加密方式与服务器端口不匹配"));

        let mut valid_starttls = invalid;
        valid_starttls.incoming_port = 143;
        assert!(valid_starttls.validate().is_ok());

        let mut invalid_smtp = valid.clone();
        invalid_smtp.smtp_tls = "starttls".into();
        assert!(invalid_smtp
            .validate()
            .unwrap_err()
            .contains("加密方式与服务器端口不匹配"));
        invalid_smtp.smtp_port = 587;
        assert!(invalid_smtp.validate().is_ok());
    }

    #[test]
    fn pop3_standard_ports_and_custom_server_ports_remain_supported() {
        let mut pop = account();
        pop.protocol = "pop3".into();
        pop.incoming_port = 995;
        assert!(pop.validate().is_ok());
        pop.incoming_tls = "starttls".into();
        assert!(pop
            .validate()
            .unwrap_err()
            .contains("加密方式与服务器端口不匹配"));
        pop.incoming_port = 110;
        assert!(pop.validate().is_ok());

        let mut custom = account();
        custom.incoming_port = 1143;
        custom.incoming_tls = "starttls".into();
        custom.smtp_port = 2525;
        custom.smtp_tls = "starttls".into();
        assert!(custom.validate().is_ok());
    }

    #[test]
    fn ews_account_validates_with_url() {
        let mut a = account();
        a.protocol = "ews".into();
        a.ews_url = "https://mail.example.internal/EWS/Exchange.asmx".into();
        a.incoming_host = String::new();
        a.smtp_host = String::new();
        assert!(a.validate().is_ok());
        a.ews_url = "http://x/EWS/Exchange.asmx".into();
        assert!(a.validate().is_err());
        a.ews_url = "https://x y/EWS/Exchange.asmx".into();
        assert!(a.validate().is_err());
    }

    #[test]
    fn ews_url_with_userinfo_is_rejected() {
        let mut a = account();
        a.protocol = "ews".into();
        a.incoming_host = String::new();
        a.smtp_host = String::new();
        // userinfo（@ 前的凭据段）会把密码明文带进 URL 与日志，必须在入库前拒绝。
        a.ews_url = "https://u:pass@mail.example.com/EWS/Exchange.asmx".into();
        assert!(a.validate().is_err());
    }

    #[test]
    fn ews_same_connection_tracks_url_changes() {
        let mut a = account();
        a.protocol = "ews".into();
        a.ews_url = "https://mail.example.com/EWS/Exchange.asmx".into();
        let mut b = a.clone();
        assert!(a.same_connection(&b));
        b.ews_url = "https://other.example.com/EWS/Exchange.asmx".into();
        assert!(!a.same_connection(&b));
    }
}
