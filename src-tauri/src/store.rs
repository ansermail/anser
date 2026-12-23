use crate::{archive, models::*, rules};
use rusqlite::{params, Connection, OpenFlags, OptionalExtension};
use std::{
    collections::HashSet,
    fs,
    ops::{Deref, DerefMut},
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, RwLock},
    time::Duration,
};
const MAX_IDLE_DB_CONNECTIONS: usize = 6;
/// RAII handle to a pooled SQLite connection. Keeping idle connections open
/// avoids repeated `sqlite3WalClose` WAL/SHM unlink+recreate cycles and schema
/// re-parsing (`sqlite3InitOne`) across background and UI queries.
pub struct PooledConnection {
    conn: Option<Connection>,
    pool: Arc<Mutex<Vec<Connection>>>,
}
impl Deref for PooledConnection {
    type Target = Connection;
    fn deref(&self) -> &Self::Target {
        self.conn.as_ref().expect("pooled connection present")
    }
}
impl DerefMut for PooledConnection {
    fn deref_mut(&mut self) -> &mut Self::Target {
        self.conn.as_mut().expect("pooled connection present")
    }
}
impl Drop for PooledConnection {
    fn drop(&mut self) {
        let Some(conn) = self.conn.take() else {
            return;
        };
        if !conn.is_autocommit() && conn.execute_batch("ROLLBACK;").is_err() {
            return;
        }
        if !conn.is_autocommit() {
            return;
        }
        if let Ok(mut pool) = self.pool.lock() {
            if pool.len() < MAX_IDLE_DB_CONNECTIONS {
                pool.push(conn);
            }
        }
    }
}
/// Generation-counted wakeup signal so background workers sleep without
/// high-frequency polling yet wake immediately on local mutations without
/// missed notifications.
#[derive(Default)]
pub(crate) struct WakeSignal {
    generation: Mutex<u64>,
    cv: Condvar,
}
impl WakeSignal {
    pub fn notify(&self) {
        if let Ok(mut gen) = self.generation.lock() {
            *gen = gen.wrapping_add(1);
            self.cv.notify_all();
        }
    }
    pub fn snapshot(&self) -> u64 {
        self.generation.lock().map(|g| *g).unwrap_or(0)
    }
    pub fn wait_timeout_since(&self, seen: u64, timeout: Duration) {
        if timeout.is_zero() {
            return;
        }
        let Ok(guard) = self.generation.lock() else {
            std::thread::sleep(timeout);
            return;
        };
        if *guard != seen {
            return;
        }
        let _ = self
            .cv
            .wait_timeout_while(guard, timeout, |gen| *gen == seen);
    }
}
#[derive(Default)]
pub(crate) struct WakeHub {
    pub operations: WakeSignal,
    pub directory_operations: WakeSignal,
    pub sent_uploads: WakeSignal,
    pub archive_jobs: WakeSignal,
    pub rule_runs: WakeSignal,
    pub eml_imports: WakeSignal,
    pub scheduled: WakeSignal,
    pub realtime: WakeSignal,
}
#[derive(Clone)]
struct CachedCounts {
    stats: Stats,
    folders: Vec<String>,
    remote_folder_unread: Vec<RemoteFolderUnread>,
    account_starred_unread: Vec<AccountUnread>,
}
#[derive(Clone)]
pub struct Store {
    pub root: PathBuf,
    db_flags: OpenFlags,
    db_pool: Arc<Mutex<Vec<Connection>>>,
    pub(crate) wake: Arc<WakeHub>,
    pub(crate) archive_gate: Arc<RwLock<()>>,
    pub(crate) conversation_cache: Arc<Mutex<Option<(i64, Arc<crate::conversation::Index>)>>>,
    counters_cache: Arc<Mutex<Option<(i64, CachedCounts)>>>,
    pub(crate) page_cache: Arc<Mutex<Option<(i64, String, crate::paging::PageRows)>>>,
}
impl Store {
    fn with_db_flags(root: PathBuf, db_flags: OpenFlags) -> Self {
        Self {
            root,
            db_flags,
            db_pool: Arc::new(Mutex::new(Vec::new())),
            wake: Arc::new(WakeHub::default()),
            archive_gate: Arc::new(RwLock::new(())),
            conversation_cache: Arc::new(Mutex::new(None)),
            counters_cache: Arc::new(Mutex::new(None)),
            page_cache: Arc::new(Mutex::new(None)),
        }
    }
    /// Open an already initialized desktop profile without running startup
    /// migrations or recovering tasks that could belong to an active app.
    pub(crate) fn existing(root: PathBuf, writable: bool) -> Self {
        let mut flags = OpenFlags::default();
        flags.remove(OpenFlags::SQLITE_OPEN_CREATE);
        if !writable {
            flags.remove(OpenFlags::SQLITE_OPEN_READ_WRITE);
            flags.insert(OpenFlags::SQLITE_OPEN_READ_ONLY);
        }
        Self::with_db_flags(root, flags)
    }
    pub fn new(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(&root).map_err(err)?;
        let s = Self::with_db_flags(root, OpenFlags::default());
        let db = s.db()?;
        db.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE IF NOT EXISTS accounts(id TEXT PRIMARY KEY,data TEXT NOT NULL); CREATE TABLE IF NOT EXISTS messages(id TEXT PRIMARY KEY,account_id TEXT NOT NULL,hash TEXT NOT NULL,data TEXT NOT NULL,UNIQUE(account_id,hash)); CREATE TABLE IF NOT EXISTS sources(account_id TEXT,folder TEXT,remote_id TEXT,mail_id TEXT,active INTEGER NOT NULL DEFAULT 1,PRIMARY KEY(account_id,folder,remote_id)); CREATE TABLE IF NOT EXISTS rules(id TEXT PRIMARY KEY,position INTEGER,data TEXT NOT NULL); CREATE TABLE IF NOT EXISTS logs(id INTEGER PRIMARY KEY,time TEXT,message TEXT); CREATE TABLE IF NOT EXISTS drafts(id TEXT PRIMARY KEY,data TEXT); CREATE TABLE IF NOT EXISTS outbox(id TEXT PRIMARY KEY,status TEXT,data TEXT,raw BLOB); CREATE INDEX IF NOT EXISTS messages_account ON messages(account_id);").map_err(err)?;
        let has_position: bool = db
            .prepare("PRAGMA table_info(accounts)")
            .map_err(err)?
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(err)?
            .any(|r| r.as_deref() == Ok("position"));
        if !has_position {
            db.execute(
                "ALTER TABLE accounts ADD COLUMN position INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .map_err(err)?;
            db.execute("UPDATE accounts SET position = rowid", [])
                .map_err(err)?;
        }
        let has_active: bool = db
            .prepare("PRAGMA table_info(sources)")
            .map_err(err)?
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(err)?
            .any(|r| r.as_deref() == Ok("active"));
        if !has_active {
            db.execute(
                "ALTER TABLE sources ADD COLUMN active INTEGER NOT NULL DEFAULT 1",
                [],
            )
            .map_err(err)?;
        }
        let has_parser_version = db
            .prepare("PRAGMA table_info(messages)")
            .map_err(err)?
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(err)?
            .any(|r| r.as_deref() == Ok("parser_version"));
        if !has_parser_version {
            db.execute(
                "ALTER TABLE messages ADD COLUMN parser_version INTEGER NOT NULL DEFAULT 0",
                [],
            )
            .map_err(err)?;
        }
        db.execute(
            "CREATE INDEX IF NOT EXISTS messages_parser_version ON messages(parser_version)",
            [],
        )
        .map_err(err)?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS folder_mappings(account_id TEXT PRIMARY KEY,data TEXT NOT NULL); CREATE TABLE IF NOT EXISTS remote_folders(account_id TEXT NOT NULL,name TEXT NOT NULL,data TEXT NOT NULL,PRIMARY KEY(account_id,name)); CREATE TABLE IF NOT EXISTS contacts(id TEXT PRIMARY KEY,name TEXT NOT NULL,email TEXT NOT NULL COLLATE NOCASE UNIQUE); CREATE TABLE IF NOT EXISTS preferences(key TEXT PRIMARY KEY,data TEXT NOT NULL);")
            .map_err(err)?;
        // EWS 增量同步：SyncState 按账号+文件夹持久化；ews_items 记录 ItemId→ChangeKey
        // 与本地邮件映射。active=0 为服务器删除墓碑，本地存档不受影响。
        db.execute_batch("CREATE TABLE IF NOT EXISTS ews_items(account_id TEXT NOT NULL, folder TEXT NOT NULL, item_id TEXT NOT NULL, change_key TEXT NOT NULL, mail_id TEXT, active INTEGER NOT NULL DEFAULT 1, PRIMARY KEY(account_id,folder,item_id)); CREATE TABLE IF NOT EXISTS ews_sync_state(account_id TEXT NOT NULL, folder TEXT NOT NULL, state TEXT NOT NULL, PRIMARY KEY(account_id,folder));")
            .map_err(err)?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS work_items(id TEXT PRIMARY KEY, revision INTEGER NOT NULL, work_date TEXT NOT NULL, data TEXT NOT NULL); CREATE INDEX IF NOT EXISTS work_items_date ON work_items(work_date,id);").map_err(err)?;
        crate::work_items::initialize(&db)?;
        crate::openpgp::init_schema(&db)?;
        db.execute_batch("CREATE TABLE IF NOT EXISTS translation_cache(key TEXT PRIMARY KEY,data TEXT NOT NULL,updated_at INTEGER NOT NULL)").map_err(err)?;
        for (column, definition) in [
            ("error", "TEXT NOT NULL DEFAULT ''"),
            ("updated_at", "TEXT NOT NULL DEFAULT ''"),
            ("scheduled_at", "TEXT NOT NULL DEFAULT ''"),
            ("raw_hash", "TEXT NOT NULL DEFAULT ''"),
            ("send_kind", "TEXT NOT NULL DEFAULT 'scheduled'"),
        ] {
            let exists = db
                .prepare("PRAGMA table_info(outbox)")
                .map_err(err)?
                .query_map([], |r| r.get::<_, String>(1))
                .map_err(err)?
                .any(|r| r.as_deref() == Ok(column));
            if !exists {
                db.execute(
                    &format!("ALTER TABLE outbox ADD COLUMN {column} {definition}"),
                    [],
                )
                .map_err(err)?;
            }
        }
        db.execute(
            "CREATE INDEX IF NOT EXISTS outbox_status_scheduled ON outbox(status,scheduled_at)",
            [],
        )
        .map_err(err)?;
        db.execute("UPDATE outbox SET status='uncertain',error='应用在发送完成前退出，请先检查服务端已发送邮件' WHERE status='sending'", []).map_err(err)?;
        // Maintain a small listing projection atomically with every archive write,
        // including rule application, restore and parser migrations. Bodies remain
        // in messages and the original MIME archive; list refreshes never load them.
        let listing =
            rusqlite::Transaction::new_unchecked(&db, rusqlite::TransactionBehavior::Immediate)
                .map_err(err)?;
        listing.execute_batch("
            CREATE INDEX IF NOT EXISTS sources_mail_active ON sources(mail_id, active, folder COLLATE NOCASE, account_id);
            CREATE TABLE IF NOT EXISTS message_listing(id TEXT PRIMARY KEY, account_id TEXT NOT NULL, data TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS listing_account ON message_listing(account_id);
            CREATE TABLE IF NOT EXISTS conversation_revision(id INTEGER PRIMARY KEY CHECK(id=1), version INTEGER NOT NULL);
            INSERT OR IGNORE INTO conversation_revision VALUES(1,0);
            CREATE TRIGGER IF NOT EXISTS listing_insert AFTER INSERT ON messages BEGIN
                INSERT INTO message_listing VALUES(NEW.id,NEW.account_id,json_set(NEW.data,'$.body',''));
                UPDATE conversation_revision SET version=version+1;
            END;
            CREATE TRIGGER IF NOT EXISTS listing_update AFTER UPDATE OF data ON messages BEGIN
                UPDATE message_listing SET account_id=NEW.account_id,data=json_set(NEW.data,'$.body','') WHERE id=NEW.id;
                UPDATE conversation_revision SET version=version+1;
            END;
            CREATE TRIGGER IF NOT EXISTS listing_delete AFTER DELETE ON messages BEGIN
                DELETE FROM message_listing WHERE id=OLD.id;
                UPDATE conversation_revision SET version=version+1;
            END;
            CREATE INDEX IF NOT EXISTS listing_message_id
                ON message_listing(account_id,json_extract(data,'$.messageId'));
            CREATE INDEX IF NOT EXISTS listing_server_message_id
                ON message_listing(account_id,COALESCE(NULLIF(json_extract(data,'$.serverMessageId'),''),json_extract(data,'$.messageId')));
            CREATE INDEX IF NOT EXISTS listing_online_account
                ON message_listing(account_id) WHERE json_extract(data,'$.savedLocally')=0;
            ").map_err(err)?;
        let listing_incomplete: bool = listing
            .query_row(
                "SELECT (SELECT COUNT(*) FROM messages) != (SELECT COUNT(*) FROM message_listing)",
                [],
                |row| row.get(0),
            )
            .map_err(err)?;
        if listing_incomplete {
            let repaired = listing
                .execute(
                    "INSERT INTO message_listing
                 SELECT m.id,m.account_id,json_set(m.data,'$.body','') FROM messages m
                 WHERE NOT EXISTS(SELECT 1 FROM message_listing l WHERE l.id=m.id)",
                    [],
                )
                .map_err(err)?;
            if repaired > 0 {
                listing
                    .execute(
                        "UPDATE conversation_revision SET version=version+1 WHERE id=1",
                        [],
                    )
                    .map_err(err)?;
                let has_query_revision: bool = listing.query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE name='query_revision' AND type='table')",
                    [],
                    |row| row.get(0),
                ).map_err(err)?;
                if has_query_revision {
                    listing
                        .execute("UPDATE query_revision SET version=version+1 WHERE id=1", [])
                        .map_err(err)?;
                }
            }
        }
        listing.commit().map_err(err)?;
        crate::operations::initialize(&db)?;
        crate::folder_health::initialize(&db)?;
        crate::sync_failures::initialize(&db)?;
        crate::directory_operations::initialize(&db)?;
        crate::sent_uploads::initialize(&db)?;
        crate::rule_operations::initialize(&db)?;
        crate::retention::initialize(&db)?;
        crate::archive_jobs::initialize(&db)?;
        crate::read_cache::initialize(&db)?;
        crate::archive_tier::initialize(&db)?;
        crate::eml_imports::initialize(&db)?;
        crate::rule_runs::initialize(&db)?;
        crate::search::initialize(&db)?;
        crate::paging::initialize(&db)?;
        crate::local_folders::initialize(&db)?;
        crate::mail_tags::initialize(&db)?;
        crate::plugins::initialize(&db)?;
        crate::compose_files::initialize(&db)?;
        crate::notification_open::initialize(&db)?;
        drop(db);
        s.migrate_folder_roles()?;
        if let Err(error) = s.cleanup_archive_migration() {
            s.log(&format!("存档迁移清理待完成：{error}"))?;
        }
        if crate::archive_location::physical_root(&s.root).is_ok() {
            s.recover_archive_deletion()?;
        }
        if let Err(error) = crate::archive_tier::recover_deletions(&s) {
            s.log(&format!("附加存档删除清理待完成：{error}"))?;
        }
        if let Err(error) = crate::read_cache::maintenance(&s) {
            s.log(&format!("阅读缓存清理待完成：{error}"))?;
        }
        s.refresh_archive_metadata()?;
        if let Err(error) = s.cleanup_old_compose_files() {
            s.log(&format!("写信附件清理待处理：{error}"))?;
        }
        Ok(s)
    }
    // Write transactions use IMMEDIATE so the busy timeout applies before any
    // snapshot is read. DEFERRED read-to-write upgrades can fail with BUSY_SNAPSHOT.
    pub fn db(&self) -> Result<PooledConnection> {
        let conn = if let Ok(mut pool) = self.db_pool.lock() {
            pool.pop()
        } else {
            None
        };
        let conn = match conn {
            Some(c) => c,
            None => {
                let c = Connection::open_with_flags(self.root.join("mail.sqlite3"), self.db_flags)
                    .map_err(err)?;
                c.busy_timeout(Duration::from_secs(10)).map_err(err)?;
                c
            }
        };
        Ok(PooledConnection {
            conn: Some(conn),
            pool: self.db_pool.clone(),
        })
    }
    /// Drop all idle pooled connections so SQLite can run a final WAL
    /// checkpoint before process exit.
    pub fn close_idle_connections(&self) {
        if let Ok(mut pool) = self.db_pool.lock() {
            pool.clear();
        }
    }
    #[cfg(test)]
    pub(crate) fn idle_db_connections(&self) -> usize {
        self.db_pool.lock().map(|pool| pool.len()).unwrap_or(0)
    }
    pub fn accounts(&self) -> Result<Vec<Account>> {
        let db = self.db()?;
        let mut q = db
            .prepare("SELECT data FROM accounts ORDER BY position, rowid")
            .map_err(err)?;
        let rows = q.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        rows.map(|r| serde_json::from_str(&r.map_err(err)?).map_err(err))
            .collect()
    }
    pub(crate) fn accounts_in(db: &Connection) -> Result<Vec<Account>> {
        let mut q = db
            .prepare("SELECT data FROM accounts ORDER BY position, rowid")
            .map_err(err)?;
        let rows = q.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        rows.map(|r| serde_json::from_str(&r.map_err(err)?).map_err(err))
            .collect()
    }
    pub fn account(&self, id: &str) -> Result<Account> {
        crate::remote::ReceiveLookup::new(self)?.account(id)
    }
    pub fn save_account(&self, a: &Account) -> Result<()> {
        a.validate()?;
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        // 更换 EWS 服务器＝更换同步宇宙：旧 SyncState/ItemId 绝不发给新服务器。
        // 与 upsert 同事务清空增量游标与映射、停用 ews: 来源（同 ews_delete_item
        // 模式）；MIME 存档与本地邮件记录一律保留。
        let old: Option<String> = tx
            .query_row("SELECT data FROM accounts WHERE id=?1", [&a.id], |r| {
                r.get(0)
            })
            .optional()
            .map_err(err)?;
        if let Some(data) = old {
            let old: Account = serde_json::from_str(&data).map_err(err)?;
            if old.protocol == "ews"
                && a.protocol == "ews"
                && old.ews_url.trim() != a.ews_url.trim()
            {
                tx.execute("DELETE FROM ews_sync_state WHERE account_id=?1", [&a.id])
                    .map_err(err)?;
                tx.execute("DELETE FROM ews_items WHERE account_id=?1", [&a.id])
                    .map_err(err)?;
                tx.execute(
                    "UPDATE sources SET active=0 WHERE account_id=?1 AND remote_id LIKE 'ews:%'",
                    [&a.id],
                )
                .map_err(err)?;
            }
        }
        tx.execute(
            "INSERT INTO accounts(id,data,position)
             VALUES(?1,?2,COALESCE((SELECT MAX(position)+1 FROM accounts),0))
             ON CONFLICT(id) DO UPDATE SET data=excluded.data",
            params![a.id, serde_json::to_string(a).map_err(err)?],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        self.wake.realtime.notify();
        self.wake.operations.notify();
        self.wake.directory_operations.notify();
        Ok(())
    }
    pub fn reorder_accounts(&self, ids: &[String]) -> Result<()> {
        let mut seen = HashSet::new();
        for id in ids {
            if id.is_empty() || !seen.insert(id.as_str()) {
                return Err("账号排序列表包含重复或无效项".into());
            }
        }
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let existing: Vec<String> = {
            let mut stmt = tx
                .prepare("SELECT id FROM accounts ORDER BY position, rowid")
                .map_err(err)?;
            let rows = stmt.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?
        };
        let existing_set: HashSet<&str> = existing.iter().map(String::as_str).collect();
        if ids.iter().any(|id| !existing_set.contains(id.as_str())) {
            return Err("账号列表已变化，请刷新后重试排序".into());
        }
        let mut ordered = ids.to_vec();
        for id in existing {
            if !seen.contains(id.as_str()) {
                ordered.push(id);
            }
        }
        for (index, id) in ordered.iter().enumerate() {
            tx.execute(
                "UPDATE accounts SET position=?2 WHERE id=?1",
                params![id, index as i64],
            )
            .map_err(err)?;
        }
        tx.commit().map_err(err)
    }
    // Local preferences do not require credentials or a server connection test.
    pub fn edit_account_preferences(&self, account: &Account) -> Result<()> {
        account.validate()?;
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let data: String = tx
            .query_row(
                "SELECT data FROM accounts WHERE id=?1",
                [&account.id],
                |r| r.get(0),
            )
            .map_err(err)?;
        let mut current: Account = serde_json::from_str(&data).map_err(err)?;
        if !current.same_connection(account) {
            return Err("连接配置已变化，请重新验证并保存".into());
        }
        current.name = account.name.clone();
        current.save_locally = account.save_locally;
        tx.execute(
            "UPDATE accounts SET data=?2 WHERE id=?1",
            params![current.id, serde_json::to_string(&current).map_err(err)?],
        )
        .map_err(err)?;
        tx.commit().map_err(err)
    }
    /// Atomically flip `enabled` inside an immediate transaction so toggling
    /// during an active sync never overwrites concurrent `last_sync`, `error`,
    /// preferences, or retention updates.
    pub fn toggle_account_enabled(&self, id: &str) -> Result<bool> {
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let data: String = tx
            .query_row("SELECT data FROM accounts WHERE id=?1", [id], |r| r.get(0))
            .map_err(err)?;
        let mut current: Account = serde_json::from_str(&data).map_err(err)?;
        current.enabled = !current.enabled;
        let enabled = current.enabled;
        tx.execute(
            "UPDATE accounts SET data=?2 WHERE id=?1",
            params![current.id, serde_json::to_string(&current).map_err(err)?],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        self.wake.realtime.notify();
        if enabled {
            self.wake.operations.notify();
            self.wake.directory_operations.notify();
        }
        Ok(enabled)
    }
    // A completed sync may have begun before local preferences were edited.
    pub fn save_sync_status(&self, account: &Account) -> Result<()> {
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let data: Option<String> = tx
            .query_row(
                "SELECT data FROM accounts WHERE id=?1",
                [&account.id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        if let Some(data) = data {
            let mut current: Account = serde_json::from_str(&data).map_err(err)?;
            if current.same_connection(account) {
                // A long sweep may fail after a newer inbox job succeeds. Its
                // old checkpoint must not move the latest success backwards.
                if let Some(incoming) = account
                    .last_sync
                    .as_deref()
                    .and_then(|time| chrono::DateTime::parse_from_rfc3339(time).ok())
                {
                    let prior = current
                        .last_sync
                        .as_deref()
                        .and_then(|time| chrono::DateTime::parse_from_rfc3339(time).ok());
                    if prior.is_none_or(|prior| incoming >= prior) {
                        current.last_sync = account.last_sync.clone();
                    }
                }
                current.error = account.error.clone();
                tx.execute(
                    "UPDATE accounts SET data=?2 WHERE id=?1",
                    params![current.id, serde_json::to_string(&current).map_err(err)?],
                )
                .map_err(err)?;
            }
        }
        tx.commit().map_err(err)
    }
    pub fn edit_account(&self, a: &Account) -> Result<()> {
        let old = self.account(&a.id)?;
        if a.email != old.email {
            return Err("修改邮箱地址请添加新账号，已有存档仍保留原账号来源".into());
        }
        a.validate()?;
        let source_changed = old.protocol != a.protocol
            || old.incoming_host != a.incoming_host
            || old.incoming_port != a.incoming_port
            || old.username != a.username
            || (a.protocol == "ews" && old.ews_url.trim() != a.ews_url.trim());
        let mut next = a.clone();
        next.enabled = old.enabled;
        next.last_sync = if source_changed {
            None
        } else {
            old.last_sync.clone()
        };
        next.error = None;
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        tx.execute(
            "UPDATE accounts SET data=json_set(?2,'$.serverRetentionDays',json_extract(data,'$.serverRetentionDays')) WHERE id=?1",
            params![a.id, serde_json::to_string(&next).map_err(err)?],
        )
        .map_err(err)?;
        if crate::operations::identity(&old) != crate::operations::identity(a) {
            tx.execute("UPDATE folder_health SET identity=?2,reason='账号配置已修改，旧来源须经完整收取重新核对' WHERE account_id=?1", params![a.id,crate::operations::identity(a)]).map_err(err)?;
            tx.execute("UPDATE server_operations SET status='blocked',revision=revision+1,error='账号连接配置已变化，请重新收取后再操作' WHERE account_id=?1 AND status NOT IN ('completed','dismissed')", [&a.id]).map_err(err)?;
        }
        if source_changed {
            let removed = tx
                .execute("DELETE FROM folder_health WHERE account_id=?1", [&a.id])
                .map_err(err)?;
            if removed > 0 {
                tx.execute(
                    "UPDATE conversation_revision SET version=version+1 WHERE id=1",
                    [],
                )
                .map_err(err)?;
            }
            tx.execute("DELETE FROM sources WHERE account_id=?1", [&a.id])
                .map_err(err)?;
            tx.execute("DELETE FROM remote_folders WHERE account_id=?1", [&a.id])
                .map_err(err)?;
            tx.execute("DELETE FROM folder_mappings WHERE account_id=?1", [&a.id])
                .map_err(err)?;
            tx.execute("DELETE FROM folder_retention WHERE account_id=?1", [&a.id])
                .map_err(err)?;
            tx.execute("DELETE FROM sync_failures WHERE account_id=?1", [&a.id])
                .map_err(err)?;
            if a.protocol == "ews" {
                tx.execute("DELETE FROM ews_sync_state WHERE account_id=?1", [&a.id])
                    .map_err(err)?;
                tx.execute("DELETE FROM ews_items WHERE account_id=?1", [&a.id])
                    .map_err(err)?;
            }
        }
        tx.commit().map_err(err)?;
        self.wake.realtime.notify();
        self.wake.operations.notify();
        self.wake.directory_operations.notify();
        Ok(())
    }
    pub fn remove_account(&self, id: &str) -> Result<()> {
        // Remove cache records before deleting online message rows: the
        // message-delete trigger removes index rows but cannot know file names.
        if let Err(error) = crate::read_cache::remove_account(self, id) {
            let _ = self.log(&format!("移除账号前的阅读缓存清理未完成：{error}"));
        }
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        Self::remove_account_in(&tx, id, false)?;
        tx.commit().map_err(err)?;
        self.wake.realtime.notify();
        crate::plugins::tag_actions::forget_credentials(self, id);
        self.log("已移除账号，所有本地存档均已保留")
    }
    pub(crate) fn remove_account_in(
        db: &Connection,
        id: &str,
        archives_deleted: bool,
    ) -> Result<()> {
        db.execute(
            "DELETE FROM messages WHERE account_id=?1 AND json_extract(data,'$.savedLocally')=0",
            [id],
        )
        .map_err(err)?;
        db.execute("DELETE FROM folder_health WHERE account_id=?1", [id])
            .map_err(err)?;
        db.execute("DELETE FROM folder_mappings WHERE account_id=?1", [id])
            .map_err(err)?;
        db.execute("DELETE FROM remote_folders WHERE account_id=?1", [id])
            .map_err(err)?;
        db.execute("DELETE FROM folder_retention WHERE account_id=?1", [id])
            .map_err(err)?;
        db.execute("DELETE FROM sync_failures WHERE account_id=?1", [id])
            .map_err(err)?;
        db.execute("DELETE FROM ews_items WHERE account_id=?1", [id])
            .map_err(err)?;
        db.execute("DELETE FROM ews_sync_state WHERE account_id=?1", [id])
            .map_err(err)?;
        db.execute(
            "UPDATE archive_jobs SET status='cancelled',revision=revision+1,error=CASE WHEN ?2 THEN '账号已移除，本地存档已按确认范围清理' ELSE '账号已移除，本地存档保留' END WHERE json_extract(data,'$.accountId')=?1 AND status!='completed'",
            rusqlite::params![id, archives_deleted],
        )
        .map_err(err)?;
        crate::rule_runs::cancel_account_in(db, id)?;
        db.execute("UPDATE eml_import_jobs SET status='cancelled',revision=revision+1,error='accountRemoved' WHERE account_id=?1 AND status IN ('prepared','queued','running')",[id]).map_err(err)?;
        db.execute("UPDATE eml_import_items SET path='',fingerprint='' WHERE job_id IN (SELECT id FROM eml_import_jobs WHERE account_id=?1)",[id]).map_err(err)?;
        crate::plugins::tag_actions::forget_in(db, id)?;
        db.execute("UPDATE server_operations SET status='blocked',revision=revision+1,error='账号已移除' WHERE account_id=?1 AND status NOT IN ('completed','dismissed')", [id]).map_err(err)?;
        db.execute("DELETE FROM accounts WHERE id=?1", [id])
            .map_err(err)?;
        Ok(())
    }
    pub fn rules(&self) -> Result<Vec<Rule>> {
        let db = self.db()?;
        let mut q = db
            .prepare("SELECT data FROM rules ORDER BY position")
            .map_err(err)?;
        let rows = q.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        rows.map(|r| serde_json::from_str(&r.map_err(err)?).map_err(err))
            .collect()
    }
    pub fn save_rules(&self, rs: &[Rule]) -> Result<()> {
        for r in rs {
            rules::validate(r)?;
        }
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        tx.execute("DELETE FROM rules", []).map_err(err)?;
        for (i, r) in rs.iter().enumerate() {
            tx.execute(
                "INSERT INTO rules VALUES(?1,?2,?3)",
                params![r.id, i, serde_json::to_string(r).map_err(err)?],
            )
            .map_err(err)?;
        }
        let hash = crate::rule_runs::configuration(rs)?;
        let ids = {
            let mut q = tx.prepare("SELECT id FROM rule_runs WHERE status NOT IN ('completed','cancelled') AND json_extract(data,'$.configuration')!=?1").map_err(err)?;
            let rows = q
                .query_map([hash], |row| row.get::<_, String>(0))
                .map_err(err)?;
            rows.collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?
        };
        crate::rule_runs::cancel_in(&tx, &ids)?;
        tx.commit().map_err(err)
    }
    pub fn mail(&self, id: &str) -> Result<Mail> {
        Self::mail_in(&*self.db()?, id)
    }
    pub(crate) fn mail_in(db: &Connection, id: &str) -> Result<Mail> {
        let raw: String = db
            .prepare_cached("SELECT data FROM messages WHERE id=?1")
            .map_err(err)?
            .query_row([id], |r| r.get(0))
            .map_err(err)?;
        serde_json::from_str(&raw).map_err(err)
    }
    #[cfg(test)]
    pub fn update_mail(&self, m: &Mail) -> Result<()> {
        Self::update_mail_in(&*self.db()?, m)
    }
    pub(crate) fn update_mail_in(db: &Connection, m: &Mail) -> Result<()> {
        db.execute(
            "UPDATE messages SET data=?2 WHERE id=?1",
            params![m.id, serde_json::to_string(m).map_err(err)?],
        )
        .map_err(err)?;
        Ok(())
    }
    #[cfg(test)]
    pub fn has_source(&self, account: &str, folder: &str, remote: &str) -> Result<bool> {
        self.db()?.query_row("SELECT EXISTS(SELECT 1 FROM sources WHERE account_id=?1 AND folder=?2 AND remote_id=?3)",params![account,folder,remote],|r|r.get(0)).map_err(err)
    }
    /// EWS SyncState 持久化：同一账号+文件夹只保留最新一页的游标。
    pub fn ews_set_state(&self, account: &str, folder: &str, state: &str) -> Result<()> {
        self.db()?.execute("INSERT INTO ews_sync_state(account_id,folder,state) VALUES(?1,?2,?3) ON CONFLICT(account_id,folder) DO UPDATE SET state=excluded.state", params![account,folder,state]).map_err(err)?;
        Ok(())
    }
    pub fn ews_state(&self, account: &str, folder: &str) -> Result<Option<String>> {
        self.db()?
            .query_row(
                "SELECT state FROM ews_sync_state WHERE account_id=?1 AND folder=?2",
                params![account, folder],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)
    }
    /// 记录 ItemId→ChangeKey 与本地邮件映射；服务器重建同一 ItemId 时重新激活。
    pub fn ews_upsert_item(
        &self,
        account: &str,
        folder: &str,
        item_id: &str,
        change_key: &str,
        mail_id: &str,
    ) -> Result<()> {
        self.db()?.execute("INSERT INTO ews_items(account_id,folder,item_id,change_key,mail_id,active) VALUES(?1,?2,?3,?4,?5,1) ON CONFLICT(account_id,folder,item_id) DO UPDATE SET change_key=excluded.change_key,mail_id=excluded.mail_id,active=1", params![account,folder,item_id,change_key,mail_id]).map_err(err)?;
        Ok(())
    }
    /// 仅活跃条目的 ChangeKey 可用于回写；墓碑条目返回 None。
    pub fn ews_change_key(
        &self,
        account: &str,
        folder: &str,
        item_id: &str,
    ) -> Result<Option<String>> {
        self.db()?
            .query_row(
                "SELECT change_key FROM ews_items WHERE account_id=?1 AND folder=?2 AND item_id=?3 AND active=1",
                params![account, folder, item_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)
    }
    /// 服务器删除：ews_items 置墓碑并停用对应来源。不做 reconcile_folder
    /// 全量对账（EWS 无 IMAP UID 语义），本地存档与 MIME 一律保留。
    pub fn ews_delete_item(&self, account: &str, folder: &str, item_id: &str) -> Result<()> {
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        tx.execute(
            "UPDATE ews_items SET active=0 WHERE account_id=?1 AND folder=?2 AND item_id=?3",
            params![account, folder, item_id],
        )
        .map_err(err)?;
        tx.execute(
            "UPDATE sources SET active=0 WHERE account_id=?1 AND folder=?2 AND remote_id=?3",
            params![account, folder, format!("ews:{item_id}")],
        )
        .map_err(err)?;
        tx.commit().map_err(err)
    }
    /// EWS 同步观察到的服务器已读状态：只更新派生索引（messages.data），
    /// 绝不改写 MIME 存档，也不入队回写。本地导入覆盖（localReadOverride）
    /// 与尚未完成的本地回写意图（queued/running/blocked 且目标值等于当前
    /// 本地值、连接身份一致）优先，服务器观察不得覆盖；已发送/草稿类邮件
    /// 不接受未读观察。返回是否实际发生变更。
    pub(crate) fn ews_merge_server_read(
        &self,
        a: &Account,
        folder: &str,
        item_id: &str,
        read: bool,
        change_key: Option<&str>,
    ) -> Result<bool> {
        let remote = format!("ews:{item_id}");
        let mut db = self.db()?;
        // 未变化的 GetItem 不读取正文，也不占用写锁。
        let candidate = |db: &rusqlite::Connection| -> Result<Option<String>> {
            db.query_row(
                "SELECT m.id FROM sources s JOIN message_listing m ON m.id=s.mail_id AND m.account_id=s.account_id
                 WHERE s.account_id=?1 AND s.folder=?2 AND s.remote_id=?3 AND s.active=1
                   AND json_extract(m.data,'$.isRead')!=?4 AND json_extract(m.data,'$.localReadOverride') IS NULL
                   AND NOT EXISTS(SELECT 1 FROM server_operations o WHERE o.account_id=s.account_id
                       AND o.folder=s.folder AND o.remote_id=s.remote_id AND o.action='read'
                       AND o.status IN ('queued','running','blocked') AND json_extract(o.data,'$.identity')=?5
                       AND json_extract(o.data,'$.mailId')=m.id
                       AND json_extract(o.data,'$.value')=json_extract(m.data,'$.isRead'))",
                params![a.id, folder, remote, read, crate::operations::identity(a)],
                |r| r.get(0)
            ).optional().map_err(err)
        };
        let key = change_key.filter(|key| !key.is_empty());
        if key.is_none() && candidate(&db)?.is_none() {
            return Ok(false);
        }
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let current = crate::remote::account_in(&tx, &a.id)?;
        if !current.enabled || !current.same_connection(a) {
            return Err(crate::network::SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
        }
        if let Some(key) = key {
            tx.execute("UPDATE ews_items SET change_key=?4 WHERE account_id=?1 AND folder=?2 AND item_id=?3 AND active=1 AND change_key!=?4",
                params![a.id, folder, item_id, key]).map_err(err)?;
        }
        let mut changed = false;
        if let Some(id) = candidate(&tx)? {
            if read || !crate::search::is_non_unread_mail(&tx, &id)? {
                tx.execute(
                    "UPDATE messages SET data=json_set(data,'$.isRead',json(?2)) WHERE id=?1",
                    params![id, if read { "true" } else { "false" }],
                )
                .map_err(err)?;
                changed = true;
            }
        }
        tx.commit().map_err(err)?;
        Ok(changed)
    }
    /// 来源对应的本地邮件 id（ingest 只返回是否新邮件，不回传 id）。
    pub(crate) fn source_mail_id(
        &self,
        account: &str,
        folder: &str,
        remote: &str,
    ) -> Result<Option<String>> {
        self.db()?
            .query_row(
                "SELECT mail_id FROM sources WHERE account_id=?1 AND folder=?2 AND remote_id=?3",
                params![account, folder, remote],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)
    }
    pub fn ingest(
        &self,
        a: &Account,
        folder: &str,
        remote: &str,
        raw: &[u8],
        read: bool,
    ) -> Result<bool> {
        self.ingest_with_flags(a, folder, remote, raw, read, false)
    }
    pub(crate) fn ingest_with_flags(
        &self,
        a: &Account,
        folder: &str,
        remote: &str,
        raw: &[u8],
        read: bool,
        starred: bool,
    ) -> Result<bool> {
        let _archive = self.archive_gate.read().map_err(err)?;
        // A cleanup can disable retention while a FETCH is in flight. Do not
        // republish an old request as a local archive after it finishes.
        let mut a = a.clone();
        // Only a confirmed local SMTP record can bypass receiving retention.
        // A real server folder also named Sent must obey the latest scope.
        let local_sent = folder == "Sent" && self.db()?.query_row("SELECT EXISTS(SELECT 1 FROM outbox WHERE id=?1 AND status='sent' AND json_extract(data,'$.accountId')=?2)", params![remote,a.id], |r|r.get::<_,bool>(0)).map_err(err)?;
        if !local_sent {
            if let Ok(current) = self.account(&a.id) {
                a.save_locally &= self.should_save_folder(&current, folder)?;
            }
        }
        let a = &a;
        let (mut mail, _, _) = archive::parse(raw, a, folder)?;
        if !mail.parse_warnings.is_empty() {
            self.log(&format!(
                "文件夹「{folder}」邮件 {remote} 部分内容编码异常；{}：{}",
                if a.save_locally {
                    "完整原件将保留"
                } else {
                    "服务器原件未修改"
                },
                mail.parse_warnings.join("；")
            ))?;
        }
        let save = a.save_locally;
        let hash = if save {
            archive::store_raw(&self.root, raw)?
        } else {
            archive::digest(raw)
        }; // durable, complete MIME before DB success or rule execution
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let existing: Option<String> = tx
            .query_row(
                "SELECT id FROM messages WHERE account_id=?1 AND hash=?2",
                params![a.id, hash],
                |r| r.get(0),
            )
            .optional()
            .map_err(err)?;
        let is_new = existing.is_none();
        let mut upgraded = false;
        if let Some(id) = existing {
            mail.id = id;
            let data: String = tx
                .query_row("SELECT data FROM messages WHERE id=?1", [&mail.id], |r| {
                    r.get(0)
                })
                .map_err(err)?;
            let old: Mail = serde_json::from_str(&data).map_err(err)?;
            if save && !old.saved_locally {
                mail.is_read = old.is_read;
                mail.starred = old.starred;
                mail.local_read_override = old.local_read_override;
                mail.local_star_override = old.local_star_override;
                mail.trashed = old.trashed;
                mail.local_folder = old.local_folder;
                mail.tags = old.tags;
                mail.server_date = old.server_date;
                if mail.date.is_empty() {
                    mail.date = mail.server_date.clone();
                }
                tx.execute(
                    "UPDATE messages SET data=?2,parser_version=?3 WHERE id=?1",
                    params![
                        mail.id,
                        serde_json::to_string(&mail).map_err(err)?,
                        archive::PARSER_VERSION
                    ],
                )
                .map_err(err)?;
                upgraded = true;
            }
        } else {
            // Preserve identity and local actions when an online-only message
            // later gains a complete archive after the account setting changes.
            let previous: Option<String> = tx.query_row("SELECT m.data FROM sources s JOIN messages m ON m.id=s.mail_id WHERE s.account_id=?1 AND s.folder=?2 AND s.remote_id=?3", params![a.id,folder,remote], |r| r.get(0)).optional().map_err(err)?;
            if let Some(data) = previous {
                let old: Mail = serde_json::from_str(&data).map_err(err)?;
                if !old.saved_locally {
                    mail.id = old.id;
                    mail.is_read = old.is_read;
                    mail.starred = old.starred;
                    mail.local_read_override = old.local_read_override;
                    mail.local_star_override = old.local_star_override;
                    mail.trashed = old.trashed;
                    mail.local_folder = old.local_folder;
                    mail.tags = old.tags;
                    mail.server_date = old.server_date;
                }
            } else {
                mail.is_read = read;
                mail.starred = starred;
            }
            mail.saved_locally = save;
            if !save {
                mail.body.clear();
            }
            if mail.date.is_empty() {
                mail.date = mail.server_date.clone();
            }
            tx.execute(
                "INSERT INTO messages(id,account_id,hash,data,parser_version) VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET hash=excluded.hash,data=excluded.data,parser_version=excluded.parser_version",
                params![
                    mail.id,
                    a.id,
                    hash,
                    serde_json::to_string(&mail).map_err(err)?,
                    archive::PARSER_VERSION
                ],
            )
            .map_err(err)?;
        }
        tx.execute("INSERT INTO sources(account_id,folder,remote_id,mail_id) VALUES(?1,?2,?3,?4) ON CONFLICT(account_id,folder,remote_id) DO UPDATE SET mail_id=excluded.mail_id,active=1",params![a.id,folder,remote,mail.id]).map_err(err)?;
        tx.commit().map_err(err)?;
        if save {
            if let Err(error) = crate::read_cache::remove_for_mail(self, &mail.id) {
                let _ = self.log(&format!("完整保存后的阅读缓存清理未完成：{error}"));
            }
        }
        // A deduplicated MIME can acquire its rule source on a later folder scan.
        if is_new || upgraded {
            self.apply_rules(&mail.id)?;
        } else {
            self.apply_rules_inner(&mail.id, true)?;
        }
        Ok(is_new)
    }
    pub fn apply_rules(&self, id: &str) -> Result<u32> {
        self.apply_rules_inner(id, false)
    }
    fn apply_rules_inner(&self, id: &str, remote_only: bool) -> Result<u32> {
        let configured = self.rules()?;
        if remote_only
            && !rules::expand(&configured)
                .iter()
                .any(|r| r.enabled && rules::remote(r))
        {
            return Ok(0);
        }
        self.apply_configured_rules(self.mail(id)?, &configured, remote_only)
    }
    fn apply_configured_rules(
        &self,
        mut m: Mail,
        configured: &[Rule],
        remote_only: bool,
    ) -> Result<u32> {
        let expanded = rules::expand(configured);
        let configured = expanded.as_slice();
        // Freeze the state that first matched this rule chain. Ordered actions
        // legitimately change read/star/folder flags, so later steps must not
        // re-read those flags or "未读 → 标已读 → 归类" would stop after step one.
        let observed = rules::ObservedStatus::of(&m);
        if Self::rule_blocks_move(&*self.db()?, &m.id)? {
            return Ok(0);
        }
        if m.saved_locally && !remote_only {
            archive::read_raw(&self.root, &m.hash)?;
        }
        let non_unread = crate::search::is_non_unread_mail(&*self.db()?, &m.id)?;
        // Determine all required reads/saves before scheduling any earlier MOVE.
        // The continuation owns the full chain and keeps directory tasks held
        // until every ordered step has finished successfully.
        for rule in configured {
            if non_unread && rule.action == "unread" {
                continue;
            }
            let state =
                rules::match_state_observed(rule, &m, Some(observed), rules::body_available(&m));
            if rules::remote(rule) && !self.rule_has_source(rule, &m)? {
                continue;
            }
            let applicable = !remote_only || rules::remote(rule) || rules::saves(rule) || rule.stop;
            if applicable
                && (state == rules::MatchState::NeedsBody
                    || (state == rules::MatchState::Match
                        && !m.saved_locally
                        && (rules::saves(rule)
                            || (rule.action == "serverMove"
                                && self.should_save_folder(
                                    &self.account(&m.account_id)?,
                                    &rule.source_folder,
                                )?))))
            {
                self.defer_rules(&m, observed, configured, 0, remote_only)?;
                return Ok(1);
            }
            if state == rules::MatchState::Match && rule.stop {
                break;
            }
        }
        let mut count = 0;
        for (position, r) in configured.iter().enumerate() {
            if non_unread && r.action == "unread" {
                continue;
            }
            if rules::remote(r) && !self.rule_has_source(r, &m)? {
                continue;
            }
            let state =
                rules::match_state_observed(r, &m, Some(observed), rules::body_available(&m));
            if state == rules::MatchState::NeedsBody
                && (!remote_only || rules::remote(r) || rules::saves(r) || r.stop)
            {
                self.defer_rules(&m, observed, configured, position, remote_only)?;
                count += 1;
                break;
            }
            if remote_only && !rules::remote(&r) {
                if state == rules::MatchState::Match && rules::saves(r) && !m.saved_locally {
                    self.defer_rules(&m, observed, configured, position, remote_only)?;
                    count += 1;
                    break;
                }
                if state == rules::MatchState::Match && r.stop {
                    break;
                }
                continue;
            }
            if state == rules::MatchState::Match {
                if (rules::saves(r)
                    || (r.action == "serverMove"
                        && self
                            .should_save_folder(&self.account(&m.account_id)?, &r.source_folder)?))
                    && !m.saved_locally
                {
                    self.defer_rules(&m, observed, configured, position, remote_only)?;
                    count += 1;
                    break;
                }
                if rules::remote(&r) {
                    if self.apply_remote_rule(&r, &m, false)? {
                        count += 1;
                    } else {
                        continue;
                    }
                    if r.stop || Self::unqueued_rule_failure_in(&*self.db()?, r, &m.id)? {
                        break;
                    }
                    continue;
                }
                let mut db = self.db()?;
                let tx = db
                    .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
                    .map_err(err)?;
                // Merge each local action into the current row. The match still uses
                // the original observed flags, but writes preserve concurrent edits.
                let mut current = Self::mail_in(&tx, &m.id)?;
                let mut applied = true;
                match r.action.as_str() {
                    "localCopy" => {
                        applied = crate::local_folders::copy_mail_in(
                            &tx,
                            &current.id,
                            &current.local_folder,
                            &r.destination,
                        )?;
                    }
                    "folder" | "saveFolder" => {
                        applied = crate::local_folders::move_mail_in(
                            &tx,
                            &current.id,
                            &current.local_folder,
                            &r.destination,
                        )?;
                        current.local_folder = r.destination.clone();
                    }
                    "tag" => {
                        applied =
                            crate::mail_tags::apply_rule_tag(&tx, &mut current, &r.destination)?;
                    }
                    "save" => {}
                    "read" => {
                        current.is_read = true;
                        current.local_read_override = Some(true);
                    }
                    "unread" => {
                        current.is_read = false;
                        current.local_read_override = Some(false);
                    }
                    "star" => {
                        current.starred = true;
                        current.local_star_override = Some(true);
                    }
                    "trash" => current.trashed = true,
                    _ => return Err("未知动作".into()),
                };
                if applied {
                    Self::update_mail_in(&tx, &current)?;
                }
                tx.commit().map_err(err)?;
                m = current;
                if applied {
                    self.log(&format!("规则「{}」已执行 · {}", r.name, m.subject))?;
                    count += 1;
                }
                if r.stop {
                    break;
                }
            }
        }
        Ok(count)
    }
    pub fn reconcile_folder(
        &self,
        account: &str,
        folder: &str,
        remote_ids: &[String],
    ) -> Result<()> {
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let remote_ids: HashSet<&str> = remote_ids.iter().map(String::as_str).collect();
        let sources = {
            let mut query = tx
                .prepare(
                    "SELECT rowid,remote_id,active FROM sources WHERE account_id=?1 AND folder=?2",
                )
                .map_err(err)?;
            let rows = query
                .query_map(params![account, folder], |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, Option<String>>(1)?,
                        row.get::<_, i64>(2)?,
                    ))
                })
                .map_err(err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?
        };
        {
            let mut update = tx
                .prepare("UPDATE sources SET active=?2 WHERE rowid=?1")
                .map_err(err)?;
            for (rowid, id, active) in sources {
                let present = id.as_deref().is_some_and(|id| remote_ids.contains(id));
                if active != i64::from(present) {
                    update.execute(params![rowid, present]).map_err(err)?;
                }
            }
        }
        // Recheck previously unreferenced online mail too. A pending rule or
        // directory operation may have stopped protecting it since the last sync.
        let orphans = {
            let mut query = tx.prepare(
                "SELECT l.id FROM message_listing l
                 WHERE l.account_id=?1 AND json_extract(l.data,'$.savedLocally')=0
                 AND NOT EXISTS(SELECT 1 FROM sources s WHERE s.mail_id=l.id AND s.active=1)
                 AND NOT EXISTS(SELECT 1 FROM rule_runs r WHERE r.mail_id=l.id AND r.status NOT IN ('completed','cancelled'))
                 AND NOT EXISTS(SELECT 1 FROM directory_operations d WHERE d.account_id=l.account_id
                    AND json_extract(d.data,'$.mailId')=l.id AND d.status NOT IN ('completed','cancelled'))",
            ).map_err(err)?;
            let rows = query
                .query_map([account], |row| row.get::<_, String>(0))
                .map_err(err)?;
            rows.collect::<rusqlite::Result<Vec<_>>>().map_err(err)?
        };
        if !orphans.is_empty() {
            let mut delete = tx
                .prepare("DELETE FROM messages WHERE id=?1")
                .map_err(err)?;
            for id in orphans {
                delete.execute([id]).map_err(err)?;
            }
        }
        tx.commit().map_err(err)
    }
    pub fn preview_rule(&self, rule: &Rule) -> Result<Vec<String>> {
        rules::validate(rule)?;
        let mut rule = rule.clone();
        rule.enabled = true;
        let mut db = self.db()?;
        let tx = db.transaction().map_err(err)?;
        let steps = rules::expand(std::slice::from_ref(&rule));
        let mut matches = Vec::new();
        for m in Self::rule_candidates(&tx)? {
            let mut state = rules::match_state(&rule, &m, false);
            if state == rules::MatchState::NeedsBody && m.saved_locally {
                let full = Self::mail_in(&tx, &m.id)?;
                state = rules::match_state(&rule, &full, rules::body_available(&full));
            }
            if state == rules::MatchState::NoMatch {
                continue;
            }
            let available = steps
                .iter()
                .try_fold(false, |found, step| -> Result<bool> {
                    Ok(found || !rules::remote(step) || Self::rule_has_source_in(&tx, step, &m)?)
                })?;
            if available {
                matches.push(if state == rules::MatchState::NeedsBody {
                    format!("{}（等待完整邮件核对）", m.subject)
                } else {
                    m.subject
                });
            }
        }
        Ok(matches)
    }
    fn rule_candidates(db: &Connection) -> Result<Vec<Mail>> {
        let mut query = db
            .prepare("SELECT data FROM message_listing ORDER BY rowid")
            .map_err(err)?;
        let rows = query
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(err)?;
        rows.map(|row| serde_json::from_str(&row.map_err(err)?).map_err(err))
            .collect()
    }
    pub fn run_rules(&self) -> Result<u32> {
        // Freeze the ordered configuration once per historical scan. Use the
        // body-free projection unless a condition actually needs stored text;
        // unrelated archives must not be opened or hashed by a scoped rule.
        let configured = self.rules()?;
        if !configured.iter().any(|r| r.enabled) {
            return Ok(0);
        }
        let mut n = 0;
        for mail in Self::rule_candidates(&*self.db()?)? {
            if configured
                .iter()
                .any(|rule| rules::match_state(rule, &mail, false) != rules::MatchState::NoMatch)
            {
                // Load the current full record only for candidates. Conditions
                // and stop ordering are evaluated again before any mutation.
                n += self.apply_configured_rules(self.mail(&mail.id)?, &configured, false)?;
            }
        }
        Ok(n)
    }
    pub fn log(&self, msg: &str) -> Result<()> {
        crate::diagnostics::append(&self.root, "INFO", "app", msg);
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        tx.execute(
            "INSERT INTO logs(time,message) VALUES(?1,?2)",
            params![chrono::Local::now().format("%m-%d %H:%M").to_string(), msg],
        )
        .map_err(err)?;
        tx.execute(
            "DELETE FROM logs WHERE id <= (SELECT id FROM logs ORDER BY id DESC LIMIT 1 OFFSET 500)",
            [],
        )
        .map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(())
    }
    pub fn log_diagnostic(&self, level: &str, scope: &str, msg: &str) {
        crate::diagnostics::append(&self.root, level, scope, msg);
    }
    pub fn snapshot(&self, q: &Query) -> Result<Snapshot> {
        let db = self.db()?;
        let phrase = crate::search::phrase(&q.search);
        let where_sql = crate::search::listing_predicate(phrase.is_some(), q.exclude_drafts);
        // RFC3339 strings may carry different offsets. Order by the instant,
        // before grouping/pagination; keep unknown dates last and ties stable.
        let mut st=db.prepare(&format!("SELECT data FROM readable_listing listing WHERE {where_sql} ORDER BY julianday(json_extract(data,'$.date')) DESC, id ASC")).map_err(err)?;
        let rows = st
            .query_map(
                params![
                    q.account_id,
                    q.search,
                    q.folder,
                    q.view,
                    q.unread_only,
                    q.starred_only,
                    q.attachments_only,
                    q.search_field,
                    q.remote_folder,
                    phrase.as_deref().unwrap_or(""),
                    Option::<f64>::None,
                    Option::<f64>::None,
                    q.remote_folder_tree,
                    q.remote_folder_delimiter,
                    q.exclude_sent,
                    q.tag
                ],
                |r| r.get::<_, String>(0),
            )
            .map_err(err)?;
        let messages = rows
            .map(|r| serde_json::from_str(&r.map_err(err)?).map_err(err))
            .collect::<Result<Vec<Mail>>>()?;
        let mut messages = match q.list_mode {
            ListMode::Conversations => {
                let index = self.conversation_index(&q.account_id)?;
                crate::conversation::summaries(messages, &index)
            }
            ListMode::Messages => messages
                .into_iter()
                .map(|mut mail| {
                    mail.conversation_id.clear();
                    mail.conversation_count = 1;
                    mail
                })
                .collect(),
        };
        let matched = messages.len() as u64;
        messages.truncate(q.limit.clamp(1, 5000) as usize);
        self.snapshot_metadata(&db, messages, matched)
    }
    pub(crate) fn snapshot_metadata(
        &self,
        db: &Connection,
        messages: Vec<Mail>,
        matched: u64,
    ) -> Result<Snapshot> {
        let revision: i64 = db
            .query_row("SELECT version FROM query_revision WHERE id=1", [], |r| {
                r.get(0)
            })
            .map_err(err)?;
        let cached = self
            .counters_cache
            .lock()
            .map_err(err)?
            .as_ref()
            .filter(|(cached_revision, _)| *cached_revision == revision)
            .map(|(_, counts)| counts.clone());
        let (stats, folders, remote_folder_unread, account_starred_unread) = if let Some(counts) =
            cached
        {
            (
                counts.stats,
                counts.folders,
                counts.remote_folder_unread,
                counts.account_starred_unread,
            )
        } else {
            let mut stats=db.query_row("SELECT COUNT(*),COALESCE(SUM(CASE WHEN saved_locally=1 THEN size ELSE 0 END),0),COALESCE(SUM(saved_locally),0) FROM search_documents",[],|r|Ok(Stats{total:r.get(0)?,saved:r.get(2)?,unread:0,bytes:r.get(1)?,index_bytes:0})).map_err(err)?;
            let non_unread = crate::search::non_unread_mail_predicate("listing");
            stats.unread = db.query_row(
                    &format!("SELECT COUNT(*) FROM readable_listing listing JOIN search_documents d ON d.mail_id=listing.id
                     WHERE d.is_read=0 AND d.trashed=0 AND NOT ({non_unread})"),
                    [],
                    |row| row.get(0),
                ).map_err(err)?;
            let folders = crate::local_folders::merged_names(db)?;
            let mut counts = db.prepare(&format!("WITH unread_sources AS (
                    SELECT s.account_id,s.folder,s.mail_id FROM trusted_sources s
                    JOIN search_documents d ON d.mail_id=s.mail_id AND d.account_id=s.account_id
                    JOIN message_listing listing ON listing.id=s.mail_id
                    WHERE s.active=1 AND d.is_read=0 AND d.trashed=0 AND NOT ({non_unread})
                ) SELECT f.account_id,f.name,
                    COUNT(DISTINCT CASE WHEN u.folder=f.name THEN u.mail_id END),
                    COUNT(DISTINCT u.mail_id)
                    FROM remote_folders f LEFT JOIN unread_sources u ON u.account_id=f.account_id
                    AND (u.folder=f.name OR (
                        COALESCE(json_extract(f.data,'$.delimiter'),'')!='' AND
                        substr(u.folder,1,length(f.name||json_extract(f.data,'$.delimiter')))=f.name||json_extract(f.data,'$.delimiter')
                    )) GROUP BY f.account_id,f.name")).map_err(err)?;
            let remote_folder_unread = counts
                .query_map([], |r| {
                    Ok(RemoteFolderUnread {
                        account_id: r.get(0)?,
                        name: r.get(1)?,
                        direct: r.get(2)?,
                        tree: r.get(3)?,
                    })
                })
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            let mut starred = db
                    .prepare(&format!(
                        "SELECT d.account_id,COUNT(*) FROM search_documents d
                    JOIN readable_listing listing ON listing.id=d.mail_id
                    WHERE d.is_read=0 AND d.starred=1 AND d.trashed=0 AND NOT ({non_unread}) GROUP BY d.account_id",
                    ))
                    .map_err(err)?;
            let account_starred_unread = starred
                .query_map([], |r| {
                    Ok(AccountUnread {
                        account_id: r.get(0)?,
                        unread: r.get(1)?,
                    })
                })
                .map_err(err)?
                .collect::<std::result::Result<Vec<_>, _>>()
                .map_err(err)?;
            *self.counters_cache.lock().map_err(err)? = Some((
                revision,
                CachedCounts {
                    stats: stats.clone(),
                    folders: folders.clone(),
                    remote_folder_unread: remote_folder_unread.clone(),
                    account_starred_unread: account_starred_unread.clone(),
                },
            ));
            (stats, folders, remote_folder_unread, account_starred_unread)
        };
        let mut stats = stats;
        stats.index_bytes = self.index_size_bytes();
        let mut ls = db
            .prepare("SELECT time || '  ' || message FROM logs ORDER BY id DESC LIMIT 30")
            .map_err(err)?;
        let logs = ls
            .query_map([], |r| {
                r.get::<_, String>(0)
                    .map(|message| crate::remote::display_activity(&message))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<String>, _>>()
            .map_err(err)?;
        Ok(Snapshot {
            accounts: json_rows::<Account>(
                db,
                "SELECT data FROM accounts ORDER BY position, rowid",
            )?
            .into_iter()
            .map(|mut account| {
                account.error = account
                    .error
                    .as_deref()
                    .map(crate::remote::display_activity);
                account
            })
            .collect(),
            rules: json_rows(db, "SELECT data FROM rules ORDER BY position")?,
            messages,
            folders,
            tags: crate::mail_tags::names(db)?,
            external_tags: crate::plugins::tag_projection::catalog(db)?,
            stats,
            logs,
            data_dir: crate::archive_location::display_path(&self.root),
            matched,
            remote_folders: self.remote_folders_in(db, None)?,
            remote_folder_unread,
            account_starred_unread,
        })
    }
    fn index_size_bytes(&self) -> u64 {
        [
            "mail.sqlite3",
            "mail.sqlite3-wal",
            "mail.sqlite3-shm",
            "mail.sqlite3-journal",
        ]
        .into_iter()
        .filter_map(|name| fs::metadata(self.root.join(name)).ok())
        .filter(|metadata| metadata.is_file())
        .map(|metadata| metadata.len())
        .sum()
    }
    pub fn detail(&self, id: &str) -> Result<Detail> {
        let mut mail = self.mail(id)?;
        let (conversation_id, conversation_count) = self.conversation_position(&mail)?;
        mail.conversation_id = conversation_id;
        mail.conversation_count = conversation_count;
        if mail.source_folder.is_empty() {
            if let Ok((folder, _)) = self.source(&mail.id) {
                mail.source_folder = folder;
            }
        }
        let raw = self.message_raw(&mail)?;
        let (parsed, html, attachments, pgp) = crate::openpgp::parse_for_reading(
            self,
            &raw,
            &self.account_for_mail(&mail),
            &mail.source_folder,
        )?;
        mail.body = parsed.body;
        mail.has_attachments = parsed.has_attachments;
        mail.sender_on_behalf_of = parsed.sender_on_behalf_of;
        let (reply_to, to, cc, bcc) = archive::reply_addresses(&raw)?;
        Ok(Detail {
            original_hash: archive::digest(&raw),
            mail,
            html,
            attachments,
            reply_to,
            to,
            cc,
            bcc,
            pgp,
        })
    }
    fn reparse(&self, mail: &Mail) -> Result<(Mail, String, Vec<AttachmentInfo>)> {
        let raw = archive::read_raw(&self.root, &mail.hash)?;
        let fake = self.account_for_mail(mail);
        archive::parse(&raw, &fake, &mail.source_folder)
    }
    pub(crate) fn account_for_mail(&self, mail: &Mail) -> Account {
        Account {
            id: mail.account_id.clone(),
            email: mail.account_email.clone(),
            name: String::new(),
            provider: String::new(),
            protocol: "imap".into(),
            incoming_host: String::new(),
            incoming_port: 993,
            incoming_tls: "tls".into(),
            smtp_host: String::new(),
            smtp_port: 465,
            smtp_tls: "tls".into(),
            username: String::new(),
            smtp_username: String::new(),
            auth: "password".into(),
            oauth_client_id: String::new(),
            enabled: false,
            save_locally: true,
            server_retention_days: None,
            last_sync: None,
            error: None,
            ews_url: String::new(),
        }
    }
    fn refresh_archive_metadata(&self) -> Result<()> {
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let rows = tx
            .prepare("SELECT data, parser_version FROM messages WHERE parser_version < ?1")
            .map_err(err)?
            .query_map([archive::PARSER_VERSION], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, i64>(1)?))
            })
            .map_err(err)?
            .collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?;
        let mut failed = 0;
        for (data, version) in rows {
            let mut mail: Mail = serde_json::from_str(&data).map_err(err)?;
            if version >= 3 {
                // The record already carries the full parsed shape; only the
                // headers added later are missing, so skip decoding bodies and
                // attachments for the whole archive.
                let Ok(raw) = archive::read_raw(&self.root, &mail.hash) else {
                    if !mail.saved_locally {
                        // Online-only records never had an archived original.
                        // Their stored headers may predate Sender/Cc support and
                        // cannot be re-read locally. Mark them unknown so the next
                        // sync fetches and persists the live header block.
                        mail.header_metadata_known = false;
                        tx.execute(
                            "UPDATE messages SET data=?2,parser_version=?3 WHERE id=?1",
                            params![
                                mail.id,
                                serde_json::to_string(&mail).map_err(err)?,
                                archive::PARSER_VERSION
                            ],
                        )
                        .map_err(err)?;
                        continue;
                    }
                    failed += 1;
                    continue;
                };
                let Ok((cc, priority, sender_on_behalf_of)) = archive::header_metadata(&raw) else {
                    failed += 1;
                    continue;
                };
                mail.cc = cc;
                mail.priority = priority;
                mail.sender_on_behalf_of = sender_on_behalf_of;
                mail.header_metadata_known = true;
            } else {
                let Ok((parsed, _, _)) = self.reparse(&mail) else {
                    // Missing/corrupt archives remain unchanged and retry next startup.
                    failed += 1;
                    continue;
                };
                mail.date = if parsed.date.is_empty() {
                    mail.server_date.clone()
                } else {
                    parsed.date
                };
                mail.sender = parsed.sender;
                mail.sender_on_behalf_of = parsed.sender_on_behalf_of;
                mail.recipients = parsed.recipients;
                mail.cc = parsed.cc;
                mail.priority = parsed.priority;
                mail.header_metadata_known = parsed.header_metadata_known;
                mail.subject = parsed.subject;
                mail.body = parsed.body;
                mail.preview = parsed.preview;
                mail.message_id = parsed.message_id;
                mail.in_reply_to = parsed.in_reply_to;
                mail.references = parsed.references;
            }
            tx.execute(
                "UPDATE messages SET data=?2,parser_version=?3 WHERE id=?1",
                params![
                    mail.id,
                    serde_json::to_string(&mail).map_err(err)?,
                    archive::PARSER_VERSION
                ],
            )
            .map_err(err)?;
        }
        tx.commit().map_err(err)?;
        if failed > 0 {
            self.log(&format!(
                "{failed} 封存档因文件缺失、校验或解析失败，未更新显示信息；原记录已保留"
            ))?;
        }
        Ok(())
    }
    pub fn drafts(&self) -> Result<Vec<Compose>> {
        let db = self.db()?;
        let mut q = db
            .prepare("SELECT data FROM drafts ORDER BY rowid DESC")
            .map_err(err)?;
        let rows = q.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        rows.map(|r| serde_json::from_str(&r.map_err(err)?).map_err(err))
            .collect()
    }
    pub fn save_draft(&self, d: &Compose) -> Result<()> {
        self.save_draft_with_files(d)
    }
    pub(crate) fn save_draft_record(&self, d: &Compose) -> Result<()> {
        let db = self.db()?;
        let locked: bool = db.query_row("SELECT EXISTS(SELECT 1 FROM outbox WHERE id=?1 AND status IN ('scheduled','overdue','paused','sending','sent'))", [&d.id], |r| r.get(0)).map_err(err)?;
        if locked {
            return Err("邮件已进入发送记录，请在那里修改计划或取消后编辑".into());
        }
        db.execute(
            "INSERT INTO drafts VALUES(?1,?2) ON CONFLICT(id) DO UPDATE SET data=excluded.data",
            params![d.id, serde_json::to_string(d).map_err(err)?],
        )
        .map_err(err)?;
        Ok(())
    }
    pub fn backup(&self, destination: &Path) -> Result<String> {
        let _archive = self.archive_gate.read().map_err(err)?;
        let folder = destination.join(format!(
            "Mail-backup-{}-{}",
            chrono::Local::now().format("%Y%m%d-%H%M%S"),
            &uuid::Uuid::new_v4().to_string()[..8]
        ));
        fs::create_dir_all(folder.join("archive")).map_err(err)?;
        let db = self.db()?;
        db.execute(
            "VACUUM INTO ?1",
            [folder.join("snapshot.sqlite3").to_string_lossy().as_ref()],
        )
        .map_err(err)?;
        let snap = Connection::open(folder.join("snapshot.sqlite3")).map_err(err)?;
        let mut stmt = snap
            .prepare("SELECT DISTINCT hash FROM messages WHERE COALESCE(json_extract(data,'$.savedLocally'),1)=1")
            .map_err(err)?;
        for h in stmt.query_map([], |r| r.get::<_, String>(0)).map_err(err)? {
            let hash = h.map_err(err)?;
            archive::atomic_write(
                &folder.join("archive").join(format!("{hash}.eml")),
                &archive::read_raw(&self.root, &hash)?,
            )?;
        }
        drop(stmt);
        snap.execute_batch("DELETE FROM eml_import_items; DELETE FROM eml_import_jobs; DELETE FROM accounts; DELETE FROM folder_retention; DELETE FROM archive_jobs; DELETE FROM rule_runs; DELETE FROM drafts; DELETE FROM compose_files; DELETE FROM compose_sessions; DELETE FROM outbox; DELETE FROM sent_uploads; DELETE FROM logs; DELETE FROM server_operations; DELETE FROM folder_health; DELETE FROM sync_failures; DELETE FROM directory_operations; DELETE FROM rule_executions; DELETE FROM desktop_plugins; DELETE FROM desktop_plugin_runtime; DELETE FROM plugin_tag_accounts; DELETE FROM plugin_tag_catalog; DELETE FROM plugin_tag_links; DELETE FROM plugin_tag_local_options; DELETE FROM plugin_tag_local_owned; UPDATE messages SET data=json_remove(data,'$.remoteTags') WHERE json_array_length(data,'$.remoteTags')>0; DROP TABLE IF EXISTS netease_tag_accounts; VACUUM;").map_err(err)?;
        archive::atomic_write(
            &folder.join("manifest.json"),
            br#"{"format":"mail-desktop-archive","version":1}"#,
        )?;
        Ok(folder.to_string_lossy().into())
    }
    pub fn restore(&self, folder: &Path) -> Result<usize> {
        let _archive = self.archive_gate.read().map_err(err)?;
        let manifest: serde_json::Value =
            serde_json::from_slice(&fs::read(folder.join("manifest.json")).map_err(err)?)
                .map_err(err)?;
        if manifest["format"] != "mail-desktop-archive" || manifest["version"] != 1 {
            return Err("不支持的备份格式".into());
        }
        let source = Connection::open_with_flags(
            folder.join("snapshot.sqlite3"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .map_err(err)?;
        let mut q = source.prepare("SELECT data FROM messages").map_err(err)?;
        let rows = q.query_map([], |r| r.get::<_, String>(0)).map_err(err)?;
        let mut messages = Vec::new();
        for row in rows {
            let m: Mail = serde_json::from_str(&row.map_err(err)?).map_err(err)?;
            if !m.saved_locally {
                continue;
            }
            let raw = archive::read_raw(folder, &m.hash)?;
            archive::store_raw(&self.root, &raw)?;
            if m.saved_locally {
                messages.push(m);
            }
        }
        let has_table = |name: &str| -> Result<bool> {
            source
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type='table' AND name=?1)",
                    [name],
                    |r| r.get(0),
                )
                .map_err(err)
        };
        let mut restored_rules = Vec::<Rule>::new();
        if has_table("rules")? {
            let mut q = source
                .prepare("SELECT data FROM rules ORDER BY position")
                .map_err(err)?;
            for row in q.query_map([], |r| r.get::<_, String>(0)).map_err(err)? {
                let rule: Rule = serde_json::from_str(&row.map_err(err)?).map_err(err)?;
                rules::validate(&rule)?;
                restored_rules.push(rule);
            }
        }
        let mut restored_contacts = Vec::<Contact>::new();
        if has_table("contacts")? {
            let mut q = source
                .prepare("SELECT id,name,email FROM contacts ORDER BY rowid")
                .map_err(err)?;
            for row in q
                .query_map([], |r| {
                    Ok(Contact {
                        id: r.get(0)?,
                        name: r.get(1)?,
                        email: r.get(2)?,
                    })
                })
                .map_err(err)?
            {
                let contact = row.map_err(err)?;
                if contact.id.is_empty()
                    || contact.email.parse::<lettre::Address>().is_err()
                    || contact.name.contains(['\r', '\n'])
                {
                    return Err("备份中的联系人信息无效".into());
                }
                restored_contacts.push(contact);
            }
        }
        let mut restored_tags = Vec::<String>::new();
        if has_table("mail_tags")? {
            let mut q = source
                .prepare("SELECT name FROM mail_tags ORDER BY position,name COLLATE NOCASE")
                .map_err(err)?;
            for row in q.query_map([], |r| r.get::<_, String>(0)).map_err(err)? {
                let name = row.map_err(err)?;
                if name.trim().is_empty()
                    || name.chars().count() > 48
                    || name.contains(['\r', '\n', '\0'])
                {
                    return Err("备份中的标签名称无效".into());
                }
                restored_tags.push(name);
            }
        }
        let mut restored_folders = Vec::<String>::new();
        if has_table("local_folders")? {
            let mut q = source
                .prepare("SELECT name FROM local_folders ORDER BY name COLLATE NOCASE,name")
                .map_err(err)?;
            for row in q.query_map([], |r| r.get::<_, String>(0)).map_err(err)? {
                restored_folders.push(crate::local_folders::validated_name(&row.map_err(err)?)?);
            }
        }
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let mut count = 0;
        for m in messages {
            count += tx
                .execute(
                    "INSERT OR IGNORE INTO messages(id,account_id,hash,data) VALUES(?1,?2,?3,?4)",
                    params![
                        m.id,
                        m.account_id,
                        m.hash,
                        serde_json::to_string(&m).map_err(err)?
                    ],
                )
                .map_err(err)?;
        }
        if has_table("mail_local_folders")? {
            let mut q = source
                .prepare("SELECT mail_id,folder FROM mail_local_folders")
                .map_err(err)?;
            let rows = q
                .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
                .map_err(err)?;
            for row in rows {
                let (mail_id, folder) = row.map_err(err)?;
                let folder = crate::local_folders::validated_name(&folder)?;
                tx.execute(
                    "INSERT OR IGNORE INTO mail_local_folders(mail_id,folder)
                     SELECT ?1,?2 WHERE EXISTS(SELECT 1 FROM messages WHERE id=?1)",
                    params![mail_id, folder],
                )
                .map_err(err)?;
            }
        }
        if has_table("message_imports")? {
            let mut q = source
                .prepare("SELECT mail_id,hash,imported_at FROM message_imports")
                .map_err(err)?;
            let rows = q
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(err)?;
            for row in rows {
                let (id, hash, time) = row.map_err(err)?;
                tx.execute("INSERT OR IGNORE INTO message_imports(mail_id,hash,imported_at) SELECT ?1,?2,?3 WHERE EXISTS(SELECT 1 FROM messages WHERE id=?1 AND hash=?2 AND COALESCE(json_extract(data,'$.savedLocally'),1)=1)",params![id,hash,time]).map_err(err)?;
            }
        }
        let mut position: i64 = tx
            .query_row("SELECT COALESCE(MAX(position),-1)+1 FROM rules", [], |r| {
                r.get(0)
            })
            .map_err(err)?;
        let mut rule_count = 0;
        for rule in restored_rules {
            let n = tx
                .execute(
                    "INSERT OR IGNORE INTO rules(id,position,data) VALUES(?1,?2,?3)",
                    params![
                        rule.id,
                        position,
                        serde_json::to_string(&rule).map_err(err)?
                    ],
                )
                .map_err(err)?;
            position += n as i64;
            rule_count += n;
        }
        let mut contact_count = 0;
        for contact in restored_contacts {
            contact_count += tx
                .execute(
                    "INSERT OR IGNORE INTO contacts(id,name,email) VALUES(?1,?2,?3)",
                    params![contact.id, contact.name, contact.email],
                )
                .map_err(err)?;
        }
        let mut tag_count = 0;
        let mut tag_position: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position),-1)+1 FROM mail_tags",
                [],
                |row| row.get(0),
            )
            .map_err(err)?;
        for tag in restored_tags {
            let inserted = tx
                .execute(
                    "INSERT OR IGNORE INTO mail_tags(name,position) VALUES(?1,?2)",
                    params![tag, tag_position],
                )
                .map_err(err)?;
            tag_count += inserted;
            tag_position += inserted as i64;
        }
        let mut folder_count = 0;
        for folder in restored_folders {
            folder_count += tx
                .execute(
                    "INSERT OR IGNORE INTO local_folders(name) VALUES(?1)",
                    [folder],
                )
                .map_err(err)?;
        }
        tx.commit().map_err(err)?;
        self.refresh_archive_metadata()?;
        self.log(&format!(
            "备份恢复：新增 {count} 封邮件、{rule_count} 条规则、{contact_count} 位联系人、{tag_count} 个标签、{folder_count} 个本地文件夹"
        ))?;
        Ok(count)
    }
}

pub(crate) fn json_rows<T: serde::de::DeserializeOwned>(
    db: &Connection,
    sql: &str,
) -> Result<Vec<T>> {
    let mut query = db.prepare(sql).map_err(err)?;
    let rows = query
        .query_map([], |r| r.get::<_, String>(0))
        .map_err(err)?;
    rows.map(|r| serde_json::from_str(&r.map_err(err)?).map_err(err))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ews_state_and_items_roundtrip_delete_and_reactivate() {
        let temp = tempfile::tempdir().unwrap();
        let s = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        s.save_account(&a).unwrap();
        assert!(s.ews_state(&a.id, "INBOX").unwrap().is_none());
        s.ews_set_state(&a.id, "INBOX", "S1").unwrap();
        s.ews_set_state(&a.id, "INBOX", "S2").unwrap();
        assert_eq!(s.ews_state(&a.id, "INBOX").unwrap().unwrap(), "S2");
        s.ingest(&a, "INBOX", "ews:ITEM_A", &crate::tests::raw(), false)
            .unwrap();
        let mail_id = s
            .source_mail_id(&a.id, "INBOX", "ews:ITEM_A")
            .unwrap()
            .unwrap();
        s.ews_upsert_item(&a.id, "INBOX", "ITEM_A", "CK1", &mail_id)
            .unwrap();
        s.ews_upsert_item(&a.id, "INBOX", "ITEM_A", "CK2", &mail_id)
            .unwrap();
        assert_eq!(
            s.ews_change_key(&a.id, "INBOX", "ITEM_A").unwrap().unwrap(),
            "CK2"
        );
        s.ews_delete_item(&a.id, "INBOX", "ITEM_A").unwrap();
        assert!(s
            .ews_change_key(&a.id, "INBOX", "ITEM_A")
            .unwrap()
            .is_none());
        let active: i64 = s
            .db()
            .unwrap()
            .query_row(
                "SELECT active FROM sources WHERE account_id=?1 AND folder='INBOX' AND remote_id='ews:ITEM_A'",
                [&a.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(active, 0);
        assert!(s.mail(&mail_id).is_ok());
        // 服务器重建同一 ItemId 时重新激活并刷新 ChangeKey。
        s.ews_upsert_item(&a.id, "INBOX", "ITEM_A", "CK3", &mail_id)
            .unwrap();
        assert_eq!(
            s.ews_change_key(&a.id, "INBOX", "ITEM_A").unwrap().unwrap(),
            "CK3"
        );
    }
    #[test]
    fn save_account_ews_url_change_resets_sync_state_and_sources() {
        let temp = tempfile::tempdir().unwrap();
        let s = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        s.save_account(&a).unwrap();
        s.ews_set_state(&a.id, "INBOX", "S1").unwrap();
        s.ingest(&a, "INBOX", "ews:ITEM_A", &crate::tests::raw(), false)
            .unwrap();
        let mail_id = s
            .source_mail_id(&a.id, "INBOX", "ews:ITEM_A")
            .unwrap()
            .unwrap();
        s.ews_upsert_item(&a.id, "INBOX", "ITEM_A", "CK1", &mail_id)
            .unwrap();
        // 同一端点重复保存（trim 后相同）：游标与映射保留。
        let mut same = a.clone();
        same.ews_url = format!("{} ", a.ews_url);
        s.save_account(&same).unwrap();
        assert_eq!(s.ews_state(&a.id, "INBOX").unwrap().unwrap(), "S1");
        assert_eq!(
            s.ews_change_key(&a.id, "INBOX", "ITEM_A").unwrap().unwrap(),
            "CK1"
        );
        // 更换服务器：旧 SyncState/ItemId 绝不发给新服务器；来源停用，存档保留。
        let mut moved = a.clone();
        moved.ews_url = "https://other.example.com/EWS/Exchange.asmx".into();
        s.save_account(&moved).unwrap();
        assert!(s.ews_state(&a.id, "INBOX").unwrap().is_none());
        assert!(s
            .ews_change_key(&a.id, "INBOX", "ITEM_A")
            .unwrap()
            .is_none());
        let remaining: i64 = s
            .db()
            .unwrap()
            .query_row(
                "SELECT (SELECT count(*) FROM ews_items)+(SELECT count(*) FROM ews_sync_state)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(remaining, 0);
        let active: i64 = s
            .db()
            .unwrap()
            .query_row(
                "SELECT active FROM sources WHERE account_id=?1 AND folder='INBOX' AND remote_id='ews:ITEM_A'",
                [&a.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(active, 0);
        assert!(s.mail(&mail_id).is_ok());
        assert_eq!(
            crate::archive::read_raw(&s.root, &s.mail(&mail_id).unwrap().hash).unwrap(),
            crate::tests::raw()
        );
    }
    #[test]
    fn edit_account_ews_url_change_resets_sync_state_and_sources() {
        let temp = tempfile::tempdir().unwrap();
        let s = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        s.save_account(&a).unwrap();
        s.ews_set_state(&a.id, "INBOX", "S1").unwrap();
        s.ingest(&a, "INBOX", "ews:ITEM_A", &crate::tests::raw(), false)
            .unwrap();
        let mail_id = s
            .source_mail_id(&a.id, "INBOX", "ews:ITEM_A")
            .unwrap()
            .unwrap();
        s.ews_upsert_item(&a.id, "INBOX", "ITEM_A", "CK1", &mail_id)
            .unwrap();
        // 仅改显示名：游标与映射保留。
        let mut renamed = a.clone();
        renamed.name = "新名字".into();
        s.edit_account(&renamed).unwrap();
        assert_eq!(s.ews_state(&a.id, "INBOX").unwrap().unwrap(), "S1");
        // UI 编辑路径换服务器：与 save_account 同一语义，旧游标/映射清空。
        let mut moved = a.clone();
        moved.ews_url = "https://other.example.com/EWS/Exchange.asmx".into();
        s.edit_account(&moved).unwrap();
        assert!(s.ews_state(&a.id, "INBOX").unwrap().is_none());
        assert!(s
            .ews_change_key(&a.id, "INBOX", "ITEM_A")
            .unwrap()
            .is_none());
        assert!(s.mail(&mail_id).is_ok());
    }
    #[test]
    fn remove_account_clears_ews_tables() {
        let temp = tempfile::tempdir().unwrap();
        let s = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        s.save_account(&a).unwrap();
        s.ews_set_state(&a.id, "INBOX", "S1").unwrap();
        s.ingest(&a, "INBOX", "ews:ITEM_A", &crate::tests::raw(), false)
            .unwrap();
        let mail_id = s
            .source_mail_id(&a.id, "INBOX", "ews:ITEM_A")
            .unwrap()
            .unwrap();
        s.ews_upsert_item(&a.id, "INBOX", "ITEM_A", "CK1", &mail_id)
            .unwrap();
        s.remove_account(&a.id).unwrap();
        let remaining: i64 = s
            .db()
            .unwrap()
            .query_row(
                "SELECT (SELECT count(*) FROM ews_items)+(SELECT count(*) FROM ews_sync_state)",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(remaining, 0);
        assert!(s.mail(&mail_id).is_ok());
    }
}
