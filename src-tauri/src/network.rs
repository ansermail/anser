use crate::{
    archive,
    auth::{self, Secret},
    idle::{ConnectionControl, MailboxActivity, ObservedStream, ProbeDeadline, TimedStream},
    models::*,
    store::Store,
};
use base64::Engine;
use lettre::{
    message::{
        header::{ContentTransferEncoding, ContentType},
        Attachment, Body, MultiPart, SinglePart,
    },
    transport::smtp::authentication::{Credentials, Mechanism},
    transport::smtp::client::{Tls, TlsParameters},
    Message, SmtpTransport, Transport,
};
use native_tls::{TlsConnector, TlsStream};
use scraper::{Html, Selector};
use std::{
    io::{BufRead, BufReader, Write},
    net::{TcpStream, ToSocketAddrs},
    panic::{catch_unwind, AssertUnwindSafe},
    sync::{Arc, Mutex},
    time::Duration,
};
fn imap_error(error: imap::error::Error) -> String {
    match error {
        imap::error::Error::Parse(imap::error::ParseError::Unexpected(_)) => {
            "IMAP 服务器返回了与当前命令不匹配的回执，连接已丢弃；请重试，若仍失败请检查代理或服务器兼容性".into()
        }
        other => other.to_string(),
    }
}

fn socket(host: &str, port: u16) -> Result<TcpStream> {
    let route = crate::proxy::route(host, port)
        .map_err(|e| format!("建立代理路由失败（{host}:{port}）：{e}"))?;
    let addresses = if let Some(local_port) = route {
        ("127.0.0.1", local_port)
            .to_socket_addrs()
            .map_err(|e| format!("解析本地代理转发地址失败（{host}:{port}）：{e}"))?
    } else {
        (host, port)
            .to_socket_addrs()
            .map_err(|e| format!("解析服务器地址失败（{host}:{port}）：{e}"))?
    };
    let mut last = format!("服务器没有可用地址（{host}:{port}）");
    for address in addresses {
        match TcpStream::connect_timeout(&address, Duration::from_secs(12)) {
            Ok(s) => {
                s.set_read_timeout(Some(Duration::from_secs(45)))
                    .map_err(|e| format!("设置连接读取超时失败（{host}:{port}）：{e}"))?;
                s.set_write_timeout(Some(Duration::from_secs(45)))
                    .map_err(|e| format!("设置连接写入超时失败（{host}:{port}）：{e}"))?;
                return Ok(s);
            }
            Err(e) => {
                last = if route.is_some() {
                    format!("连接本地代理转发失败（{host}:{port}）：{e}")
                } else {
                    format!("连接服务器失败（{host}:{port}）：{e}")
                };
            }
        }
    }
    Err(last)
}
struct Xoauth {
    user: String,
    token: String,
}
impl imap::Authenticator for Xoauth {
    type Response = String;
    fn process(&self, challenge: &[u8]) -> String {
        if challenge.is_empty() {
            format!("user={}\x01auth=Bearer {}\x01\x01", self.user, self.token)
        } else {
            String::new()
        }
    }
}
fn prepare_starttls(tcp: TcpStream) -> Result<TcpStream> {
    let mut reader = BufReader::new(tcp);
    fn line(reader: &mut BufReader<TcpStream>) -> Result<String> {
        let mut bytes = Vec::new();
        std::io::Read::take(&mut *reader, 64 * 1024)
            .read_until(b'\n', &mut bytes)
            .map_err(|e| format!("读取 IMAP STARTTLS 响应失败：{e}"))?;
        if bytes.is_empty() || !bytes.ends_with(b"\n") {
            return Err("IMAP STARTTLS 响应中断或超出大小限制".into());
        }
        String::from_utf8(bytes).map_err(|e| format!("解析 IMAP STARTTLS 响应失败：{e}"))
    }
    let greeting = line(&mut reader)?;
    let greeting_fields = greeting.split_whitespace().collect::<Vec<_>>();
    if greeting_fields.first() != Some(&"*")
        || !greeting_fields
            .get(1)
            .is_some_and(|s| s.eq_ignore_ascii_case("OK"))
    {
        return Err("IMAP STARTTLS 服务器问候无效".into());
    }
    reader
        .get_mut()
        .write_all(b"yxTLS STARTTLS\r\n")
        .map_err(|e| format!("发送 IMAP STARTTLS 命令失败：{e}"))?;
    reader
        .get_mut()
        .flush()
        .map_err(|e| format!("刷新 IMAP STARTTLS 命令失败：{e}"))?;
    let mut rejected = String::new();
    for _ in 0..100 {
        let line = line(&mut reader)?;
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.first() == Some(&"yxTLS") {
            if fields
                .get(1)
                .is_some_and(|status| status.eq_ignore_ascii_case("OK"))
            {
                return Ok(reader.into_inner());
            }
            let detail = crate::diagnostics::sanitize_message(&line);
            return Err(format!("服务器拒绝 IMAP STARTTLS 加密升级（{detail}）"));
        }
        if rejected.is_empty()
            && fields.first() == Some(&"*")
            && fields
                .get(1)
                .is_some_and(|s| s.eq_ignore_ascii_case("BAD") || s.eq_ignore_ascii_case("NO"))
        {
            rejected = crate::diagnostics::sanitize_message(&line);
            break;
        }
        if line.to_ascii_uppercase().starts_with("* BYE") {
            rejected = crate::diagnostics::sanitize_message(&line);
            break;
        }
    }
    if rejected.is_empty() {
        Err("IMAP STARTTLS 响应无效".into())
    } else {
        Err(format!("服务器拒绝 IMAP STARTTLS 加密升级（{rejected}）"))
    }
}
fn imap_session_using<T: std::io::Read + Write>(
    a: &Account,
    s: &Secret,
    control: Option<&ConnectionControl>,
    wrap: impl FnOnce(TlsStream<TcpStream>) -> T,
) -> Result<imap::Session<T>> {
    let tcp = socket(&a.incoming_host, a.incoming_port)?;
    if let Some(control) = control {
        control.attach(&tcp)?;
    }
    let tls = TlsConnector::new().map_err(|e| format!("初始化收件 TLS 失败：{e}"))?;
    let starttls = a.incoming_tls == "starttls";
    let tcp = if starttls {
        prepare_starttls(tcp)?
    } else {
        tcp
    };
    let stream = tls.connect(&a.incoming_host, tcp).map_err(|e| {
        format!(
            "收件 TLS 握手失败（{}:{}）：{e}",
            a.incoming_host, a.incoming_port
        )
    })?;
    let mut client = imap::Client::new(wrap(stream));
    if !starttls {
        client.read_greeting().map_err(|e| {
            format!(
                "读取 IMAP 欢迎响应失败（{}:{}）：{e}",
                a.incoming_host, a.incoming_port
            )
        })?;
    }
    let mut session = if a.auth == "oauth" {
        client
            .authenticate(
                "XOAUTH2",
                &Xoauth {
                    user: a.username.clone(),
                    token: s.access_token.clone(),
                },
            )
            .map_err(|(e, _)| format!("IMAP 授权失败：{}", imap_error(e)))
    } else {
        client.login(&a.username, &s.password).map_err(|(e, _)| {
            let exmail = a.provider == "exmail"
                || a.incoming_host.eq_ignore_ascii_case("imap.exmail.qq.com")
                || a.incoming_host.eq_ignore_ascii_case("hwimap.exmail.qq.com");
            if exmail && matches!(e, imap::error::Error::No(_)) {
                format!(
                    "IMAP 登录失败：{e}（请确认已开启 IMAP/SMTP 服务并使用客户端专用密码/授权码；海外企业邮可尝试 hwimap.exmail.qq.com / hwsmtp.exmail.qq.com）"
                )
            } else {
                format!("IMAP 登录失败：{}", imap_error(e))
            }
        })
    }?;
    if (a.provider == "netease" || a.provider == "neteaseWork")
        && session
            .capabilities()
            .map_err(|error| format!("查询 IMAP ID 能力失败：{}", imap_error(error)))?
            .iter()
            .any(|cap| matches!(cap, imap_proto::types::Capability::Atom(name) if name.eq_ignore_ascii_case("ID")))
    {
        session
            .run_command_and_check_ok(concat!(
                "ID (\"name\" \"Anser\" \"version\" \"",
                env!("CARGO_PKG_VERSION"),
                "\")"
            ))
            .map_err(|error| {
                format!("网易邮箱 IMAP 客户端识别失败：{}", imap_error(error))
            })?;
    }
    Ok(session)
}

fn imap_session(a: &Account, s: &Secret) -> Result<imap::Session<TlsStream<TcpStream>>> {
    imap_session_using(a, s, None, |stream| stream)
}

// Ask for RFC 6154 attributes only when the server advertises SPECIAL-USE.
// A tagged NO/BAD is synchronized and permits ordinary LIST fallback;
// parse/transport errors must discard the connection instead.
fn discover_remote_folders<T: std::io::Read + Write>(
    account: &str,
    session: &mut imap::Session<T>,
) -> Result<Vec<RemoteFolder>> {
    let special_use = session.capabilities().map_err(err)?.iter().any(|cap| {
        matches!(cap, imap_proto::types::Capability::Atom(name) if name.eq_ignore_ascii_case("SPECIAL-USE"))
    });
    if special_use {
        match session.run_command_and_read_response("LIST \"\" \"*\" RETURN (SPECIAL-USE)") {
            Ok(response) => {
                let mut remaining = response.as_slice();
                let mut folders = Vec::new();
                while !remaining.is_empty() {
                    let (rest, response) = imap_proto::parse_response(remaining)
                        .map_err(|_| "特殊文件夹响应无法解析".to_string())?;
                    remaining = rest;
                    if let imap_proto::Response::MailboxData(imap_proto::MailboxDatum::List {
                        flags,
                        delimiter,
                        name,
                    }) = response
                    {
                        let mut folder = RemoteFolder {
                            account_id: account.into(),
                            detected_roles: None,
                            sync_error: None,
                            name: name.into(),
                            display_name: crate::remote::display_name(name),
                            delimiter: delimiter.map(str::to_string),
                            selectable: !flags
                                .iter()
                                .any(|flag| flag.eq_ignore_ascii_case("\\Noselect")),
                            roles: crate::remote::folder_roles(
                                name,
                                delimiter,
                                flags.iter().copied(),
                            ),
                        };
                        crate::remote::normalize_folder(&mut folder);
                        folders.push(folder);
                    }
                }
                return Ok(folders);
            }
            Err(imap::error::Error::No(_) | imap::error::Error::Bad(_)) => {}
            Err(e) => return Err(format!("特殊文件夹查询失败：{e}")),
        }
    }
    Ok(session
        .list(None, Some("*"))
        .map_err(err)?
        .iter()
        .map(|name| {
            // IMAP 线名（modified-UTF7）→ 中立描述符的转换留在 IMAP 调用点；
            // listed_folder 本身不再依赖 imap 类型。
            crate::remote::listed_folder(
                account,
                &crate::remote::FolderDescriptor {
                    name: name.name().into(),
                    display_name: crate::remote::display_name(name.name()),
                    roles: crate::remote::folder_roles(
                        name.name(),
                        name.delimiter(),
                        name.attributes().iter().filter_map(|a| {
                            if let imap::types::NameAttribute::Custom(value) = a {
                                Some(value.as_ref())
                            } else {
                                None
                            }
                        }),
                    ),
                    delimiter: name.delimiter().map(str::to_string),
                    selectable: !name
                        .attributes()
                        .contains(&imap::types::NameAttribute::NoSelect),
                },
            )
        })
        .collect())
}

#[derive(Debug, PartialEq, Eq)]
pub enum WatchOutcome {
    Stopped,
    Unsupported,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WatchSignal {
    CatchUp,
    MailboxChanged,
    RefreshChanged,
    Poll,
}
/// The transport of the one IMAP connection an account uses for INBOX.
pub type WatchSession = imap::Session<ObservedStream<TlsStream<TcpStream>>>;

// Read-only directory refresh while idling. The same connection that listens
// also downloads the inbox: desktop clients keep one INBOX session per account,
// and providers that route new-mail notifications to the newest INBOX
// selection (observed with QQ) drop them when a poll or a push handler opens a
// short-lived download session instead.
const WATCH_REFRESH: Duration = Duration::from_secs(60);
// RFC 2177: renew IDLE before servers drop an inactive client.
const WATCH_KEEPALIVE: Duration = Duration::from_secs(29 * 60);
// Longest break between two independent inbox checks.
const WATCH_POLL_FLOOR: Duration = Duration::from_secs(60);

fn take_changed(activity: &Arc<Mutex<MailboxActivity>>) -> bool {
    activity.lock().is_ok_and(|mut state| state.take_changed())
}
fn refresh_snapshot<T: std::io::Read + Write>(
    session: &mut imap::Session<T>,
    activity: &Arc<Mutex<MailboxActivity>>,
) -> Result<bool> {
    // A quiet server must not hang the listener on one EXAMINE response.
    let deadline = ProbeDeadline::register(activity, Duration::from_secs(45))?;
    let result = examine_verified(session, "INBOX");
    drop(deadline);
    result.map_err(|e| format!("实时连接补查失败：{e}"))?;
    Ok(take_changed(activity))
}
fn watch_session<T: TimedStream>(
    session: &mut imap::Session<ObservedStream<T>>,
    activity: &Arc<Mutex<MailboxActivity>>,
    control: &ConnectionControl,
    mut ready: impl FnMut(),
    mut sync: impl FnMut(WatchSignal, &mut imap::Session<ObservedStream<T>>) -> Result<()>,
    interval: impl Fn() -> Duration,
    refresh: Duration,
) -> Result<WatchOutcome> {
    if !session.capabilities().map_err(|e| match e {
        other => format!("查询 IDLE 能力失败：{other}"),
    })?.iter().any(|cap| matches!(cap, imap_proto::types::Capability::Atom(name) if name.eq_ignore_ascii_case("IDLE"))) {
        return Ok(WatchOutcome::Unsupported);
    }
    examine_verified(session, "INBOX").map_err(|e| format!("打开实时收件箱失败：{e}"))?;
    activity.lock().map_err(err)?.take_changed();
    ready();
    // The catch-up runs on this connection before the first IDLE so the
    // listener never competes with a second INBOX session for notifications.
    let mut pending = Some(WatchSignal::CatchUp);
    let mut next_refresh = std::time::Instant::now() + refresh;
    let mut next_poll = std::time::Instant::now() + interval().max(WATCH_POLL_FLOOR);
    while !control.stopped() {
        if let Some(trigger) = pending.take() {
            sync(trigger, session)?;
            if control.stopped() {
                break;
            }
            // The download left the folder selected with its own snapshot;
            // re-read it so its responses cannot look like new mail.
            if refresh_snapshot(session, activity)? {
                pending = Some(WatchSignal::RefreshChanged);
            }
            next_refresh = std::time::Instant::now() + refresh;
            // A completed download is itself a full inbox check; the next
            // independent poll starts a whole interval later.
            next_poll = std::time::Instant::now() + interval().max(WATCH_POLL_FLOOR);
            continue;
        }
        let now = std::time::Instant::now();
        if now >= next_refresh {
            // A quiet connection may keep stale metadata after NOOP, so the
            // read-only selection itself is refreshed; UIDNEXT also detects
            // arrivals that deletions leave without an EXISTS change.
            if refresh_snapshot(session, activity)? {
                pending = Some(WatchSignal::RefreshChanged);
            }
            next_refresh = std::time::Instant::now() + refresh;
            continue;
        }
        if now >= next_poll {
            next_poll = now + interval().max(WATCH_POLL_FLOOR);
            pending = Some(WatchSignal::Poll);
            continue;
        }
        let deadline = [next_refresh, next_poll, now + WATCH_KEEPALIVE]
            .into_iter()
            .min()
            .unwrap_or(next_refresh);
        let idle = match session.idle() {
            Ok(idle) => idle,
            Err(_) if control.stopped() => break,
            Err(error) => return Err(format!("启动 IDLE 失败：{error}")),
        };
        let outcome = idle.wait_with_timeout(
            deadline
                .saturating_duration_since(std::time::Instant::now())
                .max(Duration::from_millis(1)),
        );
        if control.stopped() {
            break;
        }
        let outcome = outcome.map_err(|e| format!("等待 IDLE 通知失败：{e}"))?;
        // Servers may wake IDLE with status lines that do not change the
        // mailbox; only a tracked EXISTS/EXPUNGE/UID change starts a download.
        if outcome == imap::extensions::idle::WaitOutcome::MailboxChanged && take_changed(activity)
        {
            pending = Some(WatchSignal::MailboxChanged);
        }
    }
    Ok(WatchOutcome::Stopped)
}
pub fn watch_imap(
    a: &Account,
    secret: &Secret,
    control: &ConnectionControl,
    ready: impl FnMut(),
    sync: impl FnMut(WatchSignal, &mut WatchSession) -> Result<()>,
    interval: impl Fn() -> Duration,
) -> Result<WatchOutcome> {
    let result = catch_unwind(AssertUnwindSafe(|| {
        let activity = Arc::new(Mutex::new(MailboxActivity::default()));
        let observed = activity.clone();
        let mut session = imap_session_using(a, secret, Some(control), |stream| {
            ObservedStream::new(stream, observed)
        })?;
        watch_session(
            &mut session,
            &activity,
            control,
            ready,
            sync,
            interval,
            WATCH_REFRESH,
        )
    }))
    .unwrap_or_else(|_| Err("服务器实时通知响应不兼容，继续使用定时补查".into()));
    control.clear();
    result
}
pub(crate) const SYNC_STOPPED_BY_ACCOUNT_CHANGE: &str =
    "账号已暂停或连接配置已修改，停止旧收取任务";

fn account_stopped(store: &Store, a: &Account) -> bool {
    store
        .account(&a.id)
        .is_ok_and(|current| !current.enabled || !current.same_connection(a))
}

/// Download the inbox on the connection that owns it. The caller keeps the
/// session listening afterwards, so this never opens a second INBOX session.
pub fn sync_inbox_session<T: std::io::Read + Write>(
    store: &Store,
    a: &Account,
    session: &mut imap::Session<T>,
    control: &Arc<ConnectionControl>,
    updated: impl Fn(),
) -> Result<u32> {
    catch_unwind(AssertUnwindSafe(|| {
        sync_imap_scope_controlled(store, a, session, &updated, Some("INBOX"), Some(control))
    }))
    .unwrap_or_else(|_| Err("邮件协议库处理响应异常；已下载的本地存档已保留".into()))
}
fn smtp_hello_name() -> lettre::transport::smtp::extension::ClientId {
    use lettre::transport::smtp::extension::ClientId;
    ClientId::Domain("localhost".into())
}
fn smtp(a: &Account, s: &Secret) -> Result<SmtpTransport> {
    let route = crate::proxy::route(&a.smtp_host, a.smtp_port).map_err(|e| {
        format!(
            "建立 SMTP 代理路由失败（{}:{}）：{e}",
            a.smtp_host, a.smtp_port
        )
    })?;
    let builder = if let Some(local_port) = route {
        let parameters = TlsParameters::new(a.smtp_host.clone()).map_err(|e| {
            format!(
                "初始化 SMTP TLS 参数失败（{}:{}）：{e}",
                a.smtp_host, a.smtp_port
            )
        })?;
        let tls = if a.smtp_tls == "starttls" {
            Tls::Required(parameters)
        } else {
            Tls::Wrapper(parameters)
        };
        SmtpTransport::builder_dangerous("127.0.0.1")
            .port(local_port)
            .tls(tls)
    } else if a.smtp_tls == "starttls" {
        SmtpTransport::starttls_relay(&a.smtp_host).map_err(|e| {
            format!(
                "初始化 SMTP STARTTLS 连接失败（{}:{}）：{e}",
                a.smtp_host, a.smtp_port
            )
        })?
    } else {
        SmtpTransport::relay(&a.smtp_host).map_err(|e| {
            format!(
                "初始化 SMTP TLS 连接失败（{}:{}）：{e}",
                a.smtp_host, a.smtp_port
            )
        })?
    };
    let user = if a.smtp_username.is_empty() {
        a.username.clone()
    } else {
        a.smtp_username.clone()
    };
    let pass = if a.auth == "oauth" {
        s.access_token.clone()
    } else if s.smtp_password.is_empty() {
        s.password.clone()
    } else {
        s.smtp_password.clone()
    };
    let mut builder = builder
        .hello_name(smtp_hello_name())
        .port(route.unwrap_or(a.smtp_port))
        .timeout(Some(Duration::from_secs(45)))
        .credentials(Credentials::new(user, pass));
    if a.auth == "oauth" {
        builder = builder.authentication(vec![Mechanism::Xoauth2]);
    }
    Ok(builder.build())
}
fn pop_line<T: BufRead>(r: &mut T) -> Result<Vec<u8>> {
    let mut bytes = Vec::new();
    std::io::Read::take(&mut *r, 100 * 1024 * 1024)
        .read_until(b'\n', &mut bytes)
        .map_err(|e| format!("读取 POP3 响应失败：{e}"))?;
    if bytes.is_empty() || !bytes.ends_with(b"\n") {
        return Err("POP3 响应中断或超过大小限制".into());
    }
    Ok(bytes)
}
fn pop_command<T: std::io::Read + Write>(r: &mut BufReader<T>, command: &str) -> Result<()> {
    if command.contains(['\r', '\n']) {
        return Err("无效 POP3 命令".into());
    }
    r.get_mut()
        .write_all(format!("{command}\r\n").as_bytes())
        .map_err(|e| format!("发送 POP3 命令失败：{e}"))?;
    r.get_mut()
        .flush()
        .map_err(|e| format!("刷新 POP3 命令失败：{e}"))?;
    let response = pop_line(r)?;
    if !response.starts_with(b"+OK") {
        let detail: String =
            crate::diagnostics::sanitize_message(&String::from_utf8_lossy(&response))
                .chars()
                .take(240)
                .collect();
        return Err(if detail.is_empty() {
            "POP3 服务器拒绝操作，请检查认证信息与协议开通状态".into()
        } else {
            format!("POP3 服务器拒绝操作（{detail}），请检查认证信息与协议开通状态")
        });
    }
    Ok(())
}
fn pop_multiline<T: BufRead>(r: &mut T) -> Result<Vec<u8>> {
    let mut all = Vec::new();
    loop {
        let mut line = pop_line(r)?;
        if line == b".\r\n" || line == b".\n" {
            break;
        }
        if line.starts_with(b"..") {
            line.remove(0);
        }
        if all.len() + line.len() > 100 * 1024 * 1024 {
            return Err("单封邮件超过当前 100 MB 收取上限".into());
        }
        all.extend(line);
    }
    Ok(all)
}
fn pop_session(a: &Account, s: &Secret) -> Result<BufReader<TlsStream<TcpStream>>> {
    pop_session_using(a, s, None)
}
fn pop_session_using(
    a: &Account,
    s: &Secret,
    control: Option<&ConnectionControl>,
) -> Result<BufReader<TlsStream<TcpStream>>> {
    let tcp = socket(&a.incoming_host, a.incoming_port)?;
    if let Some(control) = control {
        control.attach(&tcp)?;
    }
    let tls = TlsConnector::new().map_err(|e| format!("初始化收件 TLS 失败：{e}"))?;
    let mut r = if a.incoming_tls == "starttls" {
        let mut p = BufReader::new(tcp);
        if !pop_line(&mut p)?.starts_with(b"+OK") {
            return Err("POP3 欢迎响应无效".into());
        }
        pop_command(&mut p, "STLS")?;
        BufReader::new(tls.connect(&a.incoming_host, p.into_inner()).map_err(|e| {
            format!(
                "收件 TLS 握手失败（{}:{}）：{e}",
                a.incoming_host, a.incoming_port
            )
        })?)
    } else {
        let mut p = BufReader::new(tls.connect(&a.incoming_host, tcp).map_err(|e| {
            format!(
                "收件 TLS 握手失败（{}:{}）：{e}",
                a.incoming_host, a.incoming_port
            )
        })?);
        if !pop_line(&mut p)?.starts_with(b"+OK") {
            return Err("POP3 欢迎响应无效".into());
        }
        p
    };
    if a.auth == "oauth" {
        use base64::Engine;
        let token = base64::engine::general_purpose::STANDARD.encode(format!(
            "user={}\x01auth=Bearer {}\x01\x01",
            a.username, s.access_token
        ));
        pop_command(&mut r, &format!("AUTH XOAUTH2 {token}"))?;
    } else {
        pop_command(&mut r, &format!("USER {}", a.username))?;
        pop_command(&mut r, &format!("PASS {}", s.password))?;
    }
    Ok(r)
}
pub fn test_with_progress(a: &Account, s: &Secret, progress: &impl Fn(&str)) -> Result<()> {
    a.validate()?;
    progress("incoming");
    if a.protocol == "ews" {
        // EWS 收发同端点：FindFolder 成功即验证完毕，不再走 IMAP/POP3/SMTP。
        let t = ews_transport()?;
        return ews_test_with_transport(a, &s.password, &t);
    }
    if a.protocol == "imap" {
        let session = imap_session(a, s)?;
        best_effort_imap_logout(session);
    } else {
        let mut pop = pop_session(a, s)?;
        pop_command(&mut pop, "QUIT").map_err(|e| {
            format!(
                "POP3 登录成功，但退出测试连接失败（{}:{}）：{e}",
                a.incoming_host, a.incoming_port
            )
        })?;
    }
    progress("smtp");
    if !smtp(a, s)
        .map_err(|e| format!("收件成功，但{e}"))?
        .test_connection()
        .map_err(|e| {
            format!(
                "收件成功，但 SMTP 连接失败（{}:{}）：{e}",
                a.smtp_host, a.smtp_port
            )
        })?
    {
        return Err("SMTP 未通过连接测试".into());
    }
    Ok(())
}

fn best_effort_imap_logout<T: std::io::Read + Write>(mut session: imap::Session<T>) {
    // Some servers, including iCloud, close after an untagged BYE without
    // sending the tagged LOGOUT completion. Authentication has already
    // succeeded, so logout transport or parse errors must not negate it.
    let _ = catch_unwind(AssertUnwindSafe(|| session.logout()));
}
// A tagged OK alone is not a successful mailbox selection. Some servers
// acknowledge a hierarchy container without the required EXISTS response; the
// library otherwise returns a default Mailbox and subsequent commands can read
// the previously selected directory. Keep presence distinct from EXISTS 0.
const INCONSISTENT_SELECTION: &str =
    "服务器报告该文件夹为空，但又返回邮件 UID，目录响应相互矛盾；已停止读取，原来源与本地存档保留";
const UNVERIFIED_EMPTY_SELECTION: &str =
    "目录先前响应异常，本次空目录响应仍缺少 UIDVALIDITY，无法核对旧来源；继续隔离并保留本地存档";
fn unreliable_selection(e: &str) -> bool {
    matches!(
        e,
        MISSING_SELECTION | INCONSISTENT_SELECTION | UNVERIFIED_EMPTY_SELECTION
    )
}
const MISSING_SELECTION: &str =
    "服务器未返回该文件夹的邮件数量，无法确认目录已打开；已停止读取，原来源与本地存档保留";
fn examine_verified<T: std::io::Read + Write>(
    session: &mut imap::Session<T>,
    folder: &str,
) -> Result<imap::types::Mailbox> {
    use imap_proto::{MailboxDatum, Response, ResponseCode};
    if folder.bytes().any(|b| matches!(b, b'\r' | b'\n' | 0)) {
        return Err("文件夹名称无效".into());
    }
    let quoted = folder.replace('\\', "\\\\").replace('"', "\\\"");
    let response = session
        .run_command_and_read_response(format!("EXAMINE \"{quoted}\""))
        .map_err(err)?;
    let mut remaining = response.as_slice();
    let mut mailbox = imap::types::Mailbox::default();
    let mut exists = false;
    while !remaining.is_empty() {
        let (rest, parsed) = imap_proto::parse_response(remaining)
            .map_err(|_| "打开文件夹的响应无效或未完整传输".to_string())?;
        remaining = rest;
        match parsed {
            Response::MailboxData(MailboxDatum::Exists(n)) => {
                mailbox.exists = n;
                exists = true;
            }
            Response::MailboxData(MailboxDatum::Recent(n)) => mailbox.recent = n,
            Response::MailboxData(MailboxDatum::Flags(flags)) => mailbox.flags.extend(
                flags
                    .into_iter()
                    .map(String::from)
                    .map(imap::types::Flag::from),
            ),
            Response::Data {
                code: Some(code), ..
            } => match code {
                ResponseCode::UidValidity(v) => mailbox.uid_validity = Some(v),
                ResponseCode::UidNext(v) => mailbox.uid_next = Some(v),
                ResponseCode::Unseen(v) => mailbox.unseen = Some(v),
                ResponseCode::PermanentFlags(flags) => mailbox.permanent_flags.extend(
                    flags
                        .into_iter()
                        .map(String::from)
                        .map(imap::types::Flag::from),
                ),
                _ => {}
            },
            _ => {}
        }
    }
    if !exists {
        return Err(MISSING_SELECTION.into());
    }
    Ok(mailbox)
}

fn mailbox_uid_validity<T: std::io::Read + Write>(
    session: &mut imap::Session<T>,
    folder: &str,
    mailbox: &imap::types::Mailbox,
) -> Result<Option<u32>> {
    if let Some(validity) = mailbox.uid_validity.filter(|v| *v != 0) {
        return Ok(Some(validity));
    }

    // imap 2.4 sends STATUS attributes to unsolicited_responses instead of
    // filling the returned Mailbox. Discard older events before this query.
    for _ in session.unsolicited_responses.try_iter() {}
    let status = match session.status(folder, "(UIDVALIDITY)") {
        Ok(status) => status,
        // Some servers omit or do not implement this item. Re-fetch content
        // rather than trusting a made-up UID namespace across sessions.
        Err(imap::error::Error::No(_)) | Err(imap::error::Error::Bad(_)) => {
            imap::types::Mailbox::default()
        }
        Err(imap::error::Error::Parse(imap::error::ParseError::Invalid(data))) => {
            let diagnostic: String = String::from_utf8_lossy(&data).chars().take(256).collect();
            return Err(format!("查询 UIDVALIDITY 响应无法解析：{diagnostic:?}"));
        }
        Err(e) => return Err(format!("查询 UIDVALIDITY 失败：{e}")),
    };
    let mut validity = status.uid_validity.filter(|v| *v != 0);
    for response in session.unsolicited_responses.try_iter() {
        if let imap::types::UnsolicitedResponse::Status {
            mailbox,
            attributes,
        } = response
        {
            if mailbox != folder
                && !(mailbox.eq_ignore_ascii_case("INBOX") && folder.eq_ignore_ascii_case("INBOX"))
            {
                continue;
            }
            for attribute in attributes {
                if let imap::types::StatusAttribute::UidValidity(v) = attribute {
                    validity = (v != 0).then_some(v);
                }
            }
        }
    }
    // Some servers clear the selected mailbox when STATUS is issued for it.
    // Restore read-only selection before SEARCH/FETCH. Never use CLOSE (which
    // can expunge messages), and reject a namespace rollover between queries.
    let reopened =
        examine_verified(session, folder).map_err(|e| format!("重新打开文件夹失败：{e}"))?;
    if let Some(current) = reopened.uid_validity.filter(|v| *v != 0) {
        if validity.is_some_and(|previous| previous != current) {
            return Err("文件夹在查询期间已重建，请重新收取".into());
        }
        validity = Some(current);
    }
    Ok(validity)
}

fn uid_search_response_shape(data: &[u8], offset: Option<usize>) -> String {
    // Preserve only fixed IMAP syntax. Visible space markers survive the log
    // sanitizer, which collapses consecutive spaces and strips line breaks.
    const EDGE_BYTES: usize = 48;
    const FULL_BYTES: usize = 160;
    const SYNTAX: &[&str] = &[
        "SEARCH",
        "ESEARCH",
        "TAG",
        "UID",
        "ALL",
        "MIN",
        "MAX",
        "COUNT",
        "MODSEQ",
        "OK",
        "NO",
        "BAD",
        "BYE",
        "EXISTS",
        "RECENT",
        "EXPUNGE",
        "FETCH",
        "CAPABILITY",
        "FLAGS",
        "ALERT",
        "PARSE",
        "SERVERBUG",
        "CLIENTBUG",
        "UNAVAILABLE",
        "LIMIT",
        "UIDVALIDITY",
        "UIDNEXT",
    ];
    const DELIMITERS: &[u8] = b"*+()[]{}\",:";
    let is_atom =
        |byte: u8| byte != b' ' && !byte.is_ascii_control() && !DELIMITERS.contains(&byte);
    // A server can send unsolicited FETCH data even during SEARCH. Stop the
    // sample at the first literal marker so no payload bytes are sampled.
    let mut sample_end = 0;
    for line in data.split_inclusive(|byte| *byte == b'\n') {
        sample_end += line.len();
        let line = line.strip_suffix(b"\n").unwrap_or(line);
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if let Some(prefix) = line.strip_suffix(b"}") {
            if let Some(start) = prefix.iter().rposition(|byte| *byte == b'{') {
                let size = &prefix[start + 1..];
                let size = size.strip_suffix(b"+").unwrap_or(size);
                if !size.is_empty() && size.iter().all(u8::is_ascii_digit) {
                    break;
                }
            }
        }
    }
    let sample = &data[..sample_end];
    let mut shape = String::new();
    let append_sample = |shape: &mut String, sample: &[u8]| {
        for token in sample.chunk_by(|a, b| is_atom(*a) && is_atom(*b)) {
            match token {
                b" " => shape.push('␠'),
                b"\t" => shape.push_str("\\t"),
                b"\r" => shape.push_str("\\r"),
                b"\n" => shape.push_str("\\n"),
                [byte] if DELIMITERS.contains(byte) => shape.push(*byte as char),
                [byte] if byte.is_ascii_control() => shape.push_str("<control>"),
                atom if atom.iter().all(u8::is_ascii_digit) => shape.push_str("<n>"),
                atom => match SYNTAX
                    .iter()
                    .find(|syntax| atom.eq_ignore_ascii_case(syntax.as_bytes()))
                {
                    Some(_) => shape.push_str(&String::from_utf8_lossy(atom)),
                    None if std::str::from_utf8(atom).is_err() => shape.push_str("<non-UTF-8>"),
                    None => shape.push_str("<text>"),
                },
            }
        }
    };
    if sample.len() <= FULL_BYTES {
        append_sample(&mut shape, sample);
    } else {
        let tail_start = sample.len() - EDGE_BYTES;
        append_sample(&mut shape, &sample[..EDGE_BYTES]);
        let mut next = EDGE_BYTES;
        if let Some(offset) = offset.filter(|offset| (EDGE_BYTES..tail_start).contains(offset)) {
            let start = offset.saturating_sub(16).max(EDGE_BYTES);
            let end = (offset + 48).min(tail_start);
            if start > next {
                shape.push_str(&format!("<omitted:{}B>", start - next));
            }
            append_sample(&mut shape, &sample[start..end]);
            next = end;
        }
        if tail_start > next {
            shape.push_str(&format!("<omitted:{}B>", tail_start - next));
        }
        append_sample(&mut shape, &sample[tail_start..]);
    }
    if sample_end < data.len() {
        shape.push_str("<literal-omitted>");
    }
    shape
}

fn uid_search_failure_detail(
    stage: imap::UidSearchStage,
    error: &imap::Error,
    data: &[u8],
    offset: Option<usize>,
) -> String {
    use imap::{error::ParseError, Error, UidSearchStage};
    let reason = match (stage, error) {
        (_, Error::Parse(ParseError::Invalid(_))) => "invalid-response".into(),
        (UidSearchStage::Response, Error::Parse(ParseError::Unexpected(_))) => {
            "tag-mismatch".into()
        }
        (_, Error::Parse(ParseError::Unexpected(_))) => "unexpected-result".into(),
        (_, Error::No(_)) => "server-NO".into(),
        (_, Error::Bad(_)) => "server-BAD".into(),
        (_, Error::ConnectionLost) => "connection-lost".into(),
        (_, Error::Io(error)) => format!("io-{:?}", error.kind()),
        (_, Error::Parse(_)) => "parse-error".into(),
        _ => "other-error".into(),
    };
    let position = |offset: Option<usize>| offset.map_or("none".into(), |n| n.to_string());
    let line_count = data.iter().filter(|byte| **byte == b'\n').count();
    let double_space = data.windows(2).position(|pair| pair == b"  ");
    let ending = if data.ends_with(b"\r\n") {
        "CRLF"
    } else if data.ends_with(b"\n") {
        "LF"
    } else if data.is_empty() {
        "none"
    } else {
        "unterminated"
    };
    let shape = uid_search_response_shape(data, offset);
    format!(
        "phase={stage:?} reason={reason} bytes={} newlines={line_count} frameOffset={} firstDoubleSpace={} ending={ending} response={shape}",
        data.len(),
        position(offset),
        position(double_space),
    )
}

fn response_outline(data: &[u8]) -> String {
    let mut out = String::new();
    let mut i = 0;
    while i < data.len() && out.len() < 600 {
        match data[i] {
            b'"' => {
                i += 1;
                let start = i;
                let mut escaped = false;
                while i < data.len() {
                    if data[i] == b'\\' {
                        escaped = true;
                        i = (i + 2).min(data.len());
                    } else if data[i] == b'"' {
                        break;
                    } else {
                        i += 1;
                    }
                }
                let value = &data[start..i];
                let text = std::str::from_utf8(value);
                // Only fixed MIME grammar tokens can be shown. Parameters,
                // names, IDs, boundaries and dates remain redacted.
                const MIME_TOKENS: &[&str] = &[
                    "TEXT",
                    "PLAIN",
                    "HTML",
                    "APPLICATION",
                    "OCTET-STREAM",
                    "IMAGE",
                    "JPEG",
                    "PNG",
                    "GIF",
                    "MESSAGE",
                    "RFC822",
                    "MULTIPART",
                    "MIXED",
                    "ALTERNATIVE",
                    "RELATED",
                    "INLINE",
                    "ATTACHMENT",
                    "7BIT",
                    "8BIT",
                    "BINARY",
                    "BASE64",
                    "QUOTED-PRINTABLE",
                    "CHARSET",
                    "BOUNDARY",
                    "NAME",
                    "FILENAME",
                ];
                if !escaped
                    && text.is_ok_and(|s| MIME_TOKENS.contains(&s.to_ascii_uppercase().as_str()))
                {
                    out.push('"');
                    out.push_str(text.unwrap());
                    out.push('"');
                } else if text.is_err() {
                    out.push_str(&format!("\"<non-utf8:{} bytes>\"", value.len()));
                } else {
                    out.push_str("\"…\"");
                }
                if i < data.len() {
                    i += 1;
                }
            }
            b'{' => {
                if let Some(end) = data[i..].iter().position(|&b| b == b'}') {
                    let length = std::str::from_utf8(&data[i + 1..i + end])
                        .ok()
                        .and_then(|n| n.parse::<usize>().ok());
                    if let Some(length) = length {
                        let start = i + end + 1;
                        if data.get(start..start + 2) == Some(b"\r\n") {
                            out.push_str(&format!("{{{length}}}<literal>"));
                            i = (start + 2).saturating_add(length).min(data.len());
                            continue;
                        }
                    }
                }
                out.push('{');
                i += 1;
            }
            b'\r' | b'\n' => {
                out.push(' ');
                i += 1;
            }
            b if b.is_ascii_digit() || b.is_ascii_whitespace() || b"*()[]\\{}".contains(&b) => {
                out.push(b as char);
                i += 1;
            }
            _ => {
                let start = i;
                while i < data.len()
                    && (data[i].is_ascii_alphanumeric() || b"._-/".contains(&data[i]))
                {
                    i += 1;
                }
                if start == i {
                    i += 1;
                    out.push('?');
                    continue;
                }
                let atom = String::from_utf8_lossy(&data[start..i]);
                if [
                    "FETCH",
                    "UID",
                    "FLAGS",
                    "INTERNALDATE",
                    "RFC822.SIZE",
                    "BODYSTRUCTURE",
                    "BODY",
                    "HEADER",
                    "NIL",
                    "SEEN",
                    "ANSWERED",
                    "FLAGGED",
                    "DELETED",
                    "DRAFT",
                    "RECENT",
                ]
                .contains(&atom.to_ascii_uppercase().as_str())
                {
                    out.push_str(&atom);
                } else {
                    out.push_str("<atom>");
                }
            }
        }
    }
    out
}

fn parse_full_fetch(response: &[u8], uid: u32) -> Result<(&[u8], Option<u32>, bool)> {
    use imap_proto::{AttributeValue, Response};
    let mut remaining = response;
    let mut body = None;
    let mut size = None;
    let mut read = false;
    while !remaining.is_empty() {
        let (rest, response) = imap_proto::parse_response(remaining)
            .map_err(|_| "服务器邮件响应无效或未完整传输".to_string())?;
        remaining = rest;
        if let Response::Fetch(_, attributes) = response {
            if !attributes
                .iter()
                .any(|a| matches!(a, AttributeValue::Uid(v) if *v == uid))
            {
                continue;
            }
            for attribute in attributes {
                match attribute {
                    AttributeValue::BodySection {
                        section: None,
                        index: Some(_),
                        ..
                    } => {
                        return Err("服务器仅返回了部分邮件，未标记为完整保存".into());
                    }
                    AttributeValue::BodySection {
                        section: None,
                        index: None,
                        data: Some(raw),
                    }
                    | AttributeValue::Rfc822(Some(raw)) => body = Some(raw),
                    AttributeValue::Rfc822Size(v) => size = Some(v),
                    AttributeValue::Flags(flags) => read = flags.contains(&"\\Seen"),
                    _ => {}
                }
            }
        }
    }
    // The parser consumes precisely the literal's {N} bytes. This is the
    // transport completeness check; RFC822.SIZE is separate server metadata.
    Ok((body.ok_or("服务器未返回完整邮件内容")?, size, read))
}

// UID and FLAGS must occur together in the same FETCH. Missing FLAGS is not
// evidence that either flag was cleared; unsolicited/out-of-set rows are ignored
// by the caller, and malformed responses are rejected before any store update.
fn remote_flags(response: &[u8]) -> Result<Vec<(u32, bool, bool)>> {
    use imap_proto::{AttributeValue, Response};
    let mut remaining = response;
    let mut rows = Vec::new();
    while !remaining.is_empty() {
        let (rest, parsed) = imap_proto::parse_response(remaining)
            .map_err(|_| "服务器标记响应无效或未完整传输".to_string())?;
        remaining = rest;
        if let Response::Fetch(_, attributes) = parsed {
            let uid = attributes.iter().find_map(|a| match a {
                AttributeValue::Uid(v) if *v > 0 => Some(*v),
                _ => None,
            });
            let flags = attributes.iter().find_map(|a| match a {
                AttributeValue::Flags(v) => Some(v),
                _ => None,
            });
            if let (Some(uid), Some(flags)) = (uid, flags) {
                rows.push((
                    uid,
                    flags.iter().any(|f| f.eq_ignore_ascii_case("\\Seen")),
                    flags.iter().any(|f| f.eq_ignore_ascii_case("\\Flagged")),
                ));
            }
        }
    }
    Ok(rows)
}

#[cfg(test)]
fn sync_imap<T: std::io::Read + Write>(
    store: &Store,
    a: &Account,
    session: &mut imap::Session<T>,
) -> Result<u32> {
    sync_imap_with_updates(store, a, session, &|| {})
}
#[cfg(test)]
fn sync_imap_with_updates<T: std::io::Read + Write>(
    store: &Store,
    a: &Account,
    session: &mut imap::Session<T>,
    updated: &impl Fn(),
) -> Result<u32> {
    sync_imap_scope(store, a, session, updated, None)
}
#[cfg(test)]
fn sync_imap_scope<T: std::io::Read + Write>(
    store: &Store,
    a: &Account,
    session: &mut imap::Session<T>,
    updated: &impl Fn(),
    only: Option<&str>,
) -> Result<u32> {
    sync_imap_scope_controlled(store, a, session, updated, only, None)
}
fn sync_imap_scope_controlled<T: std::io::Read + Write>(
    store: &Store,
    a: &Account,
    session: &mut imap::Session<T>,
    updated: &impl Fn(),
    only: Option<&str>,
    control: Option<&Arc<ConnectionControl>>,
) -> Result<u32> {
    let scope_started = std::time::Instant::now();
    let mut count = 0;
    let mut selection_errors = Vec::new();
    let remote_folders = discover_remote_folders(&a.id, session)?;
    store.save_remote_folders(&a.id, &remote_folders)?;
    let remote_folders = store.remote_folders(Some(&a.id))?;
    let saved_folders = store
        .retention_overrides(&a.id)?
        .into_iter()
        .filter(|item| item.save_locally)
        .map(|item| item.folder)
        .collect::<std::collections::HashSet<_>>();
    let mut folders = remote_folders
        .iter()
        .filter(|folder| folder.selectable)
        .filter(|folder| {
            // The listener owns INBOX while it is connected: its own periodic
            // check keeps the inbox current, and a sweep on another connection
            // must not become the INBOX session that receives notifications.
            let listened =
                folder.name.eq_ignore_ascii_case("INBOX") && crate::realtime::inbox_watched(&a.id);
            only.is_some()
                || (!listened
                    && (saved_folders.contains(&folder.name)
                        || !crate::remote::excluded_from_auto_sync(folder)))
        })
        .map(|folder| folder.name.clone())
        .collect::<Vec<_>>();
    folders.sort_by_key(|f| !f.eq_ignore_ascii_case("INBOX"));
    for folder in folders {
        if only.is_some_and(|name| name != folder) {
            continue;
        }
        let current = store.account(&a.id)?;
        if !current.enabled || !current.same_connection(a) {
            return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
        }
        // A listener that claimed INBOX after the folder list was built owns
        // the folder; selecting it here would make this sweep the newest
        // INBOX session and divert the provider's push notifications.
        if only.is_none()
            && folder.eq_ignore_ascii_case("INBOX")
            && crate::realtime::inbox_watched(&a.id)
        {
            continue;
        }
        let folder_gate = crate::sync_control::folder_gate(&store.root, &a.id, &folder)?;
        let gate_started = std::time::Instant::now();
        let _folder_guard = folder_gate.lock().map_err(err)?;
        let observed_activity = folder_gate.activity();
        let should_yield =
            || folder.eq_ignore_ascii_case("INBOX") && folder_gate.activity() != observed_activity;
        if only.is_some_and(|name| name.eq_ignore_ascii_case("INBOX")) {
            let _ = store.log(&format!(
                "{} 收件诊断：目录准备 {} 毫秒；等待收件箱任务 {} 毫秒，开始检查邮件",
                a.email,
                scope_started.elapsed().as_millis(),
                gate_started.elapsed().as_millis(),
            ));
        }
        let mut stage = "打开文件夹".to_string();
        let mut evidence = crate::folder_health::SelectionEvidence::default();
        let mut active_uid: Option<(u32, String)> = None;
        let mut sync_folder = || -> Result<()> {
            let mailbox = examine_verified(session, &folder)?;
            stage = "查询邮件 UID".into();
            let search_started = std::time::Instant::now();
            let mut ids = session
                .uid_search_with_diagnostics("ALL", |phase, error, data, offset| {
                    let folder_scope = if folder.eq_ignore_ascii_case("INBOX") {
                        "INBOX"
                    } else {
                        "other"
                    };
                    let selection_scope = if only.is_some() { "single" } else { "sweep" };
                    let failure = if matches!(error, imap::Error::Parse(_)) {
                        "parse failure"
                    } else {
                        "failure"
                    };
                    let elapsed_ms = search_started.elapsed().as_millis();
                    let detail = uid_search_failure_detail(phase, error, data, offset);
                    store.log_diagnostic(
                        "WARN",
                        "imap",
                        &format!(
                            "UID SEARCH ALL {failure} folder={folder_scope} scope={selection_scope} EXAMINE=OK exists={} uidNextPresent={} uidValidityPresent={} elapsedMs={elapsed_ms} {detail}",
                            mailbox.exists,
                            mailbox.uid_next.is_some(),
                            mailbox.uid_validity.is_some(),
                        ),
                    );
                })
                .map_err(err)?
                .into_iter()
                .collect::<Vec<_>>();
            // SEARCH may include a newer unsolicited EXISTS when mail arrived
            // after EXAMINE. Otherwise an empty mailbox returning UIDs cannot
            // safely identify this directory (observed on Tencent/QQ containers).
            let mut exists = mailbox.exists;
            for response in session.unsolicited_responses.try_iter() {
                if let imap::types::UnsolicitedResponse::Exists(n) = response {
                    exists = n;
                }
            }
            evidence.exists = Some(exists);
            evidence.uid_count = Some(ids.len());
            if exists == 0 && !ids.is_empty() {
                store.log(&format!("文件夹「{folder}」目录诊断：EXAMINE/EXISTS=0，UID SEARCH={} 项；未执行 FETCH，也未更新来源",ids.len()))?;
                return Err(INCONSISTENT_SELECTION.into());
            }
            // Empty mailboxes need no UID namespace. Tencent returns STATUS
            // () here, which older IMAP parsers cannot consume safely.
            if ids.is_empty() {
                if account_stopped(store, a) {
                    return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
                }
                if mailbox.uid_validity.filter(|v| *v > 0).is_none()
                    && store.folder_isolated_reason(&a.id, &folder)?.is_some()
                {
                    return Err(UNVERIFIED_EMPTY_SELECTION.into());
                }
                store.reconcile_folder(&a.id, &folder, &[])?;
                return store.restore_folder_trust(a, &folder);
            }
            stage = "查询 UIDVALIDITY".into();
            let validity = mailbox_uid_validity(session, &folder, &mailbox)?;
            if validity.is_none() {
                store.log(&format!(
                    "文件夹「{folder}」未提供 UIDVALIDITY，使用完整内容核对与去重（每次重新下载）；只读打开响应：EXISTS={}，FLAGS={} 项，UID SEARCH={} 项",
                    mailbox.exists, mailbox.flags.len(), ids.len()
                ))?;
            }
            let mut cached_flags = Vec::new();
            // Freeze the old UID set before ingesting new mail, then download
            // newest mail before the many network round trips for old flags.
            let prior_cached = validity
                .map(|v| store.cached_flag_uids(a, &folder, v))
                .transpose()?
                .unwrap_or_default();
            ids.sort_unstable();
            ids.reverse();
            let mut remote_ids = Vec::with_capacity(ids.len());
            let lookup = crate::remote::ReceiveLookup::new(store)?;
            let (bypassed, mut failure_keys) = store.folder_sync_failure_keys(&a.id, &folder)?;
            for &uid in &ids {
                let current = lookup.account(&a.id)?;
                if !current.enabled || !current.same_connection(a) {
                    return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
                }
                if should_yield() {
                    // This checkpoint follows a fully consumed FETCH and its
                    // safe publication. A partial UID walk is not a complete
                    // directory snapshot: retain every old source and trust
                    // boundary until a later uninterrupted scan finishes.
                    store.log(&format!(
                        "{} 新实时通知已到达，历史邮件下载让出收件箱；剩余邮件下轮继续，旧来源与本地存档保留",
                        a.email
                    ))?;
                    return Ok(());
                }
                let stable_remote = validity.map(|v| format!("{v}:{uid}"));
                let failure_key = stable_remote
                    .clone()
                    .unwrap_or_else(|| format!("uid:{uid}"));
                if bypassed.contains(&failure_key) {
                    if let Some(ref remote) = stable_remote {
                        remote_ids.push(remote.clone());
                    }
                    continue;
                }
                if let Some(ref remote) = stable_remote {
                    if lookup.source_available(&current, &folder, remote)? {
                        if failure_keys.remove(&failure_key) {
                            let _ = store.clear_sync_failure(&a.id, &folder, &failure_key);
                        }
                        remote_ids.push(remote.clone());
                        continue;
                    }
                }
                active_uid = Some((uid, failure_key.clone()));
                stage = format!("下载 UID {uid} 的完整邮件");
                let (fetched, full, latest) = loop {
                    let current = store.account(&a.id)?;
                    let full = store.should_save_folder(&current, &folder)?;
                    stage = format!(
                        "下载 UID {uid} 的{}",
                        if full {
                            "完整邮件"
                        } else {
                            "邮件头与结构"
                        }
                    );
                    let registration = control
                        .map(|control| {
                            folder_gate.interruptible_download(observed_activity, control)
                        })
                        .transpose()?;
                    let interrupted = || control.is_some_and(|control| control.stopped());
                    let fetched = if interrupted() {
                        None
                    } else {
                        Some(session.run_command_and_read_response(
                        if full { format!("UID FETCH {uid} (UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[])") }
                        else { format!("UID FETCH {uid} (UID FLAGS INTERNALDATE RFC822.SIZE BODYSTRUCTURE BODY.PEEK[HEADER])") }
                    ))
                    };
                    drop(registration);
                    if interrupted() {
                        if account_stopped(store, a) {
                            return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
                        }
                        store.log(&format!("{} 新实时通知已到达，中断当前只读下载并关闭连接；未完整原件不保存，旧来源与存档保留，剩余邮件下轮继续",a.email))?;
                        return Ok(());
                    }
                    let fetched = fetched.ok_or("只读下载已取消")?.map_err(|e| match e {
                        imap::error::Error::Parse(imap::error::ParseError::Invalid(data)) => {
                            let outline = response_outline(&data);
                            let _ = store.log(&format!("文件夹「{folder}」UID {uid} 协议诊断（正文与地址已隐藏）：{outline}"));
                            "服务器邮件响应格式不兼容，已保留诊断信息".into()
                        }
                        imap::error::Error::Parse(_) => "服务器邮件响应无效或未完整传输".into(),
                        other => err(other),
                    })?;
                    let mut latest = store.account(&a.id)?;
                    if !latest.enabled || !latest.same_connection(a) {
                        return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
                    }
                    // Never archive headers as a complete message if retention was
                    // enabled while this request was in flight; fetch the body first.
                    if store.should_save_folder(&latest, &folder)? && !full {
                        continue;
                    }
                    // This payload's completeness is independent of the account
                    // default. ingest rechecks current folder retention before saving.
                    latest.save_locally = full;
                    break (fetched, full, latest);
                };
                let (raw, size, read) = if full {
                    parse_full_fetch(&fetched, uid)?
                } else {
                    parse_header_fetch(&fetched, uid)?
                };
                if let Some(size) = size.filter(|_| full) {
                    if raw.len() != size as usize {
                        store.log(&format!("文件夹「{folder}」UID {uid}：RFC822.SIZE 为 {size}，完整响应为 {} 字节；按完整响应保存", raw.len()))?;
                    }
                }
                let remote = stable_remote
                    .unwrap_or_else(|| format!("content:{uid}:{}", archive::digest(raw)));
                let flags = remote_flags(&fetched)?
                    .into_iter()
                    .find(|(v, _, _)| *v == uid);
                let star = flags.is_some_and(|(_, _, star)| star);
                let read = flags.map_or(read, |(_, read, _)| read);
                // Only this verified MIME/header identity is eligible. New mail
                // receives initial flags before rules; existing mail merges after
                // its source has been (re)published, still under the folder gate.
                let is_new = store
                    .ingest_with_flags(&latest, &folder, &remote, raw, read, star)
                    .map_err(|e| format!("UID {uid}：{e}"))?;
                if is_new {
                    count += 1;
                    updated();
                } else if flags.is_some()
                    && store.merge_remote_flags(
                        &latest,
                        &folder,
                        &[(remote.clone(), read, star)],
                    )? > 0
                {
                    updated();
                }
                if flags.is_some() {
                    cached_flags.push((remote.clone(), read, star));
                }
                if !full {
                    let attachments = header_attachments(&fetched, uid)?;
                    let (cc, priority, sender_on_behalf_of) =
                        archive::header_metadata(raw).map_err(err)?;
                    store.set_remote_metadata(
                        &a.id,
                        &folder,
                        &remote,
                        size,
                        attachments,
                        &cc,
                        &priority,
                        &sender_on_behalf_of,
                    )?;
                }
                for (_, date) in internal_dates(&fetched)? {
                    store.set_server_date(&a.id, &folder, &remote, &date)?;
                }
                if failure_keys.remove(&failure_key) {
                    let _ = store.clear_sync_failure(&a.id, &folder, &failure_key);
                }
                active_uid = None;
                remote_ids.push(remote);
            }
            if only.is_some_and(|name| name.eq_ignore_ascii_case("INBOX")) {
                let _ = store.log(&format!("{} 收件诊断：新邮件检查已完成，新增 {count} 封，目录阶段 {} 毫秒；继续回读旧邮件状态", a.email, scope_started.elapsed().as_millis()));
            }
            if let Some(validity) = validity {
                let cached = ids
                    .iter()
                    .copied()
                    .filter(|uid| prior_cached.contains(uid))
                    .collect::<Vec<_>>();
                for chunk in cached.chunks(100) {
                    stage = "回读已读与星标状态".into();
                    let current = store.account(&a.id)?;
                    if !current.enabled || !current.same_connection(a) {
                        return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
                    }
                    if should_yield() {
                        break;
                    }
                    let set = chunk
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(",");
                    let fetched = session
                        .run_command_and_read_response(format!("UID FETCH {set} (UID FLAGS)"))
                        .map_err(err)?;
                    let flags = remote_flags(&fetched)?
                        .into_iter()
                        .filter(|(uid, _, _)| chunk.contains(uid))
                        .map(|(uid, read, star)| (format!("{validity}:{uid}"), read, star))
                        .collect::<Vec<_>>();
                    cached_flags.extend(flags);
                }
            }
            // Repair previously downloaded messages that had no Date header.
            // Batch requests avoid one network round trip per old message.
            if let Some(validity) = validity {
                let missing = store
                    .unknown_dates(&a.id, &folder)?
                    .into_iter()
                    .filter_map(|remote| {
                        remote
                            .strip_prefix(&format!("{validity}:"))
                            .and_then(|s| s.parse::<u32>().ok())
                    })
                    .collect::<Vec<_>>();
                for chunk in missing.chunks(100) {
                    let current = store.account(&a.id)?;
                    if !current.enabled || !current.same_connection(a) {
                        return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
                    }
                    if should_yield() {
                        break;
                    }
                    let set = chunk
                        .iter()
                        .map(u32::to_string)
                        .collect::<Vec<_>>()
                        .join(",");
                    let response = session
                        .run_command_and_read_response(format!(
                            "UID FETCH {set} (UID INTERNALDATE)"
                        ))
                        .map_err(err)?;
                    for (uid, date) in internal_dates(&response)? {
                        store.set_server_date(
                            &a.id,
                            &folder,
                            &format!("{validity}:{uid}"),
                            &date,
                        )?;
                    }
                }
            }
            // Only replace the current server locations after every fetch and
            // archive write succeeds. Prior local MIME files always remain.
            let current = store.account(&a.id)?;
            if !current.enabled || !current.same_connection(a) {
                return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
            }
            store.reconcile_folder(&a.id, &folder, &remote_ids)?;
            let _ = store.prune_sync_failures(&a.id, &folder, &ids);
            store.restore_folder_trust(a, &folder)?;
            for chunk in cached_flags.chunks(100) {
                if account_stopped(store, a) {
                    return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
                }
                if should_yield() {
                    break;
                }
                if store.merge_remote_flags(a, &folder, chunk)? > 0 {
                    updated();
                }
            }
            if should_yield() {
                let _ = store.log(&format!(
                    "{} 新实时通知已到达，旧邮件状态回读让出收件箱；未检查部分下轮继续",
                    a.email
                ));
            }
            Ok(())
        };
        let result = catch_unwind(AssertUnwindSafe(&mut sync_folder)).unwrap_or_else(|_| {
            Err(format!(
                "{stage}时，邮件协议库处理响应异常；已下载的本地存档已保留"
            ))
        });
        if control.is_some_and(|control| control.stopped()) {
            // Interrupted literal/tagged response: discard the entire session,
            // skip reconciliation and never select another folder on it.
            if result.is_err() && account_stopped(store, a) {
                return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
            }
            result?;
            break;
        }
        if let Err(reason) = &result {
            if unreliable_selection(reason) {
                store.isolate_folder(a, &folder, reason, &evidence)?;
                updated();
            } else if let Some((uid, failure_key)) = active_uid.take() {
                if reason != SYNC_STOPPED_BY_ACCOUNT_CHANGE
                    && reason != "只读下载已取消"
                    && !account_stopped(store, a)
                {
                    let envelope = fetch_uid_envelope(a, &folder, uid);
                    let _ = store.record_sync_failure(
                        &a.id,
                        &folder,
                        &failure_key,
                        uid,
                        &stage,
                        reason,
                        envelope.as_ref(),
                    );
                    let message = crate::sync_failures::format_uid_failure_message(
                        &folder,
                        uid,
                        &stage,
                        reason,
                        envelope.as_ref(),
                    );
                    return Err(message);
                }
            }
        }
        if only.is_none() && result.as_ref().is_err_and(|e| unreliable_selection(e)) {
            // This tagged OK response was fully consumed. Opening the next
            // folder is safe; transport/parse failures still abandon the socket.
            let message = format!("文件夹「{folder}」{stage}失败：{}", result.unwrap_err());
            store.log(&message)?;
            selection_errors.push(message);
            continue;
        }
        if let Err(reason) = result {
            if reason == SYNC_STOPPED_BY_ACCOUNT_CHANGE {
                return Err(reason);
            }
            return Err(format!("文件夹「{folder}」{stage}失败：{reason}"));
        }
    }
    if !selection_errors.is_empty() {
        return Err(format!(
            "{}；其余文件夹已继续检查，本次新增 {count} 封邮件",
            selection_errors.join("；")
        ));
    }
    Ok(count)
}

pub fn sync_with_updates(store: &Store, a: &Account, updated: impl Fn()) -> Result<u32> {
    catch_unwind(AssertUnwindSafe(|| sync_inner(store, a, &updated))).unwrap_or_else(|_| {
        Err("邮件协议库处理响应异常；已下载的本地存档已保留，请重新收取".into())
    })
}

fn sync_inner(store: &Store, a: &Account, updated: &impl Fn()) -> Result<u32> {
    let secret = auth::credentials(a)?;
    let mut count = 0;
    if a.protocol == "imap" {
        let control = Arc::new(ConnectionControl::default());
        let mut session = imap_session_using(a, &secret, Some(&control), |stream| stream)?;
        let result =
            sync_imap_scope_controlled(store, a, &mut session, updated, None, Some(&control));
        count = finish_readonly_sync(&mut session, &control, result)?;
    } else if a.protocol == "ews" {
        count = sync_ews(store, a, &secret, || updated())?;
    } else {
        let folder_gate = crate::sync_control::folder_gate(&store.root, &a.id, "INBOX")?;
        let _folder_guard = folder_gate.lock().map_err(err)?;
        let mut pop = pop_session(a, &secret)?;
        pop_command(&mut pop, "UIDL")?;
        let uidl = String::from_utf8(pop_multiline(&mut pop)?).map_err(err)?;
        let mut remote_ids = Vec::new();
        for line in uidl.lines().rev() {
            let columns = line.split_whitespace().collect::<Vec<_>>();
            if columns.len() != 2 || columns[0].parse::<u32>().is_err() {
                return Err("POP3 UIDL 响应无效".into());
            }
            let current = store.account(&a.id)?;
            if !current.enabled || !current.same_connection(a) {
                return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
            }
            remote_ids.push(columns[1].to_string());
            if store.source_available(&current, "INBOX", columns[1])? {
                continue;
            }
            pop_command(&mut pop, &format!("RETR {}", columns[0]))?;
            let raw = pop_multiline(&mut pop)?;
            let latest = store.account(&a.id)?;
            if !latest.enabled || !latest.same_connection(a) {
                return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
            }
            if store.ingest(&latest, "INBOX", columns[1], &raw, false)? {
                count += 1;
                updated();
            }
        }
        let current = store.account(&a.id)?;
        if !current.enabled || !current.same_connection(a) {
            return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
        }
        store.reconcile_folder(&a.id, "INBOX", &remote_ids)?;
        pop_command(&mut pop, "QUIT")?;
    }
    Ok(count)
}

// ---- EWS Exchange：目录发现、增量同步与已读回写 ----

/// 消费 ews_url 前的守卫：拒绝 userinfo（host 段含 @）、空白与控制字符。
/// 保存校验已收紧，这里在网络调用前再兜底一次，防止凭据混入 URL 与日志。
fn ews_endpoint(a: &Account) -> Result<&str> {
    let url = a.ews_url.as_str();
    let Some(rest) = url.strip_prefix("https://") else {
        return Err("account.editor.ewsUrlInvalid".into());
    };
    let host = rest.split(['/', '?', '#']).next().unwrap_or("");
    if host.is_empty()
        || host.contains('@')
        || host.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err("account.editor.ewsUrlInvalid".into());
    }
    Ok(url)
}
fn ews_transport() -> Result<
    impl Fn(
        &str,
        &str,
        Option<&str>,
    ) -> std::result::Result<(u16, Vec<(String, String)>, Vec<u8>), String>,
> {
    let (proxy, _) = crate::proxy::current()?;
    ews_transport_with_proxy(proxy.as_ref())
}
/// 同一传输装配，代理配置可传入准备期快照（发信路径）；密码始终取当前全局配置。
fn ews_transport_with_proxy(
    proxy: Option<&ProxyConfig>,
) -> Result<
    impl Fn(
        &str,
        &str,
        Option<&str>,
    ) -> std::result::Result<(u16, Vec<(String, String)>, Vec<u8>), String>,
> {
    let (_, proxy_password) = crate::proxy::current()?;
    let client = crate::ews::http_client(proxy, &proxy_password)?;
    Ok(crate::ews::http_transport(client))
}
fn ews_fault_check(body: &[u8]) -> Result<()> {
    match crate::ews::fault(body) {
        Some((code, msg)) => Err(format!("{}: {code} {msg}", crate::ews::map_fault(&code))),
        None => Ok(()),
    }
}
/// 故障类＝服务器明确拒绝：SOAP Fault/认证/URL（错误串携带 account.editor.ews* key
/// 或 401 认证文案）。传输类（「EWS 请求失败：…」等）与其他错误不判来源无效，
/// 与 isolate_folder 的既有原则一致：仅传输失败绝不隔离目录。
/// ErrorServerBusy 是 Exchange 限流，瞬时故障：与传输类同列，同步失败也不隔离目录。
fn ews_is_fault_class(e: &str) -> bool {
    !e.contains("ErrorServerBusy")
        && (e.contains("account.editor.ews") || e.contains("EWS 认证失败"))
}
/// 单封邮件级「已被服务器删除/移走」：SyncFolderItems 列表与 GetItem 取原件之间、
/// 或回写冲突刷新期间，别的客户端删信是常见竞态。这不是文件夹级拒绝：
/// 同步按删除置墓碑并继续本页，回写只阻断该条操作；均不隔离、不登记 folder_health。
/// 覆盖两种响应形态：非 200 SOAP Fault（call_with 已映射为携带 ResponseCode 的
/// Err 串）与 HTTP 200 但 ResponseClass=Error（fault 提取 ErrorItemNotFound）。
fn ews_item_not_found(body: &std::result::Result<Vec<u8>, String>) -> bool {
    match body {
        Err(e) => e.contains("ErrorItemNotFound"),
        Ok(b) => matches!(crate::ews::fault(b), Some((code, _)) if code == "ErrorItemNotFound"),
    }
}
/// 与 IMAP 侧同一原则：只按完整名称精确匹配角色，绝不按用户路径子串猜测。
fn ews_folder_role(row: &crate::ews::FolderRow) -> Option<FolderRole> {
    match row.display.trim().to_lowercase().as_str() {
        "inbox" | "收件箱" => Some(FolderRole::Inbox),
        "sent" | "sent items" | "sent messages" | "sent mail" | "已发送" | "已发送邮件" => {
            Some(FolderRole::Sent)
        }
        "drafts" | "draft" | "草稿" | "草稿箱" => Some(FolderRole::Drafts),
        "deleted items" | "deleted messages" | "trash" | "已删除" | "已删除邮件" | "废纸篓" => {
            Some(FolderRole::Trash)
        }
        "junk email" | "junk" | "spam" | "垃圾邮件" | "垃圾箱" => Some(FolderRole::Junk),
        _ => None,
    }
}
/// 本地规范名（与 rows 逐位对齐）：收件箱固定 INBOX，其余沿 ParentFolderId
/// 链拼接 DisplayName（'/' 分隔），避免不同父目录下的同名文件夹在本地目录表
/// 中冲突。父链缺失或成环时安全截断；完整路径仍重复时追加短 id 片段兜底。
/// 不透明 FolderId 只在同步时经 FindFolder 解析，绝不落入本地来源记录。
fn ews_folder_names(rows: &[crate::ews::FolderRow]) -> Vec<String> {
    use std::collections::{HashMap, HashSet};
    let by_id: HashMap<&str, &crate::ews::FolderRow> =
        rows.iter().map(|r| (r.id.as_str(), r)).collect();
    let mut used: HashSet<String> = HashSet::new();
    rows.iter()
        .map(|row| {
            let base = if ews_folder_role(row) == Some(FolderRole::Inbox) {
                "INBOX".to_string()
            } else {
                let mut parts = vec![row.display.clone()];
                let mut seen: HashSet<&str> = HashSet::from([row.id.as_str()]);
                let mut cur = row;
                while !cur.parent.is_empty() {
                    let Some(parent) = by_id.get(cur.parent.as_str()) else {
                        break;
                    };
                    if !seen.insert(parent.id.as_str()) {
                        break;
                    }
                    parts.push(parent.display.clone());
                    cur = parent;
                }
                parts.reverse();
                parts.join("/")
            };
            let mut name = base.clone();
            if !used.insert(name.clone()) {
                let fragment: String = row.id.chars().take(8).collect();
                name = format!("{base}#{fragment}");
                if !used.insert(name.clone()) {
                    name = format!("{base}#{}", row.id);
                    used.insert(name.clone());
                }
            }
            name
        })
        .collect()
}
fn ews_folder_descriptors(rows: &[crate::ews::FolderRow]) -> Vec<crate::remote::FolderDescriptor> {
    rows.iter()
        .zip(ews_folder_names(rows))
        .map(|(row, name)| crate::remote::FolderDescriptor {
            name,
            display_name: row.display.clone(),
            roles: ews_folder_role(row).into_iter().collect(),
            delimiter: None,
            selectable: true,
        })
        .collect()
}
fn ews_sync_folder_id(rows: &[crate::ews::FolderRow], folder: &str) -> Option<String> {
    if folder.eq_ignore_ascii_case("INBOX") {
        return rows
            .iter()
            .find(|r| ews_folder_role(r) == Some(FolderRole::Inbox))
            .map(|r| r.id.clone());
    }
    // 先按与目录刷新同一套路径构造匹配规范名。
    let names = ews_folder_names(rows);
    if let Some(index) = names.iter().position(|name| name == folder) {
        return Some(rows[index].id.clone());
    }
    // 旧版本缓存的 DisplayName 仍可解析，但同名歧义时绝不猜测。
    let mut matches = rows.iter().filter(|r| r.display == folder);
    let first = matches.next()?;
    matches.next().is_none().then(|| first.id.clone())
}
pub fn ews_folders(
    store: &Store,
    a: &Account,
    secret: &Secret,
) -> Result<Vec<crate::ews::FolderRow>> {
    let t = ews_transport()?;
    ews_folders_with_transport(store, a, &secret.password, &t)
}
pub(crate) fn ews_folders_with_transport(
    store: &Store,
    a: &Account,
    password: &str,
    t: &crate::ews::Transport,
) -> Result<Vec<crate::ews::FolderRow>> {
    let url = ews_endpoint(a)?;
    let body = crate::ews::call_with(
        t,
        url,
        &a.username,
        password,
        &crate::ews::find_folder_soap(),
    )?;
    ews_fault_check(&body)?;
    let rows = crate::ews::parse_folders(&body)?;
    if !store.account(&a.id)?.same_connection(a) {
        return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
    }
    Ok(rows)
}
/// 生产入口：仅同步 INBOX；其余文件夹走 sync_folder_with_updates 参数化入口。
pub fn sync_ews(store: &Store, a: &Account, secret: &Secret, updated: impl Fn()) -> Result<u32> {
    let t = ews_transport()?;
    sync_ews_with_transport(store, a, &secret.password, "INBOX", &t, updated)
}
pub(crate) fn sync_ews_with_transport(
    store: &Store,
    a: &Account,
    password: &str,
    folder: &str,
    t: &crate::ews::Transport,
    updated: impl Fn(),
) -> Result<u32> {
    let url = ews_endpoint(a)?;
    let gate = crate::sync_control::folder_gate(&store.root, &a.id, folder)?;
    let _guard = gate.lock().map_err(err)?;
    let result = sync_ews_pages(store, a, password, folder, url, t, &updated);
    if let Err(reason) = &result {
        // 账号暂停/配置变化是主动停止，不是目录故障；不做隔离。
        if reason != SYNC_STOPPED_BY_ACCOUNT_CHANGE && !account_stopped(store, a) {
            // 只有服务器明确拒绝（SOAP Fault/认证/URL）才隔离目录；
            // 传输类失败仅记日志并返回 Err，trusted_sources 与在途回写不受影响。
            if ews_is_fault_class(reason) {
                let _ = store.isolate_folder(a, folder, reason, &Default::default());
            }
            let _ = store.log(&format!("文件夹「{folder}」EWS 同步失败：{reason}"));
        }
    }
    result
}
fn sync_ews_pages(
    store: &Store,
    a: &Account,
    password: &str,
    folder: &str,
    url: &str,
    t: &crate::ews::Transport,
    updated: &impl Fn(),
) -> Result<u32> {
    let rows = ews_folders_with_transport(store, a, password, t)?;
    let folder_id = ews_sync_folder_id(&rows, folder)
        .ok_or_else(|| format!("服务器目录中未找到文件夹「{folder}」，请刷新目录"))?;
    let mut state = store.ews_state(&a.id, folder)?;
    let mut count = 0;
    loop {
        let current = store.account(&a.id)?;
        if !current.enabled || !current.same_connection(a) {
            return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
        }
        let body = crate::ews::call_with(
            t,
            url,
            &a.username,
            password,
            &crate::ews::sync_folder_soap(&folder_id, state.as_deref()),
        )?;
        ews_fault_check(&body)?;
        let page = crate::ews::parse_sync(&body)?;
        if page.state.is_empty() || (page.more && state.as_deref() == Some(&page.state)) {
            return Err("EWS SyncFolderItems 响应缺少 SyncState 或分页游标未推进".into());
        }
        let current = store.account(&a.id)?;
        if !current.enabled || !current.same_connection(a) {
            return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
        }
        for change in &page.changes {
            match change.kind.as_str() {
                "create" | "update" => {
                    let body = crate::ews::call_with(
                        t,
                        url,
                        &a.username,
                        password,
                        &crate::ews::get_item_soap(&change.item_id),
                    );
                    if ews_item_not_found(&body) {
                        // 邮件已在服务器上消失：与 Delete 事件同一墓碑路径
                        // （无本地记录时为空操作），继续本页其余变更并正常推进
                        // SyncState，不隔离目录、不记故障，避免整页反复重放卡死。
                        store.ews_delete_item(&a.id, folder, &change.item_id)?;
                        continue;
                    }
                    let body = body?;
                    ews_fault_check(&body)?;
                    let (item_id, change_key, raw, is_read) = crate::ews::parse_item(&body)?;
                    let latest = store.account(&a.id)?;
                    if !latest.enabled || !latest.same_connection(a) {
                        return Err(SYNC_STOPPED_BY_ACCOUNT_CHANGE.into());
                    }
                    let remote = format!("ews:{item_id}");
                    if store.ingest(&latest, folder, &remote, &raw, is_read.unwrap_or(false))? {
                        count += 1;
                        updated();
                    }
                    let mail_id = store
                        .source_mail_id(&a.id, folder, &remote)?
                        .ok_or("EWS 邮件入库后缺少来源记录")?;
                    store.ews_upsert_item(&a.id, folder, &item_id, &change_key, &mail_id)?;
                    // 其他设备（Outlook/OWA）的已读变更随同步带回：只改派生
                    // 索引，本地待回写意图优先，MIME 存档绝不改写。
                    if let Some(read) = is_read {
                        if store.ews_merge_server_read(&latest, folder, &item_id, read, None)? {
                            updated();
                        }
                    }
                }
                "readflagchange" => {
                    // 纯标记事件不需要重新下载 MIME，也不能生成反向回写。
                    let read = change.is_read.ok_or("EWS 已读变更缺少 IsRead")?;
                    if store.ews_merge_server_read(
                        a,
                        folder,
                        &change.item_id,
                        read,
                        Some(&change.change_key),
                    )? {
                        updated();
                    }
                }
                "delete" => {
                    // EWS 无 IMAP UID 语义，不做 reconcile_folder 全量对账；
                    // 仅停用该来源，本地存档与 MIME 保留。
                    store.ews_delete_item(&a.id, folder, &change.item_id)?;
                }
                _ => {}
            }
        }
        store.ews_set_state(&a.id, folder, &page.state)?;
        state = Some(page.state);
        if !page.more {
            break;
        }
    }
    // 完整成功同步才恢复目录信任，并重排仍有效的被隔离回写。
    store.restore_folder_trust(a, folder)?;
    Ok(count)
}
fn ews_is_change_key_conflict(e: &str) -> bool {
    e.contains("account.editor.") && e.contains("ChangeKey")
}
fn ews_update_read_once(
    t: &crate::ews::Transport,
    url: &str,
    user: &str,
    password: &str,
    item_id: &str,
    change_key: &str,
    read: bool,
) -> std::result::Result<String, String> {
    let body = crate::ews::call_with(
        t,
        url,
        user,
        password,
        &crate::ews::update_item_read_soap(item_id, change_key, read),
    )?;
    ews_fault_check(&body)?;
    let (_id, new_key) = crate::ews::parse_update(&body)?;
    Ok(new_key)
}
/// 服务器明确拒绝（SOAP Fault/认证/URL）复用既有不可重试分类，
/// 同时记录 folder_health 与日志，失败可见、不静默丢弃；传输类失败保持自动重试。
/// ErrorServerBusy 是 Exchange 限流（携带 BackOffMilliseconds），瞬时故障：
/// 走既有退避重试，不登记 folder_health、不落 blocked。
fn ews_write_failure(
    store: &Store,
    a: &Account,
    op: &crate::operations::Operation,
    e: String,
) -> crate::operations::Failure {
    use crate::operations::Failure;
    if e.contains("ErrorServerBusy") {
        Failure::Retry(e)
    } else if ews_is_fault_class(&e) {
        let _ = store.record_folder_fault(a, &op.folder, &e);
        let _ = store.log(&format!(
            "{} 文件夹「{}」EWS 已读回写失败：{e}",
            a.email, op.folder
        ));
        Failure::Blocked(e)
    } else {
        Failure::Retry(e)
    }
}
pub(crate) fn apply_ews_read_with_transport(
    store: &Store,
    a: &Account,
    password: &str,
    op: &crate::operations::Operation,
    t: &crate::ews::Transport,
) -> std::result::Result<(), crate::operations::Failure> {
    use crate::operations::Failure;
    if op.action != "read" {
        return Err(Failure::Blocked(
            "EWS 账号仅支持已读状态回写，星标保留在本地".into(),
        ));
    }
    let url = ews_endpoint(a).map_err(Failure::Blocked)?;
    let Some(item_id) = op
        .remote_id
        .strip_prefix("ews:")
        .filter(|id| !id.is_empty())
    else {
        return Err(Failure::Blocked("服务器邮件标识无效，请重新收取".into()));
    };
    let Some(change_key) = store
        .ews_change_key(&a.id, &op.folder, item_id)
        .map_err(Failure::Retry)?
    else {
        return Err(Failure::Blocked(
            "该邮件尚未完成 EWS 收取或已被服务器删除，请重新收取后再操作".into(),
        ));
    };
    let new_key = match ews_update_read_once(
        t,
        url,
        &a.username,
        password,
        item_id,
        &change_key,
        op.value,
    ) {
        Ok(key) => key,
        Err(e) if ews_is_change_key_conflict(&e) => {
            // ChangeKey 冲突：GetItem 刷新一次后仅重试一次，仍失败即按故障分类。
            let body = crate::ews::call_with(
                t,
                url,
                &a.username,
                password,
                &crate::ews::get_item_soap(item_id),
            );
            if ews_item_not_found(&body) {
                // 邮件已被服务器删除：只阻断这一条操作，不登记 folder_health、
                // 不隔离目录（下一次完整同步的 Delete 事件会置墓碑）。
                return Err(Failure::Blocked(
                    "该邮件已被服务器删除或移走，请重新收取后再操作".into(),
                ));
            }
            let body = body.map_err(|e| ews_write_failure(store, a, op, e))?;
            ews_fault_check(&body).map_err(|e| ews_write_failure(store, a, op, e))?;
            let (fresh_id, fresh_key, _raw, _is_read) =
                crate::ews::parse_item(&body).map_err(|e| ews_write_failure(store, a, op, e))?;
            if fresh_id != item_id {
                return Err(Failure::Blocked(
                    "EWS 邮件标识已变化，请重新收取后再操作".into(),
                ));
            }
            ews_update_read_once(t, url, &a.username, password, item_id, &fresh_key, op.value)
                .map_err(|e| ews_write_failure(store, a, op, e))?
        }
        Err(e) => return Err(ews_write_failure(store, a, op, e)),
    };
    store
        .ews_upsert_item(&a.id, &op.folder, item_id, &new_key, &op.mail_id)
        .map_err(Failure::Retry)?;
    Ok(())
}

// ---- EWS 发信：CreateItem SendAndSaveCopy（服务器发送并保存已发送副本） ----

/// 发信准备：端点守卫 + 凭据库密码 + 代理配置快照。
/// 这些失败都发生在任何 POST 之前，属于「确定未发送」，沿用既有 failed 分类。
/// 投递时用该快照经 ews_transport_with_proxy 构建传输，与其余 EWS 入口
/// （收取/回写/连接测试）共用同一装配；代理密码仍取当前全局配置。
pub fn ews_prepare(a: &Account) -> Result<crate::ews::EwsClient> {
    let url = ews_endpoint(a)?.to_string();
    let (proxy, _) = crate::proxy::current()?;
    Ok(crate::ews::EwsClient {
        url,
        user: a.username.clone(),
        password: auth::credentials(a)?.password,
        proxy,
    })
}
/// 发信失败分类沿用 SMTP 语义（send_with 的 (&'static str, String) 约定）：
/// 服务器明确裁决（认证失败 / SOAP Fault / 异常 HTTP 状态）＝结果已知 → failed；
/// 传输类错误可能发生在 POST 已送达之后 → 结果不明 uncertain。两个传输错误前缀
/// 都属此类：「EWS 请求失败：…」（req.send() 失败）与「EWS 响应读取失败：…」
/// （响应体读取失败，发生在 POST 已送达、响应头已返回之后）。
/// 两类都绝不自动重发：outbox 记录保留，重发必须经人工确认（outbox_draft）。
fn ews_send_failure(e: String) -> (&'static str, String) {
    if e.starts_with("EWS 请求失败") || e.starts_with("EWS 响应读取失败") {
        ("uncertain", e)
    } else {
        ("failed", e)
    }
}
/// 可注入传输的发送核心：MIME 原件逐字节 base64 进 CreateItem，不做任何改写。
/// 200 响应仍可能携带 ResponseClass=Error 的故障，沿用 ews_fault_check 复核；
/// 无故障不等于成功——还必须有正面凭据（CreateItemResponseMessage 的
/// ResponseClass="Success" 或 ResponseCode NoError）。200 的登录页 / 代理 HTML
/// 两者皆无：POST 可能已送达，按结果不明 uncertain 处理，绝不标记已发送。
pub(crate) fn ews_deliver_with_transport(
    client: &crate::ews::EwsClient,
    raw: &[u8],
    t: &crate::ews::Transport,
) -> std::result::Result<(), (&'static str, String)> {
    let b64 = base64::engine::general_purpose::STANDARD.encode(raw);
    let body = crate::ews::call_with(
        t,
        &client.url,
        &client.user,
        &client.password,
        &crate::ews::create_item_soap(&b64),
    )
    .map_err(ews_send_failure)?;
    ews_fault_check(&body).map_err(ews_send_failure)?;
    if !crate::ews::create_item_succeeded(&body) {
        return Err((
            "uncertain",
            "EWS CreateItem 响应缺少成功凭据（ResponseClass=Success），无法确认服务器已发送，可能遇到登录页或代理拦截".into(),
        ));
    }
    Ok(())
}
fn ews_deliver_raw(
    client: &crate::ews::EwsClient,
    raw: &[u8],
) -> std::result::Result<(), (&'static str, String)> {
    // 使用准备期的代理快照；传输构建失败（代理密码/客户端初始化）发生在
    // POST 之前＝确定未发送，落 failed。
    let t = ews_transport_with_proxy(client.proxy.as_ref()).map_err(|e| ("failed", e))?;
    ews_deliver_with_transport(client, raw, &t)
}
fn ews_deliver(
    client: crate::ews::EwsClient,
    message: &Message,
) -> std::result::Result<(), (&'static str, String)> {
    ews_deliver_raw(&client, &message.formatted())
}
/// EWS + PGP 即时发送：保护路径与 schedule/queue_send 完全一致（build_prepared_raw，
/// 内部经 openpgp::protect_outgoing_mime 签名/加密），outbox 冻结保护后的原件。
/// 保护失败发生在任何 POST 之前＝确定未发送，沿用 ews_prepare 的既有 failed 语义
/// （直接报错、不留发送记录、草稿保留）；绝不回退明文投递。
/// 流程与 send_with 的 EWS 分支一致，仅投递字节改为保护原件（deliver 缝按 &[u8] 注入）。
pub(crate) fn ews_send_protected_with<T>(
    store: &Store,
    c: &Compose,
    prepare: impl FnOnce(&Account) -> Result<T>,
    deliver: impl FnOnce(T, &[u8]) -> std::result::Result<(), (&'static str, String)>,
) -> Result<String> {
    let db = store.db()?;
    let exists: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM outbox WHERE id=?1)",
            [&c.id],
            |r| r.get(0),
        )
        .map_err(err)?;
    if exists {
        return Err("这封邮件已有发送记录，请在发送记录中检查状态或准备重发".into());
    }
    let a = store.account(&c.account_id)?;
    if !a.enabled {
        return Err("此账号已暂停，请先启用".into());
    }
    let (_, raw) = build_prepared_raw(store, &a, c)?;
    let transport = prepare(&a)?;
    store.save_draft(c)?;
    db.execute(
        "INSERT INTO outbox(id,status,data,raw,updated_at,raw_hash) VALUES(?1,'sending',?2,?3,?4,?5)",
        rusqlite::params![
            c.id,
            serde_json::to_string(c).map_err(err)?,
            raw,
            chrono::Utc::now().to_rfc3339(),
            archive::digest(&raw)
        ],
    )
    .map_err(err)?;
    if let Err((status, error)) = deliver(transport, &raw) {
        db.execute(
            "UPDATE outbox SET status=?2,error=?3,updated_at=?4 WHERE id=?1",
            rusqlite::params![c.id, status, error, chrono::Utc::now().to_rfc3339()],
        )
        .map_err(err)?;
        return Err(format!(
            "发送未完成：{error}。草稿和发送记录已保留，请检查发送记录。"
        ));
    }
    store.confirm_smtp(&a, &c.id)?;
    // SendAndSaveCopy：服务器已保存已发送副本，不做本地 Sent ingest（同 send_with EWS 分支）。
    db.execute("DELETE FROM drafts WHERE id=?1", [&c.id])
        .map_err(err)?;
    Ok(ews_submitted_text(store))
}
/// 发送成功文案走 i18n 目录（notification.send.ewsSubmitted），按界面语言解析。
fn ews_submitted_text(store: &Store) -> String {
    let language = store
        .interface_language()
        .unwrap_or_else(|_| crate::interface_language::default_language().into());
    crate::interface_language::text(&language, "notification.send.ewsSubmitted").into()
}
/// 连接测试核心：FindFolder 走与收件相同的端点与认证；成功返回 Ok(())，
/// 前端 account-dialog 以 account.editor.ewsConnected 提示；失败文案已由 call_with 映射。
/// HTTP 200 且无 SOAP 故障仍不够：200 的登录页 / 代理拦截 HTML 同样满足两者，
/// 必须解析出至少一个真实文件夹才算验证通过。
pub(crate) fn ews_test_with_transport(
    a: &Account,
    password: &str,
    t: &crate::ews::Transport,
) -> Result<()> {
    let url = ews_endpoint(a)?;
    let body = crate::ews::call_with(
        t,
        url,
        &a.username,
        password,
        &crate::ews::find_folder_soap(),
    )?;
    ews_fault_check(&body)?;
    let rows = crate::ews::parse_folders(&body)?;
    if rows.is_empty() {
        return Err(
            "EWS 端点未返回有效的文件夹列表，可能遇到登录页或代理拦截，请检查 URL 与网络".into(),
        );
    }
    Ok(())
}

/// EWS URL 自动发现（Outlook 风格 Autodiscover 协议）核心：
/// https://autodiscover.{邮箱域名}/autodiscover/autodiscover.xml，NTLM 认证与
/// 其余 EWS 入口一致；RedirectUrl 仅跟随一跳（https only），防止重定向循环。
pub(crate) fn ews_autodiscover_with_transport(
    email: &str,
    user: &str,
    password: &str,
    t: &crate::ews::Transport,
) -> Result<String> {
    let email = email.trim();
    let Some((local, domain)) = email.rsplit_once('@') else {
        return Err("邮箱地址无效：自动发现需要完整邮箱地址".into());
    };
    if local.is_empty()
        || local.contains('@')
        || domain.is_empty()
        || domain
            .chars()
            .any(|c| c.is_whitespace() || c.is_control() || matches!(c, '/' | '\\'))
    {
        return Err("邮箱地址无效：无法推导自动发现域名".into());
    }
    let url = format!("https://autodiscover.{domain}/autodiscover/autodiscover.xml");
    let soap = crate::ews::autodiscover_request_soap(email);
    let connect_hint = |e: String| {
        if e.starts_with("EWS 请求失败") {
            format!("无法连接自动发现服务 autodiscover.{domain}：{e}；可手动填写 EWS URL")
        } else {
            e
        }
    };
    let body = crate::ews::call_with(t, &url, user, password, &soap).map_err(connect_hint)?;
    let result = crate::ews::parse_autodiscover(&body)?;
    if let Some(ews_url) = result.ews_url {
        return Ok(ews_url);
    }
    let Some(redirect) = result.redirect_url else {
        return Err("EWS 自动发现响应未包含 EwsUrl，请手动填写 EWS URL".into());
    };
    if !redirect.starts_with("https://")
        || redirect
            .chars()
            .any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!(
            "EWS 自动发现重定向地址不是有效的 https URL：{redirect}"
        ));
    }
    let body = crate::ews::call_with(t, &redirect, user, password, &soap).map_err(connect_hint)?;
    let result = crate::ews::parse_autodiscover(&body)?;
    result
        .ews_url
        .ok_or_else(|| "EWS 自动发现重定向后仍未返回 EwsUrl，请手动填写 EWS URL".into())
}

/// 生产入口：传输装配与其余 EWS 入口一致（全局代理配置、不跟随 HTTP 重定向）。
pub fn ews_autodiscover(email: &str, user: &str, password: &str) -> Result<String> {
    let t = ews_transport()?;
    ews_autodiscover_with_transport(email, user, password, &t)
}

fn inline_images(html: &str) -> Result<(String, Vec<SinglePart>, usize)> {
    let doc = Html::parse_document(html);
    let selector = Selector::parse("img[src]").map_err(err)?;
    let mut output = html.to_owned();
    let mut images = Vec::new();
    let mut sources = std::collections::HashSet::new();
    let mut total = 0usize;
    for image in doc.select(&selector) {
        let source = image.value().attr("src").unwrap_or_default();
        let Some(data) = source.strip_prefix("data:") else {
            continue;
        };
        let Some((mime, encoded)) = data.split_once(";base64,") else {
            continue;
        };
        if !mime.starts_with("image/") || !sources.insert(source.to_owned()) {
            continue;
        }
        let content_type = ContentType::parse(mime).map_err(err)?;
        let bytes = base64::engine::general_purpose::STANDARD
            .decode(encoded)
            .map_err(err)?;
        total += bytes.len();
        if total > 50 * 1024 * 1024 {
            return Err("开发版单封附件总大小上限为 50 MB".into());
        }
        let cid = format!("anser-{}@local", uuid::Uuid::new_v4());
        output = output.replace(source, &format!("cid:{cid}"));
        let encoded = Body::new_with_encoding(bytes, ContentTransferEncoding::Base64)
            .map_err(|_| "内嵌图片编码失败")?;
        images.push(Attachment::new_inline(cid).body(encoded, content_type));
    }
    Ok((output, images, total))
}

#[cfg(test)]
pub(crate) fn build_message(a: &Account, c: &Compose) -> Result<Message> {
    if c.forward_source.is_some() || c.forward_files.iter().any(|f| f.included) {
        return Err("原附件需要经草稿归属核对后准备".into());
    }
    build_message_parts(a, c, &[], None)
}
pub(crate) fn build_prepared_message(store: &Store, a: &Account, c: &Compose) -> Result<Message> {
    let files = store.forward_payloads(c)?;
    let extra_key = if c.pgp_attach_public_key {
        crate::openpgp::sender_public_key_attachment(store, a)?
    } else {
        None
    };
    build_message_parts(a, c, &files, extra_key)
}
fn build_prepared_raw(
    store: &Store,
    a: &Account,
    c: &Compose,
) -> Result<(lettre::address::Envelope, Vec<u8>)> {
    let message = build_prepared_message(store, a, c)?;
    let envelope = message.envelope().clone();
    let formatted = message.formatted();
    if !c.pgp_sign && !c.pgp_encrypt {
        return Ok((envelope, formatted));
    }
    let recipients: Vec<String> = [&c.to, &c.cc, &c.bcc]
        .into_iter()
        .map(|v| archive::addresses(&v.replace(['，', '；'], ",")))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .map(|addr| addr.email)
        .collect();
    let protected = crate::openpgp::protect_outgoing_mime(
        store,
        a,
        &formatted,
        &recipients,
        c.pgp_sign,
        c.pgp_encrypt,
    )?;
    Ok((envelope, protected))
}
fn build_message_parts(
    a: &Account,
    c: &Compose,
    files: &[crate::compose_files::AttachmentBytes],
    extra_pgp_key: Option<(String, Vec<u8>)>,
) -> Result<Message> {
    let mut builder = Message::builder();
    if a.protocol == "ews" {
        // EWS CreateItem 只消费 MIME，没有 SMTP 信封：Bcc 必须保留在提交的
        // 原件头里，由 Exchange 按头部分类投递收件人并在投递时去除 Bcc。
        // SMTP 路径仍走信封携带 Bcc，头部绝不泄露（既有防回归约束不变）。
        builder = builder.keep_bcc();
    }
    let mut builder = builder
        .from(a.email.parse().map_err(err)?)
        .message_id(Some(format!(
            "<{}@{}>",
            archive::digest(format!("{}\0{}", a.id, c.id).as_bytes()),
            a.email.rsplit('@').next().unwrap_or("anser.local")
        )))
        .subject(&c.subject);
    if !c.in_reply_to.is_empty() {
        if archive::message_ids(&c.in_reply_to) != vec![c.in_reply_to.clone()] {
            return Err("回复邮件标识无效".into());
        }
        builder = builder.in_reply_to(c.in_reply_to.clone());
        let mut references = c.references.clone();
        if !references.contains(&c.in_reply_to) {
            references.push(c.in_reply_to.clone());
        }
        if references.len() > 100
            || references
                .iter()
                .any(|id| archive::message_ids(id) != vec![id.clone()])
        {
            return Err("邮件对话引用无效".into());
        }
        builder = builder.references(references.join(" "));
    } else if !c.references.is_empty() {
        return Err("邮件引用缺少回复目标".into());
    }
    let to = archive::addresses(&c.to.replace(['，', '；'], ","))?;
    if to.is_empty() {
        return Err("请填写收件人".into());
    }
    for v in to {
        builder = builder.to(lettre::message::Mailbox::new(
            if v.name.is_empty() {
                None
            } else {
                Some(v.name)
            },
            v.email.parse().map_err(err)?,
        ));
    }
    for v in archive::addresses(&c.cc.replace(['，', '；'], ","))? {
        builder = builder.cc(lettre::message::Mailbox::new(
            if v.name.is_empty() {
                None
            } else {
                Some(v.name)
            },
            v.email.parse().map_err(err)?,
        ));
    }
    for v in archive::addresses(&c.bcc.replace(['，', '；'], ","))? {
        builder = builder.bcc(lettre::message::Mailbox::new(
            if v.name.is_empty() {
                None
            } else {
                Some(v.name)
            },
            v.email.parse().map_err(err)?,
        ));
    }
    let body = c.delivery_body.as_deref().unwrap_or(&c.body);
    let html = c.delivery_html.as_deref().unwrap_or(&c.html);
    let (html, inline, mut total) = inline_images(html)?;
    let mut parts = if html.trim().is_empty() {
        MultiPart::mixed().singlepart(SinglePart::plain(body.to_owned()))
    } else if !inline.is_empty() {
        let mut related = MultiPart::related().singlepart(
            SinglePart::builder()
                .header(ContentType::TEXT_HTML)
                .body(html),
        );
        for image in inline {
            related = related.singlepart(image);
        }
        MultiPart::mixed().multipart(
            MultiPart::alternative()
                .singlepart(SinglePart::plain(body.to_owned()))
                .multipart(related),
        )
    } else {
        MultiPart::mixed().multipart(MultiPart::alternative_plain_html(body.to_owned(), html))
    };
    for path in &c.attachments {
        let p = std::path::Path::new(path);
        let bytes = std::fs::read(p).map_err(err)?;
        total += bytes.len();
        if total > 50 * 1024 * 1024 {
            return Err("开发版单封附件总大小上限为 50 MB".into());
        }
        parts = parts.singlepart(
            Attachment::new(
                p.file_name()
                    .ok_or("附件路径无效")?
                    .to_string_lossy()
                    .into(),
            )
            .body(
                Body::new_with_encoding(bytes, ContentTransferEncoding::Base64)
                    .map_err(|_| "附件编码失败")?,
                ContentType::parse("application/octet-stream").map_err(err)?,
            ),
        );
    }
    for file in files {
        total += file.bytes.len();
        if total > 50 * 1024 * 1024 {
            return Err("开发版单封附件总大小上限为50 MB".into());
        }
        parts = parts.singlepart(
            Attachment::new(file.name.clone()).body(
                Body::new_with_encoding(file.bytes.clone(), ContentTransferEncoding::Base64)
                    .map_err(|_| "附件编码失败")?,
                ContentType::parse(&file.mime).map_err(err)?,
            ),
        );
    }
    if let Some((key_name, key_bytes)) = extra_pgp_key {
        parts = parts.singlepart(
            Attachment::new(key_name).body(
                Body::new_with_encoding(key_bytes, ContentTransferEncoding::SevenBit)
                    .map_err(|_| "公钥附件编码失败")?,
                ContentType::parse("application/pgp-keys").map_err(err)?,
            ),
        );
    }
    builder.multipart(parts).map_err(err)
}
pub fn send(store: &Store, c: &Compose) -> Result<String> {
    let a = store.account(&c.account_id)?;
    // PGP 直连 SMTP 捷径不适用于 EWS：EWS 永远走 CreateItem 发送路径。
    if (c.pgp_sign || c.pgp_encrypt) && a.protocol != "ews" {
        let db = store.db()?;
        let exists: bool = db
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM outbox WHERE id=?1)",
                [&c.id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if exists {
            return Err("这封邮件已有发送记录，请在发送记录中检查状态或准备重发".into());
        }
        if !a.enabled {
            return Err("此账号已暂停，请先启用".into());
        }
        let (envelope, raw) = build_prepared_raw(store, &a, c)?;
        let transport = smtp(&a, &auth::credentials(&a)?)?;
        store.save_draft(c)?;
        db.execute(
            "INSERT INTO outbox(id,status,data,raw,updated_at,raw_hash) VALUES(?1,'sending',?2,?3,?4,?5)",
            rusqlite::params![
                c.id,
                serde_json::to_string(c).map_err(err)?,
                raw,
                chrono::Utc::now().to_rfc3339(),
                archive::digest(&raw)
            ],
        )
        .map_err(err)?;
        if let Err(error) = transport.send_raw(&envelope, &raw) {
            let status = if error.is_permanent() || error.is_transient() {
                "failed"
            } else {
                "uncertain"
            };
            db.execute(
                "UPDATE outbox SET status=?2,error=?3,updated_at=?4 WHERE id=?1",
                rusqlite::params![
                    c.id,
                    status,
                    error.to_string(),
                    chrono::Utc::now().to_rfc3339()
                ],
            )
            .map_err(err)?;
            return Err(format!(
                "发送未完成：{error}。草稿和发送记录已保留，请检查发送记录。"
            ));
        }
        store.confirm_smtp(&a, &c.id)?;
        let mut sent_account = a.clone();
        sent_account.save_locally = true;
        let saved = store.ingest(&sent_account, "Sent", &c.id, &raw, true);
        db.execute("DELETE FROM drafts WHERE id=?1", [&c.id])
            .map_err(err)?;
        return match saved {
            Ok(_) => Ok("邮件已提交 SMTP，本地已发送副本已保存".into()),
            Err(e) => Ok(format!(
                "邮件已提交 SMTP，但本地归档失败：{e}。原始邮件仍保存在发件记录中，请勿重复发送。"
            )),
        };
    }
    if a.protocol == "ews" {
        if c.pgp_sign || c.pgp_encrypt {
            // PGP 保护与定时/队列路径一致（build_prepared_raw）；保护失败绝不发明文。
            return ews_send_protected_with(store, c, ews_prepare, |client, raw| {
                ews_deliver_raw(&client, raw)
            });
        }
        return send_with(store, c, ews_prepare, ews_deliver);
    }
    send_with(
        store,
        c,
        |account| smtp(account, &auth::credentials(account)?),
        |transport, message| {
            transport.send(message).map(|_| ()).map_err(|error| {
                let status = if error.is_permanent() || error.is_transient() {
                    "failed"
                } else {
                    "uncertain"
                };
                (status, error.to_string())
            })
        },
    )
}
// Injectable transport allows tests to verify submission and duplicate protection
// without sending a message to an actual mailbox.
pub(crate) fn send_with<T>(
    store: &Store,
    c: &Compose,
    prepare: impl FnOnce(&Account) -> Result<T>,
    deliver: impl FnOnce(T, &Message) -> std::result::Result<(), (&'static str, String)>,
) -> Result<String> {
    let db = store.db()?;
    let exists: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM outbox WHERE id=?1)",
            [&c.id],
            |r| r.get(0),
        )
        .map_err(err)?;
    if exists {
        return Err("这封邮件已有发送记录，请在发送记录中检查状态或准备重发".into());
    }
    let a = store.account(&c.account_id)?;
    if !a.enabled {
        return Err("此账号已暂停，请先启用".into());
    }
    let message = build_prepared_message(store, &a, c)?;
    let transport = prepare(&a)?;
    let raw = message.formatted();
    store.save_draft(c)?;
    db.execute(
        "INSERT INTO outbox(id,status,data,raw,updated_at,raw_hash) VALUES(?1,'sending',?2,?3,?4,?5)",
        rusqlite::params![
            c.id,
            serde_json::to_string(c).map_err(err)?,
            raw,
            chrono::Utc::now().to_rfc3339(),
            archive::digest(&raw)
        ],
    )
    .map_err(err)?;
    if let Err((status, error)) = deliver(transport, &message) {
        db.execute(
            "UPDATE outbox SET status=?2,error=?3,updated_at=?4 WHERE id=?1",
            rusqlite::params![c.id, status, error, chrono::Utc::now().to_rfc3339()],
        )
        .map_err(err)?;
        return Err(format!(
            "发送未完成：{error}。草稿和发送记录已保留，请检查发送记录。"
        ));
    }
    store.confirm_smtp(&a, &c.id)?;
    if a.protocol == "ews" {
        // SendAndSaveCopy：服务器已发送并保存已发送副本。
        // confirm_smtp 对非 IMAP 账号只标记 sent、不安排 sent_uploads；
        // 这里跳过本地 Sent ingest，绝不伪造本地副本。
        db.execute("DELETE FROM drafts WHERE id=?1", [&c.id])
            .map_err(err)?;
        return Ok(ews_submitted_text(store));
    }
    let mut sent_account = a.clone();
    sent_account.save_locally = true;
    let saved = store.ingest(&sent_account, "Sent", &c.id, &raw, true);
    db.execute("DELETE FROM drafts WHERE id=?1", [&c.id])
        .map_err(err)?;
    match saved {
        Ok(_) => Ok("邮件已提交 SMTP，本地已发送副本已保存".into()),
        Err(e) => Ok(format!(
            "邮件已提交 SMTP，但本地归档失败：{e}。原始邮件仍保存在发件记录中，请勿重复发送。"
        )),
    }
}

pub fn schedule(store: &Store, c: &Compose, at: &str) -> Result<()> {
    let a = store.account(&c.account_id)?;
    let (_, raw) = build_prepared_raw(store, &a, c)?;
    store.schedule_mail(c, &raw, at, chrono::Utc::now())
}
pub fn queue_send(store: &Store, c: &Compose) -> Result<String> {
    let a = store.account(&c.account_id)?;
    let (_, raw) = build_prepared_raw(store, &a, c)?;
    store.queue_send(c, &raw, chrono::Utc::now())
}

// MIME and attachments are frozen at scheduling time, independent of source files.
pub(crate) fn deliver_scheduled(
    store: &Store,
    scheduled: crate::scheduling::ScheduledMail,
    deliver: impl FnOnce(
        &lettre::address::Envelope,
        &[u8],
    ) -> std::result::Result<(), (&'static str, String)>,
) -> Result<String> {
    let c = &scheduled.draft;
    let a = store.account(&c.account_id)?;
    let recipients = [&c.to, &c.cc, &c.bcc]
        .into_iter()
        .map(|v| archive::addresses(&v.replace(['，', '；'], ",")))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .map(|v| v.email.parse::<lettre::Address>().map_err(err))
        .collect::<Result<Vec<_>>>()?;
    let envelope = lettre::address::Envelope::new(Some(a.email.parse().map_err(err)?), recipients)
        .map_err(err)?;
    if let Err((status, error)) = deliver(&envelope, &scheduled.raw) {
        store.finish_send(&c.id, status, &error)?;
        return Err(error);
    }
    store.confirm_smtp(&a, &c.id)?;
    if a.protocol == "ews" {
        // 与即时发送同一语义：服务器保存已发送副本，不做本地 Sent ingest。
        return Ok(ews_submitted_text(store));
    }
    let mut sent_account = a.clone();
    sent_account.save_locally = true;
    match store.ingest(&sent_account, "Sent", &c.id, &scheduled.raw, true) {
        Ok(_) => Ok("定时邮件已提交 SMTP，本地副本已保存".into()),
        Err(e) => Ok(format!(
            "SMTP 已确认，但本地归档失败：{e}，可从发送记录恢复副本"
        )),
    }
}
pub fn send_scheduled(
    store: &Store,
    scheduled: crate::scheduling::ScheduledMail,
) -> Result<String> {
    let id = scheduled.draft.id.clone();
    let is_ews = store
        .account(&scheduled.draft.account_id)
        .map(|a| a.protocol == "ews")
        .unwrap_or(false);
    if is_ews {
        // 与即时发送同一分支：准备失败发生在任何 POST 之前，落 failed。
        let client = (|| {
            let a = store.account(&scheduled.draft.account_id)?;
            if !a.enabled {
                return Err("此账号已暂停".into());
            }
            ews_prepare(&a)
        })();
        let client = match client {
            Ok(c) => c,
            Err(e) => {
                store.finish_send(&id, "failed", &e)?;
                return Err(e);
            }
        };
        return deliver_scheduled(store, scheduled, |_envelope, raw| {
            ews_deliver_raw(&client, raw)
        });
    }
    let transport = (|| {
        let a = store.account(&scheduled.draft.account_id)?;
        if !a.enabled {
            return Err("此账号已暂停".into());
        }
        smtp(&a, &auth::credentials(&a)?)
    })();
    let transport = match transport {
        Ok(t) => t,
        Err(e) => {
            store.finish_send(&id, "failed", &e)?;
            return Err(e);
        }
    };
    deliver_scheduled(store, scheduled, |envelope, raw| {
        transport.send_raw(envelope, raw).map(|_| ()).map_err(|e| {
            let status = if e.is_permanent() || e.is_transient() {
                "failed"
            } else {
                "uncertain"
            };
            (status, e.to_string())
        })
    })
}
// ---- 邮件列表退订（RFC 2369 / RFC 8058） ----

/// 可注入传输：(url, content_type, body) → HTTP 状态码。
/// 签名上没有 auth 参数：退订请求结构上就不携带凭据。
pub type UnsubscribeTransport = dyn Fn(&str, &str, &str) -> std::result::Result<u16, String>;

/// 一键退订 POST 固定正文；manual https 与 mailto-only 分支零请求。
pub fn unsubscribe_with(
    t: &UnsubscribeTransport,
    info: &crate::unsubscribe::UnsubscribeInfo,
) -> Result<crate::unsubscribe::UnsubscribeOutcome> {
    use crate::unsubscribe::UnsubscribeOutcome;
    if let (true, Some(url)) = (info.one_click, info.https_url.as_deref()) {
        let status = t(
            url,
            "application/x-www-form-urlencoded",
            "List-Unsubscribe=One-Click",
        )?;
        if (200..300).contains(&status) {
            return Ok(UnsubscribeOutcome {
                status: "unsubscribed".into(),
                https_url: Some(url.to_string()),
                mailto: None,
            });
        }
        return Err(format!("Unsubscribe server returned HTTP {status}"));
    }
    if let Some(url) = info.https_url.as_deref() {
        return Ok(UnsubscribeOutcome {
            status: "manual".into(),
            https_url: Some(url.to_string()),
            mailto: None,
        });
    }
    if let Some(mailto) = info.mailto.as_deref() {
        return Ok(UnsubscribeOutcome {
            status: "mailto-only".into(),
            https_url: None,
            mailto: Some(mailto.to_string()),
        });
    }
    Err("Message has no List-Unsubscribe headers".into())
}

/// 生产客户端：系统 TLS 信任、不跟随重定向、60 秒超时；
/// 代理复用全局配置（密码为调用方传入的已解密值）。不开 cookie store。
pub fn unsubscribe_http_client(
    proxy: Option<&crate::models::ProxyConfig>,
    proxy_password: &str,
) -> Result<reqwest::blocking::Client> {
    let mut builder = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(60));
    if let Some(config) = proxy {
        builder = builder.proxy(crate::proxy::http_proxy(config, proxy_password)?);
    }
    builder
        .build()
        .map_err(|e| format!("Unsubscribe HTTP client init failed: {e}"))
}

/// 生产传输：POST 固定正文，无认证头、无 Cookie。
/// reqwest 错误 Display 可能内嵌完整 URL（含令牌），只回错误类别。
pub fn unsubscribe_http_transport(
    client: reqwest::blocking::Client,
) -> impl Fn(&str, &str, &str) -> std::result::Result<u16, String> {
    move |url, content_type, body| {
        let resp = client
            .post(url)
            .header("Content-Type", content_type)
            .body(body.to_owned())
            .send()
            .map_err(|e| {
                let kind = if e.is_timeout() {
                    "timeout"
                } else if e.is_connect() {
                    "connection failed"
                } else if e.is_decode() {
                    "invalid response"
                } else {
                    "request failed"
                };
                format!("Unsubscribe network error: {kind}")
            })?;
        Ok(resp.status().as_u16())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Cursor, Read};
    use std::sync::{Arc, Mutex};

    // ---- 退订：合成注入传输，绝不触碰真实服务器 ----

    fn unsub_info(
        https: Option<&str>,
        mailto: Option<&str>,
        one_click: bool,
    ) -> crate::unsubscribe::UnsubscribeInfo {
        crate::unsubscribe::UnsubscribeInfo {
            https_url: https.map(str::to_owned),
            mailto: mailto.map(str::to_owned),
            one_click,
        }
    }

    #[test]
    fn unsubscribe_one_click_posts_exact_body_and_content_type_once() {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let recorder = seen.clone();
        let t = move |url: &str, content_type: &str, body: &str| {
            recorder.borrow_mut().push((
                url.to_string(),
                content_type.to_string(),
                body.to_string(),
            ));
            Ok(200u16)
        };
        let out = unsubscribe_with(
            &t,
            &unsub_info(Some("https://list.example.com/unsub?t=token"), None, true),
        )
        .unwrap();
        assert_eq!(out.status, "unsubscribed");
        assert_eq!(
            out.https_url.as_deref(),
            Some("https://list.example.com/unsub?t=token")
        );
        assert_eq!(
            *seen.borrow(),
            vec![(
                "https://list.example.com/unsub?t=token".to_string(),
                "application/x-www-form-urlencoded".to_string(),
                "List-Unsubscribe=One-Click".to_string(),
            )]
        );
    }

    #[test]
    fn unsubscribe_one_click_accepts_any_2xx() {
        let t = |_: &str, _: &str, _: &str| Ok(204u16);
        let out = unsubscribe_with(
            &t,
            &unsub_info(Some("https://list.example.com/u"), None, true),
        )
        .unwrap();
        assert_eq!(out.status, "unsubscribed");
    }

    #[test]
    fn unsubscribe_one_click_non_2xx_is_err_with_status() {
        for status in [500u16, 404, 302] {
            let t = move |_: &str, _: &str, _: &str| Ok(status);
            let err = unsubscribe_with(
                &t,
                &unsub_info(Some("https://list.example.com/u"), None, true),
            )
            .unwrap_err();
            assert!(err.contains(&status.to_string()), "err={err}");
        }
    }

    #[test]
    fn unsubscribe_one_click_transport_error_propagates() {
        let t = |_: &str, _: &str, _: &str| Err("synthetic transport failure".to_string());
        let err = unsubscribe_with(
            &t,
            &unsub_info(Some("https://list.example.com/u"), None, true),
        )
        .unwrap_err();
        assert!(err.contains("synthetic transport failure"));
    }

    #[test]
    fn unsubscribe_manual_https_makes_zero_requests() {
        let t = |_: &str, _: &str, _: &str| -> std::result::Result<u16, String> {
            panic!("manual 退订不得发起任何请求")
        };
        let out = unsubscribe_with(
            &t,
            &unsub_info(Some("https://list.example.com/manual"), None, false),
        )
        .unwrap();
        assert_eq!(out.status, "manual");
        assert_eq!(
            out.https_url.as_deref(),
            Some("https://list.example.com/manual")
        );
    }

    #[test]
    fn unsubscribe_mailto_only_makes_zero_requests_and_never_sends() {
        let t = |_: &str, _: &str, _: &str| -> std::result::Result<u16, String> {
            panic!("mailto-only 退订不得发起任何请求")
        };
        let out =
            unsubscribe_with(&t, &unsub_info(None, Some("leave@list.example.com"), false)).unwrap();
        assert_eq!(out.status, "mailto-only");
        assert_eq!(out.mailto.as_deref(), Some("leave@list.example.com"));
        assert_eq!(out.https_url, None);
    }

    #[test]
    fn unsubscribe_without_headers_is_err() {
        let t = |_: &str, _: &str, _: &str| -> std::result::Result<u16, String> {
            panic!("无退订头不得发起任何请求")
        };
        assert!(unsubscribe_with(&t, &unsub_info(None, None, false)).is_err());
    }

    // ---- EWS：假 NTLM 传输 + 合成 SOAP 响应（凭据均为假值 u/p） ----
    const EWS_FOLDERS: &[u8] = include_bytes!("../tests/fixtures/ews_folders.xml");
    const EWS_FAULT: &[u8] = include_bytes!("../tests/fixtures/ews_fault.xml");

    /// 每次 call_with 恰好两腿：奇数腿回 NTLM 挑战，偶数腿按 soap 内容分发。
    /// seen 记录最终腿的 soap 正文，供断言 SyncState/FolderId/ChangeKey。
    fn ews_fake_transport(
        respond: impl Fn(&str) -> std::result::Result<(u16, Vec<u8>), String> + 'static,
        seen: std::rc::Rc<std::cell::RefCell<Vec<String>>>,
    ) -> impl Fn(
        &str,
        &str,
        Option<&str>,
    ) -> std::result::Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
        let leg = std::rc::Rc::new(std::cell::Cell::new(0u32));
        move |_url, soap, auth| {
            leg.set(leg.get() + 1);
            if leg.get() % 2 == 1 {
                assert!(auth.unwrap().starts_with("NTLM "));
                return Ok((
                    401,
                    vec![(
                        "WWW-Authenticate".into(),
                        format!(
                            "NTLM {}",
                            base64::engine::general_purpose::STANDARD
                                .encode(crate::ews::scripted_type2_bytes())
                        ),
                    )],
                    Vec::new(),
                ));
            }
            seen.borrow_mut().push(soap.to_string());
            let (status, body) = respond(soap)?;
            Ok((status, vec![], body))
        }
    }
    fn ews_envelope(body: &str) -> String {
        format!(
            r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body>{body}</s:Body></s:Envelope>"#
        )
    }
    fn ews_item_xml(item_id: &str, change_key: &str, raw: &[u8]) -> String {
        ews_item_xml_with_read(item_id, change_key, raw, None)
    }
    fn ews_item_xml_with_read(
        item_id: &str,
        change_key: &str,
        raw: &[u8],
        is_read: Option<bool>,
    ) -> String {
        let read_element = is_read
            .map(|read| format!("<t:IsRead>{read}</t:IsRead>"))
            .unwrap_or_default();
        ews_envelope(&format!(
            r#"<m:GetItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages" xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types"><m:ResponseMessages><m:GetItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="{item_id}" ChangeKey="{change_key}"/><t:MimeContent>{}</t:MimeContent>{read_element}</t:Message></m:Items></m:GetItemResponseMessage></m:ResponseMessages></m:GetItemResponse>"#,
            base64::engine::general_purpose::STANDARD.encode(raw)
        ))
    }
    /// 合成 FindFolder 响应：(id, parent, display) 列表，供同名目录测试使用。
    fn ews_find_folder_xml(entries: &[(&str, &str, &str)]) -> String {
        let folders: String = entries
            .iter()
            .map(|(id, parent, display)| {
                format!(
                    r#"<t:Folder><t:FolderId Id="{id}"/><t:ParentFolderId Id="{parent}"/><t:DisplayName>{display}</t:DisplayName><t:FolderClass>IPF.Note</t:FolderClass></t:Folder>"#
                )
            })
            .collect();
        ews_envelope(&format!(
            r#"<m:FindFolderResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages" xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types"><m:ResponseMessages><m:FindFolderResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:RootFolder TotalItemsInView="{}" IncludesLastItemInRange="true"><t:Folders>{folders}</t:Folders></m:RootFolder></m:FindFolderResponseMessage></m:ResponseMessages></m:FindFolderResponse>"#,
            entries.len()
        ))
    }
    fn ews_sync_page_xml(changes: &str, state: &str, more: bool) -> String {
        ews_envelope(&format!(
            r#"<m:SyncFolderItemsResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages" xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types"><m:ResponseMessages><m:SyncFolderItemsResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:SyncState>{state}</m:SyncState><m:MoreChangesAvailable>{more}</m:MoreChangesAvailable><m:Changes>{changes}</m:Changes></m:SyncFolderItemsResponseMessage></m:ResponseMessages></m:SyncFolderItemsResponse>"#
        ))
    }
    fn ews_update_xml(item_id: &str, change_key: &str) -> String {
        ews_envelope(&format!(
            r#"<m:UpdateItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages" xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types"><m:ResponseMessages><m:UpdateItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="{item_id}" ChangeKey="{change_key}"/></t:Message></m:Items></m:UpdateItemResponseMessage></m:ResponseMessages></m:UpdateItemResponse>"#
        ))
    }
    fn ews_fault_xml(code: &str, msg: &str) -> String {
        ews_envelope(&format!(
            r#"<s:Fault><faultcode>a:{code}</faultcode><faultstring>fault</faultstring><detail><m:ResponseCode xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages">{code}</m:ResponseCode><m:MessageText xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages">{msg}</m:MessageText></detail></s:Fault>"#
        ))
    }
    fn ews_flag_seed() -> (
        tempfile::TempDir,
        Store,
        Account,
        crate::operations::Operation,
    ) {
        let temp = tempfile::tempdir().unwrap();
        let s = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        s.save_account(&a).unwrap();
        s.ingest(&a, "INBOX", "ews:ITEM_A", &crate::tests::raw(), false)
            .unwrap();
        let mail_id = s
            .source_mail_id(&a.id, "INBOX", "ews:ITEM_A")
            .unwrap()
            .unwrap();
        s.ews_upsert_item(&a.id, "INBOX", "ITEM_A", "CK1", &mail_id)
            .unwrap();
        s.change_mail(&mail_id, "read", "true").unwrap();
        let op = s.due_operations(&a.id).unwrap().remove(0);
        assert!(s.claim_operation(&op).unwrap());
        (temp, s, a, op)
    }
    #[test]
    fn ews_sync_ingests_and_advances_state() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        // 预置 ITEM_B：第二页 Delete 后来源应停用，但本地存档保留。
        let raw_b = String::from_utf8(crate::tests::raw())
            .unwrap()
            .replace("Project invoice", "Old message B");
        store
            .ingest(&a, "INBOX", "ews:ITEM_B", raw_b.as_bytes(), false)
            .unwrap();
        let mail_b = store
            .source_mail_id(&a.id, "INBOX", "ews:ITEM_B")
            .unwrap()
            .unwrap();
        store
            .ews_upsert_item(&a.id, "INBOX", "ITEM_B", "CKB", &mail_b)
            .unwrap();
        let item_xml = ews_item_xml("ITEM_A", "CK2", &crate::tests::raw());
        let page1 = ews_sync_page_xml(
            r#"<t:Create><t:ItemId Id="ITEM_A" ChangeKey="ck1"/></t:Create>"#,
            "S1",
            true,
        );
        let page2 = ews_sync_page_xml(
            r#"<t:Update><t:ItemId Id="ITEM_A" ChangeKey="CK2"/></t:Update><t:Delete><t:ItemId Id="ITEM_B"/></t:Delete>"#,
            "S2",
            false,
        );
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, EWS_FOLDERS.to_vec()))
                } else if soap.contains("SyncFolderItems") {
                    let page = if soap.contains("<m:SyncState>") {
                        &page2
                    } else {
                        &page1
                    };
                    Ok((200, page.as_bytes().to_vec()))
                } else if soap.contains("GetItem") {
                    Ok((200, item_xml.as_bytes().to_vec()))
                } else {
                    panic!("未预期的 SOAP 请求")
                }
            },
            seen.clone(),
        );
        let n = sync_ews_with_transport(&store, &a, "p", "INBOX", &t, || {}).unwrap();
        assert_eq!(n, 1);
        assert!(store.has_source(&a.id, "INBOX", "ews:ITEM_A").unwrap());
        assert_eq!(store.ews_state(&a.id, "INBOX").unwrap().unwrap(), "S2");
        assert_eq!(
            store
                .ews_change_key(&a.id, "INBOX", "ITEM_A")
                .unwrap()
                .unwrap(),
            "CK2"
        );
        let active_b: i64 = store
            .db()
            .unwrap()
            .query_row(
                "SELECT active FROM sources WHERE account_id=?1 AND folder='INBOX' AND remote_id='ews:ITEM_B'",
                [&a.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(active_b, 0);
        assert!(store
            .ews_change_key(&a.id, "INBOX", "ITEM_B")
            .unwrap()
            .is_none());
        assert!(store.mail(&mail_b).is_ok());
        // 第一页用 FindFolder 解析出的收件箱 FolderId；第二页携带第一页的 SyncState。
        let bodies = seen.borrow();
        let syncs: Vec<_> = bodies
            .iter()
            .filter(|s| s.contains("SyncFolderItems"))
            .collect();
        assert_eq!(syncs.len(), 2);
        assert!(syncs[0].contains("AA-folder-1"));
        assert!(!syncs[0].contains("SyncState"));
        assert!(syncs[1].contains("<m:SyncState>S1</m:SyncState>"));
    }
    #[test]
    fn ews_sync_parameterized_folder_resolves_display_name() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let page = ews_sync_page_xml("", "SENT1", false);
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, EWS_FOLDERS.to_vec()))
                } else {
                    Ok((200, page.as_bytes().to_vec()))
                }
            },
            seen.clone(),
        );
        let n = sync_ews_with_transport(&store, &a, "p", "Sent", &t, || {}).unwrap();
        assert_eq!(n, 0);
        assert_eq!(store.ews_state(&a.id, "Sent").unwrap().unwrap(), "SENT1");
        assert!(seen.borrow().iter().any(|s| s.contains("AA-folder-2")));
    }
    #[test]
    fn ews_sync_rejects_userinfo_url_before_any_request() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let mut bad = a.clone();
        bad.ews_url = "https://user:dummy@mail.example.com/EWS/Exchange.asmx".into();
        let calls = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let count = calls.clone();
        let t = move |_: &str,
                      _: &str,
                      _: Option<&str>|
              -> std::result::Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
            count.set(count.get() + 1);
            panic!("userinfo URL 不得发起任何网络请求")
        };
        let err = sync_ews_with_transport(&store, &bad, "p", "INBOX", &t, || {}).unwrap_err();
        assert!(err.contains("account.editor.ewsUrlInvalid"), "err={err}");
        let err = ews_folders_with_transport(&store, &bad, "p", &t)
            .err()
            .unwrap();
        assert!(err.contains("account.editor.ewsUrlInvalid"), "err={err}");
        assert_eq!(calls.get(), 0);
    }
    #[test]
    fn ews_folder_descriptors_map_roles_and_cache() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let rows = crate::ews::parse_folders(EWS_FOLDERS).unwrap();
        let descriptors = ews_folder_descriptors(&rows);
        assert_eq!(descriptors[0].name, "INBOX");
        assert_eq!(descriptors[0].roles, vec![FolderRole::Inbox]);
        assert_eq!(descriptors[1].name, "Sent");
        assert_eq!(descriptors[1].roles, vec![FolderRole::Sent]);
        let custom = crate::ews::FolderRow {
            id: "AA-custom".into(),
            display: "项目资料".into(),
            class: "IPF.Note".into(),
            parent: "root".into(),
        };
        let custom_ds = ews_folder_descriptors(&[custom]);
        assert!(custom_ds[0].roles.is_empty());
        assert_eq!(custom_ds[0].name, "项目资料");
        let folders: Vec<_> = descriptors
            .iter()
            .map(|d| crate::remote::listed_folder(&a.id, d))
            .collect();
        store.save_remote_folders(&a.id, &folders).unwrap();
        let cached = store.remote_folders(Some(&a.id)).unwrap();
        let inbox = cached.iter().find(|f| f.name == "INBOX").unwrap();
        assert_eq!(inbox.display_name, "收件箱");
        let sent = cached.iter().find(|f| f.name == "Sent").unwrap();
        assert_eq!(sent.display_name, "已发送");
    }
    #[test]
    fn ews_sync_fault_records_folder_health() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, EWS_FOLDERS.to_vec()))
                } else {
                    Ok((500, EWS_FAULT.to_vec()))
                }
            },
            seen,
        );
        let err = sync_ews_with_transport(&store, &a, "p", "INBOX", &t, || {}).unwrap_err();
        assert!(err.contains("account.editor.ewsAuthFailed"), "err={err}");
        assert!(store
            .folder_isolated_reason(&a.id, "INBOX")
            .unwrap()
            .is_some());
        let logged: bool = store
            .db()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM logs WHERE message LIKE '%EWS 同步失败%')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(logged);
    }
    #[test]
    fn ews_read_writeback_updates_change_key() {
        let (_temp, s, a, op) = ews_flag_seed();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                assert!(soap.contains("UpdateItem"));
                assert!(soap.contains(r#"ChangeKey="CK1""#));
                assert!(soap.contains("<t:IsRead>true</t:IsRead>"));
                assert!(soap.contains(r#"ConflictResolution="AlwaysOverwrite""#));
                Ok((200, ews_update_xml("ITEM_A", "CK2").into_bytes()))
            },
            seen,
        );
        apply_ews_read_with_transport(&s, &a, "p", &op, &t)
            .ok()
            .unwrap();
        assert_eq!(
            s.ews_change_key(&a.id, "INBOX", "ITEM_A").unwrap().unwrap(),
            "CK2"
        );
        s.finish_operation(&op, Ok(())).unwrap();
        assert_eq!(s.server_operations().unwrap().completed, 1);
    }
    #[test]
    fn ews_read_writeback_conflict_refreshes_once() {
        let (_temp, s, a, op) = ews_flag_seed();
        let updates = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let count = updates.clone();
        let item_xml = ews_item_xml("ITEM_A", "CKFRESH", &crate::tests::raw());
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("GetItem") {
                    Ok((200, item_xml.as_bytes().to_vec()))
                } else {
                    count.set(count.get() + 1);
                    if count.get() == 1 {
                        Ok((
                            500,
                            ews_fault_xml(
                                "ErrorChangeKeyRequiredForAllUpdates",
                                "The change key is invalid.",
                            )
                            .into_bytes(),
                        ))
                    } else {
                        Ok((200, ews_update_xml("ITEM_A", "CK3").into_bytes()))
                    }
                }
            },
            seen.clone(),
        );
        apply_ews_read_with_transport(&s, &a, "p", &op, &t)
            .ok()
            .unwrap();
        assert_eq!(updates.get(), 2);
        let bodies = seen.borrow();
        assert_eq!(bodies.iter().filter(|b| b.contains("GetItem")).count(), 1);
        let second_update = bodies
            .iter()
            .filter(|b| b.contains("UpdateItem"))
            .nth(1)
            .unwrap();
        assert!(second_update.contains(r#"ChangeKey="CKFRESH""#));
        assert_eq!(
            s.ews_change_key(&a.id, "INBOX", "ITEM_A").unwrap().unwrap(),
            "CK3"
        );
    }
    #[test]
    fn ews_read_writeback_permanent_failure_blocks() {
        let (_temp, s, a, op) = ews_flag_seed();
        let updates = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let count = updates.clone();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |_| {
                count.set(count.get() + 1);
                Ok((500, EWS_FAULT.to_vec()))
            },
            seen,
        );
        let outcome = apply_ews_read_with_transport(&s, &a, "p", &op, &t);
        let failure = match outcome {
            Err(crate::operations::Failure::Blocked(e)) => e,
            _ => panic!("永久拒绝必须落入不可重试分类"),
        };
        assert!(failure.contains("account.editor.ewsAuthFailed"));
        assert_eq!(updates.get(), 1, "非冲突故障不得刷新重试");
        assert!(s.folder_isolated_reason(&a.id, "INBOX").unwrap().is_some());
        s.finish_operation(&op, Err(crate::operations::Failure::Blocked(failure)))
            .unwrap();
        let snapshot = s.server_operations().unwrap();
        assert_eq!(snapshot.blocked, 1);
        assert_eq!(snapshot.pending, 0);
        assert_eq!(
            crate::archive::read_raw(&s.root, &s.mail(&op.mail_id).unwrap().hash).unwrap(),
            crate::tests::raw()
        );
    }
    #[test]
    fn ews_writeback_rejects_non_read_action() {
        let (_temp, s, a, mut op) = ews_flag_seed();
        op.action = "star".into();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(|_| panic!("星标不得发起 EWS 请求"), seen);
        assert!(matches!(
            apply_ews_read_with_transport(&s, &a, "p", &op, &t),
            Err(crate::operations::Failure::Blocked(_))
        ));
    }
    #[test]
    fn ews_sync_transport_failure_keeps_folder_trusted() {
        let (_temp, s, a, op) = ews_flag_seed();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, EWS_FOLDERS.to_vec()))
                } else {
                    Err("EWS 请求失败：connection refused".into())
                }
            },
            seen,
        );
        let err = sync_ews_with_transport(&s, &a, "p", "INBOX", &t, || {}).unwrap_err();
        assert!(err.contains("EWS 请求失败"), "err={err}");
        // 传输类失败不判来源无效：folder_health 无记录，trusted_sources 仍含该来源。
        assert!(s.folder_isolated_reason(&a.id, "INBOX").unwrap().is_none());
        let trusted: i64 = s
            .db()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM trusted_sources WHERE account_id=?1 AND folder='INBOX' AND remote_id='ews:ITEM_A' AND active=1",
                [&a.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(trusted, 1);
        // 在途回写意图不被改成 isolated，恢复后仍可完成。
        let status: String = s
            .db()
            .unwrap()
            .query_row(
                "SELECT status FROM server_operations WHERE id=?1",
                [&op.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "running");
        let logged: bool = s
            .db()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM logs WHERE message LIKE '%EWS 同步失败%')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(logged);
    }
    #[test]
    fn ews_sync_server_busy_keeps_folder_trusted() {
        let (_temp, s, a, op) = ews_flag_seed();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, EWS_FOLDERS.to_vec()))
                } else {
                    Ok((
                        500,
                        ews_fault_xml("ErrorServerBusy", "The server is busy.").into_bytes(),
                    ))
                }
            },
            seen,
        );
        let err = sync_ews_with_transport(&s, &a, "p", "INBOX", &t, || {}).unwrap_err();
        assert!(err.contains("ErrorServerBusy"), "err={err}");
        // Exchange 限流是瞬时故障：与传输类同一原则，不隔离目录、不登记 folder_health。
        assert!(s.folder_isolated_reason(&a.id, "INBOX").unwrap().is_none());
        let trusted: i64 = s
            .db()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM trusted_sources WHERE account_id=?1 AND folder='INBOX' AND remote_id='ews:ITEM_A' AND active=1",
                [&a.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(trusted, 1);
        // 在途回写意图不被改成 isolated，退避后仍可完成。
        let status: String = s
            .db()
            .unwrap()
            .query_row(
                "SELECT status FROM server_operations WHERE id=?1",
                [&op.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(status, "running");
        let logged: bool = s
            .db()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM logs WHERE message LIKE '%EWS 同步失败%')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(logged);
    }
    #[test]
    fn ews_sync_item_not_found_tombstones_and_continues() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        // 预置 ITEM_GONE：GetItem 命中 ErrorItemNotFound 时应走删除墓碑路径。
        let raw_gone = String::from_utf8(crate::tests::raw())
            .unwrap()
            .replace("Project invoice", "Gone message");
        store
            .ingest(&a, "INBOX", "ews:ITEM_GONE", raw_gone.as_bytes(), false)
            .unwrap();
        let mail_gone = store
            .source_mail_id(&a.id, "INBOX", "ews:ITEM_GONE")
            .unwrap()
            .unwrap();
        store
            .ews_upsert_item(&a.id, "INBOX", "ITEM_GONE", "CKG", &mail_gone)
            .unwrap();
        let item_xml = ews_item_xml("ITEM_A", "CK1", &crate::tests::raw());
        // 同一页三条 Create：ITEM_GONE（有本地记录）、ITEM_A（正常）、
        // ITEM_MISSING（无本地记录，同样命中 ErrorItemNotFound，应跳过不报错）。
        let page = ews_sync_page_xml(
            r#"<t:Create><t:ItemId Id="ITEM_GONE" ChangeKey="CKG2"/></t:Create><t:Create><t:ItemId Id="ITEM_A" ChangeKey="CK1"/></t:Create><t:Create><t:ItemId Id="ITEM_MISSING" ChangeKey="CKM"/></t:Create>"#,
            "S1",
            false,
        );
        // ITEM_MISSING 用另一种真实形态：HTTP 200 + ResponseClass=Error。
        let not_found_200 = ews_envelope(
            r#"<m:GetItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages"><m:ResponseMessages><m:GetItemResponseMessage ResponseClass="Error"><m:ResponseCode>ErrorItemNotFound</m:ResponseCode><m:MessageText>The specified object was not found in the store.</m:MessageText></m:GetItemResponseMessage></m:ResponseMessages></m:GetItemResponse>"#,
        );
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, EWS_FOLDERS.to_vec()))
                } else if soap.contains("SyncFolderItems") {
                    Ok((200, page.as_bytes().to_vec()))
                } else if soap.contains("ITEM_GONE") {
                    Ok((
                        500,
                        ews_fault_xml(
                            "ErrorItemNotFound",
                            "The specified object was not found in the store.",
                        )
                        .into_bytes(),
                    ))
                } else if soap.contains("ITEM_MISSING") {
                    Ok((200, not_found_200.as_bytes().to_vec()))
                } else if soap.contains("GetItem") {
                    Ok((200, item_xml.as_bytes().to_vec()))
                } else {
                    panic!("未预期的 SOAP 请求")
                }
            },
            seen,
        );
        let n = sync_ews_with_transport(&store, &a, "p", "INBOX", &t, || {}).unwrap();
        assert_eq!(n, 1, "其余邮件必须正常入库");
        assert!(store.has_source(&a.id, "INBOX", "ews:ITEM_A").unwrap());
        assert_eq!(store.ews_state(&a.id, "INBOX").unwrap().unwrap(), "S1");
        // 单封邮件消失不是文件夹级拒绝：不隔离、不登记 folder_health。
        assert!(store
            .folder_isolated_reason(&a.id, "INBOX")
            .unwrap()
            .is_none());
        // ITEM_GONE 与 Delete 事件同一路径：来源停用、change_key 失效、存档保留。
        let active_gone: i64 = store
            .db()
            .unwrap()
            .query_row(
                "SELECT active FROM sources WHERE account_id=?1 AND folder='INBOX' AND remote_id='ews:ITEM_GONE'",
                [&a.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(active_gone, 0);
        assert!(store
            .ews_change_key(&a.id, "INBOX", "ITEM_GONE")
            .unwrap()
            .is_none());
        assert!(store.mail(&mail_gone).is_ok());
        // 无本地记录的消失邮件只是跳过，不产生来源。
        assert!(!store
            .has_source(&a.id, "INBOX", "ews:ITEM_MISSING")
            .unwrap());
        // 本页按成功完成：没有同步失败日志，SyncState 已推进不会重放。
        let logged: bool = store
            .db()
            .unwrap()
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM logs WHERE message LIKE '%EWS 同步失败%')",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!logged);
    }
    #[test]
    fn ews_read_writeback_refresh_item_not_found_blocks_only_operation() {
        let (_temp, s, a, op) = ews_flag_seed();
        let updates = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let count = updates.clone();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("GetItem") {
                    Ok((
                        500,
                        ews_fault_xml(
                            "ErrorItemNotFound",
                            "The specified object was not found in the store.",
                        )
                        .into_bytes(),
                    ))
                } else {
                    count.set(count.get() + 1);
                    Ok((
                        500,
                        ews_fault_xml(
                            "ErrorChangeKeyRequiredForAllUpdates",
                            "The change key is invalid.",
                        )
                        .into_bytes(),
                    ))
                }
            },
            seen,
        );
        let failure = match apply_ews_read_with_transport(&s, &a, "p", &op, &t) {
            Err(crate::operations::Failure::Blocked(e)) => e,
            Err(crate::operations::Failure::Retry(e)) => {
                panic!("已删除邮件不得落自动重试：{e}")
            }
            Ok(()) => panic!("已删除邮件不得判成功"),
        };
        assert!(failure.contains("已被服务器删除"), "err={failure}");
        assert_eq!(updates.get(), 1, "刷新命中已删除后不得再次 UpdateItem");
        // 只阻断这一条操作：不登记 folder_health、不隔离目录，来源保持可信。
        assert!(s.folder_isolated_reason(&a.id, "INBOX").unwrap().is_none());
        let trusted: i64 = s
            .db()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM trusted_sources WHERE account_id=?1 AND folder='INBOX' AND remote_id='ews:ITEM_A' AND active=1",
                [&a.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(trusted, 1);
        s.finish_operation(&op, Err(crate::operations::Failure::Blocked(failure)))
            .unwrap();
        let snapshot = s.server_operations().unwrap();
        assert_eq!(snapshot.blocked, 1);
        assert_eq!(snapshot.pending, 0);
    }
    #[test]
    fn ews_read_writeback_server_busy_retries() {
        let (_temp, s, a, op) = ews_flag_seed();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |_| {
                Ok((
                    500,
                    ews_fault_xml("ErrorServerBusy", "The server is busy.").into_bytes(),
                ))
            },
            seen,
        );
        let failure = match apply_ews_read_with_transport(&s, &a, "p", &op, &t) {
            Err(crate::operations::Failure::Retry(e)) => e,
            Err(crate::operations::Failure::Blocked(e)) => {
                panic!("Exchange 限流（ErrorServerBusy）是瞬时故障，不得落 blocked：{e}")
            }
            Ok(()) => panic!("限流响应不得判成功"),
        };
        assert!(failure.contains("ErrorServerBusy"), "err={failure}");
        // 瞬时故障不登记 folder_health，也不落 blocked。
        assert!(s.folder_isolated_reason(&a.id, "INBOX").unwrap().is_none());
        s.finish_operation(&op, Err(crate::operations::Failure::Retry(failure)))
            .unwrap();
        let snapshot = s.server_operations().unwrap();
        assert_eq!(snapshot.blocked, 0);
        assert_eq!(snapshot.pending, 1);
    }

    // ---- EWS 发信：CreateItem SendAndSaveCopy + 连接测试（凭据均为假值 u/p） ----
    fn ews_create_ok_xml() -> String {
        ews_envelope(
            r#"<m:CreateItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages" xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types"><m:ResponseMessages><m:CreateItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="SENT1" ChangeKey="CKS"/></t:Message></m:Items></m:CreateItemResponseMessage></m:ResponseMessages></m:CreateItemResponse>"#,
        )
    }
    fn ews_send_client(a: &Account) -> crate::ews::EwsClient {
        crate::ews::EwsClient {
            url: a.ews_url.clone(),
            user: a.username.clone(),
            password: "p".into(),
            proxy: None,
        }
    }
    fn ews_mime_b64(soap: &str) -> Vec<u8> {
        let start = soap.find("<t:MimeContent>").unwrap() + "<t:MimeContent>".len();
        let end = soap.find("</t:MimeContent>").unwrap();
        base64::engine::general_purpose::STANDARD
            .decode(&soap[start..end])
            .unwrap()
    }
    fn ews_sent_ingest_count(store: &Store, id: &str) -> i64 {
        store
            .db()
            .unwrap()
            .query_row(
                "SELECT (SELECT COUNT(*) FROM sources WHERE folder='Sent' AND remote_id=?1)
                    + (SELECT COUNT(*) FROM messages)
                    + (SELECT COUNT(*) FROM sent_uploads)",
                [id],
                |r| r.get(0),
            )
            .unwrap()
    }
    #[test]
    fn ews_send_uses_create_item_and_skips_local_sent_ingest() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let draft = crate::tests::draft();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                assert!(soap.contains("CreateItem"));
                Ok((200, ews_create_ok_xml().into_bytes()))
            },
            seen.clone(),
        );
        let result = send_with(
            &store,
            &draft,
            |_| Ok(ews_send_client(&a)),
            |client, message| ews_deliver_with_transport(&client, &message.formatted(), &t),
        )
        .unwrap();
        assert_eq!(
            result,
            crate::interface_language::text("zh-CN", "notification.send.ewsSubmitted")
        );
        assert_ne!(result, "notification.send.ewsSubmitted", "key 必须已解析");
        // deliver 收到的 MimeContent base64 解码后与 outbox 原件逐字节一致。
        let raw: Vec<u8> = store
            .db()
            .unwrap()
            .query_row("SELECT raw FROM outbox WHERE id=?1", [&draft.id], |r| {
                r.get(0)
            })
            .unwrap();
        let bodies = seen.borrow();
        assert_eq!(bodies.len(), 1);
        assert!(bodies[0].contains(r#"MessageDisposition="SendAndSaveCopy""#));
        assert_eq!(ews_mime_b64(&bodies[0]), raw);
        assert_eq!(store.outbox().unwrap()[0].status, "sent");
        assert!(store.drafts().unwrap().is_empty());
        // 服务器已保存已发送副本：不做本地 Sent ingest，也不安排 sent_uploads。
        assert_eq!(ews_sent_ingest_count(&store, &draft.id), 0);
        // 既有重复保护仍然生效：同一草稿不得再次提交。
        assert!(send_with(
            &store,
            &draft,
            |_| Ok(()),
            |(): (), _| panic!("不得自动重发"),
        )
        .is_err());
        assert_eq!(bodies.len(), 1);
    }
    #[test]
    fn ews_send_fault_maps_to_failed_not_retry() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let draft = crate::tests::draft();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(|_| Ok((500, EWS_FAULT.to_vec())), seen.clone());
        let err = send_with(
            &store,
            &draft,
            |_| Ok(ews_send_client(&a)),
            |client, message| ews_deliver_with_transport(&client, &message.formatted(), &t),
        )
        .unwrap_err();
        assert!(err.contains("account.editor.ewsAuthFailed"), "err={err}");
        let row = &store.outbox().unwrap()[0];
        assert_eq!(row.status, "failed", "服务器明确拒绝＝既有 failed 分类");
        assert!(row.error.contains("account.editor.ewsAuthFailed"));
        assert_eq!(store.drafts().unwrap()[0].id, draft.id);
        assert_eq!(ews_sent_ingest_count(&store, &draft.id), 0);
        assert!(send_with(
            &store,
            &draft,
            |_| Ok(()),
            |(): (), _| panic!("不得自动重发"),
        )
        .is_err());
        assert_eq!(seen.borrow().len(), 1);
    }
    #[test]
    fn ews_send_transport_failure_is_uncertain_and_never_resends() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let draft = crate::tests::draft();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |_| Err("EWS 请求失败：connection reset after POST".into()),
            seen.clone(),
        );
        let err = send_with(
            &store,
            &draft,
            |_| Ok(ews_send_client(&a)),
            |client, message| ews_deliver_with_transport(&client, &message.formatted(), &t),
        )
        .unwrap_err();
        assert!(err.contains("EWS 请求失败"), "err={err}");
        // POST 可能已送达：结果不明沿用既有 uncertain 分类，绝不自动重发。
        assert_eq!(store.outbox().unwrap()[0].status, "uncertain");
        assert_eq!(store.drafts().unwrap()[0].id, draft.id);
        assert!(send_with(
            &store,
            &draft,
            |_| Ok(()),
            |(): (), _| panic!("结果不明不得自动重发"),
        )
        .is_err());
        assert_eq!(seen.borrow().len(), 1);
    }
    #[test]
    fn ews_send_failure_classification_follows_smtp_semantics() {
        // 服务器明确裁决（认证/故障/异常状态码）＝结果已知 → failed。
        for e in [
            "EWS 认证失败：用户名或密码错误，或账户不允许 NTLM",
            "account.editor.ewsFault: ErrorAccessDenied Access is denied.",
            "EWS 响应异常（HTTP 503）",
        ] {
            assert_eq!(ews_send_failure(e.into()).0, "failed", "e={e}");
        }
        // 传输类错误可能发生在 POST 之后 → 结果不明 uncertain。
        assert_eq!(
            ews_send_failure("EWS 请求失败：timeout".into()).0,
            "uncertain"
        );
        // 响应体读取失败发生在 POST 已送达、响应头已返回之后 → 同样结果不明。
        assert_eq!(
            ews_send_failure("EWS 响应读取失败：connection closed mid-body".into()).0,
            "uncertain"
        );
    }
    #[test]
    fn ews_send_pgp_sign_delivers_protected_mime() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        crate::openpgp::generate_key(&store, &a.id, "Test", &a.email, "ed25519", None, None)
            .unwrap();
        let mut draft = crate::tests::draft();
        draft.pgp_sign = true;
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                assert!(soap.contains("CreateItem"));
                Ok((200, ews_create_ok_xml().into_bytes()))
            },
            seen.clone(),
        );
        let result = ews_send_protected_with(
            &store,
            &draft,
            |_| Ok(ews_send_client(&a)),
            |client, raw| ews_deliver_with_transport(&client, raw, &t),
        )
        .unwrap();
        assert_eq!(
            result,
            crate::interface_language::text("zh-CN", "notification.send.ewsSubmitted")
        );
        let bodies = seen.borrow();
        assert_eq!(bodies.len(), 1);
        assert!(bodies[0].contains(r#"MessageDisposition="SendAndSaveCopy""#));
        let delivered = ews_mime_b64(&bodies[0]);
        // 投递的必须是保护后的原件，而不是明文 formatted()。
        let plaintext = build_prepared_message(&store, &a, &draft)
            .unwrap()
            .formatted();
        assert_ne!(delivered, plaintext, "EWS+PGP 不得投递明文");
        let text = String::from_utf8_lossy(&delivered);
        assert!(text.contains("multipart/signed"), "RFC 3156 签名结构");
        assert!(text.contains("application/pgp-signature"));
        assert!(text.contains("-----BEGIN PGP SIGNATURE-----"));
        // outbox 冻结的原件与投递字节一致（与定时路径同一保护原件语义）。
        let raw: Vec<u8> = store
            .db()
            .unwrap()
            .query_row("SELECT raw FROM outbox WHERE id=?1", [&draft.id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(raw, delivered);
        assert_eq!(store.outbox().unwrap()[0].status, "sent");
        assert!(store.drafts().unwrap().is_empty());
        assert_eq!(ews_sent_ingest_count(&store, &draft.id), 0);
    }
    #[test]
    fn ews_send_pgp_encrypt_delivers_protected_mime() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        crate::openpgp::generate_key(&store, &a.id, "Test", &a.email, "ed25519", None, None)
            .unwrap();
        // 收件人（to/cc/bcc）公钥齐备才允许加密发送。
        for (id, email) in [
            ("acc-alex", "alex@example.com"),
            ("acc-other", "other@example.com"),
            ("acc-private", "private@example.com"),
        ] {
            crate::openpgp::generate_key(&store, id, "", email, "ed25519", None, None).unwrap();
        }
        let mut draft = crate::tests::draft();
        draft.pgp_sign = true;
        draft.pgp_encrypt = true;
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                assert!(soap.contains("CreateItem"));
                Ok((200, ews_create_ok_xml().into_bytes()))
            },
            seen.clone(),
        );
        ews_send_protected_with(
            &store,
            &draft,
            |_| Ok(ews_send_client(&a)),
            |client, raw| ews_deliver_with_transport(&client, raw, &t),
        )
        .unwrap();
        let bodies = seen.borrow();
        assert_eq!(bodies.len(), 1);
        let delivered = ews_mime_b64(&bodies[0]);
        let plaintext = build_prepared_message(&store, &a, &draft)
            .unwrap()
            .formatted();
        assert_ne!(delivered, plaintext, "EWS+PGP 不得投递明文");
        let text = String::from_utf8_lossy(&delivered);
        assert!(text.contains("multipart/encrypted"), "RFC 3156 加密结构");
        assert!(text.contains("application/pgp-encrypted"));
        assert!(text.contains("-----BEGIN PGP MESSAGE-----"));
        assert!(!text.contains("Hello Alex"), "明文正文不得出现在投递原件中");
        let raw: Vec<u8> = store
            .db()
            .unwrap()
            .query_row("SELECT raw FROM outbox WHERE id=?1", [&draft.id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(raw, delivered);
        assert_eq!(store.outbox().unwrap()[0].status, "sent");
        assert!(store.drafts().unwrap().is_empty());
        assert_eq!(ews_sent_ingest_count(&store, &draft.id), 0);
    }
    #[test]
    fn ews_send_pgp_protection_failure_never_delivers() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        // 未配置任何 OpenPGP 密钥：保护必然失败。
        let mut draft = crate::tests::draft();
        draft.pgp_sign = true;
        let err = ews_send_protected_with(
            &store,
            &draft,
            |_| Ok(ews_send_client(&a)),
            |_, _| panic!("保护失败绝不投递任何字节（包括明文）"),
        )
        .unwrap_err();
        assert!(err.contains("OpenPGP"), "err={err}");
        // 保护失败发生在任何 POST 之前＝确定未发送：不留发送记录，更不得发明文。
        assert!(store.outbox().unwrap().is_empty());
    }
    #[test]
    fn ews_send_200_without_success_evidence_is_uncertain() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let draft = crate::tests::draft();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        // 200 + HTML 登录页（FBA 表单认证 / 代理拦截）：没有任何 SOAP 成功凭据。
        let t = ews_fake_transport(
            |_| Ok((200, b"<html><body>Please sign in</body></html>".to_vec())),
            seen.clone(),
        );
        let err = send_with(
            &store,
            &draft,
            |_| Ok(ews_send_client(&a)),
            |client, message| ews_deliver_with_transport(&client, &message.formatted(), &t),
        )
        .unwrap_err();
        assert!(err.contains("成功凭据"), "err={err}");
        // POST 可能已送达：不得标 sent、不得删草稿、不得自动重发。
        assert_eq!(store.outbox().unwrap()[0].status, "uncertain");
        assert_eq!(store.drafts().unwrap()[0].id, draft.id);
        assert_eq!(ews_sent_ingest_count(&store, &draft.id), 0);
        assert!(send_with(
            &store,
            &draft,
            |_| Ok(()),
            |(): (), _| panic!("结果不明不得自动重发"),
        )
        .is_err());
        assert_eq!(seen.borrow().len(), 1);
    }
    #[test]
    fn ews_scheduled_send_uses_create_item_and_skips_local_sent() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let d = crate::tests::draft();
        let raw = build_message(&a, &d).unwrap().formatted();
        let now = chrono::Utc::now();
        store
            .schedule_mail(
                &d,
                &raw,
                &(now + chrono::Duration::minutes(1)).to_rfc3339(),
                now,
            )
            .unwrap();
        let scheduled = store
            .claim_scheduled(now + chrono::Duration::minutes(2))
            .unwrap()
            .unwrap();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                assert!(soap.contains("CreateItem"));
                Ok((200, ews_create_ok_xml().into_bytes()))
            },
            seen.clone(),
        );
        let result = deliver_scheduled(&store, scheduled, |_envelope, raw| {
            ews_deliver_with_transport(&ews_send_client(&a), raw, &t)
        })
        .unwrap();
        assert_eq!(
            result,
            crate::interface_language::text("zh-CN", "notification.send.ewsSubmitted")
        );
        let raw: Vec<u8> = store
            .db()
            .unwrap()
            .query_row("SELECT raw FROM outbox WHERE id=?1", [&d.id], |r| r.get(0))
            .unwrap();
        let bodies = seen.borrow();
        assert_eq!(bodies.len(), 1);
        assert_eq!(ews_mime_b64(&bodies[0]), raw);
        assert!(String::from_utf8_lossy(&raw).contains("Bcc: private@example.com"));
        assert_eq!(store.outbox().unwrap()[0].status, "sent");
        assert_eq!(ews_sent_ingest_count(&store, &d.id), 0);
    }
    #[test]
    fn ews_test_connection_verifies_endpoint_via_find_folder() {
        let a = crate::tests::ews_account();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                assert!(soap.contains("FindFolder"));
                Ok((200, EWS_FOLDERS.to_vec()))
            },
            seen.clone(),
        );
        ews_test_with_transport(&a, "p", &t).unwrap();
        assert_eq!(seen.borrow().len(), 1);
        // 故障响应沿用 call_with 的映射文案。
        let t = ews_fake_transport(|_| Ok((500, EWS_FAULT.to_vec())), seen.clone());
        let err = ews_test_with_transport(&a, "p", &t).unwrap_err();
        assert!(err.contains("account.editor.ewsAuthFailed"), "err={err}");
        // 非 https 端点：任何请求都不得发起。
        let mut bad = a.clone();
        bad.ews_url = "http://mail.example.com/EWS/Exchange.asmx".into();
        let t = ews_fake_transport(|_| panic!("无效端点不得发起请求"), seen);
        let err = ews_test_with_transport(&bad, "p", &t).unwrap_err();
        assert!(err.contains("account.editor.ewsUrlInvalid"), "err={err}");
    }

    // ---- EWS Autodiscover：合成注入传输，不触真实服务器 ----
    const AUTODISCOVER_SETTINGS: &[u8] =
        include_bytes!("../tests/fixtures/ews_autodiscover_settings.xml");
    const AUTODISCOVER_REDIRECT: &[u8] =
        include_bytes!("../tests/fixtures/ews_autodiscover_redirect.xml");

    #[test]
    fn ews_autodiscover_returns_ews_url() {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                assert!(soap.contains("<EMailAddress>user@example.com</EMailAddress>"));
                Ok((200, AUTODISCOVER_SETTINGS.to_vec()))
            },
            seen.clone(),
        );
        let url = ews_autodiscover_with_transport("user@example.com", "user", "p", &t).unwrap();
        assert_eq!(url, "https://mail.example.internal/EWS/Exchange.asmx");
        assert_eq!(seen.borrow().len(), 1);
    }
    #[test]
    fn ews_autodiscover_posts_to_autodiscover_domain() {
        // ews_fake_transport 不记录 URL；此处用同形态两腿闭包断言请求地址。
        let leg = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let count = leg.clone();
        let t = move |url: &str,
                      _soap: &str,
                      _auth: Option<&str>|
              -> std::result::Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
            assert_eq!(
                url,
                "https://autodiscover.example.com/autodiscover/autodiscover.xml"
            );
            count.set(count.get() + 1);
            if count.get() % 2 == 1 {
                Ok((
                    401,
                    vec![(
                        "WWW-Authenticate".into(),
                        format!(
                            "NTLM {}",
                            base64::engine::general_purpose::STANDARD
                                .encode(crate::ews::scripted_type2_bytes())
                        ),
                    )],
                    Vec::new(),
                ))
            } else {
                Ok((200, vec![], AUTODISCOVER_SETTINGS.to_vec()))
            }
        };
        ews_autodiscover_with_transport("user@example.com", "user", "p", &t).unwrap();
        assert_eq!(leg.get(), 2);
    }
    #[test]
    fn ews_autodiscover_follows_one_redirect() {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let calls = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let t = ews_fake_transport(
            move |_| {
                calls.set(calls.get() + 1);
                Ok((
                    200,
                    if calls.get() == 1 {
                        AUTODISCOVER_REDIRECT.to_vec()
                    } else {
                        AUTODISCOVER_SETTINGS.to_vec()
                    },
                ))
            },
            seen.clone(),
        );
        let url = ews_autodiscover_with_transport("user@example.com", "user", "p", &t).unwrap();
        assert_eq!(url, "https://mail.example.internal/EWS/Exchange.asmx");
        assert_eq!(seen.borrow().len(), 2);
    }
    #[test]
    fn ews_autodiscover_second_redirect_is_not_followed() {
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(|_| Ok((200, AUTODISCOVER_REDIRECT.to_vec())), seen.clone());
        let err = ews_autodiscover_with_transport("user@example.com", "user", "p", &t).unwrap_err();
        assert!(err.contains("手动"), "err={err}");
        // 首跳 + 一次跟随即止，绝不发起第三次请求。
        assert_eq!(seen.borrow().len(), 2);
    }
    #[test]
    fn ews_autodiscover_rejects_non_https_redirect() {
        let xml = br#"<?xml version="1.0"?>
<Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a">
  <Response><Account><Action>redirectUrl</Action><RedirectUrl>http://autodiscover.example.com/autodiscover/autodiscover.xml</RedirectUrl></Account></Response>
</Autodiscover>"#;
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(|_| Ok((200, xml.to_vec())), seen.clone());
        let err = ews_autodiscover_with_transport("user@example.com", "user", "p", &t).unwrap_err();
        assert!(err.contains("https"), "err={err}");
        assert_eq!(seen.borrow().len(), 1);
    }
    #[test]
    fn ews_autodiscover_invalid_email_never_requests() {
        for email in [
            "no-at-sign",
            "user@",
            "@example.com",
            "user@bad domain",
            "user@bad/domain",
            "user@bad\\domain",
            "a@b@example.com",
        ] {
            let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
            let t = ews_fake_transport(|_| panic!("无效邮箱不得发起请求"), seen.clone());
            assert!(
                ews_autodiscover_with_transport(email, "user", "p", &t).is_err(),
                "email={email}"
            );
            assert!(seen.borrow().is_empty(), "email={email}");
        }
    }

    #[test]
    fn ews_sync_truncated_page_does_not_advance_state() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let page = ews_sync_page_xml(
            r#"<t:Create><t:ItemId Id="ITEM_A" ChangeKey="CK1"/></t:Create>"#,
            "S1",
            false,
        );
        // 在 SyncState 元素之后、信封闭合之前截断：游标看似完整，响应并不完整。
        let cut = page.find("</m:SyncState>").unwrap() + "</m:SyncState>".len();
        let truncated = page[..cut].as_bytes().to_vec();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, EWS_FOLDERS.to_vec()))
                } else if soap.contains("SyncFolderItems") {
                    Ok((200, truncated.clone()))
                } else {
                    panic!("截断页不得继续收取任何邮件")
                }
            },
            seen,
        );
        let err = sync_ews_with_transport(&store, &a, "p", "INBOX", &t, || {}).unwrap_err();
        assert!(err.contains("截断"), "err={err}");
        assert!(store.ews_state(&a.id, "INBOX").unwrap().is_none());
        assert!(!store.has_source(&a.id, "INBOX", "ews:ITEM_A").unwrap());
    }
    #[test]
    fn ews_send_truncated_success_response_is_uncertain() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let draft = crate::tests::draft();
        let full = ews_create_ok_xml();
        // ResponseClass="Success" 刚出现响应即被截断：POST 可能已送达，
        // 成功凭据不完整必须落 uncertain，保留草稿、绝不自动重发。
        let marker = r#"ResponseClass="Success">"#;
        let cut = full.find(marker).unwrap() + marker.len();
        let truncated = full[..cut].as_bytes().to_vec();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(move |_| Ok((200, truncated.clone())), seen.clone());
        let err = send_with(
            &store,
            &draft,
            |_| Ok(ews_send_client(&a)),
            |client, message| ews_deliver_with_transport(&client, &message.formatted(), &t),
        )
        .unwrap_err();
        assert!(err.contains("成功凭据"), "err={err}");
        assert_eq!(store.outbox().unwrap()[0].status, "uncertain");
        assert_eq!(store.drafts().unwrap()[0].id, draft.id);
        assert!(send_with(
            &store,
            &draft,
            |_| Ok(()),
            |(): (), _| panic!("结果不明不得自动重发"),
        )
        .is_err());
        assert_eq!(seen.borrow().len(), 1);
    }
    #[test]
    fn ews_sync_standard_pages_apply_read_flags_without_downloading_mime() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        store
            .ingest(&a, "INBOX", "ews:A", &crate::tests::raw(), false)
            .unwrap();
        let id = store
            .source_mail_id(&a.id, "INBOX", "ews:A")
            .unwrap()
            .unwrap();
        store
            .ews_upsert_item(&a.id, "INBOX", "A", "CK1", &id)
            .unwrap();
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("FindFolder") {
                    return Ok((200, EWS_FOLDERS.to_vec()));
                }
                assert!(soap.contains("SyncFolderItems"));
                let (state, last, changes) = if soap.contains("<m:SyncState>S1</m:SyncState>") {
                    (
                        "S2",
                        "true",
                        r#"<t:ReadFlagChange><t:ItemId Id="A" ChangeKey="CK2"/><t:IsRead>1</t:IsRead></t:ReadFlagChange>"#,
                    )
                } else if soap.contains("<m:SyncState>S2</m:SyncState>") {
                    (
                        "S3",
                        "1",
                        r#"<t:ReadFlagChange><t:ItemId Id="A"/><t:IsRead>false</t:IsRead></t:ReadFlagChange>"#,
                    )
                } else {
                    ("S1", "false", "")
                };
                let page = ews_sync_page_xml(changes, state, false).replace(
                    "<m:MoreChangesAvailable>false</m:MoreChangesAvailable>",
                    &format!("<m:IncludesLastItemInRange>{last}</m:IncludesLastItemInRange>"),
                );
                Ok((200, page.into_bytes()))
            },
            Default::default(),
        );
        let sync = || sync_ews_with_transport(&store, &a, "p", "INBOX", &t, || {}).unwrap();
        assert_eq!(sync(), 0);
        assert_eq!(
            store.ews_state(&a.id, "INBOX").unwrap().as_deref(),
            Some("S2")
        );
        assert!(store.mail(&id).unwrap().is_read);
        assert_eq!(sync(), 0);
        assert!(!store.mail(&id).unwrap().is_read);
        assert_eq!(
            store
                .ews_change_key(&a.id, "INBOX", "A")
                .unwrap()
                .as_deref(),
            Some("CK2")
        );
        assert_eq!(store.server_operations().unwrap().pending, 0);
        assert_eq!(
            crate::archive::read_raw(&store.root, &store.mail(&id).unwrap().hash).unwrap(),
            crate::tests::raw()
        );
    }

    #[test]
    fn ews_sync_rejects_invalid_read_flags_and_stalled_paging() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        store.ews_set_state(&a.id, "INBOX", "S1").unwrap();
        for page in [
            ews_sync_page_xml(
                r#"<t:ReadFlagChange><t:ItemId Id="A"/><t:IsRead>?</t:IsRead></t:ReadFlagChange>"#,
                "S2",
                false,
            ),
            ews_sync_page_xml("", "S1", true),
        ] {
            let t = ews_fake_transport(
                move |soap| {
                    if soap.contains("FindFolder") {
                        Ok((200, EWS_FOLDERS.to_vec()))
                    } else {
                        Ok((200, page.as_bytes().to_vec()))
                    }
                },
                Default::default(),
            );
            assert!(sync_ews_with_transport(&store, &a, "p", "INBOX", &t, || {}).is_err());
            assert_eq!(
                store.ews_state(&a.id, "INBOX").unwrap().as_deref(),
                Some("S1")
            );
        }
    }

    #[test]
    fn ews_sync_more_changes_numeric_one_requests_next_page() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        // XML Schema boolean 的 "1" 与 "true" 同义：必须继续请求下一页。
        let page1 = ews_sync_page_xml("", "S1", false).replace(
            "<m:MoreChangesAvailable>false</m:MoreChangesAvailable>",
            "<m:MoreChangesAvailable>1</m:MoreChangesAvailable>",
        );
        let page2 = ews_sync_page_xml("", "S2", false);
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, EWS_FOLDERS.to_vec()))
                } else if soap.contains("<m:SyncState>S1</m:SyncState>") {
                    Ok((200, page2.as_bytes().to_vec()))
                } else {
                    Ok((200, page1.as_bytes().to_vec()))
                }
            },
            seen.clone(),
        );
        sync_ews_with_transport(&store, &a, "p", "INBOX", &t, || {}).unwrap();
        assert_eq!(store.ews_state(&a.id, "INBOX").unwrap().unwrap(), "S2");
        let bodies = seen.borrow();
        assert_eq!(
            bodies
                .iter()
                .filter(|s| s.contains("SyncFolderItems"))
                .count(),
            2
        );
    }
    #[test]
    fn ews_sync_applies_server_read_state_unless_local_intent_pending() {
        let temp = tempfile::tempdir().unwrap();
        let s = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        s.save_account(&a).unwrap();
        s.ingest(&a, "INBOX", "ews:ITEM_A", &crate::tests::raw(), false)
            .unwrap();
        let mail_id = s
            .source_mail_id(&a.id, "INBOX", "ews:ITEM_A")
            .unwrap()
            .unwrap();
        s.ews_upsert_item(&a.id, "INBOX", "ITEM_A", "CK1", &mail_id)
            .unwrap();
        assert!(!s.mail(&mail_id).unwrap().is_read);
        // 三次同步分别带回 IsRead=true / false / false；第三次前本地已有待回写意图。
        let get_calls = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let count = get_calls.clone();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, EWS_FOLDERS.to_vec()))
                } else if soap.contains("SyncFolderItems") {
                    let state = if soap.contains("<m:SyncState>S2</m:SyncState>") {
                        "S3"
                    } else if soap.contains("<m:SyncState>S1</m:SyncState>") {
                        "S2"
                    } else {
                        "S1"
                    };
                    let page = ews_sync_page_xml(
                        r#"<t:Update><t:ItemId Id="ITEM_A" ChangeKey="CKX"/></t:Update>"#,
                        state,
                        false,
                    );
                    Ok((200, page.into_bytes()))
                } else if soap.contains("GetItem") {
                    count.set(count.get() + 1);
                    let read = count.get() == 1;
                    Ok((
                        200,
                        ews_item_xml_with_read("ITEM_A", "CKX", &crate::tests::raw(), Some(read))
                            .into_bytes(),
                    ))
                } else {
                    panic!("未预期的 SOAP 请求")
                }
            },
            seen,
        );
        // 第一次：其他设备已读 → 本地派生索引跟随，MIME 存档逐字节不变，不回写。
        sync_ews_with_transport(&s, &a, "p", "INBOX", &t, || {}).unwrap();
        assert!(s.mail(&mail_id).unwrap().is_read);
        assert_eq!(
            crate::archive::read_raw(&s.root, &s.mail(&mail_id).unwrap().hash).unwrap(),
            crate::tests::raw()
        );
        assert_eq!(s.server_operations().unwrap().pending, 0);
        // 第二次：其他设备改回未读 → 本地跟随。
        sync_ews_with_transport(&s, &a, "p", "INBOX", &t, || {}).unwrap();
        assert!(!s.mail(&mail_id).unwrap().is_read);
        // 第三次：本地已点击已读且回写未完成 → 本地意图优先，服务器观察不得覆盖。
        s.change_mail(&mail_id, "read", "true").unwrap();
        assert_eq!(s.server_operations().unwrap().pending, 1);
        sync_ews_with_transport(&s, &a, "p", "INBOX", &t, || {}).unwrap();
        assert!(s.mail(&mail_id).unwrap().is_read);
        assert_eq!(s.server_operations().unwrap().pending, 1);
        assert_eq!(s.ews_state(&a.id, "INBOX").unwrap().unwrap(), "S3");
    }
    #[test]
    fn ews_folder_descriptors_qualify_duplicate_display_names() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let rows = vec![
            crate::ews::FolderRow {
                id: "F-TEAM-A".into(),
                display: "TeamA".into(),
                class: "IPF.Note".into(),
                parent: "AA-root".into(),
            },
            crate::ews::FolderRow {
                id: "F-TEAM-B".into(),
                display: "TeamB".into(),
                class: "IPF.Note".into(),
                parent: "AA-root".into(),
            },
            crate::ews::FolderRow {
                id: "F-PROJ-A".into(),
                display: "Projects".into(),
                class: "IPF.Note".into(),
                parent: "F-TEAM-A".into(),
            },
            crate::ews::FolderRow {
                id: "F-PROJ-B".into(),
                display: "Projects".into(),
                class: "IPF.Note".into(),
                parent: "F-TEAM-B".into(),
            },
            crate::ews::FolderRow {
                id: "F-TOP".into(),
                display: "Projects".into(),
                class: "IPF.Note".into(),
                parent: "AA-root".into(),
            },
        ];
        let descriptors = ews_folder_descriptors(&rows);
        let names: Vec<&str> = descriptors.iter().map(|d| d.name.as_str()).collect();
        assert_eq!(
            names,
            vec![
                "TeamA",
                "TeamB",
                "TeamA/Projects",
                "TeamB/Projects",
                "Projects"
            ]
        );
        // 目录刷新不再因同名失败。
        let folders: Vec<_> = descriptors
            .iter()
            .map(|d| crate::remote::listed_folder(&a.id, d))
            .collect();
        store.save_remote_folders(&a.id, &folders).unwrap();
        assert_eq!(store.remote_folders(Some(&a.id)).unwrap().len(), 5);
        // 规范名解析到正确的 FolderId；顶层同名目录优先按完整路径匹配。
        assert_eq!(
            ews_sync_folder_id(&rows, "TeamA/Projects").unwrap(),
            "F-PROJ-A"
        );
        assert_eq!(
            ews_sync_folder_id(&rows, "TeamB/Projects").unwrap(),
            "F-PROJ-B"
        );
        assert_eq!(ews_sync_folder_id(&rows, "Projects").unwrap(), "F-TOP");
        // 旧缓存的 DisplayName 在无歧义时仍可解析；有歧义绝不猜测。
        assert_eq!(ews_sync_folder_id(&rows, "TeamA").unwrap(), "F-TEAM-A");
        let ambiguous = vec![
            rows[0].clone(),
            rows[1].clone(),
            rows[2].clone(),
            rows[3].clone(),
        ];
        // 两个 Projects 的规范名都是带父路径的，旧显示名「Projects」有歧义。
        assert!(ews_sync_folder_id(&ambiguous, "Projects").is_none());
        // 父链成环时安全截断，不死循环。
        let cyclic = vec![
            crate::ews::FolderRow {
                id: "C1".into(),
                display: "LoopA".into(),
                class: "IPF.Note".into(),
                parent: "C2".into(),
            },
            crate::ews::FolderRow {
                id: "C2".into(),
                display: "LoopB".into(),
                class: "IPF.Note".into(),
                parent: "C1".into(),
            },
        ];
        let cyclic_names: Vec<String> = ews_folder_descriptors(&cyclic)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert_eq!(cyclic_names.len(), 2);
        assert_ne!(cyclic_names[0], cyclic_names[1]);
        // 完整路径仍冲突时追加短 id 片段兜底。
        let collide = vec![
            crate::ews::FolderRow {
                id: "D1".into(),
                display: "Dup".into(),
                class: "IPF.Note".into(),
                parent: "AA-root".into(),
            },
            crate::ews::FolderRow {
                id: "D2".into(),
                display: "Dup".into(),
                class: "IPF.Note".into(),
                parent: "AA-root".into(),
            },
        ];
        let collide_names: Vec<String> = ews_folder_descriptors(&collide)
            .into_iter()
            .map(|d| d.name)
            .collect();
        assert_eq!(collide_names[0], "Dup");
        assert!(collide_names[1].starts_with("Dup#"), "{collide_names:?}");
        assert_ne!(collide_names[0], collide_names[1]);
    }
    #[test]
    fn ews_sync_resolves_hierarchy_qualified_folder_names() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let find_folder = ews_find_folder_xml(&[
            ("F-INBOX", "AA-root", "收件箱"),
            ("F-TEAM-A", "AA-root", "TeamA"),
            ("F-PROJ-A", "F-TEAM-A", "Projects"),
            ("F-PROJ-B", "F-TEAM-B", "Projects"),
        ]);
        let page = ews_sync_page_xml("", "P1", false);
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            move |soap| {
                if soap.contains("FindFolder") {
                    Ok((200, find_folder.as_bytes().to_vec()))
                } else {
                    Ok((200, page.as_bytes().to_vec()))
                }
            },
            seen.clone(),
        );
        sync_ews_with_transport(&store, &a, "p", "TeamA/Projects", &t, || {}).unwrap();
        assert!(seen
            .borrow()
            .iter()
            .any(|s| s.contains("SyncFolderItems") && s.contains(r#"Id="F-PROJ-A""#)));
        // 缺失父目录（F-TEAM-B 不在返回中）时按现有行安全构造路径。
        sync_ews_with_transport(&store, &a, "p", "Projects", &t, || {}).unwrap();
        assert!(seen
            .borrow()
            .iter()
            .any(|s| s.contains("SyncFolderItems") && s.contains(r#"Id="F-PROJ-B""#)));
    }
    #[test]
    fn ews_test_connection_rejects_login_page_and_empty_folder_list() {
        let a = crate::tests::ews_account();
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        // 200 + HTML 登录页：无 SOAP 故障也不得判连接成功。
        let t = ews_fake_transport(
            |_| Ok((200, b"<html><body>Please sign in</body></html>".to_vec())),
            seen.clone(),
        );
        let err = ews_test_with_transport(&a, "p", &t).unwrap_err();
        assert!(err.contains("文件夹列表"), "err={err}");
        // 200 + 空 FindFolderResponse（0 个文件夹）：同样不是有效端点。
        let empty = ews_find_folder_xml(&[]);
        let t = ews_fake_transport(move |_| Ok((200, empty.as_bytes().to_vec())), seen.clone());
        let err = ews_test_with_transport(&a, "p", &t).unwrap_err();
        assert!(err.contains("文件夹列表"), "err={err}");
        // 有效 FindFolder 响应仍然通过。
        let t = ews_fake_transport(|_| Ok((200, EWS_FOLDERS.to_vec())), seen);
        ews_test_with_transport(&a, "p", &t).unwrap();
    }
    #[test]
    fn ews_send_mime_carries_bcc_header_for_exchange_recipient_routing() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::ews_account();
        store.save_account(&a).unwrap();
        let draft = crate::tests::draft();
        assert!(draft.bcc.contains("private@example.com"));
        // EWS CreateItem 只消费 MIME：Bcc 必须出现在提交的原件头里，
        // 由 Exchange 按头部分类投递并在投递时去除 Bcc。
        let message = build_prepared_message(&store, &a, &draft).unwrap();
        let formatted = message.formatted();
        let text = String::from_utf8_lossy(&formatted);
        assert!(text.contains("Bcc: private@example.com"), "{text}");
        let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let t = ews_fake_transport(
            |soap| {
                assert!(soap.contains("CreateItem"));
                Ok((200, ews_create_ok_xml().into_bytes()))
            },
            seen.clone(),
        );
        send_with(
            &store,
            &draft,
            |_| Ok(ews_send_client(&a)),
            |client, message| ews_deliver_with_transport(&client, &message.formatted(), &t),
        )
        .unwrap();
        let bodies = seen.borrow();
        assert_eq!(bodies.len(), 1);
        let delivered = ews_mime_b64(&bodies[0]);
        let delivered_text = String::from_utf8_lossy(&delivered);
        assert!(
            delivered_text.contains("Bcc: private@example.com"),
            "{delivered_text}"
        );
        // outbox 冻结原件与投递字节一致。
        let raw: Vec<u8> = store
            .db()
            .unwrap()
            .query_row("SELECT raw FROM outbox WHERE id=?1", [&draft.id], |r| {
                r.get(0)
            })
            .unwrap();
        assert_eq!(raw, delivered);
        // SMTP 路径不受影响：Bcc 仍只进信封、绝不进头部（既有防回归约束）。
        let smtp_message =
            build_prepared_message(&store, &crate::tests::account(), &draft).unwrap();
        let smtp_formatted = smtp_message.formatted();
        let smtp_text = String::from_utf8_lossy(&smtp_formatted);
        assert!(!smtp_text.contains("Bcc:"));
    }

    fn idle_round(mode: &'static str) -> (Result<WatchOutcome>, usize, Vec<String>) {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(socket);
            reader.get_mut().write_all(b"* OK Test IMAP\r\n").unwrap();
            let mut commands = Vec::new();
            let mut cycles = 0;
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                commands.push(line.trim().to_owned());
                let tag = line.split_whitespace().next().unwrap();
                let response = if line.contains("LOGIN") {
                    format!("{tag} OK Logged in\r\n")
                } else if line.contains("CAPABILITY") {
                    format!(
                        "* CAPABILITY {}\r\n{tag} OK Capabilities\r\n",
                        if mode == "unsupported" {
                            "IMAP4rev1"
                        } else if mode == "trailing-space" {
                            "IMAP4 IMAP4rev1 XLIST MOVE IDLE XAPPLEPUSHSERVICE NAMESPACE CHILDREN ID UIDPLUS "
                        } else {
                            "IMAP4rev1 idle"
                        }
                    )
                } else if line.contains("EXAMINE") {
                    format!("* FLAGS (\\Seen)\r\n* 1 EXISTS\r\n* OK [UIDVALIDITY 7] UIDs valid\r\n{tag} OK [READ-ONLY] Opened\r\n")
                } else if line.contains("NOOP") {
                    format!("* 1 EXISTS\r\n{tag} OK Still unchanged\r\n")
                } else if line.contains("IDLE") {
                    if mode == "rejected" {
                        reader
                            .get_mut()
                            .write_all(format!("{tag} NO IDLE disabled\r\n").as_bytes())
                            .unwrap();
                        break;
                    }
                    reader.get_mut().write_all(b"+ idling\r\n").unwrap();
                    if mode == "disconnected" {
                        break;
                    }
                    if mode == "keepalive" && cycles == 0 {
                        for _ in 0..8 {
                            reader.get_mut().write_all(b"* OK Still here\r\n").unwrap();
                            std::thread::sleep(Duration::from_millis(10));
                        }
                    } else {
                        reader
                            .get_mut()
                            .write_all(match cycles {
                                0 => b"* 1 EXISTS\r\n" as &[u8],
                                1 if mode != "keepalive" => b"* OK Still here\r\n* 0 RECENT\r\n",
                                _ => b"* 2 EXISTS\r\n",
                            })
                            .unwrap();
                    }
                    let mut done = String::new();
                    if reader.read_line(&mut done).unwrap_or(0) == 0 {
                        break;
                    }
                    assert_eq!(done, "DONE\r\n");
                    commands.push("DONE".into());
                    cycles += 1;
                    format!("{tag} OK Idle completed\r\n")
                } else {
                    panic!("unexpected command: {line}")
                };
                if reader.get_mut().write_all(response.as_bytes()).is_err() {
                    break;
                }
            }
            commands
        });
        let socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(2)))
            .unwrap();
        let control = Arc::new(ConnectionControl::default());
        control.attach(&socket).unwrap();
        let activity = Arc::new(Mutex::new(MailboxActivity::default()));
        let mut client = imap::Client::new(ObservedStream::new(socket, activity.clone()));
        client.read_greeting().unwrap();
        let mut session = client.login("test", "test").map_err(|(e, _)| e).unwrap();
        let changes = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let notified = changes.clone();
        let cancelled = control.clone();
        let result = watch_session(
            &mut session,
            &activity,
            &control,
            || {},
            move |_signal, _session| {
                if notified.fetch_add(1, std::sync::atomic::Ordering::SeqCst) == 1 {
                    cancelled.stop();
                }
                Ok(())
            },
            || Duration::from_secs(60 * 60),
            if mode == "keepalive" {
                Duration::from_millis(25)
            } else {
                Duration::from_secs(1)
            },
        );
        control.stop();
        drop(session);
        (
            result,
            changes.load(std::sync::atomic::Ordering::SeqCst),
            server.join().unwrap(),
        )
    }
    #[test]
    fn idle_push_queues_catchup_and_new_mail_but_ignores_repeated_counts_and_keepalives() {
        let (result, changes, commands) = idle_round("notifications");
        assert_eq!(result.unwrap(), WatchOutcome::Stopped);
        assert_eq!(changes, 2);
        assert_eq!(commands.iter().filter(|c| c.ends_with("IDLE")).count(), 3);
        assert_eq!(commands.iter().filter(|c| *c == "DONE").count(), 3);
    }
    #[test]
    fn parse_envelope_fetch_extracts_subject_sender_date_and_size() {
        let header = b"Subject: =?UTF-8?B?6ZmE5Lu25rWL6K+V?=\r\nFrom: Alice <alice@example.com>\r\nDate: Fri, 27 Nov 2026 09:00:00 +0800\r\n\r\n";
        let mut response = format!(
            "* 1 FETCH (UID 42 RFC822.SIZE 12582912 INTERNALDATE \"27-Nov-2026 09:00:00 +0800\" BODY[HEADER.FIELDS (Subject From Date)] {{{}}}\r\n",
            header.len()
        )
        .into_bytes();
        response.extend_from_slice(header);
        response.extend_from_slice(b")\r\n");
        let env = parse_envelope_fetch(&response, 42).unwrap();
        assert_eq!(env.subject, "附件测试");
        assert_eq!(env.sender, "Alice <alice@example.com>");
        assert_eq!(env.size, Some(12_582_912));
        assert!(env.date.starts_with("2026-11-27"));
    }

    #[test]
    fn sync_records_failed_uid_and_skips_it_once_bypassed() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().to_path_buf()).unwrap();
        let a = crate::tests::account();
        store.save_account(&a).unwrap();

        // First round: UID 20 returns no body -> records sync_failure.
        let bad_script = b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Caps\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* 2 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK Opened\r\n* SEARCH 10 20\r\na5 OK Searched\r\n* 2 FETCH (UID 20 FLAGS ())\r\na6 OK Empty body\r\n".to_vec();
        let bad_stream = ImapTranscript {
            responses: Cursor::new(bad_script),
            commands: Arc::new(Mutex::new(Vec::new())),
        };
        let mut session = imap::Client::new(bad_stream).login("a", "b").unwrap();
        let err = sync_imap(&store, &a, &mut session).unwrap_err();
        assert!(err.contains("UID 20"));
        assert!(err.contains("邮件收取异常"));
        let failures = store.sync_failures().unwrap();
        assert_eq!(failures.len(), 1);
        assert_eq!(failures[0].uid, 20);
        assert_eq!(failures[0].status, "failed");

        // User skips UID 20 -> next round downloads UID 10 cleanly without retrying UID 20.
        store
            .set_sync_failure_status(&a.id, "INBOX", "7:20", "skipped")
            .unwrap();
        let raw = crate::tests::raw();
        let mut ok_script = format!(
            "a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Caps\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* 2 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK Opened\r\n* SEARCH 10 20\r\na5 OK Searched\r\n* 1 FETCH (UID 10 FLAGS () RFC822.SIZE {} BODY[] {{{}}}\r\n",
            raw.len(),
            raw.len()
        )
        .into_bytes();
        ok_script.extend_from_slice(&raw);
        ok_script.extend_from_slice(b")\r\na6 OK Fetched\r\n");
        let written = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(ok_script),
            commands: written.clone(),
        };
        let mut session = imap::Client::new(stream).login("a", "b").unwrap();
        assert_eq!(sync_imap(&store, &a, &mut session).unwrap(), 1);
        let commands = String::from_utf8_lossy(&written.lock().unwrap()).into_owned();
        assert!(commands.contains("UID FETCH 10"));
        assert!(!commands.contains("UID FETCH 20"));
    }

    #[test]
    fn tencent_post_login_capability_trailing_space_keeps_connection_usable_for_idle() {
        let (result, changes, commands) = idle_round("trailing-space");
        assert_eq!(result.unwrap(), WatchOutcome::Stopped);
        assert_eq!(changes, 2);
        assert!(commands.iter().any(|c| c.ends_with("IDLE")));
    }
    #[test]
    fn idle_capability_is_required_and_server_rejection_or_disconnect_is_recoverable() {
        let (result, changes, commands) = idle_round("unsupported");
        assert_eq!(result.unwrap(), WatchOutcome::Unsupported);
        assert_eq!(changes, 0);
        assert!(!commands.iter().any(|c| c.ends_with("IDLE")));
        for mode in ["rejected", "disconnected"] {
            assert!(idle_round(mode).0.is_err());
        }
    }
    #[test]
    fn idle_renewal_uses_a_deadline_even_if_server_sends_periodic_keepalive_lines() {
        let (result, changes, commands) = idle_round("keepalive");
        assert_eq!(result.unwrap(), WatchOutcome::Stopped);
        assert_eq!(changes, 2);
        assert_eq!(commands.iter().filter(|c| c.ends_with("IDLE")).count(), 2);
    }
    #[test]
    fn quiet_idle_refreshes_stale_selection_and_detects_uid_changes_without_count_changes() {
        for change in ["count", "uidnext", "uidvalidity"] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(3)))
                    .unwrap();
                let mut peer = BufReader::new(socket);
                peer.get_mut().write_all(b"* OK Fixture\r\n").unwrap();
                let mut commands = Vec::new();
                let mut examinations = 0;
                let mut idle_tag = String::new();
                loop {
                    let mut line = String::new();
                    if peer.read_line(&mut line).unwrap_or(0) == 0 {
                        break;
                    }
                    commands.push(line.trim().to_owned());
                    let tag = line.split_whitespace().next().unwrap();
                    let response = if line.contains("LOGIN") {
                        format!("{tag} OK Login\r\n")
                    } else if line.contains("CAPABILITY") {
                        format!("* CAPABILITY IMAP4rev1 IDLE\r\n{tag} OK Caps\r\n")
                    } else if line.contains("EXAMINE") {
                        examinations += 1;
                        // Only the third fresh selection reveals the change.
                        // NOOP deliberately returns no unsolicited metadata.
                        let changed = examinations >= 3;
                        let count = if changed && change == "count" { 2 } else { 1 };
                        let next = if changed && change == "uidnext" { 3 } else { 2 };
                        let validity = if changed && change == "uidvalidity" {
                            8
                        } else {
                            7
                        };
                        format!("* {count} EXISTS\r\n* OK [UIDNEXT {next}] Next\r\n* OK [UIDVALIDITY {validity}] Valid\r\n{tag} OK [READ-ONLY] Opened\r\n")
                    } else if line.contains("NOOP") {
                        format!("{tag} OK Alive\r\n")
                    } else if line.contains("IDLE") {
                        idle_tag = tag.to_owned();
                        "+ idling\r\n".into()
                    } else if line == "DONE\r\n" {
                        format!("{idle_tag} OK Done\r\n")
                    } else {
                        panic!("unexpected command: {line}");
                    };
                    if peer.get_mut().write_all(response.as_bytes()).is_err() {
                        break;
                    }
                }
                commands
            });
            let socket = TcpStream::connect(address).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let control = Arc::new(ConnectionControl::default());
            control.attach(&socket).unwrap();
            let activity = Arc::new(Mutex::new(MailboxActivity::default()));
            let mut client = imap::Client::new(ObservedStream::new(socket, activity.clone()));
            client.read_greeting().unwrap();
            let mut session = client
                .login("fixture", "fixture-only")
                .map_err(|(e, _)| e)
                .unwrap();
            let (tx, rx) = std::sync::mpsc::channel();
            let stopped = control.clone();
            let cancelled = control.clone();
            let thread = std::thread::spawn(move || {
                let result = watch_session(
                    &mut session,
                    &activity,
                    &stopped,
                    || {},
                    move |signal, _session| {
                        let _ = tx.send(signal);
                        if signal == WatchSignal::RefreshChanged {
                            cancelled.stop();
                        }
                        Ok(())
                    },
                    || Duration::from_secs(60 * 60),
                    Duration::from_millis(20),
                );
                drop(session);
                result
            });
            assert_eq!(
                rx.recv_timeout(Duration::from_secs(2)).unwrap(),
                WatchSignal::CatchUp
            );
            let signal = rx.recv_timeout(Duration::from_secs(2));
            control.stop();
            let result = thread.join().unwrap();
            let commands = server.join().unwrap();
            assert_eq!(signal.unwrap(), WatchSignal::RefreshChanged, "{change}");
            assert_eq!(result.unwrap(), WatchOutcome::Stopped);
            assert_eq!(commands.iter().filter(|c| c.contains("LOGIN")).count(), 1);
            assert_eq!(commands.iter().filter(|c| c.contains("EXAMINE")).count(), 3);
            assert_eq!(commands.iter().filter(|c| c.ends_with("NOOP")).count(), 0);
            assert!(!commands
                .iter()
                .any(|c| ["FETCH", "STORE", "SELECT ", "EXPUNGE", "LOGOUT"]
                    .iter()
                    .any(|s| c.contains(s))));
        }
    }
    #[test]
    fn rejected_readonly_refresh_discards_the_session_instead_of_reusing_it() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            let mut peer = BufReader::new(socket);
            peer.get_mut().write_all(b"* OK Fixture\r\n").unwrap();
            let mut commands = Vec::new();
            let mut examinations = 0;
            loop {
                let mut line = String::new();
                if peer.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                commands.push(line.trim().to_owned());
                let tag = line.split_whitespace().next().unwrap();
                let response = if line.contains("LOGIN") {
                    format!("{tag} OK Login\r\n")
                } else if line.contains("CAPABILITY") {
                    format!("* CAPABILITY IMAP4rev1 IDLE\r\n{tag} OK Caps\r\n")
                } else if line.contains("EXAMINE") {
                    examinations += 1;
                    if examinations == 1 {
                        format!("* 1 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\n{tag} OK Opened\r\n")
                    } else {
                        // The catch-up snapshot cannot be re-read: the session
                        // must be abandoned instead of reused for listening.
                        format!("{tag} NO Rejected\r\n")
                    }
                } else {
                    panic!("unexpected command: {line}");
                };
                if peer.get_mut().write_all(response.as_bytes()).is_err() {
                    break;
                }
            }
            commands
        });
        let socket = TcpStream::connect(address).unwrap();
        socket
            .set_read_timeout(Some(Duration::from_secs(3)))
            .unwrap();
        let control = Arc::new(ConnectionControl::default());
        control.attach(&socket).unwrap();
        let activity = Arc::new(Mutex::new(MailboxActivity::default()));
        let mut client = imap::Client::new(ObservedStream::new(socket, activity.clone()));
        client.read_greeting().unwrap();
        let mut session = client
            .login("fixture", "fixture-only")
            .map_err(|(e, _)| e)
            .unwrap();
        let result = watch_session(
            &mut session,
            &activity,
            &control,
            || {},
            |_, _| Ok(()),
            || Duration::from_secs(60 * 60),
            Duration::from_secs(1),
        );
        control.stop();
        drop(session);
        let commands = server.join().unwrap();
        assert!(result.unwrap_err().contains("实时连接补查失败"));
        assert_eq!(commands.iter().filter(|c| c.contains("EXAMINE")).count(), 2);
        assert!(!commands.iter().any(|c| c.ends_with("IDLE")));
    }
    #[test]
    fn push_download_runs_on_the_listening_connection_after_done_ack() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let socket = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        let control = Arc::new(ConnectionControl::default());
        control.attach(&socket).unwrap();
        let server = std::thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut reader = BufReader::new(socket);
            reader.get_mut().write_all(b"* OK Test IMAP\r\n").unwrap();
            let mut commands = Vec::new();
            loop {
                let mut line = String::new();
                if reader.read_line(&mut line).unwrap_or(0) == 0 {
                    break;
                }
                commands.push(line.trim().to_owned());
                let tag = line.split_whitespace().next().unwrap();
                let response = if line.contains("LOGIN") {
                    format!("{tag} OK Login\r\n")
                } else if line.contains("CAPABILITY") {
                    format!("* CAPABILITY IMAP4rev1 IDLE\r\n{tag} OK Caps\r\n")
                } else if line.contains("EXAMINE") {
                    format!("* 1 EXISTS\r\n{tag} OK [READ-ONLY] Open\r\n")
                } else if line.contains("IDLE") {
                    reader
                        .get_mut()
                        .write_all(b"+ idling\r\n* 2 EXISTS\r\n")
                        .unwrap();
                    let mut done = String::new();
                    reader.read_line(&mut done).unwrap();
                    assert_eq!(done, "DONE\r\n");
                    commands.push("DONE".into());
                    // The inbox download must wait for this acknowledgement
                    // and then use this very connection.
                    format!("{tag} OK Done\r\n")
                } else if line.contains("NOOP") {
                    format!("{tag} OK Alive\r\n")
                } else {
                    panic!("Unexpected command: {line}");
                };
                if reader.get_mut().write_all(response.as_bytes()).is_err() {
                    break;
                }
            }
            commands
        });
        let activity = Arc::new(Mutex::new(MailboxActivity::default()));
        let signals = Arc::new(Mutex::new(Vec::new()));
        let received = signals.clone();
        let cancelled = control.clone();
        let mut client = imap::Client::new(ObservedStream::new(socket, activity.clone()));
        client.read_greeting().unwrap();
        let mut session = client.login("test", "test").map_err(|(e, _)| e).unwrap();
        let result = watch_session(
            &mut session,
            &activity,
            &control,
            || {},
            move |signal, session| {
                received.lock().unwrap().push(signal);
                if signal == WatchSignal::CatchUp {
                    return Ok(());
                }
                assert_eq!(signal, WatchSignal::MailboxChanged);
                session.noop().map_err(err)?;
                cancelled.stop();
                Ok(())
            },
            || Duration::from_secs(60 * 60),
            Duration::from_secs(1),
        );
        control.stop();
        let commands = server.join().unwrap();
        assert_eq!(result.unwrap(), WatchOutcome::Stopped);
        assert_eq!(
            *signals.lock().unwrap(),
            vec![WatchSignal::CatchUp, WatchSignal::MailboxChanged]
        );
        let done = commands.iter().position(|c| c == "DONE").unwrap();
        let noop = commands.iter().position(|c| c.ends_with("NOOP")).unwrap();
        assert!(
            done < noop,
            "download must follow the DONE ack: {commands:?}"
        );
        assert_eq!(commands.iter().filter(|c| c.contains("LOGIN")).count(), 1);
    }
    #[test]
    fn starttls_never_returns_a_plain_connection_after_rejection() {
        for accepted in [true, false] {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                let mut reader = BufReader::new(socket);
                reader
                    .get_mut()
                    .write_all(b"* OK [CAPABILITY IMAP4rev1 STARTTLS] Server ready\r\n")
                    .unwrap();
                let mut command = String::new();
                reader.read_line(&mut command).unwrap();
                assert_eq!(command, "yxTLS STARTTLS\r\n");
                reader
                    .get_mut()
                    .write_all(if accepted {
                        b"yxTLS OK Begin TLS\r\n"
                    } else {
                        b"yxTLS NO Denied\r\n"
                    })
                    .unwrap();
            });
            assert_eq!(
                prepare_starttls(TcpStream::connect(address).unwrap()).is_ok(),
                accepted
            );
            server.join().unwrap();
        }
    }

    #[derive(Debug)]
    struct ImapTranscript {
        responses: Cursor<Vec<u8>>,
        commands: Arc<Mutex<Vec<u8>>>,
    }
    impl Read for ImapTranscript {
        fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
            self.responses.read(buf)
        }
    }
    impl Write for ImapTranscript {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.commands.lock().unwrap().extend_from_slice(buf);
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn netease_id_response_keeps_the_session_ready_for_mailbox_access() {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(
                b"a1 OK Login\r\n* CAPABILITY IMAP4rev1 ID\r\na1 OK Caps\r\n* ID (\"name\" \"Coremail Imap\" \"vendor\" \"Mailtech\")\r\na2 OK ID completed\r\n* 16 EXISTS\r\n* OK [UIDVALIDITY 7] UIDs valid\r\na3 OK [READ-ONLY] Opened\r\n"
                    .to_vec(),
            ),
            commands: commands.clone(),
        };
        let mut session = {
            let mut client = imap::Client::new(stream);
            client.read_greeting().unwrap();
            client.login("fixture", "fixture-only").unwrap()
        };
        session
            .run_command_and_check_ok("ID (\"name\" \"Anser\" \"version\" \"0.1.50\")")
            .unwrap();
        let response = session
            .run_command_and_read_response("EXAMINE \"INBOX\"")
            .unwrap();
        assert!(String::from_utf8_lossy(&response).contains("16 EXISTS"));
        let written = String::from_utf8_lossy(&commands.lock().unwrap()).into_owned();
        assert!(written.contains("a2 ID "));
        assert!(written.contains("a3 EXAMINE "));
        assert!(!written.contains("a4 "));
    }

    #[test]
    fn unexpected_tagged_completion_returns_an_error_without_reusing_the_stream() {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(
                b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na1 OK Caps\r\na3 NO Unexpected prior completion\r\na4 OK Must not be consumed\r\n"
                    .to_vec(),
            ),
            commands: commands.clone(),
        };
        let mut client = imap::Client::new(stream);
        client.read_greeting().unwrap();
        let mut session = client.login("fixture", "fixture-only").unwrap();
        let error = session.run_command_and_check_ok("NOOP").unwrap_err();
        assert!(matches!(
            error,
            imap::error::Error::Parse(imap::error::ParseError::Unexpected(_))
        ));
        assert_eq!(
            imap_error(error),
            "IMAP 服务器返回了与当前命令不匹配的回执，连接已丢弃；请重试，若仍失败请检查代理或服务器兼容性"
        );
        let written = String::from_utf8_lossy(&commands.lock().unwrap()).into_owned();
        assert_eq!(written.matches(" NOOP\r\n").count(), 1);
        assert!(!written.contains("a4"));
    }

    fn flag_round(
        responses: &[u8],
        remote: &str,
        action: &str,
        value: bool,
    ) -> (std::result::Result<(), crate::operations::Failure>, String) {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(responses.to_vec()),
            commands: commands.clone(),
        };
        let mut session = imap::Client::new(stream)
            .login("fixture", "fixture-only")
            .unwrap();
        let op = crate::operations::Operation {
            id: "fixture".into(),
            account_id: "fixture".into(),
            account_email: "fixture@example.com".into(),
            mail_id: "fixture".into(),
            subject: "fixture".into(),
            folder: "INBOX".into(),
            remote_id: remote.into(),
            action: action.into(),
            value,
            identity: String::new(),
            revision: 1,
            status: "queued".into(),
            attempts: 0,
            error: String::new(),
            updated_at: 0,
        };
        let result = apply_flag_session(&mut session, &op);
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        (result, written)
    }
    const FLAG_SELECT: &str = "a1 OK Login\r\n* 1 EXISTS\r\n* OK [UIDVALIDITY 7] valid\r\na2 OK [READ-WRITE] Selected\r\n";
    #[test]
    fn flag_store_is_uid_scoped_additive_and_confirmed_without_expunge() {
        for (action, name, value, initial, final_flags) in [
            ("read", "\\Seen", true, "\\Flagged", "\\Seen \\Flagged"),
            ("star", "\\Flagged", false, "\\Seen \\Flagged", "\\Seen"),
        ] {
            let text=format!("{FLAG_SELECT}* 1 FETCH (UID 12 FLAGS ({initial}))\r\na3 OK Fetch\r\na4 OK Stored\r\n* 1 FETCH (UID 12 FLAGS ({final_flags}))\r\na5 OK Confirmed\r\n");
            let (result, written) = flag_round(text.as_bytes(), "7:12", action, value);
            assert!(result.is_ok());
            assert!(written.contains("a2 SELECT \"INBOX\""));
            assert!(written.contains(&format!(
                "UID STORE 12 {}FLAGS.SILENT ({name})",
                if value { "+" } else { "-" }
            )));
            assert_eq!(written.matches("UID FETCH 12 (UID FLAGS)").count(), 2);
            assert!(!written.contains("CLOSE"));
            assert!(!written.contains("EXPUNGE"));
            assert!(!written.contains("STATUS"));
        }
    }
    #[test]
    fn flags_already_matching_are_safe_after_an_uncertain_write() {
        let text = format!("{FLAG_SELECT}* 1 FETCH (UID 12 FLAGS (\\Seen))\r\na3 OK Fetch\r\n");
        let (result, written) = flag_round(text.as_bytes(), "7:12", "read", true);
        assert!(result.is_ok());
        assert!(!written.contains("STORE"));
    }
    #[test]
    fn namespace_rollover_absent_namespace_and_missing_uid_never_write() {
        for text in [
            FLAG_SELECT.replace("UIDVALIDITY 7", "UIDVALIDITY 8"),
            FLAG_SELECT.replace("* OK [UIDVALIDITY 7] valid\r\n", ""),
            format!("{FLAG_SELECT}a3 OK No mail\r\n"),
        ] {
            let (result, written) = flag_round(text.as_bytes(), "7:12", "read", true);
            assert!(matches!(
                result,
                Err(crate::operations::Failure::Blocked(_))
            ));
            assert!(!written.contains("STORE"));
        }
    }
    #[test]
    fn denied_flags_ignored_store_and_dropped_response_do_not_report_success() {
        let before = format!("{FLAG_SELECT}* 1 FETCH (UID 12 FLAGS ())\r\na3 OK Fetch\r\n");
        for (tail, retry) in [
            ("a4 NO readonly\r\n", false),
            (
                "a4 OK Stored\r\n* 1 FETCH (UID 12 FLAGS ())\r\na5 OK Ignored\r\n",
                false,
            ),
            ("", true),
        ] {
            let (result, _) =
                flag_round(format!("{before}{tail}").as_bytes(), "7:12", "read", true);
            assert!(matches!(result, Err(crate::operations::Failure::Retry(_))) == retry);
            assert!(result.is_err());
        }
        let denied =
            FLAG_SELECT.replace("a2 OK", "* OK [PERMANENTFLAGS (\\Flagged)] flags\r\na2 OK");
        let (result, written) = flag_round(denied.as_bytes(), "7:12", "read", true);
        assert!(result.is_err());
        assert!(!written.contains("STORE"));
    }
    #[test]
    fn content_namespaces_verify_original_mime_before_modifying_flags() {
        let mime = b"Subject: fixture\r\n\r\nOriginal body";
        let hash = archive::digest(mime);
        let mut responses = FLAG_SELECT.as_bytes().to_vec();
        responses.extend_from_slice(
            format!("* 1 FETCH (UID 12 BODY[] {{{}}}\r\n", mime.len()).as_bytes(),
        );
        responses.extend_from_slice(mime);
        responses.extend_from_slice(b")\r\na3 OK Original\r\n* 1 FETCH (UID 12 FLAGS ())\r\na4 OK Fetch\r\na5 OK Stored\r\n* 1 FETCH (UID 12 FLAGS (\\Seen))\r\na6 OK Confirmed\r\n");
        let (result, written) = flag_round(&responses, &format!("content:12:{hash}"), "read", true);
        assert!(result.is_ok());
        assert!(written.find("BODY.PEEK[]").unwrap() < written.find("STORE").unwrap());
        let wrong_hash = archive::digest(b"other mail");
        let end = responses
            .windows(b"* 1 FETCH (UID 12 FLAGS".len())
            .position(|w| w == b"* 1 FETCH (UID 12 FLAGS")
            .unwrap();
        responses.truncate(end);
        responses
            .extend_from_slice(b"* 1 FETCH (UID 12 BODY[HEADER] {0}\r\n)\r\na4 OK Headers\r\n");
        let (result, written) = flag_round(
            &responses,
            &format!("content:12:{wrong_hash}"),
            "read",
            true,
        );
        assert!(matches!(
            result,
            Err(crate::operations::Failure::Blocked(_))
        ));
        assert!(!written.contains("STORE"));
    }

    #[test]
    fn online_content_identity_can_match_headers_without_matching_the_full_body() {
        let header = b"Subject: fixture\r\n\r\n";
        let raw = b"Subject: fixture\r\n\r\nOriginal body";
        let mut responses = FLAG_SELECT.as_bytes().to_vec();
        responses.extend_from_slice(
            format!("* 1 FETCH (UID 12 BODY[] {{{}}}\r\n", raw.len()).as_bytes(),
        );
        responses.extend_from_slice(raw);
        responses.extend_from_slice(
            format!(
                ")\r\na3 OK Original\r\n* 1 FETCH (UID 12 BODY[HEADER] {{{}}}\r\n",
                header.len()
            )
            .as_bytes(),
        );
        responses.extend_from_slice(header);
        responses.extend_from_slice(b")\r\na4 OK Headers\r\n* 1 FETCH (UID 12 FLAGS ())\r\na5 OK Fetch\r\na6 OK Stored\r\n* 1 FETCH (UID 12 FLAGS (\\Flagged))\r\na7 OK Confirmed\r\n");
        let (result, written) = flag_round(
            &responses,
            &format!("content:12:{}", archive::digest(header)),
            "star",
            true,
        );
        assert!(result.is_ok());
        assert!(written.contains("BODY.PEEK[HEADER]"));
        assert!(written.contains("+FLAGS.SILENT (\\Flagged)"));
    }
    fn discovery_round(responses: &[u8]) -> (Result<Vec<RemoteFolder>>, String) {
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(responses.to_vec()),
            commands: commands.clone(),
        };
        let mut session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .unwrap();
        let result = discover_remote_folders("test-account", &mut session);
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        (result, written)
    }
    #[test]
    fn provider_grouping_roots_are_not_selected_and_old_sources_stay_isolated() {
        for host in ["imap.qq.com", "imap.exmail.qq.com", "imap.gmail.com"] {
            let temp = tempfile::tempdir().unwrap();
            let store = Store::new(temp.path().into()).unwrap();
            let mut account = crate::tests::account();
            account.incoming_host = host.into();
            store.save_account(&account).unwrap();
            let root = if host == "imap.gmail.com" {
                "[Gmail]"
            } else {
                "&UXZO1mWHTvZZOQ-"
            };
            let child = format!("{root}/Archive");
            store
                .ingest(&account, root, "7:12", &crate::tests::raw(), false)
                .unwrap();
            store
                .isolate_folder(&account, root, INCONSISTENT_SELECTION, &Default::default())
                .unwrap();
            let commands = Arc::new(Mutex::new(Vec::new()));
            // Even a faulty LIST that marks the grouping root selectable must
            // not lead to EXAMINE/SEARCH of that root or trust restoration.
            let responses = format!("a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"INBOX\"\r\n* LIST () \"/\" \"{root}\"\r\n* LIST () \"/\" \"{child}\"\r\na3 OK Listed\r\n* 0 EXISTS\r\na4 OK [READ-ONLY] Opened\r\n* SEARCH\r\na5 OK Searched\r\n* 0 EXISTS\r\na6 OK [READ-ONLY] Opened\r\n* SEARCH\r\na7 OK Searched\r\n");
            let stream = ImapTranscript {
                responses: Cursor::new(responses.into_bytes()),
                commands: commands.clone(),
            };
            let mut session = imap::Client::new(stream)
                .login("test", "fixture-only")
                .unwrap();
            assert_eq!(sync_imap(&store, &account, &mut session).unwrap(), 0);
            let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
            assert!(!written.contains(&format!("EXAMINE \"{root}\"")));
            assert!(written.contains(&format!("EXAMINE \"{child}\"")));
            assert_eq!(written.matches("UID SEARCH ALL").count(), 2);
            assert!(store
                .folder_isolated_reason(&account.id, root)
                .unwrap()
                .is_some());
            assert!(store.has_source(&account.id, root, "7:12").unwrap());
            assert_eq!(
                store.snapshot(&crate::tests::query()).unwrap().stats.saved,
                1
            );
            assert!(
                !store
                    .remote_folders(Some(&account.id))
                    .unwrap()
                    .iter()
                    .find(|folder| folder.name == root)
                    .unwrap()
                    .selectable
            );
        }
    }
    #[test]
    fn missing_selection_metadata_cannot_publish_stale_folder_sources() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        store
            .ingest(&account, "Parent", "7:12", &crate::tests::raw(), false)
            .unwrap();
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream=ImapTranscript {
            responses:Cursor::new(b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"INBOX\"\r\n* LIST () \"/\" \"Parent\"\r\n* LIST () \"/\" \"Z-Archive\"\r\na3 OK Listed\r\n* 0 EXISTS\r\na4 OK [READ-ONLY] Opened\r\n* SEARCH\r\na5 OK Searched\r\na6 OK Opened\r\n* 0 EXISTS\r\na7 OK [READ-ONLY] Opened\r\n* SEARCH\r\na8 OK Searched\r\n".to_vec()), commands:commands.clone(),
        };
        let mut session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .unwrap();
        assert!(sync_imap(&store, &account, &mut session)
            .unwrap_err()
            .contains("无法确认目录已打开"));
        assert!(store.has_source(&account.id, "Parent", "7:12").unwrap());
        assert_eq!(
            store.snapshot(&crate::tests::query()).unwrap().stats.saved,
            1
        );
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        assert_eq!(written.matches("UID SEARCH ALL").count(), 2);
        assert!(written.contains("EXAMINE \"Z-Archive\""));
        assert!(
            !written.contains("FETCH") && !written.contains("STORE") && !written.contains("CLOSE")
        );
    }

    #[test]
    fn uid_search_failure_is_exported_without_raw_response_or_follow_up_commands() {
        for (response, expected_message, expected_detail, expected_shape) in [
            (
                "* SEARCH 71234567  82345678 private@example.invalid\r\na5 OK Searched\r\n",
                "Unable to parse status response",
                "phase=Response reason=invalid-response",
                "*␠SEARCH␠<n>␠␠<n>␠<text>\\r\\n",
            ),
            (
                "* SEARCH 71234567\r\na5 OK\r\n",
                "Unable to parse status response",
                "phase=Response reason=invalid-response",
                "*␠SEARCH␠<n>\\r\\n<text>␠OK\\r\\n",
            ),
            (
                "* SEARCH 71234567\r\n* CAPABILITY IMAP4rev1\r\na5 OK Searched\r\n",
                "Encountered unexpected parse response",
                "phase=Results reason=unexpected-result",
                "*␠SEARCH␠<n>\\r\\n*␠CAPABILITY␠<text>\\r\\n",
            ),
            (
                "* SEARCH 71234567\r\na99 OK Searched\r\n",
                "Encountered unexpected parse response",
                "phase=Response reason=tag-mismatch",
                "*␠SEARCH␠<n>\\r\\n<text>␠OK␠<text>\\r\\n",
            ),
            (
                "* SEARCH 71234567\r\na5 NO [UNAVAILABLE] private@example.invalid\r\n",
                "No Response:",
                "phase=Response reason=server-NO",
                "<text>␠NO␠[UNAVAILABLE]␠<text>\\r\\n",
            ),
            (
                "* SEARCH 71234567\r\n",
                "Connection Lost",
                "phase=Response reason=connection-lost",
                "*␠SEARCH␠<n>\\r\\n",
            ),
        ] {
            let temp = tempfile::tempdir().unwrap();
            let store = Store::new(temp.path().into()).unwrap();
            let account = crate::tests::account();
            store.save_account(&account).unwrap();
            let commands = Arc::new(Mutex::new(Vec::new()));
            let mut session = imap::Client::new(ImapTranscript {
                responses: Cursor::new(format!(
                    "a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Caps\r\n* LIST () \"/\" \"INBOX\"\r\n* LIST () \"/\" \"Archive\"\r\na3 OK Listed\r\n* 1 EXISTS\r\n* OK [UIDVALIDITY 98765432] Valid\r\n* OK [UIDNEXT 88776655] Next\r\na4 OK Opened\r\n{response}"
                ).into_bytes()),
                commands: commands.clone(),
            })
            .login("test", "fixture-only")
            .unwrap();

            let error = sync_imap(&store, &account, &mut session).unwrap_err();
            assert!(error.contains("查询邮件 UID失败"), "{error}");
            assert!(error.contains(expected_message), "{error}");
            let report = crate::diagnostics::build_report(&store).unwrap();
            let diagnostic = report
                .lines()
                .find(|line| line.contains("[WARN] [imap] UID SEARCH ALL"))
                .expect("UID query diagnostics must appear in the export");
            assert!(diagnostic.contains("folder=INBOX scope=sweep EXAMINE=OK exists=1 uidNextPresent=true uidValidityPresent=true"));
            assert!(diagnostic.contains(expected_detail), "{diagnostic}");
            assert!(diagnostic.contains(expected_shape), "{diagnostic}");
            if response.starts_with("* SEARCH 71234567\r\n") {
                assert!(diagnostic.contains("frameOffset=19 "), "{diagnostic}");
            }
            for private_value in [
                "71234567",
                "82345678",
                "98765432",
                "88776655",
                "private@example.invalid",
                "fixture-only",
                "a99",
            ] {
                assert!(!report.contains(private_value));
            }
            let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
            assert!(written.ends_with("a5 UID SEARCH ALL\r\n"));
        }
    }

    #[test]
    fn zero_exists_with_uids_is_rejected_but_a_new_unsolicited_exists_is_accepted() {
        for arrived in [false, true] {
            let temp = tempfile::tempdir().unwrap();
            let store = Store::new(temp.path().into()).unwrap();
            let account = crate::tests::account();
            store.save_account(&account).unwrap();
            let commands = Arc::new(Mutex::new(Vec::new()));
            let mut responses=b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* 0 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK [READ-ONLY] Opened\r\n".to_vec();
            if arrived {
                responses.extend_from_slice(b"* 1 EXISTS\r\n");
            }
            responses.extend_from_slice(b"* SEARCH 12\r\na5 OK Searched\r\n");
            let raw = crate::tests::raw();
            responses.extend(
                format!("* 1 FETCH (UID 12 FLAGS () BODY[] {{{}}}\r\n", raw.len()).as_bytes(),
            );
            responses.extend(&raw);
            responses.extend_from_slice(b")\r\na6 OK Fetched\r\n");
            let mut session = imap::Client::new(ImapTranscript {
                responses: Cursor::new(responses),
                commands: commands.clone(),
            })
            .login("test", "fixture-only")
            .unwrap();
            let result = sync_imap(&store, &account, &mut session);
            if arrived {
                assert_eq!(result.unwrap(), 1);
            } else {
                assert!(result.unwrap_err().contains("目录响应相互矛盾"));
            }
            let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
            assert_eq!(written.contains("UID FETCH"), arrived);
            assert_eq!(
                store.has_source(&account.id, "INBOX", "7:12").unwrap(),
                arrived
            );
        }
    }

    #[test]
    fn independent_selection_probe_reads_only_and_rejects_empty_search_leakage() {
        for (events, expected_reason, expected_count) in [
            ("* SEARCH 12 13\r\na3 OK Searched\r\n", true, 2),
            (
                "* 2 EXISTS\r\n* SEARCH 12 13\r\na3 OK Searched\r\n",
                false,
                2,
            ),
            ("* SEARCH\r\na3 OK Searched\r\n", false, 0),
        ] {
            let commands = Arc::new(Mutex::new(Vec::new()));
            let response =
                format!("a1 OK Login\r\n* 0 EXISTS\r\na2 OK [READ-ONLY] Opened\r\n{events}");
            let stream = ImapTranscript {
                responses: Cursor::new(response.into_bytes()),
                commands: commands.clone(),
            };
            let mut session = imap::Client::new(stream)
                .login("test", "fixture-only")
                .unwrap();
            let (evidence, ids, reason) = inspect_selection(&mut session, "Container").unwrap();
            assert_eq!(reason.is_some(), expected_reason);
            assert_eq!(ids.len(), expected_count);
            assert_eq!(evidence.uid_count, Some(expected_count));
            let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
            assert!(written.contains("EXAMINE \"Container\""));
            assert!(written.contains("UID SEARCH ALL"));
            for forbidden in [" FETCH ", " STORE ", "COPY", " MOVE ", "EXPUNGE", "CLOSE"] {
                assert!(!written.contains(forbidden));
            }
        }
    }

    #[test]
    fn fresh_selection_rejections_keep_quarantine_without_fetch_or_writes() {
        for response in [
            "a1 OK Login\r\n* 0 EXISTS\r\na2 OK [READ-ONLY] Opened\r\na3 NO Need to SELECT first!\r\n",
            "a1 OK Login\r\na2 NO Folder not exist!\r\n",
        ] {
            let commands=Arc::new(Mutex::new(Vec::new()));let stream=ImapTranscript{responses:Cursor::new(response.as_bytes().to_vec()),commands:commands.clone()};
            let mut session=imap::Client::new(stream).login("test","fixture-only").unwrap();let (evidence,ids,reason)=inspect_selection(&mut session,"Container").unwrap();
            assert!(ids.is_empty());assert!(evidence.uid_count.is_none());assert!(reason.unwrap().contains("本地存档保留"));
            let written=String::from_utf8(commands.lock().unwrap().clone()).unwrap();for forbidden in ["FETCH","STORE","COPY","MOVE","EXPUNGE"] {assert!(!written.contains(forbidden));}
        }
    }

    #[test]
    fn recovered_directory_refetches_identity_before_resuming_current_intents() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::account();
        store.save_account(&a).unwrap();
        let raw = crate::tests::raw();
        store.ingest(&a, "INBOX", "7:12", &raw, false).unwrap();
        let id = store.snapshot(&crate::tests::query()).unwrap().messages[0]
            .id
            .clone();
        store.change_mail(&id, "read", "true").unwrap();
        store.change_mail(&id, "star", "true").unwrap();
        store
            .isolate_folder(&a, "INBOX", "fixture quarantine", &Default::default())
            .unwrap();
        assert!(!store.source_available(&a, "INBOX", "7:12").unwrap());
        assert!(store.cached_flag_uids(&a, "INBOX", 7).unwrap().is_empty());
        let mut response=b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* 1 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK [READ-ONLY] Opened\r\n* SEARCH 12\r\na5 OK Searched\r\n".to_vec();
        response.extend_from_slice(
            format!(
                "* 1 FETCH (UID 12 FLAGS () RFC822.SIZE {} BODY[] {{{}}}\r\n",
                raw.len(),
                raw.len()
            )
            .as_bytes(),
        );
        response.extend_from_slice(&raw);
        response.extend_from_slice(b")\r\na6 OK Fetched\r\n");
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(response),
            commands: commands.clone(),
        };
        let mut session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .unwrap();
        sync_imap(&store, &a, &mut session).unwrap();
        assert!(store.folder_health().unwrap().is_empty());
        let mail = store.mail(&id).unwrap();
        assert!(mail.is_read && mail.starred);
        assert_eq!(store.server_operations().unwrap().pending, 2);
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        assert!(written.contains("BODY.PEEK[]"));
        assert!(!written.contains(" STORE "));
    }

    #[test]
    fn an_unproven_empty_selection_cannot_erase_old_quarantined_locations() {
        for validity in [None, Some(7)] {
            let temp = tempfile::tempdir().unwrap();
            let store = Store::new(temp.path().into()).unwrap();
            let a = crate::tests::account();
            store.save_account(&a).unwrap();
            store
                .ingest(&a, "Container", "7:12", &crate::tests::raw(), false)
                .unwrap();
            store
                .isolate_folder(&a, "Container", "fixture quarantine", &Default::default())
                .unwrap();
            let prefix="a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"Container\"\r\na3 OK Listed\r\n* 0 EXISTS\r\n";
            let namespace = validity
                .map(|v| format!("* OK [UIDVALIDITY {v}] Valid\r\n"))
                .unwrap_or_default();
            let stream=ImapTranscript{responses:Cursor::new(format!("{prefix}{namespace}a4 OK [READ-ONLY] Opened\r\n* SEARCH\r\na5 OK Searched\r\n").into_bytes()),commands:Arc::new(Mutex::new(Vec::new()))};
            let mut session = imap::Client::new(stream)
                .login("test", "fixture-only")
                .unwrap();
            let result = sync_imap(&store, &a, &mut session);
            assert_eq!(result.is_ok(), validity.is_some());
            assert_eq!(
                store.folder_health().unwrap().is_empty(),
                validity.is_some()
            );
            let active:bool=store.db().unwrap().query_row("SELECT active FROM sources WHERE account_id=?1 AND folder='Container' AND remote_id='7:12'",[&a.id],|r|r.get(0)).unwrap();
            assert_eq!(active, validity.is_none());
            assert_eq!(
                store.snapshot(&crate::tests::query()).unwrap().stats.saved,
                1
            );
        }
    }

    #[test]
    fn incoming_flags_require_uid_and_flags_and_reject_truncation() {
        let response = b"* 1 FETCH (UID 7 FLAGS (\\Seen \\Flagged custom))\r\n* 2 FETCH (UID 8 FLAGS ())\r\n* 3 FETCH (FLAGS (\\Seen))\r\n* 4 FETCH (UID 9 RFC822.SIZE 10)\r\n";
        assert_eq!(
            remote_flags(response).unwrap(),
            vec![(7, true, true), (8, false, false)]
        );
        assert!(remote_flags(b"* 1 FETCH (UID 7 FLAGS (\\Seen)\r\n").is_err());
    }

    #[test]
    fn cached_incoming_flags_change_without_body_download_or_write_back() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        store
            .ingest(&account, "INBOX", "7:12", &crate::tests::raw(), false)
            .unwrap();
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* 1 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK [READ-ONLY] Opened\r\n* SEARCH 12\r\na5 OK Searched\r\n* 1 FETCH (UID 12 FLAGS (\\Seen \\Flagged))\r\n* 2 FETCH (UID 99 FLAGS ())\r\na6 OK Fetched\r\n".to_vec()),
            commands: commands.clone(),
        };
        let mut session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .unwrap();
        let updated = std::cell::Cell::new(0);
        assert_eq!(
            sync_imap_with_updates(&store, &account, &mut session, &|| updated
                .set(updated.get() + 1))
            .unwrap(),
            0
        );
        assert_eq!(updated.get(), 1);
        let mail = &store.snapshot(&crate::tests::query()).unwrap().messages[0];
        assert!(mail.is_read && mail.starred);
        assert_eq!(store.server_operations().unwrap().pending, 0);
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        assert!(written.contains("UID FETCH 12 (UID FLAGS)"));
        assert!(
            !written.contains("BODY") && !written.contains("STORE") && !written.contains("EXPUNGE")
        );
    }

    #[test]
    fn new_mail_is_published_before_cached_flag_round_trips() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        store
            .ingest(&account, "INBOX", "7:12", &crate::tests::raw(), false)
            .unwrap();
        let raw = b"From: new@example.com\r\nTo: test@example.com\r\nSubject: New notification\r\nMessage-ID: <new-priority@example.com>\r\nDate: Fri, 9 Oct 2026 01:00:00 +0000\r\n\r\nNew mail first.\r\n";
        let mut response = b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Caps\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* 2 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK [READ-ONLY] Opened\r\n* SEARCH 12 13\r\na5 OK Searched\r\n".to_vec();
        response.extend(
            format!(
                "* 2 FETCH (UID 13 FLAGS () RFC822.SIZE {} BODY[] {{{}}}\r\n",
                raw.len(),
                raw.len()
            )
            .as_bytes(),
        );
        response.extend(raw);
        response.extend(b")\r\na6 OK New mail\r\n* 1 FETCH (UID 12 FLAGS (\\Seen \\Flagged))\r\na7 OK Old flags\r\n");
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(response),
            commands: commands.clone(),
        };
        let mut session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .unwrap();
        let published = std::cell::Cell::new(false);
        assert_eq!(
            sync_imap_scope(
                &store,
                &account,
                &mut session,
                &|| {
                    let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
                    if !published.replace(true) {
                        assert!(written.contains("UID FETCH 13"));
                        assert!(!written.contains("UID FETCH 12 (UID FLAGS)"));
                        assert!(store.has_source(&account.id, "INBOX", "7:13").unwrap());
                    }
                },
                Some("INBOX")
            )
            .unwrap(),
            1
        );
        assert!(published.get());
        let old = store
            .snapshot(&crate::tests::query())
            .unwrap()
            .messages
            .into_iter()
            .find(|m| m.subject != "New notification")
            .unwrap();
        assert!(old.is_read && old.starred);
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        assert!(
            written.find("UID FETCH 13").unwrap()
                < written.find("UID FETCH 12 (UID FLAGS)").unwrap()
        );
        assert!(!written.contains("STORE") && !written.contains("EXPUNGE"));
    }

    #[test]
    fn in_flight_readonly_download_yields_without_partial_publication_or_session_reuse() {
        struct ReportingStream {
            socket: TcpStream,
            bytes: usize,
            started: Option<std::sync::mpsc::Sender<()>>,
        }
        impl Read for ReportingStream {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                let n = self.socket.read(buffer)?;
                self.bytes += n;
                // Initial metadata responses are short; reaching this count
                // proves the client has consumed part of the FETCH literal.
                if self.bytes > 1024 {
                    if let Some(tx) = self.started.take() {
                        let _ = tx.send(());
                    }
                }
                Ok(n)
            }
        }
        impl Write for ReportingStream {
            fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
                self.socket.write(buffer)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                self.socket.flush()
            }
        }
        for mode in ["body", "header", "tagged-ack", "network-failure"] {
            let temp = tempfile::tempdir().unwrap();
            let store = Store::new(temp.path().into()).unwrap();
            let mut account = crate::tests::account();
            account.save_locally = true;
            store.save_account(&account).unwrap();
            for uid in [9, 12] {
                store
                    .ingest(
                        &account,
                        "INBOX",
                        &format!("7:{uid}"),
                        &crate::tests::raw(),
                        true,
                    )
                    .unwrap();
            }
            if mode == "header" {
                account.save_locally = false;
                store.save_account(&account).unwrap();
            }
            let old = store.snapshot(&crate::tests::query()).unwrap().messages[0].clone();
            let old_hash: String = store
                .db()
                .unwrap()
                .query_row("SELECT hash FROM messages WHERE id=?1", [&old.id], |r| {
                    r.get(0)
                })
                .unwrap();
            let gate = crate::sync_control::folder_gate(&store.root, &account.id, "INBOX").unwrap();
            let control = Arc::new(ConnectionControl::default());
            let commands = Arc::new(Mutex::new(Vec::new()));
            let log = commands.clone();
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut peer = BufReader::new(socket);
                loop {
                    let mut line = String::new();
                    if peer.read_line(&mut line).unwrap_or(0) == 0 {
                        break;
                    }
                    log.lock().unwrap().push(line.trim().to_owned());
                    let tag = line.split_whitespace().next().unwrap();
                    let response = if line.contains("LOGIN") {
                        format!("{tag} OK Login\r\n")
                    } else if line.contains("CAPABILITY") {
                        format!("* CAPABILITY IMAP4rev1\r\n{tag} OK Caps\r\n")
                    } else if line.contains("LIST") {
                        format!("* LIST () \"/\" \"INBOX\"\r\n* LIST () \"/\" \"Archive\"\r\n{tag} OK Listed\r\n")
                    } else if line.contains("EXAMINE") {
                        format!("* 2 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\n{tag} OK Opened\r\n")
                    } else if line.contains("UID SEARCH") {
                        format!("* SEARCH 12 13\r\n{tag} OK Searched\r\n")
                    } else if line.contains("UID FETCH 13") {
                        let mut raw = b"From: fixture@example.com\r\nSubject: Interrupted literal\r\nMessage-ID: <interrupted@example.com>\r\nX-Fixture: ".to_vec();
                        raw.extend(vec![b'x'; 4096]);
                        raw.extend(b"\r\n\r\nFixture body.\r\n");
                        let section = if mode == "header" { "HEADER" } else { "" };
                        let size = if mode == "tagged-ack" {
                            raw.len()
                        } else {
                            1_000_000
                        };
                        peer.get_mut().write_all(format!("* 2 FETCH (UID 13 FLAGS () RFC822.SIZE {size} BODY[{section}] {{{size}}}\r\n").as_bytes()).unwrap();
                        peer.get_mut().write_all(&raw).unwrap();
                        if mode == "tagged-ack" {
                            peer.get_mut().write_all(b")\r\n").unwrap();
                        }
                        peer.get_mut().flush().unwrap();
                        if mode == "network-failure" {
                            break;
                        }
                        // Wait for EOF after preemption; any next command is a
                        // regression (especially LOGOUT or selecting Archive).
                        continue;
                    } else {
                        panic!("unexpected command after incomplete FETCH: {line}");
                    };
                    peer.get_mut().write_all(response.as_bytes()).unwrap();
                }
            });
            let (started_tx, started_rx) = std::sync::mpsc::channel();
            let (done_tx, done_rx) = std::sync::mpsc::channel();
            let job_store = store.clone();
            let job_account = account.clone();
            let job_control = control.clone();
            let worker = std::thread::spawn(move || {
                let socket = TcpStream::connect(address).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                job_control.attach(&socket).unwrap();
                let mut session = imap::Client::new(ReportingStream {
                    socket,
                    bytes: 0,
                    started: Some(started_tx),
                })
                .login("fixture", "fixture-only")
                .map_err(|(e, _)| e)
                .unwrap();
                // Full account scan must also abandon the pending Archive.
                let result = sync_imap_scope_controlled(
                    &job_store,
                    &job_account,
                    &mut session,
                    &|| {},
                    None,
                    Some(&job_control),
                );
                let result = finish_readonly_sync(&mut session, &job_control, result);
                drop(session);
                done_tx.send(result).unwrap();
            });
            started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
            let started = std::time::Instant::now();
            if mode != "network-failure" {
                gate.notify();
            }
            let result = done_rx.recv_timeout(Duration::from_secs(2)).unwrap();
            assert!(started.elapsed() < Duration::from_secs(2));
            if mode == "network-failure" {
                assert!(result.is_err());
                assert!(!control.stopped());
            } else {
                assert_eq!(result.unwrap(), 0);
                assert!(control.stopped());
            }
            worker.join().unwrap();
            server.join().unwrap();
            let active = |remote: &str| -> bool {
                store.db().unwrap().query_row("SELECT active FROM sources WHERE account_id=?1 AND folder='INBOX' AND remote_id=?2", rusqlite::params![account.id, remote], |r|r.get(0)).unwrap()
            };
            assert!(active("7:9") && active("7:12"));
            assert!(!store.has_source(&account.id, "INBOX", "7:13").unwrap());
            assert_eq!(
                store
                    .snapshot(&crate::tests::query())
                    .unwrap()
                    .messages
                    .len(),
                1
            );
            let unchanged = store.detail(&old.id).unwrap().mail;
            assert_eq!(
                (
                    unchanged.date,
                    unchanged.is_read,
                    unchanged.starred,
                    unchanged.saved_locally
                ),
                (old.date.clone(), old.is_read, old.starred, true)
            );
            assert_eq!(
                archive::read_raw(&store.root, &old_hash).unwrap(),
                crate::tests::raw()
            );
            assert!(store
                .remote_folders(Some(&account.id))
                .unwrap()
                .iter()
                .all(|f| f.sync_error.is_none()));
            let written = commands.lock().unwrap().join("\n");
            assert!(written.contains("UID FETCH 13"));
            assert!(
                !written.contains("LOGOUT")
                    && !written.contains("EXAMINE \"Archive\"")
                    && !written.contains("(UID FLAGS)")
                    && !written.contains("STORE")
                    && !written.contains("EXPUNGE")
            );

            // A fresh round sees a new UID first and refetches the interrupted
            // old original; only its complete snapshot can remove stale UID 9.
            account.save_locally = true;
            store.save_account(&account).unwrap();
            let mut response = b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Caps\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* 3 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK Opened\r\n* SEARCH 12 13 14\r\na5 OK Searched\r\n".to_vec();
            for (tag, uid) in [(6, 14), (7, 13)] {
                let raw = format!("From: fixture@example.com\r\nSubject: Complete {uid}\r\nMessage-ID: <complete-{uid}@example.com>\r\nDate: Fri, 9 Oct 2026 01:00:00 +0000\r\n\r\nComplete body\r\n");
                response.extend(format!("* 1 FETCH (UID {uid} FLAGS () RFC822.SIZE {} BODY[] {{{}}}\r\n{raw})\r\na{tag} OK Body\r\n",raw.len(),raw.len()).as_bytes());
            }
            response.extend(b"* 1 FETCH (UID 12 FLAGS (\\Seen))\r\na8 OK Flags\r\n");
            let commands = Arc::new(Mutex::new(Vec::new()));
            let mut session = imap::Client::new(ImapTranscript {
                responses: Cursor::new(response),
                commands: commands.clone(),
            })
            .login("fixture", "fixture-only")
            .map_err(|(e, _)| e)
            .unwrap();
            assert_eq!(
                sync_imap_scope(&store, &account, &mut session, &|| {}, Some("INBOX")).unwrap(),
                2
            );
            let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
            assert!(written.find("UID FETCH 14").unwrap() < written.find("UID FETCH 13").unwrap());
            assert!(!active("7:9"));
            assert!(active("7:12") && active("7:13") && active("7:14"));
            assert_eq!(
                archive::read_raw(&store.root, &old_hash).unwrap(),
                crate::tests::raw()
            );
        }
    }

    #[test]
    fn pausing_account_during_inflight_fetch_stops_without_false_realtime_log_or_sync_failure() {
        use std::{
            io::{BufRead, BufReader},
            net::TcpListener,
        };
        struct PauseStream {
            socket: TcpStream,
            bytes: usize,
            started: Option<std::sync::mpsc::Sender<()>>,
        }
        impl std::io::Read for PauseStream {
            fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
                let n = self.socket.read(buf)?;
                self.bytes += n;
                if self.bytes >= 4096 {
                    if let Some(tx) = self.started.take() {
                        let _ = tx.send(());
                    }
                }
                Ok(n)
            }
        }
        impl std::io::Write for PauseStream {
            fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
                self.socket.write(buf)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                self.socket.flush()
            }
        }

        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().to_path_buf()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let commands = Arc::new(Mutex::new(Vec::<String>::new()));
        let seen = commands.clone();
        let server = std::thread::spawn(move || {
            let (socket, _) = listener.accept().unwrap();
            let _ = socket.set_read_timeout(Some(Duration::from_secs(5)));
            let mut peer = BufReader::new(socket);
            peer.get_mut()
                .write_all(b"* OK [CAPABILITY IMAP4rev1] Fixture\r\n")
                .unwrap();
            let mut line = String::new();
            while peer.read_line(&mut line).unwrap_or(0) > 0 {
                let trimmed = line.trim().to_string();
                seen.lock().unwrap().push(trimmed.clone());
                let tag = trimmed.split_whitespace().next().unwrap_or("a1");
                line.clear();
                let response = if trimmed.contains("LOGIN ") {
                    format!("{tag} OK Logged in\r\n")
                } else if trimmed.ends_with("CAPABILITY") {
                    format!("* CAPABILITY IMAP4rev1\r\n{tag} OK Caps\r\n")
                } else if trimmed.contains("LIST ") {
                    format!(
                        "* LIST () \"/\" \"INBOX\"\r\n* LIST () \"/\" \"Archive\"\r\n{tag} OK Listed\r\n"
                    )
                } else if trimmed.contains("EXAMINE \"INBOX\"") {
                    format!("* 1 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\n{tag} OK Opened\r\n")
                } else if trimmed.contains("UID SEARCH ALL") {
                    format!("* SEARCH 13\r\n{tag} OK Searched\r\n")
                } else if trimmed.contains("UID FETCH 13") {
                    let partial = format!(
                        "* 1 FETCH (UID 13 FLAGS () RFC822.SIZE 65536 BODY[] {{65536}}\r\nFrom: fixture@example.com\r\nSubject: Slow\r\n\r\n{}",
                        "x".repeat(8192)
                    );
                    let _ = peer.get_mut().write_all(partial.as_bytes());
                    let _ = peer.get_mut().flush();
                    continue;
                } else {
                    panic!("unexpected command after pause interrupt: {trimmed}");
                };
                peer.get_mut().write_all(response.as_bytes()).unwrap();
            }
        });

        let control = Arc::new(ConnectionControl::default());
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (done_tx, done_rx) = std::sync::mpsc::channel();
        let job_store = store.clone();
        let job_account = account.clone();
        let job_control = control.clone();
        let worker = std::thread::spawn(move || {
            let socket = TcpStream::connect(address).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(10)))
                .unwrap();
            job_control.attach(&socket).unwrap();
            let mut session = imap::Client::new(PauseStream {
                socket,
                bytes: 0,
                started: Some(started_tx),
            })
            .login("fixture", "fixture-only")
            .map_err(|(e, _)| e)
            .unwrap();
            let result = sync_imap_scope_controlled(
                &job_store,
                &job_account,
                &mut session,
                &|| {},
                None,
                Some(&job_control),
            );
            let result = finish_readonly_sync(&mut session, &job_control, result);
            drop(session);
            done_tx.send(result).unwrap();
        });

        started_rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let realtime = crate::realtime::RealtimeControl::default();
        let enabled = crate::set_account_enabled(&store, &realtime, &account.id).unwrap();
        assert!(!enabled);
        let result = done_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert_eq!(result.unwrap_err(), SYNC_STOPPED_BY_ACCOUNT_CHANGE);
        assert!(control.stopped());
        worker.join().unwrap();
        server.join().unwrap();
        // Pausing must never record a persistent sync failure or log a fake realtime arrival.
        assert!(store.sync_failures().unwrap().is_empty());
        let logs = store.snapshot(&crate::tests::query()).unwrap().logs;
        assert!(logs.iter().all(|entry| !entry.contains("新实时通知已到达")));
        let written = commands.lock().unwrap().join("\n");
        assert!(!written.contains("LOGOUT") && !written.contains("EXAMINE \"Archive\""));
    }

    #[test]
    fn a_push_between_body_downloads_preserves_unscanned_sources_and_next_round_prioritizes_new_mail(
    ) {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        for uid in [9, 12] {
            store
                .ingest(
                    &account,
                    "INBOX",
                    &format!("7:{uid}"),
                    &crate::tests::raw(),
                    true,
                )
                .unwrap();
        }
        let old = store.snapshot(&crate::tests::query()).unwrap().messages[0].clone();
        let hash = || -> String {
            store
                .db()
                .unwrap()
                .query_row("SELECT hash FROM messages WHERE id=?1", [&old.id], |r| {
                    r.get(0)
                })
                .unwrap()
        };
        let old_hash = hash();
        let gate = crate::sync_control::folder_gate(&store.root, &account.id, "INBOX").unwrap();
        fn transcript(uid: u32, ids: &str, flags: &str) -> Vec<u8> {
            let raw = format!("From: fixture@example.com\r\nSubject: New item {uid}\r\nDate: Fri, 9 Oct 2026 01:00:00 +0000\r\nMessage-ID: <fixture-{uid}@example.com>\r\n\r\nBody {uid}\r\n");
            let exists = ids.split_whitespace().count();
            let mut bytes = format!("a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Caps\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* {exists} EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK Opened\r\n* SEARCH {ids}\r\na5 OK Searched\r\n* 1 FETCH (UID {uid} FLAGS () RFC822.SIZE {} BODY[] {{{}}}\r\n", raw.len(),raw.len()).into_bytes();
            bytes.extend(raw.as_bytes());
            bytes.extend(format!(")\r\na6 OK Body\r\n{flags}").as_bytes());
            bytes
        }
        let commands = Arc::new(Mutex::new(Vec::new()));
        let mut session = imap::Client::new(ImapTranscript {
            responses: Cursor::new(transcript(13, "12 13", "")),
            commands: commands.clone(),
        })
        .login("fixture", "fixture-only")
        .map_err(|(e, _)| e)
        .unwrap();
        assert_eq!(
            sync_imap_scope(
                &store,
                &account,
                &mut session,
                &|| gate.notify(),
                Some("INBOX")
            )
            .unwrap(),
            1
        );
        let active = |remote: &str| -> bool {
            store.db().unwrap().query_row("SELECT active FROM sources WHERE account_id=?1 AND folder='INBOX' AND remote_id=?2",rusqlite::params![account.id,remote],|r|r.get(0)).unwrap()
        };
        assert!(active("7:9") && active("7:12") && active("7:13"));
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        assert!(written.contains("UID FETCH 13"));
        assert!(!written.contains("(UID FLAGS)") && !written.contains("UID FETCH 12"));
        let current = store.detail(&old.id).unwrap().mail;
        assert_eq!(current.date, old.date);
        assert_eq!(current.is_read, old.is_read);
        assert_eq!(hash(), old_hash);
        assert!(current.saved_locally);
        let commands = Arc::new(Mutex::new(Vec::new()));
        let flags =
            "* 1 FETCH (UID 13 FLAGS ())\r\n* 2 FETCH (UID 12 FLAGS (\\Seen))\r\na7 OK Flags\r\n";
        let mut session = imap::Client::new(ImapTranscript {
            responses: Cursor::new(transcript(14, "12 13 14", flags)),
            commands: commands.clone(),
        })
        .login("fixture", "fixture-only")
        .map_err(|(e, _)| e)
        .unwrap();
        assert_eq!(
            sync_imap_scope(&store, &account, &mut session, &|| {}, Some("INBOX")).unwrap(),
            1
        );
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        assert!(written.find("UID FETCH 14").unwrap() < written.find("(UID FLAGS)").unwrap());
        assert!(!active("7:9"));
        assert!(active("7:12") && active("7:13") && active("7:14"));
        assert_eq!(hash(), old_hash);
        assert_eq!(
            crate::archive::read_raw(&store.root, &old_hash).unwrap(),
            crate::tests::raw()
        );
    }

    #[test]
    fn a_push_during_old_flags_yields_remaining_batches_without_erasing_sources() {
        struct NotifyingTranscript {
            inner: ImapTranscript,
            gate: Arc<crate::sync_control::FolderGate>,
            notified: bool,
        }
        impl Read for NotifyingTranscript {
            fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
                self.inner.read(buffer)
            }
        }
        impl Write for NotifyingTranscript {
            fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
                let size = self.inner.write(buffer)?;
                let old_flags = self
                    .inner
                    .commands
                    .lock()
                    .unwrap()
                    .windows(b"(UID FLAGS)".len())
                    .any(|part| part == b"(UID FLAGS)");
                if old_flags && !self.notified {
                    self.notified = true;
                    self.gate.notify();
                }
                Ok(size)
            }
            fn flush(&mut self) -> std::io::Result<()> {
                self.inner.flush()
            }
        }
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        for uid in 1..=101 {
            store
                .ingest(
                    &account,
                    "INBOX",
                    &format!("7:{uid}"),
                    &crate::tests::raw(),
                    false,
                )
                .unwrap();
        }
        let ids = (1..=102)
            .map(|uid| uid.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        let raw = b"From: new@example.com\r\nSubject: Priority new mail\r\nMessage-ID: <busy-sync@example.com>\r\nDate: Fri, 9 Oct 2026 01:00:00 +0000\r\n\r\nNew mail before old flags.\r\n";
        let mut response = format!("a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Caps\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* 102 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK Opened\r\n* SEARCH {ids}\r\na5 OK Searched\r\n* 102 FETCH (UID 102 FLAGS () RFC822.SIZE {} BODY[] {{{}}}\r\n", raw.len(), raw.len()).into_bytes();
        response.extend(raw);
        response.extend(b")\r\na6 OK New mail\r\n* 101 FETCH (UID 101 FLAGS (\\Seen))\r\na7 OK First old flags\r\n");
        let commands = Arc::new(Mutex::new(Vec::new()));
        let gate = crate::sync_control::folder_gate(&store.root, &account.id, "INBOX").unwrap();
        let stream = NotifyingTranscript {
            inner: ImapTranscript {
                responses: Cursor::new(response),
                commands: commands.clone(),
            },
            gate,
            notified: false,
        };
        let mut session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .map_err(|(error, _)| error)
            .unwrap();
        assert_eq!(
            sync_imap_scope(&store, &account, &mut session, &|| {}, Some("INBOX")).unwrap(),
            1
        );
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        assert_eq!(written.matches("(UID FLAGS)").count(), 1);
        assert!(store.has_source(&account.id, "INBOX", "7:102").unwrap());
        let active: u32 = store
            .db()
            .unwrap()
            .query_row(
                "SELECT COUNT(*) FROM sources WHERE account_id=?1 AND folder='INBOX' AND active=1",
                [&account.id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(active, 102);
        assert!(store
            .snapshot(&crate::tests::query())
            .unwrap()
            .logs
            .iter()
            .any(|line| line.contains("旧邮件状态回读让出收件箱")));
        assert!(!written.contains("STORE") && !written.contains("EXPUNGE"));
    }

    #[test]
    fn special_use_discovery_requests_all_folders_and_maps_authoritative_attributes() {
        let (folders, commands) = discovery_round(b"a1 OK Login\r\n* CAPABILITY IMAP4rev1 SPECIAL-USE\r\na2 OK Capabilities\r\n* LIST (\\Sent) \"/\" \"History\"\r\n* LIST (\\Noselect) \"/\" \"Projects\"\r\n* LIST () \"/\" \"Projects/Sent\"\r\n* LIST (\\All) \"/\" \"[Gmail]/All Mail\"\r\na3 OK Listed\r\n");
        let folders = folders.unwrap();
        assert_eq!(folders.len(), 4);
        assert_eq!(folders[0].roles, vec![FolderRole::Sent]);
        assert_eq!(folders[0].display_name, "已发送");
        assert_eq!(folders[0].name, "History");
        assert!(!folders[1].selectable);
        assert!(folders[2].roles.is_empty());
        assert_eq!(folders[3].roles, vec![FolderRole::All]);
        assert!(commands.contains("LIST \"\" \"*\" RETURN (SPECIAL-USE)"));
        assert!(!commands.contains("LIST (SPECIAL-USE)"));
    }
    #[test]
    fn complete_directory_list_closes_without_waiting_for_logout() {
        for close in ["a4 OK Logged out\r\n", "* BYE Closing connection\r\n"] {
            let temp = tempfile::tempdir().unwrap();
            let store = Store::new(temp.path().into()).unwrap();
            let a = crate::tests::account();
            store.save_account(&a).unwrap();
            let commands = Arc::new(Mutex::new(Vec::new()));
            let response = format!("a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"INBOX\"\r\n* LIST (\\All) \"/\" \"[Gmail]/All Mail\"\r\na3 OK Listed\r\n{close}");
            let stream = ImapTranscript {
                responses: Cursor::new(response.into_bytes()),
                commands: commands.clone(),
            };
            let session = imap::Client::new(stream)
                .login("test", "fixture-only")
                .unwrap();
            let folders = discover_and_cache_folders(&store, &a, session).unwrap();
            assert_eq!(folders.len(), 2);
            assert_eq!(folders[1].roles, vec![FolderRole::Inbox]);
            assert!(folders
                .iter()
                .any(|folder| folder.roles == vec![FolderRole::All]));
            let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
            assert!(!written.contains("LOGOUT"));
            assert!(
                !written.contains("EXAMINE")
                    && !written.contains("FETCH")
                    && !written.contains("STORE")
            );
        }
    }
    #[test]
    fn failed_directory_list_preserves_the_previous_complete_cache() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::account();
        store.save_account(&a).unwrap();
        let cached = RemoteFolder {
            account_id: a.id.clone(),
            name: "Cached".into(),
            display_name: "Cached".into(),
            delimiter: Some("/".into()),
            selectable: true,
            roles: vec![],
            detected_roles: None,
            sync_error: None,
        };
        store.save_remote_folders(&a.id, &[cached]).unwrap();
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript { responses: Cursor::new(b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\na3 NO Rate limited\r\n".to_vec()), commands: commands.clone() };
        let session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .unwrap();
        assert!(discover_and_cache_folders(&store, &a, session)
            .unwrap_err()
            .starts_with("获取服务器文件夹失败："));
        assert_eq!(store.remote_folders(Some(&a.id)).unwrap()[0].name, "Cached");
        assert!(!String::from_utf8(commands.lock().unwrap().clone())
            .unwrap()
            .contains("LOGOUT"));
    }
    #[test]
    fn a_directory_response_for_old_connection_settings_cannot_replace_the_cache() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let a = crate::tests::account();
        store.save_account(&a).unwrap();
        let stream = ImapTranscript { responses: Cursor::new(b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\na4 OK Logged out\r\n".to_vec()), commands: Arc::new(Mutex::new(Vec::new())) };
        let session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .unwrap();
        let mut edited = a.clone();
        edited.incoming_host = "changed.example.com".into();
        store.save_account(&edited).unwrap();
        assert!(discover_and_cache_folders(&store, &a, session)
            .unwrap_err()
            .contains("连接配置已变化"));
        assert!(store.remote_folders(Some(&a.id)).unwrap().is_empty());
    }
    #[test]
    fn gmail_list_discovers_system_and_user_labels_without_fixed_names() {
        let (folders, commands) = discovery_round(b"a1 OK Login\r\n* CAPABILITY IMAP4rev1 SPECIAL-USE\r\na2 OK Capabilities\r\n* LIST (\\HasNoChildren) \"/\" \"INBOX\"\r\n* LIST (\\Noselect \\HasChildren) \"/\" \"[Gmail]\"\r\n* LIST (\\Flagged) \"/\" \"[Gmail]/Starred\"\r\n* LIST (\\Important) \"/\" \"[Gmail]/Important\"\r\n* LIST (\\All) \"/\" \"[Gmail]/All Mail\"\r\n* LIST () \"/\" \"Orders\"\r\na3 OK Listed\r\n");
        let folders = folders.unwrap();
        assert_eq!(folders.len(), 6);
        assert_eq!(folders[1].name, "[Gmail]");
        assert!(!folders[1].selectable);
        assert_eq!(folders[2].roles, vec![FolderRole::Flagged]);
        assert_eq!(folders[2].display_name, "[Gmail]/星标邮件");
        assert_eq!(folders[3].roles, vec![FolderRole::Important]);
        assert_eq!(folders[3].display_name, "[Gmail]/重要邮件");
        assert_eq!(folders[4].roles, vec![FolderRole::All]);
        assert_eq!(folders[5].name, "Orders");
        assert!(folders[5].roles.is_empty());
        assert!(commands.contains("LIST \"\" \"*\" RETURN (SPECIAL-USE)"));
    }
    #[test]
    fn ordinary_list_keeps_special_flags_without_extension_capability() {
        let (folders, commands) = discovery_round(b"a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST (\\Junk) \"/\" \"Custom spam folder\"\r\na3 OK Listed\r\n");
        assert_eq!(folders.unwrap()[0].roles, vec![FolderRole::Junk]);
        assert!(!commands.contains("RETURN"));
    }
    #[test]
    fn rejected_extended_list_falls_back_only_after_tagged_completion() {
        for status in ["NO", "BAD"] {
            let responses = format!("a1 OK Login\r\n* CAPABILITY IMAP4rev1 SPECIAL-USE\r\na2 OK Capabilities\r\na3 {status} Extension unavailable\r\n* LIST () \"/\" \"INBOX\"\r\na4 OK Listed\r\n");
            let (folders, commands) = discovery_round(responses.as_bytes());
            assert_eq!(folders.unwrap()[0].roles, vec![FolderRole::Inbox]);
            assert!(commands.contains("a4 LIST \"\" *\r\n"));
        }
    }
    #[test]
    fn malformed_extended_list_does_not_reuse_desynchronized_connection() {
        let (result, commands) = discovery_round(b"a1 OK Login\r\n* CAPABILITY IMAP4rev1 SPECIAL-USE\r\na2 OK Capabilities\r\n* LIST (\\Sent) \"/\" \"unfinished\r\n");
        assert!(result.is_err());
        assert!(!commands.contains("a4"));
    }

    // Exercise the real IMAP parser and command generation, without live
    // credentials. raw=None can represent an already archived UID.
    fn imap_round(
        store: &Store,
        validity: Option<u32>,
        status_response: &str,
        uid: Option<u32>,
        raw: Option<&[u8]>,
    ) -> (Result<u32>, String) {
        imap_round_with_size(store, validity, status_response, uid, raw, None)
    }

    fn imap_round_with_size(
        store: &Store,
        validity: Option<u32>,
        status_response: &str,
        uid: Option<u32>,
        raw: Option<&[u8]>,
        declared_size: Option<u32>,
    ) -> (Result<u32>, String) {
        if store.account("test-account").is_err() {
            store.save_account(&crate::tests::account()).unwrap();
        }
        let mut responses =
            b"a1 OK Logged in\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK LIST completed\r\n".to_vec();
        responses.extend_from_slice(b"* FLAGS (\\Seen)\r\n");
        responses
            .extend_from_slice(format!("* {} EXISTS\r\n", u32::from(uid.is_some())).as_bytes());
        if let Some(v) = validity {
            responses
                .extend_from_slice(format!("* OK [UIDVALIDITY {v}] UIDs valid\r\n").as_bytes());
        }
        responses.extend_from_slice(b"a4 OK [READ-ONLY] EXAMINE completed\r\n");
        let mut tag = 5;
        responses.extend_from_slice(
            format!(
                "* SEARCH{}\r\na{tag} OK SEARCH completed\r\n",
                uid.map(|u| format!(" {u}")).unwrap_or_default()
            )
            .as_bytes(),
        );
        if validity.unwrap_or(0) == 0 && uid.is_some() {
            responses.extend_from_slice(status_response.as_bytes());
            tag += 1;
            responses.extend_from_slice(
                format!(
                    "* FLAGS (\\Seen)\r\n* 1 EXISTS\r\na{} OK [READ-ONLY] EXAMINE completed\r\n",
                    tag + 1
                )
                .as_bytes(),
            );
            tag += 1;
        }
        let effective_validity = validity.filter(|v| *v != 0).or_else(|| {
            status_response
                .split("UIDVALIDITY ")
                .nth(1)?
                .split(')')
                .next()?
                .parse::<u32>()
                .ok()
                .filter(|v| *v != 0)
        });
        if let (Some(uid), Some(validity)) = (uid, effective_validity) {
            if store
                .cached_flag_uids(&crate::tests::account(), "INBOX", validity)
                .unwrap()
                .contains(&uid)
            {
                tag += 1;
                responses.extend_from_slice(
                    format!("* 1 FETCH (UID {uid} FLAGS ())\r\na{tag} OK FLAGS fetched\r\n")
                        .as_bytes(),
                );
            }
        }
        if let (Some(uid), Some(raw)) = (uid, raw) {
            tag += 1;
            responses.extend_from_slice(
                format!(
                    "* 1 FETCH (UID {uid} FLAGS () RFC822.SIZE {} BODY[] {{{}}}\r\n",
                    declared_size.unwrap_or(raw.len() as u32),
                    raw.len()
                )
                .as_bytes(),
            );
            responses.extend_from_slice(raw);
            responses.extend_from_slice(format!(")\r\na{tag} OK FETCH completed\r\n").as_bytes());
        }
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(responses),
            commands: commands.clone(),
        };
        let mut session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .unwrap();
        let result = sync_imap(store, &crate::tests::account(), &mut session);
        let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        (result, written)
    }

    #[test]
    fn explicit_full_scope_includes_junk_and_online_scope_uses_headers_only() {
        for junk in [true, false] {
            let temp = tempfile::tempdir().unwrap();
            let store = Store::new(temp.path().into()).unwrap();
            let a = crate::tests::account();
            store.save_account(&a).unwrap();
            let folder = if junk { "Junk" } else { "INBOX" };
            store
                .db()
                .unwrap()
                .execute(
                    "INSERT INTO folder_retention VALUES(?1,?2,?3)",
                    rusqlite::params![a.id, folder, junk],
                )
                .unwrap();
            let mut response = format!("a1 OK Login\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST ({}) \"/\" \"{folder}\"\r\na3 OK Listed\r\n* 1 EXISTS\r\n* OK [UIDVALIDITY 7] Valid\r\na4 OK [READ-ONLY] Opened\r\n* SEARCH 12\r\na5 OK Searched\r\n", if junk {"\\Junk"} else {""}).into_bytes();
            let original = crate::tests::raw();
            let end = original.windows(4).position(|w| w == b"\r\n\r\n").unwrap() + 4;
            let payload = if junk {
                original.as_slice()
            } else {
                &original[..end]
            };
            let section = if junk { "" } else { "HEADER" };
            response.extend_from_slice(
                format!(
                    "* 1 FETCH (UID 12 FLAGS () RFC822.SIZE {} BODY[{section}] {{{}}}\r\n",
                    original.len(),
                    payload.len()
                )
                .as_bytes(),
            );
            response.extend_from_slice(payload);
            response.extend_from_slice(b")\r\na6 OK Fetched\r\n");
            let commands = Arc::new(Mutex::new(Vec::new()));
            let mut session = imap::Client::new(ImapTranscript {
                responses: Cursor::new(response),
                commands: commands.clone(),
            })
            .login("test", "fixture-only")
            .unwrap();
            assert_eq!(sync_imap(&store, &a, &mut session).unwrap(), 1);
            let written = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
            assert!(written.contains("EXAMINE"));
            assert!(store.has_source(&a.id, folder, "7:12").unwrap());
            assert_eq!(written.contains("BODY.PEEK[]"), junk);
            assert_eq!(written.contains("BODY.PEEK[HEADER]"), !junk);
            let mut q = crate::tests::query();
            q.view = "inbox".into();
            let mail = store.snapshot(&q).unwrap().messages.remove(0);
            assert_eq!(mail.saved_locally, junk);
            if junk {
                assert_eq!(store.message_raw(&mail).unwrap(), original);
            } else {
                assert!(mail.body.is_empty());
                assert_eq!(mail.size, original.len() as u64);
            }
        }
    }
    #[test]
    fn folder_full_retention_fetches_complete_mime_under_online_account_default() {
        let temp = tempfile::tempdir().unwrap();
        let store = Store::new(temp.path().into()).unwrap();
        let mut a = crate::tests::account();
        a.save_locally = false;
        store.save_account(&a).unwrap();
        store
            .db()
            .unwrap()
            .execute("INSERT INTO folder_retention VALUES(?1,'INBOX',1)", [&a.id])
            .unwrap();
        let raw = crate::tests::raw();
        let (result, commands) = imap_round(&store, Some(7), "", Some(12), Some(&raw));
        assert_eq!(result.unwrap(), 1);
        assert!(commands.contains("BODY.PEEK[]"));
        assert!(!commands.contains("BODY.PEEK[HEADER]"));
        let mail = store
            .snapshot(&crate::tests::query())
            .unwrap()
            .messages
            .remove(0);
        assert!(mail.saved_locally);
        assert_eq!(store.message_raw(&mail).unwrap(), raw);
        assert!(!store.account(&a.id).unwrap().save_locally);
    }
    #[test]
    fn empty_status_attributes_keep_connection_and_archive_nonempty_folder() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().into()).unwrap();
        let raw = crate::tests::raw();
        let status = "* STATUS INBOX ()\r\na6 OK STATUS completed\r\n";
        let (result, commands) = imap_round(&store, None, status, Some(7), Some(&raw));
        assert_eq!(result.unwrap(), 1);
        assert!(commands.contains("UID FETCH"));
        assert_eq!(
            imap_round(&store, None, status, Some(7), Some(&raw))
                .0
                .unwrap(),
            0
        );
        assert_eq!(store.snapshot(&crate::tests::query()).unwrap().matched, 1);
    }

    #[test]
    fn empty_mailbox_does_not_query_unsupported_status() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().into()).unwrap();
        let (result, commands) = imap_round(
            &store,
            None,
            "* STATUS INBOX ()\r\na6 OK STATUS completed\r\n",
            None,
            None,
        );
        assert_eq!(result.unwrap(), 0);
        assert!(commands.contains("UID SEARCH ALL"));
        assert!(!commands.contains("STATUS"));
    }

    #[test]
    fn status_clearing_selection_is_reopened_even_when_status_is_unsupported() {
        for unsupported in [false, true] {
            let dir = tempfile::tempdir().unwrap();
            let store = Store::new(dir.path().into()).unwrap();
            let account = crate::tests::account();
            store.save_account(&account).unwrap();
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let address = listener.local_addr().unwrap();
            let server = std::thread::spawn(move || {
                let (socket, _) = listener.accept().unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(2)))
                    .unwrap();
                let mut reader = BufReader::new(socket);
                let mut selected = false;
                let mut commands = Vec::new();
                loop {
                    let mut line = String::new();
                    if reader.read_line(&mut line).unwrap_or(0) == 0 {
                        break;
                    }
                    commands.push(line.trim().to_owned());
                    let tag = line.split_whitespace().next().unwrap();
                    let response = if line.contains("LOGIN") {
                        format!("{tag} OK Login completed\r\n").into_bytes()
                    } else if line.contains("CAPABILITY") {
                        format!("* CAPABILITY IMAP4rev1\r\n{tag} OK Capabilities\r\n").into_bytes()
                    } else if line.contains("LIST") {
                        format!("* LIST () \"/\" \"INBOX\"\r\n{tag} OK List completed\r\n")
                            .into_bytes()
                    } else if line.contains("EXAMINE") {
                        selected = true;
                        format!("* 1 EXISTS\r\n{tag} OK [READ-ONLY] Opened\r\n").into_bytes()
                    } else if line.contains("STATUS") {
                        selected = false;
                        if unsupported {
                            format!("{tag} NO STATUS unsupported\r\n").into_bytes()
                        } else {
                            format!(
                                "* STATUS INBOX (UIDVALIDITY 7)\r\n{tag} OK STATUS completed\r\n"
                            )
                            .into_bytes()
                        }
                    } else if !selected {
                        format!("{tag} NO Need to SELECT first!\r\n").into_bytes()
                    } else if line.contains("UID SEARCH") {
                        format!("* SEARCH 8\r\n{tag} OK SEARCH completed\r\n").into_bytes()
                    } else if line.contains("UID FETCH") {
                        let raw = crate::tests::raw();
                        let mut response = format!(
                            "* 1 FETCH (UID 8 FLAGS () RFC822.SIZE {} BODY[] {{{}}}\r\n",
                            raw.len(),
                            raw.len()
                        )
                        .into_bytes();
                        response.extend(raw);
                        response.extend(format!(")\r\n{tag} OK FETCH completed\r\n").as_bytes());
                        response
                    } else {
                        panic!("unexpected test command");
                    };
                    reader.get_mut().write_all(&response).unwrap();
                }
                commands
            });
            let socket = TcpStream::connect(address).unwrap();
            socket
                .set_read_timeout(Some(Duration::from_secs(2)))
                .unwrap();
            let mut session = imap::Client::new(socket)
                .login("test", "fixture-only")
                .unwrap();
            assert_eq!(sync_imap(&store, &account, &mut session).unwrap(), 1);
            drop(session);
            let commands = server.join().unwrap();
            let status = commands
                .iter()
                .position(|command| command.contains("STATUS"))
                .unwrap();
            assert!(commands[status + 1].contains("EXAMINE \"INBOX\""));
            assert!(!commands
                .iter()
                .any(|command| command.contains("CLOSE") || command.contains("STORE")));
            assert_eq!(store.snapshot(&crate::tests::query()).unwrap().matched, 1);
        }
    }

    #[test]
    fn inbox_notification_never_opens_or_downloads_historical_folders() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().into()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        let commands = Arc::new(Mutex::new(Vec::new()));
        let stream = ImapTranscript {
            responses: Cursor::new(b"a1 OK Logged in\r\n* CAPABILITY IMAP4rev1\r\na2 OK Capabilities\r\n* LIST () \"/\" \"Archive\"\r\n* LIST () \"/\" \"INBOX\"\r\na3 OK Listed\r\n* 0 EXISTS\r\na4 OK [READ-ONLY] Opened\r\n* SEARCH\r\na5 OK Searched\r\n".to_vec()),
            commands: commands.clone(),
        };
        let history_gate =
            crate::sync_control::folder_gate(&store.root, &account.id, "Archive").unwrap();
        let _history = history_gate.lock().unwrap();
        let mut session = imap::Client::new(stream)
            .login("test", "fixture-only")
            .unwrap();
        assert_eq!(
            sync_imap_scope(&store, &account, &mut session, &|| {}, Some("INBOX")).unwrap(),
            0
        );
        let commands = String::from_utf8(commands.lock().unwrap().clone()).unwrap();
        assert!(commands.contains("EXAMINE \"INBOX\""));
        assert!(!commands.contains("EXAMINE \"Archive\""));
        assert_eq!(store.remote_folders(Some(&account.id)).unwrap().len(), 2);
    }

    #[test]
    fn missing_examine_validity_uses_status_and_keeps_incremental_sync() {
        let d = tempfile::tempdir().unwrap();
        let store = Store::new(d.path().into()).unwrap();
        let raw = crate::tests::raw();
        let status = "* STATUS INBOX (UIDVALIDITY 4321)\r\na6 OK STATUS completed\r\n";
        let (result, commands) = imap_round(&store, None, status, Some(7), Some(&raw));
        assert_eq!(result.unwrap(), 1);
        assert!(store.has_source("test-account", "INBOX", "4321:7").unwrap());
        assert!(commands.contains("STATUS \"INBOX\" (UIDVALIDITY)"));
        let (result, commands) = imap_round(&store, None, status, Some(7), None);
        assert_eq!(result.unwrap(), 0);
        assert!(commands.contains("UID FETCH 7 (UID FLAGS)"));
        assert!(!commands.contains("BODY.PEEK"));
    }

    #[test]
    fn normal_validity_remains_incremental_and_rollover_preserves_one_archive() {
        let d = tempfile::tempdir().unwrap();
        let store = Store::new(d.path().into()).unwrap();
        let raw = crate::tests::raw();
        let (result, commands) = imap_round(&store, Some(100), "", Some(7), Some(&raw));
        assert_eq!(result.unwrap(), 1);
        assert!(!commands.contains(" STATUS "));
        assert_eq!(
            imap_round(&store, Some(100), "", Some(7), None).0.unwrap(),
            0
        );
        // Server recreates the mailbox: re-fetch even if the UID stays the same.
        let (result, commands) = imap_round(&store, Some(101), "", Some(7), Some(&raw));
        assert_eq!(result.unwrap(), 0);
        assert!(commands.contains("UID FETCH"));
        assert_eq!(store.snapshot(&crate::tests::query()).unwrap().matched, 1);
        assert!(store.has_source("test-account", "INBOX", "101:7").unwrap());
    }

    #[test]
    fn absent_or_zero_validity_refetches_deduplicates_and_handles_uid_reuse() {
        let d = tempfile::tempdir().unwrap();
        let store = Store::new(d.path().into()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        let raw = crate::tests::raw();
        let no_status = "a6 NO STATUS unsupported\r\n";
        assert_eq!(
            imap_round(&store, None, no_status, Some(7), Some(&raw))
                .0
                .unwrap(),
            1
        );
        let zero_status = "* STATUS INBOX (UIDVALIDITY 0)\r\na6 OK STATUS completed\r\n";
        let (result, commands) = imap_round(&store, Some(0), zero_status, Some(7), Some(&raw));
        assert_eq!(result.unwrap(), 0);
        assert!(commands.contains("BODY.PEEK[]"));
        assert!(!commands.contains(" STORE "));
        assert!(!commands.contains("EXPUNGE"));
        // Same UID can identify different content when the namespace is unknown.
        let changed = String::from_utf8(raw.clone())
            .unwrap()
            .replace("Project invoice", "New invoice")
            .into_bytes();
        assert_eq!(
            imap_round(&store, None, no_status, Some(7), Some(&changed))
                .0
                .unwrap(),
            1
        );
        let local = store.snapshot(&crate::tests::query()).unwrap();
        assert_eq!(local.matched, 2);
        let mut inbox = crate::tests::query();
        inbox.view = "all".into();
        inbox.remote_folder = "INBOX".into();
        let current = store.snapshot(&inbox).unwrap();
        assert_eq!(current.matched, 1);
        assert_eq!(current.messages[0].subject, "New invoice");
        let old = local
            .messages
            .iter()
            .find(|m| m.subject == "Project invoice")
            .unwrap();
        assert_eq!(archive::read_raw(d.path(), &old.hash).unwrap(), raw);
        assert_eq!(
            imap_round(&store, None, no_status, None, None).0.unwrap(),
            0
        );
        assert_eq!(store.snapshot(&inbox).unwrap().matched, 0);
        assert_eq!(store.snapshot(&crate::tests::query()).unwrap().matched, 2);
    }

    #[test]
    fn status_from_another_mailbox_cannot_set_inbox_namespace() {
        let d = tempfile::tempdir().unwrap();
        let store = Store::new(d.path().into()).unwrap();
        let raw = crate::tests::raw();
        let status = "* STATUS Archive (UIDVALIDITY 9876)\r\na6 OK STATUS completed\r\n";
        assert_eq!(
            imap_round(&store, None, status, Some(7), Some(&raw))
                .0
                .unwrap(),
            1
        );
        assert!(!store.has_source("test-account", "INBOX", "9876:7").unwrap());
        assert!(store
            .has_source(
                "test-account",
                "INBOX",
                &format!("content:7:{}", archive::digest(&raw))
            )
            .unwrap());
    }

    #[test]
    fn status_transport_failure_preserves_existing_inbox_and_archive() {
        let d = tempfile::tempdir().unwrap();
        let store = Store::new(d.path().into()).unwrap();
        let account = crate::tests::account();
        store.save_account(&account).unwrap();
        store
            .ingest(&account, "INBOX", "100:7", &crate::tests::raw(), false)
            .unwrap();
        let (result, commands) = imap_round(&store, None, "* BYE disconnected\r\n", Some(7), None);
        assert!(result.unwrap_err().contains("INBOX"));
        assert!(!commands.contains("UID FETCH"));
        let mut inbox = crate::tests::query();
        inbox.view = "all".into();
        assert_eq!(store.snapshot(&inbox).unwrap().matched, 1);
        assert_eq!(store.snapshot(&crate::tests::query()).unwrap().matched, 1);
    }

    #[test]
    fn malformed_command_tag_cannot_kill_sync_worker_or_poison_its_gate() {
        let d = tempfile::tempdir().unwrap();
        let store = Store::new(d.path().into()).unwrap();
        let gate = Mutex::new(());
        {
            let _guard = gate.lock().unwrap();
            let (result, _) = imap_round(&store, None, "a99 OK wrong tag\r\n", Some(7), None);
            assert!(result.unwrap_err().contains("查询 UIDVALIDITY"));
        }
        assert!(gate.try_lock().is_ok());
        assert_eq!(
            imap_round(&store, Some(100), "", Some(7), Some(&crate::tests::raw()))
                .0
                .unwrap(),
            1
        );
    }

    #[test]
    fn complete_literal_with_inaccurate_metadata_archives_exact_body_and_attachment() {
        let d = tempfile::tempdir().unwrap();
        let store = Store::new(d.path().into()).unwrap();
        let raw = crate::tests::raw();
        let (result, _) =
            imap_round_with_size(&store, Some(100), "", Some(7), Some(&raw), Some(9999));
        assert_eq!(result.unwrap(), 1);
        let saved = store
            .snapshot(&crate::tests::query())
            .unwrap()
            .messages
            .remove(0);
        assert_eq!(archive::read_raw(d.path(), &saved.hash).unwrap(), raw);
        let detail = store.detail(&saved.id).unwrap();
        assert_eq!(
            archive::attachment(&raw, detail.attachments[0].index).unwrap(),
            b"invoice content"
        );
        assert!(store
            .snapshot(&crate::tests::query())
            .unwrap()
            .logs
            .iter()
            .any(|l| l.contains("9999")));
    }

    #[test]
    fn incomplete_partial_or_missing_fetch_body_is_rejected() {
        assert!(parse_full_fetch(b"* 1 FETCH (UID 7 BODY[] {999}\r\nshort", 7).is_err());
        assert!(parse_full_fetch(b"* 1 FETCH (UID 7 BODY[]<0> {5}\r\nshort)\r\n", 7).is_err());
        assert!(parse_full_fetch(b"* 1 FETCH (UID 7 BODY[TEXT] {5}\r\nshort)\r\n", 7).is_err());
        assert!(parse_full_fetch(b"* 1 FETCH (UID 8 BODY[] {5}\r\nshort)\r\n", 7).is_err());
    }
    #[test]
    fn pop_dot_stuff_and_truncation() {
        let mut r = std::io::Cursor::new(b"hello\r\n..dot\r\n.\r\n");
        assert_eq!(pop_multiline(&mut r).unwrap(), b"hello\r\n.dot\r\n");
        assert!(pop_multiline(&mut std::io::Cursor::new(b"unfinished")).is_err());
    }
}

fn internal_dates(response: &[u8]) -> Result<Vec<(u32, String)>> {
    let mut remaining = response;
    let mut out = Vec::new();
    while !remaining.is_empty() {
        let (rest, response) =
            imap_proto::parse_response(remaining).map_err(|_| "服务器日期响应无效")?;
        remaining = rest;
        if let imap_proto::Response::Fetch(_, attributes) = response {
            let uid = attributes.iter().find_map(|a| {
                if let imap_proto::AttributeValue::Uid(v) = a {
                    Some(*v)
                } else {
                    None
                }
            });
            let date = attributes.iter().find_map(|a| {
                if let imap_proto::AttributeValue::InternalDate(v) = a {
                    Some(*v)
                } else {
                    None
                }
            });
            if let (Some(uid), Some(date)) = (uid, date) {
                if let Ok(date) = chrono::DateTime::parse_from_str(date, "%d-%b-%Y %H:%M:%S %z") {
                    out.push((uid, date.to_rfc3339()));
                }
            }
        }
    }
    Ok(out)
}
fn parse_header_fetch(response: &[u8], uid: u32) -> Result<(&[u8], Option<u32>, bool)> {
    let mut remaining = response;
    let mut body = None;
    let mut size = None;
    let mut read = false;
    while !remaining.is_empty() {
        let (rest, response) =
            imap_proto::parse_response(remaining).map_err(|_| "服务器邮件头响应无效")?;
        remaining = rest;
        if let imap_proto::Response::Fetch(_, attributes) = response {
            if !attributes
                .iter()
                .any(|a| matches!(a,imap_proto::AttributeValue::Uid(v) if *v==uid))
            {
                continue;
            }
            for a in attributes {
                match a {
                    imap_proto::AttributeValue::BodySection {
                        data: Some(raw),
                        index: None,
                        ..
                    } => body = Some(raw),
                    imap_proto::AttributeValue::Rfc822Size(v) => size = Some(v),
                    imap_proto::AttributeValue::Flags(flags) => read = flags.contains(&"\\Seen"),
                    _ => {}
                }
            }
        }
    }
    Ok((body.ok_or("服务器未返回邮件头")?, size, read))
}
// Catch protocol-library panics below the caller's folder-lock scope.
fn guard_imap<T>(operation: impl FnOnce() -> Result<T>) -> Result<T> {
    catch_unwind(AssertUnwindSafe(operation))
        .unwrap_or_else(|_| Err("邮件协议库处理响应异常；请重新连接后重试".into()))
}

pub fn folder_list(store: &Store, a: &Account) -> Result<Vec<RemoteFolder>> {
    if a.protocol == "pop3" {
        return Ok(vec![RemoteFolder {
            account_id: a.id.clone(),
            detected_roles: None,
            name: "INBOX".into(),
            display_name: "收件箱".into(),
            delimiter: None,
            selectable: true,
            sync_error: None,
            roles: vec![FolderRole::Inbox],
        }]);
    }
    if a.protocol == "ews" {
        let secret = auth::credentials(a).map_err(|e| format!("读取或刷新邮箱授权失败：{e}"))?;
        let rows = ews_folders(store, a, &secret)?;
        let folders: Vec<RemoteFolder> = ews_folder_descriptors(&rows)
            .iter()
            .map(|d| crate::remote::listed_folder(&a.id, d))
            .collect();
        if !store.account(&a.id)?.same_connection(a) {
            return Err("账号连接配置已变化，请重新加载文件夹".into());
        }
        store
            .save_remote_folders(&a.id, &folders)
            .map_err(|e| format!("保存文件夹目录失败：{e}"))?;
        return store.remote_folders(Some(&a.id));
    }
    let secret = auth::credentials(a).map_err(|e| format!("读取或刷新邮箱授权失败：{e}"))?;
    guard_imap(|| {
        let session =
            imap_session(a, &secret).map_err(|e| format!("连接或登录邮件服务器失败：{e}"))?;
        discover_and_cache_folders(store, a, session)
    })
}

fn encode_remote_folder_name(value: &str) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine};
    let mut encoded = String::new();
    let mut run = Vec::<u16>::new();
    let flush = |encoded: &mut String, run: &mut Vec<u16>| {
        if run.is_empty() {
            return;
        }
        let bytes = run.drain(..).flat_map(u16::to_be_bytes).collect::<Vec<_>>();
        let base64 = STANDARD
            .encode(bytes)
            .trim_end_matches('=')
            .replace('/', ",");
        encoded.push('&');
        encoded.push_str(&base64);
        encoded.push('-');
    };
    for character in value.chars() {
        if character.is_ascii() && character != '&' {
            flush(&mut encoded, &mut run);
            encoded.push(character);
        } else if character == '&' {
            flush(&mut encoded, &mut run);
            encoded.push_str("&-");
        } else {
            let mut units = [0_u16; 2];
            run.extend_from_slice(character.encode_utf16(&mut units));
        }
    }
    flush(&mut encoded, &mut run);
    encoded
}

fn validate_remote_folder_target(
    a: &Account,
    cached: &[RemoteFolder],
    value: &str,
    action: &str,
) -> Result<String> {
    if a.protocol != "imap" {
        return Err(format!("POP3 账号不能{action}服务器文件夹"));
    }
    if !a.enabled {
        return Err(format!("请先启用此账号，再{action}服务器文件夹"));
    }
    let display_name = value.trim();
    if display_name.is_empty()
        || display_name.chars().count() > 120
        || display_name.chars().any(char::is_control)
    {
        return Err("请输入 1–120 个字符的服务器文件夹名称".into());
    }
    if display_name.eq_ignore_ascii_case("INBOX") {
        return Err("收件箱由服务器定义，不能重复创建或重命名".into());
    }
    let name = encode_remote_folder_name(display_name);
    let delimiters = cached
        .iter()
        .filter_map(|folder| folder.delimiter.as_deref())
        .filter(|delimiter| !delimiter.is_empty())
        .collect::<std::collections::BTreeSet<_>>();
    for delimiter in &delimiters {
        if name.starts_with(delimiter)
            || name.ends_with(delimiter)
            || name.split(delimiter).any(|part| part.trim().is_empty())
        {
            return Err("服务器文件夹名称不能包含空层级".into());
        }
    }
    if cached
        .iter()
        .any(|folder| folder.name.eq_ignore_ascii_case(&name))
    {
        return Err("服务器已有同名文件夹".into());
    }
    Ok(name)
}

fn validate_remote_folder_name(
    a: &Account,
    cached: &[RemoteFolder],
    value: &str,
) -> Result<String> {
    validate_remote_folder_target(a, cached, value, "创建")
}

fn validate_existing_remote_folder<'a>(
    a: &Account,
    cached: &'a [RemoteFolder],
    value: &str,
    action: &str,
) -> Result<&'a RemoteFolder> {
    if a.protocol != "imap" {
        return Err(format!("POP3 账号不能{action}服务器文件夹"));
    }
    if !a.enabled {
        return Err(format!("请先启用此账号，再{action}服务器文件夹"));
    }
    let folder = cached
        .iter()
        .find(|folder| folder.name == value)
        .ok_or_else(|| "服务器目录中未找到该文件夹，请刷新后重试".to_string())?;
    if !folder.selectable {
        return Err(format!("该服务器文件夹不可选，不能{action}"));
    }
    if folder.name.eq_ignore_ascii_case("INBOX") || !folder.roles.is_empty() {
        return Err("收件箱和特殊文件夹由服务器管理，不能重命名或删除".into());
    }
    Ok(folder)
}

pub fn create_remote_folder(
    store: &Store,
    account: &Account,
    value: &str,
) -> Result<Vec<RemoteFolder>> {
    let cached = store.remote_folders(Some(&account.id))?;
    let name = validate_remote_folder_name(account, &cached, value)?;
    let secret =
        auth::credentials(account).map_err(|error| format!("读取或刷新邮箱授权失败：{error}"))?;
    guard_imap(|| {
        let mut session = imap_session(account, &secret)
            .map_err(|error| format!("连接或登录邮件服务器失败：{error}"))?;
        match session.create(&name) {
            Ok(()) => {
                // The cached directory can be stale while another client
                // creates folders. Replace it with a real LIST result instead
                // of inserting the new folder into an old snapshot.
                let folders = discover_remote_folders(&account.id, &mut session)
                    .map_err(|error| format!("文件夹已创建，但刷新服务器目录失败：{error}"))?;
                drop(session);
                if !store.account(&account.id)?.same_connection(account) {
                    return Err("文件夹已创建，但账号连接配置已变化；请重新加载目录".into());
                }
                store.save_remote_folders(&account.id, &folders)?;
                store.log(&format!("{} 已创建服务器文件夹“{}”", account.email, name))?;
                store.remote_folders(Some(&account.id))
            }
            Err(imap::error::Error::No(message) | imap::error::Error::Bad(message)) => {
                Err(format!("服务器拒绝创建文件夹：{message}"))
            }
            Err(error) => {
                // CREATE is not safe to replay after an uncertain transport
                // result. Reconnect once only to observe whether it exists.
                drop(session);
                let mut check = imap_session(account, &secret)
                    .map_err(|_| "创建结果未确认，未自动重试；请重新加载服务器目录".to_string())?;
                let folders = discover_remote_folders(&account.id, &mut check)
                    .map_err(|_| "创建结果未确认，未自动重试；请重新加载服务器目录".to_string())?;
                drop(check);
                if folders
                    .iter()
                    .any(|folder| folder.name.eq_ignore_ascii_case(&name))
                {
                    if store.account(&account.id)?.same_connection(account) {
                        store.save_remote_folders(&account.id, &folders)?;
                    }
                    store.remote_folders(Some(&account.id))
                } else {
                    Err(format!(
                        "创建文件夹结果未确认（{error}），未自动重试；请重新加载目录后核对"
                    ))
                }
            }
        }
    })
}

pub fn rename_remote_folder(
    store: &Store,
    account: &Account,
    folder_name: &str,
    value: &str,
) -> Result<Vec<RemoteFolder>> {
    let cached = store.remote_folders(Some(&account.id))?;
    let source = validate_existing_remote_folder(account, &cached, folder_name, "重命名")?;
    let siblings = cached
        .iter()
        .filter(|folder| folder.name != source.name)
        .cloned()
        .collect::<Vec<_>>();
    let name = validate_remote_folder_target(account, &siblings, value, "重命名")?;
    if name == source.name {
        return Err("新名称与当前名称相同".into());
    }
    let source_name = source.name.clone();
    let secret =
        auth::credentials(account).map_err(|error| format!("读取或刷新邮箱授权失败：{error}"))?;
    guard_imap(|| {
        let mut session = imap_session(account, &secret)
            .map_err(|error| format!("连接或登录邮件服务器失败：{error}"))?;
        match session.rename(&source_name, &name) {
            Ok(()) => {
                let folders = discover_remote_folders(&account.id, &mut session)
                    .map_err(|error| format!("文件夹已重命名，但刷新服务器目录失败：{error}"))?;
                drop(session);
                if !store.account(&account.id)?.same_connection(account) {
                    return Err("文件夹已重命名，但账号连接配置已变化；请重新加载目录".into());
                }
                store.save_remote_folders(&account.id, &folders)?;
                store.log(&format!(
                    "{} 已将服务器文件夹“{}”重命名为“{}”",
                    account.email,
                    crate::remote::display_name(&source_name),
                    crate::remote::display_name(&name)
                ))?;
                store.remote_folders(Some(&account.id))
            }
            Err(imap::error::Error::No(message) | imap::error::Error::Bad(message)) => {
                Err(format!("服务器拒绝重命名文件夹：{message}"))
            }
            Err(error) => {
                // RENAME is not safe to replay after an uncertain transport
                // result. Reconnect once only to observe the resulting names.
                drop(session);
                let mut check = imap_session(account, &secret).map_err(|_| {
                    "重命名结果未确认，未自动重试；请重新加载服务器目录".to_string()
                })?;
                let folders = discover_remote_folders(&account.id, &mut check).map_err(|_| {
                    "重命名结果未确认，未自动重试；请重新加载服务器目录".to_string()
                })?;
                drop(check);
                if !store.account(&account.id)?.same_connection(account) {
                    return Err("重命名结果未确认，且账号连接配置已变化；请重新加载目录".into());
                }
                let source_exists = folders.iter().any(|folder| folder.name == source_name);
                let target_exists = folders.iter().any(|folder| folder.name == name);
                store.save_remote_folders(&account.id, &folders)?;
                if target_exists && !source_exists {
                    store.log(&format!(
                        "{} 已将服务器文件夹“{}”重命名为“{}”（重连后确认）",
                        account.email,
                        crate::remote::display_name(&source_name),
                        crate::remote::display_name(&name)
                    ))?;
                    store.remote_folders(Some(&account.id))
                } else {
                    Err(format!(
                        "重命名文件夹结果未确认（{error}），未自动重试；请重新加载目录后核对"
                    ))
                }
            }
        }
    })
}

pub fn delete_remote_folder(
    store: &Store,
    account: &Account,
    folder_name: &str,
) -> Result<Vec<RemoteFolder>> {
    let cached = store.remote_folders(Some(&account.id))?;
    let source = validate_existing_remote_folder(account, &cached, folder_name, "删除")?;
    let source_name = source.name.clone();
    let secret =
        auth::credentials(account).map_err(|error| format!("读取或刷新邮箱授权失败：{error}"))?;
    guard_imap(|| {
        let mut session = imap_session(account, &secret)
            .map_err(|error| format!("连接或登录邮件服务器失败：{error}"))?;
        match session.delete(&source_name) {
            Ok(()) => {
                let folders = discover_remote_folders(&account.id, &mut session)
                    .map_err(|error| format!("文件夹已删除，但刷新服务器目录失败：{error}"))?;
                drop(session);
                if !store.account(&account.id)?.same_connection(account) {
                    return Err("文件夹已删除，但账号连接配置已变化；请重新加载目录".into());
                }
                store.save_remote_folders(&account.id, &folders)?;
                store.log(&format!(
                    "{} 已删除服务器文件夹“{}”",
                    account.email,
                    crate::remote::display_name(&source_name)
                ))?;
                store.remote_folders(Some(&account.id))
            }
            Err(imap::error::Error::No(message) | imap::error::Error::Bad(message)) => {
                Err(format!("服务器拒绝删除文件夹：{message}"))
            }
            Err(error) => {
                // DELETE is also unsafe to replay. Observe the directory
                // instead of issuing a second destructive command.
                drop(session);
                let mut check = imap_session(account, &secret)
                    .map_err(|_| "删除结果未确认，未自动重试；请重新加载服务器目录".to_string())?;
                let folders = discover_remote_folders(&account.id, &mut check)
                    .map_err(|_| "删除结果未确认，未自动重试；请重新加载服务器目录".to_string())?;
                drop(check);
                if !store.account(&account.id)?.same_connection(account) {
                    return Err("删除结果未确认，且账号连接配置已变化；请重新加载目录".into());
                }
                let source_exists = folders.iter().any(|folder| folder.name == source_name);
                store.save_remote_folders(&account.id, &folders)?;
                if !source_exists {
                    store.log(&format!(
                        "{} 已删除服务器文件夹“{}”（重连后确认）",
                        account.email,
                        crate::remote::display_name(&source_name)
                    ))?;
                    store.remote_folders(Some(&account.id))
                } else {
                    Err(format!(
                        "删除文件夹结果未确认（{error}），未自动重试；请重新加载目录后核对"
                    ))
                }
            }
        }
    })
}

fn discover_and_cache_folders<T: std::io::Read + Write>(
    store: &Store,
    a: &Account,
    mut session: imap::Session<T>,
) -> Result<Vec<RemoteFolder>> {
    let folders = discover_remote_folders(&a.id, &mut session)
        .map_err(|e| format!("获取服务器文件夹失败：{e}"))?;
    // This is a dedicated read-only LIST connection. Once the tagged result
    // is complete, close it without another network round trip; a delayed or
    // absent LOGOUT receipt must not hold up or discard the valid directory.
    drop(session);
    if !store.account(&a.id)?.same_connection(a) {
        return Err("账号连接配置已变化，请重新加载文件夹".into());
    }
    store
        .save_remote_folders(&a.id, &folders)
        .map_err(|e| format!("保存文件夹目录失败：{e}"))?;
    store.remote_folders(Some(&a.id))
}
pub fn sync_folder(store: &Store, a: &Account, folder: &str) -> Result<u32> {
    sync_folder_with_updates(store, a, folder, || {})
}
pub fn sync_folder_with_updates(
    store: &Store,
    a: &Account,
    folder: &str,
    updated: impl Fn(),
) -> Result<u32> {
    if a.protocol == "ews" {
        let secret = auth::credentials(a)?;
        let t = ews_transport()?;
        return catch_unwind(AssertUnwindSafe(|| {
            sync_ews_with_transport(store, a, &secret.password, folder, &t, updated)
        }))
        .unwrap_or_else(|_| Err("EWS 响应处理异常；已下载的本地存档已保留，请重新收取".into()));
    }
    if a.protocol != "imap" {
        return sync_with_updates(store, a, updated);
    }
    let started = std::time::Instant::now();
    let control = Arc::new(ConnectionControl::default());
    let mut session =
        imap_session_using(a, &auth::credentials(a)?, Some(&control), |stream| stream)?;
    if folder.eq_ignore_ascii_case("INBOX") {
        let _ = store.log(&format!(
            "{} 收件诊断：连接与认证 {} 毫秒",
            a.email,
            started.elapsed().as_millis()
        ));
    }
    let result = catch_unwind(AssertUnwindSafe(|| {
        sync_imap_scope_controlled(
            store,
            a,
            &mut session,
            &updated,
            Some(folder),
            Some(&control),
        )
    }))
    .unwrap_or_else(|_| Err("邮件协议库处理响应异常；已下载的本地存档已保留".into()));
    finish_readonly_sync(&mut session, &control, result)
}
fn finish_readonly_sync<T: std::io::Read + Write>(
    session: &mut imap::Session<T>,
    control: &ConnectionControl,
    result: Result<u32>,
) -> Result<u32> {
    // Both genuine failures and deliberate preemption may leave unread bytes.
    // A successful yield is not permission to send LOGOUT on a stopped socket.
    if result.is_ok() && !control.stopped() {
        let _ = catch_unwind(AssertUnwindSafe(|| session.logout()));
    }
    result
}
/// Inspect a cached directory in a fresh read-only connection. Comparing UID
/// sets with a second fresh INBOX connection diagnoses selection leakage, but
/// overlapping UIDs alone never prove identical messages or authorize removal.
fn inspect_selection<T: std::io::Read + Write>(
    session: &mut imap::Session<T>,
    folder: &str,
) -> Result<(
    crate::folder_health::SelectionEvidence,
    std::collections::HashSet<u32>,
    Option<String>,
)> {
    let mailbox = match examine_verified(session, folder) {
        Ok(m) => m,
        Err(e) if e == MISSING_SELECTION => {
            return Ok((Default::default(), Default::default(), Some(e)))
        }
        Err(e)
            if e.starts_with("No Response:")
                && (e.to_ascii_lowercase().contains("select")
                    || e.to_ascii_lowercase().contains("folder not exist")) =>
        {
            return Ok((
                Default::default(),
                Default::default(),
                Some("服务器拒绝打开此目录；旧来源暂停使用，本地存档保留".into()),
            ));
        }
        Err(e) => return Err(e),
    };
    let ids = match session.uid_search("ALL") {
        Ok(ids) => ids,
        Err(imap::error::Error::No(message))
            if message.to_ascii_lowercase().contains("select")
                || message.to_ascii_lowercase().contains("folder not exist") =>
        {
            return Ok((
                crate::folder_health::SelectionEvidence {
                    exists: Some(mailbox.exists),
                    uid_count: None,
                    inbox_uid_overlap: None,
                },
                Default::default(),
                Some(
                    "服务器未真正打开该目录，拒绝读取邮件编号；旧来源暂停使用，本地存档保留".into(),
                ),
            ));
        }
        Err(e) => return Err(err(e)),
    };
    let mut exists = mailbox.exists;
    for event in session.unsolicited_responses.try_iter() {
        if let imap::types::UnsolicitedResponse::Exists(n) = event {
            exists = n;
        }
    }
    let evidence = crate::folder_health::SelectionEvidence {
        exists: Some(exists),
        uid_count: Some(ids.len()),
        inbox_uid_overlap: None,
    };
    let reason = (exists == 0 && !ids.is_empty()).then(|| INCONSISTENT_SELECTION.to_string());
    Ok((evidence, ids, reason))
}
pub fn probe_folder(
    store: &Store,
    a: &Account,
    folder: &str,
) -> Result<crate::folder_health::SelectionEvidence> {
    if !a.enabled || a.protocol != "imap" {
        return Err("请启用 IMAP 账号后重新核查".into());
    }
    let known = store
        .remote_folders(Some(&a.id))?
        .into_iter()
        .any(|f| f.name == folder && f.selectable);
    if !known {
        return Err("文件夹已不存在或不能存放邮件，请刷新目录".into());
    }
    let gate = crate::sync_control::folder_gate(&store.root, &a.id, folder)?;
    let _guard = gate
        .try_lock()
        .map_err(|_| "此目录正在收取，请稍后重新核查")?;
    let secret = auth::credentials(a)?;
    let (mut evidence, ids, reason) = guard_imap(|| {
        let mut session = imap_session(a, &secret)?;
        let selection = inspect_selection(&mut session, folder)?;
        let _ = session.logout();
        Ok(selection)
    })?;
    if !folder.eq_ignore_ascii_case("INBOX") && evidence.uid_count.is_some() {
        let inbox_gate = crate::sync_control::folder_gate(&store.root, &a.id, "INBOX")?;
        // Never block realtime delivery to run a diagnostic.
        if let Ok(_inbox_guard) = inbox_gate.try_lock() {
            // INBOX overlap is an optional diagnostic.
            if let Ok(overlap) = guard_imap(|| {
                let mut inbox = imap_session(a, &secret)?;
                let (_, inbox_ids, reason) = inspect_selection(&mut inbox, "INBOX")?;
                let _ = inbox.logout();
                Ok(reason
                    .is_none()
                    .then(|| ids.intersection(&inbox_ids).count()))
            }) {
                evidence.inbox_uid_overlap = overlap;
            }
        };
    }
    let current = store.account(&a.id)?;
    if !current.enabled || !current.same_connection(a) {
        return Err("账号已暂停或连接配置已修改，核查结果已忽略".into());
    }
    if let Some(reason) = reason {
        store.isolate_folder(a, folder, &reason, &evidence)?;
    } else if store.folder_isolated_reason(&a.id, folder)?.is_some() {
        store.isolate_folder(
            a,
            folder,
            "只读核查已通过，等待完整收取核对旧来源；本地存档保留",
            &evidence,
        )?;
    }
    let summary = match (evidence.exists, evidence.uid_count) {
        (Some(count), Some(uids)) => format!(
            "服务器报告 {count} 封邮件，返回 {uids} 个邮件编号；{}",
            if count == 0 && uids > 0 {
                "目录响应矛盾，继续隔离"
            } else {
                "旧来源须经完整收取核对"
            }
        ),
        (Some(count), None) => format!("服务器报告 {count} 封邮件，但拒绝查询邮件编号；继续隔离"),
        _ => "服务器未提供可靠的目录信息；继续隔离".into(),
    };
    store.log(&format!("文件夹「{folder}」独立只读核查：{summary}"))?;
    Ok(evidence)
}
pub fn read_remote(store: &Store, a: &Account, mail: &Mail) -> Result<Vec<u8>> {
    let (folder, remote) = store.source(&mail.id)?;
    read_remote_source(store, a, mail, &folder, &remote)
}
pub(crate) fn read_remote_source(
    _store: &Store,
    a: &Account,
    mail: &Mail,
    folder: &str,
    remote: &str,
) -> Result<Vec<u8>> {
    let secret = auth::credentials(a)?;
    let raw = if a.protocol == "imap" {
        guard_imap(|| {
            let mut session = imap_session(a, &secret)?;
            let mailbox = examine_verified(&mut session, folder)?;
            let mut pieces = remote.split(':');
            let first = pieces.next().ok_or("服务器邮件标识无效")?;
            let uid = pieces
                .next()
                .and_then(|s| s.parse::<u32>().ok())
                .ok_or("服务器邮件标识无效")?;
            if first != "content"
                && mailbox_uid_validity(&mut session, folder, &mailbox)?
                    .map(|v| v.to_string())
                    .as_deref()
                    != Some(first)
            {
                return Err("服务器文件夹已重建，请刷新后再打开邮件".into());
            }
            let response = session
                .run_command_and_read_response(format!(
                    "UID FETCH {uid} (UID FLAGS RFC822.SIZE BODY.PEEK[])"
                ))
                .map_err(err)?;
            let raw = parse_full_fetch(&response, uid)?.0.to_vec();
            let _ = session.logout();
            Ok(raw)
        })?
    } else {
        let mut pop = pop_session(a, &secret)?;
        pop_command(&mut pop, "UIDL")?;
        let uidl = String::from_utf8(pop_multiline(&mut pop)?).map_err(err)?;
        let number = uidl
            .lines()
            .find_map(|line| {
                let mut words = line.split_whitespace();
                let n = words.next()?;
                (words.next()? == remote)
                    .then(|| n.parse::<u32>().ok())
                    .flatten()
            })
            .ok_or("邮件已不在服务器上")?;
        pop_command(&mut pop, &format!("RETR {number}"))?;
        let raw = pop_multiline(&mut pop)?;
        let _ = pop_command(&mut pop, "QUIT");
        raw
    };
    let parsed = archive::parse(&raw, a, folder)?.0;
    // UID reuse must not display an unrelated message in an old open tab.
    if !mail.message_id.is_empty() && parsed.message_id != mail.message_id {
        return Err("服务器邮件标识已变化，请刷新后重试".into());
    }
    if mail.message_id.is_empty() {
        let end = raw
            .windows(4)
            .position(|p| p == b"\r\n\r\n")
            .map(|i| i + 4)
            .unwrap_or(raw.len());
        if archive::digest(&raw[..end]) != mail.hash && archive::digest(&raw) != mail.hash {
            return Err("服务器邮件内容已变化，请刷新后重试".into());
        }
    }
    Ok(raw)
}

fn parse_envelope_fetch(
    response: &[u8],
    uid: u32,
) -> Option<crate::sync_failures::SyncFailureEnvelope> {
    use imap_proto::{AttributeValue, Response};
    use mailparse::MailHeaderMap;
    let mut remaining = response;
    let mut header_bytes: Option<&[u8]> = None;
    let mut size: Option<u64> = None;
    let mut internal_date = String::new();
    while !remaining.is_empty() {
        let Ok((rest, parsed)) = imap_proto::parse_response(remaining) else {
            break;
        };
        remaining = rest;
        if let Response::Fetch(_, attributes) = parsed {
            if !attributes
                .iter()
                .any(|a| matches!(a, AttributeValue::Uid(v) if *v == uid))
            {
                continue;
            }
            for attr in attributes {
                match attr {
                    AttributeValue::Rfc822Size(v) => size = Some(u64::from(v)),
                    AttributeValue::InternalDate(raw) => {
                        if let Ok(dt) =
                            chrono::DateTime::parse_from_str(raw, "%d-%b-%Y %H:%M:%S %z")
                        {
                            internal_date = dt.to_rfc3339();
                        }
                    }
                    AttributeValue::BodySection {
                        data: Some(raw),
                        index: None,
                        ..
                    } => header_bytes = Some(raw),
                    _ => {}
                }
            }
        }
    }
    let mut envelope = crate::sync_failures::SyncFailureEnvelope {
        size,
        date: internal_date,
        ..Default::default()
    };
    if let Some(raw) = header_bytes {
        if let Ok((headers, _)) = mailparse::parse_headers(raw) {
            if let Some(subject) = headers.get_first_value("Subject") {
                envelope.subject = subject.trim().to_string();
            }
            if let Some(from) = headers.get_first_value("From") {
                envelope.sender = from.trim().to_string();
            }
            if let Some(date) = headers.get_first_value("Date") {
                if let Ok(dt) = chrono::DateTime::parse_from_rfc2822(date.trim()) {
                    envelope.date = dt.to_rfc3339();
                } else if envelope.date.is_empty() {
                    envelope.date = date.trim().to_string();
                }
            }
        }
    }
    if envelope.subject.is_empty()
        && envelope.sender.is_empty()
        && envelope.date.is_empty()
        && envelope.size.is_none()
    {
        None
    } else {
        Some(envelope)
    }
}

fn fetch_uid_envelope(
    a: &Account,
    folder: &str,
    uid: u32,
) -> Option<crate::sync_failures::SyncFailureEnvelope> {
    if cfg!(test) || a.protocol != "imap" {
        return None;
    }
    let secret = auth::credentials(a).ok()?;
    guard_imap(|| {
        let mut session = imap_session(a, &secret)?;
        let _ = examine_verified(&mut session, folder)?;
        let response = session
            .run_command_and_read_response(format!(
                "UID FETCH {uid} (UID RFC822.SIZE INTERNALDATE BODY.PEEK[HEADER.FIELDS (Subject From Date)])"
            ))
            .map_err(err)?;
        drop(session);
        Ok(parse_envelope_fetch(&response, uid))
    })
    .ok()
    .flatten()
}

pub fn resolve_sync_failure_header_only(
    store: &Store,
    a: &Account,
    folder: &str,
    remote_id: &str,
    uid: u32,
) -> Result<()> {
    if a.protocol != "imap" {
        return Err("仅 IMAP 账号支持改为仅在线加载".into());
    }
    let gate = crate::sync_control::folder_gate(&store.root, &a.id, folder)?;
    let _guard = gate
        .try_lock()
        .map_err(|_| "该文件夹正在收取邮件，请稍后重试")?;
    let secret = auth::credentials(a)?;
    let fetched = guard_imap(|| {
        let mut session = imap_session(a, &secret)?;
        let mailbox = examine_verified(&mut session, folder)?;
        if let Some((expected_validity, _)) = remote_id.split_once(':') {
            if expected_validity != "uid" && expected_validity != "content" {
                let current_validity =
                    mailbox_uid_validity(&mut session, folder, &mailbox)?.map(|v| v.to_string());
                if current_validity.as_deref() != Some(expected_validity) {
                    return Err("服务器文件夹已重建，请刷新文件夹后再试".into());
                }
            }
        }
        let response = session
            .run_command_and_read_response(format!(
                "UID FETCH {uid} (UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[HEADER])"
            ))
            .map_err(err)?;
        let _ = session.logout();
        Ok(response)
    })?;
    let (raw, size, read) = parse_header_fetch(&fetched, uid)?;
    let flags = remote_flags(&fetched)?
        .into_iter()
        .find(|(v, _, _)| *v == uid);
    let star = flags.is_some_and(|(_, _, star)| star);
    let read = flags.map_or(read, |(_, read, _)| read);
    let mut online = store.account(&a.id)?;
    if !online.enabled || !online.same_connection(a) {
        return Err("账号已暂停或连接配置已修改，操作已取消".into());
    }
    online.save_locally = false;
    let source_remote = if remote_id.starts_with("uid:") {
        format!("content:{uid}:{}", archive::digest(raw))
    } else {
        remote_id.to_string()
    };
    store.ingest_with_flags(&online, folder, &source_remote, raw, read, star)?;
    let (cc, priority, sender_on_behalf_of) = archive::header_metadata(raw).map_err(err)?;
    store.set_remote_metadata(
        &a.id,
        folder,
        &source_remote,
        size,
        None,
        &cc,
        &priority,
        &sender_on_behalf_of,
    )?;
    for (_, date) in internal_dates(&fetched)? {
        store.set_server_date(&a.id, folder, &source_remote, &date)?;
    }
    store.set_sync_failure_status(&a.id, folder, remote_id, "header_only")?;
    store.log(&format!(
        "文件夹「{}」UID {uid} 已改为仅在线加载邮件头，跳过重复完整下载",
        crate::remote::display_name(folder)
    ))?;
    Ok(())
}

pub fn retry_sync_failure(
    store: &Store,
    a: &Account,
    folder: &str,
    remote_id: &str,
    uid: u32,
) -> Result<()> {
    if a.protocol != "imap" {
        return Err("仅 IMAP 账号支持单封重试".into());
    }
    let gate = crate::sync_control::folder_gate(&store.root, &a.id, folder)?;
    let _guard = gate
        .try_lock()
        .map_err(|_| "该文件夹正在收取邮件，请稍后重试")?;
    let secret = auth::credentials(a)?;
    let full = store.should_save_folder(a, folder)?;
    let stage = if full {
        format!("下载 UID {uid} 的完整邮件")
    } else {
        format!("下载 UID {uid} 的邮件头与结构")
    };
    let fetched = guard_imap(|| {
        let mut session = imap_session(a, &secret)?;
        let mailbox = examine_verified(&mut session, folder)?;
        if let Some((expected_validity, _)) = remote_id.split_once(':') {
            if expected_validity != "uid" && expected_validity != "content" {
                let current_validity =
                    mailbox_uid_validity(&mut session, folder, &mailbox)?.map(|v| v.to_string());
                if current_validity.as_deref() != Some(expected_validity) {
                    return Err("服务器文件夹已重建，请刷新文件夹后再试".into());
                }
            }
        }
        let command = if full {
            format!("UID FETCH {uid} (UID FLAGS INTERNALDATE RFC822.SIZE BODY.PEEK[])")
        } else {
            format!("UID FETCH {uid} (UID FLAGS INTERNALDATE RFC822.SIZE BODYSTRUCTURE BODY.PEEK[HEADER])")
        };
        let response = session
            .run_command_and_read_response(command)
            .map_err(err)?;
        let _ = session.logout();
        Ok(response)
    });
    let fetched = match fetched {
        Ok(data) => data,
        Err(reason) => {
            let envelope = fetch_uid_envelope(a, folder, uid);
            let _ = store.record_sync_failure(
                &a.id,
                folder,
                remote_id,
                uid,
                &stage,
                &reason,
                envelope.as_ref(),
            );
            return Err(crate::sync_failures::format_uid_failure_message(
                folder,
                uid,
                &stage,
                &reason,
                envelope.as_ref(),
            ));
        }
    };
    let parsed = if full {
        parse_full_fetch(&fetched, uid)
    } else {
        parse_header_fetch(&fetched, uid)
    };
    let (raw, size, read) = match parsed {
        Ok(parts) => parts,
        Err(reason) => {
            let envelope = fetch_uid_envelope(a, folder, uid);
            let _ = store.record_sync_failure(
                &a.id,
                folder,
                remote_id,
                uid,
                &stage,
                &reason,
                envelope.as_ref(),
            );
            return Err(crate::sync_failures::format_uid_failure_message(
                folder,
                uid,
                &stage,
                &reason,
                envelope.as_ref(),
            ));
        }
    };
    let flags = remote_flags(&fetched)?
        .into_iter()
        .find(|(v, _, _)| *v == uid);
    let star = flags.is_some_and(|(_, _, star)| star);
    let read = flags.map_or(read, |(_, read, _)| read);
    let mut latest = store.account(&a.id)?;
    if !latest.enabled || !latest.same_connection(a) {
        return Err("账号已暂停或连接配置已修改，操作已取消".into());
    }
    latest.save_locally = full;
    let source_remote = if remote_id.starts_with("uid:") {
        format!("content:{uid}:{}", archive::digest(raw))
    } else {
        remote_id.to_string()
    };
    store.ingest_with_flags(&latest, folder, &source_remote, raw, read, star)?;
    if !full {
        let attachments = header_attachments(&fetched, uid)?;
        let (cc, priority, sender_on_behalf_of) = archive::header_metadata(raw).map_err(err)?;
        store.set_remote_metadata(
            &a.id,
            folder,
            &source_remote,
            size,
            attachments,
            &cc,
            &priority,
            &sender_on_behalf_of,
        )?;
    }
    for (_, date) in internal_dates(&fetched)? {
        store.set_server_date(&a.id, folder, &source_remote, &date)?;
    }
    store.clear_sync_failure(&a.id, folder, remote_id)?;
    store.clear_account_error_if_no_failures(&a.id)?;
    store.log(&format!(
        "文件夹「{}」UID {uid} 重试收取成功",
        crate::remote::display_name(folder)
    ))?;
    Ok(())
}

fn header_attachments(response: &[u8], uid: u32) -> Result<Option<bool>> {
    use imap_proto::{AttributeValue, BodyStructure, Response};
    fn contains(body: &BodyStructure<'_>) -> bool {
        let common = match body {
            BodyStructure::Basic { common, .. }
            | BodyStructure::Text { common, .. }
            | BodyStructure::Message { common, .. }
            | BodyStructure::Multipart { common, .. } => common,
        };
        if matches!(body, BodyStructure::Multipart { .. })
            && common.ty.ty.eq_ignore_ascii_case("multipart")
            && common.ty.subtype.eq_ignore_ascii_case("encrypted")
        {
            // RFC 3156 PGP/MIME wraps ciphertext in encrypted.asc; do not report
            // the cryptographic wrapper itself as a user attachment.
            return false;
        }
        if common.ty.ty.eq_ignore_ascii_case("application")
            && (common.ty.subtype.eq_ignore_ascii_case("pgp-signature")
                || common.ty.subtype.eq_ignore_ascii_case("pgp-encrypted"))
        {
            return false;
        }
        if common
            .disposition
            .as_ref()
            .is_some_and(|d| d.ty.eq_ignore_ascii_case("attachment"))
            || common.ty.params.iter().flatten().any(|(key, _)| {
                key.eq_ignore_ascii_case("name") || key.eq_ignore_ascii_case("filename")
            })
        {
            return true;
        }
        match body {
            BodyStructure::Multipart { bodies, .. } => bodies.iter().any(contains),
            BodyStructure::Message { .. } => true,
            _ => false,
        }
    }
    let mut remaining = response;
    while !remaining.is_empty() {
        let (rest, response) =
            imap_proto::parse_response(remaining).map_err(|_| "服务器 MIME 结构响应无效")?;
        remaining = rest;
        if let Response::Fetch(_, attributes) = response {
            if attributes
                .iter()
                .any(|a| matches!(a,AttributeValue::Uid(v) if *v==uid))
            {
                if let Some(body) = attributes.iter().find_map(|a| {
                    if let AttributeValue::BodyStructure(body) = a {
                        Some(body)
                    } else {
                        None
                    }
                }) {
                    return Ok(Some(contains(body)));
                }
            }
        }
    }
    Ok(None)
}
#[cfg(test)]
mod remote_tests {
    use super::*;
    #[test]
    fn protocol_panic_returns_an_error_without_poisoning_the_folder_gate() {
        let gate = crate::sync_control::FolderGate::default();
        {
            let _folder = gate.lock().unwrap();
            let result: Result<()> = guard_imap(|| panic!("synthetic protocol parser panic"));
            assert!(result.unwrap_err().contains("邮件协议库处理响应异常"));
        }
        assert!(gate.try_lock().is_ok());
    }

    fn attachment_name_fixture(value: &[u8], literal: bool) -> (Vec<u8>, Vec<u8>) {
        let raw = b"From: sender@example.com\r\nSubject: Legacy attachment\r\nDate: Mon, 29 Mar 2021 17:48:00 +0800\r\n\r\n".to_vec();
        // Match the observed shape, with entirely synthetic names and headers.
        let mut response = b"* 706 FETCH (UID 1339 FLAGS (\\Seen) INTERNALDATE \"29-Mar-2021 17:48:00 +0800\" RFC822.SIZE 108692 BODYSTRUCTURE ((\"TEXT\" \"HTML\" (\"charset\" \"UTF-8\") NIL NIL \"BASE64\" 96788 1242 NIL NIL NIL)(\"APPLICATION\" \"OCTET-STREAM\" (\"name\" \"encoded-name\") \"synthetic-content-id\" NIL \"BASE64\" 9294 NIL (\"attachment\" (\"filename\" ".to_vec();
        if literal {
            response.extend_from_slice(format!("{{{}}}\r\n", value.len()).as_bytes());
            response.extend_from_slice(value);
        } else {
            response.push(b'"');
            response.extend_from_slice(value);
            response.push(b'"');
        }
        response.extend_from_slice(
            b")) NIL) \"MIXED\" (\"BOUNDARY\" \"synthetic-boundary\") NIL NIL) ",
        );
        response.extend_from_slice(format!("BODY[HEADER] {{{}}}\r\n", raw.len()).as_bytes());
        response.extend_from_slice(&raw);
        response.extend_from_slice(b")\r\na2 OK FETCH completed\r\n");
        (response, raw)
    }
    #[test]
    fn legacy_filename_metadata_keeps_headers_attachment_and_following_completion() {
        for literal in [false, true] {
            let (response, raw) = attachment_name_fixture(b"legacy_\xd6\xd0\xce\xc4.pdf", literal);
            let (headers, size, read) = parse_header_fetch(&response, 1339).unwrap();
            assert_eq!(headers, raw);
            assert_eq!(size, Some(108692));
            assert!(read);
            assert_eq!(header_attachments(&response, 1339).unwrap(), Some(true));
            assert_eq!(
                internal_dates(&response).unwrap()[0].1,
                "2021-03-29T17:48:00+08:00"
            );
            let (rest, _) = imap_proto::parse_response(&response).unwrap();
            assert!(imap_proto::parse_response(rest).unwrap().0.is_empty());
            // A header FETCH must still never be treated as complete MIME.
            assert!(parse_full_fetch(&response, 1339).is_err());
            assert!(response.windows(4).any(|v| v == b"\xd6\xd0\xce\xc4"));
        }
    }
    #[test]
    fn valid_utf8_filename_remains_exact_in_structure() {
        let filename = "测试附件.pdf";
        let (response, _) = attachment_name_fixture(filename.as_bytes(), false);
        let (_, imap_proto::Response::Fetch(_, attrs)) =
            imap_proto::parse_response(&response).unwrap()
        else {
            panic!("not FETCH")
        };
        let body = attrs
            .iter()
            .find_map(|a| match a {
                imap_proto::AttributeValue::BodyStructure(body) => Some(body),
                _ => None,
            })
            .unwrap();
        let imap_proto::BodyStructure::Multipart { bodies, .. } = body else {
            panic!("not multipart")
        };
        let imap_proto::BodyStructure::Basic { common, .. } = &bodies[1] else {
            panic!("not attachment")
        };
        assert_eq!(
            common
                .disposition
                .as_ref()
                .unwrap()
                .params
                .as_ref()
                .unwrap()[0],
            ("filename", filename)
        );
    }
    #[test]
    fn filename_compatibility_does_not_relax_other_parameters_or_encoding() {
        for structure in [
            b"* 1 FETCH (BODYSTRUCTURE (\"TEXT\" \"HTML\" (\"charset\" \"\xff\") NIL NIL \"BASE64\" 4 1))\r\n".as_slice(),
            b"* 1 FETCH (BODYSTRUCTURE ((\"TEXT\" \"HTML\" NIL NIL NIL \"7BIT\" 4 1) \"MIXED\" (\"boundary\" \"\xff\")))\r\n".as_slice(),
            b"* 1 FETCH (BODYSTRUCTURE (\"APPLICATION\" \"OCTET-STREAM\" NIL NIL NIL \"\xff\" 4))\r\n".as_slice(),
        ] {
            assert!(imap_proto::parse_response(structure).is_err());
        }
    }
    #[test]
    fn legacy_filename_compatibility_rejects_truncated_values_and_header_literals() {
        for literal in [false, true] {
            let (response, _) = attachment_name_fixture(b"legacy_\xff.pdf", literal);
            let start = response.windows(7).position(|v| v == b"legacy_").unwrap();
            assert!(imap_proto::parse_response(&response[..start + 8]).is_err());
            let header = response.windows(5).position(|v| v == b"From:").unwrap();
            assert!(imap_proto::parse_response(&response[..header + 10]).is_err());
        }
    }
    #[test]
    fn nil_transfer_encoding_keeps_multipart_headers_and_following_response() {
        use imap_proto::{
            parse_response, AttributeValue, BodyStructure, ContentEncoding, Response,
        };
        // Sanitized structure observed on Tencent: the plain alternative has
        // no Content-Transfer-Encoding header, reported as an unquoted NIL.
        let raw = b"From: sender@example.com\r\nSubject: Missing encoding\r\n\r\n";
        let mut response = b"* 1 FETCH (UID 12 FLAGS (\\Seen) RFC822.SIZE 5500 BODYSTRUCTURE ((\"TEXT\" \"PLAIN\" (\"charset\" \"UTF-8\" \"format\" \"flowed\" \"delsp\" \"yes\") NIL NIL NIL 364 12 NIL NIL NIL)(\"TEXT\" \"HTML\" (\"charset\" \"UTF-8\") NIL NIL \"QUOTED-PRINTABLE\" 664 12 NIL NIL NIL) \"ALTERNATIVE\" (\"BOUNDARY\" \"synthetic-boundary\") NIL NIL) ".to_vec();
        response.extend_from_slice(format!("BODY[HEADER] {{{}}}\r\n", raw.len()).as_bytes());
        response.extend_from_slice(raw);
        response.extend_from_slice(b")\r\n");
        let (headers, size, read) = parse_header_fetch(&response, 12).unwrap();
        assert_eq!(headers, raw);
        assert_eq!(size, Some(5500));
        assert!(read);
        assert_eq!(header_attachments(&response, 12).unwrap(), Some(false));
        let (_, parsed) = parse_response(&response).unwrap();
        let Response::Fetch(_, attributes) = parsed else {
            panic!("not a FETCH")
        };
        let parts = attributes
            .iter()
            .find_map(|attr| match attr {
                AttributeValue::BodyStructure(BodyStructure::Multipart { bodies, .. }) => {
                    Some(bodies)
                }
                _ => None,
            })
            .unwrap();
        let BodyStructure::Text { other, .. } = &parts[0] else {
            panic!("not TEXT")
        };
        assert_eq!(other.transfer_encoding, ContentEncoding::SevenBit);
        let BodyStructure::Text { other, .. } = &parts[1] else {
            panic!("not TEXT")
        };
        assert_eq!(other.transfer_encoding, ContentEncoding::QuotedPrintable);
        assert!(parse_response(&response[..response.len() - 5]).is_err());
        response.extend_from_slice(b"a7 OK FETCH completed\r\n");
        let (remaining, _) = parse_response(&response).unwrap();
        let (remaining, _) = parse_response(remaining).unwrap();
        assert!(remaining.is_empty());
    }
    #[test]
    fn headers_and_internal_dates_preserve_old_dates_without_full_download() {
        let raw = b"From: a@example.com\r\nSubject: Old mail\r\n\r\n";
        let mut response=format!("* 1 FETCH (UID 12 FLAGS (\\Seen) INTERNALDATE \"29-Mar-2021 17:48:00 +0800\" RFC822.SIZE 900 BODY[HEADER] {{{}}}\r\n",raw.len()).into_bytes();
        response.extend_from_slice(raw);
        response.extend_from_slice(b")\r\n");
        let (headers, size, read) = parse_header_fetch(&response, 12).unwrap();
        assert_eq!(headers, raw);
        assert_eq!(size, Some(900));
        assert!(read);
        assert_eq!(
            internal_dates(&response).unwrap()[0].1,
            "2021-03-29T17:48:00+08:00"
        );
        assert!(parse_full_fetch(&response, 12).is_err());
    }
}

#[cfg(test)]
mod diagnostic_tests {
    use super::*;
    #[test]
    fn uid_search_response_shape_keeps_bounded_edges_and_failure_context() {
        let mut response = b"* SEARCH ".to_vec();
        response.extend(b"888888 ".repeat(512));
        response.extend_from_slice(b"\r\n");
        let failed_frame = response.len();
        response.extend_from_slice(b"* eSeArCh (TAG \"private-tag\") UID ALL 999999\r\n");
        response.extend(b"888888 ".repeat(512));
        response.extend_from_slice(b"\t\r\na5 BAD \xffprivate\n");
        let shape = uid_search_response_shape(&response, Some(failed_frame));
        assert!(shape.starts_with("*␠SEARCH␠<n>"));
        assert_eq!(shape.matches("<omitted:").count(), 2);
        assert!(shape.contains("*␠eSeArCh␠(TAG␠\"<text>\")␠UID␠ALL␠<n>"));
        assert!(shape.ends_with("\\t\\r\\n<text>␠BAD␠<non-UTF-8>\\n"));
        assert!(!shape.contains("888888"));
        assert!(!shape.contains("private"));
        assert!(shape.chars().count() < 400);
        let literal =
            b"* 1 FETCH (BODY[] {25+}\r\nprivate MAIL OK NO SEARCH\r\n)\r\na5 OK finished\r\n";
        let shape = uid_search_response_shape(literal, Some(literal.len() - 16));
        assert!(shape.ends_with("{<n>+}\\r\\n<literal-omitted>"));
        assert!(!shape.contains("SEARCH"));
    }
    #[test]
    fn protocol_outline_redacts_private_strings_and_mime_literals() {
        let data = b"* 3 FETCH (UID 42 BODYSTRUCTURE (\"TEXT\" \"private@example.com\" NIL) BODY[HEADER] {22}\r\nprivate mail content!! INTERNALDATE \"secret date\")\r\n";
        let result = response_outline(data);
        assert!(result.contains("UID 42"));
        assert!(result.contains("<literal>"));
        assert!(!result.contains("private"));
        assert!(!result.contains("secret"));
        assert!(!result.contains("example"));
    }
    #[test]
    fn protocol_outline_shows_only_fixed_mime_tokens_and_invalid_utf8_length() {
        let data = b"* 1 FETCH (BODYSTRUCTURE (\"IMAGE\" \"JPEG\" (\"NAME\" \"\xd6\xd0\xce\xc4.jpg\") NIL NIL \"BASE64\" 9294 NIL (\"INLINE\" (\"FILENAME\" \"secret.png\")) NIL))\r\n";
        let result = response_outline(data);
        assert!(result.contains("\"IMAGE\" \"JPEG\""));
        assert!(result.contains("\"NAME\" \"<non-utf8:8 bytes>\""));
        assert!(result.contains("\"BASE64\""));
        assert!(result.contains("\"INLINE\""));
        assert!(!result.contains("secret"));
        assert!(!result.contains(".jpg"));
        assert!(!result.contains(".png"));
    }
    #[test]
    fn protocol_outline_keeps_escaped_and_unterminated_values_private() {
        for data in [
            b"\"TEXT\\\"private\"".as_slice(),
            b"\"unclosed private".as_slice(),
        ] {
            assert!(!response_outline(data).contains("private"));
        }
    }
}

pub(crate) fn apply_server_flag(
    store: &Store,
    a: &Account,
    op: &crate::operations::Operation,
) -> std::result::Result<(), crate::operations::Failure> {
    use crate::operations::Failure;
    let secret = auth::credentials(a).map_err(Failure::Retry)?;
    if a.protocol == "ews" {
        let t = ews_transport().map_err(Failure::Retry)?;
        return apply_ews_read_with_transport(store, a, &secret.password, op, &t);
    }
    let mut session = imap_session(a, &secret).map_err(Failure::Retry)?;
    let result = apply_flag_session(&mut session, op);
    // Dropping the connection does not expunge. Never issue CLOSE/EXPUNGE.
    drop(session);
    result
}
fn flag_error(stage: &str, e: imap::error::Error) -> crate::operations::Failure {
    use crate::operations::Failure;
    match e {
        imap::error::Error::No(_) | imap::error::Error::Bad(_) => {
            if e.to_string()
                .to_ascii_lowercase()
                .contains("need to select first")
            {
                Failure::Blocked(format!(
                    "{stage}失败：服务器未保持该文件夹的选择状态，无法同步此目录。本地状态已保留"
                ))
            } else {
                Failure::Blocked(format!("{stage}失败，服务器拒绝状态同步：{e}"))
            }
        }
        _ => Failure::Retry(format!("{stage}连接失败，将自动重试：{e}")),
    }
}
fn apply_flag_session<T: std::io::Read + Write>(
    session: &mut imap::Session<T>,
    op: &crate::operations::Operation,
) -> std::result::Result<(), crate::operations::Failure> {
    use crate::operations::{remote_identity, Failure};
    use imap::types::Flag;
    let blocked = |s: &str| Failure::Blocked(s.into());
    let (validity, uid, content_hash) =
        remote_identity(&op.remote_id).ok_or_else(|| blocked("服务器邮件标识无效，请重新收取"))?;
    let flag = match op.action.as_str() {
        "read" => Flag::Seen,
        "star" => Flag::Flagged,
        _ => return Err(blocked("不支持的服务器动作")),
    };
    // SELECT is deliberately the last mailbox selection before STORE. STATUS
    // may deselect on Tencent servers, so don't use the read-only recovery helper.
    let mailbox = session
        .select(&op.folder)
        .map_err(|e| flag_error("打开文件夹", e))?;
    if let Some(expected) = validity {
        if mailbox.uid_validity != Some(expected) {
            return Err(blocked(
                "服务器文件夹的邮件标识已变化或无法确认，请重新收取后再操作",
            ));
        }
    }
    if !mailbox.permanent_flags.is_empty() && !mailbox.permanent_flags.contains(&flag) {
        return Err(blocked("该服务器文件夹不允许永久修改此状态"));
    }
    let uid = uid.to_string();
    if let Some(expected_hash) = content_hash {
        // For servers without UIDVALIDITY, content identities are checked in
        // this selected session. Support both archived MIME and online headers.
        let raw = session
            .uid_fetch(&uid, "(UID BODY.PEEK[])")
            .map_err(|e| flag_error("核对完整邮件", e))?;
        let message = raw
            .iter()
            .find(|m| m.uid.map(|u| u.to_string()) == Some(uid.clone()))
            .ok_or_else(|| blocked("原邮件已从服务器移除，本地存档保留"))?;
        let body = message
            .body()
            .ok_or_else(|| blocked("服务器未返回可验证的原邮件"))?;
        let full_matches = archive::digest(body) == expected_hash;
        drop(raw);
        if !full_matches {
            let headers = session
                .uid_fetch(&uid, "(UID BODY.PEEK[HEADER])")
                .map_err(|e| flag_error("核对邮件头", e))?;
            let message = headers
                .iter()
                .find(|m| m.uid.map(|u| u.to_string()) == Some(uid.clone()))
                .ok_or_else(|| blocked("原邮件已从服务器移除，本地存档保留"))?;
            if message
                .header()
                .is_none_or(|h| archive::digest(h) != expected_hash)
            {
                return Err(blocked(
                    "服务器邮件内容与本地来源不一致，请重新收取后再操作",
                ));
            }
        }
    }
    let before = session
        .uid_fetch(&uid, "(UID FLAGS)")
        .map_err(|e| flag_error("读取邮件状态", e))?;
    let message = before
        .iter()
        .find(|m| m.uid.map(|u| u.to_string()) == Some(uid.clone()))
        .ok_or_else(|| blocked("原邮件已从服务器移除，本地存档保留"))?;
    if message.flags().contains(&flag) == op.value {
        return Ok(());
    }
    drop(before);
    let name = if op.action == "read" {
        "\\Seen"
    } else {
        "\\Flagged"
    };
    let direction = if op.value { "+" } else { "-" };
    session
        .uid_store(&uid, format!("{direction}FLAGS.SILENT ({name})"))
        .map_err(|e| flag_error("提交邮件状态", e))?;
    let after = session
        .uid_fetch(&uid, "(UID FLAGS)")
        .map_err(|e| flag_error("确认邮件状态", e))?;
    let message = after
        .iter()
        .find(|m| m.uid.map(|u| u.to_string()) == Some(uid.clone()))
        .ok_or_else(|| blocked("同步期间原邮件已移除，本地存档保留"))?;
    if message.flags().contains(&flag) != op.value {
        return Err(blocked("服务器未保存状态修改，可能为只读文件夹"));
    }
    Ok(())
}

// imap 2.4 consumes the tagged completion (including COPYUID). Capture only
// this command's bounded response in memory; never record credentials or MIME.
#[derive(Default, Debug)]
struct CopyCapture {
    enabled: bool,
    input: Vec<u8>,
    output: Vec<u8>,
    overflow: bool,
}
#[derive(Debug)]
struct CopyStream<T> {
    inner: T,
    capture: Arc<Mutex<CopyCapture>>,
}
impl<T: std::io::Read> std::io::Read for CopyStream<T> {
    fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buffer)?;
        if let Ok(mut capture) = self.capture.lock() {
            if capture.enabled {
                if capture.input.len() + n <= 65536 {
                    capture.input.extend_from_slice(&buffer[..n]);
                } else {
                    capture.overflow = true;
                }
            }
        }
        Ok(n)
    }
}
impl<T: Write> Write for CopyStream<T> {
    fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(buffer)?;
        if let Ok(mut capture) = self.capture.lock() {
            if capture.enabled {
                if capture.output.len() + n <= 8192 {
                    capture.output.extend_from_slice(&buffer[..n]);
                } else {
                    capture.overflow = true;
                }
            }
        }
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}
fn copy_receipt(
    capture: &CopyCapture,
    uid: u32,
    target_validity: u32,
) -> Result<crate::directory_operations::CopyReceipt> {
    use imap_proto::{Response, Status};
    if capture.overflow {
        return Err("复制确认响应过大，结果未确认；请核对目标目录".into());
    }
    let command = std::str::from_utf8(&capture.output).map_err(err)?;
    let tag = command
        .split_whitespace()
        .next()
        .ok_or("复制命令标识缺失")?;
    let mut remaining = capture.input.as_slice();
    while !remaining.is_empty() {
        let (rest, response) =
            imap_proto::parse_response(remaining).map_err(|_| "复制确认响应无效或未完整传输")?;
        remaining = rest;
        if let Response::Done {
            tag: actual,
            status: Status::Ok,
            information: Some(info),
            ..
        } = response
        {
            if actual.as_bytes() != tag.as_bytes() {
                continue;
            }
            let code = info
                .strip_prefix('[')
                .and_then(|s| s.split_once(']').map(|(v, _)| v))
                .ok_or("服务器已接受复制，但未返回 COPYUID；请核对目标目录，不会自动重复复制")?;
            let fields: Vec<_> = code.split_whitespace().collect();
            let one_uid = |s: &str| -> Option<u32> {
                if let Some((a, b)) = s.split_once(':') {
                    if a != b {
                        return None;
                    }
                    return a.parse().ok().filter(|n| *n > 0);
                }
                s.parse().ok().filter(|n| *n > 0)
            };
            if fields.len() != 4
                || !fields[0].eq_ignore_ascii_case("COPYUID")
                || one_uid(fields[1]) != Some(target_validity)
                || one_uid(fields[2]) != Some(uid)
            {
                return Err("复制确认的来源或目标邮件标识不匹配；请核对目标目录".into());
            }
            return Ok(crate::directory_operations::CopyReceipt {
                validity: target_validity,
                uid: one_uid(fields[3]).ok_or("复制目标邮件编号无效")?,
            });
        }
    }
    Err("复制完成确认缺失；请核对目标目录，不会自动重复复制".into())
}
// RFC 6851 recommends untagged COPYUID before EXPUNGE. Sequence numbers
// cannot prove which UID disappeared; source absence is verified separately.
fn move_receipt(
    capture: &CopyCapture,
    uid: u32,
    target_validity: u32,
) -> Result<crate::directory_operations::CopyReceipt> {
    use imap_proto::{Response, Status};
    if capture.overflow {
        return Err("移动确认响应过大，请核对原目录和目标目录，不会自动重发".into());
    }
    let command = std::str::from_utf8(&capture.output).map_err(err)?;
    let tag = command
        .split_whitespace()
        .next()
        .ok_or("移动命令标识缺失")?;
    let mut remaining = capture.input.as_slice();
    let mut receipt: Option<crate::directory_operations::CopyReceipt> = None;
    let mut completed = false;
    while !remaining.is_empty() {
        let (rest, response) =
            imap_proto::parse_response(remaining).map_err(|_| "移动确认响应无效或未完整传输")?;
        remaining = rest;
        let info = match response {
            Response::Data {
                status: Status::Ok,
                information,
                ..
            } => information,
            Response::Done {
                tag: actual,
                status,
                information,
                ..
            } if actual.as_bytes() == tag.as_bytes() => {
                if !matches!(status, Status::Ok | Status::No | Status::Bad) {
                    return Err("移动响应状态无效".into());
                }
                completed = true;
                information
            }
            _ => None,
        };
        let Some(code) = info
            .and_then(|s| s.strip_prefix('['))
            .and_then(|s| s.split_once(']').map(|(v, _)| v))
        else {
            continue;
        };
        let fields: Vec<_> = code.split_whitespace().collect();
        if fields
            .first()
            .is_none_or(|s| !s.eq_ignore_ascii_case("COPYUID"))
        {
            continue;
        }
        let one = |s: &str| -> Option<u32> {
            let (a, b) = s.split_once(':').unwrap_or((s, s));
            if a != b {
                return None;
            }
            a.parse().ok().filter(|n| *n > 0)
        };
        if fields.len() != 4
            || one(fields[1]) != Some(target_validity)
            || one(fields[2]) != Some(uid)
        {
            return Err(format!("移动回执标识不匹配：预期目录 UIDVALIDITY={target_validity}、来源 UID={uid}；返回目录 UIDVALIDITY={:?}、来源 UID={:?}。请核对两个目录",fields.get(1).and_then(|s|one(s)),fields.get(2).and_then(|s|one(s))));
        }
        let next = crate::directory_operations::CopyReceipt {
            validity: target_validity,
            uid: one(fields[3]).ok_or("移动目标邮件编号无效")?,
        };
        if receipt.as_ref().is_some_and(|r| r.uid != next.uid) {
            return Err("移动返回了相互矛盾的目标编号，请核对两个目录".into());
        }
        receipt = Some(next);
    }
    if !completed {
        return Err("移动完成响应缺失，请核对两个目录，不会自动重发".into());
    }
    receipt.ok_or("移动未返回可靠的 COPYUID，请核对两个目录，不会自动重发".into())
}
pub(crate) fn apply_copy(
    store: &Store,
    op: &crate::directory_operations::DirectoryOperation,
) -> Result<()> {
    let account = store.validate_copy(op)?;
    let secret = auth::credentials(&account)?;
    let capture = Arc::new(Mutex::new(CopyCapture::default()));
    let mut session = imap_session_using(&account, &secret, None, |inner| CopyStream {
        inner,
        capture: capture.clone(),
    })?;
    // Native MOVE is preferred; compatibility uses journaled COPY then UID-only cleanup.
    // Neither path ever issues plain EXPUNGE or CLOSE.
    apply_copy_session(store, op, &mut session, &capture)
}
fn verify_directory_target<T: std::io::Read + Write>(
    op: &crate::directory_operations::DirectoryOperation,
    session: &mut imap::Session<T>,
) -> Result<()> {
    let receipt = op.receipt.as_ref().ok_or("文件夹操作确认缺失")?;
    let mailbox = examine_verified(session, &op.target)?;
    if mailbox.uid_validity != Some(receipt.validity) {
        return Err("目标目录的邮件标识已变化，保留确认记录，请重新收取核对".into());
    }
    let messages = session
        .uid_fetch(receipt.uid.to_string(), "(UID BODY.PEEK[])")
        .map_err(err)?;
    let raw = messages
        .iter()
        .find(|m| m.uid == Some(receipt.uid))
        .and_then(|m| m.body())
        .ok_or("已保存回执，但尚未读取到目标邮件；稍后只读核对")?;
    if archive::digest(raw) != op.content_hash {
        return Err("目标内容与原邮件不一致；保留确认记录，请重新核对".into());
    }
    drop(messages);
    Ok(())
}
fn verify_copy_session<T: std::io::Read + Write>(
    store: &Store,
    op: &crate::directory_operations::DirectoryOperation,
    session: &mut imap::Session<T>,
) -> Result<()> {
    verify_directory_target(op, session)?;
    if op.kind == "move" {
        let (validity, uid, _) =
            crate::operations::remote_identity(&op.remote_id).ok_or("移动来源标识缺失")?;
        let source = examine_verified(session, &op.folder)?;
        if validity.is_none() || source.uid_validity != validity {
            return Err("移动后原目录的 UIDVALIDITY 已变化，无法确认原编号已移除；保留回执".into());
        }
        // UID FETCH may legally return no FETCH data when the UID is absent.
        // Verify only this UID; unrelated EXPUNGE sequence numbers are ignored.
        let remaining = session.uid_fetch(uid.to_string(), "(UID)").map_err(err)?;
        if !remaining.is_empty() {
            return Err(
                "目标全文已确认，但原邮件仍存在或原目录响应异常；稍后只读核对，不会重发移动".into(),
            );
        }
    }
    store.complete_copy(op)
}
/// RFC 4315: only the exact UID is marked/expunged after proving a durable target.
/// A crash after submit_move_cleanup switches to read-only recovery; it never
/// silently repeats COPY, STORE or EXPUNGE. Explicit continuation rechecks both copies.
fn cleanup_move_session<T: std::io::Read + Write>(
    store: &Store,
    op: &crate::directory_operations::DirectoryOperation,
    session: &mut imap::Session<T>,
) -> Result<()> {
    if op.kind != "move" || op.strategy.as_deref() != Some("copy-delete") || op.receipt.is_none() {
        return Err("兼容移动缺少已保存的目标确认".into());
    }
    let caps = session.capabilities().map_err(err)?;
    if !caps.has_str("UIDPLUS") && !caps.has_str("IMAP4rev2") {
        return Err("服务器不支持精确 UID EXPUNGE，目标副本保留，原邮件未移除".into());
    }
    drop(caps);
    verify_directory_target(op, session)?;
    let (validity, uid, _) =
        crate::operations::remote_identity(&op.remote_id).ok_or("来源编号无效")?;
    let source = session.select(&op.folder).map_err(err)?;
    if validity.is_none() || source.uid_validity != validity {
        return Err("原目录 UIDVALIDITY 已变化，目标副本保留，未移除原邮件".into());
    }
    let messages = session
        .uid_fetch(uid.to_string(), "(UID BODY.PEEK[])")
        .map_err(err)?;
    if messages.is_empty() {
        // Another client may already have finished removal. No cleanup write is needed.
        return store.complete_copy(op);
    }
    let raw = messages
        .iter()
        .find(|m| m.uid == Some(uid))
        .and_then(|m| m.body())
        .ok_or("原目录响应异常，未移除原邮件")?;
    if archive::digest(raw) != op.content_hash {
        return Err("原邮件全文已变化，目标副本保留，未移除原邮件".into());
    }
    drop(messages);
    if !source.permanent_flags.is_empty()
        && !source.permanent_flags.contains(&imap::types::Flag::Deleted)
    {
        return Err("原目录不允许删除标记，两个副本保留".into());
    }
    // Last durable boundary before any source mutation; changes to credentials,
    // isolation, trusted sources or pending flag work are checked in the transaction.
    store.submit_move_cleanup(op)?;
    session
        .uid_store(uid.to_string(), "+FLAGS.SILENT (\\Deleted)")
        .map_err(|e| format!("原目录移除已提交：{e}；先只读核对，不会自动再次移除"))?;
    let flags = session
        .uid_fetch(uid.to_string(), "(UID FLAGS)")
        .map_err(err)?;
    if !flags
        .iter()
        .any(|m| m.uid == Some(uid) && m.flags().contains(&imap::types::Flag::Deleted))
    {
        return Err("未确认原邮件的删除标记，未执行 UID EXPUNGE；请只读核对".into());
    }
    drop(flags);
    session
        .run_command_and_read_response(format!("UID EXPUNGE {uid}"))
        .map_err(|e| format!("精确移除已提交：{e}；先只读核对，不会自动重复移除"))?;
    // Re-read the target as well: do not retire the local source solely on an OK.
    verify_copy_session(store, op, session)
}
fn apply_copy_session<T: std::io::Read + Write>(
    store: &Store,
    op: &crate::directory_operations::DirectoryOperation,
    session: &mut imap::Session<T>,
    capture: &Arc<Mutex<CopyCapture>>,
) -> Result<()> {
    if op.receipt.is_some() {
        if op.status == "cleanup_pending" {
            return cleanup_move_session(store, op, session);
        }
        return verify_copy_session(store, op, session);
    }
    let caps = session.capabilities().map_err(err)?;
    if !caps.has_str("UIDPLUS") && !caps.has_str("IMAP4rev2") {
        return Err("服务器未提供 UIDPLUS，无法可靠确认文件夹操作；尚未提交".into());
    }
    let compatibility = op.kind == "move" && !caps.has_str("MOVE") && !caps.has_str("IMAP4rev2");
    drop(caps);
    let target = examine_verified(session, &op.target)?;
    let target_validity = mailbox_uid_validity(session, &op.target, &target)?
        .filter(|n| *n > 0)
        .ok_or("目标目录没有可靠的 UIDVALIDITY；尚未提交")?;
    let (validity, uid, hash) =
        crate::operations::remote_identity(&op.remote_id).ok_or("来源邮件编号无效")?;
    // This is the last selection before COPY; no STATUS command intervenes.
    let source = session.select(&op.folder).map_err(err)?;
    if validity.is_some_and(|v| source.uid_validity != Some(v)) {
        return Err("来源目录的邮件标识已变化；尚未提交".into());
    }
    let messages = session
        .uid_fetch(uid.to_string(), "(UID BODY.PEEK[])")
        .map_err(err)?;
    let raw = messages
        .iter()
        .find(|m| m.uid == Some(uid))
        .and_then(|m| m.body())
        .ok_or("原服务器邮件已不存在；尚未提交")?;
    let content_hash = archive::digest(raw);
    drop(messages);
    if let Some(expected) = hash {
        if expected != content_hash {
            let headers = session
                .uid_fetch(uid.to_string(), "(UID BODY.PEEK[HEADER])")
                .map_err(err)?;
            if headers
                .iter()
                .find(|m| m.uid == Some(uid))
                .and_then(|m| m.header())
                .is_none_or(|h| archive::digest(h) != expected)
            {
                return Err("来源邮件内容不一致；尚未提交".into());
            }
        }
    }
    store.submit_directory(op, &content_hash, compatibility)?;
    *capture.lock().map_err(err)? = CopyCapture {
        enabled: true,
        ..Default::default()
    };
    let target = op.target.replace('\\', "\\\\").replace('"', "\\\"");
    let verb = if op.kind == "move" && !compatibility {
        "MOVE"
    } else {
        "COPY"
    };
    let result = session.run_command_and_read_response(format!("UID {verb} {uid} \"{target}\""));
    capture.lock().map_err(err)?.enabled = false;
    if op.kind == "move" && !compatibility {
        // MOVE can partially succeed even with NO. A saved mapping permits
        // read-only verification, never automatic replay of the command.
        if result
            .as_ref()
            .is_err_and(|e| !matches!(e, imap::error::Error::No(_) | imap::error::Error::Bad(_)))
        {
            return Err("移动已提交但连接中断，请核对两个目录，不会自动重发".into());
        }
        let receipt = move_receipt(&*capture.lock().map_err(err)?, uid, target_validity)?;
        store.save_copy_receipt(op, &receipt)?;
        let current = store.directory_operation(&op.id)?;
        return verify_copy_session(store, &current, session);
    }
    match result {
        Err(e @ (imap::error::Error::No(_) | imap::error::Error::Bad(_))) => {
            let reason = format!("服务器明确拒绝复制：{e}；原邮件保留");
            store.fail_copy(&op.id, &reason, true)?;
            return Err(reason);
        }
        Err(_) => return Err("复制请求已提交，但连接中断；结果未确认，不会自动重复复制".into()),
        Ok(_) => {}
    }
    let receipt = copy_receipt(&*capture.lock().map_err(err)?, uid, target_validity)?;
    store.save_copy_receipt(op, &receipt)?;
    if compatibility {
        // Persisted cleanup_pending is picked up separately; COPY can never be
        // replayed by this stage, even across process restarts.
        return Ok(());
    }
    let current = store.directory_operation(&op.id)?;
    verify_copy_session(store, &current, session)
}

#[cfg(test)]
mod copy_tests {
    use super::*;
    use std::{
        collections::VecDeque,
        io::{Cursor, Read},
    };
    #[derive(Debug)]
    struct Script {
        replies: VecDeque<Vec<u8>>,
        current: Cursor<Vec<u8>>,
        pending: Vec<u8>,
        written: Arc<Mutex<Vec<u8>>>,
    }
    impl Read for Script {
        fn read(&mut self, buffer: &mut [u8]) -> std::io::Result<usize> {
            self.current.read(buffer)
        }
    }
    impl Write for Script {
        fn write(&mut self, buffer: &[u8]) -> std::io::Result<usize> {
            self.written.lock().unwrap().extend_from_slice(buffer);
            self.pending.extend_from_slice(buffer);
            if self.pending.ends_with(b"\r\n") {
                self.current = Cursor::new(self.replies.pop_front().unwrap_or_default());
                self.pending.clear();
            }
            Ok(buffer.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    fn session(
        replies: Vec<Vec<u8>>,
    ) -> (
        imap::Session<CopyStream<Script>>,
        Arc<Mutex<CopyCapture>>,
        Arc<Mutex<Vec<u8>>>,
    ) {
        let capture = Arc::new(Mutex::new(CopyCapture::default()));
        let written = Arc::new(Mutex::new(Vec::new()));
        let script = Script {
            replies: replies.into(),
            current: Cursor::new(Vec::new()),
            pending: Vec::new(),
            written: written.clone(),
        };
        let client = imap::Client::new(CopyStream {
            inner: script,
            capture: capture.clone(),
        });
        (
            client.login("fixture", "not-a-real-password").unwrap(),
            capture,
            written,
        )
    }
    fn fetch(tag: &str, uid: u32, raw: &[u8]) -> Vec<u8> {
        let mut bytes = format!("* 1 FETCH (UID {uid} BODY[] {{{}}}\r\n", raw.len()).into_bytes();
        bytes.extend(raw);
        bytes.extend(format!(")\r\n{tag} OK fetched\r\n").as_bytes());
        bytes
    }
    fn replies(copy: &str, target_raw: &[u8]) -> Vec<Vec<u8>> {
        vec![
            b"a1 OK login\r\n".to_vec(),
            b"* CAPABILITY IMAP4rev1 UIDPLUS MOVE\r\na2 OK caps\r\n".to_vec(),
            b"* 0 EXISTS\r\n* OK [UIDVALIDITY 9] valid\r\na3 OK examined\r\n".to_vec(),
            b"* 1 EXISTS\r\n* OK [UIDVALIDITY 7] valid\r\na4 OK selected\r\n".to_vec(),
            fetch("a5", 12, &crate::tests::raw()),
            copy.as_bytes().to_vec(),
            b"* 1 EXISTS\r\n* OK [UIDVALIDITY 9] valid\r\na7 OK examined\r\n".to_vec(),
            fetch("a8", 34, target_raw),
        ]
    }
    #[test]
    fn copyuid_is_bound_to_exact_tag_source_and_target_not_unilateral_messages() {
        for (input, valid) in [
            (
                "* OK [COPYUID 9 12 999] unrelated\r\na6 OK [COPYUID 9 12 34] copied\r\n",
                true,
            ),
            ("a6 OK [copyuid 9 12:12 34:34] copied\r\n", true),
            ("a6 OK [COPYUID 9 13 34] copied\r\n", false),
            ("a6 OK [COPYUID 10 12 34] copied\r\n", false),
            ("a6 OK [COPYUID 9 12 0] copied\r\n", false),
            ("a6 OK [COPYUID 9 12 34:35] copied\r\n", false),
            ("a6 OK copied without receipt\r\n", false),
            ("a6 OK [COPYUID 9 12 34] trunc", false),
        ] {
            let capture = CopyCapture {
                input: input.as_bytes().to_vec(),
                output: b"a6 UID COPY 12 \"Archive\"\r\n".to_vec(),
                ..Default::default()
            };
            assert_eq!(copy_receipt(&capture, 12, 9).is_ok(), valid, "{input}");
        }
    }
    #[test]
    fn copy_preserves_source_and_requires_receipt_and_matching_target_bytes() {
        let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
        let job = store.queue_copy(&id, "INBOX", "Archive").unwrap();
        let op = store.directory_operation(&job).unwrap();
        store.claim_copy(&op).unwrap();
        let (mut session, capture, written) = session(replies(
            "a6 OK [COPYUID 9 12 34] copied\r\n",
            &crate::tests::raw(),
        ));
        apply_copy_session(&store, &op, &mut session, &capture).unwrap();
        assert_eq!(store.directory_operation(&job).unwrap().status, "completed");
        assert!(store.has_source(&a.id, "INBOX", "7:12").unwrap());
        assert!(store.has_source(&a.id, "Archive", "9:34").unwrap());
        let commands = String::from_utf8(written.lock().unwrap().clone()).unwrap();
        assert_eq!(commands.matches("UID COPY").count(), 1);
        assert!(commands.contains("UID COPY 12 \"Archive\""));
        assert!(
            !commands.contains("STORE")
                && !commands.contains("EXPUNGE")
                && !commands.contains("CLOSE")
                && !commands.contains("UID MOVE")
        );
        let capture = capture.lock().unwrap();
        assert!(!String::from_utf8_lossy(&capture.input).contains("Content-Type"));
    }
    #[test]
    fn submitted_disconnect_missing_or_wrong_receipt_never_requeues_copy() {
        for reply in [
            "",
            "a6 OK copied\r\n",
            "a6 OK [COPYUID 99 12 34] wrong\r\n",
            "a6 NO permission denied\r\n",
        ] {
            let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
            let job = store.queue_copy(&id, "INBOX", "Archive").unwrap();
            let op = store.directory_operation(&job).unwrap();
            store.claim_copy(&op).unwrap();
            let (mut session, capture, written) = session(replies(reply, &crate::tests::raw()));
            let error = apply_copy_session(&store, &op, &mut session, &capture).unwrap_err();
            store.fail_copy(&job, &error, false).unwrap();
            let status = store.directory_operation(&job).unwrap().status;
            assert_eq!(
                status,
                if reply.contains(" NO ") {
                    "blocked"
                } else {
                    "uncertain"
                }
            );
            assert!(store.due_copies(&a.id).unwrap().is_empty());
            let commands = String::from_utf8(written.lock().unwrap().clone()).unwrap();
            assert_eq!(commands.matches("UID COPY").count(), 1);
        }
    }
    #[test]
    fn saved_receipt_recovers_by_readonly_verification_without_a_second_copy() {
        let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
        let job = store.queue_copy(&id, "INBOX", "Archive").unwrap();
        let op = store.directory_operation(&job).unwrap();
        store.claim_copy(&op).unwrap();
        let (mut first, capture, _) = session(replies(
            "a6 OK [COPYUID 9 12 34] copied\r\n",
            b"wrong content",
        ));
        let error = apply_copy_session(&store, &op, &mut first, &capture).unwrap_err();
        store.fail_copy(&job, &error, false).unwrap();
        let confirmed = store.directory_operation(&job).unwrap();
        assert_eq!(confirmed.status, "confirmed");
        assert!(!store.has_source(&a.id, "Archive", "9:34").unwrap());
        store.claim_copy(&confirmed).unwrap();
        let (mut second, capture, written) = session(vec![
            b"a1 OK login\r\n".to_vec(),
            b"* 1 EXISTS\r\n* OK [UIDVALIDITY 9] valid\r\na2 OK examined\r\n".to_vec(),
            fetch("a3", 34, &crate::tests::raw()),
        ]);
        apply_copy_session(&store, &confirmed, &mut second, &capture).unwrap();
        assert_eq!(store.directory_operation(&job).unwrap().status, "completed");
        let commands = String::from_utf8(written.lock().unwrap().clone()).unwrap();
        assert!(
            !commands.contains("COPY")
                && !commands.contains("SELECT ")
                && !commands.contains("STORE")
        );
    }
    #[test]
    fn missing_uidplus_and_changed_source_validity_are_rejected_before_submission() {
        for no_capability in [true, false] {
            let (_temp, store, _a, id) = crate::directory_operations::tests::fixture();
            let job = store.queue_copy(&id, "INBOX", "Archive").unwrap();
            let op = store.directory_operation(&job).unwrap();
            store.claim_copy(&op).unwrap();
            let mut script = replies("a6 OK [COPYUID 9 12 34] copied\r\n", &crate::tests::raw());
            if no_capability {
                script[1] = b"* CAPABILITY IMAP4rev1\r\na2 OK caps\r\n".to_vec();
            } else {
                script[3] =
                    b"* 1 EXISTS\r\n* OK [UIDVALIDITY 8] changed\r\na4 OK selected\r\n".to_vec();
            }
            let (mut session, capture, written) = session(script);
            assert!(apply_copy_session(&store, &op, &mut session, &capture).is_err());
            assert_eq!(store.directory_operation(&job).unwrap().status, "preparing");
            assert!(!String::from_utf8_lossy(&written.lock().unwrap()).contains("UID COPY"));
        }
    }
    fn move_replies(reply: &str, source_remaining: bool) -> Vec<Vec<u8>> {
        let mut script = replies(reply, &crate::tests::raw());
        script.push(b"* 0 EXISTS\r\n* OK [UIDVALIDITY 7] valid\r\na9 OK examined\r\n".to_vec());
        script.push(if source_remaining {
            b"* 1 FETCH (UID 12)\r\na10 OK fetched\r\n".to_vec()
        } else {
            b"a10 OK fetched\r\n".to_vec()
        });
        script
    }
    #[test]
    fn move_untagged_receipt_and_expunge_require_exact_mapping_and_completion() {
        for (input, valid) in [
            (
                "* OK [COPYUID 9 12 34]\r\n* 77 EXPUNGE\r\na6 OK moved\r\n",
                true,
            ),
            ("a6 OK [COPYUID 9 12 34] moved\r\n", true),
            ("* OK [COPYUID 9 12 34]\r\na6 NO partially moved\r\n", true),
            ("* OK [COPYUID 9 12 34]\r\na7 OK unrelated\r\n", false),
            (
                "* OK [COPYUID 9 12 34]\r\na6 OK [COPYUID 9 12 35]\r\n",
                false,
            ),
            ("* OK [COPYUID 9 13 34]\r\na6 OK moved\r\n", false),
            ("* OK [COPYUID 10 12 34]\r\na6 OK moved\r\n", false),
            ("* OK [COPYUID 9 12 34:35]\r\na6 OK moved\r\n", false),
            ("* 1 EXPUNGE\r\na6 OK moved\r\n", false),
            ("* OK [COPYUID 9 12 34]\r\na6 OK trunc", false),
        ] {
            let capture = CopyCapture {
                input: input.as_bytes().to_vec(),
                output: b"a6 UID MOVE 12 \"Archive\"\r\n".to_vec(),
                ..Default::default()
            };
            assert_eq!(move_receipt(&capture, 12, 9).is_ok(), valid, "{input}");
        }
    }
    #[test]
    fn move_requires_full_target_and_source_absence_without_delete_fallback() {
        for remaining in [false, true] {
            let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
            let job = store.queue_move(&id, "INBOX", "Archive").unwrap();
            let op = store.directory_operation(&job).unwrap();
            store.claim_copy(&op).unwrap();
            let (mut session, capture, written) = session(move_replies(
                "* OK [COPYUID 9 12 34]\r\n* 99 EXPUNGE\r\na6 OK moved\r\n",
                remaining,
            ));
            let result = apply_copy_session(&store, &op, &mut session, &capture);
            assert_eq!(result.is_ok(), !remaining);
            if let Err(error) = result {
                store.fail_copy(&job, &error, false).unwrap();
            }
            assert_eq!(
                store.directory_operation(&job).unwrap().status,
                if remaining { "confirmed" } else { "completed" }
            );
            let active:bool=store.db().unwrap().query_row("SELECT active FROM sources WHERE account_id=?1 AND folder='INBOX' AND remote_id='7:12'",[&a.id],|r|r.get(0)).unwrap();
            assert_eq!(active, remaining);
            let commands = String::from_utf8(written.lock().unwrap().clone()).unwrap();
            assert_eq!(commands.matches("UID MOVE").count(), 1);
            assert!(
                !commands.contains("UID COPY")
                    && !commands.contains("STORE")
                    && !commands.contains("EXPUNGE")
                    && !commands.contains("CLOSE")
            );
        }
    }
    #[test]
    fn move_no_or_disconnect_without_mapping_never_retries() {
        for response in ["a6 NO rejected\r\n", "", "a6 OK moved without mapping\r\n"] {
            let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
            let job = store.queue_move(&id, "INBOX", "Archive").unwrap();
            let op = store.directory_operation(&job).unwrap();
            store.claim_copy(&op).unwrap();
            let (mut session, capture, _) = session(move_replies(response, false));
            let e = apply_copy_session(&store, &op, &mut session, &capture).unwrap_err();
            store.fail_copy(&job, &e, false).unwrap();
            assert_eq!(store.directory_operation(&job).unwrap().status, "uncertain");
            assert!(store.due_copies(&a.id).unwrap().is_empty());
        }
    }
    #[test]
    fn move_receipt_with_no_recovers_readonly_and_changed_source_namespace_stays_unconfirmed() {
        let (_temp, store, _a, id) = crate::directory_operations::tests::fixture();
        let job = store.queue_move(&id, "INBOX", "Archive").unwrap();
        let op = store.directory_operation(&job).unwrap();
        store.claim_copy(&op).unwrap();
        let (mut first, capture, _) = session(move_replies(
            "* OK [COPYUID 9 12 34]\r\na6 NO partial\r\n",
            true,
        ));
        let error = apply_copy_session(&store, &op, &mut first, &capture).unwrap_err();
        store.fail_copy(&job, &error, false).unwrap();
        for validity in [8, 7] {
            let op = store.directory_operation(&job).unwrap();
            assert_eq!(op.status, "confirmed");
            store.claim_copy(&op).unwrap();
            let (mut second, capture, written) = session(vec![
                b"a1 OK login\r\n".to_vec(),
                b"* 1 EXISTS\r\n* OK [UIDVALIDITY 9] valid\r\na2 OK examined\r\n".to_vec(),
                fetch("a3", 34, &crate::tests::raw()),
                format!("* 0 EXISTS\r\n* OK [UIDVALIDITY {validity}] valid\r\na4 OK examined\r\n")
                    .into_bytes(),
                b"a5 OK fetched\r\n".to_vec(),
            ]);
            let result = apply_copy_session(&store, &op, &mut second, &capture);
            assert_eq!(result.is_ok(), validity == 7);
            if let Err(error) = result {
                store.fail_copy(&job, &error, false).unwrap();
            }
            let commands = String::from_utf8(written.lock().unwrap().clone()).unwrap();
            assert!(
                !commands.contains("MOVE")
                    && !commands.contains("COPY")
                    && !commands.contains("STORE")
                    && !commands.contains("SELECT ")
            );
        }
        assert_eq!(store.directory_operation(&job).unwrap().status, "completed");
    }
    #[test]
    fn lost_move_mapping_observation_verifies_content_and_absence_with_no_mutation() {
        let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
        let job = store.queue_move(&id, "INBOX", "Archive").unwrap();
        let op = store.directory_operation(&job).unwrap();
        store.claim_copy(&op).unwrap();
        store
            .submit_copy(&op, &archive::digest(&crate::tests::raw()))
            .unwrap();
        store.fail_copy(&job, "bad receipt", false).unwrap();
        store
            .db()
            .unwrap()
            .execute(
                "INSERT INTO sources VALUES(?1,'Archive','9:34',?2,1)",
                rusqlite::params![a.id, id],
            )
            .unwrap();
        store.directory_action(&job, "verify").unwrap();
        for raw in [b"wrong target".as_slice(), crate::tests::raw().as_slice()] {
            let op = store.directory_operation(&job).unwrap();
            store.claim_copy(&op).unwrap();
            let (mut session, capture, written) = session(vec![
                b"a1 OK login\r\n".to_vec(),
                b"* 1 EXISTS\r\n* OK [UIDVALIDITY 9] valid\r\na2 OK examined\r\n".to_vec(),
                fetch("a3", 34, raw),
                b"* 0 EXISTS\r\n* OK [UIDVALIDITY 7] valid\r\na4 OK examined\r\n".to_vec(),
                b"a5 OK fetched\r\n".to_vec(),
            ]);
            let result = apply_copy_session(&store, &op, &mut session, &capture);
            assert_eq!(result.is_ok(), raw == crate::tests::raw().as_slice());
            if let Err(error) = result {
                store.fail_copy(&job, &error, false).unwrap();
            }
            let commands = String::from_utf8(written.lock().unwrap().clone()).unwrap();
            assert!(
                !commands.contains("MOVE")
                    && !commands.contains("COPY")
                    && !commands.contains("STORE")
                    && !commands.contains("EXPUNGE")
                    && !commands.contains("CLOSE")
            );
        }
        assert_eq!(store.directory_operation(&job).unwrap().status, "completed");
    }

    fn compatibility_job(
        store: &Store,
        id: &str,
    ) -> crate::directory_operations::DirectoryOperation {
        let job = store.queue_move(id, "INBOX", "Archive").unwrap();
        let op = store.directory_operation(&job).unwrap();
        store.claim_copy(&op).unwrap();
        let mut script = replies("a6 OK [COPYUID 9 12 34] copied\r\n", &crate::tests::raw());
        script[1] = b"* CAPABILITY IMAP4rev1 UIDPLUS\r\na2 OK caps\r\n".to_vec();
        let (mut session, capture, written) = session(script);
        apply_copy_session(store, &op, &mut session, &capture).unwrap();
        let op = store.directory_operation(&job).unwrap();
        assert_eq!(op.status, "cleanup_pending");
        assert_eq!(op.strategy.as_deref(), Some("copy-delete"));
        let commands = String::from_utf8_lossy(&written.lock().unwrap()).into_owned();
        assert_eq!(commands.matches("UID COPY").count(), 1);
        assert!(
            !commands.contains("STORE")
                && !commands.contains("EXPUNGE")
                && !commands.contains("MOVE")
        );
        op
    }
    fn cleanup_replies() -> Vec<Vec<u8>> {
        vec![
            b"a1 OK login\r\n".to_vec(),
            b"* CAPABILITY IMAP4rev1 UIDPLUS\r\na2 OK caps\r\n".to_vec(),
            b"* 1 EXISTS\r\n* OK [UIDVALIDITY 9] valid\r\na3 OK examined\r\n".to_vec(),
            fetch("a4", 34, &crate::tests::raw()),
            b"* 2 EXISTS\r\n* OK [UIDVALIDITY 7] valid\r\na5 OK selected\r\n".to_vec(),
            fetch("a6", 12, &crate::tests::raw()),
            b"a7 OK marked\r\n".to_vec(),
            b"* 1 FETCH (UID 12 FLAGS (\\Deleted \\Seen custom))\r\na8 OK flags\r\n".to_vec(),
            b"* 1 EXPUNGE\r\na9 OK expunged\r\n".to_vec(),
            b"* 1 EXISTS\r\n* OK [UIDVALIDITY 9] valid\r\na10 OK examined\r\n".to_vec(),
            fetch("a11", 34, &crate::tests::raw()),
            b"* 1 EXISTS\r\n* OK [UIDVALIDITY 7] valid\r\na12 OK examined\r\n".to_vec(),
            b"a13 OK fetched\r\n".to_vec(),
        ]
    }
    #[test]
    fn no_move_compatibility_persists_copy_then_only_expunges_exact_uid_after_full_verification() {
        let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
        store
            .db()
            .unwrap()
            .execute(
                "INSERT INTO sources VALUES(?1,'INBOX','7:99',?2,1)",
                rusqlite::params![a.id, id],
            )
            .unwrap();
        let op = compatibility_job(&store, &id);
        store.claim_copy(&op).unwrap();
        let (mut session, capture, written) = session(cleanup_replies());
        apply_copy_session(&store, &op, &mut session, &capture).unwrap();
        assert_eq!(
            store.directory_operation(&op.id).unwrap().status,
            "completed"
        );
        assert!(store.has_source(&a.id, "Archive", "9:34").unwrap());
        let active: bool = store
            .db()
            .unwrap()
            .query_row(
                "SELECT active FROM sources WHERE folder='INBOX' AND remote_id='7:12'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert!(!active);
        assert!(store.has_source(&a.id, "INBOX", "7:99").unwrap());
        assert_eq!(
            store.message_raw(&store.mail(&id).unwrap()).unwrap(),
            crate::tests::raw()
        );
        let commands = String::from_utf8_lossy(&written.lock().unwrap()).into_owned();
        assert!(commands.contains("UID STORE 12 +FLAGS.SILENT (\\Deleted)"));
        assert_eq!(commands.matches("UID EXPUNGE 12").count(), 1);
        assert!(
            !commands.contains("COPY")
                && !commands.contains("MOVE")
                && !commands.contains("CLOSE")
                && !commands.contains(" EXPUNGE\r\n")
        );
        assert!(
            commands.find("UID FETCH 34 (UID BODY.PEEK[])").unwrap()
                < commands.find("UID STORE").unwrap()
        );
    }
    #[test]
    fn compatibility_wrong_target_source_namespace_content_or_capability_never_mutates_source() {
        for variant in 0..5 {
            let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
            let op = compatibility_job(&store, &id);
            store.claim_copy(&op).unwrap();
            let mut script = cleanup_replies();
            match variant {
                0 => script[1] = b"* CAPABILITY IMAP4rev1\r\na2 OK caps\r\n".to_vec(),
                1 => {
                    script[2] = b"* 1 EXISTS\r\n* OK [UIDVALIDITY 10] changed\r\na3 OK examined\r\n"
                        .to_vec()
                }
                2 => script[3] = fetch("a4", 34, b"wrong target"),
                3 => {
                    script[4] =
                        b"* 1 EXISTS\r\n* OK [UIDVALIDITY 8] changed\r\na5 OK selected\r\n".to_vec()
                }
                _ => script[5] = fetch("a6", 12, b"wrong source"),
            }
            let (mut session, capture, written) = session(script);
            let e = apply_copy_session(&store, &op, &mut session, &capture).unwrap_err();
            store.fail_copy(&op.id, &e, false).unwrap();
            assert_eq!(
                store.directory_operation(&op.id).unwrap().status,
                "cleanup_blocked"
            );
            assert!(store.due_copies(&a.id).unwrap().is_empty());
            let commands = String::from_utf8_lossy(&written.lock().unwrap()).into_owned();
            assert!(
                !commands.contains("STORE")
                    && !commands.contains("EXPUNGE")
                    && !commands.contains("COPY")
            );
        }
    }
    #[test]
    fn interrupted_cleanup_is_readonly_until_explicit_continuation_and_never_recopies() {
        for boundary in [6, 7, 8] {
            let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
            let op = compatibility_job(&store, &id);
            store.claim_copy(&op).unwrap();
            let mut script = cleanup_replies();
            script[boundary] = vec![];
            let (mut first, capture, _) = session(script);
            let e = apply_copy_session(&store, &op, &mut first, &capture).unwrap_err();
            store.fail_copy(&op.id, &e, false).unwrap();
            assert_eq!(
                store.directory_operation(&op.id).unwrap().status,
                "cleanup_uncertain"
            );
            assert!(store.due_copies(&a.id).unwrap().is_empty());
            store.directory_action(&op.id, "verify").unwrap();
            let op = store.directory_operation(&op.id).unwrap();
            store.claim_copy(&op).unwrap();
            let (mut second, capture, written) = session(vec![
                b"a1 OK login\r\n".to_vec(),
                b"* 1 EXISTS\r\n* OK [UIDVALIDITY 9] valid\r\na2 OK examined\r\n".to_vec(),
                fetch("a3", 34, &crate::tests::raw()),
                b"* 1 EXISTS\r\n* OK [UIDVALIDITY 7] valid\r\na4 OK examined\r\n".to_vec(),
                b"* 1 FETCH (UID 12)\r\na5 OK fetched\r\n".to_vec(),
            ]);
            let e = apply_copy_session(&store, &op, &mut second, &capture).unwrap_err();
            store.fail_copy(&op.id, &e, false).unwrap();
            let commands = String::from_utf8_lossy(&written.lock().unwrap()).into_owned();
            for forbidden in ["COPY", "MOVE", "STORE", "EXPUNGE", "SELECT "] {
                assert!(!commands.contains(forbidden));
            }
            store.directory_action(&op.id, "continue_move").unwrap();
            let op = store.directory_operation(&op.id).unwrap();
            store.claim_copy(&op).unwrap();
            let (mut third, capture, written) = session(cleanup_replies());
            apply_copy_session(&store, &op, &mut third, &capture).unwrap();
            assert_eq!(
                store.directory_operation(&op.id).unwrap().status,
                "completed"
            );
            assert!(!String::from_utf8_lossy(&written.lock().unwrap()).contains("COPY"));
        }
    }
    #[test]
    fn cleanup_checks_deleted_flag_and_rechecks_target_and_absence_after_expunge() {
        for variant in 0..3 {
            let (_temp, store, _a, id) = crate::directory_operations::tests::fixture();
            let op = compatibility_job(&store, &id);
            store.claim_copy(&op).unwrap();
            let mut script = cleanup_replies();
            match variant {
                0 => script[7] = b"* 1 FETCH (UID 12 FLAGS (\\Seen))\r\na8 OK flags\r\n".to_vec(),
                1 => script[10] = fetch("a11", 34, b"changed target"),
                _ => script[12] = b"* 1 FETCH (UID 12)\r\na13 OK still there\r\n".to_vec(),
            }
            let (mut session, capture, written) = session(script);
            let e = apply_copy_session(&store, &op, &mut session, &capture).unwrap_err();
            store.fail_copy(&op.id, &e, false).unwrap();
            assert_eq!(
                store.directory_operation(&op.id).unwrap().status,
                "cleanup_uncertain"
            );
            if variant == 0 {
                assert!(!String::from_utf8_lossy(&written.lock().unwrap()).contains("EXPUNGE"));
            }
        }
    }
    #[test]
    fn compatibility_copy_without_reliable_receipt_never_schedules_source_removal() {
        for response in ["", "a6 OK copied\r\n", "a6 OK [COPYUID 10 12 34] wrong\r\n"] {
            let (_temp, store, a, id) = crate::directory_operations::tests::fixture();
            let job = store.queue_move(&id, "INBOX", "Archive").unwrap();
            let op = store.directory_operation(&job).unwrap();
            store.claim_copy(&op).unwrap();
            let mut script = replies(response, &crate::tests::raw());
            script[1] = b"* CAPABILITY IMAP4rev1 UIDPLUS\r\na2 OK caps\r\n".to_vec();
            let (mut session, capture, written) = session(script);
            let e = apply_copy_session(&store, &op, &mut session, &capture).unwrap_err();
            store.fail_copy(&job, &e, false).unwrap();
            let current = store.directory_operation(&job).unwrap();
            assert_eq!(current.status, "uncertain");
            assert_eq!(current.strategy.as_deref(), Some("copy-delete"));
            assert!(current.receipt.is_none());
            assert!(store.due_copies(&a.id).unwrap().is_empty());
            assert!(store.directory_action(&job, "continue_move").is_err());
            let commands = String::from_utf8_lossy(&written.lock().unwrap()).into_owned();
            assert!(!commands.contains("STORE") && !commands.contains("EXPUNGE"));
        }
    }
    #[test]
    fn compatibility_source_already_absent_completes_without_any_cleanup_write() {
        let (_temp, store, _a, id) = crate::directory_operations::tests::fixture();
        let op = compatibility_job(&store, &id);
        store.claim_copy(&op).unwrap();
        let mut script = cleanup_replies();
        script[5] = b"a6 OK absent\r\n".to_vec();
        let (mut session, capture, written) = session(script);
        apply_copy_session(&store, &op, &mut session, &capture).unwrap();
        assert_eq!(
            store.directory_operation(&op.id).unwrap().status,
            "completed"
        );
        let commands = String::from_utf8_lossy(&written.lock().unwrap()).into_owned();
        assert!(
            !commands.contains("COPY")
                && !commands.contains("STORE")
                && !commands.contains("EXPUNGE")
        );
    }
    #[test]
    fn compatibility_cleanup_journal_failure_prevents_network_delete() {
        let (_temp, store, _a, id) = crate::directory_operations::tests::fixture();
        let op = compatibility_job(&store, &id);
        store.claim_copy(&op).unwrap();
        store.db().unwrap().execute_batch("CREATE TRIGGER fail_cleanup BEFORE UPDATE ON directory_operations WHEN NEW.status='cleanup_submitted' BEGIN SELECT RAISE(ABORT,'fixture'); END;").unwrap();
        let (mut session, capture, written) = session(cleanup_replies());
        assert!(apply_copy_session(&store, &op, &mut session, &capture).is_err());
        let commands = String::from_utf8_lossy(&written.lock().unwrap()).into_owned();
        assert!(!commands.contains("STORE") && !commands.contains("EXPUNGE"));
        assert_eq!(
            store.directory_operation(&op.id).unwrap().status,
            "cleanup_running"
        );
    }
}

// APPEND receipts must not capture outgoing credentials or MIME literals.
#[derive(Default, Debug)]
struct AppendCapture {
    enabled: bool,
    input: Vec<u8>,
    tag: Option<String>,
    overflow: bool,
}
#[derive(Debug)]
struct AppendStream<T> {
    inner: T,
    capture: Arc<Mutex<AppendCapture>>,
}
impl<T: std::io::Read> std::io::Read for AppendStream<T> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(b)?;
        if let Ok(mut c) = self.capture.lock() {
            if c.enabled {
                if c.input.len() + n <= 65536 {
                    c.input.extend_from_slice(&b[..n]);
                } else {
                    c.overflow = true;
                }
            }
        }
        Ok(n)
    }
}
impl<T: Write> Write for AppendStream<T> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        let n = self.inner.write(b)?;
        if let Ok(mut c) = self.capture.lock() {
            if c.enabled && c.tag.is_none() {
                c.tag = std::str::from_utf8(&b[..n.min(128)])
                    .ok()
                    .and_then(|s| s.split_whitespace().next())
                    .map(str::to_string);
            }
        }
        Ok(n)
    }
    fn flush(&mut self) -> std::io::Result<()> {
        self.inner.flush()
    }
}
fn append_uid(c: &AppendCapture, validity: u32) -> Result<Option<u32>> {
    use imap_proto::{Response, Status};
    if c.overflow {
        return Err("上传响应超出大小限制，只能核对结果".into());
    }
    let tag = c.tag.as_deref().ok_or("上传命令标识缺失")?;
    let mut bytes = c.input.as_slice();
    while !bytes.is_empty() {
        let (rest, response) = imap_proto::parse_response(bytes)
            .map_err(|_| "上传响应无效或未完整传输，只能核对结果")?;
        bytes = rest;
        if let Response::Done {
            tag: actual,
            status: Status::Ok,
            information,
            ..
        } = response
        {
            if actual.as_bytes() != tag.as_bytes() {
                continue;
            }
            let Some(info) = information else {
                return Ok(None);
            };
            let Some(code) = info
                .strip_prefix('[')
                .and_then(|s| s.split_once(']').map(|(code, _)| code))
            else {
                return Ok(None);
            };
            let fields: Vec<_> = code.split_whitespace().collect();
            if fields
                .first()
                .is_none_or(|v| !v.eq_ignore_ascii_case("APPENDUID"))
            {
                return Ok(None);
            }
            let one = |s: &str| s.parse::<u32>().ok().filter(|v| *v > 0);
            if fields.len() != 3 || one(fields[1]) != Some(validity) {
                return Err("上传回执的目录标识不匹配，只能核对结果".into());
            }
            return one(fields[2])
                .map(Some)
                .ok_or("上传回执 UID 无效，只能核对结果".into());
        }
    }
    Err("上传完成确认缺失，只能核对结果".into())
}
fn append_rejection(c: &AppendCapture) -> Option<String> {
    use imap_proto::{Response, Status};
    if c.overflow {
        return None;
    }
    let tag = c.tag.as_deref()?;
    let mut bytes = c.input.as_slice();
    while !bytes.is_empty() {
        let (rest, response) = imap_proto::parse_response(bytes).ok()?;
        bytes = rest;
        if let Response::Done {
            tag: actual,
            status: Status::No | Status::Bad,
            information,
            ..
        } = response
        {
            if actual.as_bytes() == tag.as_bytes() {
                return Some(
                    information
                        .unwrap_or("服务器拒绝 APPEND")
                        .chars()
                        .take(256)
                        .collect(),
                );
            }
        }
    }
    None
}
// Preserve all original headers and the complete MIME body/attachments.
// Relays may add trace/signature headers; those additions do not duplicate a send.
fn sent_header_mismatches(
    original: &[mailparse::MailHeader<'_>],
    server: &[mailparse::MailHeader<'_>],
    renamed: bool,
) -> Vec<&'static str> {
    use mailparse::MailHeaderMap;
    let names = [
        "From",
        "Sender",
        "Reply-To",
        "To",
        "Cc",
        "Bcc",
        "Date",
        "Subject",
        "Message-ID",
        "In-Reply-To",
        "References",
        "MIME-Version",
        "Content-Type",
        "Content-Transfer-Encoding",
        "Content-Disposition",
        "Content-ID",
    ];
    let mut differences = names
        .into_iter()
        .filter(|name| {
            !(renamed && *name == "Message-ID")
                && original.get_all_values(name) != server.get_all_values(name)
        })
        .collect::<Vec<_>>();
    if original.iter().any(|header| {
        let name = header.get_key();
        !names.iter().any(|known| known.eq_ignore_ascii_case(&name))
            && original.get_all_values(&name) != server.get_all_values(&name)
    }) {
        differences.push("Other headers");
    }
    differences
}
fn sent_headers_match(
    original: &[mailparse::MailHeader<'_>],
    server: &[mailparse::MailHeader<'_>],
    renamed: bool,
) -> bool {
    sent_header_mismatches(original, server, renamed).is_empty()
}
#[cfg(test)]
fn sent_content_matches(local: &[u8], remote: &[u8]) -> Result<bool> {
    sent_content_matches_id(local, remote, false)
}
fn sent_content_matches_id(local: &[u8], remote: &[u8], renamed: bool) -> Result<bool> {
    use mailparse::MailHeaderMap;
    let (original, start) = mailparse::parse_headers(local).map_err(err)?;
    let (server, server_start) = mailparse::parse_headers(remote).map_err(err)?;
    if !sent_headers_match(&original, &server, renamed) {
        return Ok(false);
    }
    let body = &local[start..];
    let server_body = &remote[server_start..];
    if body != server_body {
        // Compare a narrowly observed empty multipart epilogue; preserve raw MIME.
        let kind = mailparse::parse_content_type(
            &original.get_first_value("Content-Type").unwrap_or_default(),
        );
        let closing = kind.params.get("boundary").map(|v| format!("--{v}--\r\n"));
        if !kind.mimetype.starts_with("multipart/")
            || closing.is_none_or(|v| !body.ends_with(v.as_bytes()))
            || !matches!(
                server_body.strip_prefix(body),
                Some(b"\r\n") | Some(b"\r\n\r\n")
            )
        {
            return Ok(false);
        }
    }
    Ok(true)
}
fn sent_fetch_match<T: std::io::Read + Write>(
    session: &mut imap::Session<T>,
    uid: u32,
    raw: &[u8],
    renamed: bool,
) -> Result<String> {
    let result = session
        .uid_fetch(uid.to_string(), "(UID BODY.PEEK[])")
        .map_err(err)?;
    if result.len() != 1 || result[0].uid != Some(uid) {
        return Err("已发送副本不存在或返回编号不匹配，只能核对结果".into());
    }
    let body = result[0].body().ok_or("已发送副本未返回完整原件")?;
    if !sent_content_matches_id(raw, body, renamed)? {
        let (local, _) = mailparse::parse_headers(raw).map_err(err)?;
        let (remote, _) = mailparse::parse_headers(body).map_err(err)?;
        let names = sent_header_mismatches(&local, &remote, renamed);
        return Err(if names.is_empty() {
            "服务器副本的完整 MIME 内容不同，请人工核对；不会再次上传".into()
        } else {
            format!(
                "服务器副本的邮件头字段不一致（仅字段名称）：{}；不会再次上传",
                names.join("、")
            )
        });
    }
    let (headers, _) = mailparse::parse_headers(body).map_err(err)?;
    use mailparse::MailHeaderMap;
    let values = headers.get_all_values("Message-ID");
    if values.len() != 1
        || archive::message_ids(&values[0]) != values
        || values[0].len() > 998
        || !values[0].is_ascii()
    {
        return Err("服务器副本 Message-ID 无效".into());
    }
    Ok(values[0].clone())
}
fn sent_find<T: std::io::Read + Write>(
    session: &mut imap::Session<T>,
    u: &crate::sent_uploads::SentUpload,
    raw: &[u8],
    allow_renamed: bool,
) -> Result<Option<(u32, String)>> {
    use mailparse::MailHeaderMap;
    let mid = u.message_id.replace('\\', "\\\\").replace('"', "\\\"");
    let ids = session
        .uid_search(format!("HEADER Message-ID \"{mid}\""))
        .map_err(err)?;
    if ids.len() > 1 {
        return Err("已发送目录有多个匹配副本，请人工核对；不会再次上传".into());
    }
    if let Some(uid) = ids.into_iter().next() {
        return Ok(Some((uid, sent_fetch_match(session, uid, raw, false)?)));
    }
    if !allow_renamed {
        return Ok(None);
    }
    // QQ rewrites Message-ID in its automatic SMTP archive. A generated random
    // multipart boundary plus all immutable headers and the entire MIME payload
    // identify the outgoing instance. Equal subject/date alone is never enough.
    let (headers, _) = mailparse::parse_headers(raw).map_err(err)?;
    let kind =
        mailparse::parse_content_type(&headers.get_first_value("Content-Type").unwrap_or_default());
    if !kind.mimetype.starts_with("multipart/")
        || kind.params.get("boundary").is_none_or(|v| v.len() < 16)
    {
        return Ok(None);
    }
    let Some(date) = headers
        .get_first_value("Date")
        .and_then(|v| chrono::DateTime::parse_from_rfc2822(&v).ok())
    else {
        return Ok(None);
    };
    let from = archive::addresses(&headers.get_first_value("From").unwrap_or_default())?;
    if from.len() != 1 {
        return Ok(None);
    }
    let query = format!(
        "SENTSINCE {} SENTBEFORE {}",
        (date - chrono::Duration::days(1)).format("%d-%b-%Y"),
        (date + chrono::Duration::days(2)).format("%d-%b-%Y")
    );
    let ids = session.uid_search(query).map_err(err)?;
    // QQ can return a broad result despite date keys. Header batches remain
    // bounded; download full MIME only after every original header matches.
    if ids.len() > 1000 || ids.contains(&0) {
        return Err("已发送邮件头候选过多或编号无效，无法完整核对；不会上传".into());
    }
    let mut ids: Vec<u32> = ids.into_iter().collect();
    ids.sort_unstable();
    let mut candidates = Vec::new();
    let mut same_boundary_differences = std::collections::BTreeSet::new();
    for batch in ids.chunks(50) {
        let set = batch
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let fetched = session
            .uid_fetch(set, "(UID BODY.PEEK[HEADER])")
            .map_err(err)?;
        let returned: std::collections::HashSet<u32> =
            fetched.iter().filter_map(|v| v.uid).collect();
        if fetched.len() != batch.len()
            || returned.len() != batch.len()
            || batch.iter().any(|uid| !returned.contains(uid))
        {
            return Err("候选目录在核对中变化或返回编号无效，请刷新后只读核对".into());
        }
        for message in fetched.iter() {
            let header = message.header().ok_or("候选副本缺少邮件头")?;
            let (remote, _) = mailparse::parse_headers(header).map_err(err)?;
            if sent_headers_match(&headers, &remote, true) {
                candidates.push(message.uid.unwrap());
            } else {
                let remote_kind = mailparse::parse_content_type(
                    &remote.get_first_value("Content-Type").unwrap_or_default(),
                );
                if remote_kind.params.get("boundary") == kind.params.get("boundary") {
                    same_boundary_differences
                        .extend(sent_header_mismatches(&headers, &remote, true));
                }
            }
        }
    }
    if candidates.is_empty() && !same_boundary_differences.is_empty() {
        return Err(format!(
            "发现保留原 MIME 边界的副本，但头字段不一致（仅字段名称）：{}；只能核对，不会再次上传",
            same_boundary_differences
                .into_iter()
                .collect::<Vec<_>>()
                .join("、")
        ));
    }
    if candidates.len() > 20 {
        return Err("全文候选副本过多，无法唯一核对；不会上传".into());
    }
    let mut found = None;
    for uid in candidates {
        let server_id = sent_fetch_match(session, uid, raw, true)?;
        if found.is_some() {
            return Err("有多个全文一致的改写标识副本，不能猜测目录来源".into());
        }
        found = Some((uid, server_id));
    }
    Ok(found)
}
fn upload_sent_session<T: std::io::Read + Write>(
    store: &Store,
    job: &crate::sent_uploads::SentUpload,
    session: &mut imap::Session<T>,
    capture: &Arc<Mutex<AppendCapture>>,
) -> Result<()> {
    let mut u = store.sent_upload(&job.id)?.ok_or("上传任务不存在")?;
    let (account, raw) = store.upload_content(&u)?;
    let allow_renamed = account.provider == "qq";
    let target = store.upload_target(&u)?;
    let mailbox = examine_verified(session, &target)?;
    let validity = mailbox_uid_validity(session, &target, &mailbox)?
        .ok_or("已发送目录缺少可靠 UIDVALIDITY，未执行上传")?;
    let read_only = job.status != "queued";
    if read_only {
        if u.validity != validity || u.target != target {
            return Err("原上传目录的 UIDVALIDITY 已变化，不能确认旧上传结果".into());
        }
    } else {
        store.bind_upload(&u, &target, validity)?;
        u = store.sent_upload(&u.id)?.unwrap();
    }
    // Tencent may reject writes after EXAMINE. SELECT changes session access
    // only; it never marks/deletes mail and we never issue CLOSE/EXPUNGE.
    let selected = if read_only {
        examine_verified(session, &u.target)?
    } else {
        session.select(&u.target).map_err(err)?
    };
    if selected.uid_validity != Some(u.validity) {
        return Err("上传前目录 UIDVALIDITY 无法确认或已变化，尚未提交".into());
    }
    if let Some(uid) = u.uid {
        let server_id = sent_fetch_match(session, uid, &raw, allow_renamed)?;
        if !u.server_message_id.is_empty() && server_id != u.server_message_id {
            return Err("已确认的服务器 Message-ID 已变化，请人工核对".into());
        }
        store.set_upload_server_id(&u.id, &server_id)?;
        store.receipt_upload(&u, uid)?;
        return store.complete_upload(&store.sent_upload(&u.id)?.unwrap());
    }
    if let Some((uid, server_id)) = sent_find(session, &u, &raw, allow_renamed)? {
        store.set_upload_server_id(&u.id, &server_id)?;
        store.receipt_upload(&u, uid)?;
        return store.complete_upload(&store.sent_upload(&u.id)?.unwrap());
    }
    if read_only {
        return Err("暂未找到唯一且内容一致的已发送副本；不会重新上传，请稍后只读核对".into());
    }
    store.submit_upload(&u)?;
    *capture.lock().map_err(err)? = AppendCapture {
        enabled: true,
        ..Default::default()
    };
    // imap 2.4 does not escape the mailbox in its APPEND builder.
    let quoted = u.target.replace('\\', "\\\\").replace('"', "\\\"");
    let (headers, _) = mailparse::parse_headers(&raw).map_err(err)?;
    use mailparse::MailHeaderMap;
    let date = headers
        .get_first_value("Date")
        .and_then(|v| chrono::DateTime::parse_from_rfc2822(&v).ok());
    let result =
        session.append_with_flags_and_date(&quoted, &raw, &[imap::types::Flag::Seen], date);
    capture.lock().map_err(err)?.enabled = false;
    if matches!(&result, Err(imap::error::Error::Append)) {
        // imap 2.4 emits Error::Append exclusively before writing the literal.
        // A tagged NO/BAD therefore proves this attempt transmitted no MIME.
        if let Some(reason) = append_rejection(&*capture.lock().map_err(err)?) {
            if account.provider == "qq" && reason == "Mail has saved by smtp!" {
                store.smtp_reported_upload(&u.id)?;
                return Err("服务器报告 SMTP 已保存；等待新连接只读核对，不会再次上传".into());
            }
            let error = format!("服务器明确拒绝上传，原件尚未传输：{reason}");
            store.reject_upload_before_literal(&u.id, &error)?;
            return Err(error);
        }
    }
    result.map_err(|e| format!("上传已提交但确认未取得：{e}；不会自动重复上传"))?;
    let uid = append_uid(&*capture.lock().map_err(err)?, u.validity)?;
    if let Some(uid) = uid {
        store.receipt_upload(&u, uid)?;
    }
    // Reopen read-only after APPEND; never CLOSE/EXPUNGE or change other flags.
    let mailbox = examine_verified(session, &u.target)?;
    let current = mailbox_uid_validity(session, &u.target, &mailbox)?;
    if current != Some(u.validity) {
        return Err("上传后目标目录的 UIDVALIDITY 已变化，只能核对结果".into());
    }
    let uid = match uid {
        Some(uid) => {
            let server_id = sent_fetch_match(session, uid, &raw, allow_renamed)?;
            store.set_upload_server_id(&u.id, &server_id)?;
            uid
        }
        None => {
            let (uid, server_id) = sent_find(session, &u, &raw, allow_renamed)?
                .ok_or("上传成功响应已收到，但副本尚未核对到；不会再次上传")?;
            store.set_upload_server_id(&u.id, &server_id)?;
            uid
        }
    };
    if u.uid.is_none() && store.sent_upload(&u.id)?.unwrap().uid.is_none() {
        store.receipt_upload(&u, uid)?;
    }
    store.complete_upload(&store.sent_upload(&u.id)?.unwrap())
}
pub(crate) fn upload_sent(store: &Store, job: &crate::sent_uploads::SentUpload) -> Result<()> {
    let target = store.upload_target(job)?;
    let gate = crate::sync_control::folder_gate(&store.root, &job.account_id, &target)?;
    let _guard = gate.lock().map_err(err)?;
    let (a, _) = store.upload_content(job)?;
    let capture = Arc::new(Mutex::new(AppendCapture::default()));
    let shared = capture.clone();
    let mut session =
        imap_session_using(&a, &auth::credentials(&a)?, None, |inner| AppendStream {
            inner,
            capture: shared,
        })?;
    upload_sent_session(store, job, &mut session, &capture)
}

#[cfg(test)]
mod sent_tests {
    use super::*;
    use std::{
        collections::VecDeque,
        io::{Cursor, Read},
    };
    #[derive(Debug)]
    struct Wire {
        responses: VecDeque<Vec<u8>>,
        current: Cursor<Vec<u8>>,
        pending: bool,
        written: Arc<Mutex<Vec<u8>>>,
    }
    impl Read for Wire {
        fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
            self.current.read(b)
        }
    }
    impl Write for Wire {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.written.lock().unwrap().extend(b);
            self.pending = true;
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            if self.pending {
                self.current = Cursor::new(self.responses.pop_front().unwrap_or_default());
                self.pending = false;
            }
            Ok(())
        }
    }
    fn session(
        replies: Vec<Vec<u8>>,
    ) -> (
        imap::Session<AppendStream<Wire>>,
        Arc<Mutex<AppendCapture>>,
        Arc<Mutex<Vec<u8>>>,
    ) {
        let written = Arc::new(Mutex::new(Vec::new()));
        let capture = Arc::new(Mutex::new(AppendCapture::default()));
        let wire = Wire {
            responses: replies.into(),
            current: Cursor::new(Vec::new()),
            pending: false,
            written: written.clone(),
        };
        let client = imap::Client::new(AppendStream {
            inner: wire,
            capture: capture.clone(),
        });
        (
            client.login("fixture", "not-real").unwrap(),
            capture,
            written,
        )
    }
    fn examine(tag: &str, v: u32) -> Vec<u8> {
        format!("* 1 EXISTS\r\n* OK [UIDVALIDITY {v}] stable\r\n{tag} OK [READ-ONLY] done\r\n")
            .into_bytes()
    }
    fn fetch(tag: &str, uid: u32, raw: &[u8]) -> Vec<u8> {
        let mut r = format!("* 1 FETCH (UID {uid} BODY[] {{{}}}\r\n", raw.len()).into_bytes();
        r.extend(raw);
        r.extend(format!(")\r\n{tag} OK done\r\n").as_bytes());
        r
    }
    fn claim(s: &Store, id: &str) -> crate::sent_uploads::SentUpload {
        let u = s.sent_upload(id).unwrap().unwrap();
        assert!(s.claim_upload(&u).unwrap());
        u
    }
    #[test]
    fn append_uid_receipt_content_verification_and_source_link() {
        let (_temp, s, a, id, raw) = crate::sent_uploads::tests::fixture();
        let u = claim(&s, &id);
        let (mut session, c, w) = session(vec![
            b"a1 OK login\r\n".to_vec(),
            examine("a2", 7),
            examine("a3", 7),
            b"* SEARCH\r\na4 OK searched\r\n".to_vec(),
            b"+ ready\r\n".to_vec(),
            b"a5 OK [APPENDUID 7 9] appended\r\n".to_vec(),
            examine("a6", 7),
            fetch("a7", 9, &raw),
        ]);
        upload_sent_session(&s, &u, &mut session, &c).unwrap();
        assert_eq!(s.sent_upload(&id).unwrap().unwrap().status, "completed");
        assert_eq!(s.sent_upload(&id).unwrap().unwrap().origin, "appended");
        assert!(s.has_source(&a.id, "Sent Messages", "7:9").unwrap());
        assert_eq!(
            String::from_utf8_lossy(&w.lock().unwrap())
                .matches(" APPEND ")
                .count(),
            1
        );
        assert!(!c.lock().unwrap().input.windows(20).any(|v| v == &raw[..20]));
    }
    #[test]
    fn existing_relay_copy_and_missing_appenduid_never_create_extra_duplicates() {
        let (_temp, s, _, id, raw) = crate::sent_uploads::tests::fixture();
        let u = claim(&s, &id);
        let mut relayed = b"Received: relay-added-trace\r\n".to_vec();
        relayed.extend(&raw);
        let (mut session, c, w) = session(vec![
            b"a1 OK login\r\n".to_vec(),
            examine("a2", 7),
            examine("a3", 7),
            b"* SEARCH 9\r\na4 OK searched\r\n".to_vec(),
            fetch("a5", 9, &relayed),
        ]);
        upload_sent_session(&s, &u, &mut session, &c).unwrap();
        assert!(!String::from_utf8_lossy(&w.lock().unwrap()).contains("APPEND"));
        assert_eq!(s.sent_upload(&id).unwrap().unwrap().origin, "existing");
        let (_temp, s, _, id, raw) = crate::sent_uploads::tests::fixture();
        let u = claim(&s, &id);
        let (mut session, c, _) = self::session(vec![
            b"a1 OK login\r\n".to_vec(),
            examine("a2", 7),
            examine("a3", 7),
            b"* SEARCH\r\na4 OK searched\r\n".to_vec(),
            b"+ ready\r\n".to_vec(),
            b"a5 OK appended\r\n".to_vec(),
            examine("a6", 7),
            b"* SEARCH 9\r\na7 OK searched\r\n".to_vec(),
            fetch("a8", 9, &raw),
        ]);
        upload_sent_session(&s, &u, &mut session, &c).unwrap();
        assert_eq!(s.sent_upload(&id).unwrap().unwrap().uid, Some(9));
    }
    #[test]
    fn lost_confirmation_only_recovers_by_observation_and_never_reappends() {
        let (temp, s, _, id, raw) = crate::sent_uploads::tests::fixture();
        let u = claim(&s, &id);
        let (mut wire, c, _) = session(vec![
            b"a1 OK login\r\n".to_vec(),
            examine("a2", 7),
            examine("a3", 7),
            b"* SEARCH\r\na4 OK searched\r\n".to_vec(),
            b"+ ready\r\n".to_vec(),
            vec![],
        ]);
        assert!(upload_sent_session(&s, &u, &mut wire, &c).is_err());
        s.fail_upload(&id, "lost").unwrap();
        let s = Store::new(temp.path().into()).unwrap();
        assert!(s.due_uploads().unwrap().is_empty());
        assert!(s.sent_upload_action(&id, "retry").is_err());
        s.sent_upload_action(&id, "verify").unwrap();
        let u = claim(&s, &id);
        let (mut wire, c, w) = session(vec![
            b"a1 OK login\r\n".to_vec(),
            examine("a2", 7),
            examine("a3", 7),
            b"* SEARCH 9\r\na4 OK searched\r\n".to_vec(),
            fetch("a5", 9, &raw),
        ]);
        upload_sent_session(&s, &u, &mut wire, &c).unwrap();
        assert!(!String::from_utf8_lossy(&w.lock().unwrap()).contains("APPEND"));
        assert_eq!(s.sent_upload(&id).unwrap().unwrap().status, "completed");
    }
    #[test]
    fn ambiguous_copies_content_changes_and_receipt_mismatch_stop_upload() {
        for ids in ["9 10", "9"] {
            let (_temp, s, _, id, raw) = crate::sent_uploads::tests::fixture();
            let u = claim(&s, &id);
            let mut replies = vec![
                b"a1 OK login\r\n".to_vec(),
                examine("a2", 7),
                examine("a3", 7),
                format!("* SEARCH {ids}\r\na4 OK searched\r\n").into_bytes(),
            ];
            if ids == "9" {
                let mut changed = raw.clone();
                changed.extend(b"changed");
                replies.push(fetch("a5", 9, &changed));
            }
            let (mut wire, c, w) = session(replies);
            assert!(upload_sent_session(&s, &u, &mut wire, &c).is_err());
            assert!(!String::from_utf8_lossy(&w.lock().unwrap()).contains("APPEND"));
        }
        for receipt in [
            "a5 OK [APPENDUID 8 9] done\r\n",
            "a5 OK [APPENDUID 7 9:9] done\r\n",
        ] {
            let (_temp, s, _, id, _) = crate::sent_uploads::tests::fixture();
            let u = claim(&s, &id);
            let (mut wire, c, _) = session(vec![
                b"a1 OK login\r\n".to_vec(),
                examine("a2", 7),
                examine("a3", 7),
                b"* SEARCH\r\na4 OK searched\r\n".to_vec(),
                b"+ ready\r\n".to_vec(),
                receipt.as_bytes().to_vec(),
            ]);
            assert!(upload_sent_session(&s, &u, &mut wire, &c).is_err());
            s.fail_upload(&id, "bad receipt").unwrap();
            assert_eq!(s.sent_upload(&id).unwrap().unwrap().status, "uncertain");
        }
    }
    #[test]
    fn original_headers_mime_and_attachment_bytes_are_preserved() {
        let (_temp, _, _, _, raw) = crate::sent_uploads::tests::fixture();
        let mut traced = b"DKIM-Signature: relay\r\n".to_vec();
        traced.extend(&raw);
        assert!(sent_content_matches(&raw, &traced).unwrap());
        let mut changed = b"Reply-To: stranger@example.com\r\n".to_vec();
        changed.extend(&raw);
        assert!(!sent_content_matches(&raw, &changed).unwrap());
        for tail in [b"\r\n".as_slice(), b"\r\n\r\n".as_slice()] {
            let mut padded = raw.clone();
            padded.extend(tail);
            assert!(sent_content_matches(&raw, &padded).unwrap());
        }
        for tail in [b"extra epilogue".as_slice(), b"\r\n\r\n\r\n".as_slice()] {
            let mut changed = raw.clone();
            changed.extend(tail);
            assert!(!sent_content_matches(&raw, &changed).unwrap());
        }
        let plain = b"Message-ID: <plain@example.com>\r\nContent-Type: text/plain\r\n\r\nbody\r\n";
        let mut padded = plain.to_vec();
        padded.extend(b"\r\n");
        assert!(!sent_content_matches(plain, &padded).unwrap());
        let mut changed = raw.clone();
        changed.extend(b"modified body");
        assert!(!sent_content_matches(&raw, &changed).unwrap());
    }
    #[test]
    fn qq_rewritten_identifier_requires_unique_complete_payload_and_preserves_reply_links() {
        for duplicate in [false, true] {
            let (_temp, s, mut a, id, raw) = crate::sent_uploads::tests::fixture();
            a.provider = "qq".into();
            s.save_account(&a).unwrap();
            let u = claim(&s, &id);
            let remote = String::from_utf8(raw.clone())
                .unwrap()
                .replace(&u.message_id, "<rewritten@example.com>")
                .into_bytes();
            let (_, end) = mailparse::parse_headers(&remote).unwrap();
            let mut replies = vec![
                b"a1 OK login\r\n".to_vec(),
                examine("a2", 7),
                examine("a3", 7),
                b"* SEARCH\r\na4 OK searched\r\n".to_vec(),
                if duplicate {
                    b"* SEARCH 9 10\r\na5 OK searched\r\n".to_vec()
                } else {
                    b"* SEARCH 9\r\na5 OK searched\r\n".to_vec()
                },
            ];
            let mut header = Vec::new();
            for uid in if duplicate { vec![9, 10] } else { vec![9] } {
                header.extend(
                    format!("* 1 FETCH (UID {uid} BODY[HEADER] {{{}}}\r\n", end).as_bytes(),
                );
                header.extend(&remote[..end]);
                header.extend(b")\r\n");
            }
            header.extend(b"a6 OK done\r\n");
            replies.push(header);
            replies.push(fetch("a7", 9, &remote));
            if duplicate {
                replies.push(fetch("a8", 10, &remote));
            }
            let (mut wire, c, w) = session(replies);
            let result = upload_sent_session(&s, &u, &mut wire, &c);
            assert!(!String::from_utf8_lossy(&w.lock().unwrap()).contains("APPEND"));
            if duplicate {
                assert!(result.is_err());
                continue;
            }
            result.unwrap();
            let completed = s.sent_upload(&id).unwrap().unwrap();
            assert_eq!(completed.server_message_id, "<rewritten@example.com>");
            assert_eq!(completed.origin, "existing");
            let local = s.snapshot(&crate::tests::query()).unwrap().messages[0].clone();
            assert_eq!(s.message_raw(&s.mail(&local.id).unwrap()).unwrap(), raw);
            let reply=b"From: recipient@example.com\r\nTo: test@example.com\r\nMessage-ID: <reply@example.com>\r\nIn-Reply-To: <rewritten@example.com>\r\nSubject: reply\r\nDate: Wed, 07 Oct 2026 00:00:00 +0000\r\n\r\nreply";
            s.ingest(&a, "INBOX", "7:12", reply, true).unwrap();
            assert_eq!(s.conversation(&local.id).unwrap().len(), 2);
        }
    }
    #[test]
    fn broad_qq_date_search_prefilters_headers_and_fetches_only_one_complete_candidate() {
        let (_temp, s, mut a, id, raw) = crate::sent_uploads::tests::fixture();
        a.provider = "qq".into();
        s.save_account(&a).unwrap();
        let u = claim(&s, &id);
        let remote = String::from_utf8(raw.clone())
            .unwrap()
            .replace(&u.message_id, "<rewritten@example.com>")
            .into_bytes();
        let (_, end) = mailparse::parse_headers(&remote).unwrap();
        let list = (1..=30)
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        let mut headers = Vec::new();
        for uid in 1..=30 {
            let mut header = remote[..end].to_vec();
            if uid != 30 {
                header = [b"Subject: unrelated\r\n".as_slice(), header.as_slice()].concat();
            }
            headers.extend(
                format!(
                    "* {uid} FETCH (UID {uid} BODY[HEADER] {{{}}}\r\n",
                    header.len()
                )
                .as_bytes(),
            );
            headers.extend(header);
            headers.extend(b")\r\n");
        }
        headers.extend(b"a6 OK done\r\n");
        let (mut wire, c, w) = session(vec![
            b"a1 OK login\r\n".to_vec(),
            examine("a2", 7),
            examine("a3", 7),
            b"* SEARCH\r\na4 OK done\r\n".to_vec(),
            format!("* SEARCH {list}\r\na5 OK done\r\n").into_bytes(),
            headers,
            fetch("a7", 30, &remote),
        ]);
        upload_sent_session(&s, &u, &mut wire, &c).unwrap();
        assert_eq!(s.sent_upload(&id).unwrap().unwrap().uid, Some(30));
        let commands = String::from_utf8_lossy(&w.lock().unwrap()).into_owned();
        assert_eq!(commands.matches("BODY.PEEK[]").count(), 1);
        assert!(!commands.contains("APPEND"));
    }
    #[test]
    fn renamed_candidate_with_same_boundary_but_changed_headers_never_uploads_or_logs_values() {
        let (_temp, s, mut account, id, raw) = crate::sent_uploads::tests::fixture();
        account.provider = "qq".into();
        s.save_account(&account).unwrap();
        let u = claim(&s, &id);
        let mut remote = String::from_utf8(raw.clone())
            .unwrap()
            .replace(&u.message_id, "<changed@example.com>")
            .into_bytes();
        remote = [
            b"Reply-To: private-fixture@example.com\r\n".as_slice(),
            remote.as_slice(),
        ]
        .concat();
        let (_, end) = mailparse::parse_headers(&remote).unwrap();
        let mut header = format!("* 1 FETCH (UID 9 BODY[HEADER] {{{end}}}\r\n").into_bytes();
        header.extend(&remote[..end]);
        header.extend(b")\r\na6 OK Header\r\n");
        let (mut wire, c, w) = session(vec![
            b"a1 OK login\r\n".to_vec(),
            examine("a2", 7),
            examine("a3", 7),
            b"* SEARCH\r\na4 OK searched\r\n".to_vec(),
            b"* SEARCH 9\r\na5 OK searched\r\n".to_vec(),
            header,
        ]);
        let e = upload_sent_session(&s, &u, &mut wire, &c).unwrap_err();
        assert!(e.contains("Reply-To"));
        assert!(!e.contains("private-fixture"));
        assert!(!String::from_utf8_lossy(&w.lock().unwrap()).contains("APPEND"));
        assert_eq!(
            s.upload_content(&s.sent_upload(&id).unwrap().unwrap())
                .unwrap()
                .1,
            raw
        );
    }
    #[test]
    fn smtp_saved_rejection_only_checks_fresh_connections_until_unique_copy_is_verified() {
        let (_temp, s, mut a, id, raw) = crate::sent_uploads::tests::fixture();
        a.provider = "qq".into();
        s.save_account(&a).unwrap();
        let u = claim(&s, &id);
        let (mut wire, c, w) = session(vec![
            b"a1 OK login\r\n".to_vec(),
            examine("a2", 7),
            examine("a3", 7),
            b"* SEARCH\r\na4 OK searched\r\n".to_vec(),
            b"* SEARCH\r\na5 OK searched\r\n".to_vec(),
            b"a6 NO Mail has saved by smtp!\r\n".to_vec(),
        ]);
        let error = upload_sent_session(&s, &u, &mut wire, &c).unwrap_err();
        s.fail_upload(&id, &error).unwrap();
        assert_eq!(s.sent_upload(&id).unwrap().unwrap().status, "checking");
        assert!(!w
            .lock()
            .unwrap()
            .windows(raw.len())
            .any(|bytes| bytes == raw));
        assert!(s.sent_upload_action(&id, "retry").is_err());
        for visible in [false, true] {
            let u = claim(&s, &id);
            let mut replies = vec![
                b"a1 OK login\r\n".to_vec(),
                examine("a2", 7),
                examine("a3", 7),
            ];
            if visible {
                replies.push(b"* SEARCH 9\r\na4 OK searched\r\n".to_vec());
                replies.push(fetch("a5", 9, &raw));
            } else {
                replies.push(b"* SEARCH\r\na4 OK searched\r\n".to_vec());
                replies.push(b"* SEARCH\r\na5 OK searched\r\n".to_vec());
            }
            let (mut wire, c, w) = session(replies);
            let result = upload_sent_session(&s, &u, &mut wire, &c);
            let commands = String::from_utf8_lossy(&w.lock().unwrap()).into_owned();
            for forbidden in ["APPEND", "SELECT ", "STORE", "EXPUNGE"] {
                assert!(!commands.contains(forbidden));
            }
            if let Err(e) = &result {
                s.fail_upload(&id, e).unwrap();
            }
            assert_eq!(
                s.sent_upload(&id).unwrap().unwrap().status,
                if visible { "completed" } else { "checking" }
            );
        }
        let completed = s.sent_upload(&id).unwrap().unwrap();
        assert_eq!(completed.origin, "existing");
        assert_eq!(completed.uid, Some(9));
        assert!(s.has_source(&a.id, "Sent Messages", "7:9").unwrap());
        assert_eq!(s.upload_content(&completed).unwrap().1, raw);
        assert_eq!(s.outbox().unwrap()[0].status, "sent");
    }
    #[test]
    fn tagged_rejection_before_literal_is_retryable_without_resending_smtp() {
        let (_temp, s, _, id, raw) = crate::sent_uploads::tests::fixture();
        let u = claim(&s, &id);
        let (mut wire, c, w) = session(vec![
            b"a1 OK login\r\n".to_vec(),
            examine("a2", 7),
            examine("a3", 7),
            b"* SEARCH\r\na4 OK searched\r\n".to_vec(),
            b"a5 NO APPEND not permitted\r\n".to_vec(),
        ]);
        let error = upload_sent_session(&s, &u, &mut wire, &c).unwrap_err();
        assert!(error.contains("原件尚未传输"));
        assert_eq!(s.sent_upload(&id).unwrap().unwrap().status, "blocked");
        assert!(!w.lock().unwrap().windows(raw.len()).any(|b| b == raw));
        s.sent_upload_action(&id, "retry").unwrap();
        assert_eq!(s.outbox().unwrap()[0].status, "sent");
        assert_eq!(s.sent_upload(&id).unwrap().unwrap().status, "queued");
    }
}

/// Size-only inventory through a fresh read-only connection for every directory.
/// A failed protocol stream is dropped here, never used for the next directory.
pub(crate) fn saving_inventory(
    store: &Store,
    a: &Account,
    folder: &str,
    control: &ConnectionControl,
) -> Result<crate::retention_budget::Inventory> {
    let secret = auth::credentials(a)?;
    let result = catch_unwind(AssertUnwindSafe(
        || -> Result<crate::retention_budget::Inventory> {
            if a.protocol == "imap" {
                let mut session = imap_session_using(a, &secret, Some(control), |stream| stream)?;
                let result = saving_imap_inventory(&mut session, folder, || {
                    crate::retention_budget::check_account(store, a, control)
                });
                if result.is_ok() {
                    let _ = session.logout();
                }
                result
            } else {
                let mut pop = pop_session_using(a, &secret, Some(control))?;
                pop_command(&mut pop, "UIDL")?;
                let before = pop_inventory_lines(&pop_multiline(&mut pop)?)?;
                crate::retention_budget::check_account(store, a, control)?;
                pop_command(&mut pop, "LIST")?;
                let sizes = pop_inventory_lines(&pop_multiline(&mut pop)?)?;
                pop_command(&mut pop, "UIDL")?;
                let after = pop_inventory_lines(&pop_multiline(&mut pop)?)?;
                let result = saving_pop_inventory(&before, &sizes, &after);
                if result.is_ok() {
                    let _ = pop_command(&mut pop, "QUIT");
                }
                result
            }
        },
    ))
    .unwrap_or_else(|_| Err("服务器预算响应解析异常，请重新检查".into()));
    control.clear();
    result
}
fn pop_inventory_lines(bytes: &[u8]) -> Result<std::collections::HashMap<u32, String>> {
    let text = std::str::from_utf8(bytes).map_err(err)?;
    let mut rows = std::collections::HashMap::new();
    for line in text.lines() {
        let fields = line.split_whitespace().collect::<Vec<_>>();
        if fields.len() != 2 {
            return Err("POP3 数量/大小响应不完整".into());
        }
        let index: u32 = fields[0].parse().map_err(err)?;
        if index == 0 || rows.insert(index, fields[1].into()).is_some() {
            return Err("POP3 数量/大小响应含重复编号".into());
        }
    }
    Ok(rows)
}
fn saving_pop_inventory(
    before: &std::collections::HashMap<u32, String>,
    sizes: &std::collections::HashMap<u32, String>,
    after: &std::collections::HashMap<u32, String>,
) -> Result<crate::retention_budget::Inventory> {
    if before != after || before.len() != sizes.len() {
        return Err("检查期间服务器邮件数量或编号变化，请重新检查".into());
    }
    let mut remote_ids = std::collections::HashSet::new();
    let mut rows = Vec::new();
    for (index, uidl) in before {
        if !remote_ids.insert(uidl) {
            return Err("POP3 返回重复邮件标识，无法估算剩余空间".into());
        }
        let size: u64 = sizes
            .get(index)
            .ok_or("服务器未返回全部邮件大小")?
            .parse()
            .map_err(err)?;
        if size == 0 {
            return Err("服务器返回无效邮件大小".into());
        }
        rows.push((uidl.clone(), size));
    }
    Ok(crate::retention_budget::Inventory { rows, stable: true })
}
fn saving_imap_inventory<T: std::io::Read + Write>(
    session: &mut imap::Session<T>,
    folder: &str,
    check: impl Fn() -> Result<()>,
) -> Result<crate::retention_budget::Inventory> {
    check()?;
    let mailbox = examine_verified(session, folder)
        .map_err(|_| "服务器目录数量响应无效、被拒绝或连接中断".to_string())?;
    let mut ids = session
        .uid_search("ALL")
        .map_err(|_| "服务器邮件编号检查失败，预算未完成".to_string())?
        .into_iter()
        .collect::<Vec<_>>();
    let mut exists = mailbox.exists;
    for event in session.unsolicited_responses.try_iter() {
        if let imap::types::UnsolicitedResponse::Exists(n) = event {
            exists = n;
        }
    }
    if ids.len() != exists as usize {
        return Err("目录数量与邮件编号矛盾或检查期间发生变化，请重新检查".into());
    }
    if ids.len() > 200_000 || ids.contains(&0) {
        return Err("服务器目录编号异常或超过本次 20 万封检查范围".into());
    }
    let validity = mailbox.uid_validity.filter(|v| *v > 0);
    ids.sort_unstable();
    let mut rows = Vec::new();
    for batch in ids.chunks(500) {
        check()?;
        let requested = batch
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        let set = batch
            .iter()
            .map(u32::to_string)
            .collect::<Vec<_>>()
            .join(",");
        let response = session
            .run_command_and_read_response(format!("UID FETCH {set} (UID RFC822.SIZE)"))
            .map_err(|_| "服务器大小响应无效、被拒绝或连接中断".to_string())?;
        let sizes = saving_sizes(&response, &requested)?;
        for uid in batch {
            let size = *sizes
                .get(uid)
                .ok_or("服务器未返回全部邮件大小，预算检查未完成")?;
            let remote =
                validity.map_or_else(|| format!("unknown:{uid}"), |v| format!("{v}:{uid}"));
            rows.push((remote, size));
        }
    }
    check()?;
    let final_mailbox = examine_verified(session, folder)
        .map_err(|_| "服务器目录数量响应无效、被拒绝或连接中断".to_string())?;
    if final_mailbox.uid_validity.filter(|v| *v > 0) != validity {
        return Err("检查期间 UIDVALIDITY 变化，请重新检查".into());
    }
    let after = session
        .uid_search("ALL")
        .map_err(|_| "服务器邮件编号检查失败，预算未完成".to_string())?;
    let mut final_exists = final_mailbox.exists;
    for event in session.unsolicited_responses.try_iter() {
        if let imap::types::UnsolicitedResponse::Exists(n) = event {
            final_exists = n;
        }
    }
    if after.len() != final_exists as usize
        || after.len() != ids.len()
        || ids.iter().any(|uid| !after.contains(uid))
    {
        return Err("检查期间服务器目录变化，请重新检查预算".into());
    }
    Ok(crate::retention_budget::Inventory {
        rows,
        stable: validity.is_some(),
    })
}
fn saving_sizes(
    response: &[u8],
    requested: &std::collections::HashSet<u32>,
) -> Result<std::collections::HashMap<u32, u64>> {
    let mut rows = std::collections::HashMap::new();
    let mut remaining = response;
    while !remaining.is_empty() {
        let (rest, response) = imap_proto::parse_response(remaining)
            .map_err(|_| "服务器邮件大小响应无效或不完整".to_string())?;
        remaining = rest;
        if let imap_proto::Response::Fetch(_, attrs) = response {
            let uid = attrs.iter().find_map(|a| {
                if let imap_proto::AttributeValue::Uid(v) = a {
                    Some(*v)
                } else {
                    None
                }
            });
            let Some(uid) = uid.filter(|uid| requested.contains(uid)) else {
                continue;
            };
            if attrs
                .iter()
                .filter(|a| matches!(a, imap_proto::AttributeValue::Uid(_)))
                .count()
                != 1
            {
                return Err("服务器大小响应含重复邮件编号".into());
            }
            let sizes = attrs
                .iter()
                .filter_map(|a| {
                    if let imap_proto::AttributeValue::Rfc822Size(v) = a {
                        Some(*v as u64)
                    } else {
                        None
                    }
                })
                .collect::<Vec<_>>();
            if sizes.len() != 1 || sizes[0] == 0 || rows.insert(uid, sizes[0]).is_some() {
                return Err("服务器邮件大小缺失、重复或无效".into());
            }
        }
    }
    Ok(rows)
}

#[cfg(test)]
mod saving_inventory_tests {
    use super::*;
    use std::io::{Cursor, Read};
    #[derive(Debug)]
    struct Transcript {
        input: Cursor<Vec<u8>>,
        output: Arc<Mutex<Vec<u8>>>,
    }
    impl Read for Transcript {
        fn read(&mut self, bytes: &mut [u8]) -> std::io::Result<usize> {
            self.input.read(bytes)
        }
    }
    impl Write for Transcript {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            self.output.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    fn inventory(response: &str) -> (Result<crate::retention_budget::Inventory>, String) {
        let output = Arc::new(Mutex::new(Vec::new()));
        let transcript = Transcript {
            input: Cursor::new(response.as_bytes().to_vec()),
            output: output.clone(),
        };
        let mut session = imap::Client::new(transcript)
            .login("fixture", "fixture-only")
            .unwrap();
        let result = saving_imap_inventory(&mut session, "INBOX", || Ok(()));
        let commands = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        (result, commands)
    }
    #[test]
    fn imap_logout_accepts_bye_without_tagged_completion() {
        let output = Arc::new(Mutex::new(Vec::new()));
        let transcript = Transcript {
            input: Cursor::new(b"a1 OK Login\r\n* BYE iCloud closing\r\n".to_vec()),
            output: output.clone(),
        };
        let session = imap::Client::new(transcript)
            .login("fixture", "fixture-only")
            .unwrap();

        best_effort_imap_logout(session);

        let commands = String::from_utf8(output.lock().unwrap().clone()).unwrap();
        assert!(commands.contains("a2 LOGOUT"));
    }
    fn response(validity: &str, last_validity: &str, fetch: &str, after: &str) -> String {
        format!("a1 OK Login\r\n* 2 EXISTS\r\n* FLAGS ()\r\n{validity}a2 OK [READ-ONLY] Open\r\n* SEARCH 12 13\r\na3 OK Search\r\n{fetch}a4 OK Sizes\r\n* 2 EXISTS\r\n* FLAGS ()\r\n{last_validity}a5 OK [READ-ONLY] Open\r\n* SEARCH {after}\r\na6 OK Search\r\n")
    }
    #[test]
    fn size_inventory_reads_all_server_uids_without_body_marking_or_source_mutation() {
        let r = response(
            "* OK [UIDVALIDITY 7] Valid\r\n",
            "* OK [UIDVALIDITY 7] Valid\r\n",
            "* 1 FETCH (UID 12 RFC822.SIZE 100)\r\n* 2 FETCH (UID 13 RFC822.SIZE 200)\r\n",
            "12 13",
        );
        let (result, commands) = inventory(&r);
        let data = result.unwrap();
        assert_eq!(data.rows, vec![("7:12".into(), 100), ("7:13".into(), 200)]);
        assert!(data.stable);
        assert!(commands.contains("EXAMINE \"INBOX\""));
        assert!(commands.contains("UID FETCH 12,13 (UID RFC822.SIZE)"));
        for forbidden in ["BODY", "STORE", "SELECT INBOX", "MOVE", "EXPUNGE"] {
            assert!(!commands.contains(forbidden));
        }
    }
    #[test]
    fn missing_sizes_truncated_and_changed_namespaces_never_claim_complete_inventory() {
        let v = "* OK [UIDVALIDITY 7] Valid\r\n";
        for fetch in [
            "* 1 FETCH (UID 12 RFC822.SIZE 100)\r\n",
            "* 1 FETCH (UID 12 RFC822.SIZE 100)\r\n* 2 FETCH (UID 13 RFC822.SIZE 0)\r\n",
            "* 1 FETCH (UID 12 RFC822.SIZE 100)\r\n* 2 FETCH (UID 13 RFC822.SIZE 200",
        ] {
            assert!(inventory(&response(v, v, fetch, "12 13")).0.is_err());
        }
        let fetch = "* 1 FETCH (UID 12 RFC822.SIZE 100)\r\n* 2 FETCH (UID 13 RFC822.SIZE 200)\r\n";
        assert!(inventory(&response(
            v,
            "* OK [UIDVALIDITY 8] Valid\r\n",
            fetch,
            "12 13"
        ))
        .0
        .is_err());
        assert!(inventory(&response(v, v, fetch, "12 14")).0.is_err());
        assert!(
            !inventory(&response("", "", fetch, "12 13"))
                .0
                .unwrap()
                .stable
        );
        let r = response(v, v, fetch, "12 13").replacen(
            "a4 OK Sizes\r\n* 2 EXISTS",
            "a4 OK Sizes\r\n* 0 EXISTS",
            1,
        );
        assert!(inventory(&r).0.is_err());
        assert!(saving_sizes(
            b"* 1 FETCH (UID 12 UID 13 RFC822.SIZE 100)\r\n",
            &std::collections::HashSet::from([12, 13])
        )
        .is_err());
    }
    #[test]
    fn contradictory_container_stops_before_size_fetch() {
        let (result, commands) = inventory("a1 OK Login\r\n* 0 EXISTS\r\n* FLAGS ()\r\na2 OK [READ-ONLY] Open\r\n* SEARCH 12\r\na3 OK Search\r\n");
        assert!(result.is_err());
        assert!(!commands.contains("UID FETCH"));
    }
    #[test]
    fn pop_sizes_require_complete_unique_uidl_and_stable_snapshot() {
        let before = pop_inventory_lines(b"1 abc\r\n2 def\r\n").unwrap();
        let sizes = pop_inventory_lines(b"1 100\r\n2 200\r\n").unwrap();
        assert_eq!(
            saving_pop_inventory(&before, &sizes, &before)
                .unwrap()
                .rows
                .len(),
            2
        );
        assert!(saving_pop_inventory(
            &before,
            &sizes,
            &pop_inventory_lines(b"1 abc\r\n2 changed\r\n").unwrap()
        )
        .is_err());
        assert!(pop_inventory_lines(b"1 abc\r\n1 def\r\n").is_err());
        assert!(saving_pop_inventory(
            &pop_inventory_lines(b"1 abc\r\n2 abc\r\n").unwrap(),
            &sizes,
            &before
        )
        .is_err());
    }
    #[test]
    fn connection_errors_report_explicit_stage_and_endpoint() {
        let closed_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let closed_port = closed_listener.local_addr().unwrap().port();
        drop(closed_listener);

        let tcp_err = socket("127.0.0.1", closed_port).unwrap_err();
        assert!(
            tcp_err.contains(&format!("连接服务器失败（127.0.0.1:{closed_port}）：")),
            "unexpected tcp error: {tcp_err}"
        );

        let mut account = Account {
            id: "acc-stage-test".into(),
            name: "测试邮箱".into(),
            email: "tester@example.com".into(),
            provider: "custom".into(),
            protocol: "imap".into(),
            incoming_host: "127.0.0.1".into(),
            incoming_port: closed_port,
            incoming_tls: "tls".into(),
            smtp_host: "127.0.0.1".into(),
            smtp_port: closed_port,
            smtp_tls: "tls".into(),
            username: "tester@example.com".into(),
            smtp_username: String::new(),
            auth: "password".into(),
            oauth_client_id: String::new(),
            enabled: true,
            save_locally: true,
            server_retention_days: None,
            last_sync: None,
            error: None,
            ews_url: String::new(),
        };
        let secret = Secret {
            password: "test-password".into(),
            ..Default::default()
        };
        let stages = std::cell::RefCell::new(Vec::<String>::new());
        let closed_err = test_with_progress(&account, &secret, &|stage| {
            stages.borrow_mut().push(stage.to_string());
        })
        .unwrap_err();
        assert_eq!(*stages.borrow(), vec!["incoming".to_string()]);
        assert!(
            closed_err.contains(&format!("连接服务器失败（127.0.0.1:{closed_port}）：")),
            "unexpected closed port error: {closed_err}"
        );

        let tls_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let tls_port = tls_listener.local_addr().unwrap().port();
        let tls_server = std::thread::spawn(move || {
            let _ = tls_listener.accept();
        });
        account.incoming_port = tls_port;
        let tls_err = test_with_progress(&account, &secret, &|_| {}).unwrap_err();
        tls_server.join().unwrap();
        assert!(
            tls_err.contains(&format!("收件 TLS 握手失败（127.0.0.1:{tls_port}）：")),
            "unexpected tls error: {tls_err}"
        );

        let starttls_listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let starttls_port = starttls_listener.local_addr().unwrap().port();
        let starttls_server = std::thread::spawn(move || {
            let _ = starttls_listener.accept();
        });
        account.incoming_port = starttls_port;
        account.incoming_tls = "starttls".into();
        let starttls_err = test_with_progress(&account, &secret, &|_| {}).unwrap_err();
        starttls_server.join().unwrap();
        assert!(
            starttls_err.contains("IMAP STARTTLS"),
            "unexpected starttls error: {starttls_err}"
        );
    }

    #[test]
    fn remote_folder_names_are_trimmed_and_reject_reserved_or_ambiguous_values() {
        let mut account = crate::tests::account();
        let cached = vec![RemoteFolder {
            account_id: account.id.clone(),
            name: "Projects".into(),
            display_name: "Projects".into(),
            delimiter: Some("/".into()),
            selectable: true,
            sync_error: None,
            detected_roles: None,
            roles: Vec::new(),
        }];
        assert_eq!(
            validate_remote_folder_name(&account, &cached, "  Archive 2026  ").unwrap(),
            "Archive 2026"
        );
        let unicode = validate_remote_folder_name(&account, &cached, "  项目 2026  ").unwrap();
        assert_eq!(crate::remote::display_name(&unicode), "项目 2026");
        let unicode_cached = vec![RemoteFolder {
            account_id: account.id.clone(),
            name: unicode,
            display_name: "项目 2026".into(),
            delimiter: Some("/".into()),
            selectable: true,
            sync_error: None,
            detected_roles: None,
            roles: Vec::new(),
        }];
        assert!(validate_remote_folder_name(&account, &unicode_cached, "项目 2026").is_err());
        for invalid in [
            "", "INBOX", "inbox", "projects", "/Archive", "Archive/", "A//B",
        ] {
            assert!(
                validate_remote_folder_name(&account, &cached, invalid).is_err(),
                "{invalid} should be rejected"
            );
        }
        assert!(validate_remote_folder_name(&account, &cached, "A\nB").is_err());
        account.enabled = false;
        assert!(validate_remote_folder_name(&account, &cached, "Archive").is_err());
        account.enabled = true;
        account.protocol = "pop3".into();
        assert!(validate_remote_folder_name(&account, &cached, "Archive").is_err());
    }

    #[test]
    fn only_selectable_custom_folders_can_be_renamed_or_deleted() {
        let mut account = crate::tests::account();
        let folder = |name: &str, selectable: bool, roles: Vec<FolderRole>| RemoteFolder {
            account_id: account.id.clone(),
            name: name.into(),
            display_name: name.into(),
            delimiter: Some("/".into()),
            selectable,
            sync_error: None,
            detected_roles: None,
            roles,
        };
        let cached = vec![
            folder("Projects", true, Vec::new()),
            folder("INBOX", true, vec![FolderRole::Inbox]),
            folder("Sent", true, vec![FolderRole::Sent]),
            folder("Container", false, Vec::new()),
        ];
        assert_eq!(
            validate_existing_remote_folder(&account, &cached, "Projects", "重命名")
                .unwrap()
                .name,
            "Projects"
        );
        for invalid in ["INBOX", "Sent", "Container", "Missing"] {
            assert!(
                validate_existing_remote_folder(&account, &cached, invalid, "删除").is_err(),
                "{invalid} should be rejected"
            );
        }
        account.enabled = false;
        assert!(validate_existing_remote_folder(&account, &cached, "Projects", "删除").is_err());
        account.enabled = true;
        account.protocol = "pop3".into();
        assert!(validate_existing_remote_folder(&account, &cached, "Projects", "删除").is_err());
    }
}
