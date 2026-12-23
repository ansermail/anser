mod archive;
mod archive_deletion;
mod archive_jobs;
mod archive_location;
mod archive_tier;
mod archive_verification;
mod attachment_preview;
mod auth;
mod compose_files;
mod conversation;
mod credentials;
mod diagnostics;
mod directory_operations;
mod durable_file;
mod eml_files;
mod eml_imports;
mod eml_input;
mod ews;
mod file_associations;
mod folder_health;
mod idle;
mod interface_language;
mod local_folders;
mod mail_activity;
mod mail_formats;
mod mail_images;
mod mail_print;
mod mail_styles;
mod mail_tags;
mod mailto_entry;
mod mcp;
mod models;
mod msg_format;
mod network;
mod notification_open;
mod notifications;
mod ntlm;
mod openpgp;
mod operations;
mod paging;
mod plugins;
mod productivity;
mod proxy;
mod read_cache;
mod realtime;
mod remote;
mod retention;
mod retention_budget;
mod rule_operations;
mod rule_runs;
mod rules;
mod scheduling;
mod search;
mod sent_uploads;
mod signatures;
#[cfg(target_os = "macos")]
mod startup_window;
mod store;
mod sync_control;
mod sync_failures;
mod translation;
mod unsubscribe;
mod update_history;
mod work_items;
pub use mcp::run as run_mcp;
use models::*;
use std::{
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
};
use store::Store;
use tauri::{Emitter, Manager};
use tauri_plugin_autostart::ManagerExt;

struct AppState {
    store: Store,
    gate: Arc<Mutex<()>>,
    send_gate: Arc<Mutex<()>>,
    quitting: Arc<AtomicBool>,
    realtime: Arc<realtime::RealtimeControl>,
    opening_mail: Arc<AtomicBool>,
}
#[tauri::command]
async fn restart_for_update(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<()> {
    let gate = state.gate.clone();
    let send_gate = state.send_gate.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Wait for an active SMTP operation to persist its result before restarting.
        let _sync = gate.lock().map_err(err)?;
        let _sending = send_gate.lock().map_err(err)?;
        use tauri_plugin_window_state::AppHandleExt;
        app.save_window_state(window_state_flags()).map_err(err)?;
        app.restart();
        #[allow(unreachable_code)]
        Ok(())
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn mail_signature(
    state: tauri::State<AppState>,
    account_id: String,
) -> Result<signatures::MailSignature> {
    state.store.mail_signature(&account_id)
}
#[tauri::command]
async fn save_mail_signature(
    state: tauri::State<'_, AppState>,
    account_id: String,
    signature: signatures::MailSignature,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.save_mail_signature(&account_id, &signature))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn snapshot(state: tauri::State<'_, AppState>, query: Query) -> Result<Snapshot> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.snapshot(&query))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn mail_activity(
    state: tauri::State<'_, AppState>,
    year: i32,
    account_id: String,
) -> Result<mail_activity::Activity> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.mail_activity(year, &account_id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn mail_page(
    state: tauri::State<'_, AppState>,
    request: paging::PageRequest,
) -> Result<paging::Page> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.mail_page(&request))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn mail_neighbor(
    state: tauri::State<'_, AppState>,
    request: paging::PageRequest,
    id: String,
    direction: String,
) -> Result<paging::Neighbor> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.mail_neighbor(&request, &id, &direction))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn mail_metadata(state: tauri::State<'_, AppState>, id: String) -> Result<Mail> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.mail_metadata(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn mail_detail(state: tauri::State<'_, AppState>, id: String) -> Result<Detail> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.detail(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn get_unsubscribe_info(
    state: tauri::State<'_, AppState>,
    mail_id: String,
) -> Result<unsubscribe::UnsubscribeInfo> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mail = store.mail(&mail_id)?;
        let raw = archive::read_raw(&store.root, &mail.hash)?;
        Ok(unsubscribe::parse(&raw))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn unsubscribe_mail(
    state: tauri::State<'_, AppState>,
    mail_id: String,
) -> Result<unsubscribe::UnsubscribeOutcome> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mail = store.mail(&mail_id)?;
        let raw = archive::read_raw(&store.root, &mail.hash)?;
        let info = unsubscribe::parse(&raw);
        let (proxy, proxy_password) = proxy::current()?;
        let client = network::unsubscribe_http_client(proxy.as_ref(), &proxy_password)?;
        let transport = network::unsubscribe_http_transport(client);
        let outcome = network::unsubscribe_with(&transport, &info);
        // 退订 URL 可能携带令牌：日志只记主机名与状态，绝不落完整链接。
        let host = unsubscribe::host(info.https_url.as_deref().unwrap_or(""));
        match &outcome {
            Ok(value) => store.log_diagnostic(
                "INFO",
                "unsubscribe",
                &format!("host={host} status={}", value.status),
            ),
            Err(error) => store.log_diagnostic(
                "ERROR",
                "unsubscribe",
                &format!("host={host} error={error}"),
            ),
        }
        outcome
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn mail_conversation(state: tauri::State<'_, AppState>, id: String) -> Result<Vec<Mail>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.conversation(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn update_mail(
    state: tauri::State<'_, AppState>,
    id: String,
    action: String,
    value: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.change_mail(&id, &action, &value))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn rename_local_folder(
    state: tauri::State<'_, AppState>,
    current: String,
    replacement: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.rename_local_folder(&current, &replacement))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn create_local_folder(state: tauri::State<'_, AppState>, name: String) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.create_local_folder(&name))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn delete_local_folder(state: tauri::State<'_, AppState>, folder: String) -> Result<u64> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.delete_local_folder(&folder))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn create_mail_tag(state: tauri::State<'_, AppState>, name: String) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.create_mail_tag(&name))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn rename_mail_tag(
    state: tauri::State<'_, AppState>,
    current: String,
    replacement: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.rename_mail_tag(&current, &replacement))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn delete_mail_tag(state: tauri::State<'_, AppState>, name: String) -> Result<u64> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.delete_mail_tag(&name))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn set_mail_tag(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
    enabled: bool,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.set_mail_tag(&id, &name, enabled))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn mark_folder_read(
    state: tauri::State<'_, AppState>,
    account_id: String,
    folder: String,
    tree: bool,
    delimiter: String,
    starred: bool,
) -> Result<u64> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.mark_folder_read(&account_id, &folder, tree, &delimiter, starred)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn folder_health(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<folder_health::FolderHealth>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.folder_health())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn copy_sources(state: tauri::State<'_, AppState>, id: String) -> Result<Vec<String>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.copy_sources(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn queue_server_copy(
    state: tauri::State<'_, AppState>,
    id: String,
    source: String,
    target: String,
) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.queue_copy(&id, &source, &target))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn queue_server_move(
    state: tauri::State<'_, AppState>,
    id: String,
    source: String,
    target: String,
) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.queue_move(&id, &source, &target))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn directory_operations(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<directory_operations::DirectoryOperation>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.directory_operations())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn directory_operation_action(
    state: tauri::State<'_, AppState>,
    id: String,
    action: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.directory_action(&id, &action))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn probe_remote_folder(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    account_id: String,
    folder: String,
) -> Result<folder_health::SelectionEvidence> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = network::probe_folder(&store, &store.account(&account_id)?, &folder);
        if let Err(e) = &result {
            let _ = store.log(&format!("文件夹「{folder}」独立只读核查失败：{e}"));
        }
        let _ = app.emit("server-operations-updated", ());
        let _ = app.emit("mail-updated", ());
        result
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn server_operations(
    state: tauri::State<'_, AppState>,
) -> Result<operations::OperationSnapshot> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.server_operations())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn retry_server_operation(state: tauri::State<'_, AppState>, id: String) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.retry_server_operation(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn dismiss_retired_server_operation(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    id: String,
    revision: i64,
) -> Result<bool> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let changed = store.dismiss_retired_server_operation(&id, revision)?;
        if changed {
            let _ = app.emit("server-operations-updated", ());
        }
        Ok(changed)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn rule_executions(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<rule_operations::RuleExecution>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.rule_executions())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn rule_runs(state: tauri::State<'_, AppState>) -> Result<Vec<rule_runs::RuleRunView>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.rule_runs())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn rule_run_action(
    state: tauri::State<'_, AppState>,
    id: String,
    action: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.rule_run_action(&id, &action))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn retry_rule_execution(state: tauri::State<'_, AppState>, id: String) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.retry_rule_execution(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn save_rules(state: tauri::State<'_, AppState>, rules: Vec<Rule>) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.save_rules(&rules))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn preview_rule(state: tauri::State<'_, AppState>, rule: Rule) -> Result<Vec<String>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.preview_rule(&rule))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn run_rules(state: tauri::State<'_, AppState>) -> Result<u32> {
    let store = state.store.clone();
    let gate = state.gate.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = gate.try_lock().map_err(|_| "正在处理邮件，请稍后重试")?;
        store.run_rules()
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn cancel_authorization(id: String) -> Result<()> {
    auth::cancel_authorization(&id)
}
fn log_account_connection_failure(
    store: &Store,
    action: &str,
    stage: &str,
    account: &Account,
    error: &str,
) {
    let proxy_note = match proxy::current() {
        Ok((Some(p), _)) => format!("proxy={}:{}", p.kind, p.port),
        Ok((None, _)) => "proxy=direct".into(),
        Err(_) => "proxy=error".into(),
    };
    store.log_diagnostic(
        "ERROR",
        "account",
        &format!(
            "{action} failed: stage={stage} provider={} protocol={} incoming={}:{}/{} smtp={}:{}/{} auth={} {} error={}",
            account.provider,
            account.protocol,
            account.incoming_host,
            account.incoming_port,
            account.incoming_tls,
            account.smtp_host,
            account.smtp_port,
            account.smtp_tls,
            account.auth,
            proxy_note,
            error
        ),
    );
}
#[tauri::command]
async fn connect_account(
    state: tauri::State<'_, AppState>,
    mut account: Account,
    password: String,
    smtp_password: String,
    on_progress: tauri::ipc::Channel<String>,
) -> Result<()> {
    let store = state.store.clone();
    let gate = state.gate.clone();
    let send_gate = state.send_gate.clone();
    let realtime = state.realtime.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let progress = |stage: &str| {
            let _ = on_progress.send(stage.to_string());
        };
        account.email = account.email.trim().to_string();
        account.username = account.username.trim().to_string();
        if account.username.is_empty() {
            account.username = account.email.clone();
        }
        account.smtp_username = account.smtp_username.trim().to_string();
        account.incoming_host = account.incoming_host.trim().to_string();
        account.smtp_host = account.smtp_host.trim().to_string();
        account.name = account.name.trim().to_string();
        if account.name.is_empty() {
            account.name = account.email.clone();
        }
        let password = password.replace(['\r', '\n'], "");
        let smtp_password = smtp_password.replace(['\r', '\n'], "");
        account.validate()?;
        let secret = if account.auth == "oauth" {
            auth::authorize(&account, &progress)?
        } else {
            if password.is_empty() {
                return Err("请输入密码或客户端授权码".into());
            }
            auth::Secret {
                password,
                smtp_password,
                ..Default::default()
            }
        };
        // Test the new mailbox before acquiring sync/send gates so an active
        // background check on another account never blocks adding a new mailbox.
        if let Err(error) = network::test_with_progress(&account, &secret, &progress) {
            log_account_connection_failure(&store, "connect_account", "test", &account, &error);
            let _ = store.log(&format!("账号 {} 连接测试失败：{error}", account.email));
            return Err(error);
        }
        progress("saving");
        let _guard = gate.try_lock().map_err(|_| "正在处理邮件，请稍后重试")?;
        let _sending = send_gate
            .try_lock()
            .map_err(|_| "正在发送邮件，请稍后修改账号")?;
        // Explicit account setup may ask the Keychain once.
        if let Err(error) = auth::save_interactive(&account.id, &secret) {
            log_account_connection_failure(
                &store,
                "connect_account",
                "save_secret",
                &account,
                &error,
            );
            return Err(error);
        }
        account.error = None;
        if let Err(error) = store.save_account(&account) {
            let formatted = format!("保存账号配置失败：{error}");
            log_account_connection_failure(
                &store,
                "connect_account",
                "save_account",
                &account,
                &formatted,
            );
            return Err(formatted);
        }
        realtime.restart();
        store.log(&format!("账号 {} 已通过收发连接测试", account.email))
    })
    .await
    .map_err(|e| format!("账号连接后台任务异常：{e}"))?
}
#[tauri::command]
async fn edit_account(
    state: tauri::State<'_, AppState>,
    mut account: Account,
    password: String,
    smtp_password: String,
    reauthorize: bool,
    smtp_use_incoming: bool,
    on_progress: tauri::ipc::Channel<String>,
) -> Result<String> {
    let store = state.store.clone();
    let gate = state.gate.clone();
    let send_gate = state.send_gate.clone();
    let realtime = state.realtime.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let progress = |stage: &str| {
            let _ = on_progress.send(stage.to_string());
        };
        account.email = account.email.trim().to_string();
        account.username = account.username.trim().to_string();
        account.smtp_username = account.smtp_username.trim().to_string();
        account.incoming_host = account.incoming_host.trim().to_string();
        account.smtp_host = account.smtp_host.trim().to_string();
        account.name = account.name.trim().to_string();
        let password = password.replace(['\r', '\n'], "");
        let smtp_password = smtp_password.replace(['\r', '\n'], "");
        let old = store.account(&account.id)?;
        if password.is_empty()
            && smtp_password.is_empty()
            && !reauthorize
            && !smtp_use_incoming
            && old.same_connection(&account)
        {
            store.edit_account_preferences(&account)?;
            store.log(&format!("账号 {} 本地留存与名称设置已保存", account.email))?;
            return Ok("账号设置已保存".into());
        }
        account.validate()?;
        if old.email != account.email {
            return Err("修改邮箱地址请添加新账号".into());
        }
        let secret = if account.auth == "oauth" {
            if reauthorize
                || old.auth != account.auth
                || auth::client_id(&old) != auth::client_id(&account)
            {
                auth::authorize(&account, &progress)?
            } else {
                auth::credentials(&old)?
            }
        } else {
            let mut secret = if old.auth == "password" {
                auth::load(&old.id).or_else(|e| {
                    if password.is_empty() {
                        Err(e)
                    } else {
                        Ok(auth::Secret::default())
                    }
                })?
            } else {
                auth::Secret::default()
            };
            if !password.is_empty() {
                secret.password = password;
            }
            if !smtp_password.is_empty() {
                secret.smtp_password = smtp_password;
            }
            if smtp_use_incoming {
                secret.smtp_password.clear();
            }
            if secret.password.is_empty() {
                return Err("请输入密码或客户端授权码".into());
            }
            secret
        };
        let _guard = gate
            .try_lock()
            .map_err(|_| "正在收取邮件，暂时不能更改服务器连接配置")?;
        let inbox_gate = sync_control::folder_gate(&store.root, &account.id, "INBOX")?;
        let _inbox = inbox_gate
            .try_lock()
            .map_err(|_| "正在收取邮件，暂时不能更改服务器连接配置")?;
        let _sending = send_gate
            .try_lock()
            .map_err(|_| "正在发送邮件，请稍后修改账号")?;
        if !store.account(&account.id)?.same_connection(&old) {
            return Err("等待授权期间账号连接配置已变化，请重新打开设置".into());
        }
        if let Err(error) = network::test_with_progress(&account, &secret, &progress) {
            log_account_connection_failure(&store, "edit_account", "test", &account, &error);
            let _ = store.log(&format!("账号 {} 配置验证失败：{error}", account.email));
            return Err(error);
        }
        progress("saving");
        if let Err(error) = auth::save_interactive(&account.id, &secret) {
            log_account_connection_failure(&store, "edit_account", "save_secret", &account, &error);
            return Err(error);
        }
        if let Err(error) = store.edit_account(&account) {
            let formatted = format!("保存账号配置失败：{error}");
            log_account_connection_failure(
                &store,
                "edit_account",
                "save_account",
                &account,
                &formatted,
            );
            return Err(formatted);
        }
        realtime.restart();
        store.log(&format!("账号 {} 配置已更新，收发验证通过", account.email))?;
        Ok("账号配置已更新，收发服务器验证通过".into())
    })
    .await
    .map_err(|e| format!("账号配置更新后台任务异常：{e}"))?
}
/// EWS URL 自动发现：密码来自账号弹窗输入，仅传入 NTLM 传输，不落日志与存储。
#[tauri::command]
async fn ews_autodiscover(email: String, username: String, password: String) -> Result<String> {
    tauri::async_runtime::spawn_blocking(move || {
        let password = password.replace(['\r', '\n'], "");
        network::ews_autodiscover(email.trim(), username.trim(), &password)
    })
    .await
    .map_err(|e| format!("EWS 自动发现后台任务异常：{e}"))?
}
#[tauri::command]
async fn list_contacts(state: tauri::State<'_, AppState>) -> Result<Vec<Contact>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.contacts())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn save_contact(state: tauri::State<'_, AppState>, contact: Contact) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.save_contact(&contact))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn delete_contact(state: tauri::State<'_, AppState>, id: String) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        store
            .db()?
            .execute("DELETE FROM contacts WHERE id=?1", [id])
            .map_err(err)?;
        Ok(())
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn contact_suggestions(state: tauri::State<'_, AppState>) -> Result<Vec<Address>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.contact_suggestions())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn list_outbox(state: tauri::State<'_, AppState>) -> Result<Vec<OutboxRecord>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.outbox())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn sent_upload_action(
    state: tauri::State<'_, AppState>,
    id: String,
    action: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if action == "queue" {
            store.queue_sent_upload(&id)
        } else {
            store.sent_upload_action(&id, &action)
        }
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn retry_outbox(
    state: tauri::State<'_, AppState>,
    id: String,
    confirm_duplicate: bool,
) -> Result<Compose> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.outbox_draft(&id, confirm_duplicate))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn archive_outbox(state: tauri::State<'_, AppState>, id: String) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.archive_outbox(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
fn get_preferences(state: tauri::State<AppState>) -> Result<Preferences> {
    state.store.preferences()
}
#[tauri::command]
fn reading_cache_status(state: tauri::State<AppState>) -> Result<read_cache::ReadingCacheStatus> {
    read_cache::status(&state.store)
}
#[tauri::command]
async fn clear_reading_cache(
    state: tauri::State<'_, AppState>,
) -> Result<read_cache::ReadingCacheStatus> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || read_cache::clear(&store))
        .await
        .map_err(err)?
}
#[tauri::command]
fn get_interface_language(state: tauri::State<AppState>) -> Result<String> {
    state.store.interface_language()
}
#[tauri::command]
fn set_interface_language(
    app: tauri::AppHandle,
    state: tauri::State<AppState>,
    language: String,
) -> Result<()> {
    let previous = state.store.interface_language()?;
    state.store.save_interface_language(&language)?;
    if let Some(menu) = app.try_state::<interface_language::LanguageMenu>() {
        if let Err(error) = menu.apply(&language) {
            state.store.save_interface_language(&previous)?;
            let _ = menu.apply(&previous);
            return Err(error);
        }
    }
    Ok(())
}
#[tauri::command]
async fn save_preferences(
    state: tauri::State<'_, AppState>,
    preferences: Preferences,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.update_preferences(move |current| {
            let mut preferences = preferences;
            preferences.proxy = current.proxy.clone();
            preferences.do_not_disturb = current.do_not_disturb;
            preferences.ai_enabled = current.ai_enabled;
            preferences.mail_tabs_enabled = current.mail_tabs_enabled;
            *current = preferences;
        })
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn set_mail_tabs_enabled(state: tauri::State<'_, AppState>, enabled: bool) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.set_mail_tabs_enabled(enabled))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn save_network_proxy(
    state: tauri::State<'_, AppState>,
    proxy: Option<ProxyConfig>,
    password: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(config) = &proxy {
            config.validate()?;
        }
        let previous = store.update_preferences(|preferences| {
            std::mem::replace(&mut preferences.proxy, proxy.clone())
        })?;
        if let Err(error) = proxy::apply(proxy, Some(&password)) {
            let _ = store.update_preferences(|preferences| preferences.proxy = previous);
            return Err(error);
        }
        Ok(())
    })
    .await
    .map_err(err)?
}
#[derive(serde::Serialize)]
#[serde(rename_all = "camelCase")]
struct DesktopSettings {
    auto_start: bool,
    auto_start_available: bool,
}
#[tauri::command]
fn desktop_settings(app: tauri::AppHandle) -> Result<DesktopSettings> {
    Ok(DesktopSettings {
        auto_start: app.autolaunch().is_enabled().map_err(err)?,
        auto_start_available: !tauri::is_dev(),
    })
}
#[tauri::command]
fn set_auto_start(app: tauri::AppHandle, enabled: bool) -> Result<()> {
    if enabled && tauri::is_dev() {
        return Err("开发预览依赖前端服务，请在正式应用中开启开机自启".into());
    }
    if enabled {
        app.autolaunch().enable().map_err(err)
    } else {
        app.autolaunch().disable().map_err(err)
    }
}
#[tauri::command]
async fn test_notification(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    id: Option<String>,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let language = store.interface_language()?;
        let title = interface_language::text(&language, "notification.test.title");
        #[cfg(any(target_os = "macos", target_os = "windows"))]
        if let Some(id) = id.filter(|id| !id.is_empty()) {
            let mail = store.mail_metadata(&id)?;
            let token = notification_open::bind(&store, &mail)?;
            notification_open::resolve(&store, &token)?;
            return notification_open::show(
                title,
                interface_language::text(&language, "notification.test.openMessage"),
                &token,
            );
        }
        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
        let _ = id;
        notifications::show(
            &app,
            title,
            interface_language::text(&language, "notification.test.confirmed"),
        )
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn archive_health(state: tauri::State<'_, AppState>) -> Result<ArchiveHealth> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.archive_health())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn archive_verification_status(state: tauri::State<'_, AppState>) -> Result<ArchiveHealth> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || archive_verification::status(&store))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn start_archive_verification(
    state: tauri::State<'_, AppState>,
    mode: String,
) -> Result<ArchiveHealth> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || archive_verification::start(&store, &mode))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn cancel_archive_verification(state: tauri::State<'_, AppState>) -> Result<ArchiveHealth> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || archive_verification::cancel(&store))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn archive_tier_status(
    state: tauri::State<'_, AppState>,
) -> Result<archive_tier::TierStatus> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || archive_tier::status(&store))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn configure_archive_tier(
    state: tauri::State<'_, AppState>,
    path: String,
    retention_days: u32,
) -> Result<archive_tier::TierStatus> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        archive_tier::configure(&store, &path, retention_days)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn archive_tier_now(state: tauri::State<'_, AppState>) -> Result<archive_tier::TierStatus> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || archive_tier::archive_now(&store, true))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn archive_tier_retrieve(
    state: tauri::State<'_, AppState>,
) -> Result<archive_tier::TierStatus> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || archive_tier::retrieve_local(&store))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn archive_tier_normalize(
    state: tauri::State<'_, AppState>,
) -> Result<archive_tier::TierStatus> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || archive_tier::normalize(&store))
        .await
        .map_err(err)?
}
#[tauri::command]
fn open_archive_tier(state: tauri::State<AppState>) -> Result<()> {
    archive_tier::open_index(&state.store)
}
/// Toggle mail checks without waiting on sync/folder/send gates.
/// Persists only `enabled` inside an immediate SQLite transaction so concurrent
/// sync status or preference writes are never clobbered, interrupts any active
/// read-only downloads for this account when pausing, and updates only this
/// account's IDLE listener.
pub(crate) fn set_account_enabled(
    store: &Store,
    realtime: &realtime::RealtimeControl,
    id: &str,
) -> Result<bool> {
    let enabled = store.toggle_account_enabled(id)?;
    if !enabled {
        sync_control::interrupt_account(&store.root, id);
    }
    realtime.restart_account(id);
    Ok(enabled)
}
pub(crate) fn is_sync_stopped(store: &Store, account: &Account, result: &Result<u32>) -> bool {
    result.as_ref().is_err_and(|error| {
        error == network::SYNC_STOPPED_BY_ACCOUNT_CHANGE
            || store
                .account(&account.id)
                .is_ok_and(|current| !current.enabled || !current.same_connection(account))
    })
}
#[tauri::command]
async fn account_action(
    state: tauri::State<'_, AppState>,
    id: String,
    remove: bool,
    delete_archives: Option<bool>,
    expected_count: Option<usize>,
    expected_token: Option<String>,
) -> Result<archive_deletion::AccountRemovalResult> {
    let store = state.store.clone();
    let gate = state.gate.clone();
    let send_gate = state.send_gate.clone();
    let realtime = state.realtime.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if !remove {
            set_account_enabled(&store, &realtime, &id)?;
            return Ok(archive_deletion::AccountRemovalResult {
                deleted: 0,
                offline_removed: 0,
                freed_bytes: 0,
                cleanup_pending: false,
            });
        }
        let _guard = gate.try_lock().map_err(|_| "正在处理邮件，请稍后重试")?;
        let inbox_gate = sync_control::folder_gate(&store.root, &id, "INBOX")?;
        let _inbox = inbox_gate
            .try_lock()
            .map_err(|_| "正在收取该账号邮件，请稍后修改账号")?;
        let _sending = send_gate
            .try_lock()
            .map_err(|_| "正在发送邮件，请稍后修改账号")?;
        let delete_archives = delete_archives.unwrap_or(false);
        let expected_count = expected_count.unwrap_or(0);
        let expected_token = expected_token.unwrap_or_default();
        if delete_archives && expected_token.is_empty() {
            return Err("删除存档前请重新查看范围并确认".into());
        }
        // Preview the filesystem scope before removing credentials. A missing
        // external archive disk or corrupt hash must leave the account intact.
        if delete_archives {
            let preview = store.archive_deletion_preview(&id)?;
            if preview.count != expected_count || preview.review_token != expected_token {
                return Err("存档范围已变化，请重新查看删除范围后确认".into());
            }
            if preview.count > 0 {
                crate::archive_tier::Reader::load(&store.root)?;
            }
        }
        let previous = auth::remove(&id)?;
        let result = store.remove_account_with_archives(
            &id,
            delete_archives,
            expected_count,
            &expected_token,
        );
        if let Err(error) = result {
            auth::restore(&id, previous)
                .map_err(|_| "移除账号失败，凭据恢复也失败；原账号保留，请重新连接")?;
            return Err(error);
        }
        realtime.restart_account(&id);
        result
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn reorder_accounts(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    ids: Vec<String>,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.reorder_accounts(&ids))
        .await
        .map_err(err)??;
    let _ = app.emit("mail-updated", ());
    Ok(())
}
#[tauri::command]
async fn sync_failures(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<sync_failures::SyncFailure>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.sync_failures())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn sync_failure_action(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    account_id: String,
    folder: String,
    remote_id: String,
    action: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let failure = store.sync_failure(&account_id, &folder, &remote_id)?;
        match action.as_str() {
            "skip" => {
                store.set_sync_failure_status(&account_id, &folder, &remote_id, "skipped")?;
                let _ = store.log(&format!(
                    "文件夹「{}」UID {} 已标记为跳过，后续收取不再重复报错",
                    failure.display_name, failure.uid
                ));
            }
            "dismiss" => {
                store.set_sync_failure_status(&account_id, &folder, &remote_id, "dismiss")?;
            }
            "header_only" => {
                let account = store.account(&account_id)?;
                if !account.enabled {
                    return Err("账号已暂停，请先启用".into());
                }
                network::resolve_sync_failure_header_only(
                    &store,
                    &account,
                    &folder,
                    &remote_id,
                    failure.uid,
                )?;
            }
            "retry" => {
                let account = store.account(&account_id)?;
                if !account.enabled {
                    return Err("账号已暂停，请先启用".into());
                }
                network::retry_sync_failure(&store, &account, &folder, &remote_id, failure.uid)?;
            }
            _ => return Err("不支持的异常处理操作".into()),
        }
        let _ = app.emit("mail-updated", ());
        let _ = app.emit("server-operations-updated", ());
        Ok(())
    })
    .await
    .map_err(err)?
}
fn sync_one(store: &Store, app: &tauri::AppHandle, account: Account) -> Result<u32> {
    sync_one_scope(store, app, account, false)
}
fn sync_inbox(store: &Store, app: &tauri::AppHandle, account: Account) -> Result<u32> {
    let result = sync_one_scope(store, app, account.clone(), true);
    // A manual check downloaded INBOX on its own short-lived connection. When
    // the account has a listener, reconnect it so providers route new-mail
    // notifications to the long-lived session again.
    if account.protocol == "imap" {
        if let Some(state) = app.try_state::<AppState>() {
            state.realtime.restart_account(&account.id);
        }
    }
    result
}
fn sync_one_scope(
    store: &Store,
    app: &tauri::AppHandle,
    account: Account,
    inbox_only: bool,
) -> Result<u32> {
    let scope = if inbox_only {
        "收件箱收取"
    } else {
        "全部文件夹收取"
    };
    sync_scope(store, app, account.clone(), scope, |updated| {
        if inbox_only {
            network::sync_folder_with_updates(store, &account, "INBOX", updated)
        } else {
            network::sync_with_updates(store, &account, updated)
        }
    })
}
/// Download the inbox on the connection that already owns it (the IDLE
/// listener). The session stays usable for listening afterwards.
fn sync_watch_inbox(
    store: &Store,
    app: &tauri::AppHandle,
    account: &Account,
    signal: network::WatchSignal,
    session: &mut network::WatchSession,
    control: &Arc<idle::ConnectionControl>,
) -> Result<u32> {
    let current = store.account(&account.id)?;
    if !current.enabled || current.protocol != "imap" || !current.same_connection(account) {
        control.stop();
        return Err(network::SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
    }
    let source = match signal {
        network::WatchSignal::CatchUp => "监听连接后补查",
        network::WatchSignal::MailboxChanged => "服务器实时通知",
        network::WatchSignal::RefreshChanged => "实时目录复核发现变化",
        network::WatchSignal::Poll => "定时补查",
    };
    if let Ok(gate) = crate::sync_control::folder_gate(&store.root, &account.id, "INBOX") {
        // Signal without waiting for the held folder lock.
        gate.notify();
    }
    let at = chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let _ = store.log(&format!(
        "{} 收件诊断：{source} {at}；在同一实时连接上开始收件箱收取",
        account.email
    ));
    let started = std::time::Instant::now();
    let result = sync_scope(store, app, current, "收件箱收取", |updated| {
        network::sync_inbox_session(store, account, session, control, updated)
    });
    let _ = store.log(&format!(
        "{} 收件诊断：{source} {at}；本轮 {} 毫秒；{}",
        account.email,
        started.elapsed().as_millis(),
        if control.stopped() {
            "已停止"
        } else if result.is_ok() {
            "成功"
        } else {
            "失败"
        }
    ));
    result
}
fn sync_scope(
    store: &Store,
    app: &tauri::AppHandle,
    mut account: Account,
    scope: &str,
    run: impl FnOnce(&dyn Fn()) -> Result<u32>,
) -> Result<u32> {
    let _ = app.emit(
        "sync-progress",
        serde_json::json!({ "accountEmail": account.email }),
    );
    let checkpoint = std::cell::Cell::new(notifications::checkpoint(store));
    let prior = account.clone();
    let last_update = std::cell::Cell::new(None);
    let updated = || {
        let now = std::time::Instant::now();
        if last_update
            .get()
            .is_none_or(|last: std::time::Instant| now.duration_since(last).as_millis() >= 1000)
        {
            last_update.set(Some(now));
            notifications::received(store, app, &prior, checkpoint.get());
            checkpoint.set(notifications::checkpoint(store));
            let _ = app.emit("mail-updated", ());
        }
    };
    let result = run(&updated);
    if is_sync_stopped(store, &account, &result) {
        let _ = store.log(&format!(
            "{} {}已按账号暂停或配置变更要求停止",
            account.email, scope
        ));
        notifications::received(store, app, &prior, checkpoint.get());
        let _ = app.emit("mail-updated", ());
        return Ok(0);
    }
    match &result {
        Ok(count) => {
            account.last_sync = Some(chrono::Utc::now().to_rfc3339());
            account.error = None;
            let _ = store.log(&format!(
                "{} {}本轮结束，新增 {} 封邮件",
                account.email, scope, count
            ));
            // The provider keeps accepting the in-memory token, so mail flow is
            // unaffected; record the denied write once per episode instead of
            // failing every round and showing an account error.
            if auth::pending_write(&account.id) && auth::take_pending_notice(&account.id) {
                let _ = store.log(&format!(
                    "{} 授权已在内存中更新并正常使用；系统尚未允许写入钥匙串，下次手动检查邮件时重试保存",
                    account.email
                ));
            }
        }
        Err(error) => {
            account.error = Some(error.clone());
            let _ = store.log(&format!("{} {}失败：{}", account.email, scope, error));
        }
    }
    store.save_sync_status(&account)?;
    notifications::received(store, app, &prior, checkpoint.get());
    let _ = app.emit("mail-updated", ());
    result
}
fn sync_all(store: &Store, app: &tauri::AppHandle) -> Result<u32> {
    let mut count = 0;
    let mut errors = Vec::new();
    for a in store.accounts()?.into_iter().filter(|a| a.enabled) {
        match sync_one(store, app, a.clone()) {
            Ok(n) => {
                count += n;
            }
            Err(e) => {
                errors.push(format!("{}：{}", a.email, e));
            }
        }
    }
    let _ = app.emit("mail-updated", ());
    if errors.is_empty() {
        Ok(count)
    } else {
        Err(format!("已保存 {count} 封；{}", errors.join("；")))
    }
}
fn sync_inboxes(store: &Store, app: &tauri::AppHandle) -> Result<u32> {
    // Explicit refresh checks inboxes first. Historical folders continue
    // through the background sweep and their individual refresh action.
    let accounts = store
        .accounts()?
        .into_iter()
        .filter(|a| a.enabled)
        .collect::<Vec<_>>();
    // This path only runs from a user action (toolbar, tray menu or finishing
    // account setup), so a deferred Keychain write may prompt once here.
    for account in &accounts {
        if !auth::pending_write(&account.id) {
            continue;
        }
        match auth::flush_pending(&account.id) {
            Ok(true) => {
                let _ = store.log(&format!("{} 凭据已重新写入系统钥匙串", account.email));
            }
            Ok(false) => {}
            Err(error) => {
                let _ = store.log(&format!(
                    "{} 凭据仍未能写入钥匙串，本次收取继续使用内存中的授权：{}",
                    account.email, error
                ));
            }
        }
    }
    std::thread::scope(|scope| {
        let jobs = accounts
            .into_iter()
            .map(|account| {
                let store = &store;
                let app = &app;
                scope.spawn(move || {
                    let email = account.email.clone();
                    sync_inbox(store, app, account).map_err(|e| format!("{email}：{e}"))
                })
            })
            .collect::<Vec<_>>();
        let mut count = 0;
        let mut errors = Vec::new();
        for job in jobs {
            match job
                .join()
                .unwrap_or_else(|_| Err("收取任务异常结束".into()))
            {
                Ok(n) => count += n,
                Err(e) => errors.push(e),
            }
        }
        if errors.is_empty() {
            Ok(count)
        } else {
            Err(format!("已保存 {count} 封；{}", errors.join("；")))
        }
    })
}
#[tauri::command]
async fn sync_mail(state: tauri::State<'_, AppState>, app: tauri::AppHandle) -> Result<u32> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || sync_inboxes(&store, &app))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn save_draft(state: tauri::State<'_, AppState>, draft: Compose) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.save_draft(&draft))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn list_drafts(state: tauri::State<'_, AppState>) -> Result<Vec<Compose>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.drafts())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn delete_draft(state: tauri::State<'_, AppState>, id: String) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.delete_compose_draft(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn clear_drafts(
    state: tauri::State<'_, AppState>,
    drafts: Vec<Compose>,
) -> Result<compose_files::ClearDraftsResult> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.clear_compose_drafts(&drafts))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn open_compose_session(state: tauri::State<'_, AppState>, id: String) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.open_compose_session(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn close_compose_session(
    state: tauri::State<'_, AppState>,
    id: String,
    token: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.close_compose_session(&id, &token))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn prepare_forward_files(
    state: tauri::State<'_, AppState>,
    id: String,
    token: String,
    source: ForwardSource,
) -> Result<Vec<ForwardFile>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.prepare_forward_files(&id, &token, &source))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn read_body_images(
    state: tauri::State<'_, AppState>,
    id: String,
    token: String,
    paths: Vec<String>,
) -> Result<Vec<compose_files::BodyImage>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.read_body_images(&id, &token, &paths))
        .await
        .map_err(err)?
}
// SMTP work has its own guard. Long IMAP downloads must never occupy it.
fn with_send_gate<T>(gate: &Mutex<()>, send: impl FnOnce() -> Result<T>) -> Result<T> {
    let _guard = gate
        .try_lock()
        .map_err(|_| "已有邮件正在发送，请稍后重试，草稿已保留")?;
    send()
}
#[tauri::command]
async fn send_mail(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    draft: Compose,
) -> Result<String> {
    let store = state.store.clone();
    let send_gate = state.send_gate.clone();
    let quitting = state.quitting.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = with_send_gate(&send_gate, || {
            if quitting.load(Ordering::Acquire) {
                return Err("应用正在退出，草稿已保留".into());
            }
            network::send(&store, &draft)
        });
        notifications::sent(&store, &app, &draft, &result, false);
        let _ = app.emit("mail-updated", ());
        result
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn schedule_mail(
    state: tauri::State<'_, AppState>,
    draft: Compose,
    scheduled_at: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || network::schedule(&store, &draft, &scheduled_at))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn queue_send(state: tauri::State<'_, AppState>, draft: Compose) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || network::queue_send(&store, &draft))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn send_queued_now(state: tauri::State<'_, AppState>, id: String) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.send_queued_now(&id, chrono::Utc::now()))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn cancel_schedule(state: tauri::State<'_, AppState>, id: String) -> Result<Compose> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.cancel_schedule(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn reschedule_mail(
    state: tauri::State<'_, AppState>,
    id: String,
    scheduled_at: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.reschedule_mail(&id, &scheduled_at, chrono::Utc::now())
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn account_folders(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<Vec<RemoteFolder>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let a = store.account(&id)?;
        let result = network::folder_list(&store, &a);
        if let Err(reason) = &result {
            let reason = reason.chars().take(1200).collect::<String>();
            let _ = store.log(&format!("{} 文件夹目录加载失败：{reason}", a.email));
        }
        result
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn create_remote_folder(
    state: tauri::State<'_, AppState>,
    id: String,
    name: String,
) -> Result<Vec<RemoteFolder>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let account = store.account(&id)?;
        network::create_remote_folder(&store, &account, &name)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn rename_remote_folder(
    state: tauri::State<'_, AppState>,
    id: String,
    folder: String,
    name: String,
) -> Result<Vec<RemoteFolder>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let account = store.account(&id)?;
        network::rename_remote_folder(&store, &account, &folder, &name)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn delete_remote_folder(
    state: tauri::State<'_, AppState>,
    id: String,
    folder: String,
) -> Result<Vec<RemoteFolder>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let account = store.account(&id)?;
        network::delete_remote_folder(&store, &account, &folder)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn folder_settings(state: tauri::State<'_, AppState>, id: String) -> Result<FolderSettings> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.folder_settings(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn retention_settings(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<retention::RetentionSettings> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.retention_settings(&id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn inspect_retention_budget(
    state: tauri::State<'_, AppState>,
    account: Account,
    overrides: Vec<retention::FolderRetention>,
    request_id: String,
) -> Result<retention_budget::RetentionBudget> {
    let store = state.store.clone();
    let lease = retention_budget::begin(&store, &request_id)?;
    tauri::async_runtime::spawn_blocking(move || {
        retention_budget::inspect(&store, &account, &overrides, &lease)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn cancel_retention_inspection(
    state: tauri::State<'_, AppState>,
    request_id: String,
) -> Result<()> {
    retention_budget::cancel(&state.store, &request_id)
}
#[tauri::command]
async fn save_retention(
    state: tauri::State<'_, AppState>,
    account: Account,
    overrides: Vec<retention::FolderRetention>,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.save_retention_preferences(&account, &overrides)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn queue_archives(
    state: tauri::State<'_, AppState>,
    ids: Vec<String>,
    conversations: bool,
) -> Result<archive_jobs::ArchiveQueueResult> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.queue_archives(&ids, conversations))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn archive_jobs(state: tauri::State<'_, AppState>) -> Result<Vec<archive_jobs::ArchiveJob>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.archive_jobs())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn archive_job_action(
    state: tauri::State<'_, AppState>,
    id: String,
    action: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.archive_job_action(&id, &action))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn save_folder_mappings(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    id: String,
    mappings: Vec<FolderMapping>,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.save_folder_mappings(&id, &mappings))
        .await
        .map_err(err)??;
    let _ = app.emit("mail-updated", ());
    Ok(())
}
#[tauri::command]
async fn sync_remote_folder(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    id: String,
    folder: String,
) -> Result<u32> {
    let store = state.store.clone();
    let gate = state.gate.clone();
    tauri::async_runtime::spawn_blocking(move || {
        // Keep account connection changes/removal mutually exclusive with
        // historical folder work. INBOX uses its independent folder guard.
        let _history = if folder.eq_ignore_ascii_case("INBOX") {
            None
        } else {
            Some(gate.lock().map_err(err)?)
        };
        let a = store.account(&id)?;
        if !a.enabled {
            return Err("账号已暂停，请先启用".into());
        }
        let checkpoint = notifications::checkpoint(&store);
        let result = network::sync_folder(&store, &a, &folder);
        notifications::received(&store, &app, &a, checkpoint);
        let _ = app.emit("mail-updated", ());
        if is_sync_stopped(&store, &a, &result) {
            let _ = store.log(&format!(
                "{} 文件夹「{}」收取已按账号暂停或配置变更要求停止",
                a.email, folder
            ));
            return Ok(0);
        }
        result
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn mail_original_format(state: tauri::State<'_, AppState>, id: String) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let raw = store.message_raw(&store.mail(&id)?)?;
        Ok(crate::mail_formats::original_extension(&raw).to_string())
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn get_file_associations() -> Result<file_associations::Associations> {
    tauri::async_runtime::spawn_blocking(file_associations::read)
        .await
        .map_err(err)?
}

#[tauri::command]
async fn get_default_mail_client() -> Result<file_associations::DefaultMailClient> {
    tauri::async_runtime::spawn_blocking(file_associations::read_default_client)
        .await
        .map_err(err)?
}

#[tauri::command]
fn open_file_association_settings() -> Result<()> {
    file_associations::open_settings()
}
#[tauri::command]
async fn set_file_association(extension: String, application: String) -> Result<()> {
    tauri::async_runtime::spawn_blocking(move || file_associations::set(&extension, &application))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn set_default_mail_client() -> Result<()> {
    tauri::async_runtime::spawn_blocking(file_associations::set_default_client)
        .await
        .map_err(err)?
}
#[tauri::command]
async fn export_mail(state: tauri::State<'_, AppState>, id: String, path: String) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        archive::atomic_write(Path::new(&path), &store.message_raw(&store.mail(&id)?)?)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn save_attachment(
    state: tauri::State<'_, AppState>,
    id: String,
    index: usize,
    path: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = (|| -> Result<()> {
            let raw = store.message_raw(&store.mail(&id)?)?;
            let decrypted = openpgp::decrypted_mime_for_attachments(&store, &raw)?;
            let effective = decrypted.as_deref().unwrap_or(&raw);
            archive::atomic_write(Path::new(&path), &archive::attachment(effective, index)?)
        })();
        if let Err(error) = &result {
            store.log_diagnostic(
                "ERROR",
                "attachment",
                &format!("save_attachment failed: mailId={id} index={index} error={error}"),
            );
        }
        result
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn preview_attachment(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    id: String,
    index: usize,
) -> Result<()> {
    let store = state.store.clone();
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(err)?
        .join("attachment-previews");
    tauri::async_runtime::spawn_blocking(move || {
        let result = (|| -> Result<()> {
            let mail = store.mail(&id)?;
            let raw = store.message_raw(&mail)?;
            let decrypted = openpgp::decrypted_mime_for_attachments(&store, &raw)?;
            let effective = decrypted.as_deref().unwrap_or(&raw);
            let path = attachment_preview::prepare(&cache, effective, index)?;
            open::that(path).map_err(|e| format!("无法打开附件，请确认已安装对应应用：{e}"))
        })();
        if let Err(error) = &result {
            store.log_diagnostic(
                "ERROR",
                "attachment",
                &format!("preview_attachment failed: mailId={id} index={index} error={error}"),
            );
        }
        result
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn attachment_thumbnail(
    state: tauri::State<'_, AppState>,
    id: String,
    index: usize,
) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mail = store.mail(&id)?;
        let raw = store.message_raw(&mail)?;
        let decrypted = openpgp::decrypted_mime_for_attachments(&store, &raw)?;
        let effective = decrypted.as_deref().unwrap_or(&raw);
        attachment_preview::thumbnail(effective, index)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn backup_archive(state: tauri::State<'_, AppState>, path: String) -> Result<String> {
    let store = state.store.clone();
    let gate = state.gate.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = gate.try_lock().map_err(|_| "正在处理邮件，请稍后重试")?;
        store.backup(Path::new(&path))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn archive_deletion_preview(
    state: tauri::State<'_, AppState>,
    account_id: String,
) -> Result<archive_deletion::DeletionPreview> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.archive_deletion_preview(&account_id))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn delete_local_archives(
    state: tauri::State<'_, AppState>,
    app: tauri::AppHandle,
    account_id: String,
    stop_saving: bool,
    expected_count: usize,
    expected_token: String,
) -> Result<archive_deletion::DeletionResult> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = store.delete_local_archives(
            &account_id,
            stop_saving,
            expected_count,
            &expected_token,
        )?;
        let _ = app.emit("mail-updated", ());
        Ok(result)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn restore_archive(state: tauri::State<'_, AppState>, path: String) -> Result<usize> {
    let store = state.store.clone();
    let gate = state.gate.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let _guard = gate.try_lock().map_err(|_| "正在处理邮件，请稍后重试")?;
        store.restore(Path::new(&path))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn archive_location(state: tauri::State<AppState>) -> archive_location::LocationStatus {
    state.store.archive_location()
}
#[tauri::command]
async fn move_archive_location(
    state: tauri::State<'_, AppState>,
    parent: String,
) -> Result<archive_location::LocationStatus> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.move_archive_location(&parent))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn cleanup_archive_migration(
    state: tauri::State<'_, AppState>,
) -> Result<archive_location::LocationStatus> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.cleanup_archive_migration())
        .await
        .map_err(err)?
}
#[tauri::command]
fn open_data_folder(state: tauri::State<AppState>) -> Result<()> {
    open::that(archive_location::physical_root(&state.store.root)?).map_err(err)
}
#[tauri::command]
async fn diagnostic_log_status(
    state: tauri::State<'_, AppState>,
) -> Result<diagnostics::DiagnosticLogStatus> {
    let root = state.store.root.clone();
    tauri::async_runtime::spawn_blocking(move || Ok(diagnostics::status(&root)))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn export_diagnostic_log(state: tauri::State<'_, AppState>, path: String) -> Result<u64> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        diagnostics::export_report(&store, Path::new(&path))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn open_log_dir(state: tauri::State<AppState>) -> Result<()> {
    diagnostics::open_directory(&state.store.root)
}
#[tauri::command]
fn record_frontend_error(
    state: tauri::State<AppState>,
    source: String,
    message: String,
) -> Result<()> {
    state
        .store
        .log_diagnostic("ERROR", &format!("ui.{source}"), &message);
    Ok(())
}
#[tauri::command]
fn classify_mail_images(urls: Vec<String>) -> std::collections::HashMap<String, String> {
    mail_images::classify_cached(&urls)
}
fn web_link(url: &str) -> Result<url::Url> {
    let parsed = url::Url::parse(url).map_err(err)?;
    if !matches!(parsed.scheme(), "https" | "http") || parsed.host_str().is_none() {
        return Err("仅支持打开 http 或 https 网页链接".into());
    }
    Ok(parsed)
}
#[tauri::command]
fn open_mail_link(url: String) -> Result<()> {
    open::that(web_link(&url)?.as_str()).map_err(err)
}
#[tauri::command]
fn mcp_executable_path() -> Result<String> {
    let executable = std::env::current_exe().map_err(err)?;
    #[cfg(target_os = "linux")]
    let executable = std::env::var_os("APPIMAGE")
        .map(std::path::PathBuf::from)
        .filter(|path| path.is_absolute() && path.is_file())
        .unwrap_or(executable);
    executable
        .into_os_string()
        .into_string()
        .map_err(|_| "MCP executable path is not UTF-8".into())
}
fn mail_navigation_target(url: &url::Url) -> Option<String> {
    if url.scheme() != "https"
        || url.host_str() != Some("anser-mail-link.invalid")
        || url.path() != "/open"
    {
        return None;
    }
    let target = url.query_pairs().find(|(key, _)| key == "url")?.1;
    let parsed = url::Url::parse(&target).ok()?;
    match parsed.scheme() {
        "http" | "https" if parsed.host_str().is_some() => Some(parsed.to_string()),
        "mailto" => Some(parsed.to_string()),
        _ => None,
    }
}
fn show_main_window(app: &tauri::AppHandle) {
    #[cfg(target_os = "macos")]
    if !startup_window::request_show(app) {
        return;
    }
    show_main_window_now(app);
}

fn show_main_window_from_tray(app: &tauri::AppHandle) {
    #[cfg(target_os = "macos")]
    startup_window::log_window(app, "Menu bar requested the main window".into());
    show_main_window(app);
}

fn show_main_window_now(app: &tauri::AppHandle) {
    #[cfg(target_os = "macos")]
    {
        startup_window::log_window(app, "Main window show requested".into());
        let _ = app.show();
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}
#[tauri::command]
fn main_window_ready(window: tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    if window.label() == "main" {
        startup_window::ready(window.app_handle());
    }
    #[cfg(not(target_os = "macos"))]
    let _ = window;
}
#[tauri::command]
fn main_window_frame_sample(window: tauri::WebviewWindow, id: u32) {
    #[cfg(target_os = "macos")]
    if window.label() == "main" {
        startup_window::frame_sample(window.app_handle(), id);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = (window, id);
}
#[tauri::command]
fn open_mail_ai_settings(app: tauri::AppHandle) -> Result<()> {
    show_main_window(&app);
    app.emit_to("main", "anser-open-ai-settings", ())
        .map_err(err)
}
#[tauri::command]
fn open_mail_reminder(app: tauri::AppHandle, item: work_items::WorkItem) -> Result<()> {
    show_main_window(&app);
    app.emit_to("main", "anser-open-mail-reminder", &item)
        .map_err(err)
}
fn window_state_flags() -> tauri_plugin_window_state::StateFlags {
    use tauri_plugin_window_state::StateFlags;
    // Hidden/minimized state must not prevent Dock reopen or normal launch.
    // Fullscreen is a separate macOS Space; preserve zoom/maximized only.
    StateFlags::SIZE | StateFlags::POSITION | StateFlags::MAXIMIZED
}
#[tauri::command]
fn take_eml_paths(state: tauri::State<eml_files::EmlFiles>) -> Result<Vec<String>> {
    state.take_pending()
}
#[tauri::command]
fn take_notification_mail(
    state: tauri::State<notification_open::NotificationOpen>,
) -> Result<Option<String>> {
    state.take()
}
#[tauri::command]
fn take_mailto_links(state: tauri::State<mailto_entry::MailtoLinks>) -> Result<Vec<String>> {
    state.take_pending()
}
#[tauri::command]
async fn notification_mail(state: tauri::State<'_, AppState>, token: String) -> Result<Mail> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || notification_open::resolve(&store, &token))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn prepare_eml_import(
    state: tauri::State<'_, AppState>,
    paths: Vec<String>,
    account_id: String,
    folder: String,
) -> Result<eml_imports::ImportJob> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        store.prepare_eml_import(&paths, &account_id, &folder)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn eml_import_jobs(state: tauri::State<'_, AppState>) -> Result<Vec<eml_imports::ImportJob>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.eml_import_jobs())
        .await
        .map_err(err)?
}
#[tauri::command]
async fn eml_import_job(
    state: tauri::State<'_, AppState>,
    id: String,
) -> Result<eml_imports::ImportJob> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.eml_import_job(&id, true))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn eml_import_action(
    state: tauri::State<'_, AppState>,
    id: String,
    action: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || store.eml_import_action(&id, &action))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn open_eml_file(
    app_state: tauri::State<'_, AppState>,
    state: tauri::State<'_, eml_files::EmlFiles>,
    path: String,
) -> Result<eml_files::EmlDocument> {
    let docs = state.inner().clone();
    let store = app_state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        docs.open_with_store(Path::new(&path), Some(&store))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn close_eml_file(state: tauri::State<eml_files::EmlFiles>, token: String) -> Result<()> {
    state.close(&token)
}
#[tauri::command]
async fn preview_eml_attachment(
    app_state: tauri::State<'_, AppState>,
    state: tauri::State<'_, eml_files::EmlFiles>,
    app: tauri::AppHandle,
    token: String,
    index: usize,
) -> Result<()> {
    let raw = state.raw(&token)?;
    let store = app_state.store.clone();
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(err)?
        .join("attachment-previews");
    tauri::async_runtime::spawn_blocking(move || {
        let decrypted = openpgp::decrypted_mime_for_attachments(&store, &raw)?;
        let effective = decrypted.as_deref().unwrap_or(&raw);
        let path = attachment_preview::prepare(&cache, effective, index)?;
        open::that(path).map_err(|e| format!("无法打开附件，请确认已安装对应应用：{e}"))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn save_eml_attachment(
    app_state: tauri::State<'_, AppState>,
    state: tauri::State<'_, eml_files::EmlFiles>,
    token: String,
    index: usize,
    path: String,
) -> Result<()> {
    let docs = state.inner().clone();
    let store = app_state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        docs.save_attachment_with_store(&token, index, Path::new(&path), Some(&store))
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn prepare_external_forward_files(
    state: tauri::State<'_, AppState>,
    documents: tauri::State<'_, eml_files::EmlFiles>,
    id: String,
    token: String,
    document_token: String,
) -> Result<Vec<ForwardFile>> {
    let store = state.store.clone();
    let documents = documents.inner().clone();
    tauri::async_runtime::spawn_blocking(move || {
        let raw = documents.raw(&document_token)?;
        let decrypted = openpgp::decrypted_mime_for_attachments(&store, &raw)?;
        let effective = decrypted.as_deref().unwrap_or(&raw);
        store.prepare_external_forward_files(&id, &token, effective)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn open_external_mail_window(
    app: tauri::AppHandle,
    app_state: tauri::State<'_, AppState>,
    state: tauri::State<'_, eml_files::EmlFiles>,
    path: String,
) -> Result<()> {
    {
        let docs = state.inner().clone();
        let store = app_state.store.clone();
        let _window_open = docs.window_open.lock().await;
        let opened_docs = docs.clone();
        let lookup_path = path.clone();
        let existing = tauri::async_runtime::spawn_blocking(move || {
            opened_docs.matching_label(Path::new(&lookup_path))
        })
        .await
        .map_err(err)??;
        if let Some(window) = existing.and_then(|label| app.get_webview_window(&label)) {
            let _ = window.unminimize();
            let _ = window.show();
            let _ = window.set_focus();
            return Ok(());
        }
        let opened_docs = docs.clone();
        let document = tauri::async_runtime::spawn_blocking(move || {
            opened_docs.open_with_store(Path::new(&path), Some(&store))
        })
        .await
        .map_err(err)??;
        let label = eml_files::window_label(&document.token);
        if let Some(previous) = app
            .webview_windows()
            .keys()
            .find(|label| label.starts_with("external-mail-"))
            .cloned()
        {
            if let Some(window) = app.get_webview_window(&previous) {
                let _ = window.destroy();
            }
        }
        let builder = tauri::WebviewWindowBuilder::new(
            &app,
            label.clone(),
            tauri::WebviewUrl::App("index.html".into()),
        )
        .title("雁信")
        .inner_size(1100.0, 820.0)
        .min_inner_size(700.0, 560.0);
        #[cfg(target_os = "macos")]
        let builder = builder
            .hidden_title(true)
            .title_bar_style(tauri::TitleBarStyle::Overlay);
        #[cfg(target_os = "windows")]
        let builder = builder.use_https_scheme(true).decorations(false);
        #[cfg(target_os = "linux")]
        let builder = builder.decorations(false).transparent(true);
        builder.build().map_err(|cause| {
            let _ = docs.close_label(&label);
            err(cause)
        })?;
        Ok(())
    }
}
#[tauri::command]
async fn current_external_mail(
    window: tauri::WebviewWindow,
    app_state: tauri::State<'_, AppState>,
    state: tauri::State<'_, eml_files::EmlFiles>,
) -> Result<eml_files::EmlDocument> {
    let docs = state.inner().clone();
    let store = app_state.store.clone();
    let label = window.label().to_owned();
    tauri::async_runtime::spawn_blocking(move || {
        docs.document_for_label_with_store(&label, Some(&store))
    })
    .await
    .map_err(err)?
}

#[tauri::command]
async fn list_pgp_keys(state: tauri::State<'_, AppState>) -> Result<Vec<openpgp::PgpKeyInfo>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || openpgp::list_keys(&store))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn generate_pgp_key(
    state: tauri::State<'_, AppState>,
    account_id: String,
    name: String,
    email: String,
    algorithm: String,
    passphrase: Option<String>,
    expires_days: Option<u32>,
) -> Result<openpgp::PgpKeyInfo> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        openpgp::generate_key(
            &store,
            &account_id,
            &name,
            &email,
            &algorithm,
            passphrase.as_deref(),
            expires_days,
        )
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn import_pgp_keys(
    state: tauri::State<'_, AppState>,
    armored: String,
    account_id: Option<String>,
    passphrase: Option<String>,
    remember_passphrase: bool,
) -> Result<openpgp::PgpImportResult> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        openpgp::import_keys(
            &store,
            armored.as_bytes(),
            account_id.as_deref(),
            passphrase.as_deref(),
            remember_passphrase,
            "imported",
        )
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn import_pgp_key_from_file(
    state: tauri::State<'_, AppState>,
    path: String,
    account_id: Option<String>,
    passphrase: Option<String>,
    remember_passphrase: bool,
) -> Result<openpgp::PgpImportResult> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let bytes =
            std::fs::read(Path::new(&path)).map_err(|e| format!("无法读取密钥文件：{e}"))?;
        openpgp::import_keys(
            &store,
            &bytes,
            account_id.as_deref(),
            passphrase.as_deref(),
            remember_passphrase,
            "imported",
        )
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn import_pgp_key_from_attachment(
    state: tauri::State<'_, AppState>,
    mail_id: String,
    index: usize,
) -> Result<openpgp::PgpImportResult> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let raw = store.message_raw(&store.mail(&mail_id)?)?;
        let decrypted = openpgp::decrypted_mime_for_attachments(&store, &raw)?;
        let effective = decrypted.as_deref().unwrap_or(&raw);
        let bytes = archive::attachment(effective, index)?;
        openpgp::import_keys(&store, &bytes, None, None, false, "attachment")
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn bind_pgp_account_key(
    state: tauri::State<'_, AppState>,
    account_id: String,
    fingerprint: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        openpgp::bind_account_key(&store, &account_id, &fingerprint)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn export_pgp_public_key(
    state: tauri::State<'_, AppState>,
    fingerprint: String,
) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || openpgp::export_public_key(&store, &fingerprint))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn export_pgp_secret_key(
    state: tauri::State<'_, AppState>,
    fingerprint: String,
) -> Result<String> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || openpgp::export_secret_key(&store, &fingerprint))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn save_pgp_key_file(
    state: tauri::State<'_, AppState>,
    fingerprint: String,
    secret: bool,
    path: String,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let content = if secret {
            openpgp::export_secret_key(&store, &fingerprint)?
        } else {
            openpgp::export_public_key(&store, &fingerprint)?
        };
        archive::atomic_write(Path::new(&path), content.as_bytes())
    })
    .await
    .map_err(err)?
}
#[tauri::command]
async fn delete_pgp_key(state: tauri::State<'_, AppState>, fingerprint: String) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || openpgp::delete_key(&store, &fingerprint))
        .await
        .map_err(err)?
}
#[tauri::command]
async fn unlock_pgp_key(
    state: tauri::State<'_, AppState>,
    fingerprint: String,
    passphrase: String,
    remember: bool,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        openpgp::unlock_key(&store, &fingerprint, &passphrase, remember)
    })
    .await
    .map_err(err)?
}
#[tauri::command]
fn lock_pgp_session() -> Result<()> {
    openpgp::lock_session();
    Ok(())
}
#[tauri::command]
async fn check_pgp_compose(
    state: tauri::State<'_, AppState>,
    account_id: String,
    recipients: Vec<String>,
) -> Result<openpgp::PgpComposeCheck> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        openpgp::check_compose_readiness(&store, &account_id, &recipients)
    })
    .await
    .map_err(err)?
}

fn queue_eml_arguments(app: &tauri::AppHandle, args: Vec<String>, cwd: &Path) -> bool {
    if let Some(docs) = app.try_state::<eml_files::EmlFiles>() {
        if docs.queue_args(args, cwd) {
            let _ = app.emit("eml-files-available", ());
            return true;
        }
    }
    false
}

pub fn run() {
    let builder = tauri::Builder::default();
    #[cfg(target_os = "macos")]
    let builder = builder.manage(startup_window::Presentation::default());
    #[cfg(target_os = "windows")]
    let builder = builder.plugin(tauri_plugin_deep_link::init());
    builder
        .register_asynchronous_uri_scheme_protocol("anser-image", |context, request, responder| {
            let label = context.webview_label();
            let allowed = label == "main" || label.starts_with("external-mail-");
            tauri::async_runtime::spawn(async move {
                responder.respond(mail_images::respond(request, allowed).await);
            });
        })
        .register_asynchronous_uri_scheme_protocol("anser-style", |context, request, responder| {
            let label = context.webview_label();
            let allowed = label == "main" || label.starts_with("external-mail-");
            tauri::async_runtime::spawn(async move {
                responder.respond(mail_styles::respond(request, allowed, true).await);
            });
        })
        .register_asynchronous_uri_scheme_protocol("anser-font", |context, request, responder| {
            let label = context.webview_label();
            let allowed = label == "main" || label.starts_with("external-mail-");
            tauri::async_runtime::spawn(async move {
                responder.respond(mail_styles::respond(request, allowed, false).await);
            });
        })
        .manage(translation::Service::default())
        .manage(plugins::PluginSession::default())
        .manage(eml_files::EmlFiles::default())
        .manage(mailto_entry::MailtoLinks::default())
        .manage(notification_open::NotificationOpen::default())
        .plugin(
            tauri::plugin::Builder::<tauri::Wry, ()>::new("mail-links")
                .on_navigation(|webview, url| {
                    if url.host_str() == Some("anser-mail-link.invalid") {
                        if let Some(target) = mail_navigation_target(url) {
                            let _ = webview.emit("mail-link-open", target);
                        }
                        return false;
                    }
                    true
                })
                .build(),
        )
        .plugin(tauri_plugin_single_instance::init(|app, args, cwd| {
            if args.len() == 2 && args[1] == "--autostart" {
                return;
            }
            #[cfg(target_os = "windows")]
            if notification_open::queue_arguments(app, &args) {
                return;
            }
            let opening_link = mailto_entry::queue_arguments(app, &args);
            let opening_mail = queue_eml_arguments(app, args, Path::new(&cwd));
            if opening_link || !opening_mail {
                show_main_window(app);
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(window_state_flags())
                .with_filter(|label| label == "main")
                .build(),
        )
        .plugin(tauri_plugin_notification::init())
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .app_name("雁信")
                .args(["--autostart"])
                .build(),
        )
        .setup(|app| {
            let startup_args = std::env::args().skip(1).collect::<Vec<_>>();
            let opening_mail = queue_eml_arguments(
                app.handle(),
                startup_args.clone(),
                &std::env::current_dir()?,
            );
            let opening_link = mailto_entry::queue_arguments(app.handle(), &startup_args);
            if (opening_mail && !opening_link) || std::env::args().any(|arg| arg == "--autostart") {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.hide();
                }
            }
            let store = Store::new(app.path().app_data_dir()?).map_err(std::io::Error::other)?;
            diagnostics::append(
                &store.root,
                "INFO",
                "startup",
                &format!(
                    "Anser {} starting on {}/{}",
                    env!("CARGO_PKG_VERSION"),
                    std::env::consts::OS,
                    std::env::consts::ARCH
                ),
            );
            let panic_root = store.root.clone();
            let previous_hook = std::panic::take_hook();
            std::panic::set_hook(Box::new(move |info| {
                let location = info
                    .location()
                    .map(|loc| format!("{}:{}:{}", loc.file(), loc.line(), loc.column()))
                    .unwrap_or_else(|| "unknown".into());
                let payload = info
                    .payload()
                    .downcast_ref::<&str>()
                    .copied()
                    .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
                    .unwrap_or("non-string panic payload");
                diagnostics::append(
                    &panic_root,
                    "ERROR",
                    "panic",
                    &format!("panic at {location}: {payload}"),
                );
                previous_hook(info);
            }));
            credentials::initialize(&store.root);
            proxy::initialize(store.preferences().map_err(std::io::Error::other)?.proxy)
                .map_err(std::io::Error::other)?;
            let gate = Arc::new(Mutex::new(()));
            let send_gate = Arc::new(Mutex::new(()));
            let quitting = Arc::new(AtomicBool::new(false));
            let realtime = Arc::new(realtime::RealtimeControl::with_wake(store.wake.clone()));
            app.manage(AppState {
                store: store.clone(),
                gate: gate.clone(),
                send_gate: send_gate.clone(),
                quitting: quitting.clone(),
                realtime: realtime.clone(),
                opening_mail: Arc::new(AtomicBool::new(opening_mail && !opening_link)),
            });
            #[cfg(target_os = "windows")]
            notification_open::queue_arguments(app.handle(), &startup_args);
            #[cfg(target_os = "macos")]
            notification_open::setup(app.handle());
            work_items::start_reminders(store.clone(), app.handle().clone());
            realtime::start(store.clone(), app.handle().clone(), realtime);
            operations::start(store.clone(), app.handle().clone());
            directory_operations::start(store.clone(), app.handle().clone());
            sent_uploads::start(store.clone(), app.handle().clone());
            archive_jobs::start(store.clone(), app.handle().clone());
            eml_imports::start(store.clone(), app.handle().clone());
            rule_runs::start(store.clone(), app.handle().clone());
            archive_tier::start_automatic(store.clone());
            #[cfg(target_os = "macos")]
            {
                let menu = tauri::menu::Menu::default(app.handle())?;
                app.set_menu(menu)?;
            }
            let language = store.interface_language().map_err(std::io::Error::other)?;
            let open_item = tauri::menu::MenuItem::with_id(
                app,
                "tray-open",
                interface_language::text(&language, "app.tray.open"),
                true,
                None::<&str>,
            )?;
            let sync_item = tauri::menu::MenuItem::with_id(
                app,
                "tray-sync",
                interface_language::text(&language, "app.tray.checkMail"),
                true,
                None::<&str>,
            )?;
            let quiet_item = tauri::menu::CheckMenuItem::with_id(
                app,
                "tray-quiet",
                interface_language::text(&language, "app.tray.pauseMail"),
                true,
                store
                    .preferences()
                    .map_err(std::io::Error::other)?
                    .do_not_disturb,
                None::<&str>,
            )?;
            let quit_item = tauri::menu::MenuItem::with_id(
                app,
                "tray-quit",
                interface_language::text(&language, "app.tray.quit"),
                true,
                None::<&str>,
            )?;
            let tray_menu = tauri::menu::Menu::with_items(
                app,
                &[&open_item, &sync_item, &quiet_item, &quit_item],
            )?;
            let quiet_control = quiet_item.clone();
            let language_items = (open_item, sync_item, quiet_item, quit_item);
            let tray_builder = tauri::tray::TrayIconBuilder::new();
            // AppKit tooltips can linger at the pointer over other applications.
            // The macOS status item already shows the unread count in its title.
            #[cfg(not(target_os = "macos"))]
            let tray_builder =
                tray_builder.tooltip(interface_language::text(&language, "app.tray.tooltip"));
            let tray = tray_builder
                .icon(app.default_window_icon().unwrap().clone())
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(move |app, event| match event.id().as_ref() {
                    "tray-open" => show_main_window_from_tray(app),
                    "tray-sync" => {
                        let store = app.state::<AppState>().store.clone();
                        let handle = app.clone();
                        tauri::async_runtime::spawn_blocking(move || {
                            let result = sync_inboxes(&store, &handle);
                            if let Err(error) = result {
                                let _ = store.log(&format!("托盘手动检查失败：{error}"));
                            }
                            let _ = handle.emit("mail-updated", ());
                        });
                    }
                    "tray-quiet" => {
                        let store = app.state::<AppState>().store.clone();
                        let updated = store.update_preferences(|preferences| {
                            preferences.do_not_disturb = !preferences.do_not_disturb;
                            preferences.do_not_disturb
                        });
                        match updated {
                            Ok(quiet) => {
                                let _ = quiet_control.set_checked(quiet);
                                let _ = app.emit("mail-updated", ());
                            }
                            Err(_) => {
                                if let Ok(preferences) = store.preferences() {
                                    let _ = quiet_control.set_checked(preferences.do_not_disturb);
                                }
                            }
                        }
                    }
                    "tray-quit" => {
                        let state = app.state::<AppState>();
                        if !state.quitting.swap(true, Ordering::AcqRel) {
                            let send_gate = state.send_gate.clone();
                            let store = state.store.clone();
                            let app = app.clone();
                            tauri::async_runtime::spawn_blocking(move || {
                                let _sending =
                                    send_gate.lock().unwrap_or_else(|error| error.into_inner());
                                use tauri_plugin_window_state::AppHandleExt;
                                if let Err(error) = app.save_window_state(window_state_flags()) {
                                    let _ = store.log(&format!("退出前保存窗口状态失败：{error}"));
                                }
                                store.close_idle_connections();
                                app.exit(0);
                            });
                        }
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        tauri::tray::TrayIconEvent::Click {
                            button: tauri::tray::MouseButton::Left,
                            button_state: tauri::tray::MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show_main_window_from_tray(tray.app_handle());
                    }
                })
                .build(app)?;
            let language_menu = interface_language::LanguageMenu {
                open: language_items.0,
                sync: language_items.1,
                quiet: language_items.2,
                quit: language_items.3,
                #[cfg(not(target_os = "macos"))]
                tray: tray.clone(),
            };
            language_menu
                .apply(&store.interface_language().map_err(std::io::Error::other)?)
                .map_err(std::io::Error::other)?;
            app.manage(language_menu);
            let tray_store = store.clone();
            #[cfg(target_os = "macos")]
            let badge_app = app.handle().clone();
            std::thread::spawn(move || {
                let mut counted_revision = None;
                let mut latest_unread = None;
                let mut displayed_unread = None;
                loop {
                    if let Ok(Some((revision, unread))) =
                        tray_store.unread_total_if_changed(counted_revision)
                    {
                        counted_revision = Some(revision);
                        latest_unread = Some(unread);
                    }
                    if let Some(unread) =
                        latest_unread.filter(|count| displayed_unread != Some(*count))
                    {
                        let count = (unread > 0).then(|| unread.to_string());
                        if tray.set_title(count.as_deref()).is_ok() {
                            #[cfg(target_os = "macos")]
                            if let Some(window) = badge_app.get_webview_window("main") {
                                let badge =
                                    (unread > 0).then(|| unread.min(i64::MAX as u64) as i64);
                                let _ = window.set_badge_count(badge);
                            }
                            displayed_unread = Some(unread);
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_secs(5));
                }
            });
            let handle = app.handle().clone();
            let scheduled_store = store.clone();
            let scheduled_gate = send_gate.clone();
            let scheduled_handle = handle.clone();
            std::thread::spawn(move || loop {
                let seen = scheduled_store.wake.scheduled.snapshot();
                let mut sent_any = false;
                let mut gate_busy = false;
                if let Ok(_guard) = scheduled_gate.try_lock() {
                    if quitting.load(Ordering::Acquire) {
                        break;
                    }
                    match scheduled_store.claim_scheduled(chrono::Utc::now()) {
                        Ok(Some(mail)) => {
                            sent_any = true;
                            let draft = mail.draft.clone();
                            let result = network::send_scheduled(&scheduled_store, mail);
                            notifications::sent(
                                &scheduled_store,
                                &scheduled_handle,
                                &draft,
                                &result,
                                true,
                            );
                            let _ = scheduled_store
                                .log(&format!("定时发送：{}", result.unwrap_or_else(|e| e)));
                            let _ = scheduled_handle.emit("mail-updated", ());
                        }
                        Ok(None) => {}
                        Err(e) => {
                            let _ = scheduled_store.log(&format!("定时发送检查失败：{e}"));
                        }
                    }
                } else {
                    gate_busy = true;
                }
                if sent_any {
                    continue;
                }
                let wait = if gate_busy {
                    std::time::Duration::from_secs(1)
                } else {
                    match scheduled_store.next_scheduled_at() {
                        Ok(Some(at)) => {
                            let secs = (at - chrono::Utc::now()).num_seconds().clamp(1, 30) as u64;
                            std::time::Duration::from_secs(secs)
                        }
                        Ok(None) => std::time::Duration::from_secs(30),
                        Err(_) => std::time::Duration::from_secs(5),
                    }
                };
                scheduled_store
                    .wake
                    .scheduled
                    .wait_timeout_since(seen, wait);
            });
            std::thread::spawn(move || {
                let mut schedule = productivity::SyncSchedule::default();
                loop {
                    let now = chrono::Utc::now().timestamp();
                    let interval = store
                        .preferences()
                        .unwrap_or_default()
                        .sync_interval_minutes as i64
                        * 60;
                    // A clock gap during sleep triggers an immediate catch-up round.
                    if schedule.due(now, interval) {
                        if let Ok(_guard) = gate.try_lock() {
                            let _ = sync_all(&store, &handle);
                            schedule.completed(chrono::Utc::now().timestamp());
                        }
                    }
                    std::thread::sleep(std::time::Duration::from_secs(10));
                }
            });
            Ok(())
        })
        .on_page_load(|webview, payload| {
            #[cfg(target_os = "macos")]
            if webview.label() == "main"
                && payload.event() == tauri::webview::PageLoadEvent::Finished
            {
                startup_window::log_window(webview.app_handle(), "Main WebView page loaded".into());
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (webview, payload);
        })
        .on_window_event(|window, event| {
            if window.label() == "main" {
                #[cfg(target_os = "macos")]
                if let tauri::WindowEvent::Focused(focused) = event {
                    startup_window::focus_changed(window.app_handle(), *focused);
                }
                #[cfg(target_os = "windows")]
                if matches!(event, tauri::WindowEvent::Resized(_))
                    && window.is_minimized().unwrap_or(false)
                {
                    // Keep background mail tasks running with a single tray
                    // entry. Do not persist the minimized/hidden launch state.
                    let _ = window.hide();
                }
                if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                    api.prevent_close();
                    use tauri_plugin_window_state::AppHandleExt;
                    let _ = window.app_handle().save_window_state(window_state_flags());
                    let _ = window.hide();
                }
            } else if window.label().starts_with("external-mail-")
                && matches!(event, tauri::WindowEvent::Destroyed)
            {
                if let Some(documents) = window.app_handle().try_state::<eml_files::EmlFiles>() {
                    let _ = documents.close_label(window.label());
                }
            }
        })
        .invoke_handler(tauri::generate_handler![
            mail_print::print_mail,
            restart_for_update,
            update_history::update_release_history,
            take_eml_paths,
            take_notification_mail,
            take_mailto_links,
            notification_mail,
            prepare_eml_import,
            eml_import_jobs,
            eml_import_job,
            eml_import_action,
            open_eml_file,
            close_eml_file,
            preview_eml_attachment,
            save_eml_attachment,
            prepare_external_forward_files,
            open_external_mail_window,
            current_external_mail,
            snapshot,
            mail_page,
            mail_activity,
            mail_neighbor,
            mail_signature,
            save_mail_signature,
            account_folders,
            create_remote_folder,
            rename_remote_folder,
            delete_remote_folder,
            folder_settings,
            retention_settings,
            inspect_retention_budget,
            cancel_retention_inspection,
            save_retention,
            queue_archives,
            archive_jobs,
            archive_job_action,
            save_folder_mappings,
            sync_remote_folder,
            mail_detail,
            mail_metadata,
            get_unsubscribe_info,
            unsubscribe_mail,
            mail_conversation,
            update_mail,
            rename_local_folder,
            create_local_folder,
            delete_local_folder,
            create_mail_tag,
            rename_mail_tag,
            delete_mail_tag,
            set_mail_tag,
            plugins::plugin_installed,
            plugins::plugin_community,
            plugins::plugin_prepare_github,
            plugins::plugin_prepare_local,
            plugins::plugin_check_update,
            plugins::plugin_prepare_update,
            plugins::plugin_commit,
            plugins::plugin_cancel,
            plugins::plugin_mutate,
            plugins::tag_actions::plugin_tag_status,
            plugins::tag_actions::plugin_tag_set_local,
            plugins::tag_actions::plugin_tag_action,
            mark_folder_read,
            folder_health,
            sync_failures,
            sync_failure_action,
            reorder_accounts,
            copy_sources,
            queue_server_copy,
            queue_server_move,
            directory_operations,
            directory_operation_action,
            probe_remote_folder,
            server_operations,
            retry_server_operation,
            dismiss_retired_server_operation,
            save_rules,
            rule_executions,
            rule_runs,
            rule_run_action,
            retry_rule_execution,
            preview_rule,
            run_rules,
            connect_account,
            cancel_authorization,
            edit_account,
            ews_autodiscover,
            list_contacts,
            save_contact,
            delete_contact,
            contact_suggestions,
            list_outbox,
            sent_upload_action,
            retry_outbox,
            archive_outbox,
            translation::set_ai_enabled,
            translation::get_translation_models,
            translation::get_translation_settings,
            translation::save_translation_settings,
            translation::translate_mail_parts,
            translation::test_translation_settings,
            translation::cancel_translation,
            translation::mail_ai::run_mail_ai,
            work_items::list_work_items,
            work_items::list_work_projects,
            work_items::save_work_project,
            work_items::delete_work_project,
            work_items::save_work_item,
            work_items::delete_work_item,
            open_mail_ai_settings,
            main_window_ready,
            main_window_frame_sample,
            open_mail_reminder,
            translation::clear_translation_cache,
            get_preferences,
            reading_cache_status,
            clear_reading_cache,
            get_interface_language,
            set_interface_language,
            save_preferences,
            set_mail_tabs_enabled,
            save_network_proxy,
            desktop_settings,
            set_auto_start,
            test_notification,
            archive_health,
            archive_verification_status,
            start_archive_verification,
            cancel_archive_verification,
            archive_tier_status,
            configure_archive_tier,
            archive_tier_now,
            archive_tier_retrieve,
            archive_tier_normalize,
            open_archive_tier,
            account_action,
            sync_mail,
            save_draft,
            list_drafts,
            delete_draft,
            clear_drafts,
            open_compose_session,
            close_compose_session,
            prepare_forward_files,
            read_body_images,
            send_mail,
            schedule_mail,
            queue_send,
            send_queued_now,
            cancel_schedule,
            reschedule_mail,
            export_mail,
            mail_original_format,
            get_file_associations,
            get_default_mail_client,
            open_file_association_settings,
            set_file_association,
            set_default_mail_client,
            save_attachment,
            preview_attachment,
            attachment_thumbnail,
            backup_archive,
            archive_deletion_preview,
            delete_local_archives,
            restore_archive,
            open_data_folder,
            diagnostic_log_status,
            export_diagnostic_log,
            open_log_dir,
            record_frontend_error,
            classify_mail_images,
            archive_location,
            move_archive_location,
            cleanup_archive_migration,
            open_mail_link,
            mcp_executable_path,
            list_pgp_keys,
            generate_pgp_key,
            import_pgp_keys,
            import_pgp_key_from_file,
            import_pgp_key_from_attachment,
            bind_pgp_account_key,
            export_pgp_public_key,
            export_pgp_secret_key,
            save_pgp_key_file,
            delete_pgp_key,
            unlock_pgp_key,
            lock_pgp_session,
            check_pgp_compose
        ])
        .build(tauri::generate_context!())
        .expect("failed to build Anser")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::Ready) {
                let opening_mail = app
                    .try_state::<AppState>()
                    .is_some_and(|state| state.opening_mail.swap(false, Ordering::AcqRel));
                if !opening_mail && !std::env::args().any(|arg| arg == "--autostart") {
                    show_main_window(app);
                }
                if let Some(state) = app.try_state::<AppState>() {
                    let visible = app
                        .get_webview_window("main")
                        .and_then(|window| window.is_visible().ok())
                        .unwrap_or(false);
                    let _ = state.store.log(&format!(
                        "雁信 {} 启动完成，主窗口{}",
                        app.package_info().version,
                        if visible { "已显示" } else { "尚未显示" }
                    ));
                }
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Opened { ref urls } = event {
                let docs = app.try_state::<eml_files::EmlFiles>();
                let mut accepted_file = false;
                let mut accepted_link = false;
                for url in urls {
                    if url.scheme() == "mailto" && mailto_entry::queue_value(app, url.as_str()) {
                        accepted_link = true;
                    }
                    if let (Some(docs), Ok(path)) = (docs.as_ref(), url.to_file_path()) {
                        if eml_files::is_eml(&path) {
                            docs.queue(path);
                            accepted_file = true;
                        }
                    }
                }
                if accepted_file {
                    let _ = app.emit("eml-files-available", ());
                }
                if accepted_link || !accepted_file {
                    show_main_window(app);
                }
            }
            #[cfg(target_os = "macos")]
            if let tauri::RunEvent::Reopen { .. } = event {
                show_main_window(app);
            }
            #[cfg(not(target_os = "macos"))]
            let _ = (app, event);
        });
}
#[cfg(test)]
mod tests;
