use crate::{models::*, store::Store};
use rusqlite::{params, Connection};
use serde::Serialize;
use std::{collections::BTreeMap, fs, path::Path};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ArchiveScope {
    account_id: String,
    name: String,
    email: String,
    count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        archive,
        tests::{account, query, raw},
    };
    fn seeded() -> (tempfile::TempDir, Store, Account) {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = account();
        store.save_account(&a).unwrap();
        store.ingest(&a, "INBOX", "7:1", &raw(), false).unwrap();
        (temp, store, a)
    }
    fn remove(store: &Store, account: &str, stop: bool, count: usize) -> Result<DeletionResult> {
        let token = store.archive_deletion_preview(account)?.review_token;
        store.delete_local_archives(account, stop, count, &token)
    }
    #[test]
    fn remove_account_defaults_to_keeping_full_archives() {
        let (_temp, store, a) = seeded();
        let result = store
            .remove_account_with_archives(&a.id, false, 0, "")
            .unwrap();
        assert_eq!(result.deleted, 0);
        assert!(store.account(&a.id).is_err());
        assert_eq!(store.archive_deletion_preview("").unwrap().count, 1);
        assert!(archive::read_raw(&store.root, &archive::digest(&raw())).is_ok());
    }

    #[test]
    fn remove_account_can_delete_reviewed_archives_without_touching_shared_files() {
        let (_temp, store, a) = seeded();
        let mut b = a.clone();
        b.id = "second".into();
        b.email = "b@example.com".into();
        store.save_account(&b).unwrap();
        store.ingest(&b, "INBOX", "8:1", &raw(), false).unwrap();
        let preview = store.archive_deletion_preview(&a.id).unwrap();
        let hash = archive::digest(&raw());
        let result = store
            .remove_account_with_archives(&a.id, true, preview.count, &preview.review_token)
            .unwrap();
        assert_eq!(result.deleted, 1);
        assert!(store.account(&a.id).is_err());
        assert!(archive::read_raw(&store.root, &hash).is_ok());
        assert_eq!(store.archive_deletion_preview(&b.id).unwrap().count, 1);
        let second = store.archive_deletion_preview(&b.id).unwrap();
        store
            .remove_account_with_archives(&b.id, true, second.count, &second.review_token)
            .unwrap();
        assert!(archive::read_raw(&store.root, &hash).is_err());
        assert_eq!(store.archive_deletion_preview("").unwrap().count, 0);
    }

    #[test]
    fn remove_account_rejects_changed_scope_and_keeps_account_and_archives() {
        let (_temp, store, a) = seeded();
        let preview = store.archive_deletion_preview(&a.id).unwrap();
        store
            .db()
            .unwrap()
            .execute(
                "UPDATE messages SET data=json_set(data,'$.size',json_extract(data,'$.size')+100)",
                [],
            )
            .unwrap();
        assert!(store
            .remove_account_with_archives(&a.id, true, preview.count, &preview.review_token,)
            .is_err());
        assert!(store.account(&a.id).is_ok());
        assert_eq!(store.archive_deletion_preview(&a.id).unwrap().count, 1);
        assert!(archive::read_raw(&store.root, &archive::digest(&raw())).is_ok());
    }

    #[test]
    fn remove_account_and_archive_deletion_roll_back_together() {
        let (_temp, store, a) = seeded();
        let preview = store.archive_deletion_preview(&a.id).unwrap();
        let hash = archive::digest(&raw());
        store
            .db()
            .unwrap()
            .execute_batch(
                "CREATE TRIGGER fail_account_remove BEFORE DELETE ON accounts BEGIN SELECT RAISE(ABORT,'test account removal failure'); END;",
            )
            .unwrap();
        assert!(store
            .remove_account_with_archives(&a.id, true, preview.count, &preview.review_token,)
            .is_err());
        assert!(store.account(&a.id).is_ok());
        assert_eq!(store.archive_deletion_preview(&a.id).unwrap().count, 1);
        assert!(archive::read_raw(&store.root, &hash).is_ok());
        assert!(!store.root.join(".archive-deletion").exists());
    }

    #[test]
    fn remove_account_with_no_archives_still_removes_the_account() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = account();
        store.save_account(&a).unwrap();
        let preview = store.archive_deletion_preview(&a.id).unwrap();
        assert_eq!(preview.count, 0);
        let result = store
            .remove_account_with_archives(&a.id, true, preview.count, &preview.review_token)
            .unwrap();
        assert_eq!(result.deleted, 0);
        assert!(store.account(&a.id).is_err());
    }

    #[test]
    fn changed_remote_availability_invalidates_review_even_with_same_count() {
        let (_temp, store, a) = seeded();
        let preview = store.archive_deletion_preview(&a.id).unwrap();
        store
            .db()
            .unwrap()
            .execute("UPDATE sources SET active=0", [])
            .unwrap();
        assert!(store
            .delete_local_archives(&a.id, true, preview.count, &preview.review_token)
            .is_err());
        assert!(store.account(&a.id).unwrap().save_locally);
        assert_eq!(store.archive_deletion_preview(&a.id).unwrap().count, 1);
        assert!(archive::read_raw(&store.root, &archive::digest(&raw())).is_ok());
    }
    #[test]
    fn cleanup_keeps_online_identity_actions_and_blocks_stale_retention() {
        let (_temp, store, a) = seeded();
        let before = store.snapshot(&query()).unwrap().messages[0].clone();
        store.change_mail(&before.id, "star", "true").unwrap();
        let preview = store.archive_deletion_preview(&a.id).unwrap();
        assert_eq!((preview.count, preview.offline_only), (1, 0));
        let result = remove(&store, &a.id, true, 1).unwrap();
        assert_eq!(result.deleted, 1);
        assert!(result.freed_bytes > 0);
        assert!(!result.cleanup_pending);
        assert!(!store.account(&a.id).unwrap().save_locally);
        let after = store.mail(&before.id).unwrap();
        assert!(!after.saved_locally);
        assert!(after.body.is_empty());
        assert!(after.starred);
        assert!(store.source(&after.id).is_ok());
        assert_eq!(store.snapshot(&query()).unwrap().stats.saved, 0);
        assert!(archive::read_raw(&store.root, &after.hash).is_err());
        store.ingest(&a, "INBOX", "7:1", &raw(), false).unwrap();
        assert!(!store.mail(&before.id).unwrap().saved_locally);
        assert!(!store
            .root
            .join("archive")
            .join(format!("{}.eml", before.hash))
            .exists());
    }
    #[test]
    fn account_scope_preserves_shared_file_and_other_accounts_until_last_copy() {
        let (_temp, store, a) = seeded();
        let mut b = a.clone();
        b.id = "second".into();
        b.email = "b@example.com".into();
        store.save_account(&b).unwrap();
        store.ingest(&b, "INBOX", "8:1", &raw(), false).unwrap();
        let hash = archive::digest(&raw());
        assert_eq!(store.archive_deletion_preview("").unwrap().count, 2);
        let first = remove(&store, &a.id, true, 1).unwrap();
        assert_eq!(first.freed_bytes, 0);
        assert!(archive::read_raw(&store.root, &hash).is_ok());
        assert!(store.account(&b.id).unwrap().save_locally);
        assert_eq!(store.archive_deletion_preview("").unwrap().count, 1);
        let second = remove(&store, &b.id, false, 1).unwrap();
        assert!(second.freed_bytes > 0);
        assert!(archive::read_raw(&store.root, &hash).is_err());
        assert!(store.account(&b.id).unwrap().save_locally);
    }
    #[test]
    fn removed_account_and_app_sent_copies_are_explicitly_offline() {
        let (_temp, store, a) = seeded();
        store.remove_account(&a.id).unwrap();
        let preview = store.archive_deletion_preview("").unwrap();
        assert_eq!(preview.offline_only, 1);
        assert_eq!(preview.accounts[0].name, "已移除账号");
        assert_eq!(remove(&store, "", true, 1).unwrap().offline_removed, 1);
        assert_eq!(store.snapshot(&query()).unwrap().stats.total, 0);
        store.save_account(&a).unwrap();
        store
            .ingest(&a, "Sent", "draft-uuid", &raw(), true)
            .unwrap();
        assert_eq!(store.archive_deletion_preview("").unwrap().offline_only, 1);
    }
    #[test]
    fn changed_count_and_database_failure_leave_archives_and_settings_intact() {
        let (_temp, store, a) = seeded();
        let hash = archive::digest(&raw());
        assert!(remove(&store, &a.id, true, 2).is_err());
        store.db().unwrap().execute_batch("CREATE TRIGGER fail_cleanup BEFORE INSERT ON logs BEGIN SELECT RAISE(ABORT,'test failure'); END;").unwrap();
        assert!(remove(&store, &a.id, true, 1).is_err());
        assert!(archive::read_raw(&store.root, &hash).is_ok());
        assert_eq!(store.archive_deletion_preview("").unwrap().count, 1);
        assert!(store.account(&a.id).unwrap().save_locally);
        assert!(!store.root.join(".archive-deletion").exists());
    }
    #[test]
    fn interrupted_cleanup_restores_referenced_files_and_discards_committed_files() {
        let (_temp, store, _) = seeded();
        let hash = archive::digest(&raw());
        let stage = store.root.join(".archive-deletion").join("interrupted");
        fs::create_dir_all(&stage).unwrap();
        fs::rename(
            store.root.join("archive").join(format!("{hash}.eml")),
            stage.join(format!("{hash}.eml")),
        )
        .unwrap();
        let unused = archive::digest(b"unreferenced MIME");
        fs::write(stage.join(format!("{unused}.eml")), b"unreferenced MIME").unwrap();
        let reopened = Store::new(store.root.clone()).unwrap();
        assert!(archive::read_raw(&reopened.root, &hash).is_ok());
        assert!(!stage.exists());
        assert!(!reopened
            .root
            .join("archive")
            .join(format!("{unused}.eml"))
            .exists());
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletionPreview {
    pub count: usize,
    pub bytes: u64,
    pub offline_only: usize,
    pub review_token: String,
    pub accounts: Vec<ArchiveScope>,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeletionResult {
    pub deleted: usize,
    pub offline_removed: usize,
    pub freed_bytes: u64,
    pub cleanup_pending: bool,
}
#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountRemovalResult {
    pub deleted: usize,
    pub offline_removed: usize,
    pub freed_bytes: u64,
    pub cleanup_pending: bool,
}

fn valid_hash(hash: &str) -> bool {
    hash.len() == 64 && hash.bytes().all(|c| c.is_ascii_hexdigit())
}
fn targets(db: &Connection, account: &str) -> Result<Vec<(Mail, bool)>> {
    let mut q = db.prepare("SELECT data FROM messages WHERE (?1='' OR account_id=?1) AND COALESCE(json_extract(data,'$.savedLocally'),1)=1").map_err(err)?;
    let mails = q
        .query_map([account], |r| r.get::<_, String>(0))
        .map_err(err)?
        .map(|r| serde_json::from_str::<Mail>(&r.map_err(err)?).map_err(err))
        .collect::<Result<Vec<_>>>()?;
    let mut result = Vec::new();
    for mail in mails {
        if !valid_hash(&mail.hash) {
            return Err("存档标识无效，请先校验存档".into());
        }
        // App-created Sent sources use draft IDs, not server UIDs. They must
        // not be mistaken for remotely readable messages after deleting MIME.
        let mut sources = db.prepare("SELECT s.folder,s.remote_id,json_extract(a.data,'$.protocol') FROM sources s JOIN accounts a ON a.id=s.account_id WHERE s.mail_id=?1 AND s.active=1").map_err(err)?;
        let online = sources
            .query_map([&mail.id], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                ))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?
            .into_iter()
            .any(|(folder, remote, protocol)| {
                if protocol == "pop3" {
                    return folder.eq_ignore_ascii_case("INBOX");
                }
                let parts: Vec<_> = remote.split(':').collect();
                parts.len() >= 2
                    && (parts[0] == "content" || parts[0].parse::<u32>().is_ok())
                    && parts[1].parse::<u32>().is_ok()
            });
        result.push((mail, online));
    }
    Ok(result)
}
fn review_token(mails: &[(Mail, bool)]) -> String {
    let mut scope: Vec<_> = mails
        .iter()
        .map(|(m, online)| (&m.id, &m.hash, m.size, *online))
        .collect();
    scope.sort();
    crate::archive::digest(&serde_json::to_vec(&scope).expect("serializable archive scope"))
}
fn preview_in(db: &Connection, account: &str) -> Result<DeletionPreview> {
    let mails = targets(db, account)?;
    let mut account_names = std::collections::BTreeMap::new();
    for account in crate::Store::accounts_in(db)? {
        account_names.insert(account.id, account.name);
    }
    let mut scopes = BTreeMap::new();
    let mut bytes = 0;
    let mut offline_only = 0;
    for (mail, online) in &mails {
        bytes += mail.size;
        offline_only += usize::from(!online);
        let scope = scopes
            .entry(mail.account_id.clone())
            .or_insert_with(|| ArchiveScope {
                account_id: mail.account_id.clone(),
                name: account_names
                    .get(&mail.account_id)
                    .cloned()
                    .unwrap_or_else(|| "已移除账号".into()),
                email: mail.account_email.clone(),
                count: 0,
            });
        scope.count += 1;
    }
    Ok(DeletionPreview {
        count: mails.len(),
        bytes,
        offline_only,
        review_token: review_token(&mails),
        accounts: scopes.into_values().collect(),
    })
}

impl Store {
    /// Permanently remove every mail in a local filing folder. The folder is a
    /// user-facing collection, so deleting it also removes records from local
    /// storage and from this application. It never issues an IMAP deletion.
    pub fn delete_local_folder(&self, current: &str) -> Result<u64> {
        let current = crate::local_folders::validated_name(current)?;
        let _archive = self.archive_gate.write().map_err(err)?;
        self.recover_archive_deletion()?;
        let tier_reader = crate::archive_tier::Reader::load(&self.root)?;
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let catalog_exists = crate::local_folders::find(&tx, &current)?.is_some();
        let mails = {
            let mut query = tx
                .prepare(
                    "SELECT m.id,m.hash FROM search_documents d
                     JOIN messages m ON m.id=d.mail_id
                     WHERE d.local_folder=?1 COLLATE NOCASE
                        OR EXISTS(SELECT 1 FROM mail_local_folders mf
                                  WHERE mf.mail_id=d.mail_id
                                    AND mf.folder=?1 COLLATE NOCASE)",
                )
                .map_err(err)?;
            let mails = query
                .query_map([&current], |r| {
                    Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
                })
                .map_err(err)?
                .collect::<rusqlite::Result<Vec<_>>>()
                .map_err(err)?;
            mails
        };
        if mails.is_empty() {
            if !catalog_exists {
                return Err("本地文件夹不存在".into());
            }
            tx.execute(
                "DELETE FROM local_folders WHERE name=?1 COLLATE NOCASE",
                [&current],
            )
            .map_err(err)?;
            tx.execute(
                "INSERT INTO logs(time,message) VALUES(?1,?2)",
                params![
                    chrono::Local::now().format("%m-%d %H:%M").to_string(),
                    format!("删除本地文件夹“{current}”")
                ],
            )
            .map_err(err)?;
            tx.commit().map_err(err)?;
            return Ok(0);
        }
        let mut hashes = std::collections::BTreeSet::new();
        let mut deleted = 0u64;
        for (id, hash) in &mails {
            let others = crate::local_folders::memberships(&tx, id)?
                .into_iter()
                .filter(|name| !name.eq_ignore_ascii_case(&current))
                .collect::<Vec<_>>();
            if let Some(next) = others.first() {
                tx.execute(
                    "DELETE FROM mail_local_folders
                     WHERE mail_id=?1 AND folder=?2 COLLATE NOCASE",
                    params![id, current],
                )
                .map_err(err)?;
                let mut mail = Self::mail_in(&tx, id)?;
                if mail.local_folder.eq_ignore_ascii_case(&current) {
                    mail.local_folder = next.clone();
                    tx.execute(
                        "UPDATE messages SET data=?2 WHERE id=?1",
                        params![id, serde_json::to_string(&mail).map_err(err)?],
                    )
                    .map_err(err)?;
                }
                continue;
            }
            if !valid_hash(hash) {
                return Err("存档标识无效，请先校验存档".into());
            }
            deleted += 1;
            hashes.insert(hash.clone());
            crate::rule_runs::cancel_mail_in(&tx, id)?;
            tx.execute(
                "UPDATE archive_jobs SET status='cancelled',revision=revision+1,error='本地文件夹已删除' WHERE mail_id=?1 AND status NOT IN ('completed','cancelled')",
                [id],
            )
            .map_err(err)?;
            tx.execute(
                "DELETE FROM server_operations WHERE json_extract(data,'$.mailId')=?1",
                [id],
            )
            .map_err(err)?;
            tx.execute(
                "DELETE FROM directory_operations WHERE json_extract(data,'$.mailId')=?1 AND status NOT IN ('completed','cancelled')",
                [id],
            )
            .map_err(err)?;
            tx.execute("DELETE FROM notification_targets WHERE mail_id=?1", [id])
                .map_err(err)?;
            tx.execute("DELETE FROM sources WHERE mail_id=?1", [id])
                .map_err(err)?;
            tx.execute("DELETE FROM messages WHERE id=?1", [id])
                .map_err(err)?;
        }
        let tier_stage = if hashes.iter().any(|hash| tier_reader.entry(hash).is_some()) {
            Some(tier_reader.stage_root()?)
        } else {
            None
        };
        let stage = crate::archive_location::physical_root(&self.root)?
            .join(".archive-deletion")
            .join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&stage).map_err(err)?;
        let result = (|| -> Result<()> {
            for hash in hashes {
                let used: bool = tx
                    .query_row(
                        "SELECT EXISTS(SELECT 1 FROM messages WHERE hash=?1 AND COALESCE(json_extract(data,'$.savedLocally'),1)=1)",
                        [&hash],
                        |r| r.get(0),
                    )
                    .map_err(err)?;
                if used {
                    continue;
                }
                let from = crate::archive_location::physical_root(&self.root)?
                    .join("archive")
                    .join(format!("{hash}.eml"));
                match fs::symlink_metadata(&from) {
                    Ok(metadata) if metadata.is_file() => {
                        fs::rename(&from, stage.join(format!("{hash}.eml"))).map_err(err)?;
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Ok(_) => return Err("存档路径不是普通文件，已取消删除".into()),
                    Err(e) => return Err(err(e)),
                }
                if let Some(stage) = &tier_stage {
                    if tier_reader.entry(&hash).is_some() {
                        tier_reader.stage_deletion(&hash, stage)?;
                    }
                }
                tx.execute("DELETE FROM archive_tier WHERE hash=?1", [&hash])
                    .map_err(err)?;
                tx.execute("DELETE FROM archive_tier_restored WHERE hash=?1", [&hash])
                    .map_err(err)?;
            }
            tx.execute(
                "DELETE FROM local_folders WHERE name=?1 COLLATE NOCASE",
                [&current],
            )
            .map_err(err)?;
            tx.execute(
                "INSERT INTO logs(time,message) VALUES(?1,?2)",
                params![
                    chrono::Local::now().format("%m-%d %H:%M").to_string(),
                    format!("删除本地文件夹“{current}”及其中 {deleted} 封邮件")
                ],
            )
            .map_err(err)?;
            tx.commit().map_err(err)
        })();
        let cleanup = self.recover_archive_deletion();
        let tier_cleanup = crate::archive_tier::recover_deletions(self);
        result.map_err(|error| {
            let mut message = error;
            if let Err(cleanup_error) = &cleanup {
                message = format!("{message}；存档清理待完成：{cleanup_error}");
            }
            if let Err(cleanup_error) = &tier_cleanup {
                message = format!("{message}；附加存档清理待完成：{cleanup_error}");
            }
            message
        })?;
        if let Err(error) = cleanup {
            self.log(&format!("删除本地文件夹后存档清理待完成：{error}"))?;
        }
        if let Err(error) = tier_cleanup {
            self.log(&format!("删除本地文件夹后附加存档清理待完成：{error}"))?;
        }
        Ok(deleted)
    }
    pub fn archive_deletion_preview(&self, account: &str) -> Result<DeletionPreview> {
        let db = self.db()?;
        preview_in(&db, account)
    }
    /// Remove an account and optionally its reviewed local archives while the
    /// archive write lock prevents background saves from repopulating the scope.
    /// Server messages are never deleted.
    pub fn remove_account_with_archives(
        &self,
        account: &str,
        delete_archives: bool,
        expected_count: usize,
        expected_token: &str,
    ) -> Result<AccountRemovalResult> {
        if account.is_empty() {
            return Err("账号不存在".into());
        }
        if !delete_archives {
            self.remove_account(account)?;
            return Ok(AccountRemovalResult {
                deleted: 0,
                offline_removed: 0,
                freed_bytes: 0,
                cleanup_pending: false,
            });
        }
        let _archive = self.archive_gate.write().map_err(err)?;
        let preview = {
            let db = self.db()?;
            preview_in(&db, account)?
        };
        if preview.count != expected_count || preview.review_token != expected_token {
            return Err("存档范围已变化，请重新查看删除范围后确认".into());
        }
        let result = if preview.count == 0 {
            let mut db = self.db()?;
            let tx = db
                .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                .map_err(err)?;
            Store::remove_account_in(&tx, account, true)?;
            tx.commit().map_err(err)?;
            self.wake.realtime.notify();
            DeletionResult {
                deleted: 0,
                offline_removed: 0,
                freed_bytes: 0,
                cleanup_pending: false,
            }
        } else {
            if let Err(error) = crate::read_cache::remove_account(self, account) {
                let _ = self.log(&format!("移除账号前的阅读缓存清理未完成：{error}"));
            }
            self.delete_local_archives_unlocked(
                account,
                false,
                expected_count,
                expected_token,
                Some(account),
            )?
        };
        crate::plugins::tag_actions::forget_credentials(self, account);
        Ok(AccountRemovalResult {
            deleted: result.deleted,
            offline_removed: result.offline_removed,
            freed_bytes: result.freed_bytes,
            cleanup_pending: result.cleanup_pending,
        })
    }
    pub fn delete_local_archives(
        &self,
        account: &str,
        stop_saving: bool,
        expected_count: usize,
        expected_token: &str,
    ) -> Result<DeletionResult> {
        let _archive = self.archive_gate.write().map_err(err)?;
        self.recover_archive_deletion()?;
        self.delete_local_archives_unlocked(
            account,
            stop_saving,
            expected_count,
            expected_token,
            None,
        )
    }
    fn delete_local_archives_unlocked(
        &self,
        account: &str,
        stop_saving: bool,
        expected_count: usize,
        expected_token: &str,
        remove_account: Option<&str>,
    ) -> Result<DeletionResult> {
        let tier_reader = crate::archive_tier::Reader::load(&self.root)?;
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let mails = targets(&tx, account)?;
        if mails.len() != expected_count || review_token(&mails) != expected_token {
            return Err("存档范围已变化，请重新查看删除范围后确认".into());
        }
        if mails.is_empty() {
            return Err("所选范围没有本地存档".into());
        }
        tx.execute("UPDATE eml_import_jobs SET status='cancelled',revision=revision+1,error='archiveCleared' WHERE (?1='' OR account_id=?1) AND status IN ('prepared','queued','running')",[account]).map_err(err)?;
        tx.execute("UPDATE eml_import_items SET path='',fingerprint='' WHERE job_id IN (SELECT id FROM eml_import_jobs WHERE (?1='' OR account_id=?1) AND status='cancelled')",[account]).map_err(err)?;
        let mut offline_removed = 0;
        let mut hashes = std::collections::BTreeSet::new();
        for (mail, online) in &mails {
            hashes.insert(mail.hash.clone());
            crate::rule_runs::cancel_mail_in(&tx, &mail.id)?;
            tx.execute("UPDATE archive_jobs SET status='cancelled',revision=revision+1,error='本地存档已清理' WHERE mail_id=?1",[&mail.id]).map_err(err)?;
            if *online {
                tx.execute("UPDATE messages SET data=json_set(data,'$.savedLocally',json('false'),'$.body','') WHERE id=?1", [&mail.id]).map_err(err)?;
            } else {
                tx.execute("DELETE FROM sources WHERE mail_id=?1", [&mail.id])
                    .map_err(err)?;
                tx.execute("DELETE FROM messages WHERE id=?1", [&mail.id])
                    .map_err(err)?;
                offline_removed += 1;
            }
        }
        if stop_saving {
            crate::rule_runs::cancel_account_in(&tx, account)?;
            tx.execute("UPDATE archive_jobs SET status='cancelled',revision=revision+1,error='已停止本地保存' WHERE (?1='' OR json_extract(data,'$.accountId')=?1) AND status NOT IN ('completed','cancelled')",[account]).map_err(err)?;
            tx.execute("UPDATE accounts SET data=json_set(data,'$.saveLocally',json('false')) WHERE ?1='' OR id=?1", [account]).map_err(err)?;
            tx.execute(
                "DELETE FROM folder_retention WHERE ?1='' OR account_id=?1",
                [account],
            )
            .map_err(err)?;
        }
        let tier_stage = if hashes.iter().any(|hash| tier_reader.entry(hash).is_some()) {
            Some(tier_reader.stage_root()?)
        } else {
            None
        };
        let stage = crate::archive_location::physical_root(&self.root)?
            .join(".archive-deletion")
            .join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&stage).map_err(err)?;
        let result = (|| -> Result<u64> {
            let mut bytes = 0;
            for hash in hashes {
                let used: bool = tx.query_row("SELECT EXISTS(SELECT 1 FROM messages WHERE hash=?1 AND COALESCE(json_extract(data,'$.savedLocally'),1)=1)", [&hash], |r| r.get(0)).map_err(err)?;
                if used {
                    continue;
                } // Other accounts may share the same MIME file.
                let from = crate::archive_location::physical_root(&self.root)?
                    .join("archive")
                    .join(format!("{hash}.eml"));
                match fs::symlink_metadata(&from) {
                    Ok(metadata) if metadata.is_file() => {
                        fs::rename(&from, stage.join(format!("{hash}.eml"))).map_err(err)?;
                        bytes += metadata.len();
                    }
                    Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                    Ok(_) => return Err("存档路径不是普通文件，已取消删除".into()),
                    Err(e) => return Err(err(e)),
                }
                if let Some(stage) = &tier_stage {
                    if tier_reader.entry(&hash).is_some() {
                        bytes += tier_reader.stage_deletion(&hash, stage)?;
                    }
                }
                tx.execute("DELETE FROM archive_tier WHERE hash=?1", [&hash])
                    .map_err(err)?;
                tx.execute("DELETE FROM archive_tier_restored WHERE hash=?1", [&hash])
                    .map_err(err)?;
            }
            tx.execute(
                "INSERT INTO logs(time,message) VALUES(?1,?2)",
                params![
                    chrono::Local::now().format("%m-%d %H:%M").to_string(),
                    format!(
                        "清理本地存档：{} 封，移除仅本地邮件 {} 封",
                        mails.len(),
                        offline_removed
                    )
                ],
            )
            .map_err(err)?;
            if let Some(id) = remove_account {
                Store::remove_account_in(&tx, id, true)?;
            }
            tx.commit().map_err(err)?;
            if remove_account.is_some() {
                self.wake.realtime.notify();
            }
            Ok(bytes)
        })();
        // Rollback or process interruption restores still-referenced files.
        // After commit recovery removes only files with no saved references.
        let cleanup = self.recover_archive_deletion();
        let tier_cleanup = crate::archive_tier::recover_deletions(self);
        let bytes = result.map_err(|e| {
            let mut message = e;
            if let Err(c) = &cleanup {
                message = format!("{message}；存档回滚待完成：{c}");
            }
            if let Err(c) = &tier_cleanup {
                message = format!("{message}；附加存档回滚待完成：{c}");
            }
            message
        })?;
        Ok(DeletionResult {
            deleted: mails.len(),
            offline_removed,
            freed_bytes: if cleanup.is_ok() && tier_cleanup.is_ok() {
                bytes
            } else {
                0
            },
            cleanup_pending: cleanup.is_err() || tier_cleanup.is_err(),
        })
    }
    pub(crate) fn recover_archive_deletion(&self) -> Result<()> {
        let staging = crate::archive_location::physical_root(&self.root)?.join(".archive-deletion");
        if !staging.exists() {
            return Ok(());
        }
        let db = self.db()?;
        for entry in fs::read_dir(&staging).map_err(err)? {
            let entry = entry.map_err(err)?;
            if !entry.file_type().map_err(err)?.is_dir() {
                return Err("存档清理暂存目录无效".into());
            }
            for file in fs::read_dir(entry.path()).map_err(err)? {
                let file = file.map_err(err)?;
                let name = file.file_name().to_string_lossy().into_owned();
                let hash = name
                    .strip_suffix(".eml")
                    .filter(|h| valid_hash(h))
                    .ok_or("存档清理暂存文件无效")?;
                if !file.file_type().map_err(err)?.is_file() {
                    return Err("存档清理暂存文件类型无效".into());
                }
                let used: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM messages WHERE hash=?1 AND COALESCE(json_extract(data,'$.savedLocally'),1)=1)", [hash], |r| r.get(0)).map_err(err)?;
                if used {
                    let target = crate::archive_location::physical_root(&self.root)?
                        .join("archive")
                        .join(Path::new(&name));
                    if !target.exists() {
                        fs::rename(file.path(), target).map_err(err)?;
                    } else {
                        crate::archive::read_raw(&self.root, hash)?;
                        fs::remove_file(file.path()).map_err(err)?;
                    }
                } else {
                    fs::remove_file(file.path()).map_err(err)?;
                }
            }
            fs::remove_dir(entry.path()).map_err(err)?;
        }
        fs::remove_dir(staging).map_err(err)
    }
}
