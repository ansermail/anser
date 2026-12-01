//! One-time schema migration for tag data created before external providers.
use super::Result;
use crate::models::err;
use rusqlite::{params, Connection};

const MIGRATION: &str = "legacy-web-tags-v2";
const ID: &str = "io.github.ansermail.netease-tags";

pub(super) fn migrate(db: &Connection) -> Result<()> {
    db.execute_batch("CREATE TABLE IF NOT EXISTS plugin_storage_migrations(name TEXT PRIMARY KEY)")
        .map_err(err)?;
    let applied: bool = db
        .query_row(
            "SELECT EXISTS(SELECT 1 FROM plugin_storage_migrations WHERE name=?1)",
            [MIGRATION],
            |row| row.get(0),
        )
        .map_err(err)?;
    if applied {
        return Ok(());
    }
    let legacy: bool = db.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_schema WHERE type='table' AND name='netease_remote_tags')",
        [], |row| row.get(0),
    ).map_err(err)?;
    if !legacy {
        return Ok(());
    }
    let tx = db.unchecked_transaction().map_err(err)?;
    tx.execute(
        "INSERT OR IGNORE INTO plugin_tag_catalog(plugin_id,account_id,tag_id,data)
        SELECT ?1,account_id,COALESCE(NULLIF(remote_id,''),name),
          json_object('name',name,'remoteId',COALESCE(NULLIF(remote_id,''),name),
              'color',color,'groupName',group_name,'groupPosition',group_position,
              'isSystem',json(CASE WHEN is_system THEN 'true' ELSE 'false' END),
              'isHidden',json(CASE WHEN is_hidden THEN 'true' ELSE 'false' END),'position',position)
        FROM netease_remote_tags",
        [ID],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT OR IGNORE INTO plugin_tag_links(plugin_id,account_id,mail_id,tag_id)
        SELECT c.plugin_id,c.account_id,m.id,c.tag_id
        FROM messages m JOIN plugin_tag_catalog c ON c.plugin_id=?1 AND c.account_id=m.account_id
        WHERE CASE WHEN json_valid(m.data) THEN EXISTS(
            SELECT 1 FROM json_each(m.data,'$.remoteTags') j
            WHERE j.value=json_extract(c.data,'$.name') COLLATE NOCASE
        ) ELSE 0 END",
        [ID],
    )
    .map_err(err)?;
    tx.execute(
        "UPDATE messages SET data=json_remove(data,'$.remoteTags')
         WHERE CASE WHEN json_valid(data) THEN json_array_length(data,'$.remoteTags')>0 ELSE 0 END",
        [],
    )
    .map_err(err)?;
    tx.execute(
        "INSERT OR IGNORE INTO plugin_tag_local_options(plugin_id,enabled)
         SELECT ?1,1 FROM preferences WHERE key='sync'
         AND CASE WHEN json_valid(data) THEN json_extract(data,'$.neteaseTagLocalSync')=1 ELSE 0 END",
        [ID],
    )
    .map_err(err)?;
    // Old imported local tags are ordinary user tags after migration. Keep
    // their catalog, assignments and rule references independently of plugins.
    tx.execute(
        "INSERT INTO plugin_storage_migrations(name) VALUES(?1)",
        params![MIGRATION],
    )
    .map_err(err)?;
    tx.commit().map_err(err)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        store::Store,
        tests::{account, query, raw},
    };

    #[test]
    fn old_catalog_becomes_dormant_until_plugin_install_without_removing_local_tags() {
        let directory = tempfile::tempdir().unwrap();
        let store = Store::new(directory.path().to_path_buf()).unwrap();
        let fixture = account();
        store.save_account(&fixture).unwrap();
        store
            .ingest(&fixture, "INBOX", "legacy-tag", &raw(), false)
            .unwrap();
        let mail = store.snapshot(&query()).unwrap().messages.remove(0);
        store.create_mail_tag("Kept").unwrap();
        store.set_mail_tag(&mail.id, "Kept", true).unwrap();
        let db = store.db().unwrap();
        db.execute_batch(
            "CREATE TABLE netease_remote_tags(
            account_id TEXT, name TEXT, remote_id TEXT, color TEXT, group_name TEXT,
            group_position INTEGER, is_system INTEGER, is_hidden INTEGER, position INTEGER
        )",
        )
        .unwrap();
        db.execute(
            "INSERT INTO netease_remote_tags VALUES(?1,'Old','old','','',0,0,0,0)",
            [&fixture.id],
        )
        .unwrap();
        db.execute(
            "UPDATE messages SET data=json_set(data,'$.remoteTags',json('[\"Old\"]')) WHERE id=?1",
            [&mail.id],
        )
        .unwrap();
        db.execute(
            "INSERT INTO preferences(key,data) VALUES('sync','{\"neteaseTagLocalSync\":true}')",
            [],
        )
        .unwrap();
        db.execute(
            "INSERT INTO preferences(key,data) VALUES('interfaceLanguage','zh-CN')",
            [],
        )
        .unwrap();
        migrate(&db).unwrap();
        migrate(&db).unwrap();
        db.execute(
            "INSERT INTO desktop_plugin_runtime(id,generation,enabled,contribution)
             VALUES(?1,'fixture',1,'webTagProvider')",
            [ID],
        )
        .unwrap();
        db.execute(
            "UPDATE messages SET data=json_set(data,'$.remoteTags',json('[\"Old\"]')) WHERE id=?1",
            [&mail.id],
        )
        .unwrap();
        db.execute(
            "DELETE FROM plugin_storage_migrations WHERE name='hide-unconfirmed-web-tags'",
            [],
        )
        .unwrap();
        crate::plugins::tag_projection::repair_unconfirmed_visibility(&db).unwrap();
        db.execute(
            "INSERT INTO plugin_tag_accounts(plugin_id,account_id,data)
             VALUES(?1,?2,'{\"connected\":true,\"lastSync\":\"\"}')",
            params![ID, fixture.id],
        )
        .unwrap();
        crate::plugins::tag_projection::refresh(&db, ID).unwrap();
        crate::plugins::tag_projection::set_local(&db, ID, true).unwrap();
        let after = store.mail(&mail.id).unwrap();
        assert!(after.remote_tags.is_empty());
        assert_eq!(after.tags, ["Kept"]);
        assert!(crate::plugins::tag_projection::catalog(&db)
            .unwrap()
            .is_empty());
        assert!(crate::plugins::tag_projection::local_enabled(&db, ID).unwrap());
        let count: u32 = db
            .query_row("SELECT COUNT(*) FROM plugin_tag_links", [], |r| r.get(0))
            .unwrap();
        assert_eq!(count, 1);
    }
}
