//! Read-only Netease web tag sync. The web session is kept in the encrypted
//! credentials vault; tag names, colors and mail relationships are derived data.
use crate::{
    credentials,
    models::{err, Account, Preferences, Result},
    proxy,
    store::Store,
};
use quick_xml::{events::Event, Reader};
use reqwest::{
    blocking::Client,
    header::{HeaderMap, HeaderValue, CONTENT_TYPE, COOKIE, REFERER, USER_AGENT},
};
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::{BTreeMap, BTreeSet},
    time::Duration,
};
use url::Url;

const SESSION_PREFIX: &str = "netease-web:";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(35);
const PAGE_SIZE: usize = 100;
const MAX_PAGES_PER_TAG: usize = 5;
const MAX_TAGS: usize = 80;
const MAX_REMOTE_MESSAGES: usize = 4000;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NeteaseTagAccount {
    pub account_id: String,
    #[serde(default)]
    pub connected: bool,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub last_sync: String,
    #[serde(default)]
    pub last_error: String,
    #[serde(default)]
    pub tag_count: u32,
    #[serde(default)]
    pub remote_mail_count: u32,
    #[serde(default)]
    pub matched_mail_count: u32,
    #[serde(default)]
    pub truncated: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NeteaseRemoteTag {
    pub account_id: String,
    pub name: String,
    #[serde(default)]
    pub remote_id: String,
    #[serde(default)]
    pub color: String,
    #[serde(default)]
    pub group_name: String,
    #[serde(default)]
    pub group_position: i64,
    #[serde(default)]
    pub is_system: bool,
    #[serde(default)]
    pub is_hidden: bool,
    #[serde(default)]
    pub position: i64,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NeteaseTagPlugin {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub local_sync: bool,
    #[serde(default)]
    pub connected_accounts: u32,
    #[serde(default)]
    pub imported_tag_count: u32,
    #[serde(default)]
    pub imported_tags: Vec<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct StoredCookie {
    host: String,
    name: String,
    value: String,
    #[serde(default)]
    domain: String,
    #[serde(default = "root_path")]
    path: String,
    #[serde(default)]
    secure: bool,
}
fn root_path() -> String {
    "/".into()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
struct WebSession {
    #[serde(default)]
    base_url: String,
    #[serde(default)]
    sid: String,
    #[serde(default)]
    saved_at: String,
    cookies: Vec<StoredCookie>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ApiStyle {
    CoreMailJson,
    Js6Json,
    Js6Form,
}

#[derive(Clone, Debug)]
struct RemoteMessage {
    mid: String,
    message_id: String,
    subject: String,
    from: String,
    sent_date: String,
    size: Option<i64>,
    tags: Vec<String>,
}

pub fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS netease_tag_accounts(
            account_id TEXT PRIMARY KEY,
            base_url TEXT NOT NULL DEFAULT '',
            connected_at TEXT NOT NULL DEFAULT '',
            last_sync TEXT NOT NULL DEFAULT '',
            last_error TEXT NOT NULL DEFAULT '',
            tag_count INTEGER NOT NULL DEFAULT 0,
            remote_mail_count INTEGER NOT NULL DEFAULT 0,
            matched_mail_count INTEGER NOT NULL DEFAULT 0,
            truncated INTEGER NOT NULL DEFAULT 0
        );
        CREATE TABLE IF NOT EXISTS netease_remote_tags(
            account_id TEXT NOT NULL,
            name TEXT NOT NULL,
            remote_id TEXT NOT NULL DEFAULT '',
            color TEXT NOT NULL DEFAULT '',
            group_name TEXT NOT NULL DEFAULT '',
            group_position INTEGER NOT NULL DEFAULT 0,
            is_system INTEGER NOT NULL DEFAULT 0,
            is_hidden INTEGER NOT NULL DEFAULT 0,
            position INTEGER NOT NULL DEFAULT 0,
            updated_at TEXT NOT NULL DEFAULT '',
            PRIMARY KEY(account_id,name)
        );
        CREATE INDEX IF NOT EXISTS netease_remote_tags_account
            ON netease_remote_tags(account_id,position,name);
        CREATE TABLE IF NOT EXISTS netease_tag_imports(
            account_id TEXT NOT NULL,
            name TEXT NOT NULL,
            created INTEGER NOT NULL DEFAULT 0,
            PRIMARY KEY(account_id,name)
        );
        CREATE TABLE IF NOT EXISTS netease_tag_import_mails(
            account_id TEXT NOT NULL,
            mail_id TEXT NOT NULL,
            name TEXT NOT NULL,
            PRIMARY KEY(account_id,mail_id,name)
        );
        CREATE INDEX IF NOT EXISTS netease_tag_import_mails_mail
            ON netease_tag_import_mails(mail_id);",
    )
    .map_err(err)?;
    let existing = db
        .prepare("PRAGMA table_info(netease_remote_tags)")
        .map_err(err)?
        .query_map([], |row| row.get::<_, String>(1))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    if !existing.iter().any(|column| column == "remote_id") {
        db.execute(
            "ALTER TABLE netease_remote_tags ADD COLUMN remote_id TEXT NOT NULL DEFAULT ''",
            [],
        )
        .map_err(err)?;
    }
    if !existing.iter().any(|column| column == "group_position") {
        db.execute(
            "ALTER TABLE netease_remote_tags ADD COLUMN group_position INTEGER NOT NULL DEFAULT 0",
            [],
        )
        .map_err(err)?;
    }
    Ok(())
}

pub fn supported(account: &Account) -> bool {
    matches!(account.provider.as_str(), "netease" | "neteaseWork")
}

fn session_entry(account_id: &str) -> Result<credentials::Entry> {
    if account_id.is_empty() || account_id.len() > 200 {
        return Err("账号标识无效".into());
    }
    credentials::entry(&format!("{SESSION_PREFIX}{account_id}"))
}

fn login_url(account: &Account) -> Result<Url> {
    if !supported(account) {
        return Err("只有网易邮箱支持网页标签同步".into());
    }
    let domain = account
        .email
        .rsplit_once('@')
        .map(|(_, domain)| domain.to_ascii_lowercase())
        .unwrap_or_default();
    let value = if account.provider == "neteaseWork" {
        "https://mail.qiye.163.com/"
    } else {
        match domain.as_str() {
            "126.com" => "https://mail.126.com/",
            "yeah.net" => "https://mail.yeah.net/",
            "188.com" => "https://mail.188.com/",
            "vip.163.com" => "https://vip.163.com/",
            "vip.126.com" => "https://vip.126.com/",
            _ => "https://mail.163.com/",
        }
    };
    Url::parse(value).map_err(err)
}

fn preferred_base(account: &Account) -> Result<Url> {
    if account.provider == "neteaseWork" {
        return Url::parse("https://mail.qiye.163.com/").map_err(err);
    }
    let domain = account
        .email
        .rsplit_once('@')
        .map(|(_, domain)| domain.to_ascii_lowercase())
        .unwrap_or_default();
    let value = match domain.as_str() {
        "126.com" => "https://mail.126.com/",
        "yeah.net" => "https://mail.yeah.net/",
        "188.com" => "https://mail.188.com/",
        "vip.163.com" => "https://vip.163.com/",
        "vip.126.com" => "https://vip.126.com/",
        _ => "https://mail.163.com/",
    };
    Url::parse(value).map_err(err)
}

fn allowed_host(host: &str) -> bool {
    let host = host.to_ascii_lowercase();
    host == "163.com"
        || host.ends_with(".163.com")
        || host == "126.com"
        || host.ends_with(".126.com")
        || host == "yeah.net"
        || host.ends_with(".yeah.net")
        || host == "188.com"
        || host.ends_with(".188.com")
}

fn cookie_matches(cookie: &StoredCookie, host: &str, path: &str) -> bool {
    let host_ok = if cookie.domain.is_empty() {
        cookie.host.eq_ignore_ascii_case(host)
    } else {
        let domain = cookie.domain.trim_start_matches('.');
        host.eq_ignore_ascii_case(domain) || host.ends_with(&format!(".{domain}"))
    };
    let path_ok = path == cookie.path
        || (path.starts_with(&cookie.path)
            && (cookie.path.ends_with('/') || path[cookie.path.len()..].starts_with('/')));
    host_ok && path_ok
}

impl WebSession {
    fn cookie_header(&self, url: &Url) -> String {
        let host = url.host_str().unwrap_or_default();
        let path = if url.path().is_empty() {
            "/"
        } else {
            url.path()
        };
        self.cookies
            .iter()
            .filter(|cookie| cookie_matches(cookie, host, path))
            .map(|cookie| format!("{}={}", cookie.name, cookie.value))
            .collect::<Vec<_>>()
            .join("; ")
    }

    fn sid(&self, url: &Url) -> String {
        if let Some(sid) = url_sid(url) {
            return sid;
        }
        if !self.sid.trim().is_empty() {
            return self.sid.trim().to_owned();
        }
        if let Ok(base) = Url::parse(&self.base_url) {
            if let Some(sid) = url_sid(&base) {
                return sid;
            }
        }
        let host = url.host_str().unwrap_or_default();
        let path = if url.path().is_empty() {
            "/"
        } else {
            url.path()
        };
        for wanted in ["sid", "Coremail.sid", "coremail.sid"] {
            if let Some(value) = self
                .cookies
                .iter()
                .filter(|cookie| cookie_matches(cookie, host, path))
                .find(|cookie| cookie.name.eq_ignore_ascii_case(wanted))
                .map(|cookie| cookie.value.trim())
                .filter(|value| !value.is_empty())
            {
                return value.to_owned();
            }
        }
        String::new()
    }

    fn base(&self) -> Result<Url> {
        let mut url = Url::parse(&self.base_url).map_err(|_| "网易网页会话地址无效")?;
        url.set_path("/");
        url.set_query(None);
        url.set_fragment(None);
        Ok(url)
    }
}

fn url_sid(url: &Url) -> Option<String> {
    url.query_pairs()
        .find(|(key, value)| key == "sid" && !value.trim().is_empty())
        .map(|(_, value)| value.trim().to_owned())
}

fn load_session(account_id: &str) -> Result<WebSession> {
    let raw = session_entry(account_id)?
        .get_password()
        .map_err(|_| "尚未连接网易网页，请先完成一次网页登录")?;
    serde_json::from_str(&raw).map_err(|_| "网易网页会话已损坏，请重新授权".to_string())
}

fn store_session(account_id: &str, session: &WebSession) -> Result<()> {
    let raw = serde_json::to_string(session).map_err(err)?;
    session_entry(account_id)?.set_password(&raw)
}

fn now() -> String {
    chrono::Local::now().to_rfc3339()
}

fn update_status(db: &Connection, status: &NeteaseTagAccount) -> Result<()> {
    db.execute(
        "INSERT INTO netease_tag_accounts(
            account_id,base_url,connected_at,last_sync,last_error,tag_count,
            remote_mail_count,matched_mail_count,truncated
         ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9)
         ON CONFLICT(account_id) DO UPDATE SET
            base_url=excluded.base_url,
            connected_at=CASE
                WHEN excluded.connected_at='' THEN netease_tag_accounts.connected_at
                ELSE excluded.connected_at END,
            last_sync=excluded.last_sync,
            last_error=excluded.last_error,
            tag_count=excluded.tag_count,
            remote_mail_count=excluded.remote_mail_count,
            matched_mail_count=excluded.matched_mail_count,
            truncated=excluded.truncated",
        params![
            status.account_id,
            status.base_url,
            if status.connected {
                now()
            } else {
                String::new()
            },
            status.last_sync,
            status.last_error,
            status.tag_count,
            status.remote_mail_count,
            status.matched_mail_count,
            status.truncated,
        ],
    )
    .map_err(err)?;
    Ok(())
}

pub fn statuses(db: &Connection) -> Result<Vec<NeteaseTagAccount>> {
    let mut query = db
        .prepare(
            "SELECT account_id,base_url,last_sync,last_error,tag_count,
                    remote_mail_count,matched_mail_count,truncated
             FROM netease_tag_accounts ORDER BY account_id",
        )
        .map_err(err)?;
    let rows = query
        .query_map([], |row| {
            Ok(NeteaseTagAccount {
                account_id: row.get(0)?,
                connected: !row.get::<_, String>(1)?.is_empty(),
                base_url: row.get(1)?,
                last_sync: row.get(2)?,
                last_error: row.get(3)?,
                tag_count: row.get(4)?,
                remote_mail_count: row.get(5)?,
                matched_mail_count: row.get(6)?,
                truncated: row.get(7)?,
            })
        })
        .map_err(err)?;
    let values = rows
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(values)
}

pub fn catalog(db: &Connection) -> Result<Vec<NeteaseRemoteTag>> {
    let mut query = db
        .prepare(
            "SELECT account_id,name,remote_id,color,group_name,group_position,
                    is_system,is_hidden,position
             FROM netease_remote_tags
             ORDER BY account_id,group_position,position,name COLLATE NOCASE",
        )
        .map_err(err)?;
    let rows = query
        .query_map([], |row| {
            Ok(NeteaseRemoteTag {
                account_id: row.get(0)?,
                name: row.get(1)?,
                remote_id: row.get(2)?,
                color: row.get(3)?,
                group_name: row.get(4)?,
                group_position: row.get(5)?,
                is_system: row.get(6)?,
                is_hidden: row.get(7)?,
                position: row.get(8)?,
            })
        })
        .map_err(err)?;
    let values = rows
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(values)
}

pub fn plugin_state(db: &Connection, preferences: &Preferences) -> Result<NeteaseTagPlugin> {
    let connected_accounts = db
        .query_row(
            "SELECT COUNT(*) FROM netease_tag_accounts WHERE base_url<>''",
            [],
            |row| row.get::<_, u32>(0),
        )
        .map_err(err)?;
    let imported_tag_count = db
        .query_row(
            "SELECT COUNT(DISTINCT name) FROM netease_tag_imports",
            [],
            |row| row.get::<_, u32>(0),
        )
        .map_err(err)?;
    let imported_tags = {
        let mut query = db
            .prepare(
                "SELECT DISTINCT name FROM netease_tag_imports
                 ORDER BY name COLLATE NOCASE",
            )
            .map_err(err)?;
        let rows = query
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows
    };
    Ok(NeteaseTagPlugin {
        enabled: preferences.netease_tag_plugin,
        local_sync: preferences.netease_tag_local_sync,
        connected_accounts,
        imported_tag_count,
        imported_tags,
    })
}

fn local_tag(conn: &Connection, name: &str) -> Result<Option<String>> {
    conn.query_row(
        "SELECT name FROM mail_tags WHERE name=?1 COLLATE NOCASE",
        [name],
        |row| row.get(0),
    )
    .optional()
    .map_err(err)
}

fn trim_imports(conn: &Connection, account_id: Option<&str>) -> Result<()> {
    let relations = {
        let mut query = conn
            .prepare(
                "SELECT mail_id,name FROM netease_tag_import_mails
                 WHERE (?1 IS NULL OR account_id=?1)",
            )
            .map_err(err)?;
        let rows = query
            .query_map(params![account_id], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows
    };
    let mut by_mail: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (mail_id, name) in relations {
        by_mail
            .entry(mail_id)
            .or_default()
            .insert(name.to_lowercase());
    }
    for (mail_id, names) in by_mail {
        let data: Option<String> = conn
            .query_row("SELECT data FROM messages WHERE id=?1", [&mail_id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(err)?;
        let Some(data) = data else { continue };
        let Ok(mut value) = serde_json::from_str::<Value>(&data) else {
            continue;
        };
        let Some(tags) = value.get_mut("tags").and_then(Value::as_array_mut) else {
            continue;
        };
        let before = tags.len();
        tags.retain(|tag| {
            tag.as_str()
                .map(|tag| !names.contains(&tag.to_lowercase()))
                .unwrap_or(true)
        });
        if tags.len() != before {
            conn.execute(
                "UPDATE messages SET data=?2 WHERE id=?1",
                params![mail_id, value.to_string()],
            )
            .map_err(err)?;
        }
    }
    let created = {
        let mut query = conn
            .prepare(
                "SELECT DISTINCT name FROM netease_tag_imports
                 WHERE (?1 IS NULL OR account_id=?1) AND created=1",
            )
            .map_err(err)?;
        let rows = query
            .query_map(params![account_id], |row| row.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows
    };
    conn.execute(
        "DELETE FROM netease_tag_import_mails WHERE (?1 IS NULL OR account_id=?1)",
        params![account_id],
    )
    .map_err(err)?;
    conn.execute(
        "DELETE FROM netease_tag_imports WHERE (?1 IS NULL OR account_id=?1)",
        params![account_id],
    )
    .map_err(err)?;
    for name in created {
        let used: bool = conn
            .query_row(
                "SELECT EXISTS(
                   SELECT 1 FROM messages
                   WHERE EXISTS(
                     SELECT 1 FROM json_each(data,'$.tags') WHERE value=?1 COLLATE NOCASE
                   )
                 )",
                [&name],
                |row| row.get(0),
            )
            .map_err(err)?;
        if !used {
            conn.execute(
                "DELETE FROM mail_tags WHERE name=?1 COLLATE NOCASE",
                [&name],
            )
            .map_err(err)?;
        }
    }
    Ok(())
}

pub fn clear_imports(store: &Store) -> Result<()> {
    let mut db = store.db()?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    trim_imports(&tx, None)?;
    tx.commit().map_err(err)
}

pub fn import_local(store: &Store) -> Result<()> {
    let preferences = store.preferences()?;
    if !preferences.netease_tag_plugin || !preferences.netease_tag_local_sync {
        return Ok(());
    }
    let mut db = store.db()?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    trim_imports(&tx, None)?;
    let accounts = {
        let mut query = tx
            .prepare(
                "SELECT account_id FROM netease_tag_accounts
                 WHERE base_url<>'' ORDER BY account_id",
            )
            .map_err(err)?;
        let rows = query
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        rows
    };
    let mut next_position: i64 = tx
        .query_row(
            "SELECT COALESCE(MAX(position),-1)+1 FROM mail_tags",
            [],
            |row| row.get(0),
        )
        .map_err(err)?;
    let mut catalogs: BTreeMap<String, Vec<(String, String)>> = BTreeMap::new();
    let mut catalog_names: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for account_id in &accounts {
        let tags = {
            let mut query = tx
                .prepare(
                    "SELECT name FROM netease_remote_tags WHERE account_id=?1
                     ORDER BY group_position,position,name COLLATE NOCASE",
                )
                .map_err(err)?;
            let rows = query
                .query_map([account_id], |row| row.get::<_, String>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        let entries = catalogs.entry(account_id.clone()).or_default();
        let names = catalog_names.entry(account_id.clone()).or_default();
        for name in tags {
            let Ok(name) = crate::mail_tags::validated_name(&name) else {
                continue;
            };
            let lower = name.to_lowercase();
            if !names.insert(lower.clone()) {
                continue;
            }
            entries.push((lower, name));
        }
    }
    let mut used: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    let mut messages: Vec<(String, String, Vec<String>)> = Vec::new();
    for account_id in &accounts {
        let Some(names) = catalog_names.get(account_id) else {
            continue;
        };
        let rows = {
            let mut query = tx
                .prepare(
                    "SELECT id,data FROM messages
                     WHERE account_id=?1 AND json_type(data,'$.remoteTags')='array'",
                )
                .map_err(err)?;
            let rows = query
                .query_map([account_id], |row| {
                    Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
                })
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            rows
        };
        for (mail_id, data) in rows {
            let Ok(value) = serde_json::from_str::<Value>(&data) else {
                continue;
            };
            let mut lowers = Vec::new();
            for raw in value
                .get("remoteTags")
                .and_then(Value::as_array)
                .into_iter()
                .flatten()
            {
                let Some(raw) = raw.as_str() else { continue };
                let lower = raw.to_lowercase();
                if !names.contains(&lower) {
                    continue;
                }
                used.entry((account_id.clone(), lower.clone()))
                    .or_default()
                    .insert(mail_id.clone());
                lowers.push(lower);
            }
            if !lowers.is_empty() {
                messages.push((account_id.clone(), mail_id, lowers));
            }
        }
    }
    let mut imported: BTreeMap<String, BTreeMap<String, String>> = BTreeMap::new();
    for account_id in &accounts {
        let Some(entries) = catalogs.get(account_id) else {
            continue;
        };
        let names = imported.entry(account_id.clone()).or_default();
        for (lower, name) in entries {
            if !used.contains_key(&(account_id.clone(), lower.clone())) {
                continue;
            }
            let existing = local_tag(&tx, name)?;
            let created = existing.is_none();
            let canonical = match existing {
                Some(existing) => existing,
                None => {
                    tx.execute(
                        "INSERT INTO mail_tags(name,position) VALUES(?1,?2)",
                        params![name, next_position],
                    )
                    .map_err(err)?;
                    next_position += 1;
                    name.clone()
                }
            };
            tx.execute(
                "INSERT OR REPLACE INTO netease_tag_imports(account_id,name,created)
                 VALUES(?1,?2,?3)",
                params![account_id, canonical, created],
            )
            .map_err(err)?;
            names.insert(lower.clone(), canonical);
        }
    }
    for (account_id, mail_id, lowers) in messages {
        let Some(names) = imported.get(&account_id) else {
            continue;
        };
        let data: Option<String> = tx
            .query_row("SELECT data FROM messages WHERE id=?1", [&mail_id], |row| {
                row.get(0)
            })
            .optional()
            .map_err(err)?;
        let Some(data) = data else { continue };
        let Ok(mut value) = serde_json::from_str::<Value>(&data) else {
            continue;
        };
        let mut changed = false;
        let Some(tags) = value.get_mut("tags").and_then(Value::as_array_mut) else {
            continue;
        };
        for lower in lowers {
            let Some(canonical) = names.get(&lower) else {
                continue;
            };
            if tags.iter().any(|tag| {
                tag.as_str()
                    .is_some_and(|tag| tag.eq_ignore_ascii_case(canonical))
            }) {
                continue;
            }
            tags.push(Value::String(canonical.clone()));
            changed = true;
            tx.execute(
                "INSERT OR IGNORE INTO netease_tag_import_mails(account_id,mail_id,name)
                 VALUES(?1,?2,?3)",
                params![account_id, mail_id, canonical],
            )
            .map_err(err)?;
        }
        if changed {
            tx.execute(
                "UPDATE messages SET data=?2 WHERE id=?1",
                params![mail_id, value.to_string()],
            )
            .map_err(err)?;
        }
    }
    tx.commit().map_err(err)
}

pub fn set_plugin(store: &Store, enabled: bool) -> Result<NeteaseTagPlugin> {
    store.update_preferences(|preferences| {
        preferences.netease_tag_plugin = enabled;
        if !enabled {
            preferences.netease_tag_local_sync = false;
        }
    })?;
    let preferences = store.preferences()?;
    if enabled {
        import_local(store)?;
    } else {
        clear_imports(store)?;
    }
    plugin_state(&store.db()?, &preferences)
}

pub fn set_local_sync(store: &Store, enabled: bool) -> Result<NeteaseTagPlugin> {
    store.update_preferences(|preferences| {
        preferences.netease_tag_local_sync = enabled && preferences.netease_tag_plugin;
    })?;
    let preferences = store.preferences()?;
    if preferences.netease_tag_local_sync {
        import_local(store)?;
    } else {
        clear_imports(store)?;
    }
    plugin_state(&store.db()?, &preferences)
}

fn set_error(store: &Store, account_id: &str, message: &str) -> Result<()> {
    let mut status = statuses(&store.db()?)?
        .into_iter()
        .find(|status| status.account_id == account_id)
        .unwrap_or_default();
    status.account_id = account_id.into();
    status.last_error = message.into();
    update_status(&store.db()?, &status)
}

pub fn disconnect(store: &Store, account_id: &str) -> Result<()> {
    let mut db = store.db()?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    tx.execute(
        "DELETE FROM netease_tag_accounts WHERE account_id=?1",
        [account_id],
    )
    .map_err(err)?;
    tx.execute(
        "DELETE FROM netease_remote_tags WHERE account_id=?1",
        [account_id],
    )
    .map_err(err)?;
    tx.execute(
        "UPDATE messages SET data=json_remove(data,'$.remoteTags')
         WHERE account_id=?1 AND json_type(data,'$.remoteTags') IS NOT NULL",
        [account_id],
    )
    .map_err(err)?;
    trim_imports(&tx, Some(account_id))?;
    tx.commit().map_err(err)?;
    let _ = session_entry(account_id)?.replace(None);
    Ok(())
}

pub fn forget_in(db: &Connection, account_id: &str) -> Result<()> {
    trim_imports(db, Some(account_id))?;
    db.execute(
        "DELETE FROM netease_tag_accounts WHERE account_id=?1",
        [account_id],
    )
    .map_err(err)?;
    db.execute(
        "DELETE FROM netease_remote_tags WHERE account_id=?1",
        [account_id],
    )
    .map_err(err)?;
    Ok(())
}

pub fn forget(store: &Store, account_id: &str) {
    let _ = session_entry(account_id).and_then(|entry| entry.replace(None));
    let _ = store.db().and_then(|db| {
        forget_in(&db, account_id)?;
        Ok(())
    });
}

fn client() -> Result<Client> {
    let mut builder = Client::builder()
        .connect_timeout(Duration::from_secs(10))
        .timeout(REQUEST_TIMEOUT)
        .redirect(reqwest::redirect::Policy::limited(5))
        .user_agent(concat!("Anser/", env!("CARGO_PKG_VERSION")));
    let (proxy, password) = proxy::current()?;
    if let Some(proxy) = proxy {
        builder = builder.proxy(proxy::http_proxy(&proxy, &password)?);
    }
    builder.build().map_err(|_| "无法初始化网易网页请求".into())
}

struct Api {
    client: Client,
    base: Url,
    session: WebSession,
    style: ApiStyle,
}

impl Api {
    fn new(session: WebSession) -> Result<Self> {
        let style = api_style(&session.base_url)?;
        let base = session.base()?;
        Ok(Self {
            client: client()?,
            base,
            session,
            style,
        })
    }

    fn endpoint(&self, path: &str, func: &str) -> Result<Url> {
        let mut url = self.base.join(path).map_err(|_| "网易网页接口地址无效")?;
        url.query_pairs_mut().append_pair("func", func);
        let sid = self.session.sid(&self.base);
        if !sid.is_empty() {
            url.query_pairs_mut().append_pair("sid", &sid);
        }
        Ok(url)
    }

    fn headers(&self) -> Result<HeaderMap> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(USER_AGENT, HeaderValue::from_static("Mozilla/5.0 Anser"));
        headers.insert(
            REFERER,
            HeaderValue::from_str(self.base.as_str()).map_err(|_| "网易网页请求头无效")?,
        );
        let cookie = self.session.cookie_header(&self.base);
        if !cookie.is_empty() {
            headers.insert(
                COOKIE,
                HeaderValue::from_str(&cookie).map_err(|_| "网易网页会话无效，请重新授权")?,
            );
        }
        Ok(headers)
    }

    fn call_with(&self, style: ApiStyle, func: &str, body: &Value) -> Result<Value> {
        let path = match style {
            ApiStyle::CoreMailJson => "/coremail/s/json",
            ApiStyle::Js6Json => "/js6/s/json",
            ApiStyle::Js6Form => "/js6/s",
        };
        let url = self.endpoint(path, func)?;
        let response = if style == ApiStyle::Js6Form {
            let mut pairs = Vec::new();
            if let Some(object) = body.as_object() {
                for (key, value) in object {
                    pairs.push((key.clone(), value_to_query(value)));
                }
            }
            self.client
                .get(url)
                .headers(self.headers()?)
                .query(&pairs)
                .send()
        } else {
            self.client
                .post(url)
                .headers(self.headers()?)
                .json(body)
                .send()
        }
        .map_err(|_| "无法连接网易网页，请检查网络或代理")?;
        let status = response.status();
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("未知类型")
            .to_owned();
        let text = response
            .text()
            .map_err(|_| "网易网页响应读取失败".to_string())?;
        read_reply(status.as_u16(), &content_type, &text)
    }

    /// Netease's js6 message search only honors filter arrays when they are sent
    /// as a JSON body. A GET form encodes `tag` as `["gpt"]`, which the server
    /// silently ignores and answers with the whole inbox.
    fn call_json_post(&self, func: &str, body: &Value) -> Result<Value> {
        let path = match self.style {
            ApiStyle::CoreMailJson => "/coremail/s/json",
            _ => "/js6/s",
        };
        let url = self.endpoint(path, func)?;
        let response = self
            .client
            .post(url)
            .headers(self.headers()?)
            .json(body)
            .send()
            .map_err(|_| "无法连接网易网页，请检查网络或代理")?;
        let status = response.status();
        let content_type = response
            .headers()
            .get(CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .unwrap_or("未知类型")
            .to_owned();
        let text = response
            .text()
            .map_err(|_| "网易网页响应读取失败".to_string())?;
        read_reply(status.as_u16(), &content_type, &text)
    }

    fn call(&self, func: &str, body: &Value) -> Result<Value> {
        let order = match self.style {
            ApiStyle::CoreMailJson => {
                [ApiStyle::CoreMailJson, ApiStyle::Js6Json, ApiStyle::Js6Form]
            }
            _ => [ApiStyle::Js6Form, ApiStyle::Js6Json, ApiStyle::CoreMailJson],
        };
        let mut last = "网易网页接口不可用".to_string();
        for style in order {
            match self.call_with(style, func, body) {
                Ok(value) => return Ok(value),
                Err(error) => {
                    if error.contains("会话") || error.contains("登录") {
                        return Err(error);
                    }
                    last = error;
                }
            }
        }
        Err(last)
    }
}

/// The web login always lands on js6 (main.jsp or the newer app shell). Only an
/// explicit Coremail path means the legacy JSON endpoint.
fn api_style(base_url: &str) -> Result<ApiStyle> {
    let url = Url::parse(base_url).map_err(|_| "网易网页会话地址无效")?;
    Ok(if url.path().to_ascii_lowercase().contains("/coremail/") {
        ApiStyle::CoreMailJson
    } else {
        ApiStyle::Js6Form
    })
}

fn read_reply(status: u16, content_type: &str, text: &str) -> Result<Value> {
    let body = parse_body(text)
        .map_err(|_| format!("网易网页返回了无法识别的数据（HTTP {status}，{content_type}）"))?;
    let code = body
        .get("code")
        .or_else(|| body.get("error_code"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let failed = body.get("suc").and_then(Value::as_bool) == Some(false)
        || (!code.is_empty() && code != "S_OK");
    if !(200..300).contains(&status) || failed {
        return Err(classify_error(&body, status));
    }
    Ok(body)
}

fn value_to_query(value: &Value) -> String {
    match value {
        Value::String(value) => value.clone(),
        Value::Array(_) | Value::Object(_) => value.to_string(),
        _ => value.to_string(),
    }
}

fn parse_body(text: &str) -> Result<Value> {
    let text = text.trim_start_matches('\u{feff}').trim();
    if text.is_empty() {
        return Err("网易网页返回了空响应".into());
    }
    if text.starts_with('<') {
        if let Some(value) = parse_xml(text) {
            return Ok(value);
        }
    }
    if let Ok(value) = serde_json::from_str(text) {
        return Ok(value);
    }
    let converted = js_object_to_json(text).ok_or("网易网页响应无法解析")?;
    serde_json::from_str(&converted).map_err(|_| "网易网页响应无法解析".into())
}

#[derive(Clone)]
struct XmlNode {
    tag: String,
    name: Option<String>,
    value: Value,
}

struct XmlFrame {
    tag: String,
    name: Option<String>,
    children: Vec<XmlNode>,
    text: String,
}

fn parse_xml(text: &str) -> Option<Value> {
    let mut reader = Reader::from_str(text);
    reader.config_mut().trim_text(false);
    let mut stack: Vec<XmlFrame> = Vec::new();
    let mut root = None;
    loop {
        match reader.read_event() {
            Ok(Event::Start(start)) => {
                let tag = start.name().as_ref().to_owned();
                let name = xml_name(&start);
                stack.push(XmlFrame {
                    tag,
                    name,
                    children: Vec::new(),
                    text: String::new(),
                });
            }
            Ok(Event::Empty(empty)) => {
                let tag = empty.name().as_ref().to_owned();
                let node = finish_xml_frame(XmlFrame {
                    tag,
                    name: xml_name(&empty),
                    children: Vec::new(),
                    text: String::new(),
                });
                match stack.last_mut() {
                    Some(parent) => parent.children.push(node),
                    None => root = Some(node.value),
                }
            }
            Ok(Event::Text(value)) => {
                if let Some(frame) = stack.last_mut() {
                    match quick_xml::escape::unescape(&value) {
                        Ok(text) => frame.text.push_str(&text),
                        Err(_) => frame.text.push_str(&value),
                    }
                }
            }
            Ok(Event::CData(value)) => {
                if let Some(frame) = stack.last_mut() {
                    frame.text.push_str(value.as_ref());
                }
            }
            Ok(Event::GeneralRef(value)) => {
                if let Some(frame) = stack.last_mut() {
                    let raw = format!("&{};", value.xml10_content());
                    if let Ok(text) = quick_xml::escape::unescape(&raw) {
                        frame.text.push_str(&text);
                    }
                }
            }
            Ok(Event::End(_)) => {
                let frame = stack.pop()?;
                let node = finish_xml_frame(frame);
                match stack.last_mut() {
                    Some(parent) => parent.children.push(node),
                    None => root = Some(node.value),
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => return None,
            _ => {}
        }
    }
    root
}

fn xml_name(element: &quick_xml::events::BytesStart<'_>) -> Option<String> {
    element
        .attributes()
        .flatten()
        .find(|attribute| attribute.key.as_ref() == "name")
        .and_then(|attribute| {
            attribute
                .normalized_value(quick_xml::XmlVersion::Implicit1_0)
                .ok()
        })
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty())
}

fn finish_xml_frame(frame: XmlFrame) -> XmlNode {
    let value = match frame.tag.as_str() {
        "string" | "date" => Value::String(frame.text.trim().to_owned()),
        "int" | "long" | "number" => {
            let text = frame.text.trim();
            text.parse::<i64>()
                .map(Value::from)
                .unwrap_or_else(|_| Value::String(text.to_owned()))
        }
        "float" | "double" => {
            let text = frame.text.trim();
            text.parse::<f64>()
                .map(Value::from)
                .unwrap_or_else(|_| Value::String(text.to_owned()))
        }
        "boolean" => Value::Bool(matches!(frame.text.trim(), "true" | "1")),
        "null" => Value::Null,
        "array" => Value::Array(
            frame
                .children
                .iter()
                .map(|child| child.value.clone())
                .collect(),
        ),
        _ if !frame.children.is_empty() => {
            let mut map = serde_json::Map::new();
            for child in frame.children {
                let key = child
                    .name
                    .clone()
                    .filter(|name| !name.is_empty())
                    .unwrap_or(child.tag);
                map.insert(key, child.value);
            }
            Value::Object(map)
        }
        _ => Value::String(frame.text.trim().to_owned()),
    };
    XmlNode {
        tag: frame.tag,
        name: frame.name,
        value,
    }
}

/// Netease often replies with a JavaScript object literal (`{'code':'S_OK'}`)
/// instead of strict JSON. Convert the narrow literal shape we consume.
fn js_object_to_json(input: &str) -> Option<String> {
    let mut out = String::with_capacity(input.len() + 16);
    let mut chars = input.chars().peekable();
    while let Some(character) = chars.next() {
        match character {
            '\'' => {
                out.push('"');
                let mut closed = false;
                while let Some(value) = chars.next() {
                    match value {
                        '\\' => {
                            let next = chars.next()?;
                            match next {
                                '\'' => out.push('\''),
                                'n' => out.push_str("\\n"),
                                'r' => out.push_str("\\r"),
                                't' => out.push_str("\\t"),
                                other => {
                                    out.push('\\');
                                    out.push(other);
                                }
                            }
                        }
                        '"' => out.push_str("\\\""),
                        '\'' => {
                            closed = true;
                            break;
                        }
                        other => out.push(other),
                    }
                }
                if !closed {
                    return None;
                }
                out.push('"');
            }
            '"' => {
                out.push('"');
                let mut escaped = false;
                let mut closed = false;
                while let Some(value) = chars.next() {
                    if escaped {
                        out.push(value);
                        escaped = false;
                    } else if value == '\\' {
                        out.push(value);
                        escaped = true;
                    } else {
                        out.push(value);
                        if value == '"' {
                            closed = true;
                            break;
                        }
                    }
                }
                if !closed {
                    return None;
                }
            }
            value if value.is_alphanumeric() || value == '_' || value == '$' => {
                let mut token = String::from(value);
                while let Some(&next) = chars.peek() {
                    if next.is_alphanumeric() || next == '_' || next == '$' || next == '.' {
                        token.push(next);
                        chars.next();
                    } else {
                        break;
                    }
                }
                let mut lookahead = chars.clone();
                while let Some(&next) = lookahead.peek() {
                    if next.is_whitespace() {
                        lookahead.next();
                    } else {
                        break;
                    }
                }
                let key = lookahead.peek() == Some(&':')
                    && !token.starts_with(|value: char| value.is_ascii_digit())
                    && !matches!(
                        token.as_str(),
                        "true" | "false" | "null" | "undefined" | "NaN" | "Infinity"
                    );
                if key {
                    out.push('"');
                    out.push_str(&token);
                    out.push('"');
                } else if token == "undefined" {
                    out.push_str("null");
                } else {
                    out.push_str(&token);
                }
            }
            ',' => {
                let mut lookahead = chars.clone();
                while let Some(&next) = lookahead.peek() {
                    if next.is_whitespace() {
                        lookahead.next();
                    } else {
                        break;
                    }
                }
                if !matches!(lookahead.peek(), Some('}') | Some(']')) {
                    out.push(',');
                }
            }
            other => out.push(other),
        }
    }
    Some(out)
}

fn classify_error(body: &Value, status: u16) -> String {
    let code = body
        .get("code")
        .or_else(|| body.get("error_code"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    let message = body
        .get("message")
        .or_else(|| body.get("desc"))
        .and_then(Value::as_str)
        .unwrap_or_default();
    if matches!(
        code,
        "FA_INVALID_SESSION" | "FA_UNAUTHORIZED" | "FA_SECURITY" | "NOT_LOGIN"
    ) || matches!(status, 401 | 403)
    {
        return "网易网页会话已过期，请重新授权".into();
    }
    if !message.is_empty() {
        return format!("网易网页返回错误：{message}");
    }
    if !code.is_empty() {
        return format!("网易网页返回错误：{code}");
    }
    format!("网易网页请求失败（HTTP {status}）")
}

fn parse_color(value: &Value) -> String {
    if let Some(text) = value.as_str() {
        let text = text.trim();
        if text.len() == 7
            && text.starts_with('#')
            && text[1..].chars().all(|c| c.is_ascii_hexdigit())
        {
            return text.to_ascii_uppercase();
        }
        if text.len() == 6 && text.chars().all(|c| c.is_ascii_hexdigit()) {
            return format!("#{}", text.to_ascii_uppercase());
        }
    }
    String::new()
}

fn text_field(value: &Value, names: &[&str]) -> String {
    for name in names {
        if let Some(value) = value.get(*name) {
            if let Some(text) = value.as_str() {
                return text.trim().to_owned();
            }
            if let Some(number) = value.as_i64() {
                return number.to_string();
            }
        }
    }
    String::new()
}

fn bool_field(value: &Value, names: &[&str]) -> bool {
    for name in names {
        if let Some(value) = value.get(*name) {
            if let Some(value) = value.as_bool() {
                return value;
            }
            if let Some(value) = value.as_i64() {
                return value != 0;
            }
            if let Some(value) = value.as_str() {
                return matches!(value, "1" | "true" | "yes");
            }
        }
    }
    false
}

fn tag_entry(entry: &Value) -> Option<(String, Value)> {
    if let Some(pair) = entry.as_array() {
        let raw = pair.first()?.as_str()?.trim();
        if raw.is_empty() {
            return None;
        }
        return Some((raw.to_owned(), pair.get(1).cloned().unwrap_or(Value::Null)));
    }
    let id = text_field(entry, &["id", "name", "tagName"]);
    (!id.is_empty()).then(|| (id, entry.clone()))
}

fn parse_tags(value: &Value) -> Vec<NeteaseRemoteTag> {
    let var = value.get("var").unwrap_or(value);
    let list = if let Some(list) = var.as_array() {
        list
    } else if let Some(list) = ["tags", "list", "data"]
        .iter()
        .find_map(|key| var.get(*key).and_then(Value::as_array))
    {
        list
    } else {
        return Vec::new();
    };
    let entries = list.iter().filter_map(tag_entry).collect::<Vec<_>>();
    let mut groups: BTreeMap<String, (String, i64)> = BTreeMap::new();
    for (id, meta) in &entries {
        if is_tag_group(id, meta) {
            groups.insert(
                id.clone(),
                (
                    text_field(meta, &["alias", "displayName", "name"]),
                    meta.get("sort").and_then(Value::as_i64).unwrap_or(0),
                ),
            );
        }
    }
    let mut tags = Vec::new();
    for (index, (remote_id, meta)) in entries.into_iter().enumerate() {
        if remote_id.is_empty()
            || remote_id.to_ascii_lowercase().starts_with("%st_")
            || is_tag_group(&remote_id, &meta)
        {
            continue;
        }
        let alias = text_field(&meta, &["alias", "displayName", "name", "tagName"]);
        let name = if alias.is_empty() {
            remote_id.clone()
        } else {
            alias
        };
        let group_id = text_field(&meta, &["group", "groupId"]);
        let (group_name, group_position) = groups.get(&group_id).cloned().unwrap_or_default();
        tags.push(NeteaseRemoteTag {
            account_id: String::new(),
            name,
            remote_id,
            color: tag_color(&meta),
            group_name,
            group_position,
            is_system: bool_field(&meta, &["sys", "isSystem"]),
            is_hidden: bool_field(&meta, &["hidden"])
                || (meta.get("show").is_some() && !bool_field(&meta, &["show"])),
            position: meta
                .get("sort")
                .and_then(Value::as_i64)
                .unwrap_or(index as i64),
        });
    }
    tags
}

fn tag_color(meta: &Value) -> String {
    for key in ["realColor", "color"] {
        if let Some(value) = meta.get(key).filter(|value| value.is_string()) {
            let color = parse_color(value);
            if !color.is_empty() {
                return color;
            }
        }
    }
    String::new()
}

fn is_tag_group(remote_id: &str, _meta: &Value) -> bool {
    remote_id.to_ascii_lowercase().starts_with("%ts-g-")
}

fn find_message_array(value: &Value) -> Option<&Vec<Value>> {
    if let Some(list) = value.as_array() {
        if list.iter().any(|entry| {
            entry.is_object()
                && entry.get("id").is_some()
                && (entry.get("subject").is_some()
                    || entry.get("from").is_some()
                    || entry.get("sentDate").is_some())
        }) {
            return Some(list);
        }
        for entry in list {
            if let Some(found) = find_message_array(entry) {
                return Some(found);
            }
        }
        return None;
    }
    let object = value.as_object()?;
    for key in ["messages", "list", "mailList", "messageList", "data", "var"] {
        if let Some(found) = object.get(key).and_then(find_message_array) {
            return Some(found);
        }
    }
    None
}

fn parse_message_tags(value: &Value) -> Vec<String> {
    let mut tags = Vec::new();
    if let Some(list) = value.as_array() {
        for item in list {
            if let Some(name) = item.as_str() {
                if !name.trim().is_empty() {
                    tags.push(name.trim().to_owned());
                }
            } else if let Some(name) = item.get("name").and_then(Value::as_str) {
                if !name.trim().is_empty() {
                    tags.push(name.trim().to_owned());
                }
            }
        }
    } else if let Some(name) = value.as_str() {
        if !name.trim().is_empty() {
            tags.push(name.trim().to_owned());
        }
    }
    tags
}

fn parse_messages(value: &Value, fallback_tag: &str) -> Vec<RemoteMessage> {
    let Some(list) = find_message_array(value) else {
        return Vec::new();
    };
    let mut messages = Vec::new();
    for entry in list {
        let mid = text_field(entry, &["id", "mid", "mailId"]);
        if mid.is_empty() {
            continue;
        }
        let raw_tags = entry.get("tag").or_else(|| entry.get("tags"));
        let mut tags = raw_tags.map(parse_message_tags).unwrap_or_default();
        if tags.is_empty() && raw_tags.is_none_or(Value::is_null) {
            tags.push(fallback_tag.to_owned());
        }
        let size = entry
            .get("size")
            .and_then(Value::as_i64)
            .or_else(|| text_field(entry, &["size"]).parse::<i64>().ok());
        messages.push(RemoteMessage {
            mid,
            message_id: text_field(
                entry,
                &[
                    "messageId",
                    "message-id",
                    "messageID",
                    "headerMessageId",
                    "hmid",
                ],
            ),
            subject: text_field(entry, &["subject"]),
            from: text_field(entry, &["from", "sender"]),
            sent_date: text_field(entry, &["sentDate", "date", "receivedDate"]),
            size,
            tags,
        });
    }
    messages
}

fn list_tags(api: &Api) -> Result<Vec<NeteaseRemoteTag>> {
    let body = json!({"stats": true, "threads": true, "threadSupportTag": true});
    let value = api.call("mbox:listTags", &body)?;
    Ok(parse_tags(&value))
}

fn list_messages(
    api: &Api,
    tag_id: &str,
    fallback: &str,
    start: usize,
) -> Result<(Vec<RemoteMessage>, usize)> {
    let body = json!({
        "fid": 1,
        "start": start,
        "limit": PAGE_SIZE,
        "mode": "count",
        "order": "receivedDate",
        "desc": true,
        "returnTotal": true,
        "summaryWindowSize": PAGE_SIZE,
        "skipLockedFolders": false,
        "mboxa": "",
        "topFirst": true,
        "filterFlags": {},
        "returnTag": true,
        "tag": [tag_id]
    });
    let value = match api.call_json_post("mbox:listMessages", &body) {
        Ok(value) => value,
        Err(error) if !error.contains("会话") && !error.contains("登录") => {
            let mut retry = body.clone();
            if let Some(object) = retry.as_object_mut() {
                object.remove("returnTag");
            }
            api.call_json_post("mbox:listMessages", &retry)?
        }
        Err(error) => return Err(error),
    };
    let total = value
        .get("var")
        .and_then(|value| value.get("total"))
        .or_else(|| value.get("total"))
        .and_then(Value::as_u64)
        .unwrap_or(0) as usize;
    Ok((parse_messages(&value, fallback), total))
}

fn normalized_message_id(value: &str) -> String {
    value
        .trim()
        .trim_start_matches('<')
        .trim_end_matches('>')
        .to_ascii_lowercase()
}

fn sender_address(value: &str) -> String {
    if let Some(start) = value.rfind('<') {
        if let Some(end) = value[start + 1..].find('>') {
            return value[start + 1..start + 1 + end]
                .trim()
                .to_ascii_lowercase();
        }
    }
    value
        .split_whitespace()
        .find(|part| part.contains('@'))
        .unwrap_or(value)
        .trim_matches(['<', '>', ',', '"'])
        .to_ascii_lowercase()
}

fn date_prefix(value: &str) -> String {
    let value = value.trim();
    if value.len() >= 10
        && value.as_bytes().get(4) == Some(&b'-')
        && value.as_bytes().get(7) == Some(&b'-')
    {
        return value[..10].to_owned();
    }
    if let Ok(timestamp) = value.parse::<i64>() {
        let seconds = if timestamp > 10_000_000_000 {
            timestamp / 1000
        } else {
            timestamp
        };
        if let Some(date) = chrono::DateTime::from_timestamp(seconds, 0) {
            return date.format("%Y-%m-%d").to_string();
        }
    }
    String::new()
}

fn lookup_mail(
    db: &Connection,
    account_id: &str,
    message: &RemoteMessage,
) -> Result<Option<String>> {
    let message_id = normalized_message_id(&message.message_id);
    if !message_id.is_empty() {
        let found = db
            .query_row(
                "SELECT id FROM message_listing
                 WHERE account_id=?1 AND (
                   lower(trim(json_extract(data,'$.messageId'),'<>'))=?2 OR
                   lower(trim(json_extract(data,'$.serverMessageId'),'<>'))=?2
                 ) LIMIT 2",
                params![account_id, message_id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(err)?;
        if found.is_some() {
            return Ok(found);
        }
    }
    let subject = message.subject.trim();
    if subject.is_empty() {
        return Ok(None);
    }
    let sender = sender_address(&message.from);
    let date = date_prefix(&message.sent_date);
    let size = message.size.unwrap_or(0);
    let query = |with_size: bool, with_date: bool| -> Result<Option<String>> {
        let mut statement = db
            .prepare(
                "SELECT id FROM message_listing
                 WHERE account_id=?1
                   AND lower(trim(json_extract(data,'$.subject')))=lower(trim(?2))
                   AND (?3=0 OR json_extract(data,'$.size')=?3)
                   AND (?4='' OR instr(lower(json_extract(data,'$.sender')),?4)>0)
                   AND (?5='' OR substr(json_extract(data,'$.date'),1,10)=?5)
                 LIMIT 2",
            )
            .map_err(err)?;
        let rows = statement
            .query_map(
                params![
                    account_id,
                    subject,
                    if with_size { size } else { 0 },
                    sender,
                    if with_date { date.as_str() } else { "" }
                ],
                |row| row.get::<_, String>(0),
            )
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        Ok((rows.len() == 1).then(|| rows[0].clone()))
    };
    let attempts: &[(bool, bool)] = if date.is_empty() {
        &[(true, false), (false, false)]
    } else {
        &[(true, true), (true, false), (false, true), (false, false)]
    };
    for &(with_size, with_date) in attempts {
        if let Some(id) = query(with_size, with_date)? {
            return Ok(Some(id));
        }
    }
    Ok(None)
}

pub fn sync(store: &Store, account: &Account) -> Result<NeteaseTagAccount> {
    if !supported(account) {
        return Err("只有网易邮箱支持网页标签同步".into());
    }
    let session = load_session(&account.id)?;
    let api = Api::new(session.clone())?;
    let mut tags = list_tags(&api)?;
    if tags.len() > MAX_TAGS {
        tags.truncate(MAX_TAGS);
    }
    let tag_names = tags
        .iter()
        .map(|tag| {
            let key = if tag.remote_id.is_empty() {
                tag.name.clone()
            } else {
                tag.remote_id.clone()
            };
            (key, tag.name.clone())
        })
        .collect::<BTreeMap<_, _>>();
    let mut assignments: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut seen_mids = BTreeSet::new();
    let mut fetched = 0usize;
    let mut truncated = false;
    let reader = store.db()?;
    let mut kept = Vec::new();
    for tag in &tags {
        let mut start = 0usize;
        let mut tag_matched = 0u32;
        for _ in 0..MAX_PAGES_PER_TAG {
            if fetched >= MAX_REMOTE_MESSAGES {
                truncated = true;
                break;
            }
            let tag_id = if tag.remote_id.is_empty() {
                tag.name.as_str()
            } else {
                tag.remote_id.as_str()
            };
            let (messages, total) = list_messages(&api, tag_id, &tag.name, start)?;
            if messages.is_empty() {
                break;
            }
            for message in &messages {
                fetched += 1;
                seen_mids.insert(message.mid.clone());
                if let Some(mail_id) = lookup_mail(&reader, &account.id, message)? {
                    tag_matched += 1;
                    let entry = assignments.entry(mail_id).or_default();
                    for raw in &message.tags {
                        let raw = raw.trim();
                        if raw.is_empty() || raw.to_ascii_lowercase().starts_with("%st_") {
                            continue;
                        }
                        match tag_names.get(raw) {
                            Some(name) => {
                                entry.insert(name.clone());
                            }
                            None if raw.starts_with('%') => {}
                            None => {
                                entry.insert(raw.to_owned());
                            }
                        }
                    }
                }
            }
            start += messages.len();
            if messages.len() < PAGE_SIZE || (total > 0 && start >= total) {
                break;
            }
        }
        if tag_matched > 0 {
            kept.push(tag);
        }
        if fetched >= MAX_REMOTE_MESSAGES {
            truncated = true;
            break;
        }
    }
    drop(reader);
    let remote_mail_count = seen_mids.len();
    let matched_mail_count = assignments.len() as u32;
    let timestamp = now();
    let mut db = store.db()?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    tx.execute(
        "UPDATE messages SET data=json_remove(data,'$.remoteTags')
         WHERE account_id=?1 AND json_type(data,'$.remoteTags') IS NOT NULL",
        [&account.id],
    )
    .map_err(err)?;
    tx.execute(
        "DELETE FROM netease_remote_tags WHERE account_id=?1",
        [&account.id],
    )
    .map_err(err)?;
    for tag in &kept {
        tx.execute(
            "INSERT INTO netease_remote_tags(
                account_id,name,remote_id,color,group_name,group_position,
                is_system,is_hidden,position,updated_at
             ) VALUES(?1,?2,?3,?4,?5,?6,?7,?8,?9,?10)",
            params![
                account.id,
                tag.name,
                tag.remote_id,
                tag.color,
                tag.group_name,
                tag.group_position,
                tag.is_system,
                tag.is_hidden,
                tag.position,
                timestamp
            ],
        )
        .map_err(err)?;
    }
    for (mail_id, names) in &assignments {
        let value = serde_json::to_string(names).map_err(err)?;
        tx.execute(
            "UPDATE messages SET data=json_set(data,'$.remoteTags',json(?2)) WHERE id=?1",
            params![mail_id, value],
        )
        .map_err(err)?;
    }
    let status = NeteaseTagAccount {
        account_id: account.id.clone(),
        connected: true,
        base_url: session.base_url,
        last_sync: timestamp,
        last_error: String::new(),
        tag_count: kept.len() as u32,
        remote_mail_count: remote_mail_count as u32,
        matched_mail_count,
        truncated,
    };
    update_status(&tx, &status)?;
    tx.commit().map_err(err)?;
    drop(db);
    let _ = import_local(store);
    Ok(status)
}

fn cookies_from_webview(
    cookies: &[tauri::webview::Cookie<'static>],
    current: &Url,
) -> Vec<StoredCookie> {
    let host = current.host_str().unwrap_or_default().to_ascii_lowercase();
    cookies
        .iter()
        .filter(|cookie| {
            let domain = cookie.domain().unwrap_or_default();
            allowed_host(domain.trim_start_matches('.')) || allowed_host(&host)
        })
        .filter(|cookie| !cookie.name().is_empty() && !cookie.value().is_empty())
        .map(|cookie| StoredCookie {
            host: host.clone(),
            name: cookie.name().into(),
            value: cookie.value().into(),
            domain: cookie.domain().unwrap_or_default().into(),
            path: cookie.path().unwrap_or("/").into(),
            secure: cookie.secure().unwrap_or(false),
        })
        .collect()
}

fn has_sid(cookies: &[StoredCookie], url: &Url) -> bool {
    if url_sid(url).is_some() {
        return true;
    }
    let host = url.host_str().unwrap_or_default();
    cookies.iter().any(|cookie| {
        ["sid", "coremail.sid"]
            .iter()
            .any(|name| cookie.name.eq_ignore_ascii_case(name))
            && !cookie.value.trim().is_empty()
            && cookie_matches(cookie, host, "/")
    })
}

fn base_with_sid(account: &Account, current: &Url, cookies: &[StoredCookie]) -> Result<Url> {
    let mut candidates = Vec::new();
    let host = current.host_str().unwrap_or_default();
    if host.starts_with("mail.")
        || host.contains(".mail.")
        || host.ends_with(".office.163.com")
        || host.ends_with(".qiye.163.com")
        || host.starts_with("vip.")
    {
        candidates.push(current.clone());
    }
    candidates.push(preferred_base(account)?);
    if let Ok(login) = login_url(account) {
        candidates.push(login);
    }
    for url in candidates {
        if !allowed_host(url.host_str().unwrap_or_default()) {
            continue;
        }
        let session = WebSession {
            base_url: url.as_str().to_owned(),
            sid: url_sid(&url).unwrap_or_default(),
            saved_at: String::new(),
            cookies: cookies.to_vec(),
        };
        if !session.sid(&url).is_empty() {
            return Ok(url);
        }
    }
    Err("未找到可用的网易网页会话，请重新登录".into())
}

pub async fn connect(
    app: &tauri::AppHandle,
    store: &Store,
    account: &Account,
) -> Result<NeteaseTagAccount> {
    use tauri::Manager;
    let url = login_url(account)?;
    let label = format!("netease-login-{}", account.id);
    if let Some(window) = app.get_webview_window(&label) {
        let _ = window.close();
    }
    let title = crate::interface_language::text(
        &store.interface_language()?,
        "account.neteaseTags.loginWindow",
    );
    let window =
        tauri::WebviewWindowBuilder::new(app, label.clone(), tauri::WebviewUrl::External(url))
            .title(title)
            .inner_size(560.0, 780.0)
            .min_inner_size(420.0, 560.0)
            .build()
            .map_err(|_| "无法打开网易邮箱登录窗口".to_string())?;
    let deadline = std::time::Instant::now() + Duration::from_secs(600);
    loop {
        if app.get_webview_window(&label).is_none() {
            return Err("已取消网易网页登录".into());
        }
        if std::time::Instant::now() > deadline {
            let _ = window.close();
            return Err("等待网易网页登录超时，请重试".into());
        }
        let current = window
            .url()
            .ok()
            .filter(|url| url.scheme() == "https")
            .unwrap_or_else(|| {
                preferred_base(account)
                    .unwrap_or_else(|_| Url::parse("https://mail.163.com/").unwrap())
            });
        let cookies = window
            .cookies()
            .map(|cookies| cookies_from_webview(&cookies, &current))
            .unwrap_or_default();
        if has_sid(&cookies, &current) {
            let base = base_with_sid(account, &current, &cookies)?;
            let session = WebSession {
                base_url: base.as_str().to_owned(),
                sid: url_sid(&current)
                    .or_else(|| url_sid(&base))
                    .unwrap_or_default(),
                saved_at: now(),
                cookies,
            };
            store_session(&account.id, &session)?;
            let status = NeteaseTagAccount {
                account_id: account.id.clone(),
                connected: true,
                base_url: session.base_url.clone(),
                ..Default::default()
            };
            update_status(&store.db()?, &status)?;
            let _ = window.close();
            return Ok(status);
        }
        tokio::time::sleep(Duration::from_millis(800)).await;
    }
}

pub fn mark_sync_error(store: &Store, account_id: &str, message: &str) {
    let _ = set_error(store, account_id, message);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_tag_pairs_and_objects() {
        let tags = parse_tags(&json!({
            "var": [
                ["项目", {"color": "#12ab34", "show": true, "sys": false}],
                {"name": "客户", "color": "ff0000", "hidden": true}
            ]
        }));
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].name, "项目");
        assert_eq!(tags[0].color, "#12AB34");
        assert!(!tags[0].is_hidden);
        assert_eq!(tags[1].color, "#FF0000");
        assert!(tags[1].is_hidden);
    }

    #[test]
    fn parses_nested_tag_list_and_does_not_invent_tags_for_empty_arrays() {
        let tags = parse_tags(&json!({"var": {"tags": [{"name": "跟进", "color": "00aa00"}]}}));
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].name, "跟进");
        let messages = parse_messages(
            &json!({"var": [{"id": "1", "subject": "无标签", "tag": []}]}),
            "当前标签",
        );
        assert!(messages[0].tags.is_empty());
    }

    #[test]
    fn parses_single_quoted_js_responses() {
        let value =
            parse_body("{\n'code':'S_OK',\n'var':[['项目',{'color':'#12ab34','show':true}],],\n}")
                .unwrap();
        assert_eq!(value["code"], "S_OK");
        let tags = parse_tags(&value);
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].name, "项目");
        assert_eq!(tags[0].color, "#12AB34");
        let error = parse_body("{'code':'FA_SECURITY'}").unwrap();
        assert_eq!(error["code"], "FA_SECURITY");
        let quoted = parse_body(r#"{"name":"O'Neil","quote":"a\"b"}"#).unwrap();
        assert_eq!(quoted["name"], "O'Neil");
        assert_eq!(quoted["quote"], "a\"b");
    }

    #[test]
    fn parses_js6_xml_tags_groups_and_placeholders() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<result><code>S_OK</code><array name="var">
<array><string>%st_n_19_09%</string><null /></array>
<array><string>gpt</string><object><int name="color">0</int></object></array>
<array><string>%TS-G-COMMON-类型%</string><object>
<string name="alias">类型</string><string name="id">%TS-G-COMMON-类型%</string>
<boolean name="multi">true</boolean><int name="sort">1</int></object></array>
<array><string>%TS-TAG-COMMON-账单%</string><object>
<string name="alias">账单</string><string name="group">%TS-G-COMMON-类型%</string>
<string name="id">%TS-TAG-COMMON-账单%</string><string name="realColor">#9E8A77</string>
<int name="sort">1</int></object></array>
</array></result>"#;
        let value = parse_body(xml).unwrap();
        assert_eq!(value["code"], "S_OK");
        let tags = parse_tags(&value);
        assert_eq!(tags.len(), 2);
        assert_eq!(tags[0].name, "gpt");
        assert_eq!(tags[0].group_name, "");
        assert_eq!(tags[1].name, "账单");
        assert_eq!(tags[1].remote_id, "%TS-TAG-COMMON-账单%");
        assert_eq!(tags[1].group_name, "类型");
        assert_eq!(tags[1].group_position, 1);
        assert_eq!(tags[1].color, "#9E8A77");
    }

    #[test]
    fn parses_enterprise_js6_tag_without_a_group() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<result><code>S_OK</code><array name="var"><array><string>测试标签</string><object>
<int name="color">8</int><int name="groupId">0</int><int name="show">1</int>
<int name="sort">0</int><boolean name="sys">false</boolean>
</object></array></array></result>"#;
        let tags = parse_tags(&parse_body(xml).unwrap());
        assert_eq!(tags.len(), 1);
        assert_eq!(tags[0].name, "测试标签");
        assert_eq!(tags[0].group_name, "");
        assert_eq!(tags[0].color, "");
    }

    #[test]
    fn selects_the_js6_api_for_webmail_sessions() {
        assert_eq!(
            api_style("https://mail.qiye.163.com/js6/main.jsp?sid=x").unwrap(),
            ApiStyle::Js6Form
        );
        assert_eq!(
            api_style("https://mail.163.com/js6/main.jsp?sid=x").unwrap(),
            ApiStyle::Js6Form
        );
        assert_eq!(
            api_style("https://mail.qiye.163.com/coremail/main.jsp").unwrap(),
            ApiStyle::CoreMailJson
        );
    }

    #[test]
    fn matches_mail_when_the_server_size_differs() {
        let db = Connection::open_in_memory().unwrap();
        db.execute_batch(
            "CREATE TABLE message_listing(id TEXT PRIMARY KEY, account_id TEXT, data TEXT);",
        )
        .unwrap();
        db.execute(
            "INSERT INTO message_listing(id,account_id,data) VALUES(?1,?2,?3)",
            params![
                "mail-1",
                "account-1",
                json!({
                    "subject": "按照指引，开启您的团队办公之旅吧！",
                    "sender": "网易企业邮箱 <no-reply@example.com>",
                    "date": "2026-11-29T22:25:24",
                    "size": 17734
                })
                .to_string()
            ],
        )
        .unwrap();
        let remote = RemoteMessage {
            mid: "remote-1".into(),
            message_id: String::new(),
            subject: "按照指引，开启您的团队办公之旅吧！".into(),
            from: "网易企业邮箱 <no-reply@example.com>".into(),
            sent_date: "2026-11-29 22:25:24".into(),
            size: Some(17732),
            tags: vec!["测试标签".into()],
        };
        assert_eq!(
            lookup_mail(&db, "account-1", &remote).unwrap(),
            Some("mail-1".into())
        );
    }

    #[test]
    fn parses_js6_xml_messages_and_empty_tag_results() {
        let xml = r#"<?xml version="1.0" encoding="UTF-8"?>
<result><code>S_OK</code><object name="var"><int name="total">2</int>
<array name="messages">
<object><string name="id">mid-1</string><string name="subject">发票</string>
<string name="hmid">&lt;a@example.com&gt;</string>
<array name="tag"><string>%st_n_19_09%</string><string>gpt</string></array></object>
</array></object></result>"#;
        let messages = parse_messages(&parse_body(xml).unwrap(), "gpt");
        assert_eq!(messages.len(), 1);
        assert_eq!(messages[0].mid, "mid-1");
        assert_eq!(messages[0].message_id, "<a@example.com>");
        assert_eq!(messages[0].tags, vec!["%st_n_19_09%", "gpt"]);

        let empty = parse_body(
            r#"<result><code>S_OK</code><object name="var"><int name="total">0</int></object></result>"#,
        )
        .unwrap();
        assert!(parse_messages(&empty, "账单").is_empty());
    }

    #[test]
    fn login_base_prefers_the_host_that_owns_the_sid_cookie() {
        let account: Account = serde_json::from_value(json!({
            "id": "a", "name": "企业邮", "email": "user@example.com",
            "provider": "neteaseWork", "protocol": "imap",
            "incomingHost": "imap.qiye.163.com", "incomingPort": 993,
            "incomingTls": "tls", "smtpHost": "smtp.qiye.163.com", "smtpPort": 465,
            "smtpTls": "tls", "username": "user@example.com",
            "smtpUsername": "user@example.com", "auth": "password", "enabled": true
        }))
        .unwrap();
        let current = Url::parse("https://lingxi.office.163.com/webmail/").unwrap();
        let cookies = vec![StoredCookie {
            host: "lingxi.office.163.com".into(),
            name: "Coremail.sid".into(),
            value: "secret".into(),
            domain: ".office.163.com".into(),
            path: "/".into(),
            secure: true,
        }];
        let base = base_with_sid(&account, &current, &cookies).unwrap();
        assert_eq!(base.host_str(), Some("lingxi.office.163.com"));
    }

    #[test]
    fn parses_tagged_messages_and_uses_fallback_tag() {
        let messages = parse_messages(
            &json!({
                "var": {
                    "total": 2,
                    "messages": [
                        {"id": "mid-1", "subject": "发票", "from": "A <a@example.com>",
                         "sentDate": "2026-11-30 10:00:00", "size": 1234,
                         "tag": ["项目"]},
                        {"id": 2, "subject": "账单", "sentDate": 1764468000, "size": "99"}
                    ]
                }
            }),
            "客户",
        );
        assert_eq!(messages.len(), 2);
        assert_eq!(messages[0].tags, vec!["项目"]);
        assert_eq!(messages[1].mid, "2");
        assert_eq!(messages[1].tags, vec!["客户"]);
        assert_eq!(messages[1].size, Some(99));
    }

    #[test]
    fn cookie_header_and_sid_only_use_matching_domain_and_path() {
        let session = WebSession {
            base_url: "https://mail.qiye.163.com/".into(),
            sid: String::new(),
            saved_at: String::new(),
            cookies: vec![
                StoredCookie {
                    host: "lingxi.office.163.com".into(),
                    name: "Coremail.sid".into(),
                    value: "secret".into(),
                    domain: ".qiye.163.com".into(),
                    path: "/".into(),
                    secure: true,
                },
                StoredCookie {
                    host: "mail.example.com".into(),
                    name: "other".into(),
                    value: "nope".into(),
                    domain: ".example.com".into(),
                    path: "/".into(),
                    secure: true,
                },
            ],
        };
        let url = Url::parse("https://mail.qiye.163.com/coremail/s/json").unwrap();
        assert_eq!(session.sid(&url), "secret");
        assert_eq!(session.cookie_header(&url), "Coremail.sid=secret");
    }

    #[test]
    fn sender_and_date_normalization_are_conservative() {
        assert_eq!(
            sender_address("Name <User@Example.com>"),
            "user@example.com"
        );
        assert_eq!(sender_address("user@example.com"), "user@example.com");
        assert_eq!(date_prefix("2026-11-30 10:00:00"), "2026-11-30");
        assert_eq!(date_prefix("1764468000000"), "2025-11-30");
    }

    #[test]
    fn plugin_imports_only_tags_with_mail_and_cleans_up() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().into()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        store
            .ingest(
                &account,
                "INBOX",
                "plugin-mail",
                &crate::tests::raw(),
                false,
            )
            .unwrap();
        let mail = store
            .snapshot(&crate::tests::query())
            .unwrap()
            .messages
            .remove(0);
        store.create_mail_tag("手工标签").unwrap();
        {
            let db = store.db().unwrap();
            db.execute(
                "INSERT INTO netease_tag_accounts(account_id,base_url)
                 VALUES(?1,?2)",
                params![account.id, "https://mail.163.com/"],
            )
            .unwrap();
            for (name, position) in [("gpt", 0), ("空标签", 1), ("手工标签", 2)] {
                db.execute(
                    "INSERT INTO netease_remote_tags(account_id,name,position)
                     VALUES(?1,?2,?3)",
                    params![account.id, name, position],
                )
                .unwrap();
            }
            db.execute(
                "UPDATE messages SET data=json_set(data,'$.remoteTags',json(?2))
                 WHERE id=?1",
                params![mail.id, r#"["gpt","手工标签"]"#],
            )
            .unwrap();
        }

        let state = set_local_sync(&store, true).unwrap();
        assert_eq!(state.imported_tag_count, 2);
        let snapshot = store.snapshot(&crate::tests::query()).unwrap();
        assert!(snapshot.tags.iter().any(|tag| tag == "gpt"));
        assert!(snapshot.tags.iter().any(|tag| tag == "手工标签"));
        assert!(!snapshot.tags.iter().any(|tag| tag == "空标签"));
        assert!(snapshot.messages[0].tags.iter().any(|tag| tag == "gpt"));

        let state = set_plugin(&store, false).unwrap();
        assert!(!state.enabled);
        assert!(!state.local_sync);
        assert_eq!(state.connected_accounts, 1);
        let snapshot = store.snapshot(&crate::tests::query()).unwrap();
        assert!(!snapshot.tags.iter().any(|tag| tag == "gpt"));
        assert!(snapshot.tags.iter().any(|tag| tag == "手工标签"));
        assert!(!snapshot.messages[0].tags.iter().any(|tag| tag == "gpt"));
    }
}
