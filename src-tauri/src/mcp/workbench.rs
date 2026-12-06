use super::{change_project_with, projects, save_at, Check, WorkItem, WorkProject};
use crate::{
    mcp::tools::{decode, DATA_ERROR},
    models::Result,
    store::Store,
};
use chrono::{NaiveDate, Utc};
use rusqlite::{named_params, OptionalExtension};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

const STATUSES: [&str; 4] = ["todo", "doing", "waiting", "done"];
const PRIORITIES: [&str; 3] = ["low", "normal", "high"];
const PAGE_SIZE: u32 = 20;
const MAX_PAGE_SIZE: u32 = 50;

#[derive(Clone, Copy)]
enum Tool {
    Projects,
    List,
    Get,
    Report,
    Save,
    SaveProject,
    DeleteItem,
    DeleteProject,
}

const TOOLS: [Tool; 8] = [
    Tool::Projects,
    Tool::List,
    Tool::Get,
    Tool::Report,
    Tool::Save,
    Tool::SaveProject,
    Tool::DeleteItem,
    Tool::DeleteProject,
];

impl Tool {
    fn name(self) -> &'static str {
        match self {
            Self::Projects => "list_work_projects",
            Self::List => "list_work_items",
            Self::Get => "get_work_item",
            Self::Report => "get_work_report",
            Self::Save => "save_work_item",
            Self::SaveProject => "save_work_project",
            Self::DeleteItem => "delete_work_item",
            Self::DeleteProject => "delete_work_project",
        }
    }

    fn writes(self) -> bool {
        matches!(
            self,
            Self::Save | Self::SaveProject | Self::DeleteItem | Self::DeleteProject
        )
    }

    fn definition(self) -> Value {
        let id = json!({"type": "string", "format": "uuid"});
        let revision = json!({"type": "integer", "minimum": 0});
        let date = json!({"type": "string", "format": "date"});
        let project = json!({"type": "string", "maxLength": 80});
        let status = json!({"type": "string", "enum": STATUSES});
        let limit = json!({"type": "integer", "minimum": 1, "maximum": MAX_PAGE_SIZE, "default": PAGE_SIZE});
        let offset = json!({"type": "integer", "minimum": 0, "default": 0});
        let mail_id = json!({"type": "string", "maxLength": 256});
        let (description, properties, required) = match self {
            Self::Projects => (
                "List Anser Workbench projects with their IDs and revisions.",
                json!({}), json!([]),
            ),
            Self::List => (
                "List Workbench item summaries. Date filters include multi-day items overlapping the requested days. Pass nextOffset as offset for the next page.",
                json!({
                    "dateFrom": date, "dateTo": date, "project": project, "status": status,
                    "important": {"type": "boolean"}, "urgent": {"type": "boolean"},
                    "mailId": mail_id, "limit": limit, "offset": offset
                }), json!([]),
            ),
            Self::Get => (
                "Read a Workbench item's full details, including its notes, checklist and revision.",
                json!({"id": id}), json!(["id"]),
            ),
            Self::Report => (
                "Read a dated Workbench report page and totals for the whole period. The same start-date rule as the desktop report applies. Use get_work_item for full notes and subtasks.",
                json!({"dateFrom": date, "dateTo": date, "project": project, "limit": limit, "offset": offset}),
                json!(["dateFrom", "dateTo"]),
            ),
            Self::Save => (
                "Create or patch a Workbench item. For creation supply a new UUID, revision 0, title and date. For edits use the current revision. Omitted fields are preserved. Checklist updates replace the checklist and reconcile the parent status.",
                json!({
                    "id": id, "revision": revision, "title": {"type": "string"}, "date": date,
                    "endDate": {"type": "string", "description": "YYYY-MM-DD or an empty string to clear."},
                    "time": {"type": "string", "description": "Local HH:MM or an empty string for all day."},
                    "status": status, "priority": {"type": "string", "enum": PRIORITIES},
                    "project": project, "important": {"type": "boolean"}, "urgent": {"type": "boolean"},
                    "reminderMinutes": {"type": "integer", "enum": [-1, 0, 1, 5, 10, 15, 30, 60], "description": "-1 clears the reminder. 0 reminds at the scheduled time."},
                    "checklist": {"type": "array", "maxItems": 50, "items": {
                        "type": "object", "properties": {"text": {"type": "string"}, "done": {"type": "boolean"}},
                        "required": ["text", "done"], "additionalProperties": false
                    }},
                    "mailId": mail_id, "notes": {"type": "string"}
                }),
                json!(["id", "revision"]),
            ),
            Self::DeleteItem | Self::DeleteProject => (
                if matches!(self, Self::DeleteItem) {
                    "Delete a Workbench item, its checklist and reminders using its current revision. Linked mail is preserved."
                } else {
                    "Delete a Workbench project using its current revision. Its items are kept and become unassigned."
                },
                json!({"id": id, "revision": revision}), json!(["id", "revision"]),
            ),
            Self::SaveProject => (
                "Create or rename a Workbench project. Use a new UUID and revision 0 to create, or the current ID and revision to rename. A rename updates linked items.",
                json!({"id": id, "revision": revision, "name": project}), json!(["id", "revision", "name"]),
            ),
        };
        json!({
            "name": self.name(), "description": description,
            "inputSchema": {"type": "object", "properties": properties, "required": required, "additionalProperties": false},
            "annotations": {"readOnlyHint": !self.writes(), "destructiveHint": matches!(self, Self::DeleteItem | Self::DeleteProject), "openWorldHint": false}
        })
    }
}

pub(crate) fn definitions(writable: bool) -> impl Iterator<Item = Value> {
    TOOLS
        .into_iter()
        .filter(move |tool| writable || !tool.writes())
        .map(Tool::definition)
}

pub(crate) fn call(
    store: &Store,
    writable: bool,
    name: &str,
    args: &Value,
) -> Option<Result<Value>> {
    let tool = TOOLS
        .into_iter()
        .find(|tool| name == tool.name() && (writable || !tool.writes()))?;
    Some(run(tool, store, args))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Empty {}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ItemId {
    id: Uuid,
}

#[derive(Default, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
struct ListArgs {
    date_from: Option<String>,
    date_to: Option<String>,
    project: Option<String>,
    status: Option<String>,
    important: Option<bool>,
    urgent: Option<bool>,
    mail_id: Option<String>,
    limit: Option<u32>,
    offset: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ReportArgs {
    date_from: String,
    date_to: String,
    project: Option<String>,
    limit: Option<u32>,
    #[serde(default)]
    offset: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct ItemPatch {
    id: Uuid,
    revision: u64,
    title: Option<String>,
    date: Option<String>,
    end_date: Option<String>,
    time: Option<String>,
    status: Option<String>,
    priority: Option<String>,
    project: Option<String>,
    important: Option<bool>,
    urgent: Option<bool>,
    reminder_minutes: Option<i16>,
    checklist: Option<Vec<Check>>,
    mail_id: Option<String>,
    notes: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DeleteArgs {
    id: Uuid,
    revision: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProjectArgs {
    id: Uuid,
    revision: u64,
    name: String,
}

fn run(tool: Tool, store: &Store, args: &Value) -> Result<Value> {
    match tool {
        Tool::Projects => {
            let _: Empty = decode(args)?;
            let db = store.db().map_err(|_| DATA_ERROR)?;
            let projects = projects(&db).map_err(|_| DATA_ERROR)?;
            Ok(json!({"projects": projects}))
        }
        Tool::List => page(store, decode(args)?, false),
        Tool::Get => {
            let args: ItemId = decode(args)?;
            let db = store.db().map_err(|_| DATA_ERROR)?;
            let item = load_item(&db, &args.id.to_string())?.ok_or("Workbench item not found.")?;
            Ok(json!({"item": item}))
        }
        Tool::Report => {
            let args: ReportArgs = decode(args)?;
            page(
                store,
                ListArgs {
                    date_from: Some(args.date_from),
                    date_to: Some(args.date_to),
                    project: args.project,
                    limit: args.limit,
                    offset: args.offset,
                    ..ListArgs::default()
                },
                true,
            )
        }
        Tool::Save => save_item(store, decode(args)?),
        Tool::DeleteItem | Tool::DeleteProject => {
            let DeleteArgs { id, revision } = decode(args)?;
            let id = id.to_string();
            if matches!(tool, Tool::DeleteItem) {
                super::delete(store, &id, revision)
                    .map_err(|_| "Item could not be deleted. Check its ID and current revision.")?;
            } else {
                let mut project = WorkProject {
                    id: id.clone(),
                    revision,
                    name: String::new(),
                };
                change_project_with(store, &mut project, true, |_, _| Ok(())).map_err(|_| {
                    "Project could not be deleted. Check its ID and current revision."
                })?;
            }
            Ok(json!({"id": id, "deleted": true}))
        }
        Tool::SaveProject => {
            let args: ProjectArgs = decode(args)?;
            let mut project = WorkProject {
                id: args.id.to_string(),
                revision: args.revision,
                name: args.name,
            };
            change_project_with(store, &mut project, false, |_, saved| {
                Ok(json!({"project": saved}))
            })
            .map_err(|_| "Project could not be saved. Check its name and current revision.".into())
        }
    }
}

fn load_item(db: &rusqlite::Connection, id: &str) -> Result<Option<WorkItem>> {
    let row: Option<(String, String)> = db
        .query_row(
            "SELECT w.data, COALESCE(json_extract(m.data,'$.subject'),'')
             FROM work_items w
             LEFT JOIN readable_listing m ON m.id=json_extract(w.data,'$.mailId')
             WHERE w.id=?1",
            [id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(|_| DATA_ERROR)?;
    let Some((data, subject)) = row else {
        return Ok(None);
    };
    let mut item: WorkItem = serde_json::from_str(&data).map_err(|_| DATA_ERROR)?;
    item.mail_subject = subject;
    Ok(Some(item))
}

fn page(store: &Store, args: ListArgs, report: bool) -> Result<Value> {
    let limit = args.limit.unwrap_or(PAGE_SIZE);
    let valid_date = |value: &str| {
        NaiveDate::parse_from_str(value, "%Y-%m-%d").is_ok_and(|date| date.to_string() == value)
    };
    if !(1..=MAX_PAGE_SIZE).contains(&limit)
        || args.offset > 5000
        || args.date_from.as_deref().is_some_and(|d| !valid_date(d))
        || args.date_to.as_deref().is_some_and(|d| !valid_date(d))
        || matches!((&args.date_from, &args.date_to), (Some(from), Some(to)) if from > to)
        || args
            .status
            .as_deref()
            .is_some_and(|s| !STATUSES.contains(&s))
        || args
            .project
            .as_deref()
            .is_some_and(|p| p.chars().count() > 80)
        || args.mail_id.as_deref().is_some_and(|id| id.len() > 256)
    {
        return Err("Invalid Workbench filters, date range or page size.".into());
    }
    let filtered = "
        WITH matching AS (
            SELECT id, work_date, data FROM work_items
            WHERE (:to IS NULL OR work_date<=:to)
              AND (:from IS NULL OR CASE WHEN :report THEN work_date ELSE
                   COALESCE(NULLIF(json_extract(data,'$.endDate'),''),work_date) END>=:from)
              AND (:project IS NULL OR json_extract(data,'$.project')=:project)
              AND (:status IS NULL OR json_extract(data,'$.status')=:status)
              AND (:important IS NULL OR COALESCE(json_extract(data,'$.important'),0)=:important)
              AND (:urgent IS NULL OR COALESCE(json_extract(data,'$.urgent'),0)=:urgent)
              AND (:mail IS NULL OR json_extract(data,'$.mailId')=:mail)
        )";
    let mut db = store.db().map_err(|_| DATA_ERROR)?;
    let tx = db.transaction().map_err(|_| DATA_ERROR)?;
    let bind = named_params! {
        ":from": args.date_from, ":to": args.date_to, ":report": report,
        ":project": args.project, ":status": args.status, ":important": args.important,
        ":urgent": args.urgent, ":mail": args.mail_id,
    };
    let (total, done): (u32, u32) = tx.query_row(
        &format!("{filtered} SELECT COUNT(*), COUNT(CASE WHEN json_extract(data,'$.status')='done' THEN 1 END) FROM matching"),
        bind, |row| Ok((row.get(0)?, row.get(1)?)),
    ).map_err(|_| DATA_ERROR)?;
    let sql = format!("{filtered} SELECT data FROM matching
        ORDER BY work_date DESC, COALESCE(json_extract(data,'$.time'),'') DESC, id LIMIT :limit OFFSET :offset");
    let mut query = tx.prepare(&sql).map_err(|_| DATA_ERROR)?;
    let mut bind = bind.to_vec();
    bind.extend([
        (":limit", &limit as &dyn rusqlite::ToSql),
        (":offset", &args.offset),
    ]);
    let items = query.query_map(bind.as_slice(), |row| row.get::<_, String>(0)).map_err(|_| DATA_ERROR)?
        .map(|row| {
            let item: WorkItem = serde_json::from_str(&row.map_err(|_| DATA_ERROR)?).map_err(|_| DATA_ERROR)?;
            Ok::<_, String>(json!({
                "id": item.id, "revision": item.revision, "title": item.title, "project": item.project,
                "date": item.date, "endDate": item.end_date, "time": item.time, "status": item.status,
                "priority": item.priority, "important": item.important, "urgent": item.urgent,
                "mailId": item.mail_id, "reminderMinutes": item.reminder_minutes,
                "checklistTotal": item.checklist.len(),
                "checklistDone": item.checklist.iter().filter(|entry| entry.done).count()
            }))
        }).collect::<Result<Vec<_>>>()?;
    let next = args.offset + items.len() as u32;
    Ok(json!({
        "dateFrom": args.date_from, "dateTo": args.date_to,
        "items": items, "total": total, "done": done, "nextOffset": (next < total).then_some(next)
    }))
}

fn save_item(store: &Store, patch: ItemPatch) -> Result<Value> {
    let id = patch.id.to_string();
    let db = store.db().map_err(|_| DATA_ERROR)?;
    let current = load_item(&db, &id)?;
    if current.as_ref().map_or(0, |item| item.revision) != patch.revision {
        return Err("Workbench item changed. Read its current revision before editing.".into());
    }
    let mut item = current.unwrap_or_else(|| WorkItem {
        id,
        revision: 0,
        title: String::new(),
        date: String::new(),
        status: "todo".into(),
        priority: "normal".into(),
        project: String::new(),
        time: String::new(),
        reminder_minutes: None,
        end_date: String::new(),
        important: false,
        urgent: false,
        checklist: Vec::new(),
        mail_id: String::new(),
        mail_subject: String::new(),
        notes: String::new(),
    });
    if let Some(mail_id) = patch.mail_id {
        item.mail_subject = if mail_id.is_empty() {
            String::new()
        } else {
            db.query_row(
                "SELECT COALESCE(json_extract(data,'$.subject'),'') FROM readable_listing WHERE id=?1",
                [&mail_id],
                |row| row.get(0),
            ).optional().map_err(|_| DATA_ERROR)?.ok_or("The email to link is unavailable.")?
        };
        item.mail_id = mail_id;
    }
    drop(db);
    item.title = patch
        .title
        .map_or(item.title, |title| title.trim().to_owned());
    if let Some(project) = patch.project {
        let project = project.trim();
        if project.chars().count() > 80 {
            return Err("Workbench project names can have up to 80 characters.".into());
        }
        item.project = project.into();
    }
    item.date = patch.date.unwrap_or(item.date);
    item.end_date = patch.end_date.unwrap_or(item.end_date);
    item.time = patch.time.unwrap_or(item.time);
    item.notes = patch.notes.unwrap_or(item.notes);
    item.priority = patch.priority.unwrap_or(item.priority);
    item.important = patch.important.unwrap_or(item.important);
    item.urgent = patch.urgent.unwrap_or(item.urgent);
    item.reminder_minutes = match patch.reminder_minutes {
        Some(-1) => None,
        Some(value) => Some(u16::try_from(value).map_err(|_| "Invalid reminderMinutes.")?),
        None if item.time.is_empty() => None,
        None => item.reminder_minutes,
    };
    if let Some(status) = patch.status {
        if !STATUSES.contains(&status.as_str()) {
            return Err("Invalid Workbench status.".into());
        }
        if item.status != status {
            item.status = status;
            for entry in &mut item.checklist {
                entry.done = item.status == "done";
            }
        }
    }
    if let Some(checklist) = patch.checklist {
        item.checklist = checklist;
        if !item.checklist.is_empty() {
            if item.checklist.iter().all(|entry| entry.done) {
                item.status = "done".into();
            } else if item.status == "done" {
                item.status = "todo".into();
            }
        }
    }
    if super::validate(&item).is_err() {
        return Err(
            "Invalid Workbench item fields. A title and date are required for new items.".into(),
        );
    }
    let subject = std::mem::take(&mut item.mail_subject);
    let (mut saved, _) = save_at(store, item, Utc::now())
        .map_err(|_| "Workbench item could not be saved. Check its latest revision and fields.")?;
    saved.mail_subject = subject;
    Ok(json!({"item": saved}))
}
