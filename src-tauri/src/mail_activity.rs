use crate::{archive, models::*, search, store::Store};
use chrono::{DateTime, Datelike, Days, Local, NaiveDate};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::collections::{BTreeMap, HashMap, HashSet};

#[derive(Debug, Default, Serialize)]
pub struct Day {
    pub received: u64,
    pub sent: u64,
}

#[derive(Debug, Serialize)]
pub struct RankedContact {
    #[serde(flatten)]
    pub address: Address,
    pub count: u64,
}

type ContactCounts = HashMap<String, HashMap<String, RankedContact>>;

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activity {
    pub first_year: Option<i32>,
    pub days: BTreeMap<NaiveDate, Day>,
    pub top_received: Vec<RankedContact>,
    pub top_sent: Vec<RankedContact>,
}

impl Store {
    pub fn mail_activity(&self, year: i32, account_id: &str) -> Result<Activity> {
        let today = Local::now().date_naive();
        if !(1..=today.year()).contains(&year) {
            return Err("邮件活动年份无效".into());
        }
        let first_day = NaiveDate::from_ymd_opt(year, 1, 1).ok_or("邮件活动年份无效")?;
        let last_day = today.min(NaiveDate::from_ymd_opt(year, 12, 31).ok_or("邮件活动年份无效")?);
        // Indexed UTC candidate bounds allow for every local offset. Bucket the
        // results with the host timezone at each instant, including DST changes.
        let from = first_day - Days::new(1);
        let before = last_day + Days::new(2);
        let sent = search::sent_mail_predicate("listing");
        let drafts = search::draft_mail_predicate("listing");
        let source = format!(
            "FROM search_documents d JOIN readable_listing listing ON listing.id=d.mail_id
             WHERE d.trashed=0 AND NOT ({drafts})"
        );
        // Use the same body-free SQLite projection and visibility rules as the
        // list. Never group by conversation or multiply rows by remote source.
        let instant = "CAST(ROUND((d.instant - 2440587.5) * 86400000) AS INTEGER)";
        let mut db = self.db()?;
        let snapshot = db.transaction().map_err(err)?;
        let first_year = snapshot
            .query_row(
                &format!(
                    "SELECT {instant} {source}
                     AND d.instant >= julianday('0001-01-01') AND d.instant < julianday(?1)
                     ORDER BY d.instant LIMIT 1"
                ),
                [(today + Days::new(2)).to_string()],
                |row| row.get::<_, i64>(0),
            )
            .optional()
            .map_err(err)?
            .and_then(local_day)
            .map(|day| day.year())
            .filter(|first| (1..=today.year()).contains(first));

        let (account_scope, account) = if account_id.is_empty() {
            ("?3 IS NULL", None)
        } else {
            ("d.account_id=?3", Some(account_id))
        };
        let mut statement = snapshot
            .prepare(&format!(
                "SELECT {instant}, ({sent}), d.sender, d.recipients {source}
                 AND d.instant>=julianday(?1) AND d.instant<julianday(?2) AND {account_scope}"
            ))
            .map_err(err)?;
        let mut rows = statement
            .query(params![from.to_string(), before.to_string(), account])
            .map_err(err)?;
        let mut days: BTreeMap<NaiveDate, Day> = BTreeMap::new();
        let mut received_contacts = HashMap::new();
        let mut sent_contacts = HashMap::new();
        while let Some(row) = rows.next().map_err(err)? {
            let instant = row.get::<_, i64>(0).map_err(err)?;
            if let Some(day) =
                local_day(instant).filter(|day| (*day >= first_day) && (*day <= last_day))
            {
                let counts = days.entry(day).or_default();
                let sent = row.get::<_, bool>(1).map_err(err)?;
                if sent {
                    counts.sent += 1;
                    let recipients = row.get_ref(3).map_err(err)?.as_str().map_err(err)?;
                    count_contacts(&mut sent_contacts, recipients);
                } else {
                    counts.received += 1;
                    let from = row.get_ref(2).map_err(err)?.as_str().map_err(err)?;
                    count_contacts(&mut received_contacts, from);
                }
            }
        }
        Ok(Activity {
            first_year,
            days,
            top_received: top_contacts(received_contacts, true),
            top_sent: top_contacts(sent_contacts, false),
        })
    }
}

fn local_day(instant: i64) -> Option<NaiveDate> {
    DateTime::from_timestamp_millis(instant).map(|date| date.with_timezone(&Local).date_naive())
}

fn count_contacts(counts: &mut ContactCounts, header: &str) {
    let mut counted = HashSet::new();
    for address in archive::addresses(header).unwrap_or_default() {
        if address.email.parse::<lettre::Address>().is_err() {
            continue;
        }
        let email = address.email.to_lowercase();
        if !counted.insert(email.clone()) {
            continue;
        }
        let name = address.name.trim();
        let name = if name.to_lowercase() == email {
            ""
        } else {
            name
        };
        let contact = counts
            .entry(email.clone())
            .or_default()
            .entry(name.to_lowercase())
            .or_insert_with(|| RankedContact {
                address: Address {
                    name: name.to_owned(),
                    email,
                },
                count: 0,
            });
        contact.count += 1;
    }
}

fn top_contacts(counts: ContactCounts, distinguish_senders: bool) -> Vec<RankedContact> {
    let mut ranked = Vec::new();
    for (email, mut names) in counts {
        // A shared From mailbox can send on behalf of several visible senders.
        // Keep nameless mail separate, since it does not identify a sender.
        if distinguish_senders {
            ranked.extend(names.into_values());
            continue;
        }
        let unnamed = names.remove("");
        let name = if names.len() == 1 {
            names
                .values()
                .next()
                .map(|contact| contact.address.name.clone())
                .unwrap_or_default()
        } else {
            String::new()
        };
        let count = names.values().map(|contact| contact.count).sum::<u64>()
            + unnamed.map_or(0, |contact| contact.count);
        ranked.push(RankedContact {
            address: Address { name, email },
            count,
        });
    }
    ranked.sort_unstable_by(|left, right| {
        right
            .count
            .cmp(&left.count)
            .then_with(|| left.address.email.cmp(&right.address.email))
            .then_with(|| left.address.name.cmp(&right.address.name))
    });
    ranked.truncate(3);
    ranked
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{paging::PageRequest, tests};
    use chrono::TimeZone;

    #[test]
    fn activity_and_day_filter_agree_on_local_date_folder_roles_and_account_scope() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::new(dir.path().into()).unwrap();
        let account = tests::account();
        let other = Account {
            id: "other-account".into(),
            email: "other@example.com".into(),
            ..account.clone()
        };
        store.save_account(&account).unwrap();
        store.save_account(&other).unwrap();
        let folder = |name: &str, role| RemoteFolder {
            account_id: account.id.clone(),
            name: name.into(),
            display_name: name.into(),
            delimiter: Some("/".into()),
            selectable: true,
            sync_error: None,
            roles: vec![role],
            detected_roles: None,
        };
        store
            .save_remote_folders(
                &account.id,
                &[
                    folder("Outgoing", FolderRole::Sent),
                    folder("Unfinished", FolderRole::Drafts),
                ],
            )
            .unwrap();
        let year = Local::now().year() - 1;
        let start = Local
            .with_ymd_and_hms(year, 1, 1, 0, 0, 0)
            .earliest()
            .unwrap();
        let before = Local
            .with_ymd_and_hms(year, 1, 2, 0, 0, 0)
            .earliest()
            .unwrap();
        let ingest = |owner: &Account,
                      folder: &str,
                      uid: &str,
                      subject: &str,
                      date: DateTime<Local>| {
            let recipients = if folder == "Outgoing" {
                "First <first@example.com>, Repeated <FIRST@example.com>, Second <second@example.com>"
            } else {
                "test@example.com"
            };
            let raw = format!(
                "From: Example Sender <alice@example.com>\r\nTo: {recipients}\r\nSubject: {subject}\r\nMessage-ID: <{subject}@example.com>\r\nDate: {}\r\n\r\nBody\r\n",
                date.to_rfc2822()
            );
            store
                .ingest(owner, folder, uid, raw.as_bytes(), false)
                .unwrap();
        };
        ingest(&account, "INBOX", "1", "received", start);
        ingest(&account, "Archive", "2", "received", start);
        ingest(&account, "Outgoing", "3", "sent", start);
        ingest(&account, "Unfinished", "4", "draft", start);
        ingest(&other, "INBOX", "1", "second-account", start);
        ingest(&account, "INBOX", "5", "next-day", before);
        ingest(
            &account,
            "INBOX",
            "6",
            "previous-year",
            start - chrono::TimeDelta::seconds(1),
        );

        let activity = store.mail_activity(year, "").unwrap();
        assert_eq!(activity.first_year, Some(year - 1));
        let counts = &activity.days[&start.date_naive()];
        assert_eq!((counts.received, counts.sent), (2, 1));
        assert_eq!(activity.top_received[0].count, 3);
        assert_eq!(activity.top_received[0].address.name, "Example Sender");
        assert_eq!(
            activity
                .top_sent
                .iter()
                .map(|contact| (contact.address.email.as_str(), contact.count))
                .collect::<Vec<_>>(),
            [("first@example.com", 1), ("second@example.com", 1)]
        );
        let scoped = store.mail_activity(year, &account.id).unwrap();
        let counts = &scoped.days[&start.date_naive()];
        assert_eq!((counts.received, counts.sent), (1, 1));
        assert_eq!(scoped.days[&before.date_naive()].received, 1);
        assert_eq!(scoped.top_received[0].count, 2);
        assert!(store
            .mail_activity(year, &other.id)
            .unwrap()
            .top_sent
            .is_empty());

        let mut query = tests::query();
        query.view = "all".into();
        query.account_id = account.id;
        query.exclude_drafts = true;
        query.list_mode = ListMode::Messages;
        let mut request = PageRequest {
            query,
            cursor: String::new(),
            date_from: start.to_rfc3339(),
            date_before: before.to_rfc3339(),
        };
        assert_eq!(store.mail_page(&request).unwrap().snapshot.matched, 2);
        request.query.exclude_sent = true;
        let received = store.mail_page(&request).unwrap().snapshot;
        assert_eq!(received.matched, 1);
        assert_eq!(received.messages[0].subject, "received");
        request.query.view = "sent".into();
        let sent = store.mail_page(&request).unwrap().snapshot;
        assert_eq!(sent.matched, 1);
        assert_eq!(sent.messages[0].subject, "sent");
    }

    #[test]
    fn rankings_limit_to_three_and_merge_case_variants_across_messages() {
        let mut counts = HashMap::new();
        count_contacts(&mut counts, "Zed <z@example.com>, b@example.com");
        count_contacts(
            &mut counts,
            "Ann <a@example.com>, c@example.com, Z@example.com",
        );
        let ranked = top_contacts(counts, false);
        assert_eq!(
            ranked
                .iter()
                .map(|c| (c.address.email.as_str(), c.count))
                .collect::<Vec<_>>(),
            [
                ("z@example.com", 2),
                ("a@example.com", 1),
                ("b@example.com", 1)
            ]
        );
    }

    #[test]
    fn shared_from_mailbox_ranks_visible_senders_separately() {
        let make_counts = || {
            let mut counts = HashMap::new();
            count_contacts(&mut counts, "First <events@example.test>");
            count_contacts(&mut counts, "Second <events@example.test>");
            count_contacts(&mut counts, " second <EVENTS@example.test>");
            count_contacts(&mut counts, "events@example.test");
            counts
        };
        let received = top_contacts(make_counts(), true);
        assert_eq!(
            received
                .iter()
                .map(|c| (c.address.name.as_str(), c.count))
                .collect::<Vec<_>>(),
            [("Second", 2), ("", 1), ("First", 1)]
        );
        let sent = top_contacts(make_counts(), false);
        assert_eq!(sent.len(), 1);
        assert_eq!(sent[0].count, 4);
        assert!(sent[0].address.name.is_empty());

        let mut single_name = HashMap::new();
        count_contacts(&mut single_name, "First <events@example.test>");
        count_contacts(&mut single_name, "events@example.test");
        assert_eq!(top_contacts(single_name, true).len(), 2);
    }
}
