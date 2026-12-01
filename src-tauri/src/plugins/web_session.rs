//! Host-managed authenticated web sessions for installed tag providers.
use super::{
    manifest::{AccountType, LoginPresentation, WebTagProvider},
    Result, NETWORK, UNAVAILABLE,
};
use crate::{credentials, models::Account};
use reqwest::{blocking::Client, header, Url};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    io::Read,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
    time::{Duration, Instant},
};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, Webview, WebviewUrl, Window};

const LOGIN_TIMEOUT: Duration = Duration::from_secs(600);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BODY: u64 = 2 * 1024 * 1024;
pub(super) const SESSION_REQUIRED: &str = "plugin.sessionRequired";
const SHELL_CANCEL: &str = "https://anser.invalid/plugin-login/cancel";
const SHELL_HEIGHT: f64 = 164.0;
const LOGIN_WIDTH: f64 = 560.0;
const LOGIN_HEIGHT: f64 = 720.0;

#[derive(Clone, Deserialize, Serialize)]
struct Cookie {
    name: String,
    value: String,
    path: String,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Session {
    origin: Url,
    pub session_path: String,
    token: Option<String>,
    cookies: Vec<Cookie>,
}

fn entry(plugin: &str, account: &str) -> Result<credentials::Entry> {
    credentials::entry(&format!("plugin-web:{plugin}:{account}"))
}

pub(super) fn load(plugin: &str, account: &str, configuration: &WebTagProvider) -> Result<Session> {
    let raw = entry(plugin, account)?
        .get_password()
        .map_err(|_| SESSION_REQUIRED)?;
    let session: Session = serde_json::from_str(&raw).map_err(|_| SESSION_REQUIRED)?;
    if !configuration.allows_url(&session.origin) {
        return Err(SESSION_REQUIRED.into());
    }
    Ok(session)
}

pub(super) fn save(plugin: &str, account: &str, session: &Session) -> Result<()> {
    let encoded = serde_json::to_string(session).map_err(|_| SESSION_REQUIRED)?;
    entry(plugin, account)?.set_password(&encoded)
}

pub(super) fn remove(plugin: &str, account: &str) -> Result<()> {
    entry(plugin, account)?.replace(None).map(|_| ())
}

impl Cookie {
    fn matches(&self, path: &str) -> bool {
        path == self.path
            || path
                .strip_prefix(&self.path)
                .is_some_and(|rest| self.path.ends_with('/') || rest.starts_with('/'))
    }

    fn valid(&self) -> bool {
        !self.name.is_empty()
            && self.path.starts_with('/')
            && !self.value.is_empty()
            && self.value.len() <= 8192
            && !self
                .value
                .chars()
                .any(|char| char.is_control() || char == ';')
    }
}

fn account_type<'a>(
    account: &Account,
    configuration: &'a WebTagProvider,
) -> Result<&'a AccountType> {
    configuration
        .account_types
        .iter()
        .find(|profile| profile.provider == account.provider)
        .ok_or(UNAVAILABLE.into())
}

fn login_url(
    account: &Account,
    configuration: &WebTagProvider,
    profile: &AccountType,
) -> Result<Url> {
    let domain = account
        .email
        .rsplit_once('@')
        .map(|(_, domain)| domain.to_ascii_lowercase());
    let url = domain
        .as_ref()
        .and_then(|domain| profile.email_logins.get(domain))
        .unwrap_or(&profile.login_url);
    Url::parse(url)
        .ok()
        .filter(|url| configuration.allows_url(url))
        .ok_or(UNAVAILABLE.into())
}

#[cfg(debug_assertions)]
fn preview_presentation(plugin: &str, account: &Account, url: &Url) -> Option<LoginPresentation> {
    use super::{validate_manifest, Contribution, Manifest, MAX_MANIFEST};
    use std::{env, fs::File};

    let path = env::var_os("ANSER_PREVIEW_PLUGIN_MANIFEST")?;
    let mut bytes = Vec::new();
    File::open(path)
        .ok()?
        .take(MAX_MANIFEST as u64 + 1)
        .read_to_end(&mut bytes)
        .ok()?;
    if bytes.len() > MAX_MANIFEST {
        return None;
    }
    let manifest: Manifest = serde_json::from_slice(&bytes).ok()?;
    if manifest.id != plugin {
        return None;
    }
    validate_manifest(&manifest).ok()?;
    let Contribution::WebTagProvider { configuration } = manifest.contributes else {
        return None;
    };
    let profile = account_type(account, &configuration).ok()?;
    if login_url(account, &configuration, profile).ok()?.as_str() != url.as_str() {
        return None;
    }
    profile.login_presentation.clone()
}

/*
 * Presentation is declared by the provider manifest. The host can reset page
 * chrome, hide promotional regions, center the official authentication card,
 * and open the provider's own QR tab. It never reads or changes form values.
 */
fn presentation_script(presentation: &LoginPresentation, language: &str) -> Result<String> {
    let data = serde_json::to_string(&json!({
        "presentation": presentation,
        "closeLabel": crate::interface_language::text(language, "plugin.webLoginCloseQr"),
    }))
    .map_err(|_| "plugin.loginWindow")?
    .replace('<', "\\u003c")
    .replace('>', "\\u003e")
    .replace('&', "\\u0026")
    .replace('\u{2028}', "\\u2028")
    .replace('\u{2029}', "\\u2029");
    Ok(r##"(() => {
  if (window.top !== window) return;
  const data = {data};
  const presentation = data.presentation;
  const elements = (selectors = []) => selectors.flatMap((selector) => {
    try {
      return Array.from(document.querySelectorAll(selector));
    } catch {
      return [];
    }
  });
  const element = (selector) => {
    try {
      return document.querySelector(selector);
    } catch {
      return null;
    }
  };
  const style = (nodes, declarations) => {
    for (const node of nodes) {
      for (const [property, value] of Object.entries(declarations)) {
        if (value !== null) node.style.setProperty(property, String(value), "important");
      }
    }
  };
  const visible = (node) => {
    if (!node) return false;
    const computed = window.getComputedStyle(node);
    if (computed.display === "none" || computed.visibility === "hidden" ||
        computed.opacity === "0") return false;
    const bounds = node.getBoundingClientRect();
    const centerX = bounds.left + bounds.width / 2;
    const centerY = bounds.top + bounds.height / 2;
    return bounds.width > 0 && bounds.height > 0 &&
      centerX > 0 && centerX < window.innerWidth &&
      centerY > 0 && centerY < window.innerHeight;
  };
  const addCloseControl = () => {
    if (!presentation.qr || !presentation.qr.close) return;
    const close = element(presentation.qr.close);
    if (!close) return;
    close.classList.add("anser-login-presentation-close");
    close.setAttribute("aria-label", data.closeLabel);
    close.title = data.closeLabel;
    close.addEventListener("click", () => {
      window.setTimeout(() => {
        apply();
      }, 50);
    });
    if (document.getElementById("anser-login-presentation-controls")) return;
    const controls = document.createElement("style");
    controls.id = "anser-login-presentation-controls";
    controls.textContent = `
      .anser-login-presentation-close {
        position: absolute !important;
        right: 12px !important;
        bottom: 12px !important;
        display: grid !important;
        width: 32px !important;
        height: 32px !important;
        place-items: center !important;
        border: 1px solid rgba(31, 65, 51, 0.12) !important;
        border-radius: 50% !important;
        background: rgba(255, 255, 255, 0.94) !important;
        box-shadow: 0 6px 18px rgba(31, 46, 40, 0.12) !important;
        color: #5f6b64 !important;
        text-decoration: none !important;
      }
      .anser-login-presentation-close::before {
        content: "×" !important;
        font: 20px/1 -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif !important;
      }
      .anser-login-presentation-close:hover {
        color: #18201c !important;
        background: #ffffff !important;
      }
      .anser-login-presentation-close:focus-visible {
        outline: 2px solid #2d5f4d !important;
        outline-offset: 2px !important;
      }
    `;
    (document.head || document.documentElement).appendChild(controls);
  };
  const startedAt = Date.now();
  let qrAttempts = 0;
  let qrSettled = false;
  const preferQr = () => {
    if (qrSettled || !presentation.qr) return;
    const panel = element(presentation.qr.panel);
    if (visible(panel)) {
      qrSettled = true;
      return;
    }
    if (qrSettled) return;
    if (qrAttempts >= 20 || Date.now() - startedAt < 1600) return;
    const trigger = element(presentation.qr.trigger);
    if (trigger) {
      qrAttempts += 1;
      trigger.click();
      window.setTimeout(apply, 400);
    }
  };
  const apply = () => {
    const card = element(presentation.card);
    if (!card) return;
    const dark = window.matchMedia("(prefers-color-scheme: dark)").matches;
    style([document.documentElement, document.body], {
      "min-width": "0",
      "min-height": "100%",
      "overflow-x": "hidden",
      "background": dark ? "#151a17" : "#f4f6f4"
    });
    style(elements(presentation.hide), { "display": "none" });
    style(elements(presentation.reset), {
      "width": "100%",
      "max-width": "100vw",
      "min-width": "0",
      "min-height": "0",
      "margin": "0",
      "padding": "0",
      "float": "none",
      "background": "none",
      "box-shadow": "none"
    });
    style(elements(presentation.layout), {
      "display": "flex",
      "width": "100%",
      "min-width": "0",
      "height": "auto",
      "min-height": "0",
      "align-items": "flex-start",
      "justify-content": "center",
      "margin": "0",
      "padding": "20px 0",
      "overflow": "visible",
      "background": "none"
    });
    style([card], {
      "position": "relative",
      "float": "none",
      "top": "auto",
      "left": "auto",
      "width": "432px",
      "max-width": "calc(100vw - 40px)",
      "height": "auto",
      "min-height": presentation.cardMinHeight ? `${presentation.cardMinHeight}px` : null,
      "margin": "0 auto",
      "padding": "0",
      "overflow": "visible",
      "border-radius": "18px",
      "background": "#ffffff",
      "box-shadow": "0 22px 60px rgba(31, 46, 40, 0.1)",
      "transform": "none"
    });
    if (presentation.cardContent) {
      style(elements([presentation.cardContent]), {
        "position": "static",
        "width": "100%",
        "min-width": "0",
        "height": "auto",
        "min-height": "0",
        "margin": "0",
        "overflow": "hidden",
        "border-radius": "18px",
        "background": "#ffffff",
        "box-shadow": "none"
      });
    }
    if (!presentation.qr) return;
    const panel = element(presentation.qr.panel);
    const qrHidden = elements(presentation.hideWhenQrOpen);
    if (visible(panel)) {
      style(qrHidden, { "display": "none" });
    } else {
      for (const node of qrHidden) node.style.removeProperty("display");
    }
    if (presentation.qr.overlay && panel) {
      style([panel], {
        "width": "100%",
        "height": "100%",
        "overflow": "hidden",
        "border-radius": "inherit",
        "background": "#ffffff",
        "z-index": "2"
      });
    }
    addCloseControl();
  };
  const start = () => {
    apply();
    for (const delay of [300, 900, 1800, 3000, 5000, 8000]) {
      window.setTimeout(() => {
        apply();
        preferQr();
      }, delay);
    }
    const qrInterval = window.setInterval(preferQr, 1200);
    window.setTimeout(() => window.clearInterval(qrInterval), 15000);
    window.addEventListener("load", () => {
      apply();
      preferQr();
    }, { once: true });
  };
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", start, { once: true });
  } else {
    start();
  }
})();"##
        .replace("{data}", &data))
}

#[cfg(any(target_os = "macos", test))]
fn cookie_domain_matches(domain: &str, host: &str) -> bool {
    let domain = domain.to_ascii_lowercase();
    if let Some(suffix) = domain.strip_prefix('.') {
        !suffix.is_empty() && (host == suffix || host.ends_with(&domain))
    } else {
        host == domain
    }
}

#[cfg(target_os = "macos")]
async fn browser_cookies(webview: &Webview, current: &Url, _: &WebTagProvider) -> Vec<Cookie> {
    use std::{ffi::c_void, slice};
    use tokio::sync::oneshot::{self, Sender};

    #[derive(Deserialize)]
    struct ScopedCookie {
        domain: String,
        #[serde(flatten)]
        cookie: Cookie,
    }

    unsafe extern "C" {
        fn anser_read_webview_cookies(
            view: *mut c_void,
            context: *mut c_void,
            callback: extern "C" fn(*mut c_void, *const u8, usize),
        );
    }
    extern "C" fn receive(context: *mut c_void, bytes: *const u8, length: usize) {
        // The WebKit completion handler calls this once. NSData owns the bytes
        // until the callback returns.
        let sender = unsafe { Box::from_raw(context.cast::<Sender<Vec<ScopedCookie>>>()) };
        let cookies = if bytes.is_null() {
            Vec::new()
        } else {
            serde_json::from_slice(unsafe { slice::from_raw_parts(bytes, length) })
                .unwrap_or_default()
        };
        let _ = sender.send(cookies);
    }

    let (sender, receiver) = oneshot::channel::<Vec<ScopedCookie>>();
    // Wry's macOS URL filter matches only the exact domain. Read from this
    // isolated WebView and retain the leading dot before Rust's Cookie strips it.
    if webview
        .with_webview(move |view| {
            let context = Box::into_raw(Box::new(sender)).cast();
            unsafe { anser_read_webview_cookies(view.inner(), context, receive) };
        })
        .is_err()
    {
        return Vec::new();
    }
    let host = current.host_str().unwrap_or_default();
    receiver
        .await
        .unwrap_or_default()
        .into_iter()
        .filter(|cookie| cookie_domain_matches(&cookie.domain, host))
        .map(|cookie| cookie.cookie)
        .collect()
}

#[cfg(not(target_os = "macos"))]
async fn browser_cookies(
    webview: &Webview,
    current: &Url,
    configuration: &WebTagProvider,
) -> Vec<Cookie> {
    let mut cookies = Vec::new();
    let mut url = current.clone();
    url.set_query(None);
    url.set_fragment(None);
    for rule in &configuration.requests {
        url.set_path(&rule.path);
        for cookie in webview.cookies_for_url(url.clone()).unwrap_or_default() {
            if !cookies.iter().any(|saved: &Cookie| {
                saved.name == cookie.name() && saved.path == cookie.path().unwrap_or("/")
            }) {
                cookies.push(Cookie {
                    name: cookie.name().to_owned(),
                    value: cookie.value().to_owned(),
                    path: cookie.path().unwrap_or("/").to_owned(),
                });
            }
        }
    }
    cookies
}

async fn capture(
    window: &Window,
    webview: &Webview,
    login: &Url,
    configuration: &WebTagProvider,
    current_installation: impl Fn() -> bool,
    canceled: &AtomicBool,
) -> Result<Session> {
    let finish_by = Instant::now() + LOGIN_TIMEOUT;
    while Instant::now() < finish_by {
        if canceled.load(Ordering::SeqCst)
            || !current_installation()
            || window.app_handle().get_window(window.label()).is_none()
        {
            return Err("plugin.loginCanceled".into());
        }
        if let Ok(url) = webview.url() {
            if configuration.allows_url(&url) {
                // Only return a path prefix that was supplied by the manifest.
                let session_path = configuration
                    .requests
                    .iter()
                    .filter_map(|rule| rule.path.split('/').nth(1))
                    .find(|part| {
                        url.path()
                            .strip_prefix('/')
                            .and_then(|path| path.strip_prefix(part))
                            .is_some_and(|rest| rest.starts_with('/'))
                    })
                    .map(|prefix| format!("/{prefix}/"));
                let is_mailbox = session_path.is_some() || url.host_str() == login.host_str();
                if is_mailbox {
                    let token = url
                        .query_pairs()
                        .find(|(key, value)| {
                            key == configuration.session_query_key.as_str()
                                && !value.is_empty()
                                && value.len() <= 8192
                                && !value.chars().any(char::is_control)
                        })
                        .map(|(_, value)| value.into_owned());
                    let mut cookies = browser_cookies(webview, &url, configuration).await;
                    cookies.retain(|cookie| {
                        cookie.valid()
                            && configuration
                                .requests
                                .iter()
                                .any(|rule| cookie.matches(&rule.path))
                    });
                    cookies.sort_by_key(|cookie| std::cmp::Reverse(cookie.path.len()));
                    cookies.truncate(96);
                    let found_cookie = cookies.iter().any(|cookie| {
                        configuration
                            .session_cookie_names
                            .iter()
                            .any(|name| name.eq_ignore_ascii_case(&cookie.name))
                    });
                    if token.is_some() || found_cookie {
                        let mut origin = url;
                        origin.set_path("/");
                        origin.set_query(None);
                        origin.set_fragment(None);
                        return Ok(Session {
                            origin,
                            session_path: session_path.unwrap_or_else(|| "/".into()),
                            token,
                            cookies,
                        });
                    }
                }
            }
        }
        tokio::time::sleep(Duration::from_millis(750)).await;
    }
    Err("plugin.loginTimeout".into())
}

fn shell_script(account: &Account, title: &str, language: &str) -> Result<String> {
    let brand = if language == "en" { "Anser" } else { "雁信" };
    let display_name = account.name.trim();
    let display_name = if display_name.is_empty() {
        &account.email
    } else {
        display_name
    };
    let email = if display_name == account.email {
        ""
    } else {
        account.email.as_str()
    };
    let values = serde_json::json!({
        "brand": brand,
        "title": title,
        "name": display_name,
        "email": email,
        "hint": crate::interface_language::text(language, "plugin.webLoginHint"),
        "close": crate::interface_language::text(language, "plugin.webLoginClose"),
        "security": crate::interface_language::text(language, "plugin.webLoginSecurity"),
        "language": language,
    });
    let values = serde_json::to_string(&values)
        .map_err(|_| "plugin.loginWindow")?
        .replace('<', "\\u003c")
        .replace('>', "\\u003e")
        .replace('&', "\\u0026")
        .replace('\u{2028}', "\\u2028")
        .replace('\u{2029}', "\\u2029");
    Ok(r#"(() => {
  const data = {values};
  const apply = () => {
    document.documentElement.lang = data.language;
    document.title = data.title;
    const setText = (id, value) => {
      const element = document.getElementById(id);
      if (element) element.textContent = value;
    };
    setText("shell-brand", data.brand);
    setText("shell-title", data.title);
    setText("shell-name", data.name);
    setText("shell-email", data.email);
    setText("shell-hint", data.hint);
    setText("shell-security", data.security);
    const email = document.getElementById("shell-email");
    if (email) email.hidden = !data.email;
    const close = document.getElementById("shell-close");
    if (close) {
      close.setAttribute("aria-label", data.close);
      close.title = data.close;
    }
  };
  if (document.readyState === "loading") {
    document.addEventListener("DOMContentLoaded", apply, { once: true });
  } else {
    apply();
  }
})();"#
        .replace("{values}", &values))
}

pub(super) async fn connect(
    app: &AppHandle,
    _plugin: &str,
    account: &Account,
    configuration: &WebTagProvider,
    title: &str,
    language: &str,
    current_installation: impl Fn() -> bool,
) -> Result<Session> {
    let profile = account_type(account, configuration)?;
    let url = login_url(account, configuration, profile)?;
    let presentation = profile.login_presentation.as_ref();
    #[cfg(debug_assertions)]
    let preview = preview_presentation(_plugin, account, &url);
    #[cfg(debug_assertions)]
    let presentation = preview.as_ref().or(presentation);
    let script = presentation
        .map(|presentation| presentation_script(presentation, language))
        .transpose()?
        .unwrap_or_default();
    let shell = shell_script(account, title, language)?;
    let nonce = uuid::Uuid::new_v4();
    let window_label = format!("plugin-login-{nonce}");
    let shell_label = format!("plugin-login-shell-{nonce}");
    let provider_label = format!("plugin-login-provider-{nonce}");
    let allowed = configuration.clone();
    let canceled = Arc::new(AtomicBool::new(false));
    let cancel_signal = canceled.clone();
    let window = tauri::WindowBuilder::new(app, window_label)
        .title(title)
        .inner_size(LOGIN_WIDTH, LOGIN_HEIGHT)
        .min_inner_size(420.0, 640.0)
        .visible(false)
        .build()
        .map_err(|_| "plugin.loginWindow")?;
    let shell_height = SHELL_HEIGHT;
    let _shell_webview = window
        .add_child(
            tauri::webview::WebviewBuilder::new(
                shell_label,
                WebviewUrl::App("plugin-login-shell.html".into()),
            )
            .auto_resize()
            .initialization_script(shell)
            .on_navigation(move |url| {
                if url.as_str() == SHELL_CANCEL {
                    cancel_signal.store(true, Ordering::SeqCst);
                    return false;
                }
                url.path() == "/plugin-login-shell.html"
            })
            .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny),
            LogicalPosition::new(0.0, 0.0),
            LogicalSize::new(LOGIN_WIDTH, shell_height),
        )
        .map_err(|_| "plugin.loginWindow")?;
    let webview = window
        .add_child(
            tauri::webview::WebviewBuilder::new(provider_label, WebviewUrl::External(url.clone()))
                .auto_resize()
                .incognito(true)
                .initialization_script(script)
                .on_navigation(move |url| allowed.allows_url(url))
                .on_new_window(|_, _| tauri::webview::NewWindowResponse::Deny),
            LogicalPosition::new(0.0, shell_height),
            LogicalSize::new(LOGIN_WIDTH, LOGIN_HEIGHT - shell_height),
        )
        .map_err(|_| "plugin.loginWindow")?;
    window.show().map_err(|_| "plugin.loginWindow")?;
    let result = capture(
        &window,
        &webview,
        &url,
        configuration,
        current_installation,
        &canceled,
    )
    .await;
    let _ = window.close();
    result
}

pub(super) fn client() -> Result<Client> {
    let mut builder = Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(8))
        .timeout(REQUEST_TIMEOUT)
        .user_agent(concat!("Mozilla/5.0 Anser/", env!("CARGO_PKG_VERSION")));
    let (proxy, password) = crate::proxy::current().map_err(|_| NETWORK)?;
    if let Some(proxy) = proxy {
        builder = builder.proxy(crate::proxy::http_proxy(&proxy, &password).map_err(|_| NETWORK)?);
    }
    builder.build().map_err(|_| NETWORK.into())
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    path: String,
    method: String,
    query: BTreeMap<String, String>,
    json: Option<Value>,
}

pub(super) fn send(
    client: &Client,
    configuration: &WebTagProvider,
    session: &Session,
    command: Value,
    remaining: Duration,
) -> Result<Value> {
    let request: Request = serde_json::from_value(command).map_err(|_| UNAVAILABLE)?;
    if !configuration.allows_request(&request.method, &request.path, &request.query)
        || request.query.len() > 32
        || request.method == "GET" && request.json.is_some()
    {
        return Err(UNAVAILABLE.into());
    }
    let mut url = session.origin.clone();
    url.set_path(&request.path);
    url.query_pairs_mut().extend_pairs(&request.query);
    if let Some(token) = &session.token {
        url.query_pairs_mut()
            .append_pair(&configuration.session_query_key, token);
    }
    let cookies = session
        .cookies
        .iter()
        .filter(|cookie| cookie.matches(url.path()))
        .map(|cookie| format!("{}={}", cookie.name, cookie.value))
        .collect::<Vec<_>>()
        .join("; ");
    let referer = session.origin.as_str().to_owned();
    let method = if request.method == "GET" {
        reqwest::Method::GET
    } else {
        reqwest::Method::POST
    };
    let mut builder = client
        .request(method, url)
        .timeout(REQUEST_TIMEOUT.min(remaining))
        .header(header::REFERER, referer);
    if !cookies.is_empty() {
        builder = builder.header(header::COOKIE, cookies);
    }
    if let Some(body) = request.json {
        builder = builder.json(&body);
    }
    let response = builder.send().map_err(|_| NETWORK)?;
    if response.status().is_redirection() || response.status() == reqwest::StatusCode::UNAUTHORIZED
    {
        return Err(SESSION_REQUIRED.into());
    }
    let status = response.status().as_u16();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let mut bytes = Vec::new();
    response
        .take(MAX_BODY + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| NETWORK)?;
    if bytes.len() as u64 > MAX_BODY {
        return Err(NETWORK.into());
    }
    Ok(
        json!({"status": status, "contentType": content_type, "body": String::from_utf8_lossy(&bytes)}),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plugins::manifest::LoginQrPresentation;

    #[test]
    fn macos_cookie_domain_preserves_scope_for_webmail_subdomains() {
        let host = "mail.enterprise.example.test";
        assert!(cookie_domain_matches(".enterprise.example.test", host));
        assert!(cookie_domain_matches(".example.test", host));
        assert!(cookie_domain_matches("MAIL.ENTERPRISE.EXAMPLE.TEST", host));
        assert!(!cookie_domain_matches("enterprise.example.test", host));
        assert!(!cookie_domain_matches(
            ".mail2.enterprise.example.test",
            host
        ));
        assert!(!cookie_domain_matches(".prise.example.test", host));
        assert!(!cookie_domain_matches(".", host));
    }

    #[test]
    fn login_shell_script_escapes_account_text_and_uses_the_shared_cancel_action() {
        let mut account = crate::tests::account();
        account.name = "<script>alert(1)</script>".into();
        account.email = "fixture@example.test".into();
        let script = shell_script(&account, "连接网页邮箱", "zh-CN").unwrap();

        assert!(script.contains("\\u003cscript\\u003ealert(1)\\u003c/script\\u003e"));
        assert!(!script.contains("<script>alert(1)</script>"));
        assert!(script.contains("fixture@example.test"));
        assert!(script.contains("连接网页邮箱"));
        let presentation = presentation_script(
            &LoginPresentation {
                reset: vec![".main".into()],
                hide: vec![".header".into()],
                layout: vec![".main-inner".into()],
                card: "#loginBlock".into(),
                hide_when_qr_open: vec![".scan-entry".into()],
                card_content: Some(".loginForm".into()),
                card_min_height: Some(376),
                qr: Some(LoginQrPresentation {
                    trigger: "#lbApp".into(),
                    panel: "#appLoginTab".into(),
                    close: Some("#closeEntryBtn".into()),
                    overlay: false,
                }),
            },
            "zh-CN",
        )
        .unwrap();
        assert!(presentation.contains("#appLoginTab"));
        assert!(presentation.contains("#lbApp"));
        assert!(presentation.contains("cardMinHeight"));
        assert!(presentation.contains("selectors = []"));
        assert!(presentation.contains("trigger.click()"));
        assert!(presentation.contains("anser-login-presentation-close"));
        assert!(presentation.contains("返回账号密码登录"));
        assert!(!presentation.contains("input.value"));
        assert!(!presentation.contains(".password"));
        let shell = include_str!("../../../public/plugin-login-shell.html");
        assert!(shell.contains(SHELL_CANCEL));
        assert!(shell.contains(r#"id="shell-title""#));
        assert!(shell.contains(r#"id="shell-close""#));
    }
}
