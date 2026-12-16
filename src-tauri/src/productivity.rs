use crate::{archive, models::*, store::Store};
use rusqlite::{params, OptionalExtension};
use std::collections::BTreeMap;

#[derive(Default)]
pub struct SyncSchedule {
    last_sync: Option<i64>,
    last_tick: Option<i64>,
    wake_pending: bool,
}
impl SyncSchedule {
    pub fn due(&mut self, now: i64, interval: i64) -> bool {
        if self
            .last_tick
            .is_some_and(|last| now - last > 45 || now < last)
        {
            self.wake_pending = true;
        }
        self.last_tick = Some(now);
        self.wake_pending || self.last_sync.is_none_or(|last| now - last >= interval)
    }
    pub fn completed(&mut self, now: i64) {
        self.last_sync = Some(now);
        self.last_tick = Some(now);
        self.wake_pending = false;
    }
}

impl Store {
    pub fn interface_language(&self) -> Result<String> {
        let language: Option<String> = self
            .db()?
            .query_row(
                "SELECT data FROM preferences WHERE key='interface-language'",
                [],
                |row| row.get(0),
            )
            .optional()
            .map_err(err)?;
        match language.as_deref() {
            None => Ok(crate::interface_language::default_language().into()),
            Some("zh-CN") => Ok("zh-CN".into()),
            Some("en") => Ok("en".into()),
            _ => Err("Invalid interface language".into()),
        }
    }
    pub fn save_interface_language(&self, language: &str) -> Result<()> {
        if !["zh-CN", "en"].contains(&language) {
            return Err("Invalid interface language".into());
        }
        self.db()?.execute(
            "INSERT INTO preferences(key,data) VALUES('interface-language',?1) ON CONFLICT(key) DO UPDATE SET data=excluded.data",
            [language],
        ).map_err(err)?;
        Ok(())
    }
    #[cfg(test)]
    pub fn unread_total(&self) -> Result<u64> {
        Self::unread_total_in(&*self.db()?)
    }
    fn unread_total_in(db: &rusqlite::Connection) -> Result<u64> {
        let non_unread = crate::search::non_unread_mail_predicate("listing");
        db.query_row(
            &format!("SELECT COUNT(*) FROM readable_listing listing JOIN search_documents d ON d.mail_id=listing.id WHERE d.is_read=0 AND d.trashed=0 AND NOT ({non_unread})"),
            [],
            |row| row.get(0),
        ).map_err(err)
    }
    pub(crate) fn unread_total_if_changed(
        &self,
        previous: Option<i64>,
    ) -> Result<Option<(i64, u64)>> {
        let db = self.db()?;
        let tx = db.unchecked_transaction().map_err(err)?;
        let revision = tx
            .query_row("SELECT version FROM query_revision WHERE id=1", [], |row| {
                row.get(0)
            })
            .map_err(err)?;
        if previous == Some(revision) {
            return Ok(None);
        }
        Ok(Some((revision, Self::unread_total_in(&tx)?)))
    }
    pub fn preferences(&self) -> Result<Preferences> {
        Self::preferences_in(&*self.db()?)
    }
    fn preferences_in(db: &rusqlite::Connection) -> Result<Preferences> {
        let data: Option<String> = db
            .query_row("SELECT data FROM preferences WHERE key='sync'", [], |r| {
                r.get(0)
            })
            .optional()
            .map_err(err)?;
        data.map(|data| serde_json::from_str(&data).map_err(err))
            .unwrap_or(Ok(Preferences::default()))
    }
    #[cfg(test)]
    pub fn save_preferences(&self, p: &Preferences) -> Result<()> {
        self.update_preferences(|preferences| *preferences = p.clone())
    }
    pub(crate) fn update_preferences<T>(
        &self,
        update: impl FnOnce(&mut Preferences) -> T,
    ) -> Result<T> {
        let result = self.write_preferences(update)?;
        if let Err(error) = crate::read_cache::prune(self) {
            let _ = self.log(&format!("阅读缓存设置已保存，但清理未完成：{error}"));
        }
        Ok(result)
    }
    pub(crate) fn set_ai_enabled(&self, enabled: bool) -> Result<bool> {
        self.write_preferences(|preferences| {
            std::mem::replace(&mut preferences.ai_enabled, enabled) != enabled
        })
    }
    pub(crate) fn set_mail_tabs_enabled(&self, enabled: bool) -> Result<()> {
        self.write_preferences(|preferences| preferences.mail_tabs_enabled = enabled)
    }
    fn write_preferences<T>(&self, update: impl FnOnce(&mut Preferences) -> T) -> Result<T> {
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
            .map_err(err)?;
        let mut p = Self::preferences_in(&tx)?;
        let result = update(&mut p);
        if let Some(proxy) = &p.proxy {
            proxy.validate()?;
        }
        if ![1, 5, 10, 15, 30, 60].contains(&p.sync_interval_minutes) {
            return Err("请选择有效的后台检查间隔".into());
        }
        crate::read_cache::validate_preferences(&p)?;
        tx.execute("INSERT INTO preferences(key,data) VALUES('sync',?1) ON CONFLICT(key) DO UPDATE SET data=excluded.data",[serde_json::to_string(&p).map_err(err)?]).map_err(err)?;
        tx.commit().map_err(err)?;
        Ok(result)
    }
    pub fn archive_health(&self) -> Result<ArchiveHealth> {
        crate::archive_verification::check_now(self, "deep")
    }
    pub fn contacts(&self) -> Result<Vec<Contact>> {
        let db = self.db()?;
        let mut query = db
            .prepare("SELECT id,name,email FROM contacts ORDER BY name COLLATE NOCASE,email")
            .map_err(err)?;
        let rows = query
            .query_map([], |r| {
                Ok(Contact {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    email: r.get(2)?,
                })
            })
            .map_err(err)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)
    }
    pub fn save_contact(&self, contact: &Contact) -> Result<()> {
        let email = contact.email.trim();
        if email.parse::<lettre::Address>().is_err() || contact.name.contains(['\r', '\n']) {
            return Err("请填写有效的联系人邮箱和姓名".into());
        }
        if contact.id.trim().is_empty() {
            return Err("联系人标识不能为空".into());
        }
        self.db()?.execute("INSERT INTO contacts(id,name,email) VALUES(?1,?2,?3) ON CONFLICT(id) DO UPDATE SET name=excluded.name,email=excluded.email",
            params![contact.id,contact.name.trim(),email]).map_err(|e| match e {
                rusqlite::Error::SqliteFailure(ref code, _) if code.code == rusqlite::ErrorCode::ConstraintViolation => "该邮箱已存在于通讯录中".to_string(),
                other => err(other),
            })?;
        Ok(())
    }
    pub fn contact_suggestions(&self) -> Result<Vec<Address>> {
        let mut addresses = BTreeMap::<String, (Address, u32)>::new();
        let db = self.db()?;
        let mut query = db
            .prepare("SELECT data FROM message_listing ORDER BY rowid DESC LIMIT 1000")
            .map_err(err)?;
        for row in query
            .query_map([], |r| r.get::<_, String>(0))
            .map_err(err)?
        {
            let mail: Mail = serde_json::from_str(&row.map_err(err)?).map_err(err)?;
            for value in [&mail.sender, &mail.recipients] {
                for address in archive::addresses(value).unwrap_or_default() {
                    if address.email.parse::<lettre::Address>().is_err() {
                        continue;
                    }
                    let key = address.email.to_lowercase();
                    let entry = addresses.entry(key).or_insert((address, 0));
                    entry.1 += 1;
                }
            }
        }
        for c in self.contacts()? {
            addresses.insert(
                c.email.to_lowercase(),
                (
                    Address {
                        name: c.name,
                        email: c.email,
                    },
                    u32::MAX,
                ),
            );
        }
        let mut items: Vec<_> = addresses.into_values().collect();
        items.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.email.cmp(&b.0.email)));
        Ok(items.into_iter().take(200).map(|(a, _)| a).collect())
    }
    pub fn outbox(&self) -> Result<Vec<OutboxRecord>> {
        let db = self.db()?;
        let mut query = db.prepare("SELECT id,status,data,error,updated_at,raw_hash,CASE WHEN raw_hash='' THEN raw END,scheduled_at,send_kind FROM outbox ORDER BY julianday(NULLIF(updated_at,'')) DESC, rowid DESC LIMIT 100").map_err(err)?;
        let rows = query
            .query_map([], |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, String>(2)?,
                    r.get::<_, String>(3)?,
                    r.get::<_, String>(4)?,
                    r.get::<_, String>(5)?,
                    r.get::<_, Option<Vec<u8>>>(6)?,
                    r.get::<_, String>(7)?,
                    r.get::<_, String>(8)?,
                ))
            })
            .map_err(err)?;
        let mut out = Vec::new();
        for row in rows {
            let (
                id,
                status,
                data,
                error,
                updated_at,
                raw_hash,
                legacy_raw,
                scheduled_at,
                send_kind,
            ) = row.map_err(err)?;
            let draft: Compose = serde_json::from_str(&data).map_err(err)?;
            let hash = legacy_raw
                .as_deref()
                .map(archive::digest)
                .unwrap_or(raw_hash);
            let archived_size: Option<Option<u64>> = db
                .prepare_cached(
                    "SELECT NULLIF(d.size,0) FROM messages m
                 LEFT JOIN search_documents d ON d.mail_id=m.id
                 WHERE m.account_id=?1 AND m.hash=?2",
                )
                .map_err(err)?
                .query_row(params![draft.account_id, hash], |row| row.get(0))
                .optional()
                .map_err(err)?;
            let archived = archived_size
                .is_some_and(|size| archive::original_available(&self.root, &db, &hash, size));
            let server_copy = Self::sent_upload_in(&db, &id)?;
            let server_copy_available = crate::remote::account_in(&db, &draft.account_id)
                .is_ok_and(|a| a.enabled && a.protocol == "imap");
            out.push(OutboxRecord {
                id,
                status,
                draft,
                error,
                updated_at,
                archived,
                scheduled_at,
                send_kind,
                server_copy,
                server_copy_available,
            });
        }
        Ok(out)
    }
    pub fn outbox_draft(&self, id: &str, confirm_duplicate: bool) -> Result<Compose> {
        let db = self.db()?;
        let (status, data, raw): (String, String, Vec<u8>) = db
            .query_row(
                "SELECT status,data,raw FROM outbox WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(err)?;
        if status != "failed" && status != "uncertain" && status != "sent" {
            return Err("这条发送记录不能重新发送".into());
        }
        if status == "uncertain" && !confirm_duplicate {
            return Err("请先检查服务端已发送文件夹，并确认仍要准备重发".into());
        }
        self.account(
            &serde_json::from_str::<Compose>(&data)
                .map_err(err)?
                .account_id,
        )?;
        let draft = self.recover_outbox_draft(&data, &raw)?;
        self.save_draft(&draft)?;
        // Preparing a draft never sends it; retain the original protected record.
        Ok(draft)
    }
    pub fn archive_outbox(&self, id: &str) -> Result<()> {
        let (status, data, raw): (String, String, Vec<u8>) = self
            .db()?
            .query_row(
                "SELECT status,data,raw FROM outbox WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )
            .map_err(err)?;
        if status != "sent" {
            return Err("仅 SMTP 已确认的邮件可恢复为已发送存档".into());
        }
        let draft: Compose = serde_json::from_str(&data).map_err(err)?;
        let mut account = self.account(&draft.account_id)?;
        // This is an explicit local recovery, independent of received-mail retention.
        account.save_locally = true;
        self.ingest(&account, "Sent", id, &raw, true)?;
        if let Some(upload) = self.sent_upload(id)?.filter(|u| {
            u.status == "completed"
                && !u.server_message_id.is_empty()
                && u.identity == crate::operations::identity(&account)
        }) {
            self.db()?.execute("UPDATE messages SET data=json_set(data,'$.serverMessageId',?3) WHERE id=(SELECT mail_id FROM sources WHERE account_id=?1 AND folder='Sent' AND remote_id=?2)",params![account.id,id,upload.server_message_id]).map_err(err)?;
        }
        self.db()?
            .execute("DELETE FROM drafts WHERE id=?1", [id])
            .map_err(err)?;
        Ok(())
    }
}
