import { addDays, format, parseISO } from "date-fns";
import { parseAddresses } from "./addresses";
import type { Address, Mail } from "./types";

export type ActivityDirection = "all" | "received" | "sent";
export interface ActivityCounts {
  received: number;
  sent: number;
}
export interface RankedContact extends Address {
  count: number;
}
export interface MailActivity {
  firstYear: number | null;
  days: Record<string, ActivityCounts>;
  topReceived: RankedContact[];
  topSent: RankedContact[];
}

type ContactCounts = Map<string, Map<string, RankedContact>>;

function topContacts(counts: ContactCounts, distinguishSenders: boolean) {
  const ranked: RankedContact[] = [];
  for (const [email, names] of counts) {
    if (distinguishSenders) {
      for (const contact of names.values()) ranked.push(contact);
      continue;
    }
    const unnamed = names.get("");
    names.delete("");
    const named = [...names.values()];
    ranked.push({
      email,
      name: named.length === 1 ? named[0].name : "",
      count: named.reduce(
        (sum, contact) => sum + contact.count,
        unnamed?.count ?? 0,
      ),
    });
  }
  return ranked
    .sort(
      (a, b) =>
        b.count - a.count ||
        a.email.localeCompare(b.email) ||
        a.name.localeCompare(b.name),
    )
    .slice(0, 3);
}

export const activityDateKey = (date: Date) => format(date, "yyyy-MM-dd");

export function activityDayBounds(key: string) {
  const localDay = parseISO(key);
  // Construct consecutive local midnights independently so a DST change at
  // midnight on the selected day cannot move the next day's boundary.
  const nextKey = addDays(parseISO(key + "T12:00:00"), 1);
  return {
    dateFrom: localDay.toISOString(),
    dateBefore: parseISO(activityDateKey(nextKey)).toISOString(),
  };
}

export function demoMailActivity(
  messages: Mail[],
  year: number,
  accountId: string,
  now = new Date(),
): MailActivity {
  const today = activityDateKey(now);
  let firstYear: number | null = null;
  const days: MailActivity["days"] = {};
  const contacts: Record<"received" | "sent", ContactCounts> = {
    received: new Map(),
    sent: new Map(),
  };
  for (const mail of messages) {
    if (mail.trashed || mail.sourceFolder === "Drafts") continue;
    const date = new Date(mail.date);
    if (!Number.isFinite(date.getTime()) || date.getFullYear() < 1) continue;
    const day = activityDateKey(date);
    if (day > today) continue;
    const mailYear = date.getFullYear();
    firstYear = Math.min(firstYear ?? mailYear, mailYear);
    if (mailYear !== year || (accountId && mail.accountId !== accountId))
      continue;
    const counts = (days[day] ??= { received: 0, sent: 0 });
    const sent = mail.sourceFolder === "Sent";
    const direction = sent ? "sent" : "received";
    counts[direction]++;
    const counted = new Set<string>();
    for (const address of parseAddresses(
      sent ? mail.recipients : mail.sender,
    )) {
      const email = address.email.toLowerCase();
      if (counted.has(email)) continue;
      counted.add(email);
      const name =
        address.name.trim().toLowerCase() === email ? "" : address.name.trim();
      const nameKey = name.toLowerCase();
      const names =
        contacts[direction].get(email) ?? new Map<string, RankedContact>();
      const contact = names.get(nameKey) ?? { email, name, count: 0 };
      contact.count++;
      names.set(nameKey, contact);
      contacts[direction].set(email, names);
    }
  }
  return {
    firstYear,
    days,
    topReceived: topContacts(contacts.received, true),
    topSent: topContacts(contacts.sent, false),
  };
}

export function activityCalendar(year: number) {
  const start = new Date(0);
  start.setUTCFullYear(year, 0, 1);
  const offset = (start.getUTCDay() + 6) % 7;
  const day = new Date(start);
  const dates = [];
  while (day.getUTCFullYear() === year) {
    dates.push({
      key: day.toISOString().slice(0, 10),
      date: new Date(day),
      column: Math.floor((offset + dates.length) / 7) + 1,
      row: ((offset + dates.length) % 7) + 1,
    });
    day.setUTCDate(day.getUTCDate() + 1);
  }
  return dates;
}
