use crate::{models::*, store::Store};
use rusqlite::{Connection, OptionalExtension, TransactionBehavior};

pub fn initialize(db: &Connection) -> Result<()> {
    db.execute_batch(
        "CREATE TABLE IF NOT EXISTS local_folders(
            name TEXT PRIMARY KEY COLLATE NOCASE
        );
        CREATE TABLE IF NOT EXISTS mail_local_folders(
            mail_id TEXT NOT NULL,
            folder TEXT NOT NULL COLLATE NOCASE,
            PRIMARY KEY(mail_id,folder)
        );
        CREATE INDEX IF NOT EXISTS mail_local_folders_folder
            ON mail_local_folders(folder,mail_id);
        CREATE TRIGGER IF NOT EXISTS local_folders_insert AFTER INSERT ON local_folders BEGIN
            UPDATE query_revision SET version=version+1;
        END;
        CREATE TRIGGER IF NOT EXISTS local_folders_update AFTER UPDATE ON local_folders BEGIN
            UPDATE query_revision SET version=version+1;
        END;
        CREATE TRIGGER IF NOT EXISTS local_folders_delete AFTER DELETE ON local_folders BEGIN
            UPDATE query_revision SET version=version+1;
        END;
        CREATE TRIGGER IF NOT EXISTS mail_local_folders_insert
            AFTER INSERT ON mail_local_folders BEGIN
            UPDATE query_revision SET version=version+1;
        END;
        CREATE TRIGGER IF NOT EXISTS mail_local_folders_update
            AFTER UPDATE ON mail_local_folders BEGIN
            UPDATE query_revision SET version=version+1;
        END;
        CREATE TRIGGER IF NOT EXISTS mail_local_folders_delete
            AFTER DELETE ON mail_local_folders BEGIN
            UPDATE query_revision SET version=version+1;
        END;
        CREATE TRIGGER IF NOT EXISTS mail_local_folders_message_insert
            AFTER INSERT ON messages BEGIN
            INSERT INTO mail_local_folders(mail_id,folder)
            SELECT NEW.id,json_extract(NEW.data,'$.localFolder')
            WHERE json_extract(NEW.data,'$.localFolder') IS NOT NULL
              AND json_extract(NEW.data,'$.localFolder')!=''
              AND json_extract(NEW.data,'$.localFolder')!='全部存档'
              AND NOT EXISTS(
                SELECT 1 FROM mail_local_folders
                WHERE mail_id=NEW.id
                  AND folder=json_extract(NEW.data,'$.localFolder')
              );
        END;
        CREATE TRIGGER IF NOT EXISTS mail_local_folders_message_update
            AFTER UPDATE OF data ON messages BEGIN
            INSERT INTO mail_local_folders(mail_id,folder)
            SELECT NEW.id,json_extract(NEW.data,'$.localFolder')
            WHERE json_extract(NEW.data,'$.localFolder') IS NOT NULL
              AND json_extract(NEW.data,'$.localFolder')!=''
              AND json_extract(NEW.data,'$.localFolder')!='全部存档'
              AND NOT EXISTS(
                SELECT 1 FROM mail_local_folders
                WHERE mail_id=NEW.id
                  AND folder=json_extract(NEW.data,'$.localFolder')
              );
        END;
        CREATE TRIGGER IF NOT EXISTS mail_local_folders_message_delete
            AFTER DELETE ON messages BEGIN
            DELETE FROM mail_local_folders WHERE mail_id=OLD.id;
        END;
        INSERT OR IGNORE INTO mail_local_folders(mail_id,folder)
        SELECT mail_id,local_folder FROM search_documents
        WHERE local_folder!='' AND local_folder!='全部存档';",
    )
    .map_err(err)
}

pub(crate) fn validated_name(value: &str) -> Result<String> {
    let name = value.trim();
    if name.is_empty() || name.chars().count() > 120 || name.chars().any(char::is_control) {
        return Err("请输入 1–120 个字符的本地文件夹名称".into());
    }
    if name == "全部存档" {
        return Err("不能修改或删除全部存档".into());
    }
    Ok(name.into())
}

fn catalog_names(db: &Connection) -> Result<Vec<String>> {
    let mut query = db
        .prepare("SELECT name FROM local_folders ORDER BY name COLLATE NOCASE,name")
        .map_err(err)?;
    let names = query
        .query_map([], |row| row.get(0))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(names)
}

pub(crate) fn merged_names(db: &Connection) -> Result<Vec<String>> {
    let mut names = catalog_names(db)?;
    let mut query = db
        .prepare(
            "SELECT local_folder AS name FROM search_documents
             WHERE local_folder!='全部存档'
             UNION
             SELECT folder AS name FROM mail_local_folders",
        )
        .map_err(err)?;
    for row in query
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(err)?
    {
        let name = row.map_err(err)?;
        if !names
            .iter()
            .any(|existing| existing.eq_ignore_ascii_case(&name))
        {
            names.push(name);
        }
    }
    names.sort_by(|left, right| {
        left.to_lowercase()
            .cmp(&right.to_lowercase())
            .then_with(|| left.cmp(right))
    });
    Ok(names)
}

pub(crate) fn find(db: &Connection, name: &str) -> Result<Option<String>> {
    db.query_row(
        "SELECT name FROM local_folders WHERE name=?1 COLLATE NOCASE",
        [name],
        |row| row.get(0),
    )
    .optional()
    .map_err(err)
}

pub(crate) fn exists(db: &Connection, name: &str) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM local_folders WHERE name=?1 COLLATE NOCASE)
            OR EXISTS(SELECT 1 FROM search_documents WHERE local_folder=?1 COLLATE NOCASE)
            OR EXISTS(SELECT 1 FROM mail_local_folders WHERE folder=?1 COLLATE NOCASE)",
        [name],
        |row| row.get(0),
    )
    .map_err(err)
}

pub(crate) fn has_messages(db: &Connection, name: &str) -> Result<bool> {
    db.query_row(
        "SELECT EXISTS(SELECT 1 FROM search_documents WHERE local_folder=?1 COLLATE NOCASE)
            OR EXISTS(SELECT 1 FROM mail_local_folders WHERE folder=?1 COLLATE NOCASE)",
        [name],
        |row| row.get(0),
    )
    .map_err(err)
}

pub(crate) fn memberships(db: &Connection, mail_id: &str) -> Result<Vec<String>> {
    let mut query = db
        .prepare(
            "SELECT folder FROM mail_local_folders
             WHERE mail_id=?1 ORDER BY folder COLLATE NOCASE,folder",
        )
        .map_err(err)?;
    let memberships = query
        .query_map([mail_id], |row| row.get(0))
        .map_err(err)?
        .collect::<std::result::Result<Vec<_>, _>>()
        .map_err(err)?;
    Ok(memberships)
}

pub(crate) fn copy_mail_in(
    db: &Connection,
    mail_id: &str,
    primary: &str,
    destination: &str,
) -> Result<bool> {
    let destination = validated_name(destination)?;
    let exists: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM mail_local_folders
             WHERE mail_id=?1 AND folder=?2 COLLATE NOCASE)",
            rusqlite::params![mail_id, destination],
            |row| row.get(0),
        )
        .map_err(err)?;
    if !primary.trim().is_empty() && primary != "全部存档" {
        db.execute(
            "INSERT OR IGNORE INTO mail_local_folders(mail_id,folder) VALUES(?1,?2)",
            rusqlite::params![mail_id, primary],
        )
        .map_err(err)?;
    }
    db.execute(
        "INSERT OR IGNORE INTO mail_local_folders(mail_id,folder) VALUES(?1,?2)",
        rusqlite::params![mail_id, destination],
    )
    .map_err(err)?;
    Ok(!exists)
}

pub(crate) fn move_mail_in(
    db: &Connection,
    mail_id: &str,
    primary: &str,
    destination: &str,
) -> Result<bool> {
    let destination = validated_name(destination)?;
    let changed =
        !primary.eq_ignore_ascii_case(&destination) || memberships(db, mail_id)?.len() != 1;
    db.execute("DELETE FROM mail_local_folders WHERE mail_id=?1", [mail_id])
        .map_err(err)?;
    db.execute(
        "INSERT INTO mail_local_folders(mail_id,folder) VALUES(?1,?2)",
        rusqlite::params![mail_id, destination],
    )
    .map_err(err)?;
    Ok(changed)
}

impl Store {
    pub fn create_local_folder(&self, name: &str) -> Result<String> {
        let name = validated_name(name)?;
        let mut db = self.db()?;
        let tx = db
            .transaction_with_behavior(TransactionBehavior::Immediate)
            .map_err(err)?;
        if exists(&tx, &name)? {
            return Err("已有同名本地文件夹".into());
        }
        tx.execute("INSERT INTO local_folders(name) VALUES(?1)", [&name])
            .map_err(|error| {
                if error.sqlite_error_code() == Some(rusqlite::ErrorCode::ConstraintViolation) {
                    "已有同名本地文件夹".into()
                } else {
                    err(error)
                }
            })?;
        tx.commit().map_err(err)?;
        Ok(name)
    }
}
