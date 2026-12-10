use crate::{
    models::{err, Result},
    store::Store,
    AppState,
};
use chrono::{DateTime, Local, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};

#[path = "mcp/workbench.rs"]
pub(crate) mod mcp;

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkItem {
    id: String,
    revision: u64,
    title: String,
    status: String,
    priority: String,
    project: String,
    date: String,
    time: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    reminder_minutes: Option<u16>,
    #[serde(default)]
    end_date: String,
    #[serde(default)]
    important: bool,
    #[serde(default)]
    urgent: bool,
    checklist: Vec<Check>,
    mail_id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    mail_subject: String,
    notes: String,
}

#[derive(Clone, Deserialize, Serialize)]
struct Check {
    text: String,
    done: bool,
}

pub(crate) fn initialize(db: &rusqlite::Connection) -> Result<()> {
    // Work item properties live in JSON. Remove only the retired effort keys,
    // preserving revisions and any unrelated properties from older records.
    db.execute(
        "UPDATE work_items SET data=json_remove(data,'$.estimatedMinutes','$.actualMinutes')
         WHERE json_valid(data) AND
         (json_type(data,'$.estimatedMinutes') IS NOT NULL OR
          json_type(data,'$.actualMinutes') IS NOT NULL)",
        [],
    )
    .map_err(err)?;
    db.execute_batch("CREATE TABLE IF NOT EXISTS work_projects(id TEXT PRIMARY KEY, revision INTEGER NOT NULL, name TEXT NOT NULL UNIQUE)").map_err(err)?;
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS work_item_reminders(
            item_id TEXT PRIMARY KEY, armed_at INTEGER NOT NULL, delivered INTEGER NOT NULL DEFAULT 0
        );
        CREATE INDEX IF NOT EXISTS work_item_reminders_pending
            ON work_item_reminders(item_id) WHERE delivered=0;",
    )
    .map_err(err)?;
    let names: Vec<String> = db.prepare("SELECT DISTINCT json_extract(data,'$.project') FROM work_items WHERE json_valid(data) AND COALESCE(json_extract(data,'$.project'),'') != ''")
        .map_err(err)?.query_map([], |row| row.get(0)).map_err(err)?.collect::<std::result::Result<_, _>>().map_err(err)?;
    for name in names {
        db.execute(
            "INSERT OR IGNORE INTO work_projects(id,revision,name) VALUES (?1,1,?2)",
            params![uuid::Uuid::new_v4().to_string(), name],
        )
        .map_err(err)?;
    }
    Ok(())
}

#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkProject {
    id: String,
    revision: u64,
    name: String,
}

#[derive(Serialize)]
pub struct WorkbenchData {
    projects: Vec<WorkProject>,
    items: Vec<WorkItem>,
}

fn projects(db: &rusqlite::Connection) -> Result<Vec<WorkProject>> {
    let mut statement = db
        .prepare("SELECT id,revision,name FROM work_projects ORDER BY name,id")
        .map_err(err)?;
    let rows = statement
        .query_map([], |row| {
            Ok(WorkProject {
                id: row.get(0)?,
                revision: row.get(1)?,
                name: row.get(2)?,
            })
        })
        .map_err(err)?;
    rows.collect::<std::result::Result<_, _>>().map_err(err)
}

fn items(db: &rusqlite::Connection) -> Result<Vec<WorkItem>> {
    let mut statement = db
        .prepare(
            "SELECT w.data,COALESCE(json_extract(m.data,'$.subject'),'')
             FROM work_items w
             LEFT JOIN message_listing m ON m.id=json_extract(w.data,'$.mailId')
             ORDER BY w.work_date DESC,
                      COALESCE(json_extract(w.data,'$.time'),'') DESC,
                      w.id",
        )
        .map_err(err)?;
    let rows = statement
        .query_map([], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })
        .map_err(err)?;
    rows.map(|row| {
        let (data, subject) = row.map_err(err)?;
        let mut item: WorkItem = serde_json::from_str(&data).map_err(err)?;
        item.mail_subject = subject;
        Ok(item)
    })
    .collect()
}

fn mail_subject(db: &rusqlite::Connection, mail_id: &str) -> Result<String> {
    if mail_id.is_empty() {
        return Ok(String::new());
    }
    Ok(db
        .query_row(
            "SELECT COALESCE(json_extract(data,'$.subject'),'') FROM message_listing WHERE id=?1",
            [mail_id],
            |row| row.get(0),
        )
        .optional()
        .map_err(err)?
        .unwrap_or_default())
}

#[tauri::command]
pub async fn list_work_projects(state: tauri::State<'_, AppState>) -> Result<Vec<WorkProject>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || projects(&*store.db()?))
        .await
        .map_err(err)?
}

fn change_project(store: &Store, mut project: WorkProject, delete: bool) -> Result<WorkbenchData> {
    change_project_with(store, &mut project, delete, |db, _| {
        Ok(WorkbenchData {
            projects: projects(db)?,
            items: items(db)?,
        })
    })
}

fn change_project_with<T>(
    store: &Store,
    project: &mut WorkProject,
    delete: bool,
    finish: impl FnOnce(&rusqlite::Connection, &WorkProject) -> Result<T>,
) -> Result<T> {
    project.name = project.name.trim().to_owned();
    if uuid::Uuid::parse_str(&project.id).is_err()
        || (!delete && (project.name.is_empty() || project.name.chars().count() > 80))
    {
        return Err("项目名称无效".into());
    }
    let mut db = store.db()?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    let existing: Option<(u64, String)> = tx
        .query_row(
            "SELECT revision,name FROM work_projects WHERE id=?1",
            [&project.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(err)?;
    if existing.as_ref().map_or(0, |p| p.0) != project.revision || (delete && existing.is_none()) {
        return Err("项目已改动，请重新加载".into());
    }
    if !delete
        && projects(&tx)?
            .iter()
            .any(|p| p.id != project.id && p.name.to_lowercase() == project.name.to_lowercase())
    {
        return Err("已存在同名项目".into());
    }
    if let Some((_, previous)) = existing {
        if delete || previous != project.name {
            // Update only the project property and revision, preserving unknown JSON fields.
            tx.execute("UPDATE work_items SET revision=revision+1, data=json_set(data,'$.project',?1,'$.revision',revision+1) WHERE json_extract(data,'$.project')=?2", params![if delete { "" } else { &project.name }, previous]).map_err(err)?;
        }
    }
    if delete {
        tx.execute("DELETE FROM work_projects WHERE id=?1", [&project.id])
            .map_err(err)?;
    } else {
        project.revision += 1;
        tx.execute("INSERT INTO work_projects(id,revision,name) VALUES (?1,?2,?3) ON CONFLICT(id) DO UPDATE SET revision=excluded.revision,name=excluded.name", params![project.id, project.revision, project.name]).map_err(err)?;
    }
    let data = finish(&tx, project)?;
    tx.commit().map_err(err)?;
    Ok(data)
}

#[tauri::command]
pub async fn save_work_project(
    state: tauri::State<'_, AppState>,
    project: WorkProject,
) -> Result<WorkbenchData> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || change_project(&store, project, false))
        .await
        .map_err(err)?
}

#[tauri::command]
pub async fn delete_work_project(
    state: tauri::State<'_, AppState>,
    id: String,
    revision: u64,
) -> Result<WorkbenchData> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || {
        change_project(
            &store,
            WorkProject {
                id,
                revision,
                name: String::new(),
            },
            true,
        )
    })
    .await
    .map_err(err)?
}

fn validate(item: &WorkItem) -> Result<()> {
    if uuid::Uuid::parse_str(&item.id).is_err()
        || item.title.trim().is_empty()
        || item.title.len() > 800
        || item.project.len() > 320
        || item.notes.len() > 16_000
        || item.mail_id.len() > 256
        || item.checklist.len() > 50
        || item
            .checklist
            .iter()
            .any(|check| check.text.trim().is_empty() || check.text.len() > 800)
        || !matches!(item.status.as_str(), "todo" | "doing" | "waiting" | "done")
        || !matches!(item.priority.as_str(), "low" | "normal" | "high")
        || item.reminder_minutes.is_some_and(|minutes| {
            item.time.is_empty() || !matches!(minutes, 0 | 1 | 5 | 10 | 15 | 30 | 60)
        })
        || !NaiveDate::parse_from_str(&item.date, "%Y-%m-%d")
            .is_ok_and(|d| d.to_string() == item.date)
        || (!item.end_date.is_empty()
            && (item.end_date < item.date
                || !NaiveDate::parse_from_str(&item.end_date, "%Y-%m-%d")
                    .is_ok_and(|d| d.to_string() == item.end_date)))
        || (!item.time.is_empty()
            && !NaiveTime::parse_from_str(&item.time, "%H:%M")
                .is_ok_and(|t| t.format("%H:%M").to_string() == item.time))
    {
        return Err("工作事项字段无效".into());
    }
    Ok(())
}

#[tauri::command]
pub async fn list_work_items(state: tauri::State<'_, AppState>) -> Result<Vec<WorkItem>> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || list(&store))
        .await
        .map_err(err)?
}

fn list(store: &Store) -> Result<Vec<WorkItem>> {
    let db = store.db()?;
    items(&db)
}

#[tauri::command]
pub async fn save_work_item(
    state: tauri::State<'_, AppState>,
    #[cfg_attr(not(target_os = "macos"), allow(unused_variables))] app: tauri::AppHandle,
    item: WorkItem,
) -> Result<WorkItem> {
    let store = state.store.clone();
    let (item, newly_enabled) =
        tauri::async_runtime::spawn_blocking(move || save_at(&store, item, Utc::now()))
            .await
            .map_err(err)??;
    #[cfg(target_os = "macos")]
    if newly_enabled {
        let _ = app.run_on_main_thread(crate::notification_open::request_permission);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = newly_enabled;
    Ok(item)
}

fn save_at(store: &Store, mut item: WorkItem, now: DateTime<Utc>) -> Result<(WorkItem, bool)> {
    validate(&item)?;
    let mut db = store.db()?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    let existing: Option<(u64, String)> = tx
        .query_row(
            "SELECT revision,data FROM work_items WHERE id=?1",
            [&item.id],
            |row| Ok((row.get(0)?, row.get(1)?)),
        )
        .optional()
        .map_err(err)?;
    if existing.as_ref().map_or(0, |(revision, _)| *revision) != item.revision {
        return Err("事项已改动，请重新加载".into());
    }
    let previous: Option<WorkItem> = existing
        .map(|(_, data)| serde_json::from_str(&data).map_err(err))
        .transpose()?;
    let previously_enabled = previous
        .as_ref()
        .is_some_and(|old| old.reminder_minutes.is_some());
    if item.reminder_minutes.is_none() {
        if previously_enabled {
            tx.execute(
                "DELETE FROM work_item_reminders WHERE item_id=?1",
                [&item.id],
            )
            .map_err(err)?;
        }
    } else if previous.as_ref().is_none_or(|old| {
        old.date != item.date
            || old.time != item.time
            || old.reminder_minutes != item.reminder_minutes
    }) {
        tx.execute(
            "INSERT INTO work_item_reminders(item_id,armed_at) VALUES (?1,?2)
             ON CONFLICT(item_id) DO UPDATE SET armed_at=excluded.armed_at,delivered=0",
            params![item.id, now.timestamp_millis()],
        )
        .map_err(err)?;
    } else if previous.as_ref().is_some_and(|old| old.status == "done") && item.status != "done" {
        tx.execute(
            "UPDATE work_item_reminders SET armed_at=?2 WHERE item_id=?1 AND delivered=0",
            params![item.id, now.timestamp_millis()],
        )
        .map_err(err)?;
    }
    if previous.is_none() {
        let count: u32 = tx
            .query_row("SELECT COUNT(*) FROM work_items", [], |row| row.get(0))
            .map_err(err)?;
        if count >= 5000 {
            return Err("工作事项已达到本机数量上限".into());
        }
    }
    if !item.project.is_empty() {
        tx.execute(
            "INSERT OR IGNORE INTO work_projects(id,revision,name) VALUES (?1,1,?2)",
            params![uuid::Uuid::new_v4().to_string(), item.project],
        )
        .map_err(err)?;
    }
    item.revision += 1;
    item.mail_subject.clear();
    let data = serde_json::to_string(&item).map_err(err)?;
    tx.execute("INSERT INTO work_items (id,revision,work_date,data) VALUES (?1,?2,?3,?4) ON CONFLICT(id) DO UPDATE SET revision=excluded.revision,work_date=excluded.work_date,data=excluded.data", params![item.id, item.revision, item.date, data]).map_err(err)?;
    item.mail_subject = mail_subject(&tx, &item.mail_id)?;
    tx.commit().map_err(err)?;
    let newly_enabled = item.reminder_minutes.is_some() && !previously_enabled;
    Ok((item, newly_enabled))
}

#[tauri::command]
pub async fn delete_work_item(
    state: tauri::State<'_, AppState>,
    id: String,
    revision: u64,
) -> Result<()> {
    let store = state.store.clone();
    tauri::async_runtime::spawn_blocking(move || delete(&store, &id, revision))
        .await
        .map_err(err)?
}

fn delete(store: &Store, id: &str, revision: u64) -> Result<()> {
    let mut db = store.db()?;
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    if tx
        .execute(
            "DELETE FROM work_items WHERE id=?1 AND revision=?2",
            params![id, revision],
        )
        .map_err(err)?
        != 1
    {
        return Err("事项已改动，请重新加载".into());
    }
    tx.execute("DELETE FROM work_item_reminders WHERE item_id=?1", [id])
        .map_err(err)?;
    tx.commit().map_err(err)
}

fn reminder_due(item: &WorkItem, timezone: &impl TimeZone) -> Option<DateTime<Utc>> {
    let date = NaiveDate::parse_from_str(&item.date, "%Y-%m-%d").ok()?;
    let time = NaiveTime::parse_from_str(&item.time, "%H:%M").ok()?;
    let minutes = TimeDelta::minutes(i64::from(item.reminder_minutes?));
    let start = timezone
        .from_local_datetime(&date.and_time(time))
        .earliest()?;
    start.to_utc().checked_sub_signed(minutes)
}

fn claim_due_reminders(store: &Store, now: DateTime<Utc>) -> Result<Vec<WorkItem>> {
    let mut db = store.db()?;
    let local_date = now.with_timezone(&Local).date_naive();
    let earliest = now - TimeDelta::minutes(2);
    let candidates = {
        let mut query = db
            .prepare(
                "SELECT w.data,r.armed_at
             FROM work_item_reminders r JOIN work_items w ON w.id=r.item_id
             WHERE r.delivered=0 AND w.work_date BETWEEN ?1 AND ?2
             AND json_extract(w.data,'$.status')!='done'",
            )
            .map_err(err)?;
        let rows = query
            .query_map(
                params![
                    (local_date - chrono::Days::new(1)).to_string(),
                    (local_date + chrono::Days::new(1)).to_string()
                ],
                |row| Ok((row.get::<_, String>(0)?, row.get::<_, i64>(1)?)),
            )
            .map_err(err)?;
        rows.collect::<std::result::Result<Vec<_>, _>>()
            .map_err(err)?
    };
    let mut due_items = Vec::new();
    for (data, armed_at) in candidates {
        let item: WorkItem = serde_json::from_str(&data).map_err(err)?;
        let Some(due) = reminder_due(&item, &Local) else {
            continue;
        };
        if due <= now && due > earliest && due.timestamp_millis() >= armed_at {
            due_items.push((item, armed_at));
        }
    }
    let mut claimed = Vec::new();
    if due_items.is_empty() {
        return Ok(claimed);
    }
    let tx = db
        .transaction_with_behavior(rusqlite::TransactionBehavior::Immediate)
        .map_err(err)?;
    for (item, armed_at) in due_items {
        // The editor may have saved, completed or deleted the item after the read above.
        if tx
            .execute(
                "UPDATE work_item_reminders SET delivered=1
             WHERE item_id=?1 AND delivered=0 AND armed_at=?2
             AND EXISTS(SELECT 1 FROM work_items WHERE id=?1 AND revision=?3)",
                params![item.id, armed_at, item.revision],
            )
            .map_err(err)?
            == 1
        {
            claimed.push(item);
        }
    }
    tx.commit().map_err(err)?;
    Ok(claimed)
}

pub(crate) fn start_reminders(store: Store, app: tauri::AppHandle) {
    std::thread::spawn(move || loop {
        match claim_due_reminders(&store, Utc::now()) {
            Ok(items) if !items.is_empty() => {
                let language = store
                    .interface_language()
                    .unwrap_or_else(|_| crate::interface_language::default_language().into());
                let title =
                    crate::interface_language::text(&language, "notification.workReminder.title");
                for item in items {
                    let body = format!("{} · {}", item.time, item.title);
                    if let Err(error) = crate::notifications::show(&app, title, &body) {
                        let _ = store.log(&format!("工作台系统通知失败：{error}"));
                    }
                }
            }
            Ok(_) => {}
            Err(error) => {
                let _ = store.log(&format!("检查工作台提醒失败：{error}"));
            }
        }
        std::thread::sleep(std::time::Duration::from_secs(15));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn save(store: &Store, item: WorkItem) -> Result<WorkItem> {
        save_at(store, item, Utc::now()).map(|(item, _)| item)
    }

    fn reminder_item(minutes: u16) -> WorkItem {
        serde_json::from_value(serde_json::json!({
            "id": uuid::Uuid::new_v4().to_string(), "revision": 0, "title": "Review",
            "status": "todo", "priority": "normal", "project": "",
            "date": "2026-11-29", "time": "00:00", "reminderMinutes": minutes,
            "checklist": [], "mailId": "", "notes": ""
        }))
        .unwrap()
    }

    #[test]
    fn reminders_cross_midnight_and_are_claimed_once_across_restarts() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().to_owned()).unwrap();
        let item = reminder_item(15);
        let due = reminder_due(&item, &Local).unwrap();
        assert_eq!(
            due.with_timezone(&Local)
                .format("%Y-%m-%d %H:%M")
                .to_string(),
            "2026-11-28 23:45"
        );
        let (mut saved, enabled) = save_at(&store, item, due - TimeDelta::minutes(10)).unwrap();
        assert!(enabled);
        assert!(claim_due_reminders(&store, due - TimeDelta::seconds(1))
            .unwrap()
            .is_empty());
        assert_eq!(claim_due_reminders(&store, due).unwrap()[0].id, saved.id);
        saved.title = "Updated after notification".into();
        assert!(
            !save_at(&store, saved, due + TimeDelta::seconds(1))
                .unwrap()
                .1
        );
        drop(store);
        let store = Store::new(tmp.path().to_owned()).unwrap();
        assert!(claim_due_reminders(&store, due + TimeDelta::seconds(2))
            .unwrap()
            .is_empty());
    }

    #[test]
    fn reminders_follow_rescheduling_completion_and_deletion() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().to_owned()).unwrap();
        let item = reminder_item(0);
        let original_due = reminder_due(&item, &Local).unwrap();
        let now = original_due - TimeDelta::minutes(25);
        let (mut item, _) = save_at(&store, item, now).unwrap();
        item.time = "00:30".into();
        let due = reminder_due(&item, &Local).unwrap();
        let (mut item, _) = save_at(&store, item, now).unwrap();
        assert!(claim_due_reminders(&store, original_due)
            .unwrap()
            .is_empty());
        item.status = "done".into();
        let (mut item, _) = save_at(&store, item, now).unwrap();
        assert!(claim_due_reminders(&store, due).unwrap().is_empty());
        item.status = "todo".into();
        let (item, _) = save_at(&store, item, due + TimeDelta::seconds(1)).unwrap();
        assert!(claim_due_reminders(&store, due + TimeDelta::seconds(2))
            .unwrap()
            .is_empty());
        assert!(delete(&store, &item.id, item.revision - 1).is_err());
        delete(&store, &item.id, item.revision).unwrap();
        let count: i64 = store
            .db()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM work_item_reminders", [], |row| {
                row.get(0)
            })
            .unwrap();
        assert_eq!(count, 0);
    }

    #[test]
    fn reminders_skip_old_schedule_and_can_be_disabled() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().to_owned()).unwrap();
        let item = reminder_item(5);
        let due = reminder_due(&item, &Local).unwrap();
        let (mut item, _) = save_at(&store, item, due - TimeDelta::minutes(1)).unwrap();
        assert!(claim_due_reminders(&store, due + TimeDelta::minutes(3))
            .unwrap()
            .is_empty());
        item.reminder_minutes = None;
        item.time.clear();
        let (mut item, _) = save_at(&store, item, due - TimeDelta::seconds(1)).unwrap();
        assert!(claim_due_reminders(&store, due).unwrap().is_empty());
        item.reminder_minutes = Some(0);
        assert!(validate(&item).is_err());
    }

    #[test]
    fn removes_legacy_effort_fields_without_changing_work_records() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().to_owned()).unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let legacy = serde_json::json!({
            "id": id, "revision": 7, "title": "Delivery review", "status": "doing",
            "priority": "high", "project": "Anser", "date": "2026-11-16", "time": "09:30",
            "estimatedMinutes": 120, "actualMinutes": 45,
            "checklist": [{"text": "Confirm scope", "done": true}],
            "mailId": "source-mail", "notes": "Keep the original decision", "futureField": "keep"
        });
        store
            .db()
            .unwrap()
            .execute(
                "INSERT INTO work_items VALUES (?1,7,'2026-11-16',?2)",
                params![id, legacy.to_string()],
            )
            .unwrap();
        drop(store);

        let mut expected = legacy;
        expected.as_object_mut().unwrap().remove("estimatedMinutes");
        expected.as_object_mut().unwrap().remove("actualMinutes");
        for _ in 0..2 {
            let store = Store::new(tmp.path().to_owned()).unwrap();
            let (revision, date, data): (u64, String, String) = store
                .db()
                .unwrap()
                .query_row(
                    "SELECT revision,work_date,data FROM work_items WHERE id=?1",
                    [&id],
                    |row| Ok((row.get(0)?, row.get(1)?, row.get(2)?)),
                )
                .unwrap();
            assert_eq!(revision, 7);
            assert_eq!(date, "2026-11-16");
            assert_eq!(
                serde_json::from_str::<serde_json::Value>(&data).unwrap(),
                expected
            );
        }
        let store = Store::new(tmp.path().to_owned()).unwrap();
        let mut item = list(&store).unwrap().pop().unwrap();
        assert_eq!(item.revision, 7);
        item.notes = "Updated without effort fields".into();
        let saved = serde_json::to_value(save(&store, item).unwrap()).unwrap();
        assert!(saved.get("estimatedMinutes").is_none());
        assert!(saved.get("actualMinutes").is_none());
    }

    #[test]
    fn project_changes_are_atomic_persistent_and_reject_stale_edits() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().to_owned()).unwrap();
        let item: WorkItem = serde_json::from_value(serde_json::json!({
            "id": uuid::Uuid::new_v4().to_string(), "revision": 0, "title": "Review", "status": "todo", "priority": "normal",
            "project": "Legacy project", "date": "2026-11-15", "time": "00:00", "endDate": "2026-11-17",
            "checklist": [{"text":"Keep subtask","done":true}], "mailId": "source", "notes": "Keep notes"
        })).unwrap();
        let saved = save(&store, item).unwrap();
        let project = projects(&store.db().unwrap()).unwrap().pop().unwrap();
        assert_eq!(project.name, "Legacy project");
        let mut renamed = project.clone();
        renamed.name = "Renamed project".into();
        let data = change_project(&store, renamed.clone(), false).unwrap();
        assert_eq!(data.items[0].project, "Renamed project");
        assert_eq!(data.items[0].revision, saved.revision + 1);
        assert_eq!(data.items[0].time, "00:00");
        assert_eq!(data.items[0].end_date, "2026-11-17");
        assert!(data.items[0].checklist[0].done);
        assert_eq!(data.items[0].mail_id, "source");
        assert!(save(&store, saved).is_err());
        assert!(change_project(&store, renamed, false).is_err());
        assert!(change_project(
            &store,
            WorkProject {
                id: uuid::Uuid::new_v4().to_string(),
                revision: 0,
                name: "RENAMED PROJECT".into()
            },
            false
        )
        .is_err());
        let stale = data.items[0].clone();
        let data = change_project(&store, data.projects[0].clone(), true).unwrap();
        assert!(data.projects.is_empty());
        assert_eq!(data.items.len(), 1);
        assert_eq!(data.items[0].project, "");
        assert_eq!(data.items[0].revision, stale.revision + 1);
        assert!(save(&store, stale).is_err());
        drop(store);
        let store = Store::new(tmp.path().to_owned()).unwrap();
        assert!(projects(&store.db().unwrap()).unwrap().is_empty());
        assert_eq!(list(&store).unwrap()[0].notes, "Keep notes");
        let empty = WorkProject {
            id: uuid::Uuid::new_v4().to_string(),
            revision: 0,
            name: "Empty project".into(),
        };
        change_project(&store, empty, false).unwrap();
        drop(store);
        let store = Store::new(tmp.path().to_owned()).unwrap();
        assert_eq!(
            projects(&store.db().unwrap()).unwrap()[0].name,
            "Empty project"
        );
    }

    #[test]
    fn persists_across_reopen_and_rejects_stale_updates() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().to_owned()).unwrap();
        let id = uuid::Uuid::new_v4().to_string();
        let item = serde_json::json!({
            "id": id, "revision": 0, "title": "Review", "status": "todo", "priority": "normal",
            "project": "Anser", "date": "2026-11-14", "time": "09:30", "estimatedMinutes": 30,
            "actualMinutes": 0, "checklist": [], "mailId": "", "notes": ""
        });
        assert_eq!(
            save(&store, serde_json::from_value(item.clone()).unwrap())
                .unwrap()
                .revision,
            1
        );
        assert!(save(&store, serde_json::from_value(item).unwrap()).is_err());
        drop(store);
        let store = Store::new(tmp.path().to_owned()).unwrap();
        let mut found = list(&store).unwrap();
        assert_eq!(found.len(), 1);
        let mut item = found.pop().unwrap();
        assert_eq!(item.id, id);
        assert_eq!(item.time, "09:30");
        assert!(!item.important && !item.urgent && item.end_date.is_empty());
        item.end_date = "2026-11-13".into();
        assert!(validate(&item).is_err());
        item.end_date = "2026-11-16".into();
        item.urgent = true;
        assert!(save(&store, item).unwrap().urgent);
        let mut item = list(&store).unwrap().pop().unwrap();
        item.date = "2026-02-30".into();
        assert!(save(&store, item).is_err());
    }

    #[test]
    fn lists_newest_first_and_resolves_mail_subjects_without_persisting_them() {
        let tmp = tempfile::tempdir().unwrap();
        let store = Store::new(tmp.path().to_owned()).unwrap();
        let mail_id = "linked-mail";
        store
            .db()
            .unwrap()
            .execute(
                "INSERT INTO messages(id,account_id,hash,data) VALUES (?1,?2,?3,?4)",
                params![
                    mail_id,
                    "account",
                    "linked-hash",
                    serde_json::json!({ "subject": "Project materials" }).to_string()
                ],
            )
            .unwrap();
        for (title, date, time, linked_mail) in [
            ("Earlier", "2026-11-17", "09:00", ""),
            ("Later", "2026-11-17", "14:00", mail_id),
            ("Previous day", "2026-11-16", "17:00", ""),
        ] {
            let item = serde_json::json!({
                "id": uuid::Uuid::new_v4().to_string(),
                "revision": 0,
                "title": title,
                "status": "todo",
                "priority": "normal",
                "project": "",
                "date": date,
                "time": time,
                "checklist": [],
                "mailId": linked_mail,
                "notes": ""
            });
            save(&store, serde_json::from_value(item).unwrap()).unwrap();
        }

        let listed = list(&store).unwrap();
        assert_eq!(
            listed
                .iter()
                .map(|item| item.title.as_str())
                .collect::<Vec<_>>(),
            ["Later", "Earlier", "Previous day"]
        );
        assert_eq!(listed[0].mail_subject, "Project materials");

        let mut linked = listed[0].clone();
        linked.notes = "Keep the subject visible".into();
        let saved = save(&store, linked).unwrap();
        assert_eq!(saved.mail_subject, "Project materials");
        let persisted: String = store
            .db()
            .unwrap()
            .query_row(
                "SELECT data FROM work_items WHERE id=?1",
                [&saved.id],
                |row| row.get(0),
            )
            .unwrap();
        assert!(!persisted.contains("mailSubject"));
    }
}
