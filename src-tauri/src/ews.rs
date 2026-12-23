//! EWS SOAP 客户端：Exchange Web Services 请求构造、响应解析与可注入传输。
//! NTLM 握手复用 crate::ntlm；生产传输为 reqwest blocking（不跟随重定向）。

use base64::Engine;
use quick_xml::events::Event;
use quick_xml::Reader;

pub struct EwsClient {
    pub url: String,
    pub user: String,
    pub password: String,
    pub proxy: Option<crate::models::ProxyConfig>,
}

/// 可注入传输：(url, soap_body, authorization) → (状态码, 响应头, 响应体)。
pub type Transport =
    dyn Fn(&str, &str, Option<&str>) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String>;

/// NTLM 握手 + SOAP POST：握手两腿发送同一 soap 正文；首腿即 200 时不重发。
/// 最终腿按状态码映射：200 → 响应体；401 → 认证失败文案；
/// 其余（如 500 SOAP Fault）→ fault() 提取 ResponseCode/MessageText，Err 携带 i18n key + ResponseCode。
pub fn call_with(
    t: &Transport,
    url: &str,
    user: &str,
    password: &str,
    soap: &str,
) -> Result<Vec<u8>, String> {
    let (status, body) = crate::ntlm::authenticate(
        |auth| {
            let (s, hs, b) = t(url, soap, auth.as_deref())?;
            let wa = hs
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case("www-authenticate"))
                .map(|(_, v)| v.clone());
            Ok((s, wa, b))
        },
        user,
        password,
    )?;
    match status {
        200 => Ok(body),
        401 => Err("EWS 认证失败：用户名或密码错误，或账户不允许 NTLM".into()),
        s => match fault(&body) {
            Some((code, msg)) => Err(format!("{}: {code} {msg}", map_fault(&code))),
            None => Err(format!("EWS 响应异常（HTTP {s}）")),
        },
    }
}

fn esc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

const NS_M: &str = "http://schemas.microsoft.com/exchange/services/2006/messages";

fn envelope(header_extra: &str, body: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
<s:Envelope xmlns:s=\"http://schemas.xmlsoap.org/soap/envelope/\" \
xmlns:t=\"http://schemas.microsoft.com/exchange/services/2006/types\">\
<s:Header><t:RequestServerVersion Version=\"Exchange2010\"/>{header_extra}</s:Header>\
<s:Body>{body}</s:Body></s:Envelope>"
    )
}

pub fn find_folder_soap() -> String {
    envelope(
        "",
        &format!(
            "<m:FindFolder xmlns:m=\"{NS_M}\" Traversal=\"Deep\">\
<m:FolderShape><t:BaseShape>AllProperties</t:BaseShape></m:FolderShape>\
<m:ParentFolderIds><t:DistinguishedFolderId Id=\"msgfolderroot\"/></m:ParentFolderIds>\
</m:FindFolder>"
        ),
    )
}

pub fn sync_folder_soap(folder_id: &str, state: Option<&str>) -> String {
    let state_element = state
        .map(|s| format!("<m:SyncState>{}</m:SyncState>", esc(s)))
        .unwrap_or_default();
    envelope(
        "",
        &format!(
            "<m:SyncFolderItems xmlns:m=\"{NS_M}\">\
<m:ItemShape><t:BaseShape>IdOnly</t:BaseShape></m:ItemShape>\
<m:SyncFolderId><t:FolderId Id=\"{}\"/></m:SyncFolderId>{state_element}\
<m:MaxChangesReturned>512</m:MaxChangesReturned></m:SyncFolderItems>",
            esc(folder_id)
        ),
    )
}

pub fn get_item_soap(item_id: &str) -> String {
    envelope(
        "",
        &format!(
            "<m:GetItem xmlns:m=\"{NS_M}\">\
<m:ItemShape><t:BaseShape>IdOnly</t:BaseShape>\
<t:AdditionalProperties><t:FieldURI FieldURI=\"item:MimeContent\"/>\
<t:FieldURI FieldURI=\"message:IsRead\"/></t:AdditionalProperties></m:ItemShape>\
<m:ItemIds><t:ItemId Id=\"{}\"/></m:ItemIds></m:GetItem>",
            esc(item_id)
        ),
    )
}

pub fn create_item_soap(mime_b64: &str) -> String {
    envelope(
        "",
        &format!(
            "<m:CreateItem xmlns:m=\"{NS_M}\" MessageDisposition=\"SendAndSaveCopy\">\
<m:Items><t:Message><t:MimeContent>{mime_b64}</t:MimeContent></t:Message></m:Items>\
</m:CreateItem>"
        ),
    )
}

pub fn update_item_read_soap(item_id: &str, change_key: &str, read: bool) -> String {
    envelope(
        "",
        &format!(
            "<m:UpdateItem xmlns:m=\"{NS_M}\" ConflictResolution=\"AlwaysOverwrite\" MessageDisposition=\"SaveOnly\">\
<m:ItemChanges><t:ItemChange><t:ItemId Id=\"{}\" ChangeKey=\"{}\"/>\
<t:Updates><t:SetItemField><t:FieldURI FieldURI=\"message:IsRead\"/>\
<t:Message><t:IsRead>{read}</t:IsRead></t:Message></t:SetItemField></t:Updates>\
</t:ItemChange></m:ItemChanges></m:UpdateItem>",
            esc(item_id),
            esc(change_key)
        ),
    )
}

#[derive(Clone)]
pub struct FolderRow {
    pub id: String,
    pub display: String,
    pub class: String,
    pub parent: String,
}

pub struct SyncChange {
    pub kind: String,
    pub item_id: String,
    pub change_key: String,
    pub is_read: Option<bool>,
}

pub struct SyncPage {
    pub changes: Vec<SyncChange>,
    pub state: String,
    pub more: bool,
}

/// 扫描事件：Open 携带属性（local-name → 反转义值），Text 为已解码文本，Close 为元素收尾。
enum Ev {
    Open(Vec<(String, String)>),
    Text(String),
    Close,
}

fn local_name(name: quick_xml::name::LocalName<'_>) -> String {
    name.into_inner().to_owned()
}

fn attrs(e: &quick_xml::events::BytesStart<'_>) -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for a in e.attributes() {
        let a = a.map_err(|e| format!("EWS XML 属性解析失败：{e}"))?;
        let v = a
            .normalized_value(quick_xml::XmlVersion::Implicit1_0)
            .map_err(|e| format!("EWS XML 属性反转义失败：{e}"))?;
        out.push((local_name(a.key.local_name()), v.into_owned()));
    }
    Ok(out)
}

fn resolve_ref(e: &quick_xml::events::BytesRef<'_>) -> Result<String, String> {
    if let Some(c) = e
        .resolve_char_ref()
        .map_err(|err| format!("EWS XML 字符引用无效：{err}"))?
    {
        return Ok(c.to_string());
    }
    match e.as_ref() {
        "amp" => Ok("&".into()),
        "lt" => Ok("<".into()),
        "gt" => Ok(">".into()),
        "quot" => Ok("\"".into()),
        "apos" => Ok("'".into()),
        other => Err(format!("EWS XML 含未定义实体：{other}")),
    }
}

/// 维护元素栈（全部按 local-name，任意命名空间前缀均可），逐事件回调。
fn scan(xml: &[u8], mut visit: impl FnMut(&[String], Ev)) -> Result<(), String> {
    let mut reader = Reader::from_reader(xml);
    reader.config_mut().expand_empty_elements = true; // Empty 统一为 Start+End
    let mut stack: Vec<String> = Vec::new();
    loop {
        let ev = reader
            .read_event()
            .map_err(|e| format!("EWS XML 解析失败：{e}"))?;
        match ev {
            Event::Start(e) => {
                stack.push(local_name(e.local_name()));
                visit(&stack, Ev::Open(attrs(&e)?));
            }
            Event::End(_) => {
                visit(&stack, Ev::Close);
                stack.pop();
            }
            Event::Text(e) => visit(&stack, Ev::Text(e.as_ref().to_owned())),
            Event::CData(e) => visit(&stack, Ev::Text(e.as_ref().to_owned())),
            Event::GeneralRef(e) => visit(&stack, Ev::Text(resolve_ref(&e)?)),
            Event::Eof => {
                // 元素栈未清空即到达输入末尾＝响应被截断。截断的同步页可能
                // 已含 SyncState、截断的发信响应可能已含 Success 属性，
                // 绝不静默当作完整响应，交由调用方按失败/结果不明处理。
                if !stack.is_empty() {
                    return Err("EWS XML 响应不完整（截断）".into());
                }
                break;
            }
            _ => {}
        }
    }
    Ok(())
}

fn attr(attrs: &[(String, String)], key: &str) -> String {
    attrs
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.clone())
        .unwrap_or_default()
}

fn last(path: &[String]) -> &str {
    path.last().map(String::as_str).unwrap_or("")
}

pub fn parse_folders(xml: &[u8]) -> Result<Vec<FolderRow>, String> {
    let mut rows: Vec<FolderRow> = Vec::new();
    let mut cur: Option<FolderRow> = None;
    scan(xml, |path, ev| {
        let name = last(path);
        match ev {
            Ev::Open(a) => match name {
                "Folder" => {
                    cur = Some(FolderRow {
                        id: String::new(),
                        display: String::new(),
                        class: String::new(),
                        parent: String::new(),
                    })
                }
                "FolderId" => {
                    if let Some(r) = cur.as_mut() {
                        r.id = attr(&a, "Id");
                    }
                }
                "ParentFolderId" => {
                    if let Some(r) = cur.as_mut() {
                        r.parent = attr(&a, "Id");
                    }
                }
                _ => {}
            },
            Ev::Text(t) => {
                if let Some(r) = cur.as_mut() {
                    match name {
                        "DisplayName" => r.display.push_str(&t),
                        "FolderClass" => r.class.push_str(&t),
                        _ => {}
                    }
                }
            }
            Ev::Close => {
                if name == "Folder" {
                    if let Some(r) = cur.take() {
                        rows.push(r);
                    }
                }
            }
        }
    })?;
    Ok(rows)
}

fn xml_bool(value: &str) -> Option<bool> {
    match value.trim() {
        "true" | "1" => Some(true),
        "false" | "0" => Some(false),
        _ => None,
    }
}

pub fn parse_sync(xml: &[u8]) -> Result<SyncPage, String> {
    let mut page = SyncPage {
        changes: Vec::new(),
        state: String::new(),
        more: false,
    };
    let mut cur: Option<SyncChange> = None;
    let mut includes_last = String::new();
    let mut more_available = String::new();
    scan(xml, |path, ev| {
        let name = last(path);
        match ev {
            Ev::Open(a) => match name {
                "Create" | "Update" | "Delete" | "ReadFlagChange" => {
                    cur = Some(SyncChange {
                        kind: name.to_ascii_lowercase(),
                        item_id: String::new(),
                        change_key: String::new(),
                        is_read: None,
                    })
                }
                "ItemId" => {
                    if let Some(c) = cur.as_mut() {
                        c.item_id = attr(&a, "Id");
                        c.change_key = attr(&a, "ChangeKey");
                    }
                }
                _ => {}
            },
            Ev::Text(t) => match name {
                "SyncState" => page.state.push_str(&t),
                "IncludesLastItemInRange" => includes_last.push_str(&t),
                "MoreChangesAvailable" => more_available.push_str(&t),
                "IsRead" => {
                    if let Some(change) = cur.as_mut().filter(|c| c.kind == "readflagchange") {
                        change.is_read = xml_bool(&t);
                    }
                }
                _ => {}
            },
            Ev::Close => {
                if matches!(name, "Create" | "Update" | "Delete" | "ReadFlagChange") {
                    if let Some(c) = cur.take() {
                        page.changes.push(c);
                    }
                }
            }
        }
    })?;
    // SyncFolderItems 的标准字段表示“已到末页”，旧响应的 more 字段语义相反。
    page.more = if !includes_last.is_empty() {
        !xml_bool(&includes_last).ok_or("EWS IncludesLastItemInRange 无效")?
    } else if !more_available.is_empty() {
        xml_bool(&more_available).ok_or("EWS MoreChangesAvailable 无效")?
    } else {
        false
    };
    if page
        .changes
        .iter()
        .any(|c| c.item_id.is_empty() || (c.kind == "readflagchange" && c.is_read.is_none()))
    {
        return Err("EWS 同步变更缺少有效的 ItemId 或 IsRead".into());
    }
    Ok(page)
}

/// GetItem 响应：ItemId/ChangeKey、MIME 原件字节与服务器已读状态。
/// IsRead 缺失（旧响应或未请求该属性）时为 None，调用方不得猜测。
pub fn parse_item(xml: &[u8]) -> Result<(String, String, Vec<u8>, Option<bool>), String> {
    let mut id = String::new();
    let mut change_key = String::new();
    let mut mime = String::new();
    let mut is_read: Option<bool> = None;
    scan(xml, |path, ev| match ev {
        Ev::Open(a) if last(path) == "ItemId" && id.is_empty() => {
            id = attr(&a, "Id");
            change_key = attr(&a, "ChangeKey");
        }
        Ev::Text(t) if last(path) == "MimeContent" => mime.push_str(&t),
        Ev::Text(t) if last(path) == "IsRead" && is_read.is_none() => {
            is_read = xml_bool(&t);
        }
        _ => {}
    })?;
    if id.is_empty() {
        return Err("EWS GetItem 响应缺少 ItemId".into());
    }
    if mime.is_empty() {
        return Err("EWS GetItem 响应缺少 MimeContent".into());
    }
    let raw = base64::engine::general_purpose::STANDARD
        .decode(mime.trim())
        .map_err(|e| format!("EWS MimeContent 解码失败：{e}"))?;
    Ok((id, change_key, raw, is_read))
}

/// UpdateItem 成功响应：取回服务端返回的 ItemId/ChangeKey（调用方已先查 fault）。
/// 回写成功后必须用新 ChangeKey 覆盖本地记录，否则下一次回写必然冲突。
pub fn parse_update(xml: &[u8]) -> Result<(String, String), String> {
    let mut id = String::new();
    let mut change_key = String::new();
    scan(xml, |path, ev| {
        if let Ev::Open(a) = ev {
            if last(path) == "ItemId" && id.is_empty() {
                id = attr(&a, "Id");
                change_key = attr(&a, "ChangeKey");
            }
        }
    })?;
    if id.is_empty() || change_key.is_empty() {
        return Err("EWS UpdateItem 响应缺少 ItemId/ChangeKey".into());
    }
    Ok((id, change_key))
}

/// 提取首个 ResponseCode/MessageText（按 local-name，兼容任意前缀）。
/// Some 即存在故障；成功响应的 ResponseCode=NoError 与缺失均返回 None。
/// 截断审计：本函数只做尽力提取，忽略 scan 的截断 Err 是安全的——
/// 非 200 路径调用方本就落错误；200 路径随后必经 parse_*（截断会传播 Err）
/// 或 create_item_succeeded（截断判无凭据），不会把截断响应当成功。
pub fn fault(xml: &[u8]) -> Option<(String, String)> {
    let mut code = String::new();
    let mut msg = String::new();
    let _ = scan(xml, |path, ev| {
        if let Ev::Text(t) = ev {
            match last(path) {
                "ResponseCode" if code.is_empty() => code.push_str(&t),
                "MessageText" if msg.is_empty() => msg.push_str(&t),
                _ => {}
            }
        }
    });
    if code.is_empty() || code == "NoError" {
        None
    } else {
        Some((code, msg))
    }
}

/// CreateItem 成功的正面凭据：CreateItemResponseMessage 携带 ResponseClass="Success"，
/// 或其子树内出现 ResponseCode=NoError，且响应完整（未被截断）。
/// 200 的登录页 / 代理 HTML 两者皆无 → false；Success 属性刚出现即截断的
/// 响应同样不算凭据。调用方必须按「结果不明」处理（POST 可能已送达），
/// 绝不据此标记已发送。
pub fn create_item_succeeded(xml: &[u8]) -> bool {
    let mut ok = false;
    let complete = scan(xml, |path, ev| match ev {
        Ev::Open(a)
            if last(path) == "CreateItemResponseMessage"
                && attr(&a, "ResponseClass") == "Success" =>
        {
            ok = true;
        }
        Ev::Text(t)
            if last(path) == "ResponseCode"
                && t.trim() == "NoError"
                && path.iter().any(|p| p == "CreateItemResponseMessage") =>
        {
            ok = true;
        }
        _ => {}
    });
    ok && complete.is_ok()
}

/// Outlook 风格 Autodiscover 请求（POX，非 SOAP 信封）：服务器按邮箱域名定位设置。
pub fn autodiscover_request_soap(email: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\
<Autodiscover xmlns=\"http://schemas.microsoft.com/exchange/autodiscover/outlook/requestschema/2006\">\
<Request><EMailAddress>{}</EMailAddress>\
<AcceptableResponseSchema>http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a</AcceptableResponseSchema>\
</Request></Autodiscover>",
        esc(email)
    )
}

/// Autodiscover 解析结果：EwsUrl（首选 Type=EXCH/EWS 的 Protocol）与
/// RedirectUrl（Action=redirectUrl 的一跳跟随地址），二者至少其一存在。
#[derive(Debug)]
pub struct AutodiscoverResult {
    pub ews_url: Option<String>,
    pub redirect_url: Option<String>,
}

pub fn parse_autodiscover(xml: &[u8]) -> Result<AutodiscoverResult, String> {
    let mut protocols: Vec<(String, Vec<String>)> = Vec::new();
    let mut cur: Option<(String, Vec<String>)> = None;
    let mut redirect: Option<String> = None;
    let mut error_code = String::new();
    let mut error_message = String::new();
    scan(xml, |path, ev| {
        let name = last(path);
        match ev {
            Ev::Open(a) => match name {
                "Protocol" => cur = Some((String::new(), Vec::new())),
                "EwsUrl" => {
                    if let Some((_, urls)) = cur.as_mut() {
                        urls.push(String::new());
                    }
                }
                "RedirectUrl" if redirect.is_none() => redirect = Some(String::new()),
                "Error" => {
                    let code = attr(&a, "ErrorCode");
                    if error_code.is_empty() && !code.is_empty() {
                        error_code = code;
                    }
                    let msg = attr(&a, "Message");
                    if error_message.is_empty() && !msg.is_empty() {
                        error_message = msg;
                    }
                }
                _ => {}
            },
            Ev::Text(t) => match name {
                "Type" => {
                    if let Some((ty, _)) = cur.as_mut() {
                        ty.push_str(&t);
                    }
                }
                "EwsUrl" => {
                    if let Some(Some(url)) = cur.as_mut().map(|(_, urls)| urls.last_mut()) {
                        url.push_str(&t);
                    }
                }
                "RedirectUrl" => {
                    if let Some(r) = redirect.as_mut() {
                        r.push_str(&t);
                    }
                }
                "ErrorCode" if error_code.is_empty() => error_code.push_str(&t),
                "ErrorMessage" | "Message" if error_message.is_empty() => {
                    error_message.push_str(&t)
                }
                _ => {}
            },
            Ev::Close => {
                if name == "Protocol" {
                    if let Some(p) = cur.take() {
                        protocols.push(p);
                    }
                }
            }
        }
    })?;
    if !error_code.is_empty() || !error_message.is_empty() {
        return Err(format!(
            "EWS 自动发现被服务器拒绝：{error_message}（ErrorCode {error_code}）"
        ));
    }
    // 首选 Type=EXCH/EWS 的 Protocol；否则按出现顺序取首个非空 EwsUrl。
    let candidate = protocols
        .iter()
        .find(|(ty, _)| matches!(ty.trim(), "EXCH" | "EWS"))
        .into_iter()
        .chain(protocols.iter())
        .flat_map(|(_, urls)| urls.iter())
        .map(|u| u.trim())
        .find(|u| !u.is_empty());
    let ews_url = match candidate {
        Some(url) => {
            if !url.starts_with("https://")
                || url.chars().any(|c| c.is_whitespace() || c.is_control())
            {
                return Err(format!("EWS 自动发现返回的地址不是有效的 https URL：{url}"));
            }
            Some(url.to_string())
        }
        None => None,
    };
    let redirect_url = redirect
        .map(|r| r.trim().to_string())
        .filter(|r| !r.is_empty());
    if ews_url.is_none() && redirect_url.is_none() {
        return Err("EWS 自动发现响应未包含 EwsUrl 或重定向地址".into());
    }
    Ok(AutodiscoverResult {
        ews_url,
        redirect_url,
    })
}

pub fn map_fault(code: &str) -> &'static str {
    match code {
        "ErrorAccessDenied" | "ErrorInvalidUserOrPassword" => "account.editor.ewsAuthFailed",
        "ErrorInvalidUrl" | "ErrorServerNotFound" | "ErrorNonExistentMailbox" => {
            "account.editor.ewsUrlInvalid"
        }
        _ => "account.editor.ewsFault",
    }
}

/// 生产传输：POST SOAP；3xx 不跟随，返回 ewsUrlInvalid 文案 key 由调用方映射。
/// client 按值移入闭包以满足 Transport 隐含的 'static（reqwest Client 内部引用计数，clone 开销极小）。
pub fn http_transport(
    client: reqwest::blocking::Client,
) -> impl Fn(&str, &str, Option<&str>) -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
    move |url, soap, auth| {
        let mut req = client
            .post(url)
            .header("Content-Type", "text/xml; charset=utf-8")
            .body(soap.to_owned());
        if let Some(a) = auth {
            req = req.header("Authorization", a);
        }
        let resp = req.send().map_err(|e| format!("EWS 请求失败：{e}"))?;
        let status = resp.status().as_u16();
        if (300..400).contains(&status) {
            return Err("account.editor.ewsUrlInvalid".into());
        }
        let headers = resp
            .headers()
            .iter()
            .map(|(k, v)| {
                (
                    k.as_str().to_owned(),
                    v.to_str().unwrap_or_default().to_owned(),
                )
            })
            .collect();
        let body = resp
            .bytes()
            .map_err(|e| format!("EWS 响应读取失败：{e}"))?
            .to_vec();
        Ok((status, headers, body))
    }
}

/// 生产客户端：不跟随重定向、60 秒超时；代理复用全局 http_proxy（密码由调用方传入已解密值）。
pub fn http_client(
    proxy: Option<&crate::models::ProxyConfig>,
    proxy_password: &str,
) -> Result<reqwest::blocking::Client, String> {
    let mut builder = reqwest::blocking::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(std::time::Duration::from_secs(60));
    if let Some(config) = proxy {
        builder = builder.proxy(crate::proxy::http_proxy(config, proxy_password)?);
    }
    builder
        .build()
        .map_err(|e| format!("EWS HTTP 客户端初始化失败：{e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    const FOLDERS: &[u8] = include_bytes!("../tests/fixtures/ews_folders.xml");
    const SYNC: &[u8] = include_bytes!("../tests/fixtures/ews_sync.xml");
    const ITEM: &[u8] = include_bytes!("../tests/fixtures/ews_item.xml");
    const FAULT: &[u8] = include_bytes!("../tests/fixtures/ews_fault.xml");
    #[test]
    fn parse_folders_rows() {
        let rows = parse_folders(FOLDERS).unwrap();
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].display, "收件箱");
    }
    #[test]
    fn parse_sync_page() {
        let p = parse_sync(SYNC).unwrap();
        assert_eq!(p.changes.len(), 2);
        assert_eq!(p.changes[0].kind, "create");
        assert!(p.more);
        assert!(!p.state.is_empty());
    }
    #[test]
    fn parse_item_mime() {
        let (id, ck, raw, is_read) = parse_item(ITEM).unwrap();
        assert!(!id.is_empty());
        assert!(!ck.is_empty());
        assert!(raw.starts_with(b"From:"));
        assert_eq!(is_read, Some(true));
    }
    #[test]
    fn parse_item_is_read_variants() {
        let with_read = |body: &str| {
            let xml = format!(
                r#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><m:GetItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages" xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types"><m:ResponseMessages><m:GetItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:Items><t:Message><t:ItemId Id="I1" ChangeKey="CK1"/><t:MimeContent>RnJvbTogYUBiDQoNCmJvZHk=</t:MimeContent>{body}</t:Message></m:Items></m:GetItemResponseMessage></m:ResponseMessages></m:GetItemResponse></s:Body></s:Envelope>"#
            );
            parse_item(xml.as_bytes()).unwrap().3
        };
        assert_eq!(with_read("<t:IsRead>true</t:IsRead>"), Some(true));
        assert_eq!(with_read("<t:IsRead>1</t:IsRead>"), Some(true));
        assert_eq!(with_read("<t:IsRead>false</t:IsRead>"), Some(false));
        assert_eq!(with_read("<t:IsRead>0</t:IsRead>"), Some(false));
        assert_eq!(with_read(""), None);
    }
    #[test]
    fn fault_mapping() {
        let (code, _) = fault(FAULT).unwrap();
        assert_eq!(code, "ErrorAccessDenied");
        assert_eq!(map_fault(&code), "account.editor.ewsAuthFailed");
        assert_eq!(map_fault("ErrorInvalidUrl"), "account.editor.ewsUrlInvalid");
        assert_eq!(map_fault("ErrorWhatever"), "account.editor.ewsFault");
    }
    #[test]
    fn fault_none_on_success() {
        let ok = br#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
    <m:FindFolderResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages"
                          xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types">
      <m:ResponseMessages>
        <m:FindFolderResponseMessage ResponseClass="Success">
          <m:ResponseCode>NoError</m:ResponseCode>
        </m:FindFolderResponseMessage>
      </m:ResponseMessages>
    </m:FindFolderResponse>
  </s:Body>
</s:Envelope>"#;
        assert!(fault(ok).is_none());
    }
    #[test]
    fn create_item_success_requires_positive_evidence() {
        let ok = br#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
    <m:CreateItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages"
                          xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types">
      <m:ResponseMessages>
        <m:CreateItemResponseMessage ResponseClass="Success">
          <m:ResponseCode>NoError</m:ResponseCode>
        </m:CreateItemResponseMessage>
      </m:ResponseMessages>
    </m:CreateItemResponse>
  </s:Body>
</s:Envelope>"#;
        assert!(create_item_succeeded(ok));
        // ResponseCode NoError 本身即正面凭据（即使 ResponseClass 缺失/异常写法）。
        let no_error_only = br#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
    <m:CreateItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages">
      <m:ResponseMessages>
        <m:CreateItemResponseMessage>
          <m:ResponseCode>NoError</m:ResponseCode>
        </m:CreateItemResponseMessage>
      </m:ResponseMessages>
    </m:CreateItemResponse>
  </s:Body>
</s:Envelope>"#;
        assert!(create_item_succeeded(no_error_only));
        // 200 登录页 / 代理 HTML、空响应：没有任何凭据 → 不得判成功。
        assert!(!create_item_succeeded(
            b"<html><body>Please sign in</body></html>"
        ));
        assert!(!create_item_succeeded(b""));
        // ResponseClass=Error 且无 NoError → 无成功凭据。
        let error = br#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
    <m:CreateItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages">
      <m:ResponseMessages>
        <m:CreateItemResponseMessage ResponseClass="Error">
          <m:ResponseCode>ErrorAccessDenied</m:ResponseCode>
        </m:CreateItemResponseMessage>
      </m:ResponseMessages>
    </m:CreateItemResponse>
  </s:Body>
</s:Envelope>"#;
        assert!(!create_item_succeeded(error));
        // 其他操作（FindFolder）的 NoError 不是 CreateItem 的成功凭据。
        let find_folder_ok = br#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
    <m:FindFolderResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages">
      <m:ResponseMessages>
        <m:FindFolderResponseMessage ResponseClass="Success">
          <m:ResponseCode>NoError</m:ResponseCode>
        </m:FindFolderResponseMessage>
      </m:ResponseMessages>
    </m:FindFolderResponse>
  </s:Body>
</s:Envelope>"#;
        assert!(!create_item_succeeded(find_folder_ok));
    }
    #[test]
    fn scan_rejects_truncated_responses() {
        // 同步页在 SyncState 之后被截断：游标已出现但信封未闭合，
        // 绝不能当作完整页推进 SyncState。
        let text = std::str::from_utf8(SYNC).unwrap();
        let cut = text.find("</m:SyncState>").unwrap() + "</m:SyncState>".len();
        let err = parse_sync(&SYNC[..cut]).err().unwrap();
        assert!(err.contains("截断"), "err={err}");
        // 目录 / GetItem / UpdateItem 截断同样必须报错。
        let folders_text = std::str::from_utf8(FOLDERS).unwrap();
        let cut = folders_text.find("</t:DisplayName>").unwrap() + "</t:DisplayName>".len();
        assert!(parse_folders(&FOLDERS[..cut])
            .err()
            .unwrap()
            .contains("截断"));
        let item_text = std::str::from_utf8(ITEM).unwrap();
        let cut = item_text.find("</m:ResponseCode>").unwrap() + "</m:ResponseCode>".len();
        assert!(parse_item(&ITEM[..cut]).err().unwrap().contains("截断"));
        let update = br#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><m:UpdateItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages"><m:ResponseMessages><m:UpdateItemResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode>"#;
        assert!(parse_update(update).err().unwrap().contains("截断"));
        // 完整响应不受影响（既有夹具解析测试保持通过）。
        assert!(parse_sync(SYNC).is_ok());
        assert!(parse_folders(FOLDERS).is_ok());
        assert!(parse_item(ITEM).is_ok());
    }
    #[test]
    fn create_item_success_rejects_truncated_response() {
        let full = br#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
    <m:CreateItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages">
      <m:ResponseMessages>
        <m:CreateItemResponseMessage ResponseClass="Success">
          <m:ResponseCode>NoError</m:ResponseCode>
        </m:CreateItemResponseMessage>
      </m:ResponseMessages>
    </m:CreateItemResponse>
  </s:Body>
</s:Envelope>"#;
        assert!(create_item_succeeded(full));
        // Success 属性刚出现响应即被截断：成功凭据不完整，必须按结果不明处理。
        let text = std::str::from_utf8(full).unwrap();
        let marker = r#"ResponseClass="Success">"#;
        let cut = text.find(marker).unwrap() + marker.len();
        assert!(!create_item_succeeded(&full[..cut]));
    }
    #[test]
    fn more_changes_accepts_xml_boolean_one() {
        // XML Schema boolean 允许 "true" 与 "1" 两种字面量。
        let xml = br#"<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/"><s:Body><m:SyncFolderItemsResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages"><m:ResponseMessages><m:SyncFolderItemsResponseMessage ResponseClass="Success"><m:ResponseCode>NoError</m:ResponseCode><m:SyncState>S1</m:SyncState><m:MoreChangesAvailable>1</m:MoreChangesAvailable><m:Changes/></m:SyncFolderItemsResponseMessage></m:ResponseMessages></m:SyncFolderItemsResponse></s:Body></s:Envelope>"#;
        assert!(parse_sync(xml).unwrap().more);
    }
    #[test]
    fn get_item_soap_requests_mime_and_is_read() {
        let soap = get_item_soap("ITEM-1");
        assert!(soap.contains(r#"FieldURI="item:MimeContent""#));
        assert!(soap.contains(r#"FieldURI="message:IsRead""#));
    }
    #[test]
    fn parse_update_returns_new_change_key() {
        let ok = br#"<?xml version="1.0"?>
<s:Envelope xmlns:s="http://schemas.xmlsoap.org/soap/envelope/">
  <s:Body>
    <m:UpdateItemResponse xmlns:m="http://schemas.microsoft.com/exchange/services/2006/messages"
                          xmlns:t="http://schemas.microsoft.com/exchange/services/2006/types">
      <m:ResponseMessages>
        <m:UpdateItemResponseMessage ResponseClass="Success">
          <m:ResponseCode>NoError</m:ResponseCode>
          <m:Items><t:Message><t:ItemId Id="ITEM-1" ChangeKey="CK-NEW"/></t:Message></m:Items>
        </m:UpdateItemResponseMessage>
      </m:ResponseMessages>
    </m:UpdateItemResponse>
  </s:Body>
</s:Envelope>"#;
        let (id, ck) = parse_update(ok).unwrap();
        assert_eq!(id, "ITEM-1");
        assert_eq!(ck, "CK-NEW");
        assert!(parse_update(b"<x/>").is_err());
    }
    #[test]
    fn call_with_ntlm_legs() {
        // Transport 是 dyn Fn（别名隐含 'static）：计数用 Rc<Cell> 内部可变并 move 进闭包
        let legs = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let count = legs.clone();
        let t = move |_: &str,
                      _: &str,
                      auth: Option<&str>|
              -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
            count.set(count.get() + 1);
            if count.get() == 1 {
                assert!(auth.unwrap().starts_with("NTLM "));
                Ok((
                    401,
                    vec![(
                        "WWW-Authenticate".into(),
                        format!(
                            "NTLM {}",
                            base64::engine::general_purpose::STANDARD
                                .encode(scripted_type2_bytes())
                        ),
                    )],
                    Vec::new(),
                ))
            } else {
                Ok((200, vec![], FOLDERS.to_vec()))
            }
        };
        let out = call_with(
            &t,
            "https://x/EWS/Exchange.asmx",
            "u",
            "p",
            &find_folder_soap(),
        )
        .unwrap();
        assert_eq!(out, FOLDERS);
        assert_eq!(legs.get(), 2);
    }
    #[test]
    fn http_transport_coerces_to_static_transport() {
        // 编译期证明：按值持有 client 的闭包可 coerce 到 &Transport（隐含 'static）。
        // 只构造与 coerce，不发网络请求。
        let client = http_client(None, "").unwrap();
        let t: &Transport = &http_transport(client);
        let _ = t;
    }
    #[test]
    fn call_with_final_500_fault_maps_to_i18n_key() {
        // 最终腿 500 + ErrorAccessDenied Fault：Err 须携带 i18n key 与 ResponseCode
        let legs = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let count = legs.clone();
        let t = move |_: &str,
                      _: &str,
                      _: Option<&str>|
              -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
            count.set(count.get() + 1);
            if count.get() == 1 {
                Ok(challenge_response())
            } else {
                Ok((500, vec![], FAULT.to_vec()))
            }
        };
        let err = call_with(
            &t,
            "https://x/EWS/Exchange.asmx",
            "u",
            "p",
            &find_folder_soap(),
        )
        .unwrap_err();
        assert!(err.contains("account.editor.ewsAuthFailed"), "err={err}");
        assert!(err.contains("ErrorAccessDenied"), "err={err}");
        assert_eq!(legs.get(), 2);
    }
    #[test]
    fn call_with_final_401_auth_error_two_legs() {
        // 最终腿 401：Err 为认证失败文案，且恰好两腿（无第三腿重试）
        let legs = std::rc::Rc::new(std::cell::Cell::new(0u32));
        let count = legs.clone();
        let t = move |_: &str,
                      _: &str,
                      _: Option<&str>|
              -> Result<(u16, Vec<(String, String)>, Vec<u8>), String> {
            count.set(count.get() + 1);
            assert!(count.get() <= 2, "不应发起第三腿");
            if count.get() == 1 {
                Ok(challenge_response())
            } else {
                Ok((401, vec![], Vec::new()))
            }
        };
        let err = call_with(
            &t,
            "https://x/EWS/Exchange.asmx",
            "u",
            "p",
            &find_folder_soap(),
        )
        .unwrap_err();
        assert!(err.contains("EWS 认证失败"), "err={err}");
        assert_eq!(legs.get(), 2);
    }

    const AUTODISCOVER_SETTINGS: &[u8] =
        include_bytes!("../tests/fixtures/ews_autodiscover_settings.xml");
    const AUTODISCOVER_REDIRECT: &[u8] =
        include_bytes!("../tests/fixtures/ews_autodiscover_redirect.xml");
    const AUTODISCOVER_ERROR: &[u8] =
        include_bytes!("../tests/fixtures/ews_autodiscover_error.xml");

    #[test]
    fn autodiscover_request_contains_escaped_email_and_schema() {
        let soap = autodiscover_request_soap("a&b@example.com");
        assert!(soap.contains("<EMailAddress>a&amp;b@example.com</EMailAddress>"));
        assert!(soap.contains(
            "<Autodiscover xmlns=\"http://schemas.microsoft.com/exchange/autodiscover/outlook/requestschema/2006\">"
        ));
        assert!(soap.contains(
            "<AcceptableResponseSchema>http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a</AcceptableResponseSchema>"
        ));
    }
    #[test]
    fn parse_autodiscover_prefers_exch_protocol() {
        let r = parse_autodiscover(AUTODISCOVER_SETTINGS).unwrap();
        assert_eq!(
            r.ews_url.as_deref(),
            Some("https://mail.example.internal/EWS/Exchange.asmx")
        );
        assert!(r.redirect_url.is_none());
    }
    #[test]
    fn parse_autodiscover_redirect_only() {
        let r = parse_autodiscover(AUTODISCOVER_REDIRECT).unwrap();
        assert!(r.ews_url.is_none());
        assert_eq!(
            r.redirect_url.as_deref(),
            Some("https://autodiscover.example.com/autodiscover/autodiscover.xml")
        );
    }
    #[test]
    fn parse_autodiscover_error_response_carries_server_text() {
        let err = parse_autodiscover(AUTODISCOVER_ERROR).unwrap_err();
        assert!(err.contains("600"), "err={err}");
        assert!(err.contains("Invalid request"), "err={err}");
        // 子元素形态的 ErrorCode/ErrorMessage 同样必须报错。
        let nested = br#"<?xml version="1.0"?>
<Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a">
  <Response><Error><ErrorCode>601</ErrorCode><ErrorMessage>Mailbox not found</ErrorMessage></Error></Response>
</Autodiscover>"#;
        let err = parse_autodiscover(nested).unwrap_err();
        assert!(err.contains("601"), "err={err}");
        assert!(err.contains("Mailbox not found"), "err={err}");
    }
    #[test]
    fn parse_autodiscover_rejects_non_https_ews_url() {
        let xml = br#"<?xml version="1.0"?>
<Autodiscover xmlns="http://schemas.microsoft.com/exchange/autodiscover/outlook/responseschema/2006a">
  <Response><Account><Action>settings</Action><Protocol><Type>EXCH</Type><EwsUrl>http://mail.example.internal/EWS/Exchange.asmx</EwsUrl></Protocol></Account></Response>
</Autodiscover>"#;
        let err = parse_autodiscover(xml).unwrap_err();
        assert!(err.contains("https"), "err={err}");
    }
    #[test]
    fn parse_autodiscover_empty_response_errors() {
        assert!(parse_autodiscover(b"<x/>").is_err());
    }

    // 首腿 401 + NTLM 挑战响应（合成 Type2）
    fn challenge_response() -> (u16, Vec<(String, String)>, Vec<u8>) {
        (
            401,
            vec![(
                "WWW-Authenticate".into(),
                format!(
                    "NTLM {}",
                    base64::engine::general_purpose::STANDARD.encode(scripted_type2_bytes())
                ),
            )],
            Vec::new(),
        )
    }
}

/// 固定 AV 对构造的合成 Type2：domain=TEST、无 AvFlags（不要求 MIC）。
/// 供本模块与 network.rs 的 EWS 测试共用（假 NTLM 挑战，不含真实凭据材料）。
#[cfg(test)]
pub(crate) fn scripted_type2_bytes() -> Vec<u8> {
    let utf16 = |s: &str| -> Vec<u8> { s.encode_utf16().flat_map(|u| u.to_le_bytes()).collect() };
    let mut info = Vec::new();
    let mut push_av = |id: u16, val: Vec<u8>| {
        info.extend_from_slice(&id.to_le_bytes());
        info.extend_from_slice(&(val.len() as u16).to_le_bytes());
        info.extend_from_slice(&val);
    };
    push_av(2, utf16("TEST")); // MsvAvNbDomainName
    info.extend_from_slice(&[0u8; 4]); // MsvAvEOL
    let mut v = b"NTLMSSP\0".to_vec();
    v.extend_from_slice(&2u32.to_le_bytes());
    v.extend_from_slice(&[0u8; 8]); // TargetName fields 为空
    v.extend_from_slice(&0x0289_8206u32.to_le_bytes());
    v.extend_from_slice(&[1, 2, 3, 4, 5, 6, 7, 8]); // 固定 server challenge
    v.extend_from_slice(&[0u8; 8]); // reserved
    v.extend_from_slice(&(info.len() as u16).to_le_bytes());
    v.extend_from_slice(&(info.len() as u16).to_le_bytes());
    v.extend_from_slice(&48u32.to_le_bytes());
    v.extend_from_slice(&info);
    v
}
