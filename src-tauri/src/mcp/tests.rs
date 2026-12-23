use super::*;
use crate::{
    archive,
    tests::{account, query, raw},
};
use rusqlite::params;

fn fixture() -> (tempfile::TempDir, Store, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().into()).unwrap();
    let a = account();
    let mut other = account();
    other.id = "other-account".into();
    other.email = "other@example.com".into();
    for account in [&a, &other] {
        store.save_account(account).unwrap();
        store
            .ingest(account, "INBOX", "7:12", &raw(), false)
            .unwrap();
    }
    let id = |account_id: &str| {
        store
            .snapshot(&crate::models::Query {
                account_id: account_id.into(),
                ..query()
            })
            .unwrap()
            .messages[0]
            .id
            .clone()
    };
    let ids = (id(&a.id), id(&other.id));
    (dir, store, ids.0, ids.1)
}

fn call(mailbox: &tools::Mailbox, name: &str, args: Value) -> Result<Value> {
    mailbox.call(name, Some(&args)).unwrap()
}

#[test]
fn handshake_and_stdio_keep_notifications_and_logs_off_stdout() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("missing");
    let mailbox = tools::Mailbox::new(Store::existing(root.clone(), false), None, false);
    let input = concat!(
        "{invalid\n",
        "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"server/discover\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/list\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":\"setup\",\"method\":\"initialize\",\"params\":{\"protocolVersion\":\"2025-06-18\",\"capabilities\":{},\"clientInfo\":{\"name\":\"test\",\"version\":\"1\"}}}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"notifications/initialized\"}\n",
        "{\"jsonrpc\":\"2.0\",\"method\":\"tools/call\",\"params\":{\"name\":\"list_accounts\"}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":3,\"method\":\"tools/list\"}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":4,\"method\":\"tools/call\",\"params\":{\"name\":\"create_draft\"}}\n",
        "{\"jsonrpc\":\"2.0\",\"id\":5,\"method\":\"tools/call\",\"params\":{\"name\":\"list_accounts\"}}\n",
    );
    let mut output = Vec::new();
    serve(input.as_bytes(), &mut output, &mailbox).unwrap();
    let replies: Vec<Value> = String::from_utf8(output)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect();
    assert_eq!(replies.len(), 7);
    assert_eq!(replies[0]["error"]["code"], -32700);
    assert_eq!(replies[1]["error"]["code"], -32601);
    assert_eq!(replies[2]["error"]["code"], -32000);
    assert_eq!(replies[3]["id"], "setup");
    assert_eq!(replies[3]["result"]["protocolVersion"], "2025-06-18");
    assert_eq!(replies[4]["result"]["tools"].as_array().unwrap().len(), 14);
    assert_eq!(replies[5]["error"]["code"], -32602);
    assert_eq!(replies[6]["result"]["isError"], true);
    assert!(!root.exists());
}

#[test]
fn read_only_connection_respects_scope_and_search_cursors() {
    let (dir, store, id, other_id) = fixture();
    let read_only = Store::existing(dir.path().into(), false);
    assert!(read_only
        .db()
        .unwrap()
        .execute("DELETE FROM accounts", [])
        .is_err());
    let all = tools::Mailbox::new(read_only.clone(), None, false);
    let first = call(
        &all,
        "search_mail",
        json!({"text": "invoice", "field": "body", "limit": 1}),
    )
    .unwrap();
    let second = call(
        &all,
        "search_mail",
        json!({
            "text": "invoice", "field": "body", "limit": 1, "cursor": first["nextCursor"]
        }),
    )
    .unwrap();
    assert_eq!(first["matched"], 2);
    assert_eq!(second["nextCursor"], Value::Null);
    assert_ne!(first["messages"][0]["id"], second["messages"][0]["id"]);
    assert!(call(
        &all,
        "search_mail",
        json!({
            "text": "different", "cursor": first["nextCursor"]
        })
    )
    .is_err());
    store.change_mail(&id, "star", "true").unwrap();
    let reset = call(
        &all,
        "search_mail",
        json!({
            "text": "invoice", "field": "body", "limit": 1, "cursor": first["nextCursor"]
        }),
    )
    .unwrap();
    assert_eq!(reset["reset"], true);

    let scoped = tools::Mailbox::new(read_only, Some(account().id), false);
    let accounts = call(&scoped, "list_accounts", json!({})).unwrap();
    assert_eq!(accounts["accounts"].as_array().unwrap().len(), 1);
    assert!(accounts["accounts"][0].get("incomingHost").is_none());
    assert!(call(
        &scoped,
        "search_mail",
        json!({"accountId": "other-account"})
    )
    .is_err());
    assert!(call(&scoped, "get_mail", json!({"mailId": other_id})).is_err());
    let mail = call(&scoped, "get_mail", json!({"mailId": id})).unwrap();
    assert!(mail["body"]
        .as_str()
        .unwrap()
        .contains("Please keep this invoice"));
    assert_eq!(mail["message"]["read"], false);
    assert!(mail["message"].get("hash").is_none());
    assert_eq!(store.mail(&id).unwrap().is_read, false);
}

#[test]
fn online_only_mail_has_no_indexed_body_and_body_caps_preserve_utf8() {
    let (dir, store, id, other_id) = fixture();
    let text = format!("a{}\0tail", "飞".repeat(9000));
    let db = store.db().unwrap();
    db.execute(
        "UPDATE messages SET data=json_set(data,'$.body',?2) WHERE id=?1",
        params![id, text],
    )
    .unwrap();
    db.execute(
        "UPDATE messages SET data=json_set(data,'$.savedLocally',json('false')) WHERE id=?1",
        [&other_id],
    )
    .unwrap();
    let read_only = tools::Mailbox::new(Store::existing(dir.path().into(), false), None, false);
    let mail = call(&read_only, "get_mail", json!({"mailId": id})).unwrap();
    assert_eq!(mail["bodyTruncated"], true);
    assert!(text.starts_with(mail["body"].as_str().unwrap()));
    assert!(mail["body"].as_str().unwrap().len() <= 24 * 1024);
    let remote = call(&read_only, "get_mail", json!({"mailId": other_id})).unwrap();
    assert_eq!(remote["body"], Value::Null);
    assert_eq!(remote["bodyTruncated"], false);
}

#[test]
fn writes_preserve_originals_and_use_the_desktop_flags_and_drafts() {
    let (dir, store, id, other_id) = fixture();
    let hash = store.mail(&id).unwrap().hash;
    let writable = tools::Mailbox::new(
        Store::existing(dir.path().into(), true),
        Some(account().id),
        true,
    );
    assert_eq!(writable.tools().len(), 18);
    assert!(writable.call("list_work_items", None).is_none());
    assert!(writable.call("save_work_item", None).is_none());
    assert!(call(
        &writable,
        "set_mail_flags",
        json!({"mailId": other_id, "read": true})
    )
    .is_err());
    assert!(call(
        &writable,
        "set_mail_flags",
        json!({"mailId": id, "trashed": true})
    )
    .is_err());
    let flags = call(
        &writable,
        "set_mail_flags",
        json!({"mailId": id, "read": true, "starred": true}),
    )
    .unwrap();
    assert_eq!(flags["updatedCopies"], 1);
    let changed = store.mail(&id).unwrap();
    assert!(changed.is_read && changed.starred);
    assert_eq!(store.server_operations().unwrap().pending, 2);
    assert_eq!(archive::read_raw(dir.path(), &hash).unwrap(), raw());

    let mut args = json!({
        "requestId": "a85ba9ba-8497-46d3-af38-76acceaee618",
        "accountId": account().id,
        "to": ["recipient@example.com"],
        "subject": "Draft for review",
        "body": "Fictional plain-text draft."
    });
    assert_eq!(
        call(&writable, "create_draft", args.clone()).unwrap()["created"],
        true
    );
    assert_eq!(
        call(&writable, "create_draft", args.clone()).unwrap()["created"],
        false
    );
    args["body"] = json!("Different body");
    assert!(call(&writable, "create_draft", args).is_err());
    let drafts = store.drafts().unwrap();
    assert_eq!(drafts.len(), 1);
    assert_eq!(drafts[0].body, "Fictional plain-text draft.");
    assert_eq!(drafts[0].format, "plain");
    assert!(store.open_compose_session(&drafts[0].id).is_ok());
    let outbox: u64 = store
        .db()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM outbox", [], |row| row.get(0))
        .unwrap();
    assert_eq!(outbox, 0);
}

#[test]
fn workbench_mcp_supports_linked_follow_ups_and_date_reports() {
    let (dir, _store, mail_id, _) = fixture();
    let writable = tools::Mailbox::new(Store::existing(dir.path().into(), true), None, true);
    let read_only = tools::Mailbox::new(Store::existing(dir.path().into(), false), None, false);
    assert_eq!(writable.tools().len(), 26);
    assert!(read_only.call("save_work_item", None).is_none());
    assert!(read_only.call("save_work_project", None).is_none());

    let project_id = "a85ba9ba-8497-46d3-af38-76acceaee618";
    let item_id = "70e84d91-4467-4bae-be37-15c51605606f";
    call(
        &writable,
        "save_work_project",
        json!({
            "id": project_id, "revision": 0, "name": "Handover"
        }),
    )
    .unwrap();
    let created = call(
        &writable,
        "save_work_item",
        json!({
            "id": item_id, "revision": 0, "title": "Confirm handover", "date": "2026-12-06",
            "endDate": "2026-12-08", "time": "10:30", "reminderMinutes": 15,
            "project": "Handover", "important": true, "mailId": mail_id,
            "notes": "Check the invoice.",
            "checklist": [{"text": "Review attachment", "done": false}]
        }),
    )
    .unwrap();
    assert_eq!(created["item"]["revision"], 1);
    assert_eq!(created["item"]["mailSubject"], "Project invoice");
    let calendar = call(
        &read_only,
        "list_work_items",
        json!({
            "dateFrom": "2026-12-07", "dateTo": "2026-12-07", "important": true, "mailId": mail_id
        }),
    )
    .unwrap();
    assert_eq!(calendar["total"], 1);
    let report = call(
        &read_only,
        "get_work_report",
        json!({
            "dateFrom": "2026-12-07", "dateTo": "2026-12-08"
        }),
    )
    .unwrap();
    assert_eq!(report["total"], 0);

    let completed = call(
        &writable,
        "save_work_item",
        json!({
            "id": item_id, "revision": 1, "checklist": [{"text": "Review attachment", "done": true}]
        }),
    )
    .unwrap();
    assert_eq!(completed["item"]["status"], "done");
    assert_eq!(completed["item"]["notes"], "Check the invoice.");
    assert!(call(
        &writable,
        "save_work_item",
        json!({
            "id": item_id, "revision": 1, "status": "todo"
        })
    )
    .is_err());
    call(
        &writable,
        "save_work_project",
        json!({
            "id": project_id, "revision": 1, "name": "December handover"
        }),
    )
    .unwrap();
    let item = call(&read_only, "get_work_item", json!({"id": item_id})).unwrap();
    assert_eq!(item["item"]["project"], "December handover");
    assert_eq!(item["item"]["revision"], 3);
    let report = call(
        &read_only,
        "get_work_report",
        json!({
            "dateFrom": "2026-12-06", "dateTo": "2026-12-08", "project": "December handover"
        }),
    )
    .unwrap();
    assert_eq!(report["done"], 1);
    assert_eq!(report["items"][0]["checklistDone"], 1);
    let reopened = call(
        &writable,
        "save_work_item",
        json!({
            "id": item_id, "revision": 3, "status": "todo", "time": ""
        }),
    )
    .unwrap();
    assert_eq!(reopened["item"]["checklist"][0]["done"], false);
    assert!(reopened["item"].get("reminderMinutes").is_none());
}

#[test]
fn workbench_mcp_delete_checks_scope_revision_and_preserves_mail_and_unassigned_items() {
    let (dir, _store, mail_id, _) = fixture();
    let writable = tools::Mailbox::new(Store::existing(dir.path().into(), true), None, true);
    let read_only = tools::Mailbox::new(Store::existing(dir.path().into(), false), None, false);
    let scoped = tools::Mailbox::new(
        Store::existing(dir.path().into(), true),
        Some(account().id),
        true,
    );
    for name in ["delete_work_item", "delete_work_project"] {
        let defs = writable.tools();
        let tool = defs.iter().find(|entry| entry["name"] == name).unwrap();
        assert_eq!(tool["annotations"]["destructiveHint"], true);
        for restricted in [&read_only, &scoped] {
            assert!(restricted.tools().iter().all(|entry| entry["name"] != name));
            assert!(restricted.call(name, None).is_none());
        }
    }
    let project = uuid::Uuid::new_v4();
    let item = uuid::Uuid::new_v4();
    call(
        &writable,
        "save_work_project",
        json!({"id":project,"revision":0,"name":"Review"}),
    )
    .unwrap();
    call(&writable, "save_work_item", json!({"id":item,"revision":0,"project":"Review","title":"Review draft","date":"2026-12-06","time":"11:00","reminderMinutes":5,"mailId":mail_id})).unwrap();
    assert!(call(
        &writable,
        "delete_work_project",
        json!({"id":project,"revision":0})
    )
    .is_err());
    assert_eq!(
        call(
            &writable,
            "delete_work_project",
            json!({"id":project,"revision":1})
        )
        .unwrap()["deleted"],
        true
    );
    let kept = call(&read_only, "get_work_item", json!({"id":item})).unwrap();
    assert_eq!(kept["item"]["project"], "");
    assert_eq!(kept["item"]["mailId"], mail_id);
    assert!(call(
        &writable,
        "delete_work_item",
        json!({"id":item,"revision":1})
    )
    .is_err());
    assert_eq!(
        call(
            &writable,
            "delete_work_item",
            json!({"id":item,"revision":kept["item"]["revision"]})
        )
        .unwrap()["deleted"],
        true
    );
    assert!(call(&read_only, "get_work_item", json!({"id":item})).is_err());
    assert!(call(&read_only, "get_mail", json!({"mailId":mail_id})).is_ok());
}

#[test]
fn conversation_attachments_overview_and_activity_read_safely() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::new(dir.path().into()).unwrap();
    let a = account();
    let mut other = account();
    other.id = "other-account".into();
    other.email = "other@example.com".into();
    store.save_account(&a).unwrap();
    store.save_account(&other).unwrap();

    let year = chrono::Local::now().format("%Y").to_string();
    let msg1 = format!(
        concat!(
            "From: Alice <alice@example.com>\r\n",
            "To: test@example.com, Bob <bob@example.com>\r\n",
            "Cc: Carol <carol@example.com>\r\n",
            "Subject: Launch checklist\r\n",
            "Date: Mon, 05 Jan {year} 09:00:00 +0000\r\n",
            "Message-ID: <launch-1@example.com>\r\n",
            "MIME-Version: 1.0\r\n",
            "Content-Type: multipart/mixed; boundary=\"bnd1\"\r\n",
            "\r\n",
            "--bnd1\r\n",
            "Content-Type: text/plain; charset=utf-8\r\n\r\n",
            "First turn body with checklist.\r\n",
            "--bnd1\r\n",
            "Content-Type: application/pdf; name=\"plan.pdf\"\r\n",
            "Content-Disposition: attachment; filename=\"plan.pdf\"\r\n",
            "Content-Transfer-Encoding: base64\r\n\r\n",
            "JVBERi0xLjQK\r\n",
            "--bnd1--\r\n"
        ),
        year = year
    );
    let msg2 = format!(
        concat!(
            "From: Bob <bob@example.com>\r\n",
            "To: Alice <alice@example.com>, test@example.com\r\n",
            "Subject: Re: Launch checklist\r\n",
            "Date: Mon, 05 Jan {year} 10:30:00 +0000\r\n",
            "Message-ID: <launch-2@example.com>\r\n",
            "In-Reply-To: <launch-1@example.com>\r\n",
            "References: <launch-1@example.com>\r\n\r\n",
            "Second turn confirms Friday release.\r\n"
        ),
        year = year
    );
    store
        .ingest(&a, "INBOX", "101", msg1.as_bytes(), false)
        .unwrap();
    store
        .ingest(&a, "INBOX", "102", msg2.as_bytes(), false)
        .unwrap();
    store.ingest(&other, "INBOX", "201", &raw(), false).unwrap();

    let all = tools::Mailbox::new(Store::existing(dir.path().into(), false), None, false);
    let scoped = tools::Mailbox::new(
        Store::existing(dir.path().into(), false),
        Some(a.id.clone()),
        false,
    );

    let with_attach = call(&scoped, "search_mail", json!({"attachmentsOnly": true})).unwrap();
    assert_eq!(with_attach["matched"], 1);
    let first_id = with_attach["messages"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let detail = call(&all, "get_mail", json!({"mailId": first_id})).unwrap();
    assert_eq!(detail["message"]["conversationCount"], 2);
    assert_eq!(detail["message"]["cc"], "Carol <carol@example.com>");
    let attachments = detail["attachments"].as_array().unwrap();
    assert_eq!(attachments.len(), 1);
    assert_eq!(attachments[0]["name"], "plan.pdf");
    assert_eq!(attachments[0]["mime"], "application/pdf");

    let thread = call(&scoped, "get_conversation", json!({"mailId": first_id})).unwrap();
    assert_eq!(thread["totalMessages"], 2);
    assert_eq!(thread["truncated"], false);
    let turns = thread["messages"].as_array().unwrap();
    assert!(turns[0]["body"]
        .as_str()
        .unwrap()
        .contains("First turn body"));
    assert!(turns[1]["body"]
        .as_str()
        .unwrap()
        .contains("Second turn confirms"));

    let headers_only = call(
        &scoped,
        "get_conversation",
        json!({"mailId": first_id, "includeBodies": false}),
    )
    .unwrap();
    assert_eq!(headers_only["messages"][0]["body"], Value::Null);

    let overview = call(&all, "get_mailbox_overview", json!({})).unwrap();
    assert_eq!(overview["totals"]["total"], 3);
    assert_eq!(overview["totals"]["unread"], 3);
    assert_eq!(overview["accounts"].as_array().unwrap().len(), 2);

    let scoped_overview = call(&scoped, "get_mailbox_overview", json!({})).unwrap();
    assert_eq!(scoped_overview["totals"]["total"], 2);
    assert_eq!(scoped_overview["accounts"].as_array().unwrap().len(), 1);

    let activity = call(
        &scoped,
        "get_mail_activity",
        json!({"year": year.parse::<i32>().unwrap()}),
    )
    .unwrap();
    assert_eq!(activity["totalReceived"], 2);
    assert_eq!(activity["totalSent"], 0);
    assert!(activity["activeDays"].as_u64().unwrap() >= 1);
}

#[test]
fn batch_flags_tags_local_filing_and_draft_lifecycle_preserve_originals() {
    let (dir, store, id, other_id) = fixture();
    let a = account();
    let second_raw = String::from_utf8(raw())
        .unwrap()
        .replace("Project invoice", "Follow-up contract")
        .replace("<invoice@example.com>", "<contract@example.com>");
    store
        .ingest(&a, "INBOX", "7:13", second_raw.as_bytes(), false)
        .unwrap();
    let msgs = store
        .snapshot(&crate::models::Query {
            account_id: a.id.clone(),
            list_mode: crate::models::ListMode::Messages,
            ..query()
        })
        .unwrap()
        .messages;
    let id2 = msgs
        .iter()
        .find(|m| m.subject == "Follow-up contract")
        .unwrap()
        .id
        .clone();
    let hash1 = store.mail(&id).unwrap().hash;

    let writable = tools::Mailbox::new(
        Store::existing(dir.path().into(), true),
        Some(a.id.clone()),
        true,
    );

    // Batch flags reject cross-account IDs atomically.
    assert!(call(
        &writable,
        "set_mail_flags",
        json!({"mailIds": [id, other_id], "read": true})
    )
    .is_err());
    assert!(!store.mail(&id).unwrap().is_read);

    let batch = call(
        &writable,
        "set_mail_flags",
        json!({"mailIds": [id, id2], "read": true, "starred": true}),
    )
    .unwrap();
    assert_eq!(batch["updatedCopies"], 2);
    assert!(store.mail(&id).unwrap().is_read && store.mail(&id2).unwrap().starred);

    // Tag creation, assignment, search by tag, and unassignment.
    let tag_res = call(
        &writable,
        "manage_mail_tag",
        json!({"action": "assign", "tag": "Finance", "mailIds": [id], "createIfMissing": true}),
    )
    .unwrap();
    assert_eq!(tag_res["created"], true);
    let tags = call(&writable, "list_tags", json!({})).unwrap();
    assert_eq!(tags["tags"], json!(["Finance"]));
    let by_tag = call(&writable, "search_mail", json!({"tag": "Finance"})).unwrap();
    assert_eq!(by_tag["matched"], 1);
    assert_eq!(by_tag["messages"][0]["id"], id);
    call(
        &writable,
        "manage_mail_tag",
        json!({"action": "unassign", "tag": "Finance", "mailIds": [id]}),
    )
    .unwrap();
    assert!(store.mail(&id).unwrap().tags.is_empty());

    // Local archive filing (move & copy) never alters original MIME bytes.
    let filed = call(
        &writable,
        "file_mail_local",
        json!({"mailIds": [id, id2], "folder": "Q4 Archive", "mode": "move"}),
    )
    .unwrap();
    assert_eq!(filed["folderCreated"], true);
    assert_eq!(filed["updatedCopies"], 2);
    assert_eq!(store.mail(&id).unwrap().local_folder, "Q4 Archive");
    call(
        &writable,
        "file_mail_local",
        json!({"mailIds": [id], "folder": "Tax", "mode": "copy"}),
    )
    .unwrap();
    assert_eq!(store.mail(&id).unwrap().local_folder, "Q4 Archive");
    assert_eq!(archive::read_raw(dir.path(), &hash1).unwrap(), raw());

    // Reply draft prefill, list, get, update, delete & outbox lock.
    let req_id = uuid::Uuid::new_v4();
    let reply = call(
        &writable,
        "create_draft",
        json!({
            "requestId": req_id,
            "replyToMailId": id,
            "replyAll": true,
            "body": "Received, thanks!"
        }),
    )
    .unwrap();
    let draft_id = reply["draftId"].as_str().unwrap().to_owned();
    assert_eq!(reply["subject"], "Re: Project invoice");
    assert!(reply["to"].as_str().unwrap().contains('@'));

    let drafts = call(&writable, "list_drafts", json!({})).unwrap();
    assert_eq!(drafts["drafts"].as_array().unwrap().len(), 1);
    let fetched = call(&writable, "get_draft", json!({"draftId": draft_id})).unwrap();
    assert_eq!(fetched["body"], "Received, thanks!");

    let updated = call(
        &writable,
        "update_draft",
        json!({"draftId": draft_id, "subject": "Re: Project invoice (Updated)", "body": "Confirmed."}),
    )
    .unwrap();
    assert_eq!(updated["subject"], "Re: Project invoice (Updated)");
    let fetched2 = call(&writable, "get_draft", json!({"draftId": draft_id})).unwrap();
    assert_eq!(fetched2["body"], "Confirmed.");

    // Locked draft in outbox cannot be updated or deleted.
    store
        .db()
        .unwrap()
        .execute(
            "INSERT INTO outbox(id,status,data) VALUES(?1,'scheduled','{}')",
            [&draft_id],
        )
        .unwrap();
    assert!(call(
        &writable,
        "update_draft",
        json!({"draftId": draft_id, "body": "Blocked"})
    )
    .is_err());
    assert!(call(&writable, "delete_draft", json!({"draftId": draft_id})).is_err());

    // Unlock and delete cleanly.
    store
        .db()
        .unwrap()
        .execute("DELETE FROM outbox WHERE id=?1", [&draft_id])
        .unwrap();
    assert_eq!(
        call(&writable, "delete_draft", json!({"draftId": draft_id})).unwrap()["deleted"],
        true
    );
    assert!(call(&writable, "get_draft", json!({"draftId": draft_id})).is_err());
}

fn outbox_count(store: &Store) -> u64 {
    store
        .db()
        .unwrap()
        .query_row("SELECT COUNT(*) FROM outbox", [], |row| row.get(0))
        .unwrap()
}

fn create_send_draft(mailbox: &tools::Mailbox, account_id: &str) -> String {
    call(
        mailbox,
        "create_draft",
        json!({
            "requestId": uuid::Uuid::new_v4(),
            "accountId": account_id,
            "to": ["recipient@example.com"],
            "subject": "Fictional send candidate",
            "body": "Synthetic body for guard-path tests."
        }),
    )
    .unwrap()["draftId"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn send_draft_is_write_gated_and_destructive() {
    let (dir, _store, _id, _other_id) = fixture();
    let read_only = tools::Mailbox::new(Store::existing(dir.path().into(), false), None, false);
    assert!(read_only
        .tools()
        .iter()
        .all(|tool| tool["name"] != "send_draft"));
    assert!(read_only.call("send_draft", None).is_none());
    let writable = tools::Mailbox::new(Store::existing(dir.path().into(), true), None, true);
    let defs = writable.tools();
    let tool = defs
        .iter()
        .find(|tool| tool["name"] == "send_draft")
        .unwrap();
    assert_eq!(tool["annotations"]["readOnlyHint"], false);
    assert_eq!(tool["annotations"]["destructiveHint"], true);
    assert_eq!(tool["annotations"]["idempotentHint"], false);
    assert_eq!(tool["annotations"]["openWorldHint"], true);
    assert_eq!(tool["inputSchema"]["required"], json!(["draftId"]));
    assert_eq!(tool["inputSchema"]["additionalProperties"], false);
    let scoped = tools::Mailbox::new(
        Store::existing(dir.path().into(), true),
        Some(account().id),
        true,
    );
    assert!(scoped
        .tools()
        .iter()
        .any(|tool| tool["name"] == "send_draft"));
}

#[test]
fn send_draft_rejects_invalid_unknown_and_cross_account_drafts() {
    let (dir, store, _id, _other_id) = fixture();
    let writable = tools::Mailbox::new(Store::existing(dir.path().into(), true), None, true);
    assert!(call(&writable, "send_draft", json!({"draftId": ""})).is_err());
    assert!(call(&writable, "send_draft", json!({"draftId": "bad\nid"})).is_err());
    assert_eq!(
        call(&writable, "send_draft", json!({"draftId": "missing-draft"})).unwrap_err(),
        "Draft is unavailable in this session."
    );
    let draft_id = create_send_draft(&writable, "other-account");
    let scoped = tools::Mailbox::new(
        Store::existing(dir.path().into(), true),
        Some(account().id),
        true,
    );
    assert_eq!(
        call(&scoped, "send_draft", json!({"draftId": draft_id})).unwrap_err(),
        "Draft is unavailable in this session."
    );
    assert_eq!(outbox_count(&store), 0);
    assert!(call(&writable, "get_draft", json!({"draftId": draft_id})).is_ok());
}

#[test]
fn send_draft_refuses_locked_and_uncertain_drafts_without_new_records() {
    let (dir, store, _id, _other_id) = fixture();
    let writable = tools::Mailbox::new(Store::existing(dir.path().into(), true), None, true);
    let draft_id = create_send_draft(&writable, &account().id);
    // Active outbox records lock the draft at the MCP layer.
    for status in ["scheduled", "overdue", "paused", "sending", "sent"] {
        store
            .db()
            .unwrap()
            .execute(
                "INSERT INTO outbox(id,status,data) VALUES(?1,?2,'{}')",
                params![draft_id, status],
            )
            .unwrap();
        let error = call(&writable, "send_draft", json!({"draftId": draft_id})).unwrap_err();
        assert!(error.contains("already has a sending record"), "{error}");
        assert_eq!(outbox_count(&store), 1);
        assert!(call(&writable, "get_draft", json!({"draftId": draft_id})).is_ok());
        store
            .db()
            .unwrap()
            .execute("DELETE FROM outbox WHERE id=?1", [&draft_id])
            .unwrap();
    }
    // Uncertain/failed records pass the MCP lock predicate but the backend
    // duplicate guard must still refuse, and never auto-resend.
    for status in ["uncertain", "failed"] {
        store
            .db()
            .unwrap()
            .execute(
                "INSERT INTO outbox(id,status,data) VALUES(?1,?2,'{}')",
                params![draft_id, status],
            )
            .unwrap();
        let error = call(&writable, "send_draft", json!({"draftId": draft_id})).unwrap_err();
        assert!(error.starts_with("Send failed:"), "{error}");
        assert!(error.contains("已有发送记录"), "{error}");
        assert_eq!(outbox_count(&store), 1);
        let kept: String = store
            .db()
            .unwrap()
            .query_row(
                "SELECT status FROM outbox WHERE id=?1",
                [&draft_id],
                |row| row.get(0),
            )
            .unwrap();
        assert_eq!(kept, status);
        store
            .db()
            .unwrap()
            .execute("DELETE FROM outbox WHERE id=?1", [&draft_id])
            .unwrap();
    }
    assert!(call(&writable, "get_draft", json!({"draftId": draft_id})).is_ok());
}

#[test]
fn send_draft_passes_through_disabled_account_error() {
    let (dir, store, _id, _other_id) = fixture();
    let writable = tools::Mailbox::new(Store::existing(dir.path().into(), true), None, true);
    let draft_id = create_send_draft(&writable, &account().id);
    let mut disabled = account();
    disabled.enabled = false;
    store.save_account(&disabled).unwrap();
    let error = call(&writable, "send_draft", json!({"draftId": draft_id})).unwrap_err();
    assert!(error.starts_with("Send failed:"), "{error}");
    assert!(error.contains("此账号已暂停"), "{error}");
    assert_eq!(outbox_count(&store), 0);
    assert!(call(&writable, "get_draft", json!({"draftId": draft_id})).is_ok());
}

#[test]
fn send_error_text_maps_race_loser_unique_to_friendly_lock_message() {
    let mapped = tools::send_error_text("UNIQUE constraint failed: outbox.id");
    assert_eq!(
        mapped,
        "This draft already has a sending record; check Sent/Outbox in Anser before retrying."
    );
    assert_eq!(tools::send_error_text("此账号已暂停"), "此账号已暂停");
}

#[test]
fn unsubscribe_tool_is_write_gated_destructive_and_scope_guarded() {
    let (dir, _store, id, other_id) = fixture();
    let read_only = tools::Mailbox::new(Store::existing(dir.path().into(), false), None, false);
    assert!(read_only
        .call("unsubscribe_mail", Some(&json!({"mailId": id})))
        .is_none());
    let writable = tools::Mailbox::new(Store::existing(dir.path().into(), true), None, true);
    let definition = writable
        .tools()
        .into_iter()
        .find(|tool| tool["name"] == "unsubscribe_mail")
        .unwrap();
    assert_eq!(definition["annotations"]["readOnlyHint"], false);
    assert_eq!(definition["annotations"]["destructiveHint"], true);
    assert_eq!(definition["annotations"]["idempotentHint"], false);
    assert_eq!(definition["annotations"]["openWorldHint"], true);
    let bound = tools::Mailbox::new(
        Store::existing(dir.path().into(), true),
        Some(account().id),
        true,
    );
    // Unknown and cross-account messages are refused with the same message.
    let unknown = call(&bound, "unsubscribe_mail", json!({"mailId": "missing"})).unwrap_err();
    let cross = call(&bound, "unsubscribe_mail", json!({"mailId": other_id})).unwrap_err();
    assert_eq!(unknown, cross);
    assert!(unknown.contains("unavailable"));
    assert!(call(&bound, "unsubscribe_mail", json!({"mailId": ""})).is_err());
    // The fixture message carries no unsubscribe headers.
    let err = call(&bound, "unsubscribe_mail", json!({"mailId": id})).unwrap_err();
    assert!(err.contains("List-Unsubscribe"), "err={err}");
}

#[test]
fn unsubscribe_manual_and_mailto_paths_return_links_without_requests() {
    let (dir, store, _id, _other) = fixture();
    let a = account();
    let manual_raw = b"From: list@example.com\r\nTo: test@example.com\r\nSubject: Manual unsubscribe digest\r\nList-Unsubscribe: <https://list.example.com/manual?t=token>\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nBody.\r\n".to_vec();
    let mailto_raw = b"From: list@example.com\r\nTo: test@example.com\r\nSubject: Mailto unsubscribe digest\r\nList-Unsubscribe: <mailto:leave@list.example.com>\r\nMIME-Version: 1.0\r\nContent-Type: text/plain; charset=utf-8\r\n\r\nBody.\r\n".to_vec();
    store
        .ingest(&a, "INBOX", "8:12", &manual_raw, false)
        .unwrap();
    store
        .ingest(&a, "INBOX", "9:12", &mailto_raw, false)
        .unwrap();
    let find = |subject: &str| {
        store
            .snapshot(&crate::models::Query {
                account_id: a.id.clone(),
                ..query()
            })
            .unwrap()
            .messages
            .into_iter()
            .find(|mail| mail.subject == subject)
            .unwrap()
            .id
    };
    let manual_id = find("Manual unsubscribe digest");
    let mailto_id = find("Mailto unsubscribe digest");
    let bound = tools::Mailbox::new(Store::existing(dir.path().into(), true), Some(a.id), true);
    // These branches make zero requests by construction, so the real
    // handler can run here without touching any server.
    let manual = call(&bound, "unsubscribe_mail", json!({"mailId": manual_id})).unwrap();
    assert_eq!(manual["status"], "manual");
    assert_eq!(
        manual["httpsUrl"],
        "https://list.example.com/manual?t=token"
    );
    assert_eq!(manual["mailto"], Value::Null);
    let mailto = call(&bound, "unsubscribe_mail", json!({"mailId": mailto_id})).unwrap();
    assert_eq!(mailto["status"], "mailto-only");
    assert_eq!(mailto["mailto"], "leave@list.example.com");
    assert_eq!(mailto["httpsUrl"], Value::Null);
    // Originals stay byte-identical: derived data only.
    let manual_mail = store.mail(&manual_id).unwrap();
    assert_eq!(
        archive::read_raw(dir.path(), &manual_mail.hash).unwrap(),
        manual_raw
    );
    let mailto_mail = store.mail(&mailto_id).unwrap();
    assert_eq!(
        archive::read_raw(dir.path(), &mailto_mail.hash).unwrap(),
        mailto_raw
    );
}
