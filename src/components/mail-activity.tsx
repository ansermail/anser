import { useEffect, useId, useMemo, useRef, useState } from "react";
import { ArrowDownLeft, ArrowUpRight, Inbox, Mail, Send } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Progress } from "@/components/ui/progress";
import { SelectField, SelectOption } from "@/components/ui/select-field";
import { Skeleton } from "@/components/ui/skeleton";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import { mailActivity } from "@/lib/api";
import { dateLocale, t } from "@/lib/i18n";
import {
  activityCalendar,
  activityDateKey,
  type ActivityDirection,
  type MailActivity,
  type RankedContact,
} from "@/lib/mail-activity";
import type { Account } from "@/lib/types";
import type { CSSProperties, KeyboardEvent, Ref } from "react";

const directions = ["all", "received", "sent"] as const;
const labels = {
  all: "mail.activity.all",
  received: "mail.activity.received",
  sent: "mail.activity.sent",
} as const;
const metricIcons = { all: Mail, received: Inbox, sent: Send };

const movement: Record<string, number> = {
  ArrowLeft: -7,
  ArrowRight: 7,
  ArrowUp: -1,
  ArrowDown: 1,
};

function intensity(count: number) {
  if (count === 0) return 0;
  if (count < 5) return 1;
  if (count < 15) return 2;
  if (count < 30) return 3;
  return 4;
}

export interface ActivityScope {
  year: number | null;
  accountId: string;
  direction: ActivityDirection;
}

export function MailActivityOverview({
  accounts,
  scope,
  onScopeChange,
  revision,
  demo,
  selectedDay,
  onOpenDay,
  onBack,
  logoRef,
}: {
  accounts: Account[];
  scope: ActivityScope;
  onScopeChange: (scope: ActivityScope) => void;
  revision: number;
  demo: boolean;
  selectedDay: string;
  onOpenDay: (day: string) => void;
  onBack: () => void;
  logoRef: Ref<HTMLButtonElement>;
}) {
  const [today, setToday] = useState(() => activityDateKey(new Date()));
  useEffect(() => {
    const updateDay = () => setToday(activityDateKey(new Date()));
    const timer = window.setInterval(updateDay, 60_000);
    document.addEventListener("visibilitychange", updateDay);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", updateDay);
    };
  }, []);
  const currentYear = Number(today.slice(0, 4));
  const year = Math.min(scope.year ?? currentYear, currentYear);
  const accountId = accounts.some((account) => account.id === scope.accountId)
    ? scope.accountId
    : "";
  const [result, setResult] = useState<{
    year: number;
    accountId: string;
    demo: boolean;
    data: MailActivity | null;
  }>();
  const [firstYear, setFirstYear] = useState<number | null>(null);
  const [retry, setRetry] = useState(0);
  useEffect(() => {
    let active = true;
    void mailActivity(year, accountId)
      .then((data) => {
        if (!active) return;
        setFirstYear(data.firstYear);
        setResult({ year, accountId, demo, data });
      })
      .catch(() => {
        if (active) setResult({ year, accountId, demo, data: null });
      });
    return () => {
      active = false;
    };
  }, [year, accountId, revision, demo, today, retry]);
  const data =
    result?.year === year &&
    result.accountId === accountId &&
    result.demo === demo
      ? result.data
      : undefined;
  const years = Array.from(
    { length: currentYear - Math.min(firstYear ?? year, year) + 1 },
    (_, index) => currentYear - index,
  );
  const locale = dateLocale();
  const numbers = new Intl.NumberFormat(locale);
  const totals = Object.values(data?.days ?? {}).reduce(
    (sum, day) => ({
      received: sum.received + day.received,
      sent: sum.sent + day.sent,
    }),
    { received: 0, sent: 0 },
  );
  const titleId = useId();
  return (
    <section className="mail-activity-overview" aria-labelledby={titleId}>
      <div className="mail-activity-layout">
        <header className="mail-activity-header">
          <div className="flex min-w-0 items-center gap-3">
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  ref={logoRef}
                  type="button"
                  variant="ghost"
                  size="icon"
                  className="size-9 shrink-0 overflow-hidden rounded-lg p-0"
                  aria-label={t("mail.activity.backToWelcome")}
                  onClick={onBack}
                >
                  <img
                    className="size-full"
                    src={`${import.meta.env.BASE_URL}app-icon.png`}
                    alt=""
                    draggable={false}
                  />
                </Button>
              </TooltipTrigger>
              <TooltipContent>
                {t("mail.activity.backToWelcome")}
              </TooltipContent>
            </Tooltip>
            <h1 id={titleId} className="text-xl font-semibold tracking-tight">
              {t("mail.activity.title")}
            </h1>
          </div>
          <div className="flex min-w-0 flex-wrap items-center gap-2">
            <SelectField
              className="min-w-0 max-w-48"
              aria-label={t("mail.activity.account")}
              value={accountId}
              onValueChange={(value) =>
                onScopeChange({ ...scope, accountId: value })
              }
            >
              <SelectOption value="">
                {t("mail.activity.allAccounts")}
              </SelectOption>
              {accounts.map((account) => (
                <SelectOption key={account.id} value={account.id}>
                  {account.name || account.email}
                </SelectOption>
              ))}
            </SelectField>
            <SelectField
              aria-label={t("mail.activity.year")}
              value={year}
              onValueChange={(value) =>
                onScopeChange({ ...scope, year: Number(value) })
              }
            >
              {years.map((option) => (
                <SelectOption key={option} value={option}>
                  {t("mail.activity.calendarYear", { value0: option })}
                </SelectOption>
              ))}
            </SelectField>
          </div>
        </header>
        <dl className="mail-activity-totals">
          {directions.map((direction) => {
            const Icon = metricIcons[direction];
            return (
              <div key={direction} className="min-w-0 border-border">
                <dt className="flex items-center gap-1.5 text-xs text-muted-foreground">
                  <Icon className="size-3.5 shrink-0" aria-hidden="true" />
                  {direction === "all"
                    ? t("mail.activity.total")
                    : t(labels[direction])}
                </dt>
                <dd className="mt-1 text-2xl font-semibold tabular-nums">
                  {data
                    ? numbers.format(
                        direction === "all"
                          ? totals.received + totals.sent
                          : totals[direction],
                      )
                    : "—"}
                </dd>
              </div>
            );
          })}
        </dl>
        <Card className="gap-0 py-0">
          <CardContent className="flex flex-col gap-4 p-4">
            <div className="mail-activity-chart-header">
              <h2 className="text-sm font-medium">
                {t("mail.activity.daily")}
              </h2>
              <ToggleGroup
                type="single"
                size="sm"
                className="mail-activity-direction"
                aria-label={t("mail.activity.direction")}
                value={scope.direction}
                onValueChange={(value) => {
                  if (value)
                    onScopeChange({
                      ...scope,
                      direction: value as ActivityDirection,
                    });
                }}
              >
                {directions.map((direction) => (
                  <ToggleGroupItem key={direction} value={direction}>
                    {t(labels[direction])}
                  </ToggleGroupItem>
                ))}
              </ToggleGroup>
            </div>
            {data === undefined ? (
              <Skeleton
                className="h-32"
                role="status"
                aria-label={t("common.loading")}
              />
            ) : data === null ? (
              <div
                className="flex flex-wrap items-center gap-2 text-sm text-muted-foreground"
                role="status"
              >
                {t("mail.activity.loadFailed")}
                <Button
                  variant="outline"
                  size="sm"
                  onClick={() => {
                    setResult(undefined);
                    setRetry((value) => value + 1);
                  }}
                >
                  {t("common.reload")}
                </Button>
              </div>
            ) : (
              <ActivityGrid
                key={year}
                year={year}
                today={today}
                data={data}
                direction={scope.direction}
                selectedDay={selectedDay}
                onOpenDay={onOpenDay}
              />
            )}
          </CardContent>
        </Card>
        {data && (
          <div className="mail-activity-rankings">
            <ContactRanking
              contacts={data.topReceived ?? []}
              direction="received"
              numbers={numbers}
            />
            <ContactRanking
              contacts={data.topSent ?? []}
              direction="sent"
              numbers={numbers}
            />
          </div>
        )}
        <p className="text-xs text-muted-foreground">
          {t(demo ? "mail.activity.demoSource" : "mail.activity.source")}
        </p>
      </div>
    </section>
  );
}

function ContactRanking({
  contacts,
  direction,
  numbers,
}: {
  contacts: RankedContact[];
  direction: "received" | "sent";
  numbers: Intl.NumberFormat;
}) {
  const received = direction === "received";
  const Icon = received ? ArrowDownLeft : ArrowUpRight;
  return (
    <Card className="min-w-0 gap-0 py-0" data-contact-direction={direction}>
      <CardContent className="flex flex-col gap-3 p-4">
        <div className="flex items-center gap-2">
          <span
            className="grid size-7 shrink-0 place-items-center rounded-md bg-secondary text-primary"
            aria-hidden="true"
          >
            <Icon className="size-4" />
          </span>
          <h2 className="text-sm font-medium">
            {t(
              received ? "mail.activity.topReceived" : "mail.activity.topSent",
            )}
          </h2>
        </div>
        {contacts.length ? (
          <ol className="flex flex-col gap-2.5" role="list">
            {contacts.map((contact) => {
              const email = contact.email.toLowerCase();
              return (
                <li
                  key={JSON.stringify([email, contact.name])}
                  className="flex min-w-0 flex-col gap-1"
                >
                  <div className="flex min-w-0 items-center justify-between gap-2.5 text-xs">
                    <span
                      className="truncate"
                      title={contact.name ? `${email}\n${contact.name}` : email}
                    >
                      {email}
                    </span>
                    <span className="shrink-0 text-muted-foreground tabular-nums">
                      {t("mail.activity.messageCount", {
                        value0: numbers.format(contact.count),
                      })}
                    </span>
                  </div>
                  <Progress
                    className="h-1"
                    aria-hidden="true"
                    value={(contact.count / contacts[0].count) * 100}
                  />
                </li>
              );
            })}
          </ol>
        ) : (
          <p className="text-xs text-muted-foreground">
            {t(
              received
                ? "mail.activity.noReceivedContacts"
                : "mail.activity.noSentContacts",
            )}
          </p>
        )}
      </CardContent>
    </Card>
  );
}

function ActivityGrid({
  year,
  today,
  data,
  direction,
  selectedDay,
  onOpenDay,
}: {
  year: number;
  today: string;
  data: MailActivity;
  direction: ActivityDirection;
  selectedDay: string;
  onOpenDay: (day: string) => void;
}) {
  const calendar = useMemo(() => activityCalendar(year), [year]);
  const [focusedDay, setFocusedDay] = useState<number | null>(null);
  const [hoveredDay, setHoveredDay] = useState<number | null>(null);
  const grid = useRef<HTMLDivElement>(null);
  const locale = dateLocale();
  const monthFormat = new Intl.DateTimeFormat(locale, {
    month: "short",
    timeZone: "UTC",
  });
  const dateFormat = new Intl.DateTimeFormat(locale, {
    dateStyle: "medium",
    timeZone: "UTC",
  });
  const weekdayFormat = new Intl.DateTimeFormat(locale, {
    weekday: "short",
    timeZone: "UTC",
  });
  const numbers = new Intl.NumberFormat(locale);
  const countForDay = (key: string) => {
    const day = data.days[key];
    if (!day) return 0;
    return direction === "all" ? day.received + day.sent : day[direction];
  };
  const finalIndex = calendar.findIndex((day) => day.key === today);
  const maxIndex = finalIndex === -1 ? calendar.length - 1 : finalIndex;
  const selectedIndex = calendar.findIndex((day) => day.key === selectedDay);
  const tabIndex =
    focusedDay ?? (selectedIndex >= 0 ? selectedIndex : maxIndex);
  const inspectedIndex = hoveredDay ?? focusedDay ?? selectedIndex;
  const inspected = calendar[inspectedIndex];
  const label = (day: (typeof calendar)[number]) =>
    t("mail.activity.dayCount", {
      value0: dateFormat.format(day.date),
      value1: numbers.format(countForDay(day.key)),
    });
  const ring = (event: KeyboardEvent<HTMLButtonElement>, index: number) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey)
      return;
    const step = movement[event.key];
    if (!step) return;
    event.preventDefault();
    const next = index + step;
    if (next >= 0 && next <= maxIndex) {
      grid.current
        ?.querySelector<HTMLButtonElement>(`[data-day-index="${next}"]`)
        ?.focus();
    }
  };
  return (
    <>
      <div className="mail-activity-scroll">
        <div
          className="mail-activity-grid"
          style={
            { "--activity-weeks": calendar.at(-1)!.column } as CSSProperties
          }
          ref={grid}
          role="group"
          aria-label={t("mail.activity.daily")}
          onPointerLeave={() => setHoveredDay(null)}
          onBlur={(event) => {
            if (!event.currentTarget.contains(event.relatedTarget))
              setFocusedDay(null);
          }}
        >
          {calendar
            .filter((day) => day.date.getUTCDate() === 1)
            .map((day) => (
              <span
                className="mail-activity-month"
                key={day.key}
                style={{ gridColumn: day.column + 1 }}
                aria-hidden="true"
              >
                {monthFormat.format(day.date)}
              </span>
            ))}
          {[1, 3, 5, 7].map((row) => (
            <span
              className="mail-activity-weekday"
              key={row}
              style={{ gridRow: row + 1 }}
              aria-hidden="true"
            >
              {weekdayFormat.format(new Date(Date.UTC(2024, 0, row)))}
            </span>
          ))}
          {calendar.map((day, index) => {
            const style = { gridColumn: day.column + 1, gridRow: day.row + 1 };
            if (day.key > today) {
              return (
                <span
                  key={day.key}
                  className="mail-activity-cell"
                  data-future=""
                  style={style}
                  aria-hidden="true"
                />
              );
            }
            return (
              <Button
                key={day.key}
                type="button"
                variant="ghost"
                className="mail-activity-cell"
                data-level={intensity(countForDay(day.key))}
                data-day-index={index}
                style={style}
                aria-label={label(day)}
                aria-pressed={day.key === selectedDay}
                tabIndex={index === tabIndex ? 0 : -1}
                onFocus={() => setFocusedDay(index)}
                onPointerEnter={() => setHoveredDay(index)}
                onKeyDown={(event) => ring(event, index)}
                onClick={() => onOpenDay(day.key)}
              />
            );
          })}
        </div>
      </div>
      <div className="mail-activity-chart-footer text-xs text-muted-foreground tabular-nums">
        <span data-slot="activity-day-summary">
          {inspected
            ? label(inspected)
            : t("mail.activity.activeDays", {
                value0: numbers.format(
                  Object.keys(data.days).filter((day) => countForDay(day) > 0)
                    .length,
                ),
              })}
        </span>
        <div className="flex items-center gap-1.5" aria-hidden="true">
          {t("mail.activity.less")}
          {[0, 1, 2, 3, 4].map((level) => (
            <span
              className="mail-activity-swatch"
              key={level}
              data-level={level}
            />
          ))}
          {t("mail.activity.more")}
        </div>
      </div>
    </>
  );
}
