use crate::{models::*, store::Store};
use rusqlite::OptionalExtension;
use std::{
    collections::{HashMap, HashSet},
    sync::Arc,
};

#[derive(Clone, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct Link {
    id: String,
    account_id: String,
    #[serde(default)]
    message_id: String,
    #[serde(default)]
    server_message_id: String,
    #[serde(default)]
    in_reply_to: Vec<String>,
    #[serde(default)]
    references: Vec<String>,
    trashed: bool,
}
pub struct Index {
    pub roots: HashMap<String, String>,
    pub counts: HashMap<(String, bool), usize>,
}
fn chronological(a: &Mail, b: &Mail) -> std::cmp::Ordering {
    let instant = |mail: &Mail| chrono::DateTime::parse_from_rfc3339(&mail.date).ok();
    match (instant(a), instant(b)) {
        (Some(a), Some(b)) => a.cmp(&b),
        (Some(_), None) => std::cmp::Ordering::Less,
        (None, Some(_)) => std::cmp::Ordering::Greater,
        (None, None) => std::cmp::Ordering::Equal,
    }
    .then(a.id.cmp(&b.id))
}
fn root(parents: &mut [usize], mut i: usize) -> usize {
    while parents[i] != i {
        parents[i] = parents[parents[i]];
        i = parents[i];
    }
    i
}
fn index(links: &[Link]) -> Index {
    let mut parents: Vec<_> = (0..links.len()).collect();
    let mut owners = HashMap::new();
    for (i, link) in links.iter().enumerate() {
        for token in std::iter::once(&link.message_id)
            .chain(std::iter::once(&link.server_message_id))
            .chain(&link.in_reply_to)
            .chain(&link.references)
            .filter(|t| !t.is_empty())
        {
            // Missing ancestors are still valid shared links. Account IDs form
            // part of the key, even when two mailboxes receive the same MIME.
            let key = (link.account_id.clone(), token.clone());
            if let Some(&other) = owners.get(&key) {
                let a = root(&mut parents, i);
                let b = root(&mut parents, other);
                parents[a] = b;
            } else {
                owners.insert(key, i);
            }
        }
    }
    let mut names: HashMap<usize, String> = HashMap::new();
    for (i, link) in links.iter().enumerate() {
        let group = root(&mut parents, i);
        let name = names.entry(group).or_insert_with(|| link.id.clone());
        if link.id < *name {
            *name = link.id.clone();
        }
    }
    let mut roots = HashMap::new();
    let mut counts = HashMap::new();
    let mut seen = HashSet::new();
    for (i, link) in links.iter().enumerate() {
        let name = names[&root(&mut parents, i)].clone();
        roots.insert(link.id.clone(), name.clone());
        let identity = if !link.server_message_id.is_empty() {
            link.server_message_id.clone()
        } else if link.message_id.is_empty() {
            format!("local:{}", link.id)
        } else {
            link.message_id.clone()
        };
        if seen.insert((name.clone(), link.trashed, identity)) {
            *counts.entry((name, link.trashed)).or_insert(0) += 1;
        }
    }
    Index { roots, counts }
}
pub fn summaries(messages: Vec<Mail>, index: &Index) -> Vec<Mail> {
    let mut positions = HashMap::new();
    let mut out: Vec<Mail> = Vec::new();
    for mut mail in messages {
        let key = index.roots.get(&mail.id).unwrap_or(&mail.id).clone();
        if let Some(&i) = positions.get(&key) {
            let previous: &mut Mail = &mut out[i];
            previous.is_read &= mail.is_read;
            previous.starred |= mail.starred;
            previous.has_attachments |= mail.has_attachments;
        } else {
            positions.insert(key.clone(), out.len());
            mail.conversation_count = *index.counts.get(&(key.clone(), mail.trashed)).unwrap_or(&1);
            mail.conversation_id = key;
            out.push(mail);
        }
    }
    out
}
fn links_in(db: &rusqlite::Connection) -> Result<Vec<Link>> {
    let mut query = db.prepare("SELECT json_object('id',id,'accountId',account_id,'messageId',COALESCE(json_extract(data,'$.messageId'),''),'serverMessageId',COALESCE(json_extract(data,'$.serverMessageId'),''),'inReplyTo',json(COALESCE(json_extract(data,'$.inReplyTo'),'[]')),'references',json(COALESCE(json_extract(data,'$.references'),'[]')),'trashed',json(CASE WHEN json_extract(data,'$.trashed') THEN 'true' ELSE 'false' END)) FROM readable_listing").map_err(err)?;
    let links = query
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(err)?
        .map(|r| serde_json::from_str(&r.map_err(err)?).map_err(err))
        .collect::<Result<Vec<Link>>>()?;
    Ok(links)
}
pub(crate) struct Member {
    pub id: String,
    pub root: String,
    pub trashed: bool,
}
pub(crate) fn projection(db: &rusqlite::Connection) -> Result<(Index, Vec<Member>)> {
    let links = links_in(db)?;
    let graph = index(&links);
    let members = links
        .into_iter()
        .map(|link| Member {
            root: graph.roots[&link.id].clone(),
            id: link.id,
            trashed: link.trashed,
        })
        .collect();
    Ok((graph, members))
}

impl Store {
    pub fn mark_folder_read(
        &self,
        account_id: &str,
        folder: &str,
        tree: bool,
        delimiter: &str,
        starred: bool,
    ) -> Result<u64> {
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        crate::remote::account_in(&tx, account_id)?;
        if starred && (!folder.is_empty() || tree || !delimiter.is_empty()) {
            return Err("星标邮件范围无效".into());
        }
        if !starred {
            if folder.is_empty() || (tree && delimiter.is_empty()) {
                return Err("文件夹范围无效".into());
            }
            let known: bool = tx
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM remote_folders WHERE account_id=?1 AND (name=?2 OR (?3=1 AND json_extract(data,'$.delimiter')=?4 AND substr(name,1,length(?2||?4))=?2||?4)))",
                    rusqlite::params![account_id, folder, tree, delimiter],
                    |r| r.get(0),
                )
                .map_err(err)?;
            if !known {
                return Err("服务器文件夹不存在，请重新展开账号目录".into());
            }
        }
        // Select every unread message in the trusted folder scope before changing
        // flags. This is independent of the currently loaded UI page or filter.
        let mut stmt = tx
            .prepare(
                "SELECT DISTINCT d.mail_id FROM search_documents d
                 JOIN trusted_sources s ON s.mail_id=d.mail_id AND s.account_id=d.account_id
                 WHERE d.account_id=?1 AND d.is_read=0 AND d.trashed=0 AND s.active=1
                 AND ((?5=1 AND d.starred=1) OR (?5=0 AND
                      (s.folder=?2 OR (?3=1 AND ?4!='' AND substr(s.folder,1,length(?2||?4))=?2||?4))))
                 ORDER BY d.mail_id",
            )
            .map_err(err)?;
        let ids = stmt
            .query_map(
                rusqlite::params![account_id, folder, tree, delimiter, starred],
                |r| r.get::<_, String>(0),
            )
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        drop(stmt);
        let mut updated = std::collections::HashSet::new();
        for id in &ids {
            for related in Self::related_mail_ids(&tx, id)? {
                if updated.insert(related.clone()) {
                    Self::change_mail_in(&tx, &related, "read", "true")?;
                }
            }
        }
        tx.commit().map_err(err)?;
        if !ids.is_empty() {
            self.wake.operations.notify();
        }
        Ok(ids.len() as u64)
    }

    pub fn change_mail(&self, id: &str, action: &str, value: &str) -> Result<()> {
        if matches!(action, "read" | "star" | "trash") && !matches!(value, "true" | "false") {
            return Err("无效状态值".into());
        }
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        for related in Self::related_mail_ids(&tx, id)? {
            Self::change_mail_in(&tx, &related, action, value)?;
        }
        tx.commit().map_err(err)?;
        if matches!(action, "read" | "star") {
            self.wake.operations.notify();
        }
        Ok(())
    }

    pub(crate) fn related_mail_ids(db: &rusqlite::Connection, id: &str) -> Result<Vec<String>> {
        let (account, message_id, server_id): (String, Option<String>, Option<String>) = db
            .prepare_cached(
                "SELECT account_id,json_extract(data,'$.messageId'),
                    COALESCE(NULLIF(json_extract(data,'$.serverMessageId'),''),json_extract(data,'$.messageId'))
                 FROM message_listing WHERE id=?1",
            ).map_err(err)?
            .query_row([id], |row| Ok((row.get(0)?,row.get(1)?,row.get(2)?))).map_err(err)?;
        // Separate UNION branches let SQLite use both expression indexes.
        let mut query = db.prepare_cached(
            "SELECT ?1
             UNION SELECT id FROM message_listing
               WHERE account_id=?2 AND ?3!='' AND json_extract(data,'$.messageId')=?3
             UNION SELECT id FROM message_listing
               WHERE account_id=?2 AND ?4!=''
                 AND COALESCE(NULLIF(json_extract(data,'$.serverMessageId'),''),json_extract(data,'$.messageId'))=?4",
        ).map_err(err)?;
        let ids = query
            .query_map(
                rusqlite::params![id, account, message_id, server_id],
                |row| row.get(0),
            )
            .map_err(err)?;
        ids.collect::<rusqlite::Result<Vec<_>>>().map_err(err)
    }

    pub(crate) fn change_mail_in(
        db: &rusqlite::Transaction<'_>,
        id: &str,
        action: &str,
        value: &str,
    ) -> Result<()> {
        let mut mail = Self::mail_in(db, id)?;
        if action == "read" && value == "false" && crate::search::is_non_unread_mail(db, &mail.id)?
        {
            return Err("已发送和草稿邮件不能标记为未读".into());
        }
        let local_import:bool=db.query_row("SELECT EXISTS(SELECT 1 FROM message_imports WHERE mail_id=?1) AND NOT EXISTS(SELECT 1 FROM trusted_sources WHERE mail_id=?1 AND active=1)",[&mail.id],|r|r.get(0)).map_err(err)?;
        match action {
            "read" => {
                mail.is_read = value == "true";
                mail.local_read_override = if local_import {
                    Some(mail.is_read)
                } else {
                    None
                };
            }
            "star" => {
                mail.starred = value == "true";
                mail.local_star_override = if local_import {
                    Some(mail.starred)
                } else {
                    None
                };
            }
            "trash" => mail.trashed = value == "true",
            "folder" if !value.trim().is_empty() => {
                crate::local_folders::move_mail_in(db, &mail.id, &mail.local_folder, value)?;
                mail.local_folder = value.into();
            }
            _ => return Err("无效动作或空文件夹名称".into()),
        }
        crate::operations::enqueue(db, &mail, action, value == "true")?;
        db.execute(
            "UPDATE messages SET data=?2 WHERE id=?1",
            rusqlite::params![mail.id, serde_json::to_string(&mail).map_err(err)?],
        )
        .map_err(err)?;
        Ok(())
    }

    /// Rename a local filing label without changing message identity, MIME or
    /// provenance. The replacement must not collide with another local label.
    pub fn rename_local_folder(&self, current: &str, replacement: &str) -> Result<()> {
        let current = crate::local_folders::validated_name(current)?;
        let replacement = crate::local_folders::validated_name(replacement)?;
        if current == replacement {
            return Ok(());
        }
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let catalog_name = crate::local_folders::find(&tx, &current)?;
        if catalog_name.is_none() && !crate::local_folders::has_messages(&tx, &current)? {
            return Err("本地文件夹不存在".into());
        }
        let current_name = catalog_name.unwrap_or_else(|| current.clone());
        if !current_name.eq_ignore_ascii_case(&replacement)
            && crate::local_folders::exists(&tx, &replacement)?
        {
            return Err("已有同名本地文件夹".into());
        }
        let rows = {
            let mut query = tx
                .prepare(
                    "SELECT d.mail_id FROM search_documents d
                     WHERE d.local_folder=?1 COLLATE NOCASE
                        OR EXISTS(SELECT 1 FROM mail_local_folders mf
                                  WHERE mf.mail_id=d.mail_id
                                    AND mf.folder=?1 COLLATE NOCASE)",
                )
                .map_err(err)?;
            let values = query
                .query_map([&current], |r| r.get::<_, String>(0))
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            values
        };
        for id in rows {
            let mut mail = Self::mail_in(&tx, &id)?;
            tx.execute(
                "DELETE FROM mail_local_folders
                 WHERE mail_id=?1 AND folder=?2 COLLATE NOCASE",
                rusqlite::params![id, current],
            )
            .map_err(err)?;
            tx.execute(
                "INSERT OR IGNORE INTO mail_local_folders(mail_id,folder) VALUES(?1,?2)",
                rusqlite::params![id, replacement],
            )
            .map_err(err)?;
            if mail.local_folder.eq_ignore_ascii_case(&current) {
                mail.local_folder = replacement.clone();
            }
            tx.execute(
                "UPDATE messages SET data=?2 WHERE id=?1",
                rusqlite::params![mail.id, serde_json::to_string(&mail).map_err(err)?],
            )
            .map_err(err)?;
        }
        tx.execute(
            "UPDATE local_folders SET name=?2 WHERE name=?1 COLLATE NOCASE",
            rusqlite::params![current, replacement],
        )
        .map_err(err)?;
        tx.commit().map_err(err)
    }

    pub fn conversation_index(&self, _account: &str) -> Result<Arc<Index>> {
        let mut cached = self.conversation_cache.lock().map_err(err)?;
        let mut db = self.db()?;
        let tx = db.transaction().map_err(err)?;
        let revision: i64 = tx
            .query_row(
                "SELECT version FROM conversation_revision WHERE id=1",
                [],
                |r| r.get(0),
            )
            .map_err(err)?;
        if let Some((version, graph)) = cached.as_ref() {
            if *version == revision {
                return Ok(graph.clone());
            }
        }
        // A read transaction pins both the revision and link metadata to the
        // same snapshot while new messages continue to arrive in WAL mode.
        let links = links_in(&tx)?;
        let graph = Arc::new(index(&links));
        *cached = Some((revision, graph.clone()));
        Ok(graph)
    }
    /// Reading one message reuses the graph materialized for the conversation
    /// list. A stale or missing projection falls back to a single message.
    pub(crate) fn conversation_position(&self, mail: &Mail) -> Result<(String, usize)> {
        let db = self.db()?;
        let position = db
            .query_row(
                "SELECT cm.root,COALESCE(cc.count,1)
                 FROM conversation_members cm
                 LEFT JOIN conversation_counts cc
                   ON cc.root=cm.root AND cc.trashed=cm.trashed
                 WHERE cm.mail_id=?1",
                [&mail.id],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, usize>(1)?)),
            )
            .optional()
            .map_err(err)?;
        Ok(position.unwrap_or_else(|| (mail.id.clone(), 1)))
    }

    pub fn conversation(&self, id: &str) -> Result<Vec<Mail>> {
        let selected = self.mail(id)?;
        self.ensure_conversation_graph()?;
        let db = self.db()?;
        let group = db
            .query_row(
                "SELECT root FROM conversation_members WHERE mail_id=?1",
                [id],
                |row| row.get::<_, String>(0),
            )
            .optional()
            .map_err(err)?
            .ok_or("这封邮件的服务器来源尚未通过核查，请重新收取真实文件夹后再打开")?;
        let count: usize = db
            .query_row(
                "SELECT COALESCE(count,1)
                 FROM conversation_counts WHERE root=?1 AND trashed=?2",
                rusqlite::params![group, selected.trashed],
                |row| row.get(0),
            )
            .optional()
            .map_err(err)?
            .unwrap_or(1);
        // Fetch bodies only for this thread, using the primary-key index.
        let mut query = db
            .prepare(
                "SELECT m.data FROM messages m
                 JOIN conversation_members cm ON cm.mail_id=m.id
                 WHERE cm.root=?1 AND cm.trashed=?2",
            )
            .map_err(err)?;
        let mut mails = query
            .query_map(rusqlite::params![group, selected.trashed], |row| {
                row.get::<_, String>(0)
            })
            .map_err(err)?
            .map(|row| serde_json::from_str(&row.map_err(err)?).map_err(err))
            .collect::<Result<Vec<Mail>>>()?;
        mails.sort_by(chronological);
        let mut out: Vec<Mail> = Vec::new();
        let mut positions = HashMap::new();
        for mut mail in mails {
            mail.conversation_id = group.clone();
            mail.conversation_count = count;
            // A server Sent copy and the local SMTP archive can have different
            // bytes but the same Message-ID. Keep both archives; show one turn.
            let identity = if mail.server_message_id.is_empty() {
                &mail.message_id
            } else {
                &mail.server_message_id
            };
            if !identity.is_empty() {
                if let Some(&position) = positions.get(identity) {
                    if mail.id == id {
                        out[position] = mail;
                    }
                    continue;
                }
                positions.insert(identity.clone(), out.len());
            }
            out.push(mail);
        }
        out.sort_by(chronological);
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn link(id: &str, message: &str, refs: &[&str]) -> Link {
        Link {
            id: id.into(),
            account_id: "work".into(),
            message_id: message.into(),
            server_message_id: String::new(),
            in_reply_to: vec![],
            references: refs.iter().map(|s| s.to_string()).collect(),
            trashed: false,
        }
    }
    #[test]
    fn references_join_branches_missing_ancestors_and_duplicates_but_not_accounts() {
        let mut foreign = link("foreign", "<a@local>", &[]);
        foreign.account_id = "personal".into();
        let links = vec![
            link("b", "<b@local>", &["<missing@local>"]),
            link("c", "<c@local>", &["<a@local>", "<missing@local>"]),
            link("a", "<a@local>", &[]),
            link("copy", "<b@local>", &[]),
            link("unrelated", "<other@local>", &[]),
            foreign,
        ];
        let graph = index(&links);
        assert_eq!(graph.roots["b"], graph.roots["c"]);
        assert_eq!(graph.roots["a"], graph.roots["copy"]);
        assert_eq!(graph.counts[&(graph.roots["a"].clone(), false)], 3);
        assert_ne!(graph.roots["a"], graph.roots["foreign"]);
        assert_ne!(graph.roots["a"], graph.roots["unrelated"]);
    }
}
