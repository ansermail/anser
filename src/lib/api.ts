import type { WorkItem, WorkProject } from "@/lib/workbench";
import { t } from "./i18n";
import { memoryStorage } from "./demo-storage";
import { DemoPager, localFolderNames } from "./mail-pages";
import { emptySignature } from "./signatures";
import {
  conversationIndex,
  conversationMessages,
  conversationSummaries,
} from "./conversations";
import { ruleMatchState } from "./rule-match";
import { findMailTag } from "./mail-tags";
import { invoke, isTauri } from "@tauri-apps/api/core";
import type {
  Account,
  Snapshot,
  Query,
  Mail,
  Rule,
  Detail,
  Compose,
  MailPage,
  MailNeighbor,
  Preferences,
} from "./types";
import { makeDemo } from "./demo";
import { demoMailActivity, type MailActivity } from "./mail-activity";
import { parseAddresses } from "./addresses";
import type { Address, Contact, OutboxRecord } from "./types";
export const publicPreview = import.meta.env.MODE === "preview";
export const native = !publicPreview && isTauri();
const demoStorage = publicPreview ? memoryStorage() : localStorage;
const key = "mail-desktop-demo-v1";
let demo: Snapshot | null = null;
const demoPager = new DemoPager();
function readDemoPreferences(): Preferences {
  return JSON.parse(
    demoStorage.getItem(key + "-preferences") ||
      '{"syncIntervalMinutes":5,"showWorkbench":true,"newMailNotifications":true,"sendResultNotifications":true,"readingCacheDays":30,"readingCacheLimitMb":1024,"englishQuoteHeader":false}',
  );
}
function workItemForStorage(item: WorkItem) {
  const stored = { ...item };
  delete stored.mailSubject;
  return stored;
}
function withWorkMailSubjects(items: WorkItem[]) {
  return items.map((item) => ({
    ...item,
    mailSubject: item.mailId
      ? (demo?.messages.find((mail) => mail.id === item.mailId)?.subject ?? "")
      : "",
  }));
}
const modelCommands = new Set([
  "get_translation_models",
  "run_mail_ai",
  "save_translation_settings",
  "test_translation_settings",
  "translate_mail_parts",
]);
const translationActivityCommands = new Set([
  "translate_mail_parts",
  "test_translation_settings",
]);
function notifyTranslationActivity(command: string) {
  if (translationActivityCommands.has(command))
    window.dispatchEvent(new Event("anser-activity-changed"));
}
export function isDemo() {
  return demo !== null;
}
export function enterDemo() {
  if (native && !import.meta.env.DEV)
    throw new Error(t("demo.mailbox.releasedAppUnavailable"));
  demo = makeDemo();
  demoPager.changed();
  demoStorage.setItem(key, JSON.stringify(demo));
}
export function leaveDemo() {
  if (publicPreview) return;
  demo = null;
  demoPager.changed();
  demoStorage.removeItem(key);
  demoStorage.removeItem(key + "-drafts");
  demoStorage.removeItem(key + "-contacts");
  demoStorage.removeItem(key + "-preferences");
  demoStorage.removeItem(key + "-interface-language");
  demoStorage.removeItem(key + "-outbox");
  demoStorage.removeItem(key + "-auto-start");
  demoStorage.removeItem(key + "-translation");
  demoStorage.removeItem(key + "-work-items");
  demoStorage.removeItem(key + "-work-projects");
  for (let i = demoStorage.length - 1; i >= 0; i--) {
    const stored = demoStorage.key(i);
    if (stored?.startsWith(key + "-signature-")) demoStorage.removeItem(stored);
  }
}
export function restoreDemo() {
  if (publicPreview) {
    enterDemo();
    return;
  }
  if (native && !import.meta.env.DEV) {
    leaveDemo();
    return;
  }
  try {
    const data = demoStorage.getItem(key);
    if (data) {
      demo = JSON.parse(data);
      demoPager.changed();
    }
  } catch {
    demoStorage.removeItem(key);
  }
}
const empty = (): Snapshot => ({
  accounts: [],
  messages: [],
  rules: [],
  folders: [],
  tags: [],
  externalTags: [],
  stats: { total: 0, unread: 0, saved: 0, bytes: 0, indexBytes: 0 },
  logs: [],
  dataDir: "请在桌面客户端中管理本地存档",
  matched: 0,
});
export async function snapshot(query: Query): Promise<Snapshot> {
  if (demo) {
    const all = demo.messages;
    const messages = all.filter(
      (m) =>
        (!query.accountId || m.accountId === query.accountId) &&
        (!query.folder || m.localFolder === query.folder) &&
        (!query.remoteFolder ||
          m.sourceFolder === query.remoteFolder ||
          (query.remoteFolderTree &&
            !!query.remoteFolderDelimiter &&
            m.sourceFolder.startsWith(
              query.remoteFolder + query.remoteFolderDelimiter,
            ))) &&
        (query.view !== "local" || m.savedLocally !== false) &&
        (query.view === "trash" ? m.trashed : !m.trashed) &&
        (!query.unreadOnly || !m.isRead) &&
        (!query.starredOnly || m.starred) &&
        (!query.attachmentsOnly || m.hasAttachments) &&
        (!query.tag ||
          (m.tags || []).some(
            (tag) => tag.toLowerCase() === query.tag!.toLowerCase(),
          ) ||
          (m.remoteTags || []).some(
            (tag) => tag.toLowerCase() === query.tag!.toLowerCase(),
          )) &&
        (query.view !== "unread" || !m.isRead) &&
        (query.view !== "starred" || m.starred) &&
        (query.view !== "sent" || m.sourceFolder === "Sent") &&
        (!query.excludeDrafts || m.sourceFolder !== "Drafts") &&
        (!query.excludeSent ||
          query.view === "sent" ||
          !!query.remoteFolder ||
          m.sourceFolder !== "Sent") &&
        (query.searchField &&
        ["subject", "sender", "recipients", "body"].includes(query.searchField)
          ? m[query.searchField as "subject" | "sender" | "recipients" | "body"]
          : `${m.subject} ${m.sender} ${m.recipients} ${m.body}`
        )
          .toLowerCase()
          .includes(query.search.toLowerCase()),
    );
    messages.sort(
      (a, b) => new Date(b.date).getTime() - new Date(a.date).getTime(),
    );
    const summaries =
      query.listMode === "messages"
        ? messages.map((mail) => ({
            ...mail,
            conversationId: undefined,
            conversationCount: 1,
          }))
        : conversationSummaries(messages, all);
    return {
      ...structuredClone({ ...demo, messages: [] }),
      messages: structuredClone(summaries.slice(0, query.limit)),
      matched: summaries.length,
      folders: localFolderNames(demo),
      stats: {
        total: all.length,
        saved: all.filter((m) => m.savedLocally !== false).length,
        unread: all.filter((m) => !m.isRead && !m.trashed).length,
        bytes: all
          .filter((m) => m.savedLocally !== false)
          .reduce((n, m) => n + m.size, 0),
        indexBytes: 0,
      },
    };
  }
  return native ? invoke("snapshot", { query }) : empty();
}
function pageRequest(query: Query, cursor = "") {
  return {
    query,
    cursor,
    dateFrom: query.dateFrom || "",
    dateBefore: query.dateBefore || "",
  };
}
export async function mailPage(query: Query, cursor = ""): Promise<MailPage> {
  if (demo) return demoPager.page(demo, query, cursor);
  if (native)
    return invoke("mail_page", { request: pageRequest(query, cursor) });
  return {
    ...empty(),
    nextCursor: null,
    revision: 0,
    reset: false,
    bodyCoverage: { known: 0, unknown: 0 },
  };
}
export async function mailActivity(
  year: number,
  accountId: string,
): Promise<MailActivity> {
  if (demo) return demoMailActivity(demo.messages, year, accountId);
  if (native) return invoke("mail_activity", { year, accountId });
  return { firstYear: null, days: {}, topReceived: [], topSent: [] };
}
export async function mailNeighbor(
  query: Query,
  id: string,
  direction: "previous" | "next",
): Promise<MailNeighbor> {
  if (demo) return demoPager.neighbor(demo, query, id, direction);
  if (native)
    return invoke("mail_neighbor", {
      request: pageRequest(query),
      id,
      direction,
    });
  return { mail: null, revision: 0 };
}
export interface UnsubscribeInfo {
  httpsUrl: string | null;
  mailto: string | null;
  oneClick: boolean;
}
export interface UnsubscribeOutcome {
  status: "unsubscribed" | "manual" | "mailto-only";
  httpsUrl?: string | null;
  mailto?: string | null;
}
export async function getUnsubscribeInfo(
  mailId: string,
): Promise<UnsubscribeInfo> {
  return call<UnsubscribeInfo>("get_unsubscribe_info", { mailId });
}
export async function unsubscribeMail(
  mailId: string,
): Promise<UnsubscribeOutcome> {
  return call<UnsubscribeOutcome>("unsubscribe_mail", { mailId });
}
export async function call<T = void>(
  command: string,
  args: Record<string, unknown> = {},
): Promise<T> {
  if (
    publicPreview &&
    [
      "connect_account",
      "edit_account",
      "ews_autodiscover",
      "send_mail",
      "unsubscribe_mail",
      "queue_send",
      "send_queued_now",
      "schedule_mail",
      "set_auto_start",
      "test_notification",
      "delete_local_archives",
      "export_mail",
      "export_diagnostic_log",
      "open_log_dir",
      "save_attachment",
      "preview_attachment",
      "attachment_thumbnail",
      "backup_archive",
      "restore_archive",
      "set_file_association",
      "set_default_mail_client",
      "prepare_eml_import",
      "eml_import_action",
      "open_data_folder",
      "move_archive_location",
      "cleanup_archive_migration",
      "configure_archive_tier",
      "archive_tier_now",
      "archive_tier_retrieve",
      "archive_tier_normalize",
      "open_archive_tier",
    ].includes(command)
  )
    throw new Error(t("demo.webPreviewNotConnect"));
  if (demo) {
    if (modelCommands.has(command) && readDemoPreferences().aiEnabled === false)
      throw new Error(t("demo.aiFeaturesTurnedOff"));
    let result: unknown;
    switch (command) {
      case "get_file_associations":
        result = { supported: false, busy: false, items: [] };
        break;
      case "get_default_mail_client":
        result = {
          supported: false,
          busy: false,
          currentName: "",
          currentId: "",
          isDefault: false,
        };
        break;
      case "set_file_association":
      case "set_default_mail_client":
        throw new Error(t("file.association.sampleModeNotRead"));
      case "eml_import_jobs":
        result = [];
        break;
      case "prepare_eml_import":
      case "eml_import_action":
      case "eml_import_job":
        throw new Error(t("archive.import.sampleModeNotRead"));
      case "archive_location":
        result = {
          path: demo.dataDir,
          defaultPath: demo.dataDir,
          available: true,
          error: "",
          external: false,
          cleanupPending: false,
          migrating: false,
          completed: 0,
          total: 0,
        };
        break;
      case "move_archive_location":
      case "cleanup_archive_migration":
        throw new Error(t("demo.sampleMailboxesNotMigrate"));
      case "archive_tier_status":
        result = {
          configured: true,
          path: "/Volumes/Archive/Anser-Archive",
          available: true,
          error: "",
          retentionDays: 7,
          archivedCount: 0,
          archivedBytes: 0,
          pendingCount: 0,
          pendingBytes: 0,
          running: false,
          action: "",
          completed: 0,
          total: 0,
          recent: [],
        };
        break;
      case "configure_archive_tier":
      case "archive_tier_now":
      case "archive_tier_retrieve":
      case "archive_tier_normalize":
      case "open_archive_tier":
        throw new Error(t("demo.sampleMailboxesNotMove"));
      case "mail_signature":
        result =
          JSON.parse(
            demoStorage.getItem(key + "-signature-" + args.accountId) || "null",
          ) || emptySignature();
        break;
      case "save_mail_signature":
        demoStorage.setItem(
          key + "-signature-" + args.accountId,
          JSON.stringify(args.signature),
        );
        result = null;
        break;
      case "account_folders": {
        const names = new Set([
          "INBOX",
          "Sent",
          "Drafts",
          ...demo.messages
            .filter((m) => m.accountId === args.id)
            .map((m) => m.sourceFolder),
        ]);
        result = [...names].map((name) => ({
          accountId: String(args.id),
          name,
          displayName:
            (
              { INBOX: "收件箱", Sent: "已发送", Drafts: "草稿" } as Record<
                string,
                string
              >
            )[name] || name,
          delimiter: "/",
          selectable: true,
          roles:
            name === "INBOX"
              ? ["inbox"]
              : name === "Sent"
                ? ["sent"]
                : name === "Drafts"
                  ? ["drafts"]
                  : [],
        }));
        break;
      }
      case "sync_remote_folder":
        result = 0;
        break;

      case "mail_conversation": {
        const selected = demo.messages.find((m) => m.id === args.id);
        if (!selected) throw new Error(t("demo.messageNotFound"));
        result = structuredClone(conversationMessages(demo.messages, selected));
        break;
      }
      case "mail_metadata":
      case "mail_detail":
        result = {
          mail: {
            ...structuredClone(demo.messages.find((m) => m.id === args.id)!),
            conversationId: conversationIndex(demo.messages).get(
              String(args.id),
            ),
            conversationCount: conversationMessages(
              demo.messages,
              demo.messages.find((m) => m.id === args.id)!,
            ).length,
          },
          html: "",
          attachments: [],
        } satisfies Detail;
        if (command === "mail_metadata")
          result = { ...(result as Detail).mail, body: "" };
        break;
      case "update_mail": {
        const selected = demo.messages.find((m) => m.id === args.id)!;
        for (const m of demo.messages.filter(
          (m) =>
            m.id === selected.id ||
            (!!selected.messageId &&
              m.messageId === selected.messageId &&
              m.accountId === selected.accountId),
        )) {
          if (args.action === "read") m.isRead = args.value === "true";
          if (args.action === "star") m.starred = args.value === "true";
          if (args.action === "trash") m.trashed = args.value === "true";
          if (args.action === "folder") m.localFolder = String(args.value);
        }
        break;
      }
      case "create_mail_tag": {
        const name = String(args.name).trim();
        if (!name || name.length > 48 || /[\r\n\0]/.test(name))
          throw new Error(t("demo.tagNameCharacters"));
        if (
          (demo.tags || []).some(
            (tag) => tag.toLowerCase() === name.toLowerCase(),
          )
        )
          throw new Error(t("reader.tagNameAlreadyExists"));
        demo.tags = [...(demo.tags || []), name];
        result = name;
        break;
      }
      case "rename_mail_tag": {
        const current = String(args.current);
        const replacement = String(args.replacement).trim();
        if (
          !replacement ||
          replacement.length > 48 ||
          /[\r\n\0]/.test(replacement)
        )
          throw new Error(t("demo.tagNameCharacters"));
        const existing = (demo.tags || []).find(
          (tag) => tag.toLowerCase() === current.toLowerCase(),
        );
        if (!existing) throw new Error(t("rules.editor.tagNotFound"));
        if (
          replacement.toLowerCase() !== existing.toLowerCase() &&
          (demo.tags || []).some(
            (tag) => tag.toLowerCase() === replacement.toLowerCase(),
          )
        )
          throw new Error(t("reader.tagNameAlreadyExists"));
        demo.tags = (demo.tags || []).map((tag) =>
          tag === existing ? replacement : tag,
        );
        for (const mail of demo.messages)
          mail.tags = [
            ...new Set(
              (mail.tags || []).map((tag) =>
                tag.toLowerCase() === existing.toLowerCase()
                  ? replacement
                  : tag,
              ),
            ),
          ];
        demoPager.changed();
        break;
      }
      case "delete_mail_tag": {
        const name = String(args.name);
        const existing = (demo.tags || []).find(
          (tag) => tag.toLowerCase() === name.toLowerCase(),
        );
        if (!existing) throw new Error(t("rules.editor.tagNotFound"));
        let affected = 0;
        for (const mail of demo.messages) {
          const before = (mail.tags || []).length;
          mail.tags = (mail.tags || []).filter(
            (tag) => tag.toLowerCase() !== existing.toLowerCase(),
          );
          if (mail.tags.length !== before) affected++;
        }
        demo.tags = (demo.tags || []).filter((tag) => tag !== existing);
        demoPager.changed();
        result = affected;
        break;
      }
      case "set_mail_tag": {
        const mail = demo.messages.find((item) => item.id === args.id);
        if (!mail) throw new Error(t("demo.messageNotFound"));
        const name = (demo.tags || []).find(
          (tag) => tag.toLowerCase() === String(args.name).toLowerCase(),
        );
        if (!name) throw new Error(t("rules.editor.tagNotFound"));
        for (const selected of demo.messages.filter(
          (item) =>
            item.id === mail.id ||
            (!!mail.messageId &&
              item.messageId === mail.messageId &&
              item.accountId === mail.accountId),
        )) {
          selected.tags = (selected.tags || []).filter(
            (tag) => tag.toLowerCase() !== name.toLowerCase(),
          );
          if (args.enabled === true) selected.tags.push(name);
        }
        demoPager.changed();
        break;
      }
      case "create_local_folder": {
        const name = String(args.name ?? "").trim();
        if (
          !name ||
          name.length > 120 ||
          name === "全部存档" ||
          /[\u0000-\u001f\u007f]/.test(name)
        )
          throw new Error(t("file.error.enterLocalFolderName"));
        if (
          demo.folders.some(
            (folder) => folder.toLowerCase() === name.toLowerCase(),
          ) ||
          demo.messages.some(
            (mail) => mail.localFolder.toLowerCase() === name.toLowerCase(),
          )
        )
          throw new Error("已有同名本地文件夹");
        demo.folders.push(name);
        result = name;
        break;
      }
      case "rename_local_folder": {
        const current = String(args.current);
        const replacement = String(args.replacement).trim();
        if (
          !current.trim() ||
          current === "全部存档" ||
          !replacement ||
          replacement.length > 120 ||
          current === replacement
        )
          throw new Error(t("file.error.enterLocalFolderName"));
        if (
          demo.folders.some(
            (folder) =>
              folder.toLowerCase() === replacement.toLowerCase() &&
              folder.toLowerCase() !== current.toLowerCase(),
          ) ||
          demo.messages.some(
            (mail) =>
              mail.localFolder.toLowerCase() === replacement.toLowerCase() &&
              mail.localFolder.toLowerCase() !== current.toLowerCase(),
          )
        )
          throw new Error("已有同名本地文件夹");
        if (
          !demo.folders.some(
            (folder) => folder.toLowerCase() === current.toLowerCase(),
          ) &&
          !demo.messages.some(
            (mail) => mail.localFolder.toLowerCase() === current.toLowerCase(),
          )
        )
          throw new Error("本地文件夹不存在");
        for (const mail of demo.messages)
          if (mail.localFolder.toLowerCase() === current.toLowerCase())
            mail.localFolder = replacement;
        demo.folders = demo.folders.map((folder) =>
          folder.toLowerCase() === current.toLowerCase() ? replacement : folder,
        );
        break;
      }
      case "delete_local_folder": {
        const folder = String(args.folder);
        if (!folder || folder === "全部存档")
          throw new Error("本地文件夹不存在");
        const affected = demo.messages.filter(
          (mail) => mail.localFolder.toLowerCase() === folder.toLowerCase(),
        );
        const folderExists = demo.folders.some(
          (name) => name.toLowerCase() === folder.toLowerCase(),
        );
        if (!affected.length && !folderExists)
          throw new Error("本地文件夹不存在");
        const ids = new Set(affected.map((mail) => mail.id));
        demo.messages = demo.messages.filter((mail) => !ids.has(mail.id));
        demo.folders = demo.folders.filter(
          (value) => value.toLowerCase() !== folder.toLowerCase(),
        );
        result = affected.length;
        break;
      }
      case "mark_folder_read": {
        const folder = String(args.folder);
        const delimiter = String(args.delimiter);
        let changed = 0;
        for (const mail of demo.messages) {
          if (
            mail.accountId !== args.accountId ||
            mail.isRead ||
            mail.trashed ||
            (args.starred
              ? !mail.starred
              : mail.sourceFolder !== folder &&
                !(
                  args.tree &&
                  delimiter &&
                  mail.sourceFolder.startsWith(folder + delimiter)
                ))
          )
            continue;
          mail.isRead = true;
          changed++;
        }
        result = changed;
        break;
      }
      case "save_rules":
        demo.rules = args.rules as Rule[];
        break;
      case "folder_settings":
        result = { folders: await call("account_folders", args), mappings: [] };
        break;
      case "archive_jobs":
        result = [];
        break;
      case "queue_archives":
      case "archive_job_action":
        throw new Error(t("demo.modeNotDownloadServer"));
      case "cancel_retention_inspection":
        return undefined as T;
      case "inspect_retention_budget":
        throw new Error(t("demo.sampleMailboxesNotConnect"));
      case "retention_settings": {
        const account = demo.accounts.find((a) => a.id === args.id);
        if (!account) throw new Error(t("demo.accountNotFound"));
        const folders = await call<import("./types").RemoteFolder[]>(
          "account_folders",
          args,
        );
        const overrides = JSON.parse(
          demoStorage.getItem(`${key}:retention:${args.id}`) || "[]",
        ) as import("./types").FolderRetention[];
        const mails = demo.messages.filter((m) => m.accountId === account.id);
        const saved = mails.filter((m) => m.savedLocally !== false);
        const wanted = folders
          .filter((f) => f.selectable)
          .filter((f) => {
            const override = overrides.find((o) => o.folder === f.name);
            return (
              (override?.saveLocally ?? account.saveLocally !== false) &&
              (!(f.roles || []).some((r) => ["junk", "trash"].includes(r)) ||
                override?.saveLocally === true)
            );
          });
        result = {
          account,
          defaultSave: account.saveLocally !== false,
          folders,
          overrides,
          summary: {
            dataDir: demo.dataDir,
            defaultDataDir: demo.dataDir,
            known: mails.length,
            saved: saved.length,
            savedBytes: saved.reduce((n, m) => n + m.size, 0),
            pending: mails.filter(
              (m) =>
                m.savedLocally === false &&
                wanted.some((f) => f.name === m.sourceFolder),
            ).length,
            failedJobs: 0,
            lastSync: account.lastSync,
            receiveError: account.error,
            warning: null,
          },
        };
        break;
      }
      case "save_retention": {
        const account = args.account as Account;
        const days = account.serverRetentionDays;
        if (
          days != null &&
          (!Number.isInteger(days) || days < 1 || days > 3650)
        )
          throw new Error(t("demo.enterServerRetentionDays"));
        demoStorage.setItem(
          `${key}:retention:${account.id}`,
          JSON.stringify(args.overrides),
        );
        const current = demo.accounts.find((a) => a.id === account.id);
        if (current) current.serverRetentionDays = days ?? null;
        break;
      }
      case "preview_rule": {
        const rule = { ...(args.rule as Rule), enabled: true };
        result = demo.messages.flatMap((mail) => {
          const state = ruleMatchState(rule, mail);
          if (
            state === "noMatch" ||
            (rule.actions?.length ? rule.actions : [rule]).some(
              (step) =>
                ["serverCopy", "serverMove"].includes(step.action) &&
                mail.sourceFolder !== step.sourceFolder,
            )
          )
            return [];
          return [
            state === "needsBody"
              ? `${mail.subject}（等待完整邮件核对）`
              : mail.subject,
          ];
        });
        break;
      }
      case "run_rules": {
        if (
          demo.rules.some(
            (r) =>
              r.enabled &&
              (r.actions?.length ? r.actions : [r]).some((step) =>
                ["serverCopy", "serverMove"].includes(step.action),
              ),
          )
        )
          throw new Error(t("demo.modeNotRunServer"));
        let count = 0;
        const planned = demo.messages.map((mail) => ({ ...mail }));
        const tags = demo.tags ?? [];
        for (const mail of planned) {
          for (const rule of demo.rules) {
            const state = ruleMatchState(rule, mail);
            if (state === "needsBody")
              throw new Error(t("demo.samplePreviewNotDownload"));
            if (state !== "match") continue;
            const steps = rule.actions?.length ? rule.actions : [rule];
            if (
              steps.some((step) =>
                ["save", "saveFolder"].includes(step.action),
              ) &&
              mail.savedLocally === false
            )
              throw new Error(t("demo.sampleDemonstratesSavingFiling"));
            for (const step of steps) {
              switch (step.action) {
                case "folder":
                case "saveFolder":
                  mail.localFolder = step.destination;
                  break;
                case "tag": {
                  const tag = findMailTag(tags, step.destination);
                  if (!tag) continue;
                  if (!findMailTag(mail.tags ?? [], tag)) {
                    mail.tags = [...(mail.tags ?? []), tag];
                  }
                  break;
                }
                case "read":
                  mail.isRead = true;
                  break;
                case "unread":
                  mail.isRead = false;
                  break;
                case "star":
                  mail.starred = true;
                  break;
                case "trash":
                  mail.trashed = true;
                  break;
              }
              count++;
            }
            if (rule.stop) break;
          }
        }
        demo.messages = planned;
        result = count;
        break;
      }
      case "save_draft": {
        const list = JSON.parse(
          demoStorage.getItem(key + "-drafts") || "[]",
        ) as Compose[];
        const draft = args.draft as Compose;
        demoStorage.setItem(
          key + "-drafts",
          JSON.stringify([draft, ...list.filter((d) => d.id !== draft.id)]),
        );
        break;
      }
      case "list_drafts":
        result = JSON.parse(demoStorage.getItem(key + "-drafts") || "[]");
        break;
      case "delete_draft": {
        const list = JSON.parse(
          demoStorage.getItem(key + "-drafts") || "[]",
        ) as Compose[];
        demoStorage.setItem(
          key + "-drafts",
          JSON.stringify(list.filter((d) => d.id !== args.id)),
        );
        break;
      }
      case "clear_drafts": {
        const list = JSON.parse(
          demoStorage.getItem(key + "-drafts") || "[]",
        ) as Compose[];
        const expected = args.drafts as Compose[];
        const ids = new Set(expected.map((draft) => draft.id));
        if (
          ids.size !== expected.length ||
          expected.some((draft) => {
            const current = list.find((item) => item.id === draft.id);
            return (
              !current || JSON.stringify(current) !== JSON.stringify(draft)
            );
          })
        )
          throw new Error(t("demo.draftListContentChanged"));
        demoStorage.setItem(
          key + "-drafts",
          JSON.stringify(list.filter((draft) => !ids.has(draft.id))),
        );
        result = { deleted: ids.size, cleanupPending: 0 };
        break;
      }
      case "account_action":
        if (args.remove) {
          const accountId = String(args.id);
          const deleteArchives = args.deleteArchives === true;
          if (deleteArchives) {
            const mails = demo.messages.filter(
              (m) => m.accountId === accountId && m.savedLocally !== false,
            );
            const token = JSON.stringify(
              mails
                .map((m) => [
                  m.id,
                  m.hash,
                  !demo!.accounts.some((a) => a.id === m.accountId) ||
                    m.sourceFolder === "Sent",
                ])
                .sort(),
            );
            if (
              mails.length !== args.expectedCount ||
              token !== args.expectedToken
            )
              throw new Error(t("demo.archiveScopeChangedReview"));
            const deleted = mails.length;
            demo.messages = demo.messages.filter(
              (m) => m.accountId !== accountId,
            );
            result = {
              deleted,
              offlineRemoved: deleted,
              freedBytes: 0,
              cleanupPending: false,
            };
          } else {
            result = {
              deleted: 0,
              offlineRemoved: 0,
              freedBytes: 0,
              cleanupPending: false,
            };
          }
          demo.accounts = demo.accounts.filter((a) => a.id !== accountId);
        } else {
          const a = demo.accounts.find((a) => a.id === args.id);
          if (a) a.enabled = !a.enabled;
        }
        break;
      case "edit_account": {
        const account = args.account as Snapshot["accounts"][number];
        const index = demo.accounts.findIndex((a) => a.id === account.id);
        if (index < 0) throw new Error(t("demo.accountNotFound"));
        if (demo.accounts[index].email !== account.email)
          throw new Error(t("demo.addNewAccountDifferent"));
        demo.accounts[index] = structuredClone(account);
        break;
      }
      case "list_contacts":
        result = JSON.parse(demoStorage.getItem(key + "-contacts") || "[]");
        break;
      case "save_contact": {
        const list = JSON.parse(
          demoStorage.getItem(key + "-contacts") || "[]",
        ) as Contact[];
        const c = args.contact as Contact;
        if (
          list.some(
            (x) =>
              x.id !== c.id && x.email.toLowerCase() === c.email.toLowerCase(),
          )
        )
          throw new Error(t("contacts.action.emailAddressAlreadyExists"));
        demoStorage.setItem(
          key + "-contacts",
          JSON.stringify([c, ...list.filter((x) => x.id !== c.id)]),
        );
        break;
      }
      case "delete_contact": {
        const list = JSON.parse(
          demoStorage.getItem(key + "-contacts") || "[]",
        ) as Contact[];
        demoStorage.setItem(
          key + "-contacts",
          JSON.stringify(list.filter((x) => x.id !== args.id)),
        );
        break;
      }
      case "contact_suggestions": {
        const saved = JSON.parse(
          demoStorage.getItem(key + "-contacts") || "[]",
        ) as Contact[];
        const addresses = [
          ...demo.messages.flatMap((m) => parseAddresses(m.sender)),
          ...saved,
        ];
        result = [
          ...new Map(addresses.map((a) => [a.email.toLowerCase(), a])).values(),
        ] satisfies Address[];
        break;
      }
      case "rule_runs":
        result = [];
        break;
      case "rule_run_action":
        throw new Error(t("demo.samplePreviewNotRun"));
      case "folder_health":
      case "sync_failures":
      case "directory_operations":
      case "rule_executions":
        result = [];
        break;
      case "sync_failure_action":
      case "record_frontend_error":
        result = null;
        break;
      case "classify_mail_images":
        result = {};
        break;
      case "diagnostic_log_status":
        result = {
          path: "演示模式不写入本机日志文件",
          fileCount: 0,
          totalBytes: 0,
        };
        break;
      case "export_diagnostic_log":
      case "open_log_dir":
        throw new Error(t("diagnostics.diagnosticLogExportAvailable"));
      case "reorder_accounts": {
        const ids = Array.isArray(args.ids)
          ? args.ids.map((id) => String(id))
          : [];
        const byId = new Map(demo.accounts.map((a) => [a.id, a]));
        const next: Account[] = [];
        const seen = new Set<string>();
        for (const id of ids) {
          const item = byId.get(id);
          if (item && !seen.has(id)) {
            next.push(item);
            seen.add(id);
          }
        }
        for (const account of demo.accounts) {
          if (!seen.has(account.id)) next.push(account);
        }
        demo.accounts = next;
        result = null;
        break;
      }
      case "copy_sources":
        result = [
          demo.messages.find((m) => m.id === args.id)?.sourceFolder,
        ].filter(Boolean);
        break;
      case "queue_server_copy":
      case "queue_server_move":
      case "directory_operation_action":
      case "retry_rule_execution":
        throw new Error(t("demo.modeNotPerformServer"));
      case "server_operations":
        result = { pending: 0, blocked: 0, completed: 0, items: [] };
        break;
      case "list_outbox":
        result = (
          JSON.parse(
            demoStorage.getItem(key + "-outbox") || "[]",
          ) as OutboxRecord[]
        ).sort(
          (a, b) =>
            (Date.parse(b.updatedAt) || 0) - (Date.parse(a.updatedAt) || 0),
        );
        break;
      case "queue_send":
      case "schedule_mail": {
        const draft = args.draft as Compose;
        const scheduledAt =
          command === "queue_send"
            ? new Date(Date.now() + 8000).toISOString()
            : (args.scheduledAt as string);
        if (
          new Date(scheduledAt).getTime() <= Date.now() ||
          !Number.isFinite(new Date(scheduledAt).getTime())
        )
          throw new Error(t("outbox.schedule.chooseFutureSendTime"));
        const records = JSON.parse(
          demoStorage.getItem(key + "-outbox") || "[]",
        ) as OutboxRecord[];
        if (records.some((r) => r.id === draft.id))
          throw new Error(t("demo.scheduleAlreadyExistsReview"));
        records.unshift({
          id: draft.id,
          draft,
          status: "scheduled",
          scheduledAt,
          sendKind: command === "queue_send" ? "undo" : "scheduled",
          updatedAt: new Date().toISOString(),
          archived: false,
          error: "",
        });
        demoStorage.setItem(key + "-outbox", JSON.stringify(records));
        const drafts = JSON.parse(
          demoStorage.getItem(key + "-drafts") || "[]",
        ) as Compose[];
        demoStorage.setItem(
          key + "-drafts",
          JSON.stringify(drafts.filter((d) => d.id !== draft.id)),
        );
        if (command === "queue_send") result = scheduledAt;
        break;
      }
      case "send_queued_now": {
        const records = JSON.parse(
          demoStorage.getItem(key + "-outbox") || "[]",
        ) as OutboxRecord[];
        const record = records.find(
          (r) =>
            r.id === args.id &&
            r.status === "scheduled" &&
            r.sendKind === "undo",
        );
        if (!record) throw new Error(t("demo.undoPeriodEndedSending"));
        record.scheduledAt = new Date().toISOString();
        record.updatedAt = record.scheduledAt;
        demoStorage.setItem(key + "-outbox", JSON.stringify(records));
        break;
      }
      case "reschedule_mail":
      case "cancel_schedule": {
        const records = JSON.parse(
          demoStorage.getItem(key + "-outbox") || "[]",
        ) as OutboxRecord[];
        const record = records.find((r) => r.id === args.id);
        if (
          !record ||
          !["scheduled", "overdue", "paused"].includes(record.status)
        )
          throw new Error(t("demo.scheduleUnableChanged"));
        if (command === "cancel_schedule") {
          record.status = "cancelled";
          result = { ...record.draft, id: crypto.randomUUID() };
          const drafts = JSON.parse(
            demoStorage.getItem(key + "-drafts") || "[]",
          ) as Compose[];
          demoStorage.setItem(
            key + "-drafts",
            JSON.stringify([result, ...drafts]),
          );
        } else {
          const at = new Date(args.scheduledAt as string);
          if (!Number.isFinite(at.getTime()) || at.getTime() <= Date.now())
            throw new Error(t("outbox.schedule.chooseFutureSendTime"));
          record.scheduledAt = at.toISOString();
          record.status = "scheduled";
          record.error = "";
        }
        record.updatedAt = new Date().toISOString();
        demoStorage.setItem(key + "-outbox", JSON.stringify(records));
        break;
      }
      case "desktop_settings":
        result = {
          autoStart: demoStorage.getItem(key + "-auto-start") === "true",
          autoStartAvailable: true,
        };
        break;
      case "set_auto_start":
        demoStorage.setItem(key + "-auto-start", String(args.enabled));
        break;
      case "test_notification":
        break;
      case "get_translation_settings":
        result = JSON.parse(
          demoStorage.getItem(key + "-translation") || "null",
        );
        break;
      case "save_translation_settings": {
        const input = args.config as Record<string, unknown>;
        const config = {
          baseUrl: String(input.baseUrl || ""),
          model: String(input.model || ""),
          targetLanguage: String(input.targetLanguage || "zh-CN"),
          revision: crypto.randomUUID(),
          hasApiKey: false,
        };
        // Preview never stores credentials or calls a model, even if a key is typed.
        demoStorage.setItem(key + "-translation", JSON.stringify(config));
        result = config;
        break;
      }
      case "clear_translation_cache": {
        const config = JSON.parse(
          demoStorage.getItem(key + "-translation") || "null",
        );
        if (config)
          demoStorage.setItem(
            key + "-translation",
            JSON.stringify({ ...config, revision: crypto.randomUUID() }),
          );
        break;
      }
      case "cancel_translation":
        break;
      case "get_translation_models":
        result = [
          { id: "demo-model", name: "演示模型" },
          { id: "demo-model-2", name: "演示模型 2" },
        ];
        break;
      case "test_translation_settings":
        result = [{ id: "p0_t0", text: "【演示结果】未连接真实模型。" }];
        demo.logs.unshift(
          "大模型翻译连接测试完成：【演示记录】未连接真实模型。",
        );
        demo.logs = demo.logs.slice(0, 30);
        break;
      case "list_work_projects": {
        const projects: WorkProject[] = JSON.parse(
          demoStorage.getItem(key + "-work-projects") || "[]",
        );
        const items: WorkItem[] = JSON.parse(
          demoStorage.getItem(key + "-work-items") || "[]",
        );
        for (const item of items) {
          if (item.project && !projects.some((p) => p.name === item.project))
            projects.push({
              id: crypto.randomUUID(),
              revision: 1,
              name: item.project,
            });
        }
        demoStorage.setItem(key + "-work-projects", JSON.stringify(projects));
        result = projects;
        break;
      }
      case "save_work_project":
      case "delete_work_project": {
        const projects: WorkProject[] = JSON.parse(
          demoStorage.getItem(key + "-work-projects") || "[]",
        );
        const project = args.project as WorkProject | undefined;
        const existing = projects.find(
          (p) => p.id === (project?.id ?? args.id),
        );
        if (
          (existing?.revision ?? 0) !== (project?.revision ?? args.revision) ||
          (!project && !existing)
        )
          throw new Error(t("demo.workProjectChangedReload"));
        const name = project?.name.trim() ?? "";
        if (project && (!name || name.length > 80))
          throw new Error(t("workbench.project.enterProjectName"));
        if (
          project &&
          projects.some(
            (p) =>
              p.id !== project.id &&
              p.name.toLocaleLowerCase() === name.toLocaleLowerCase(),
          )
        )
          throw new Error(t("workbench.project.nameAlreadyExists"));
        const items: WorkItem[] = JSON.parse(
          demoStorage.getItem(key + "-work-items") || "[]",
        );
        const nextItems = items.map((item) =>
          existing && item.project === existing.name && existing.name !== name
            ? workItemForStorage({
                ...item,
                project: name,
                revision: item.revision + 1,
              })
            : workItemForStorage(item),
        );
        const nextProjects = projects.filter(
          (p) => p.id !== (project?.id ?? args.id),
        );
        if (project)
          nextProjects.push({
            ...project,
            name,
            revision: project.revision + 1,
          });
        demoStorage.setItem(
          key + "-work-projects",
          JSON.stringify(nextProjects),
        );
        demoStorage.setItem(key + "-work-items", JSON.stringify(nextItems));
        result = {
          projects: nextProjects,
          items: withWorkMailSubjects(nextItems),
        };
        break;
      }
      case "list_work_items":
        result = withWorkMailSubjects(
          JSON.parse(demoStorage.getItem(key + "-work-items") || "[]"),
        );
        break;
      case "save_work_item":
      case "delete_work_item": {
        const items: WorkItem[] = JSON.parse(
          demoStorage.getItem(key + "-work-items") || "[]",
        );
        const item = args.item as WorkItem | undefined;
        const id = item?.id ?? args.id;
        const existing = items.find((entry) => entry.id === id);
        if ((existing?.revision ?? 0) !== (item?.revision ?? args.revision))
          throw new Error(t("demo.workItemChangedReload"));
        const remaining = items.filter((entry) => entry.id !== id);
        if (item) {
          const saved = workItemForStorage({
            ...item,
            revision: item.revision + 1,
          });
          remaining.push(saved);
          result = withWorkMailSubjects([saved])[0];
        }
        demoStorage.setItem(key + "-work-items", JSON.stringify(remaining));
        break;
      }
      case "run_mail_ai": {
        const input = args.input as {
          kind: string;
          body?: string;
          reference?: string;
          paragraphs?: string[];
          instructions?: string[];
        };
        if (input.kind === "report") {
          throw new Error(t("demo.aiWorkReportsRequire"));
        }
        const instruction = input.instructions?.at(-1) ?? "";
        const existing = input.paragraphs?.[0] ?? "";
        const excerpt =
          input.body?.trim().split(/\n+/).filter(Boolean).slice(0, 2) ?? [];
        result =
          input.kind === "summary"
            ? {
                conclusion: t("demo.simulatedEmailSummary"),
                points: excerpt.map((line) => line.slice(0, 120)),
                reminders:
                  input.reference &&
                  input.body?.includes(
                    "请在 2026 年 10 月 28 日前反馈第一版设计。",
                  )
                    ? [
                        {
                          title: t("demo.sampleDesignReview"),
                          date: "2026-10-28",
                          time: "",
                          evidence:
                            "请在 2026 年 10 月 28 日前反馈第一版设计。",
                        },
                      ]
                    : [],
              }
            : {
                message: t("demo.simulatedRevision"),
                reasoning: t("demo.reasoningReviewedEditableBody"),
                edits: [
                  {
                    index: 0,
                    text: /English|英文/i.test(instruction)
                      ? "Thank you. Please let me know if you have any questions."
                      : /short|精简/i.test(instruction) && existing
                        ? existing.split(/[。.!！]/)[0].slice(0, 35) ||
                          existing.slice(0, 35)
                        : t("demo.thankPleaseLetMe"),
                  },
                ],
              };
        break;
      }
      case "translate_mail_parts":
        result = (args.parts as { id: string; text: string }[]).map((part) => {
          const tokens =
            part.text.match(/\[\[(?:CODE|LINK|KEEP)\d*_\d+\]\]/g) || [];
          return {
            id: part.id,
            text: tokens.length
              ? `【演示译文】这是用于预览的虚构翻译（${tokens.join(" ")}），不连接真实模型。`
              : "【演示译文】这是用于预览的虚构翻译，不连接真实模型。",
          };
        });
        demo.logs.unshift(
          "大模型正文翻译批次完成：【演示记录】仅使用虚构译文，未连接真实模型。",
        );
        demo.logs = demo.logs.slice(0, 30);
        break;
      case "list_pgp_keys": {
        const stored = JSON.parse(
          demoStorage.getItem(key + "-pgp-keys") || "[]",
        );
        result = stored;
        break;
      }
      case "generate_pgp_key": {
        const stored = JSON.parse(
          demoStorage.getItem(key + "-pgp-keys") || "[]",
        ) as Record<string, unknown>[];
        const fp = Array.from({ length: 40 }, () =>
          Math.floor(Math.random() * 16)
            .toString(16)
            .toUpperCase(),
        ).join("");
        const email = String(args.email || "").toLowerCase();
        const name = String(args.name || "");
        const item = {
          fingerprint: fp,
          keyId: fp.slice(-16),
          email,
          emails: email ? [email] : [],
          userIds: [name ? `${name} <${email}>` : `<${email}>`],
          accountId: String(args.accountId || ""),
          isSecret: true,
          hasSavedPassphrase: Boolean(args.passphrase),
          isPassphraseProtected: Boolean(args.passphrase),
          algorithm:
            args.algorithm === "rsa4096" ? "RSA" : "Ed25519 / Curve25519",
          createdAt: new Date().toISOString(),
          expiresAt: "",
          expired: false,
          revoked: false,
          source: "generated",
          updatedAt: new Date().toISOString(),
        };
        stored.unshift(item);
        demoStorage.setItem(key + "-pgp-keys", JSON.stringify(stored));
        result = item;
        break;
      }
      case "import_pgp_keys":
      case "import_pgp_key_from_file":
      case "import_pgp_key_from_attachment": {
        const stored = JSON.parse(
          demoStorage.getItem(key + "-pgp-keys") || "[]",
        ) as Record<string, unknown>[];
        const fp = Array.from({ length: 40 }, () =>
          Math.floor(Math.random() * 16)
            .toString(16)
            .toUpperCase(),
        ).join("");
        const item = {
          fingerprint: fp,
          keyId: fp.slice(-16),
          email: "demo-contact@example.com",
          emails: ["demo-contact@example.com"],
          userIds: ["Demo Contact <demo-contact@example.com>"],
          accountId: String(args.accountId || ""),
          isSecret: false,
          hasSavedPassphrase: false,
          isPassphraseProtected: false,
          algorithm: "Ed25519 / Curve25519",
          createdAt: new Date().toISOString(),
          expiresAt: "",
          expired: false,
          revoked: false,
          source: "imported",
          updatedAt: new Date().toISOString(),
        };
        stored.push(item);
        demoStorage.setItem(key + "-pgp-keys", JSON.stringify(stored));
        result = { imported: [item], passphraseRequiredFingerprints: [] };
        break;
      }
      case "bind_pgp_account_key": {
        const stored = JSON.parse(
          demoStorage.getItem(key + "-pgp-keys") || "[]",
        ) as Record<string, unknown>[];
        for (const item of stored) {
          if (item.accountId === args.accountId) item.accountId = "";
          if (item.fingerprint === args.fingerprint)
            item.accountId = String(args.accountId || "");
        }
        demoStorage.setItem(key + "-pgp-keys", JSON.stringify(stored));
        break;
      }
      case "export_pgp_public_key":
        result =
          "-----BEGIN PGP PUBLIC KEY BLOCK-----\n\nDemoPublicKeyPreviewOnly\n-----END PGP PUBLIC KEY BLOCK-----\n";
        break;
      case "export_pgp_secret_key":
      case "save_pgp_key_file":
        throw new Error(t("demo.desktopFeaturesUnavailableWeb"));
      case "delete_pgp_key": {
        const stored = (
          JSON.parse(demoStorage.getItem(key + "-pgp-keys") || "[]") as Record<
            string,
            unknown
          >[]
        ).filter((item) => item.fingerprint !== args.fingerprint);
        demoStorage.setItem(key + "-pgp-keys", JSON.stringify(stored));
        break;
      }
      case "unlock_pgp_key":
      case "lock_pgp_session":
        break;
      case "check_pgp_compose": {
        const stored = JSON.parse(
          demoStorage.getItem(key + "-pgp-keys") || "[]",
        ) as {
          fingerprint: string;
          email: string;
          emails: string[];
          userIds: string[];
          accountId: string;
          isSecret: boolean;
          expired: boolean;
          revoked: boolean;
          algorithm: string;
        }[];
        const sender = stored.find(
          (k) =>
            k.isSecret && (!args.accountId || k.accountId === args.accountId),
        );
        const recips = ((args.recipients as string[]) || []).map((raw) => {
          const email = raw.trim().toLowerCase();
          const match = stored.find((k) =>
            k.emails.some((e) => e.toLowerCase() === email),
          );
          return {
            email,
            hasKey: !!match && !match.expired && !match.revoked,
            fingerprint: match?.fingerprint ?? "",
            userId: match?.userIds[0] ?? "",
            expired: match?.expired ?? false,
            revoked: match?.revoked ?? false,
            algorithm: match?.algorithm ?? "",
          };
        });
        const missingEmails = recips
          .filter((r) => !r.hasKey)
          .map((r) => r.email);
        result = {
          senderHasSecretKey: !!sender,
          senderFingerprint: sender?.fingerprint ?? "",
          senderPassphraseNeeded: false,
          recipients: recips,
          allRecipientsReady: recips.length > 0 && missingEmails.length === 0,
          missingEmails,
        };
        break;
      }
      case "get_interface_language":
        result = demoStorage.getItem(key + "-interface-language") || "zh-CN";
        break;
      case "set_interface_language":
        if (!["zh-CN", "en"].includes(String(args.language)))
          throw new Error("Invalid interface language");
        demoStorage.setItem(key + "-interface-language", String(args.language));
        break;
      case "get_preferences":
        result = readDemoPreferences();
        break;
      case "set_ai_enabled":
      case "set_mail_tabs_enabled":
        demoStorage.setItem(
          key + "-preferences",
          JSON.stringify({
            ...readDemoPreferences(),
            [command === "set_ai_enabled" ? "aiEnabled" : "mailTabsEnabled"]:
              args.enabled === true,
          }),
        );
        break;
      case "reading_cache_status":
      case "clear_reading_cache": {
        const preferences = JSON.parse(
          demoStorage.getItem(key + "-preferences") ||
            '{"readingCacheDays":30,"readingCacheLimitMb":1024}',
        ) as Record<string, unknown>;
        result = {
          entries: 0,
          bytes: 0,
          limitBytes:
            Number(preferences.readingCacheLimitMb || 1024) * 1024 * 1024,
          retentionDays: Number(preferences.readingCacheDays ?? 30),
        };
        break;
      }
      case "save_preferences": {
        const previous = JSON.parse(
          demoStorage.getItem(key + "-preferences") || "{}",
        ) as Record<string, unknown>;
        demoStorage.setItem(
          key + "-preferences",
          JSON.stringify({
            ...(args.preferences as Record<string, unknown>),
            aiEnabled: previous.aiEnabled,
            mailTabsEnabled: previous.mailTabsEnabled,
            ...(Object.hasOwn(previous, "proxy")
              ? { proxy: previous.proxy }
              : {}),
          }),
        );
        break;
      }
      case "save_network_proxy": {
        const preferences = JSON.parse(
          demoStorage.getItem(key + "-preferences") ||
            '{"syncIntervalMinutes":5,"newMailNotifications":true,"sendResultNotifications":true}',
        );
        demoStorage.setItem(
          key + "-preferences",
          JSON.stringify({ ...preferences, proxy: args.proxy }),
        );
        break;
      }
      case "archive_deletion_preview": {
        const mails = demo.messages.filter(
          (m) =>
            m.savedLocally !== false &&
            (!args.accountId || m.accountId === args.accountId),
        );
        const scopes = new Map<
          string,
          { accountId: string; name: string; email: string; count: number }
        >();
        for (const m of mails) {
          const scope = scopes.get(m.accountId) || {
            accountId: m.accountId,
            name:
              demo.accounts.find((a) => a.id === m.accountId)?.name ||
              "已移除账号",
            email: m.accountEmail,
            count: 0,
          };
          scope.count++;
          scopes.set(m.accountId, scope);
        }
        result = {
          count: mails.length,
          bytes: mails.reduce((n, m) => n + m.size, 0),
          offlineOnly: mails.filter(
            (m) =>
              !demo!.accounts.some((a) => a.id === m.accountId) ||
              m.sourceFolder === "Sent",
          ).length,
          reviewToken: JSON.stringify(
            mails
              .map((m) => [
                m.id,
                m.hash,
                !demo!.accounts.some((a) => a.id === m.accountId) ||
                  m.sourceFolder === "Sent",
              ])
              .sort(),
          ),
          accounts: [...scopes.values()],
        };
        break;
      }
      case "delete_local_archives": {
        const mails = demo.messages.filter(
          (m) =>
            m.savedLocally !== false &&
            (!args.accountId || m.accountId === args.accountId),
        );
        const token = JSON.stringify(
          mails
            .map((m) => [
              m.id,
              m.hash,
              !demo!.accounts.some((a) => a.id === m.accountId) ||
                m.sourceFolder === "Sent",
            ])
            .sort(),
        );
        if (mails.length !== args.expectedCount || token !== args.expectedToken)
          throw new Error(t("demo.archiveScopeChangedReview"));
        if (!mails.length) throw new Error(t("demo.selectedScopeNoLocal"));
        let offlineRemoved = 0;
        const offline = new Set<string>();
        for (const m of mails) {
          if (
            !demo.accounts.some((a) => a.id === m.accountId) ||
            m.sourceFolder === "Sent"
          ) {
            offline.add(m.id);
            offlineRemoved++;
          } else {
            m.savedLocally = false;
            m.body = "";
          }
        }
        demo.messages = demo.messages.filter((m) => !offline.has(m.id));
        if (args.stopSaving)
          for (const a of demo.accounts)
            if (!args.accountId || a.id === args.accountId)
              a.saveLocally = false;
        result = {
          deleted: mails.length,
          offlineRemoved,
          freedBytes: mails.reduce((n, m) => n + m.size, 0),
          cleanupPending: false,
        };
        break;
      }
      case "archive_health":
        result = {
          checked: demo.messages.length,
          healthy: demo.messages.length,
          problems: [],
          checkedAt: new Date().toISOString(),
          mode: "deep",
          running: false,
          total: demo.messages.length,
          completed: true,
          cancelled: false,
          startedAt: new Date().toISOString(),
          problemCount: 0,
          error: "",
        };
        break;
      case "archive_verification_status":
      case "start_archive_verification":
      case "cancel_archive_verification":
        result = {
          checked: demo.messages.length,
          healthy: demo.messages.length,
          problems: [],
          checkedAt: new Date().toISOString(),
          mode: args.mode === "fast" ? "fast" : "deep",
          running: false,
          total: demo.messages.length,
          completed: command !== "cancel_archive_verification",
          cancelled: command === "cancel_archive_verification",
          startedAt: new Date().toISOString(),
          problemCount: 0,
          error: "",
        };
        break;
      default:
        throw new Error(
          command === "send_mail"
            ? "演示模式不会发送真实邮件，请连接你的邮箱后使用。"
            : t("demo.featureDesktopApp"),
        );
    }
    if (
      ![
        "mail_conversation",
        "mail_detail",
        "mail_metadata",
        "account_folders",
        "sync_remote_folder",
        "list_drafts",
        "list_contacts",
        "get_preferences",
        "get_interface_language",
        "list_outbox",
        "server_operations",
        "folder_health",
        "sync_failures",
        "diagnostic_log_status",
        "directory_operations",
        "rule_executions",
        "folder_settings",
        "retention_settings",
        "archive_jobs",
        "eml_import_jobs",
        "get_file_associations",
        "get_default_mail_client",
        "copy_sources",
        "archive_tier_status",
        "reading_cache_status",
        "clear_reading_cache",
      ].includes(command)
    )
      demoStorage.setItem(key, JSON.stringify(demo));
    if (
      [
        "update_mail",
        "create_local_folder",
        "rename_local_folder",
        "delete_local_folder",
        "create_mail_tag",
        "rename_mail_tag",
        "delete_mail_tag",
        "set_mail_tag",
        "run_rules",
        "account_action",
        "edit_account",
        "queue_archives",
        "archive_job_action",
        "save_retention",
      ].includes(command)
    )
      demoPager.changed();
    notifyTranslationActivity(command);
    return result as T;
  }
  if (!native) throw new Error(t("demo.featureDesktopApp"));
  try {
    return await invoke<T>(command, args);
  } finally {
    notifyTranslationActivity(command);
  }
}
// EWS URL 自动发现（Exchange Autodiscover）：密码仅传给后端 NTLM 传输，不落存储。
export async function ewsAutodiscover(
  email: string,
  username: string,
  password: string,
): Promise<string> {
  return call<string>("ews_autodiscover", { email, username, password });
}
export function initialSnapshot() {
  return empty();
}
export function newDraft(accountId: string): Compose {
  return {
    id: crypto.randomUUID(),
    accountId,
    to: "",
    cc: "",
    bcc: "",
    subject: "",
    body: "",
    format: "rich",
    attachments: [],
  };
}
export type { Mail };
