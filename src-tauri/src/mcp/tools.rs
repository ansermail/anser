use crate::{
    archive, local_folders, mail_tags,
    models::{Compose, ListMode, Mail, Query, Result},
    paging::PageRequest,
    plugins::tag_projection,
    search,
    store::Store,
};
use chrono::Datelike;
use rusqlite::{params, Connection, OptionalExtension, TransactionBehavior};
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};
use std::collections::{BTreeSet, HashMap, HashSet};
use uuid::Uuid;

pub(crate) const DATA_ERROR: &str = "Anser's local index is unavailable. Open the desktop app once to initialize or upgrade the profile, then retry.";
const MAIL_NOT_FOUND: &str = "Message is unavailable in this session.";
const DRAFT_NOT_FOUND: &str = "Draft is unavailable in this session.";
const BODY_BYTES: usize = 24 * 1024;
const THREAD_BODY_BYTES: usize = 8 * 1024;
const MAX_THREAD_MESSAGES: usize = 50;
const MAX_BATCH_IDS: usize = 50;
const DEFAULT_LIMIT: u32 = 20;
const MAX_LIMIT: u32 = 50;

#[derive(Clone, Copy)]
enum Tool {
    ListAccounts,
    ListFolders,
    GetMailboxOverview,
    GetMailActivity,
    ListTags,
    SearchMail,
    GetMail,
    GetConversation,
    ListDrafts,
    GetDraft,
    SetMailFlags,
    ManageMailTag,
    FileMailLocal,
    CreateDraft,
    UpdateDraft,
    DeleteDraft,
    SendDraft,
    UnsubscribeMail,
}

const TOOLS: [Tool; 18] = [
    Tool::ListAccounts,
    Tool::ListFolders,
    Tool::GetMailboxOverview,
    Tool::GetMailActivity,
    Tool::ListTags,
    Tool::SearchMail,
    Tool::GetMail,
    Tool::GetConversation,
    Tool::ListDrafts,
    Tool::GetDraft,
    Tool::SetMailFlags,
    Tool::ManageMailTag,
    Tool::FileMailLocal,
    Tool::CreateDraft,
    Tool::UpdateDraft,
    Tool::DeleteDraft,
    Tool::SendDraft,
    Tool::UnsubscribeMail,
];

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Self::ListAccounts => "list_accounts",
            Self::ListFolders => "list_folders",
            Self::GetMailboxOverview => "get_mailbox_overview",
            Self::GetMailActivity => "get_mail_activity",
            Self::ListTags => "list_tags",
            Self::SearchMail => "search_mail",
            Self::GetMail => "get_mail",
            Self::GetConversation => "get_conversation",
            Self::ListDrafts => "list_drafts",
            Self::GetDraft => "get_draft",
            Self::SetMailFlags => "set_mail_flags",
            Self::ManageMailTag => "manage_mail_tag",
            Self::FileMailLocal => "file_mail_local",
            Self::CreateDraft => "create_draft",
            Self::UpdateDraft => "update_draft",
            Self::DeleteDraft => "delete_draft",
            Self::SendDraft => "send_draft",
            Self::UnsubscribeMail => "unsubscribe_mail",
        }
    }

    fn writable(self) -> bool {
        matches!(
            self,
            Self::SetMailFlags
                | Self::ManageMailTag
                | Self::FileMailLocal
                | Self::CreateDraft
                | Self::UpdateDraft
                | Self::DeleteDraft
                | Self::SendDraft
                | Self::UnsubscribeMail
        )
    }

    fn destructive(self) -> bool {
        matches!(
            self,
            Self::DeleteDraft | Self::SendDraft | Self::UnsubscribeMail
        )
    }

    fn definition(self) -> Value {
        let id = || json!({ "type": "string", "minLength": 1, "maxLength": 512 });
        let id_list = || {
            json!({
                "type": "array",
                "minItems": 1,
                "maxItems": MAX_BATCH_IDS,
                "items": id()
            })
        };
        let string = |max| json!({ "type": "string", "maxLength": max });
        let recipients = || {
            json!({
                "type": "array", "maxItems": 50,
                "items": { "type": "string", "format": "email", "maxLength": 320 }
            })
        };
        let (description, properties, required) = match self {
            Self::ListAccounts => (
                "List mailbox IDs, display names, addresses, enabled status and local archive mode.",
                json!({}),
                json!([]),
            ),
            Self::ListFolders => (
                "List locally known server folders and local archive folders without contacting the mail server.",
                json!({ "accountId": id() }),
                json!([]),
            ),
            Self::GetMailboxOverview => (
                "Get per-account unread, total, saved and starred-unread counts, unread remote folders, local folders, tags and draft count.",
                json!({ "accountId": id() }),
                json!([]),
            ),
            Self::GetMailActivity => (
                "Get yearly email activity statistics including total received/sent counts, daily active breakdown and top contacts.",
                json!({
                    "year": { "type": "integer", "minimum": 1970, "maximum": 9999, "description": "Calendar year in local time. Defaults to the current year." },
                    "accountId": id()
                }),
                json!([]),
            ),
            Self::ListTags => (
                "List local tags and read-only provider/plugin tags known in the local index.",
                json!({ "accountId": id() }),
                json!([]),
            ),
            Self::SearchMail => (
                "List or search messages in Anser's local index, newest first. Supports account, folder, tag, unread, starred, attachment and date filters. Reuse the same filters with nextCursor; if reset is true, replace previous results.",
                json!({
                    "text": string(512),
                    "field": { "type": "string", "enum": ["all", "subject", "sender", "recipients", "body"] },
                    "accountId": id(),
                    "view": { "type": "string", "enum": ["all", "local", "sent", "trash"] },
                    "localFolder": string(512),
                    "remoteFolder": string(512),
                    "tag": string(64),
                    "unreadOnly": { "type": "boolean" },
                    "starredOnly": { "type": "boolean" },
                    "attachmentsOnly": { "type": "boolean" },
                    "dateFrom": { "type": "string", "format": "date-time", "description": "Inclusive RFC 3339 date and time." },
                    "dateBefore": { "type": "string", "format": "date-time", "description": "Exclusive RFC 3339 date and time." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_LIMIT, "default": DEFAULT_LIMIT },
                    "cursor": string(4096)
                }),
                json!([]),
            ),
            Self::GetMail => (
                "Read a message's full metadata, attachment filenames/sizes (when archived locally), and up to 24 KiB of indexed plain-text body. A null body means no indexed body is available. Reading never marks it as read.",
                json!({ "mailId": id() }),
                json!(["mailId"]),
            ),
            Self::GetConversation => (
                "Read all messages in the email conversation thread containing mailId, sorted chronologically (oldest first, up to 50 messages). Each message includes up to 8 KiB of indexed plain-text body unless includeBodies is false.",
                json!({
                    "mailId": id(),
                    "includeBodies": { "type": "boolean", "default": true }
                }),
                json!(["mailId"]),
            ),
            Self::ListDrafts => (
                "List saved drafts with recipients, subject, body preview and outbox lock status.",
                json!({
                    "accountId": id(),
                    "limit": { "type": "integer", "minimum": 1, "maximum": MAX_LIMIT, "default": DEFAULT_LIMIT }
                }),
                json!([]),
            ),
            Self::GetDraft => (
                "Read a saved draft's full recipients, subject, threading headers and up to 24 KiB of body text.",
                json!({ "draftId": id() }),
                json!(["draftId"]),
            ),
            Self::SetMailFlags => (
                "Set read and/or starred status for one message (mailId) or up to 50 messages (mailIds) and their linked copies atomically. Supported IMAP changes enter Anser's desktop sync queue.",
                json!({
                    "mailId": id(),
                    "mailIds": id_list(),
                    "read": { "type": "boolean" },
                    "starred": { "type": "boolean" }
                }),
                json!([]),
            ),
            Self::ManageMailTag => (
                "Create a local tag (action='create'), or assign/unassign a local tag on up to 50 messages (action='assign'|'unassign'). Never modifies original MIME archives.",
                json!({
                    "action": { "type": "string", "enum": ["create", "assign", "unassign"] },
                    "tag": string(48),
                    "mailIds": id_list(),
                    "createIfMissing": { "type": "boolean", "default": false, "description": "When action is 'assign', create the local tag if it does not exist yet." }
                }),
                json!(["action", "tag"]),
            ),
            Self::FileMailLocal => (
                "Copy or move up to 50 messages into a local archive folder without modifying remote folders or original MIME files.",
                json!({
                    "mailIds": id_list(),
                    "folder": string(120),
                    "mode": { "type": "string", "enum": ["move", "copy"], "default": "move" },
                    "createIfMissing": { "type": "boolean", "default": true }
                }),
                json!(["mailIds", "folder"]),
            ),
            Self::CreateDraft => (
                "Create a plain-text draft for review and manual sending in Anser. Optionally supply replyToMailId (and replyAll) to prefill reply threading headers, subject and recipients. Reuse the same requestId to retry idempotently.",
                json!({
                    "requestId": { "type": "string", "format": "uuid" },
                    "accountId": id(),
                    "replyToMailId": id(),
                    "replyAll": { "type": "boolean", "default": false },
                    "to": recipients(),
                    "cc": recipients(),
                    "bcc": recipients(),
                    "subject": string(512),
                    "body": string(BODY_BYTES)
                }),
                json!(["requestId", "body"]),
            ),
            Self::UpdateDraft => (
                "Update an existing draft that is not locked in the outbox. Omitted fields are preserved.",
                json!({
                    "draftId": id(),
                    "to": recipients(),
                    "cc": recipients(),
                    "bcc": recipients(),
                    "subject": string(512),
                    "body": string(BODY_BYTES)
                }),
                json!(["draftId"]),
            ),
            Self::DeleteDraft => (
                "Delete an existing draft that is not locked in the outbox.",
                json!({ "draftId": id() }),
                json!(["draftId"]),
            ),
            Self::SendDraft => (
                "Send an existing draft through its configured account (SMTP or EWS). Requires --mcp-write. Create the draft first with create_draft and review it before sending. Refuses drafts already locked by a sending record, and never auto-resends when the outcome is uncertain.",
                json!({ "draftId": id() }),
                json!(["draftId"]),
            ),
            Self::UnsubscribeMail => (
                "Unsubscribe from a mailing list (RFC 2369/8058). Sends the one-click HTTPS POST only when the message advertises List-Unsubscribe=One-Click; no credentials, no redirects. Otherwise returns status 'manual' with httpsUrl for the user's browser, or 'mailto-only' with the mailto address for create_draft; those paths send no requests and never send mail.",
                json!({ "mailId": id() }),
                json!(["mailId"]),
            ),
        };
        json!({
            "name": self.name(),
            "description": description,
            "inputSchema": {
                "type": "object",
                "properties": properties,
                "required": required,
                "additionalProperties": false
            },
            "annotations": {
                "readOnlyHint": !self.writable(),
                "destructiveHint": self.destructive(),
                "idempotentHint": matches!(self, Self::SetMailFlags | Self::FileMailLocal),
                "openWorldHint": matches!(self, Self::SetMailFlags | Self::SendDraft | Self::UnsubscribeMail)
            }
        })
    }
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct AccountArgs {
    account_id: Option<String>,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct ActivityArgs {
    year: Option<i32>,
    account_id: Option<String>,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum SearchField {
    #[default]
    All,
    Subject,
    Sender,
    Recipients,
    Body,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum View {
    #[default]
    All,
    Local,
    Sent,
    Trash,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct SearchArgs {
    account_id: Option<String>,
    text: String,
    field: SearchField,
    view: View,
    local_folder: String,
    remote_folder: String,
    tag: String,
    unread_only: bool,
    starred_only: bool,
    attachments_only: bool,
    date_from: String,
    date_before: String,
    limit: Option<u32>,
    cursor: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct MailArgs {
    mail_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ConversationArgs {
    mail_id: String,
    #[serde(default = "default_true")]
    include_bodies: bool,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct DraftListArgs {
    account_id: Option<String>,
    limit: Option<u32>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DraftIdArgs {
    draft_id: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct FlagArgs {
    mail_id: Option<String>,
    #[serde(default)]
    mail_ids: Vec<String>,
    read: Option<bool>,
    starred: Option<bool>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
enum TagAction {
    Create,
    Assign,
    Unassign,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct TagArgs {
    action: TagAction,
    tag: String,
    #[serde(default)]
    mail_ids: Vec<String>,
    #[serde(default)]
    create_if_missing: bool,
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
enum FileMode {
    #[default]
    Move,
    Copy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct FileLocalArgs {
    mail_ids: Vec<String>,
    folder: String,
    #[serde(default)]
    mode: FileMode,
    #[serde(default = "default_true")]
    create_if_missing: bool,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct DraftArgs {
    request_id: Uuid,
    account_id: Option<String>,
    reply_to_mail_id: Option<String>,
    #[serde(default)]
    reply_all: bool,
    #[serde(default)]
    to: Vec<String>,
    #[serde(default)]
    cc: Vec<String>,
    #[serde(default)]
    bcc: Vec<String>,
    subject: Option<String>,
    body: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct UpdateDraftArgs {
    draft_id: String,
    to: Option<Vec<String>>,
    cc: Option<Vec<String>>,
    bcc: Option<Vec<String>>,
    subject: Option<String>,
    body: Option<String>,
}

fn default_true() -> bool {
    true
}

pub(super) struct Mailbox {
    store: Store,
    account: Option<String>,
    writable: bool,
}

impl Mailbox {
    pub(super) fn new(store: Store, account: Option<String>, writable: bool) -> Self {
        Self {
            store,
            account,
            writable,
        }
    }

    fn available(&self) -> impl Iterator<Item = Tool> + '_ {
        TOOLS
            .into_iter()
            .filter(|tool| self.writable || !tool.writable())
    }

    pub(super) fn tools(&self) -> Vec<Value> {
        let mut tools = self.available().map(Tool::definition).collect::<Vec<_>>();
        if self.account.is_none() {
            tools.extend(crate::work_items::mcp::definitions(self.writable));
        }
        tools
    }

    pub(super) fn call(&self, name: &str, args: Option<&Value>) -> Option<Result<Value>> {
        let empty = json!({});
        let args = args.unwrap_or(&empty);
        if let Some(tool) = self.available().find(|tool| tool.name() == name) {
            return Some(self.run(tool, args));
        }
        if self.account.is_some() {
            return None;
        }
        crate::work_items::mcp::call(&self.store, self.writable, name, args)
    }

    fn run(&self, tool: Tool, arguments: &Value) -> Result<Value> {
        match tool {
            Tool::ListAccounts => {
                if !arguments.as_object().is_some_and(|args| args.is_empty()) {
                    return Err("list_accounts takes no arguments.".into());
                }
                self.list_accounts()
            }
            Tool::ListFolders => self.list_folders(decode(arguments)?),
            Tool::GetMailboxOverview => self.get_mailbox_overview(decode(arguments)?),
            Tool::GetMailActivity => self.get_mail_activity(decode(arguments)?),
            Tool::ListTags => self.list_tags(decode(arguments)?),
            Tool::SearchMail => self.search(decode(arguments)?),
            Tool::GetMail => self.get_mail(decode(arguments)?),
            Tool::GetConversation => self.get_conversation(decode(arguments)?),
            Tool::ListDrafts => self.list_drafts(decode(arguments)?),
            Tool::GetDraft => self.get_draft(decode(arguments)?),
            Tool::SetMailFlags => self.set_flags(decode(arguments)?),
            Tool::ManageMailTag => self.manage_mail_tag(decode(arguments)?),
            Tool::FileMailLocal => self.file_mail_local(decode(arguments)?),
            Tool::CreateDraft => self.create_draft(decode(arguments)?),
            Tool::UpdateDraft => self.update_draft(decode(arguments)?),
            Tool::DeleteDraft => self.delete_draft(decode(arguments)?),
            Tool::SendDraft => self.send_draft(decode(arguments)?),
            Tool::UnsubscribeMail => self.unsubscribe_mail(decode(arguments)?),
        }
    }

    fn account_scope<'a>(&'a self, requested: Option<&'a str>) -> Result<Option<&'a str>> {
        if requested.is_some_and(|id| !valid_id(id)) {
            return Err("Invalid accountId.".into());
        }
        if let (Some(bound), Some(requested)) = (self.account.as_deref(), requested) {
            if bound != requested {
                return Err("Account is unavailable in this session.".into());
            }
        }
        Ok(self.account.as_deref().or(requested))
    }

    fn list_accounts(&self) -> Result<Value> {
        let accounts = self.store.accounts().map_err(|_| DATA_ERROR)?;
        Ok(json!({ "accounts": accounts.into_iter()
            .filter(|account| self.account.as_ref().is_none_or(|id| id == &account.id))
            .map(|account| json!({
                "id": account.id,
                "name": account.name,
                "email": account.email,
                "enabled": account.enabled,
                "saveLocally": account.save_locally
            })).collect::<Vec<_>>() }))
    }

    fn list_folders(&self, args: AccountArgs) -> Result<Value> {
        let account = self.account_scope(args.account_id.as_deref())?;
        let db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db.unchecked_transaction().map_err(|_| DATA_ERROR)?;
        let remote = self
            .store
            .remote_folders_in(&tx, account)
            .map_err(|_| DATA_ERROR)?;
        let local = local_folder_names(&tx, account)?;
        Ok(json!({
            "remoteFolders": remote.into_iter().map(|folder| json!({
                "accountId": folder.account_id,
                "name": folder.name,
                "displayName": folder.display_name,
                "roles": folder.roles,
                "selectable": folder.selectable
            })).collect::<Vec<_>>(),
            "localFolders": local
        }))
    }

    fn get_mailbox_overview(&self, args: AccountArgs) -> Result<Value> {
        let account = self.account_scope(args.account_id.as_deref())?;
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db.transaction().map_err(|_| DATA_ERROR)?;
        let accounts: Vec<_> = Store::accounts_in(&tx)
            .map_err(|_| DATA_ERROR)?
            .into_iter()
            .filter(|entry| account.is_none_or(|id| id == entry.id))
            .collect();
        let non_unread = search::non_unread_mail_predicate("listing");
        let mut counts_by_account: HashMap<String, (u64, u64, u64, u64)> = HashMap::new();
        {
            let mut stmt = tx
                .prepare(&format!(
                    "SELECT d.account_id,
                        COUNT(*),
                        COALESCE(SUM(CASE WHEN d.is_read=0 AND d.trashed=0 AND NOT ({non_unread}) THEN 1 ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN d.saved_locally=1 THEN 1 ELSE 0 END), 0),
                        COALESCE(SUM(CASE WHEN d.is_read=0 AND d.starred=1 AND d.trashed=0 AND NOT ({non_unread}) THEN 1 ELSE 0 END), 0)
                     FROM search_documents d
                     JOIN readable_listing listing ON listing.id=d.mail_id
                     WHERE (?1 IS NULL OR d.account_id=?1)
                     GROUP BY d.account_id"
                ))
                .map_err(|_| DATA_ERROR)?;
            let rows = stmt
                .query_map([account], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, u64>(1)?,
                        row.get::<_, u64>(2)?,
                        row.get::<_, u64>(3)?,
                        row.get::<_, u64>(4)?,
                    ))
                })
                .map_err(|_| DATA_ERROR)?;
            for row in rows {
                let (id, total, unread, saved, starred_unread) = row.map_err(|_| DATA_ERROR)?;
                counts_by_account.insert(id, (total, unread, saved, starred_unread));
            }
        }
        let mut total_all = 0u64;
        let mut unread_all = 0u64;
        let mut saved_all = 0u64;
        let account_summaries: Vec<Value> = accounts
            .iter()
            .map(|entry| {
                let (total, unread, saved, starred_unread) = counts_by_account
                    .get(&entry.id)
                    .copied()
                    .unwrap_or_default();
                total_all += total;
                unread_all += unread;
                saved_all += saved;
                json!({
                    "id": entry.id,
                    "name": entry.name,
                    "email": entry.email,
                    "enabled": entry.enabled,
                    "saveLocally": entry.save_locally,
                    "total": total,
                    "unread": unread,
                    "saved": saved,
                    "starredUnread": starred_unread
                })
            })
            .collect();
        let remote_folder_unread = {
            let mut stmt = tx
                .prepare(&format!(
                    "WITH unread_sources AS (
                        SELECT s.account_id,s.folder,s.mail_id FROM trusted_sources s
                        JOIN search_documents d ON d.mail_id=s.mail_id AND d.account_id=s.account_id
                        JOIN message_listing listing ON listing.id=s.mail_id
                        WHERE s.active=1 AND d.is_read=0 AND d.trashed=0 AND NOT ({non_unread})
                          AND (?1 IS NULL OR s.account_id=?1)
                    ) SELECT f.account_id,f.name,
                        COUNT(DISTINCT CASE WHEN u.folder=f.name THEN u.mail_id END) AS direct_count,
                        COUNT(DISTINCT u.mail_id) AS tree_count
                      FROM remote_folders f
                      LEFT JOIN unread_sources u ON u.account_id=f.account_id
                        AND (u.folder=f.name OR (
                            COALESCE(json_extract(f.data,'$.delimiter'),'')!='' AND
                            substr(u.folder,1,length(f.name||json_extract(f.data,'$.delimiter')))=f.name||json_extract(f.data,'$.delimiter')
                        ))
                      WHERE (?1 IS NULL OR f.account_id=?1)
                      GROUP BY f.account_id,f.name
                      HAVING direct_count > 0 OR tree_count > 0
                      ORDER BY f.account_id,f.name"
                ))
                .map_err(|_| DATA_ERROR)?;
            let rows = stmt
                .query_map([account], |row| {
                    Ok(json!({
                        "accountId": row.get::<_, String>(0)?,
                        "name": row.get::<_, String>(1)?,
                        "direct": row.get::<_, u64>(2)?,
                        "tree": row.get::<_, u64>(3)?
                    }))
                })
                .map_err(|_| DATA_ERROR)?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
                .map_err(|_| DATA_ERROR)?
        };
        let draft_count: u64 = tx
            .query_row(
                "SELECT COUNT(*) FROM drafts WHERE (?1 IS NULL OR json_extract(data,'$.accountId')=?1)",
                [account],
                |row| row.get(0),
            )
            .map_err(|_| DATA_ERROR)?;
        let local_folders = local_folder_names(&tx, account)?;
        let local_tags = mail_tags::names(&tx).map_err(|_| DATA_ERROR)?;
        let external_tags: Vec<Value> = tag_projection::catalog(&tx)
            .map_err(|_| DATA_ERROR)?
            .into_iter()
            .filter(|entry| account.is_none_or(|id| id == entry.account_id))
            .map(|entry| {
                json!({
                    "accountId": entry.account_id,
                    "pluginId": entry.plugin_id,
                    "name": entry.tag.name
                })
            })
            .collect();
        Ok(json!({
            "accounts": account_summaries,
            "totals": {
                "total": total_all,
                "unread": unread_all,
                "saved": saved_all,
                "drafts": draft_count
            },
            "remoteFolderUnread": remote_folder_unread,
            "localFolders": local_folders,
            "tags": local_tags,
            "externalTags": external_tags
        }))
    }

    fn get_mail_activity(&self, args: ActivityArgs) -> Result<Value> {
        let account = self.account_scope(args.account_id.as_deref())?;
        let today = chrono::Local::now().date_naive();
        let year = args.year.unwrap_or_else(|| today.year());
        if !(1970..=today.year()).contains(&year) {
            return Err("Invalid year. Choose a year up to the current local year.".into());
        }
        let activity = self
            .store
            .mail_activity(year, account.unwrap_or_default())
            .map_err(|_| DATA_ERROR)?;
        let total_received: u64 = activity.days.values().map(|day| day.received).sum();
        let total_sent: u64 = activity.days.values().map(|day| day.sent).sum();
        Ok(json!({
            "year": year,
            "firstYear": activity.first_year,
            "totalReceived": total_received,
            "totalSent": total_sent,
            "activeDays": activity.days.len(),
            "days": activity.days,
            "topReceived": activity.top_received,
            "topSent": activity.top_sent
        }))
    }

    fn list_tags(&self, args: AccountArgs) -> Result<Value> {
        let account = self.account_scope(args.account_id.as_deref())?;
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db.transaction().map_err(|_| DATA_ERROR)?;
        let local = mail_tags::names(&tx).map_err(|_| DATA_ERROR)?;
        let external: Vec<Value> = tag_projection::catalog(&tx)
            .map_err(|_| DATA_ERROR)?
            .into_iter()
            .filter(|entry| account.is_none_or(|id| id == entry.account_id))
            .map(|entry| {
                json!({
                    "accountId": entry.account_id,
                    "pluginId": entry.plugin_id,
                    "name": entry.tag.name,
                    "groupName": entry.tag.group_name
                })
            })
            .collect();
        Ok(json!({ "tags": local, "externalTags": external }))
    }

    fn search(&self, args: SearchArgs) -> Result<Value> {
        let account = self.account_scope(args.account_id.as_deref())?;
        let limit = args.limit.unwrap_or(DEFAULT_LIMIT);
        if !(1..=MAX_LIMIT).contains(&limit)
            || [&args.text, &args.local_folder, &args.remote_folder]
                .iter()
                .any(|value| value.chars().count() > 512)
            || args.tag.chars().count() > 64
            || args.cursor.len() > 4096
            || [&args.date_from, &args.date_before].iter().any(|value| {
                !value.is_empty() && chrono::DateTime::parse_from_rfc3339(value).is_err()
            })
        {
            return Err("Invalid search filters, date, limit or cursor.".into());
        }
        let request = PageRequest {
            query: Query {
                account_id: account.unwrap_or_default().into(),
                view: match args.view {
                    View::All => "all",
                    View::Local => "local",
                    View::Sent => "sent",
                    View::Trash => "trash",
                }
                .into(),
                search: args.text,
                search_field: match args.field {
                    SearchField::All => "",
                    SearchField::Subject => "subject",
                    SearchField::Sender => "sender",
                    SearchField::Recipients => "recipients",
                    SearchField::Body => "body",
                }
                .into(),
                folder: args.local_folder,
                remote_folder: args.remote_folder,
                tag: args.tag,
                unread_only: args.unread_only,
                starred_only: args.starred_only,
                attachments_only: args.attachments_only,
                limit,
                list_mode: ListMode::Messages,
                ..Query::default()
            },
            cursor: args.cursor,
            date_from: args.date_from,
            date_before: args.date_before,
        };
        let db = self.store.db().map_err(|_| DATA_ERROR)?;
        drop(db);
        self.store.read_mail_page(&request, |_, page| {
            Ok(json!({
                "messages": page.messages.iter().map(summary).collect::<Vec<_>>(),
                "matched": page.matched,
                "nextCursor": page.next_cursor,
                "reset": page.reset,
                "bodyCoverage": page.body_coverage
            }))
        }).map_err(|_| "Search could not be completed. Check the date range and restart pagination if the filters or mail index changed.".into())
    }

    fn get_mail(&self, args: MailArgs) -> Result<Value> {
        if !valid_id(&args.mail_id) {
            return Err("Invalid mailId.".into());
        }
        let row = self
            .store
            .db()
            .map_err(|_| DATA_ERROR)?
            .query_row(
                "SELECT m.data, CASE WHEN d.body_known THEN substr(CAST(d.body AS BLOB),1,?3) END,
                    d.body_known AND length(CAST(d.body AS BLOB))>?3
             FROM readable_listing m JOIN search_documents d ON d.mail_id=m.id
             WHERE m.id=?1 AND (?2 IS NULL OR m.account_id=?2)",
                params![args.mail_id, self.account, BODY_BYTES],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<Vec<u8>>>(1)?,
                        row.get::<_, bool>(2)?,
                    ))
                },
            )
            .optional()
            .map_err(|_| DATA_ERROR)?
            .ok_or(MAIL_NOT_FOUND)?;
        let mut mail: Mail = serde_json::from_str(&row.0).map_err(|_| DATA_ERROR)?;
        if let Ok(index) = self.store.conversation_index("") {
            let root = index.roots.get(&mail.id).unwrap_or(&mail.id).clone();
            mail.conversation_count = *index
                .counts
                .get(&(root.clone(), mail.trashed))
                .unwrap_or(&1);
            mail.conversation_id = root;
        }
        let body = row.1.as_deref().map(valid_utf8_prefix);
        let attachments = if mail.saved_locally && mail.has_attachments {
            archive::read_raw(&self.store.root, &mail.hash)
                .ok()
                .and_then(|raw| archive::attachment_metadata(&raw).ok())
                .map(|items| {
                    items
                        .into_iter()
                        .map(|item| {
                            json!({
                                "index": item.index,
                                "name": item.name,
                                "size": item.size,
                                "mime": item.mime
                            })
                        })
                        .collect::<Vec<_>>()
                })
        } else if mail.attachment_metadata_known && !mail.has_attachments {
            Some(Vec::new())
        } else {
            None
        };
        Ok(json!({
            "message": detail_summary(&mail),
            "body": body,
            "bodyTruncated": row.2,
            "attachments": attachments
        }))
    }

    fn get_conversation(&self, args: ConversationArgs) -> Result<Value> {
        if !valid_id(&args.mail_id) {
            return Err("Invalid mailId.".into());
        }
        let db = self.store.db().map_err(|_| DATA_ERROR)?;
        let selected_raw: String = db
            .query_row(
                "SELECT data FROM readable_listing WHERE id=?1 AND (?2 IS NULL OR account_id=?2)",
                params![args.mail_id, self.account],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| DATA_ERROR)?
            .ok_or(MAIL_NOT_FOUND)?;
        let selected: Mail = serde_json::from_str(&selected_raw).map_err(|_| DATA_ERROR)?;
        let index = self.store.conversation_index("").map_err(|_| DATA_ERROR)?;
        let root = index
            .roots
            .get(&selected.id)
            .cloned()
            .unwrap_or_else(|| selected.id.clone());
        let mut member_ids: Vec<String> = index
            .roots
            .iter()
            .filter_map(|(id, group)| (group == &root).then(|| id.clone()))
            .collect();
        if !member_ids.iter().any(|id| id == &selected.id) {
            member_ids.push(selected.id.clone());
        }
        let mut stmt = db
            .prepare(
                "SELECT m.data, CASE WHEN d.body_known THEN substr(CAST(d.body AS BLOB),1,?3) END,
                        d.body_known AND length(CAST(d.body AS BLOB))>?3
                 FROM readable_listing m JOIN search_documents d ON d.mail_id=m.id
                 WHERE m.id=?1 AND (?2 IS NULL OR m.account_id=?2)",
            )
            .map_err(|_| DATA_ERROR)?;
        let mut records: Vec<(Mail, Option<String>, bool)> = Vec::new();
        for id in member_ids {
            if let Some((data, body_bytes, truncated)) = stmt
                .query_row(params![id, self.account, THREAD_BODY_BYTES], |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, Option<Vec<u8>>>(1)?,
                        row.get::<_, bool>(2)?,
                    ))
                })
                .optional()
                .map_err(|_| DATA_ERROR)?
            {
                let mail: Mail = serde_json::from_str(&data).map_err(|_| DATA_ERROR)?;
                if mail.trashed == selected.trashed && mail.account_id == selected.account_id {
                    let body = if args.include_bodies {
                        body_bytes
                            .as_deref()
                            .map(|b| valid_utf8_prefix(b).to_owned())
                    } else {
                        None
                    };
                    records.push((mail, body, args.include_bodies && truncated));
                }
            }
        }
        records.sort_by(|a, b| chronological(&a.0, &b.0));
        let mut deduped: Vec<(Mail, Option<String>, bool)> = Vec::new();
        let mut positions: HashMap<String, usize> = HashMap::new();
        for entry in records {
            let identity = if entry.0.server_message_id.is_empty() {
                entry.0.message_id.as_str()
            } else {
                entry.0.server_message_id.as_str()
            };
            if !identity.is_empty() {
                if let Some(&pos) = positions.get(identity) {
                    if entry.0.id == args.mail_id {
                        deduped[pos] = entry;
                    }
                    continue;
                }
                positions.insert(identity.to_owned(), deduped.len());
            }
            deduped.push(entry);
        }
        deduped.sort_by(|a, b| chronological(&a.0, &b.0));
        let total = deduped.len();
        let truncated = total > MAX_THREAD_MESSAGES;
        deduped.truncate(MAX_THREAD_MESSAGES);
        let messages: Vec<Value> = deduped
            .into_iter()
            .map(|(mut mail, body, body_truncated)| {
                mail.conversation_id = root.clone();
                mail.conversation_count = total;
                json!({
                    "message": detail_summary(&mail),
                    "body": body,
                    "bodyTruncated": body_truncated
                })
            })
            .collect();
        Ok(json!({
            "conversationId": root,
            "totalMessages": total,
            "truncated": truncated,
            "messages": messages
        }))
    }

    fn list_drafts(&self, args: DraftListArgs) -> Result<Value> {
        let account = self.account_scope(args.account_id.as_deref())?;
        let limit = args.limit.unwrap_or(DEFAULT_LIMIT);
        if !(1..=MAX_LIMIT).contains(&limit) {
            return Err("Invalid limit. Use 1 to 50.".into());
        }
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db.transaction().map_err(|_| DATA_ERROR)?;
        let mut stmt = tx
            .prepare(
                "SELECT d.data,
                        EXISTS(SELECT 1 FROM outbox o WHERE o.id=d.id AND o.status IN ('scheduled','overdue','paused','sending','sent'))
                 FROM drafts d
                 WHERE (?1 IS NULL OR json_extract(d.data,'$.accountId')=?1)
                 ORDER BY d.rowid DESC
                 LIMIT ?2",
            )
            .map_err(|_| DATA_ERROR)?;
        let rows = stmt
            .query_map(params![account, limit], |row| {
                Ok((row.get::<_, String>(0)?, row.get::<_, bool>(1)?))
            })
            .map_err(|_| DATA_ERROR)?;
        let mut drafts = Vec::new();
        for row in rows {
            let (raw, locked) = row.map_err(|_| DATA_ERROR)?;
            let draft: Compose = serde_json::from_str(&raw).map_err(|_| DATA_ERROR)?;
            drafts.push(draft_summary(&draft, locked));
        }
        Ok(json!({ "drafts": drafts }))
    }

    fn get_draft(&self, args: DraftIdArgs) -> Result<Value> {
        if !valid_id(&args.draft_id) {
            return Err("Invalid draftId.".into());
        }
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db.transaction().map_err(|_| DATA_ERROR)?;
        let row: Option<(String, bool)> = tx
            .query_row(
                "SELECT d.data,
                        EXISTS(SELECT 1 FROM outbox o WHERE o.id=d.id AND o.status IN ('scheduled','overdue','paused','sending','sent'))
                 FROM drafts d WHERE d.id=?1",
                [&args.draft_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|_| DATA_ERROR)?;
        let Some((raw, locked)) = row else {
            return Err(DRAFT_NOT_FOUND.into());
        };
        let draft: Compose = serde_json::from_str(&raw).map_err(|_| DATA_ERROR)?;
        if self
            .account
            .as_deref()
            .is_some_and(|bound| bound != draft.account_id)
        {
            return Err(DRAFT_NOT_FOUND.into());
        }
        let (body, body_truncated) = truncate_utf8(&draft.body, BODY_BYTES);
        Ok(json!({
            "draft": {
                "draftId": draft.id,
                "accountId": draft.account_id,
                "to": draft.to,
                "cc": draft.cc,
                "bcc": draft.bcc,
                "subject": draft.subject,
                "format": draft.format,
                "inReplyTo": draft.in_reply_to,
                "references": draft.references,
                "attachmentCount": draft.attachments.len() + draft.forward_files.iter().filter(|f| f.included).count(),
                "lockedInOutbox": locked
            },
            "body": body,
            "bodyTruncated": body_truncated
        }))
    }

    fn set_flags(&self, args: FlagArgs) -> Result<Value> {
        let requested_ids = collect_mail_ids(args.mail_id.as_deref(), &args.mail_ids)?;
        if args.read.is_none() && args.starred.is_none() {
            return Err("Provide at least one boolean flag (read or starred).".into());
        }
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| DATA_ERROR)?;
        let related_ids = resolve_scoped_related_ids(&tx, self.account.as_deref(), &requested_ids)?;
        for related in &related_ids {
            for (action, value) in [("read", args.read), ("star", args.starred)] {
                if let Some(value) = value {
                    Store::change_mail_in(&tx, related, action, if value { "true" } else { "false" })
                        .map_err(|_| "Anser could not apply the requested flags. Check the message and any pending folder operation in the desktop app.")?;
                }
            }
        }
        tx.commit().map_err(|_| DATA_ERROR)?;
        Ok(json!({
            "mailId": requested_ids.first().cloned(),
            "mailIds": requested_ids,
            "updatedCopies": related_ids.len(),
            "read": args.read,
            "starred": args.starred
        }))
    }

    fn manage_mail_tag(&self, args: TagArgs) -> Result<Value> {
        let tag_name = mail_tags::validated_name(&args.tag)
            .map_err(|_| "Invalid tag name. Use 1 to 48 characters without line breaks.")?;
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| DATA_ERROR)?;
        match args.action {
            TagAction::Create => {
                if !args.mail_ids.is_empty() {
                    return Err("action='create' does not accept mailIds.".into());
                }
                let (canonical, created) =
                    mail_tags::ensure_tag_in(&tx, &tag_name).map_err(|_| DATA_ERROR)?;
                tx.commit().map_err(|_| DATA_ERROR)?;
                Ok(json!({
                    "action": "create",
                    "tag": canonical,
                    "created": created
                }))
            }
            TagAction::Assign | TagAction::Unassign => {
                let requested_ids = collect_mail_ids(None, &args.mail_ids)?;
                let enabled = matches!(args.action, TagAction::Assign);
                let (canonical, created) = if enabled && args.create_if_missing {
                    mail_tags::ensure_tag_in(&tx, &tag_name).map_err(|_| DATA_ERROR)?
                } else {
                    let found = mail_tags::find_tag(&tx, &tag_name)
                        .map_err(|_| DATA_ERROR)?
                        .ok_or(
                            "Tag does not exist. Create it first or set createIfMissing=true.",
                        )?;
                    (found, false)
                };
                let related_ids =
                    resolve_scoped_related_ids(&tx, self.account.as_deref(), &requested_ids)?;
                for id in &related_ids {
                    let mut mail = Store::mail_in(&tx, id).map_err(|_| DATA_ERROR)?;
                    tx.execute(
                        "DELETE FROM plugin_tag_local_owned WHERE mail_id=?1 AND name=?2",
                        params![id, canonical],
                    )
                    .map_err(|_| DATA_ERROR)?;
                    mail.tags
                        .retain(|entry| !entry.eq_ignore_ascii_case(&canonical));
                    if enabled {
                        mail.tags.push(canonical.clone());
                    }
                    Store::update_mail_in(&tx, &mail).map_err(|_| DATA_ERROR)?;
                }
                tx.commit().map_err(|_| DATA_ERROR)?;
                Ok(json!({
                    "action": if enabled { "assign" } else { "unassign" },
                    "tag": canonical,
                    "created": created,
                    "mailIds": requested_ids,
                    "updatedCopies": related_ids.len()
                }))
            }
        }
    }

    fn file_mail_local(&self, args: FileLocalArgs) -> Result<Value> {
        let requested_ids = collect_mail_ids(None, &args.mail_ids)?;
        let folder = local_folders::validated_name(&args.folder)
            .map_err(|_| "Invalid local folder name.")?;
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| DATA_ERROR)?;
        let existing_folder = local_folders::find(&tx, &folder).map_err(|_| DATA_ERROR)?;
        let folder_exists = existing_folder.is_some()
            || local_folders::exists(&tx, &folder).map_err(|_| DATA_ERROR)?;
        let (canonical_folder, folder_created) = if let Some(existing) = existing_folder {
            (existing, false)
        } else if folder_exists {
            (folder, false)
        } else if args.create_if_missing {
            tx.execute("INSERT INTO local_folders(name) VALUES(?1)", [&folder])
                .map_err(|_| DATA_ERROR)?;
            (folder, true)
        } else {
            return Err(
                "Local folder does not exist. Set createIfMissing=true to create it.".into(),
            );
        };
        let related_ids = resolve_scoped_related_ids(&tx, self.account.as_deref(), &requested_ids)?;
        for id in &related_ids {
            let mut mail = Store::mail_in(&tx, id).map_err(|_| DATA_ERROR)?;
            match args.mode {
                FileMode::Copy => {
                    local_folders::copy_mail_in(
                        &tx,
                        &mail.id,
                        &mail.local_folder,
                        &canonical_folder,
                    )
                    .map_err(|_| DATA_ERROR)?;
                }
                FileMode::Move => {
                    local_folders::move_mail_in(
                        &tx,
                        &mail.id,
                        &mail.local_folder,
                        &canonical_folder,
                    )
                    .map_err(|_| DATA_ERROR)?;
                    mail.local_folder = canonical_folder.clone();
                    Store::update_mail_in(&tx, &mail).map_err(|_| DATA_ERROR)?;
                }
            }
        }
        tx.commit().map_err(|_| DATA_ERROR)?;
        Ok(json!({
            "folder": canonical_folder,
            "folderCreated": folder_created,
            "mode": match args.mode { FileMode::Move => "move", FileMode::Copy => "copy" },
            "mailIds": requested_ids,
            "updatedCopies": related_ids.len()
        }))
    }

    fn create_draft(&self, args: DraftArgs) -> Result<Value> {
        if args.body.chars().count() > BODY_BYTES || args.body.contains('\0') {
            return Err("Invalid draft body.".into());
        }
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| DATA_ERROR)?;
        let reply_mail = if let Some(ref reply_id) = args.reply_to_mail_id {
            if !valid_id(reply_id) {
                return Err("Invalid replyToMailId.".into());
            }
            let raw: String = tx
                .query_row(
                    "SELECT data FROM readable_listing WHERE id=?1 AND (?2 IS NULL OR account_id=?2)",
                    params![reply_id, self.account],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|_| DATA_ERROR)?
                .ok_or(MAIL_NOT_FOUND)?;
            Some(serde_json::from_str::<Mail>(&raw).map_err(|_| DATA_ERROR)?)
        } else {
            None
        };
        let account_id = match (args.account_id, reply_mail.as_ref()) {
            (Some(id), _) => {
                self.account_scope(Some(&id))?;
                id
            }
            (None, Some(reply)) => {
                self.account_scope(Some(&reply.account_id))?;
                reply.account_id.clone()
            }
            (None, None) => {
                return Err("Provide accountId (or replyToMailId to use its account).".into());
            }
        };
        let account_row: Option<(bool, String)> = tx
            .query_row(
                "SELECT json_extract(data,'$.enabled'), json_extract(data,'$.email') FROM accounts WHERE id=?1",
                [&account_id],
                |row| Ok((row.get(0)?, row.get(1)?)),
            )
            .optional()
            .map_err(|_| DATA_ERROR)?;
        let Some((true, account_email)) = account_row else {
            return Err("Choose an enabled account for the draft.".into());
        };
        let subject = match args.subject {
            Some(subject) => subject,
            None => match reply_mail.as_ref() {
                Some(reply) => reply_subject(&reply.subject),
                None => return Err("Provide a draft subject.".into()),
            },
        };
        if subject.chars().count() > 512 || subject.contains(['\r', '\n', '\0']) {
            return Err("Invalid draft subject or body.".into());
        }
        let (default_to, default_cc, in_reply_to, references, reply_anchor_id) =
            if let Some(reply) = reply_mail.as_ref() {
                let (to_list, cc_list) = derive_reply_recipients(
                    &self.store.root,
                    reply,
                    &account_email,
                    args.reply_all,
                );
                let mut refs = reply.references.clone();
                if !reply.message_id.is_empty() && !refs.iter().any(|r| r == &reply.message_id) {
                    refs.push(reply.message_id.clone());
                }
                (
                    to_list,
                    cc_list,
                    reply.message_id.clone(),
                    refs,
                    reply.id.clone(),
                )
            } else {
                (
                    Vec::new(),
                    Vec::new(),
                    String::new(),
                    Vec::new(),
                    String::new(),
                )
            };
        let to_values = if args.to.is_empty() {
            default_to
        } else {
            args.to
        };
        let cc_values = if args.cc.is_empty() && args.reply_all {
            default_cc
        } else {
            args.cc
        };
        let draft = Compose {
            id: format!("mcp-{}", args.request_id),
            account_id,
            to: addresses(to_values)?,
            cc: addresses(cc_values)?,
            bcc: addresses(args.bcc)?,
            subject,
            body: args.body,
            format: "plain".into(),
            in_reply_to,
            reply_anchor_id,
            references,
            ..Compose::default()
        };
        let data = serde_json::to_string(&draft).map_err(|_| DATA_ERROR)?;
        let created = insert_draft(&tx, &draft.id, &data)?;
        tx.commit().map_err(|_| DATA_ERROR)?;
        Ok(json!({
            "draftId": draft.id,
            "created": created,
            "to": draft.to,
            "cc": draft.cc,
            "subject": draft.subject,
            "inReplyTo": draft.in_reply_to
        }))
    }

    fn update_draft(&self, args: UpdateDraftArgs) -> Result<Value> {
        if !valid_id(&args.draft_id) {
            return Err("Invalid draftId.".into());
        }
        if args.to.is_none()
            && args.cc.is_none()
            && args.bcc.is_none()
            && args.subject.is_none()
            && args.body.is_none()
        {
            return Err("Provide at least one field to update.".into());
        }
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| DATA_ERROR)?;
        let raw: String = tx
            .query_row(
                "SELECT data FROM drafts WHERE id=?1",
                [&args.draft_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| DATA_ERROR)?
            .ok_or(DRAFT_NOT_FOUND)?;
        let mut draft: Compose = serde_json::from_str(&raw).map_err(|_| DATA_ERROR)?;
        if self
            .account
            .as_deref()
            .is_some_and(|bound| bound != draft.account_id)
        {
            return Err(DRAFT_NOT_FOUND.into());
        }
        ensure_draft_unlocked(
            &tx,
            &draft.id,
            "This draft is locked in the outbox. Manage it from Anser's Outbox.",
        )?;
        if let Some(to) = args.to {
            draft.to = addresses(to)?;
        }
        if let Some(cc) = args.cc {
            draft.cc = addresses(cc)?;
        }
        if let Some(bcc) = args.bcc {
            draft.bcc = addresses(bcc)?;
        }
        if let Some(subject) = args.subject {
            if subject.chars().count() > 512 || subject.contains(['\r', '\n', '\0']) {
                return Err("Invalid draft subject.".into());
            }
            draft.subject = subject;
        }
        if let Some(body) = args.body {
            if body.chars().count() > BODY_BYTES || body.contains('\0') {
                return Err("Invalid draft body.".into());
            }
            draft.body = body;
            if draft.format.is_empty() || draft.format == "plain" {
                draft.format = "plain".into();
                draft.html.clear();
            }
        }
        let data = serde_json::to_string(&draft).map_err(|_| DATA_ERROR)?;
        tx.execute(
            "UPDATE drafts SET data=?2 WHERE id=?1",
            params![draft.id, data],
        )
        .map_err(|_| DATA_ERROR)?;
        tx.commit().map_err(|_| DATA_ERROR)?;
        Ok(json!({
            "draftId": draft.id,
            "updated": true,
            "to": draft.to,
            "cc": draft.cc,
            "bcc": draft.bcc,
            "subject": draft.subject
        }))
    }

    fn delete_draft(&self, args: DraftIdArgs) -> Result<Value> {
        if !valid_id(&args.draft_id) {
            return Err("Invalid draftId.".into());
        }
        let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(|_| DATA_ERROR)?;
        let raw: String = tx
            .query_row(
                "SELECT data FROM drafts WHERE id=?1",
                [&args.draft_id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| DATA_ERROR)?
            .ok_or(DRAFT_NOT_FOUND)?;
        let draft: Compose = serde_json::from_str(&raw).map_err(|_| DATA_ERROR)?;
        if self
            .account
            .as_deref()
            .is_some_and(|bound| bound != draft.account_id)
        {
            return Err(DRAFT_NOT_FOUND.into());
        }
        ensure_draft_unlocked(
            &tx,
            &draft.id,
            "This draft is locked in the outbox. Manage it from Anser's Outbox.",
        )?;
        tx.execute("DELETE FROM drafts WHERE id=?1", [&draft.id])
            .map_err(|_| DATA_ERROR)?;
        let _ = tx.execute(
            "DELETE FROM compose_sessions WHERE draft_id=?1",
            [&draft.id],
        );
        tx.commit().map_err(|_| DATA_ERROR)?;
        Ok(json!({ "draftId": draft.id, "deleted": true }))
    }

    fn unsubscribe_mail(&self, args: MailArgs) -> Result<Value> {
        if !valid_id(&args.mail_id) {
            return Err("Invalid mailId.".into());
        }
        // Same scoped lookup as other mail tools: unknown and cross-account
        // messages are refused with one message, leaking no existence.
        let raw: String = self
            .store
            .db()
            .map_err(|_| DATA_ERROR)?
            .query_row(
                "SELECT data FROM readable_listing WHERE id=?1 AND (?2 IS NULL OR account_id=?2)",
                params![args.mail_id, self.account],
                |row| row.get(0),
            )
            .optional()
            .map_err(|_| DATA_ERROR)?
            .ok_or(MAIL_NOT_FOUND)?;
        let mail: Mail = serde_json::from_str(&raw).map_err(|_| DATA_ERROR)?;
        let original = archive::read_raw(&self.store.root, &mail.hash)
            .map_err(|_| "Original archive is unavailable; unsubscribe headers cannot be read.")?;
        let info = crate::unsubscribe::parse(&original);
        if info.https_url.is_none() && info.mailto.is_none() {
            return Err("Message has no List-Unsubscribe headers.".into());
        }
        // The stdio process does not initialize the desktop proxy/keychain;
        // this request needs no credentials and runs direct in that session.
        let (proxy, proxy_password) =
            crate::proxy::current().map_err(|_| "Network proxy configuration is unavailable.")?;
        let client = crate::network::unsubscribe_http_client(proxy.as_ref(), &proxy_password)
            .map_err(|e| format!("Unsubscribe failed: {e}"))?;
        let transport = crate::network::unsubscribe_http_transport(client);
        let outcome = crate::network::unsubscribe_with(&transport, &info)
            .map_err(|e| format!("Unsubscribe failed: {e}"))?;
        // URLs may carry tokens: log host + status only.
        let host = crate::unsubscribe::host(info.https_url.as_deref().unwrap_or(""));
        self.store.log_diagnostic(
            "INFO",
            "unsubscribe",
            &format!("host={host} status={}", outcome.status),
        );
        let message = match outcome.status.as_str() {
            "unsubscribed" => "One-click unsubscribe request accepted by the sender's server.",
            "manual" => "This message does not advertise one-click unsubscribe. Open httpsUrl in a browser to unsubscribe manually; no request was sent.",
            _ => "Only a mailto unsubscribe address is available. Use create_draft to compose an unsubscribe email for manual sending; no request was sent.",
        };
        Ok(json!({
            "mailId": mail.id,
            "status": outcome.status,
            "httpsUrl": outcome.https_url,
            "mailto": outcome.mailto,
            "message": message
        }))
    }

    fn send_draft(&self, args: DraftIdArgs) -> Result<Value> {
        if !valid_id(&args.draft_id) {
            return Err("Invalid draftId.".into());
        }
        let compose = {
            let mut db = self.store.db().map_err(|_| DATA_ERROR)?;
            let tx = db
                .transaction_with_behavior(TransactionBehavior::Immediate)
                .map_err(|_| DATA_ERROR)?;
            let raw: String = tx
                .query_row(
                    "SELECT data FROM drafts WHERE id=?1",
                    [&args.draft_id],
                    |row| row.get(0),
                )
                .optional()
                .map_err(|_| DATA_ERROR)?
                .ok_or(DRAFT_NOT_FOUND)?;
            let compose: Compose = serde_json::from_str(&raw).map_err(|_| DATA_ERROR)?;
            if self
                .account
                .as_deref()
                .is_some_and(|bound| bound != compose.account_id)
            {
                return Err(DRAFT_NOT_FOUND.into());
            }
            ensure_draft_unlocked(
                &tx,
                &compose.id,
                "This draft already has a sending record; check Sent/Outbox in Anser before retrying.",
            )?;
            compose
        };
        // send() owns the draft/outbox lifecycle exactly like the desktop path,
        // including the duplicate guard that never auto-resends uncertain sends.
        let message = crate::network::send(&self.store, &compose)
            .map_err(|error| format!("Send failed: {}", send_error_text(&error)))?;
        Ok(json!({
            "draftId": compose.id,
            "status": "submitted",
            "message": message
        }))
    }
}

/// 跨进程竞态的败者撞 outbox 主键（真正的串行点）：把裸 UNIQUE 报错映射为
/// 与锁定谓词一致的友好文案，避免向 MCP 客户端泄露存储细节。
pub(crate) fn send_error_text(error: &str) -> String {
    if error.contains("UNIQUE constraint failed: outbox.id") {
        "This draft already has a sending record; check Sent/Outbox in Anser before retrying."
            .into()
    } else {
        error.to_string()
    }
}

fn local_folder_names(db: &Connection, account: Option<&str>) -> Result<Vec<String>> {
    if let Some(account) = account {
        let mut query = db
            .prepare(
                "SELECT DISTINCT f.folder FROM mail_local_folders f
                 JOIN readable_listing m ON m.id=f.mail_id
                 WHERE m.account_id=?1 ORDER BY f.folder COLLATE NOCASE, f.folder",
            )
            .map_err(|_| DATA_ERROR)?;
        let names = query
            .query_map([account], |row| row.get::<_, String>(0))
            .map_err(|_| DATA_ERROR)?;
        names
            .collect::<rusqlite::Result<Vec<_>>>()
            .map_err(|_| DATA_ERROR.into())
    } else {
        local_folders::merged_names(db).map_err(|_| DATA_ERROR.into())
    }
}

fn collect_mail_ids(single: Option<&str>, batch: &[String]) -> Result<Vec<String>> {
    let mut ids = Vec::new();
    let mut seen = HashSet::new();
    for id in single.into_iter().chain(batch.iter().map(String::as_str)) {
        if !valid_id(id) {
            return Err("Invalid mailId.".into());
        }
        if seen.insert(id.to_owned()) {
            ids.push(id.to_owned());
        }
    }
    if ids.is_empty() || ids.len() > MAX_BATCH_IDS {
        return Err("Provide 1 to 50 valid mail IDs.".into());
    }
    Ok(ids)
}

fn resolve_scoped_related_ids(
    tx: &Connection,
    account: Option<&str>,
    requested_ids: &[String],
) -> Result<Vec<String>> {
    let mut all_related = Vec::new();
    let mut seen = HashSet::new();
    for mail_id in requested_ids {
        let exists: bool = tx
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM readable_listing WHERE id=?1 AND (?2 IS NULL OR account_id=?2))",
                params![mail_id, account],
                |row| row.get(0),
            )
            .map_err(|_| DATA_ERROR)?;
        if !exists {
            return Err(MAIL_NOT_FOUND.into());
        }
        for related in Store::related_mail_ids(tx, mail_id).map_err(|_| DATA_ERROR)? {
            if seen.insert(related.clone()) {
                all_related.push(related);
            }
        }
    }
    Ok(all_related)
}

fn ensure_draft_unlocked(db: &Connection, id: &str, locked_error: &str) -> Result<()> {
    let locked: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM outbox WHERE id=?1 AND status IN ('scheduled','overdue','paused','sending','sent'))",
            [id],
            |row| row.get(0),
        )
        .map_err(|_| DATA_ERROR)?;
    if locked {
        return Err(locked_error.into());
    }
    Ok(())
}

fn reply_subject(subject: &str) -> String {
    let trimmed = subject.trim();
    let lower = trimmed.to_ascii_lowercase();
    if lower.starts_with("re:") || trimmed.starts_with("回复:") || trimmed.starts_with("回复：")
    {
        trimmed.to_owned()
    } else if trimmed.is_empty() {
        "Re:".into()
    } else {
        format!("Re: {trimmed}")
    }
}

fn derive_reply_recipients(
    root: &std::path::Path,
    reply: &Mail,
    account_email: &str,
    reply_all: bool,
) -> (Vec<String>, Vec<String>) {
    let self_lower = account_email.trim().to_ascii_lowercase();
    let mut to = Vec::new();
    let mut seen = BTreeSet::new();
    let mut push_unique = |target: &mut Vec<String>, email: &str, exclude_self: bool| {
        let trimmed = email.trim();
        let lower = trimmed.to_ascii_lowercase();
        if trimmed.is_empty()
            || trimmed.parse::<lettre::Address>().is_err()
            || (exclude_self && lower == self_lower)
        {
            return;
        }
        if seen.insert(lower) {
            target.push(trimmed.to_owned());
        }
    };
    let mut reply_to_found = false;
    if reply.saved_locally {
        if let Ok(raw) = archive::read_raw(root, &reply.hash) {
            if let Ok((reply_to, _, _, _)) = archive::reply_addresses(&raw) {
                for addr in reply_to {
                    push_unique(&mut to, &addr.email, false);
                    reply_to_found = true;
                }
            }
        }
    }
    if !reply_to_found {
        for addr in archive::addresses(&reply.sender).unwrap_or_default() {
            push_unique(&mut to, &addr.email, false);
        }
    }
    let mut cc = Vec::new();
    if reply_all {
        for header in [&reply.recipients, &reply.cc] {
            for addr in archive::addresses(header).unwrap_or_default() {
                push_unique(&mut cc, &addr.email, true);
            }
        }
    }
    (to, cc)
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

fn valid_utf8_prefix(bytes: &[u8]) -> &str {
    match std::str::from_utf8(bytes) {
        Ok(text) => text,
        Err(error) => std::str::from_utf8(&bytes[..error.valid_up_to()]).unwrap_or_default(),
    }
}

fn truncate_utf8(text: &str, max_bytes: usize) -> (&str, bool) {
    if text.len() <= max_bytes {
        return (text, false);
    }
    let prefix = valid_utf8_prefix(&text.as_bytes()[..max_bytes]);
    (prefix, true)
}

fn insert_draft(db: &Connection, id: &str, data: &str) -> Result<bool> {
    let in_outbox = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM outbox WHERE id=?1)",
            [id],
            |row| row.get::<_, bool>(0),
        )
        .map_err(|_| DATA_ERROR)?;
    if in_outbox {
        return Err("This draft request already has a sending record.".into());
    }
    let inserted = db
        .execute(
            "INSERT INTO drafts(id,data) VALUES(?1,?2) ON CONFLICT(id) DO NOTHING",
            params![id, data],
        )
        .map_err(|_| DATA_ERROR)?;
    if inserted == 0 {
        let matches = db
            .query_row(
                "SELECT data=?2 FROM drafts WHERE id=?1",
                params![id, data],
                |row| row.get::<_, bool>(0),
            )
            .map_err(|_| DATA_ERROR)?;
        if !matches {
            return Err("This requestId belongs to a different or edited draft.".into());
        }
    }
    Ok(inserted == 1)
}

pub(crate) fn decode<T: DeserializeOwned>(arguments: &Value) -> Result<T> {
    // Serde can otherwise interpret an array as a struct's positional fields.
    if !arguments.is_object() {
        return Err("Tool arguments must be a JSON object.".into());
    }
    T::deserialize(arguments)
        .map_err(|_| "Invalid tool arguments. Check the tool's input schema.".into())
}

pub(super) fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 512 && !id.chars().any(char::is_control)
}

fn addresses(values: Vec<String>) -> Result<String> {
    if values.len() > 50
        || values.iter().any(|value| {
            value.len() > 320
                || value.chars().any(char::is_control)
                || value.contains([',', ';'])
                || value.parse::<lettre::Address>().is_err()
        })
    {
        return Err("Use up to 50 valid email addresses per recipient field.".into());
    }
    Ok(values.join(", "))
}

fn summary(mail: &Mail) -> Value {
    let excerpt = |value: &str| value.chars().take(640).collect::<String>();
    json!({
        "id": mail.id,
        "accountId": mail.account_id,
        "subject": excerpt(&mail.subject),
        "sender": excerpt(&mail.sender),
        "recipients": excerpt(&mail.recipients),
        "preview": excerpt(&mail.preview),
        "date": mail.date,
        "read": mail.is_read,
        "starred": mail.starred,
        "trashed": mail.trashed,
        "hasAttachments": mail.attachment_metadata_known.then_some(mail.has_attachments),
        "savedLocally": mail.saved_locally,
        "localFolder": mail.local_folder,
        "sourceFolder": mail.source_folder,
        "tags": mail.tags,
        "remoteTags": mail.remote_tags
    })
}

fn detail_summary(mail: &Mail) -> Value {
    let excerpt = |value: &str| value.chars().take(640).collect::<String>();
    json!({
        "id": mail.id,
        "accountId": mail.account_id,
        "subject": excerpt(&mail.subject),
        "sender": excerpt(&mail.sender),
        "recipients": excerpt(&mail.recipients),
        "cc": excerpt(&mail.cc),
        "priority": mail.priority,
        "preview": excerpt(&mail.preview),
        "date": mail.date,
        "read": mail.is_read,
        "starred": mail.starred,
        "trashed": mail.trashed,
        "hasAttachments": mail.attachment_metadata_known.then_some(mail.has_attachments),
        "savedLocally": mail.saved_locally,
        "localFolder": mail.local_folder,
        "sourceFolder": mail.source_folder,
        "tags": mail.tags,
        "remoteTags": mail.remote_tags,
        "messageId": mail.message_id,
        "inReplyTo": mail.in_reply_to,
        "conversationId": mail.conversation_id,
        "conversationCount": mail.conversation_count
    })
}

fn draft_summary(draft: &Compose, locked: bool) -> Value {
    let excerpt = |value: &str, max: usize| value.chars().take(max).collect::<String>();
    let preview: String = draft
        .body
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(200)
        .collect();
    json!({
        "draftId": draft.id,
        "accountId": draft.account_id,
        "to": excerpt(&draft.to, 640),
        "cc": excerpt(&draft.cc, 640),
        "bcc": excerpt(&draft.bcc, 640),
        "subject": excerpt(&draft.subject, 512),
        "bodyPreview": preview,
        "format": draft.format,
        "inReplyTo": draft.in_reply_to,
        "attachmentCount": draft.attachments.len() + draft.forward_files.iter().filter(|f| f.included).count(),
        "lockedInOutbox": locked
    })
}
