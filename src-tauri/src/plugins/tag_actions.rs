use super::{
    manifest::WebTagProvider, record, require_main, tag_projection, wasm, web_session,
    web_session::SESSION_REQUIRED, Contribution, PluginSession, Result, STALE, STORAGE,
    UNAVAILABLE,
};
use crate::{
    models::{err, Account},
    store::Store,
    AppState,
};
use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{collections::HashSet, sync::Mutex};
use tauri::{AppHandle, State, WebviewWindow};

const EXECUTION: &str = "plugin.executionFailed";

pub(super) fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS plugin_tag_accounts(
            plugin_id TEXT NOT NULL, account_id TEXT NOT NULL, data TEXT NOT NULL,
            PRIMARY KEY(plugin_id,account_id)
         );
         CREATE VIEW IF NOT EXISTS plugin_synced_tag_accounts AS
         SELECT plugin_id,account_id FROM plugin_tag_accounts
         WHERE json_extract(data,'$.connected')=1 AND COALESCE(json_extract(data,'$.lastSync'),'')<>'';",
    )
    .map_err(err)
}

#[derive(Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Status {
    account_id: String,
    connected: bool,
    session_expired: bool,
    last_sync: String,
    tag_count: usize,
    matched_tag_count: usize,
    remote_mail_count: usize,
    matched_mail_count: usize,
    truncated: bool,
    tags: Vec<tag_projection::TagStatus>,
}

fn statuses(db: &Connection, plugin: &str) -> Result<Vec<Status>> {
    let mut query = db
        .prepare("SELECT data FROM plugin_tag_accounts WHERE plugin_id=?1 ORDER BY account_id")
        .map_err(err)?;
    let rows = query
        .query_map([plugin], |row| row.get::<_, String>(0))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    rows.iter()
        .map(|data| {
            let mut status: Status = serde_json::from_str(data).map_err(err)?;
            status.tags = tag_projection::tag_statuses(db, plugin, &status.account_id)?;
            Ok(status)
        })
        .collect()
}

fn connected(db: &Connection, plugin: &str, account: &str) -> Result<bool> {
    db.query_row(
        "SELECT 1 FROM plugin_tag_accounts WHERE plugin_id=?1 AND account_id=?2
         AND json_extract(data,'$.connected')=1
         AND COALESCE(json_extract(data,'$.sessionExpired'),0)=0",
        params![plugin, account],
        |_| Ok(true),
    )
    .optional()
    .map(|value| value.unwrap_or(false))
    .map_err(err)
}

fn save_status(db: &Connection, plugin: &str, status: &Status) -> Result<()> {
    db.execute(
        "INSERT INTO plugin_tag_accounts(plugin_id,account_id,data) VALUES(?1,?2,?3)
         ON CONFLICT(plugin_id,account_id) DO UPDATE SET data=excluded.data",
        params![
            plugin,
            status.account_id,
            serde_json::to_string(status).map_err(err)?
        ],
    )
    .map_err(err)?;
    Ok(())
}

pub(super) fn publish_sync(
    db: &Connection,
    plugin: &str,
    account: &str,
    projection: tag_projection::Matched,
) -> Result<tag_projection::Counts> {
    let counts = &projection.counts;
    let tag_count = counts.tag_count;
    let matched_tag_count = counts.matched_tag_count;
    let remote_mail_count = counts.remote_mail_count;
    let matched_mail_count = counts.matched_mail_count;
    let truncated = counts.truncated;
    let mut status = Status {
        account_id: account.to_owned(),
        connected: true,
        session_expired: false,
        last_sync: chrono::Local::now().to_rfc3339(),
        tag_count,
        matched_tag_count,
        remote_mail_count,
        matched_mail_count,
        truncated,
        tags: Vec::new(),
    };
    save_status(db, plugin, &status)?;
    let result = tag_projection::replace(db, plugin, account, projection)?;
    status.tags = tag_projection::tag_statuses(db, plugin, account)?;
    save_status(db, plugin, &status)?;
    Ok(result)
}

type InFlightSet = Mutex<HashSet<(String, String)>>;

struct Lease<'a> {
    set: &'a InFlightSet,
    key: (String, String),
}
impl Drop for Lease<'_> {
    fn drop(&mut self) {
        if let Ok(mut set) = self.set.lock() {
            set.remove(&self.key);
        }
    }
}

fn acquire<'a>(session: &'a PluginSession, plugin: &str, account: &str) -> Result<Lease<'a>> {
    let key = (plugin.to_owned(), account.to_owned());
    if !session
        .tag_operations
        .lock()
        .map_err(|_| STORAGE)?
        .insert(key.clone())
    {
        return Err("plugin.actionBusy".into());
    }
    Ok(Lease {
        set: &session.tag_operations,
        key,
    })
}

struct Action {
    plugin: String,
    generation: String,
    configuration: WebTagProvider,
    module: String,
    account: Account,
}

impl Action {
    fn new(store: &Store, plugin: String, account_id: String) -> Result<Self> {
        let item = record(&*store.db()?, &plugin)?
            .filter(|item| item.enabled)
            .ok_or(UNAVAILABLE)?;
        let package = item.current.ok_or(UNAVAILABLE)?;
        let Contribution::WebTagProvider { configuration } = package.manifest.contributes else {
            return Err(UNAVAILABLE.into());
        };
        let account = store.account(&account_id)?;
        if !configuration
            .account_types
            .iter()
            .any(|item| item.provider == account.provider)
        {
            return Err(UNAVAILABLE.into());
        }
        Ok(Self {
            plugin,
            generation: item.generation,
            configuration,
            module: package.module,
            account,
        })
    }

    fn current(&self, db: &Connection) -> bool {
        db.query_row(
            "SELECT EXISTS(SELECT 1 FROM desktop_plugin_runtime
                    WHERE id=?1 AND generation=?2 AND enabled=1 AND contribution='webTagProvider')
                AND EXISTS(SELECT 1 FROM accounts WHERE id=?3
                    AND json_extract(data,'$.provider')=?4 AND json_extract(data,'$.email')=?5)",
            params![
                self.plugin,
                self.generation,
                self.account.id,
                self.account.provider,
                self.account.email
            ],
            |row| row.get::<_, bool>(0),
        )
        .unwrap_or(false)
    }

    fn connect_status(&self, store: &Store, session: &web_session::Session) -> Result<()> {
        let mut db = store.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        if !self.current(&tx) {
            return Err(STALE.into());
        }
        web_session::save(&self.plugin, &self.account.id, session)?;
        let mut status = statuses(&tx, &self.plugin)?
            .into_iter()
            .find(|item| item.account_id == self.account.id)
            .unwrap_or_else(|| Status {
                account_id: self.account.id.clone(),
                ..Default::default()
            });
        status.connected = true;
        status.session_expired = false;
        save_status(&tx, &self.plugin, &status)?;
        tx.commit().map_err(err)
    }

    fn expire_session(&self, store: &Store) -> Result<()> {
        let mut db = store.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        if !self.current(&tx) {
            return Err(STALE.into());
        }
        tx.execute(
            "UPDATE plugin_tag_accounts SET data=json_set(data,'$.sessionExpired',json('true'))
             WHERE plugin_id=?1 AND account_id=?2 AND json_extract(data,'$.connected')=1",
            params![self.plugin, self.account.id],
        )
        .map_err(err)?;
        tx.commit().map_err(err)
    }

    fn sync(&self, store: &Store) -> Result<()> {
        let read = store.db()?;
        if !connected(&read, &self.plugin, &self.account.id)? {
            return Err(SESSION_REQUIRED.into());
        }
        let web = web_session::load(&self.plugin, &self.account.id, &self.configuration)?;
        let client = web_session::client()?;
        let module = BASE64.decode(&self.module).map_err(|_| EXECUTION)?;
        let input = json!({"action":"syncTags","sessionPath":web.session_path});
        let mut broker_error = None;
        let result = wasm::run(&module, &input, &mut |request, remaining| {
            let result = if self.current(&read) {
                web_session::send(&client, &self.configuration, &web, request, remaining)
            } else {
                Err(STALE.into())
            };
            if let Err(error) = &result {
                broker_error = Some(error.clone());
            }
            result
        })?;
        let output: tag_projection::Output =
            serde_json::from_value(result.get("ok").cloned().ok_or_else(|| {
                match result.get("error").and_then(serde_json::Value::as_str) {
                    // The first released provider package returned a prose error.
                    Some("sessionRequired" | "网易网页会话已过期，请重新授权") => {
                        SESSION_REQUIRED.into()
                    }
                    _ => broker_error.unwrap_or_else(|| EXECUTION.into()),
                }
            })?)
            .map_err(|_| "plugin.invalidResult")?;
        let projection = tag_projection::match_output(&read, &self.account.id, output)?;
        drop(read);
        let mut db = store.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        if !self.current(&tx) || !connected(&tx, &self.plugin, &self.account.id)? {
            return Err(STALE.into());
        }
        publish_sync(&tx, &self.plugin, &self.account.id, projection)?;
        tx.commit().map_err(err)
    }

    fn disconnect(&self, store: &Store) -> Result<()> {
        let mut db = store.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        if !self.current(&tx) {
            return Err(STALE.into());
        }
        tag_projection::clear_account(&tx, &self.plugin, &self.account.id)?;
        tx.execute(
            "DELETE FROM plugin_tag_accounts WHERE plugin_id=?1 AND account_id=?2",
            params![self.plugin, self.account.id],
        )
        .map_err(err)?;
        web_session::remove(&self.plugin, &self.account.id)?;
        tx.commit().map_err(err)
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) enum Operation {
    Connect,
    Sync,
    Disconnect,
}

fn require_provider(db: &Connection, id: &str) -> Result<()> {
    let active = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM desktop_plugin_runtime WHERE id=?1 AND enabled=1 AND contribution='webTagProvider')",
        [id], |row| row.get::<_, bool>(0),
    ).map_err(err)?;
    if active {
        Ok(())
    } else {
        Err(UNAVAILABLE.into())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Settings {
    statuses: Vec<Status>,
    local_sync: bool,
}

#[tauri::command]
pub(crate) async fn plugin_tag_status(
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
) -> Result<Settings> {
    require_main(&window)?;
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let db = store.db()?;
        require_provider(&db, &id)?;
        Ok(Settings {
            statuses: statuses(&db, &id)?,
            local_sync: tag_projection::local_enabled(&db, &id)?,
        })
    })
    .await
    .map_err(|_| STORAGE)?
}

#[tauri::command]
pub(crate) async fn plugin_tag_set_local(
    window: WebviewWindow,
    state: State<'_, AppState>,
    id: String,
    enabled: bool,
) -> Result<()> {
    require_main(&window)?;
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut db = store.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        require_provider(&tx, &id)?;
        tag_projection::set_local(&tx, &id, enabled)?;
        tx.commit().map_err(err)
    })
    .await
    .map_err(|_| STORAGE)?
}

#[tauri::command]
pub(crate) async fn plugin_tag_action(
    app: AppHandle,
    window: WebviewWindow,
    state: State<'_, AppState>,
    session: State<'_, PluginSession>,
    id: String,
    account_id: String,
    operation: Operation,
) -> Result<()> {
    require_main(&window)?;
    let _lease = acquire(&session, &id, &account_id)?;
    let store = state.store.clone();
    let action = Action::new(&store, id, account_id)?;
    match operation {
        Operation::Connect => {
            let language = store.interface_language()?;
            let title = crate::interface_language::text(&language, "plugin.webLoginTitle");
            let web = web_session::connect(
                &app,
                &action.plugin,
                &action.account,
                &action.configuration,
                title,
                &language,
                || store.db().is_ok_and(|db| action.current(&db)),
            )
            .await?;
            action.connect_status(&store, &web)
        }
        Operation::Sync => tauri::async_runtime::spawn_blocking(move || {
            let result = action.sync(&store);
            if matches!(&result, Err(error) if error == SESSION_REQUIRED) {
                action.expire_session(&store)?;
            }
            result
        })
        .await
        .map_err(|_| STORAGE)?,
        Operation::Disconnect => {
            tauri::async_runtime::spawn_blocking(move || action.disconnect(&store))
                .await
                .map_err(|_| STORAGE)?
        }
    }
}

pub(crate) fn forget_in(db: &Connection, account: &str) -> Result<()> {
    let mut query = db
        .prepare("SELECT DISTINCT plugin_id FROM plugin_tag_catalog WHERE account_id=?1")
        .map_err(err)?;
    let plugins = query
        .query_map([account], |row| row.get::<_, String>(0))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    for id in plugins {
        tag_projection::clear_account(db, &id, account)?;
    }
    db.execute(
        "DELETE FROM plugin_tag_accounts WHERE account_id=?1",
        [account],
    )
    .map_err(err)?;
    Ok(())
}

pub(crate) fn forget_credentials(store: &Store, account: &str) {
    let result = (|| -> Result<()> {
        let db = store.db()?;
        let mut query = db.prepare("SELECT id FROM desktop_plugins").map_err(err)?;
        for id in query
            .query_map([], |row| row.get::<_, String>(0))
            .map_err(err)?
        {
            let _ = web_session::remove(&id.map_err(err)?, account);
        }
        Ok(())
    })();
    if result.is_err() {
        let _ = store.log("Plugin account credential cleanup could not be completed");
    }
}
