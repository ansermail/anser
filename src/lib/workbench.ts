import { format } from "date-fns";
import { t } from "./i18n";

export const workStatuses = ["todo", "doing", "waiting", "done"] as const;
export const workPriorities = ["low", "normal", "high"] as const;
export type WorkStatus = (typeof workStatuses)[number];
export type WorkPriority = (typeof workPriorities)[number];
export type WorkProject = { id: string; revision: number; name: string };
export type WorkbenchData = { projects: WorkProject[]; items: WorkItem[] };

export type WorkItem = {
  id: string;
  revision: number;
  title: string;
  status: WorkStatus;
  priority: WorkPriority;
  project: string;
  date: string;
  time: string;
  reminderMinutes?: number;
  endDate?: string;
  important?: boolean;
  urgent?: boolean;
  checklist: { text: string; done: boolean }[];
  mailId: string;
  mailSubject?: string;
  notes: string;
};

export function workStatus(status: WorkStatus) {
  return {
    todo: t("workbench.item.notStarted"),
    doing: t("workbench.item.progress"),
    waiting: t("workbench.item.waitingReply"),
    done: t("common.completed"),
  }[status];
}

export function workPriority(priority: WorkPriority) {
  return {
    low: t("workbench.item.lowPriority"),
    normal: t("workbench.item.normalPriority"),
    high: t("workbench.item.highPriority"),
  }[priority];
}

export function workDate(date: Date) {
  return format(date, "yyyy-MM-dd");
}

export function updateWorkStatus(item: WorkItem, status: WorkStatus): WorkItem {
  if (!item.checklist.length) return { ...item, status };
  return {
    ...item,
    status,
    checklist: item.checklist.map((entry) => ({
      ...entry,
      done: status === "done",
    })),
  };
}

export function updateWorkChecklist(
  item: WorkItem,
  checklist: WorkItem["checklist"],
): WorkItem {
  if (!checklist.length) return { ...item, checklist };
  const status = checklist.every((entry) => entry.done)
    ? "done"
    : item.status === "done"
      ? "todo"
      : item.status;
  return { ...item, checklist, status };
}

export function newWorkItem(date: string): WorkItem {
  return {
    id: crypto.randomUUID(),
    revision: 0,
    title: "",
    status: "todo",
    priority: "normal",
    project: "",
    date,
    time: "",
    endDate: "",
    important: false,
    urgent: false,
    checklist: [],
    mailId: "",
    mailSubject: "",
    notes: "",
  };
}

export function totals(items: WorkItem[]) {
  return items.reduce(
    (sum, item) => ({
      done: sum.done + Number(item.status === "done"),
      checklist: sum.checklist + item.checklist.length,
      checked:
        sum.checked + item.checklist.filter((check) => check.done).length,
    }),
    { done: 0, checklist: 0, checked: 0 },
  );
}

export const workQuadrants = [
  {
    important: true,
    urgent: true,
    label: () => t("workbench.item.importantUrgent"),
  },
  {
    important: true,
    urgent: false,
    label: () => t("workbench.item.importantNotUrgent"),
  },
  {
    important: false,
    urgent: true,
    label: () => t("workbench.item.urgentNotImportant"),
  },
  {
    important: false,
    urgent: false,
    label: () => t("workbench.item.neitherImportantNorUrgent"),
  },
];

export function isWorkItemOnDate(item: WorkItem, date: string) {
  return item.date <= date && date <= (item.endDate || item.date);
}
