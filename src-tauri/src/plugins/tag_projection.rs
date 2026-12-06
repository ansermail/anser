//! Converts an external provider's tagged-message evidence to local projections.
use super::Result;
use crate::models::err;
use rusqlite::{params, Connection};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

const MAX_TAGS: usize = 256;
const MAX_MESSAGES: usize = 4000;
const INVALID: &str = "plugin.invalidResult";

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(crate) struct Tag {
    pub name: String,
    remote_id: String,
    pub color: String,
    pub group_name: String,
    pub group_position: i64,
    pub is_system: bool,
    pub is_hidden: bool,
    pub position: i64,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Message {
    message_id: String,
    subject: String,
    sender: String,
    date: String,
    size: Option<i64>,
    tag_ids: BTreeSet<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub(super) struct Output {
    tags: Vec<Tag>,
    messages: Vec<Message>,
    truncated: bool,
}

#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Counts {
    pub tag_count: usize,
    pub matched_tag_count: usize,
    pub remote_mail_count: usize,
    pub matched_mail_count: usize,
    pub truncated: bool,
}

pub(super) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS plugin_tag_catalog(
            plugin_id TEXT NOT NULL, account_id TEXT NOT NULL, tag_id TEXT NOT NULL,
            data TEXT NOT NULL, PRIMARY KEY(plugin_id,account_id,tag_id)
         );
         CREATE TABLE IF NOT EXISTS plugin_tag_links(
            plugin_id TEXT NOT NULL, account_id TEXT NOT NULL, mail_id TEXT NOT NULL,
            tag_id TEXT NOT NULL, PRIMARY KEY(plugin_id,account_id,mail_id,tag_id)
         );
         CREATE INDEX IF NOT EXISTS plugin_tag_links_mail ON plugin_tag_links(mail_id);
         CREATE INDEX IF NOT EXISTS plugin_tag_links_projection
            ON plugin_tag_links(plugin_id,account_id,tag_id);
         CREATE TABLE IF NOT EXISTS plugin_tag_local_options(
            plugin_id TEXT PRIMARY KEY, enabled INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS plugin_tag_local_owned(
            mail_id TEXT NOT NULL, name TEXT NOT NULL COLLATE NOCASE, PRIMARY KEY(mail_id,name)
         );
         CREATE TRIGGER IF NOT EXISTS plugin_tag_message_delete AFTER DELETE ON messages
         BEGIN
            DELETE FROM plugin_tag_links WHERE mail_id=OLD.id;
            DELETE FROM plugin_tag_local_owned WHERE mail_id=OLD.id;
         END;",
    )
    .map_err(err)
}

fn valid_field(value: &str, max: usize) -> bool {
    value.len() <= max && !value.chars().any(char::is_control)
}

fn valid_tag_id(value: &str) -> bool {
    !value.is_empty() && valid_field(value, 256)
}

impl Output {
    fn validate(&self) -> Result<()> {
        if self.tags.len() > MAX_TAGS || self.messages.len() > MAX_MESSAGES {
            return Err(INVALID.into());
        }
        let mut ids = BTreeSet::new();
        if !self.tags.iter().all(|tag| {
            (tag.color.is_empty()
                || (tag.color.len() == 7
                    && tag.color.starts_with('#')
                    && tag.color[1..].bytes().all(|c| c.is_ascii_hexdigit())))
                && valid_field(&tag.group_name, 256)
                && valid_tag_id(&tag.remote_id)
                && valid_field(&tag.name, 256)
                && !tag.name.trim().is_empty()
                && ids.insert(&tag.remote_id)
        }) || !self.messages.iter().all(|mail| {
            valid_field(&mail.message_id, 1024)
                && valid_field(&mail.subject, 4096)
                && valid_field(&mail.sender, 1024)
                && valid_field(&mail.date, 128)
                && mail.tag_ids.len() <= MAX_TAGS
                && mail.tag_ids.iter().all(|id| valid_tag_id(id))
        }) {
            return Err(INVALID.into());
        }
        Ok(())
    }
}

fn sender_address(value: &str) -> String {
    let value = value
        .rsplit_once('<')
        .and_then(|(_, value)| value.split_once('>').map(|(value, _)| value))
        .unwrap_or(value);
    value.trim().to_ascii_lowercase()
}

fn date_prefix(value: &str) -> String {
    let value = value.trim();
    let bytes = value.as_bytes();
    if bytes.get(4) == Some(&b'-') && bytes.get(7) == Some(&b'-') {
        if let Some(date) = value.get(..10) {
            if chrono::NaiveDate::parse_from_str(date, "%Y-%m-%d").is_ok() {
                return date.to_owned();
            }
        }
    }
    value
        .parse::<i64>()
        .ok()
        .and_then(|time| {
            chrono::DateTime::from_timestamp(
                if time > 10_000_000_000 {
                    time / 1000
                } else {
                    time
                },
                0,
            )
        })
        .map(|date| date.format("%Y-%m-%d").to_string())
        .unwrap_or_default()
}

fn match_mail(db: &Connection, account: &str, message: &Message) -> Result<Option<String>> {
    let message_id = message
        .message_id
        .trim()
        .trim_matches(['<', '>'])
        .to_ascii_lowercase();
    if !message_id.is_empty() {
        let mut query = db
            .prepare_cached(
                "SELECT id FROM message_listing WHERE account_id=?1 AND (
                lower(trim(json_extract(data,'$.messageId'),'<>'))=?2
                OR lower(trim(json_extract(data,'$.serverMessageId'),'<>'))=?2
             ) LIMIT 2",
            )
            .map_err(err)?;
        let matches = query
            .query_map(params![account, message_id], |row| row.get(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<String>, _>>()
            .map_err(err)?;
        if !matches.is_empty() {
            return Ok((matches.len() == 1).then(|| matches[0].clone()));
        }
    }
    let subject = message.subject.trim();
    let sender = sender_address(&message.sender);
    let date = date_prefix(&message.date);
    if subject.is_empty() || !sender.contains('@') || date.is_empty() {
        return Ok(None);
    }
    let mut query = db
        .prepare_cached(
            "SELECT id, json_extract(data,'$.sender'), json_extract(data,'$.size')
         FROM message_listing WHERE account_id=?1
         AND trim(json_extract(data,'$.subject'))=?2 COLLATE NOCASE
         AND substr(json_extract(data,'$.date'),1,10)=?3 LIMIT 100",
        )
        .map_err(err)?;
    let rows = query
        .query_map(params![account, subject, date], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, i64>(2)?,
            ))
        })
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    if rows.len() >= 100 {
        return Ok(None);
    }
    let candidates: Vec<_> = rows
        .iter()
        .filter(|(_, candidate, _)| sender_address(candidate) == sender)
        .collect();
    let sized: Vec<_> = candidates
        .iter()
        .filter(|(_, _, size)| Some(*size) == message.size)
        .collect();
    if sized.len() == 1 {
        return Ok(Some(sized[0].0.clone()));
    }
    Ok((candidates.len() == 1).then(|| candidates[0].0.clone()))
}

pub(super) struct Matched {
    tags: BTreeMap<String, Tag>,
    links: BTreeMap<String, BTreeSet<String>>,
    pub(super) counts: Counts,
}

pub(super) fn match_output(db: &Connection, account: &str, output: Output) -> Result<Matched> {
    output.validate()?;
    let tags: BTreeMap<_, _> = output
        .tags
        .into_iter()
        .map(|tag| (tag.remote_id.clone(), tag))
        .collect();
    let mut links = BTreeMap::<String, BTreeSet<String>>::new();
    let remote_mail_count = output.messages.len();
    for message in output.messages {
        let Some(id) = match_mail(db, account, &message)? else {
            continue;
        };
        let tag_ids = message
            .tag_ids
            .into_iter()
            .filter(|tag_id| tags.contains_key(tag_id));
        links.entry(id).or_default().extend(tag_ids);
    }
    links.retain(|_, tag_ids| !tag_ids.is_empty());
    let used: BTreeSet<_> = links.values().flatten().collect();
    let counts = Counts {
        tag_count: tags.len(),
        matched_tag_count: used.len(),
        remote_mail_count,
        matched_mail_count: links.len(),
        truncated: output.truncated,
    };
    Ok(Matched {
        tags,
        links,
        counts,
    })
}

fn affected(db: &Connection, plugin: &str, account: Option<&str>) -> Result<BTreeSet<String>> {
    let mut query = db.prepare(
        "SELECT DISTINCT mail_id FROM plugin_tag_links WHERE plugin_id=?1 AND (?2 IS NULL OR account_id=?2)",
    ).map_err(err)?;
    let rows = query
        .query_map(params![plugin, account], |row| row.get(0))
        .map_err(err)?
        .collect::<std::result::Result<BTreeSet<_>, _>>()
        .map_err(err)?;
    Ok(rows)
}

fn rebuild(db: &Connection, changed: BTreeSet<String>) -> Result<()> {
    let mut read = db
        .prepare_cached(
            "SELECT DISTINCT json_extract(t.data,'$.name')
         FROM plugin_tag_links l
         JOIN plugin_tag_catalog t USING(plugin_id,account_id,tag_id)
         JOIN plugin_synced_tag_accounts a ON a.plugin_id=l.plugin_id AND a.account_id=l.account_id
         JOIN desktop_plugin_runtime p ON p.id=l.plugin_id
         WHERE l.mail_id=?1 AND p.enabled=1
         AND p.contribution='webTagProvider'
         ORDER BY 1 COLLATE NOCASE",
        )
        .map_err(err)?;
    let mut write = db
        .prepare_cached(
            "UPDATE messages SET data=json_set(data,'$.remoteTags',json(?2))
         WHERE id=?1 AND COALESCE(json_extract(data,'$.remoteTags'),'[]')<>?2",
        )
        .map_err(err)?;
    for id in changed {
        let names = read
            .query_map([&id], |row| row.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let names = serde_json::to_string(&names).map_err(err)?;
        write.execute(params![id, names]).map_err(err)?;
    }
    Ok(())
}

pub(super) fn repair_unconfirmed_visibility(db: &Connection) -> Result<()> {
    let tx = db.unchecked_transaction().map_err(err)?;
    let inserted = tx.execute(
        "INSERT OR IGNORE INTO plugin_storage_migrations(name) VALUES('hide-unconfirmed-web-tags')",
        [],
    ).map_err(err)?;
    if inserted != 0 {
        let mut query = tx.prepare(
            "SELECT DISTINCT l.mail_id FROM plugin_tag_links l
             LEFT JOIN plugin_synced_tag_accounts a ON a.plugin_id=l.plugin_id AND a.account_id=l.account_id
             WHERE a.plugin_id IS NULL",
        ).map_err(err)?;
        let affected = query
            .query_map([], |row| row.get(0))
            .map_err(err)?
            .collect::<std::result::Result<BTreeSet<_>, _>>()
            .map_err(err)?;
        drop(query);
        rebuild(&tx, affected)?;
    }
    tx.commit().map_err(err)
}

pub(super) fn refresh(db: &Connection, plugin: &str) -> Result<()> {
    rebuild(db, affected(db, plugin, None)?)
}

pub(super) fn replace(
    db: &Connection,
    plugin: &str,
    account: &str,
    matched: Matched,
) -> Result<Counts> {
    let mut changed = affected(db, plugin, Some(account))?;
    db.execute(
        "DELETE FROM plugin_tag_links WHERE plugin_id=?1 AND account_id=?2",
        params![plugin, account],
    )
    .map_err(err)?;
    db.execute(
        "DELETE FROM plugin_tag_catalog WHERE plugin_id=?1 AND account_id=?2",
        params![plugin, account],
    )
    .map_err(err)?;
    for (id, tag) in matched.tags {
        let data = serde_json::to_string(&tag).map_err(err)?;
        db.execute(
            "INSERT INTO plugin_tag_catalog(plugin_id,account_id,tag_id,data) VALUES(?1,?2,?3,?4)",
            params![plugin, account, id, data],
        )
        .map_err(err)?;
    }
    for (mail, ids) in matched.links {
        for id in ids {
            db.execute(
                "INSERT INTO plugin_tag_links(plugin_id,account_id,mail_id,tag_id)
                SELECT ?1,?2,id,?4 FROM messages WHERE id=?3 AND account_id=?2",
                params![plugin, account, mail, id],
            )
            .map_err(err)?;
        }
        changed.insert(mail);
    }
    rebuild_local(db, &changed)?;
    rebuild(db, changed)?;
    Ok(matched.counts)
}

pub(super) fn clear_account(db: &Connection, plugin: &str, account: &str) -> Result<()> {
    let changed = affected(db, plugin, Some(account))?;
    db.execute(
        "DELETE FROM plugin_tag_links WHERE plugin_id=?1 AND account_id=?2",
        params![plugin, account],
    )
    .map_err(err)?;
    db.execute(
        "DELETE FROM plugin_tag_catalog WHERE plugin_id=?1 AND account_id=?2",
        params![plugin, account],
    )
    .map_err(err)?;
    rebuild_local(db, &changed)?;
    rebuild(db, changed)
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct CatalogTag {
    pub(crate) account_id: String,
    pub(crate) plugin_id: String,
    #[serde(flatten)]
    pub(crate) tag: Tag,
}

pub(crate) fn catalog(db: &Connection) -> Result<Vec<CatalogTag>> {
    let mut query = db
        .prepare(
            "SELECT c.plugin_id,c.account_id,c.data FROM plugin_tag_catalog c
        JOIN plugin_synced_tag_accounts a ON a.plugin_id=c.plugin_id AND a.account_id=c.account_id
        JOIN desktop_plugin_runtime p ON p.id=c.plugin_id WHERE p.enabled=1
        AND p.contribution='webTagProvider'
        AND EXISTS(
            SELECT 1 FROM plugin_tag_links l
            WHERE l.plugin_id=c.plugin_id AND l.account_id=c.account_id AND l.tag_id=c.tag_id
        )
        ORDER BY c.plugin_id,c.account_id,c.tag_id",
        )
        .map_err(err)?;
    let rows = query
        .query_map([], |row| {
            Ok((row.get(0)?, row.get(1)?, row.get::<_, String>(2)?))
        })
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    rows.into_iter()
        .map(|(plugin_id, account_id, data)| {
            Ok(CatalogTag {
                account_id,
                plugin_id,
                tag: serde_json::from_str(&data).map_err(err)?,
            })
        })
        .collect()
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct TagStatus {
    pub id: String,
    pub name: String,
    pub color: String,
    pub group_name: String,
    pub matched_mail_count: usize,
}

pub(super) fn tag_statuses(db: &Connection, plugin: &str, account: &str) -> Result<Vec<TagStatus>> {
    let mut query = db
        .prepare(
            "SELECT c.tag_id,c.data,
                (SELECT COUNT(DISTINCT l.mail_id) FROM plugin_tag_links l
                 WHERE l.plugin_id=c.plugin_id AND l.account_id=c.account_id
                 AND l.tag_id=c.tag_id)
             FROM plugin_tag_catalog c
             WHERE c.plugin_id=?1 AND c.account_id=?2",
        )
        .map_err(err)?;
    let rows = query
        .query_map(params![plugin, account], |row| {
            Ok((
                row.get::<_, String>(0)?,
                row.get::<_, String>(1)?,
                row.get::<_, usize>(2)?,
            ))
        })
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    let mut tags = rows
        .into_iter()
        .map(|(id, data, matched_mail_count)| {
            let tag: Tag = serde_json::from_str(&data).map_err(err)?;
            Ok((
                tag.group_position,
                tag.position,
                TagStatus {
                    id,
                    name: tag.name,
                    color: tag.color,
                    group_name: tag.group_name,
                    matched_mail_count,
                },
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    tags.sort_by(
        |(group_a, position_a, tag_a), (group_b, position_b, tag_b)| {
            group_a
                .cmp(group_b)
                .then(position_a.cmp(position_b))
                .then_with(|| tag_a.name.to_lowercase().cmp(&tag_b.name.to_lowercase()))
        },
    );
    Ok(tags.into_iter().map(|(_, _, tag)| tag).collect::<Vec<_>>())
}

pub(super) fn local_enabled(db: &Connection, plugin: &str) -> Result<bool> {
    db.query_row(
        "SELECT COALESCE((SELECT enabled FROM plugin_tag_local_options WHERE plugin_id=?1),0)",
        [plugin],
        |row| row.get(0),
    )
    .map_err(err)
}

pub(super) fn set_local(db: &Connection, plugin: &str, enabled: bool) -> Result<()> {
    db.execute(
        "INSERT INTO plugin_tag_local_options(plugin_id,enabled) VALUES(?1,?2)
         ON CONFLICT(plugin_id) DO UPDATE SET enabled=excluded.enabled",
        params![plugin, enabled],
    )
    .map_err(err)?;
    rebuild_local(db, &affected(db, plugin, None)?)
}

fn rebuild_local(db: &Connection, changed: &BTreeSet<String>) -> Result<()> {
    use rusqlite::OptionalExtension;
    let mut names = db
        .prepare_cached(
            "SELECT DISTINCT json_extract(t.data,'$.name') FROM plugin_tag_links l
         JOIN plugin_tag_catalog t USING(plugin_id,account_id,tag_id)
         JOIN plugin_synced_tag_accounts a ON a.plugin_id=l.plugin_id AND a.account_id=l.account_id
         JOIN plugin_tag_local_options o ON o.plugin_id=l.plugin_id
         WHERE l.mail_id=?1 AND o.enabled=1 AND COALESCE(json_extract(t.data,'$.isHidden'),0)=0",
        )
        .map_err(err)?;
    let mut read_owned = db
        .prepare_cached("SELECT name FROM plugin_tag_local_owned WHERE mail_id=?1")
        .map_err(err)?;
    let mut position: i64 = db
        .query_row(
            "SELECT COALESCE(MAX(position),-1)+1 FROM mail_tags",
            [],
            |row| row.get(0),
        )
        .map_err(err)?;
    for id in changed {
        let desired = names
            .query_map([id], |row| row.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?
            .into_iter()
            .filter_map(|name| crate::mail_tags::validated_name(&name).ok())
            .map(|name| (name.to_ascii_lowercase(), name))
            .collect::<BTreeMap<_, _>>();
        let owned = read_owned
            .query_map([id], |row| row.get::<_, String>(0))
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let data: Option<String> = db
            .query_row(
                "SELECT COALESCE(json_extract(data,'$.tags'),'[]') FROM messages WHERE id=?1",
                [id],
                |row| row.get(0),
            )
            .optional()
            .map_err(err)?;
        let Some(data) = data else {
            continue;
        };
        let mut current: Vec<String> = serde_json::from_str(&data).map_err(err)?;
        for name in owned {
            if !desired.contains_key(&name.to_ascii_lowercase()) {
                current.retain(|tag| !tag.eq_ignore_ascii_case(&name));
                db.execute(
                    "DELETE FROM plugin_tag_local_owned WHERE mail_id=?1 AND name=?2",
                    params![id, name],
                )
                .map_err(err)?;
            }
        }
        for name in desired.values() {
            let existing: Option<String> = db
                .query_row("SELECT name FROM mail_tags WHERE name=?1", [name], |row| {
                    row.get(0)
                })
                .optional()
                .map_err(err)?;
            let canonical = if let Some(existing) = existing {
                existing
            } else {
                db.execute(
                    "INSERT INTO mail_tags(name,position) VALUES(?1,?2)",
                    params![name, position],
                )
                .map_err(err)?;
                position += 1;
                name.clone()
            };
            if !current
                .iter()
                .any(|tag| tag.eq_ignore_ascii_case(&canonical))
            {
                db.execute("INSERT INTO plugin_tag_local_owned(mail_id,name) VALUES(?1,?2) ON CONFLICT(mail_id,name) DO NOTHING", params![id,canonical]).map_err(err)?;
                current.push(canonical);
            }
        }
        let updated = serde_json::to_string(&current).map_err(err)?;
        if data != updated {
            db.execute(
                "UPDATE messages SET data=json_set(data,'$.tags',json(?2)) WHERE id=?1",
                params![id, updated],
            )
            .map_err(err)?;
        }
    }
    // A catalog name may be an existing target for a filter rule. Keep names
    // once created, even when the plugin's derived message assignments go away.
    Ok(())
}
