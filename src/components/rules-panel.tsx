import { calendarLocale, t, type TranslationKey } from "@/lib/i18n";
import { useConfirmation } from "@/hooks/use-confirmation";
import {
  Empty,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
  EmptyDescription,
  EmptyContent,
} from "./ui/empty";
import { SelectField, SelectOption } from "@/components/ui/select-field";
import { findMailTag } from "@/lib/mail-tags";
import { useEffect, useState } from "react";
import { format } from "date-fns";
import {
  Plus,
  ArrowDown,
  ArrowUp,
  ArrowRight,
  CalendarDays,
  LoaderCircle,
  SlidersHorizontal,
  Trash2,
  Play,
  Folder,
  Tag,
  Star,
  MailCheck,
  Pencil,
} from "lucide-react";
import { SidebarTrigger } from "./ui/sidebar";
import { Badge } from "./ui/badge";
import { Button, ButtonLabel } from "./ui/button";
import { Checkbox } from "./ui/checkbox";
import { Input } from "./ui/input";
import { Label } from "./ui/label";
import { Calendar } from "./ui/calendar";
import { Popover, PopoverContent, PopoverTrigger } from "./ui/popover";
import { ScrollArea } from "./ui/scroll-area";
import { Switch } from "./ui/switch";
import {
  Dialog,
  DialogContent,
  DialogFooter,
  DialogHeader,
  DialogTitle,
  DialogDescription,
} from "./ui/dialog";
import type {
  Condition,
  Rule,
  RuleAction,
  Snapshot,
  FolderSettings,
} from "@/lib/types";
import { call } from "@/lib/api";
import { toast } from "sonner";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "./ui/select";
import { RuleServerFolders } from "./rule-server-folders";
import { RuleExecutions } from "./rule-executions";
import { RuleRunsPanel } from "./rule-runs";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "./ui/tooltip";

const fields: { [key: string]: string } = {
  get sender() {
    return t("common.from");
  },
  get recipients() {
    return t("mail.field.to");
  },
  get cc() {
    return t("mail.field.cc");
  },
  get recipientsOrCc() {
    return t("rules.editor.cc");
  },
  get subject() {
    return t("common.subject");
  },
  get body() {
    return t("common.body");
  },
  get attachment() {
    return t("common.attachments");
  },
  get read() {
    return t("rules.editor.readStatus");
  },
  get starred() {
    return t("rules.editor.starStatus");
  },
  get priority() {
    return t("rules.editor.priority");
  },
  get date() {
    return t("rules.editor.messageDate");
  },
  get ageDays() {
    return t("rules.editor.ageDays");
  },
  get sizeKb() {
    return t("rules.editor.messageSizeKb");
  },
};
const choiceConditions: Record<string, [string, TranslationKey][]> = {
  attachment: [
    ["true", "common.attachments"],
    ["false", "rules.editor.noAttachments"],
  ],
  read: [
    ["true", "rules.editor.read"],
    ["false", "reader.unread"],
  ],
  starred: [
    ["true", "rules.editor.starred"],
    ["false", "rules.editor.notStarred"],
  ],
  priority: [
    ["high", "rules.editor.high"],
    ["normal", "rules.editor.normal"],
    ["low", "rules.editor.low"],
  ],
};
const conditionValueLabel = (c: Condition) => {
  const choice = choiceConditions[c.field]?.find(
    ([value]) => value === c.value,
  );
  return choice ? t(choice[1]) : t("common.format.quoted", { value0: c.value });
};
// This suffix is part of the existing preview_rule response.
const waitingPreviewSuffix = "（等待完整邮件核对）";
const conditionOperators: Record<string, string> = {
  get contains() {
    return t("rules.editor.contains");
  },
  get notContains() {
    return t("rules.editor.notContain");
  },
  get equals() {
    return t("rules.editor.equals");
  },
  get startsWith() {
    return t("rules.editor.starts");
  },
  get endsWith() {
    return t("rules.editor.ends");
  },
  get before() {
    return t("rules.editor.before");
  },
  get after() {
    return t("rules.editor.after");
  },
  get greaterThan() {
    return t("rules.editor.greater");
  },
  get lessThan() {
    return t("rules.editor.less");
  },
};
const actions: { [key: string]: string } = {
  get folder() {
    return t("archive.moveLocalFolder");
  },
  get tag() {
    return t("rules.editor.addTag");
  },
  get save() {
    return t("archive.saveCompleteMessageLocally");
  },
  get saveFolder() {
    return t("rules.editor.saveCompleteMessageFile");
  },
  get read() {
    return t("common.markRead");
  },
  get unread() {
    return t("reader.markUnread");
  },
  get star() {
    return t("rules.editor.addStar");
  },
  get trash() {
    return t("mail.folder.moveLocalTrash");
  },
  get serverCopy() {
    return t("rules.editor.copyServerFolder");
  },
  get serverMove() {
    return t("rules.editor.moveServerFolder");
  },
};
const ruleActions = (rule: Rule): RuleAction[] =>
  rule.actions?.length
    ? rule.actions
    : [
        {
          action: rule.action,
          destination: rule.destination,
          sourceFolder: rule.sourceFolder || "",
        },
      ];
const remoteAction = (step: RuleAction) =>
  step.action === "serverCopy" || step.action === "serverMove";

function canSaveRule(
  rule: Rule,
  accounts: Snapshot["accounts"],
  tags: string[],
) {
  if (
    rule.conditions.some(
      ({ field, value }) => field === "date" && !value.trim(),
    )
  )
    return false;
  const allSteps = ruleActions(rule);
  if (
    allSteps.some(
      (step) => step.action === "tag" && !findMailTag(tags, step.destination),
    )
  )
    return false;
  const steps = allSteps.filter(remoteAction);
  return (
    !steps.length ||
    (steps.every(
      ({ sourceFolder, destination }) => sourceFolder && destination,
    ) &&
      accounts.some(
        (a) =>
          a.id === rule.accountId &&
          a.enabled &&
          a.protocol === "imap" &&
          a.provider !== "gmail",
      ))
  );
}

function withActions(rule: Rule, next: RuleAction[]): Rule {
  const first = next[0];
  return {
    ...rule,
    actions: next,
    action: first.action,
    destination: first.destination,
    sourceFolder: first.sourceFolder,
  };
}
function ConditionDatePicker({
  value,
  onChange,
}: {
  value: string;
  onChange: (value: string) => void;
}) {
  const [open, setOpen] = useState(false);
  const selected = value ? new Date(`${value}T00:00:00`) : undefined;
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="outline"
          size="sm"
          className="condition-value justify-start"
          aria-label={t("rules.editor.conditionDate")}
        >
          <CalendarDays data-icon="inline-start" />
          <span className="truncate">
            {selected
              ? format(
                  selected,
                  calendarLocale().code === "en-US"
                    ? "MMM d, yyyy"
                    : "yyyy/MM/dd",
                  { locale: calendarLocale() },
                )
              : t("rules.editor.chooseDate")}
          </span>
        </Button>
      </PopoverTrigger>
      <PopoverContent
        align="start"
        className="w-auto max-h-[var(--radix-popover-content-available-height)] overflow-y-auto p-0"
        aria-label={t("rules.editor.selectConditionDate")}
      >
        <Calendar
          mode="single"
          selected={selected}
          onSelect={(date) => {
            if (!date) return;
            onChange(format(date, "yyyy-MM-dd"));
            setOpen(false);
          }}
          locale={calendarLocale()}
          captionLayout="dropdown"
          startMonth={new Date(1900, 0)}
          endMonth={new Date(2100, 11)}
          defaultMonth={selected}
          autoFocus
        />
      </PopoverContent>
    </Popover>
  );
}
export function RulesPanel({
  data,
  onChange,
  onShowTasks,
}: {
  data: Snapshot;
  onChange: () => void;
  onShowTasks: () => void;
}) {
  const [editing, setEditing] = useState<Rule | null>(null),
    [busy, setBusy] = useState(false),
    [saving, setSaving] = useState(false),
    [previewing, setPreviewing] = useState(false),
    [preview, setPreview] = useState<string[] | null>(null);
  const { askConfirmation, confirmationDialog } = useConfirmation();
  const hasEnabledRule = data.rules.some((rule) => rule.enabled);
  const remote = (r: Rule) => ruleActions(r).some(remoteAction);
  const tags = data.tags ?? [];
  const valid = editing !== null && canSaveRule(editing, data.accounts, tags);
  const [folderNames, setFolderNames] = useState<
    Record<string, Record<string, string>>
  >({});
  const remoteAccounts = [
    ...new Set(data.rules.filter(remote).map((r) => r.accountId)),
  ]
    .sort()
    .join(",");
  const waitingPreview =
    preview?.filter((s) => s.endsWith(waitingPreviewSuffix)).length ?? 0;
  const matchedPreview = (preview?.length ?? 0) - waitingPreview;
  useEffect(() => {
    let live = true;
    for (const id of remoteAccounts.split(",").filter(Boolean))
      void call<FolderSettings>("folder_settings", { id })
        .then((s) => {
          if (live)
            setFolderNames((names) => ({
              ...names,
              [id]: Object.fromEntries(
                s.folders.map((f) => [f.name, f.displayName]),
              ),
            }));
        })
        .catch(() => {});
    return () => {
      live = false;
    };
  }, [remoteAccounts]);
  const folderLabel = (r: Rule, path: string, fallback: string) =>
    folderNames[r.accountId]?.[path] ||
    (path === "INBOX" ? t("mail.folder.inbox") : fallback);
  async function save(rs: Rule[]) {
    try {
      await call("save_rules", { rules: rs });
      onChange();
      return true;
    } catch (e) {
      toast.error(String(e));
      return false;
    }
  }
  async function run() {
    setBusy(true);
    try {
      const n = await call<number>("run_rules");
      toast.success(t("rules.editor.executedQueuedRuleActions", { value0: n }));
      onChange();
    } catch (e) {
      toast.error(String(e));
    } finally {
      setBusy(false);
    }
  }
  function move(i: number, d: number) {
    const rs = [...data.rules];
    [rs[i], rs[i + d]] = [rs[i + d], rs[i]];
    void save(rs);
  }
  function createRule() {
    setPreview(null);
    setEditing({
      id: crypto.randomUUID(),
      name: "",
      accountId: "",
      enabled: true,
      mode: "all",
      conditions: [{ field: "subject", operator: "contains", value: "" }],
      action: "folder",
      destination: "",
      actions: [{ action: "folder", destination: "", sourceFolder: "" }],
      stop: true,
    });
  }
  return (
    <section className="workspace-panel">
      <div className="panel-heading">
        <div className="page-title-row">
          <SidebarTrigger
            title={t("app.toggleSidebar")}
            aria-label={t("app.toggleSidebar")}
          />
          <h1>{t("rules.editor.mailRules")}</h1>
        </div>
        {data.rules.length > 0 && (
          <Button onClick={createRule}>
            <Plus size={16} />
            {t("rules.editor.newRule")}
          </Button>
        )}
      </div>
      <div className="info-strip">
        <SlidersHorizontal size={16} />
        <p className="min-w-0 flex-1">{t("rules.editor.rulesRunOrderLocal")}</p>
        <TooltipProvider>
          <Tooltip>
            <TooltipTrigger asChild>
              <span
                className="shrink-0"
                tabIndex={hasEnabledRule ? undefined : 0}
                aria-label={
                  hasEnabledRule
                    ? undefined
                    : t("rules.editor.enableRuleRunExisting")
                }
              >
                <Button
                  variant="ghost"
                  size="sm"
                  onClick={run}
                  disabled={busy || !hasEnabledRule}
                >
                  <Play size={14} />
                  {busy
                    ? t("rules.editor.running")
                    : t("rules.editor.runExistingMail")}
                </Button>
              </span>
            </TooltipTrigger>
            {!hasEnabledRule && (
              <TooltipContent>
                {t("rules.editor.enableRuleRunExisting")}
              </TooltipContent>
            )}
          </Tooltip>
        </TooltipProvider>
      </div>
      <div
        className={`rule-list ${data.rules.length ? "" : "rule-list-empty"}`}
      >
        {data.rules.map((r, i) => {
          const accountLabel = r.accountId
            ? data.accounts.find((account) => account.id === r.accountId)?.name
            : "";
          const steps = ruleActions(r);
          return (
            <article
              className={`rule-card ${r.enabled ? "" : "disabled-rule"}`}
              key={r.id}
            >
              <div className="rule-number">
                {String(i + 1).padStart(2, "0")}
              </div>
              <div className="rule-body">
                <div className="rule-title">
                  <h3 title={r.name}>{r.name}</h3>
                  {accountLabel && (
                    <Badge variant="outline" className="rule-badge">
                      {accountLabel}
                    </Badge>
                  )}
                  {r.stop && (
                    <Badge variant="secondary" className="rule-badge">
                      {t("rules.editor.stopMatch")}
                    </Badge>
                  )}
                </div>
                <div className="rule-flow">
                  <div className="rule-clauses">
                    {r.conditions.map((c, index) => (
                      <span className="rule-clause-group" key={index}>
                        {index > 0 && (
                          <span className="rule-connector">
                            {(r.mode === "all"
                              ? t("rules.editor.and")
                              : t("rules.editor.or")
                            ).trim()}
                          </span>
                        )}
                        <span className="rule-clause">
                          {t("rules.editor.value", {
                            value0: fields[c.field],
                            value1:
                              conditionOperators[c.operator] || c.operator,
                            value2: conditionValueLabel(c),
                          })}
                        </span>
                      </span>
                    ))}
                  </div>
                  <ArrowRight
                    size={13}
                    className="rule-flow-arrow"
                    aria-hidden="true"
                  />
                  <div className="rule-action">
                    {steps.map((step, index) => (
                      <span className="rule-outcome-group" key={index}>
                        {index > 0 && (
                          <ArrowRight
                            size={12}
                            className="rule-flow-arrow"
                            aria-hidden="true"
                          />
                        )}
                        <span className="rule-outcome">
                          {step.action === "folder" ||
                          step.action === "saveFolder" ||
                          step.action === "serverCopy" ||
                          step.action === "serverMove" ? (
                            <Folder size={13} aria-hidden="true" />
                          ) : step.action === "tag" ? (
                            <Tag size={13} aria-hidden="true" />
                          ) : step.action === "star" ? (
                            <Star size={13} aria-hidden="true" />
                          ) : (
                            <MailCheck size={13} aria-hidden="true" />
                          )}
                          <span>
                            {step.destination
                              ? t("rules.editor.quotedCondition", {
                                  value0: actions[step.action],
                                  value1: step.destination,
                                })
                              : actions[step.action]}
                          </span>
                        </span>
                      </span>
                    ))}
                  </div>
                </div>
              </div>
              <div className="rule-controls">
                <Switch
                  checked={r.enabled}
                  aria-label={t("rules.editor.enable", { value0: r.name })}
                  onCheckedChange={(v) =>
                    void save(
                      data.rules.map((x) =>
                        x.id === r.id ? { ...x, enabled: v } : x,
                      ),
                    )
                  }
                />
                <span className="rule-controls-divider" aria-hidden="true" />
                <div className="rule-control-buttons">
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    title={t("mail.list.move")}
                    disabled={i === 0}
                    onClick={() => move(i, -1)}
                  >
                    <ArrowUp size={15} />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    title={t("mail.list.moveDown")}
                    disabled={i === data.rules.length - 1}
                    onClick={() => move(i, 1)}
                  >
                    <ArrowDown size={15} />
                  </Button>
                  <Button
                    variant="ghost"
                    size="icon-sm"
                    title={t("rules.editor.editRule")}
                    onClick={() => {
                      setPreview(null);
                      setEditing(
                        withActions(structuredClone(r), ruleActions(r)),
                      );
                    }}
                  >
                    <Pencil size={14} />
                  </Button>
                </div>
              </div>
            </article>
          );
        })}
        {!data.rules.length && (
          <Empty>
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <SlidersHorizontal />
              </EmptyMedia>
              <EmptyTitle>{t("rules.editor.noMailRulesYet")}</EmptyTitle>
              <EmptyDescription>
                {t("rules.editor.filingProjectMailBills")}
              </EmptyDescription>
            </EmptyHeader>
            <EmptyContent>
              <Button onClick={createRule}>
                <Plus data-icon="inline-start" />
                {t("rules.editor.newRule")}
              </Button>
            </EmptyContent>
          </Empty>
        )}
      </div>
      <RuleExecutions
        onShowTasks={onShowTasks}
        defaultCollapsed={!data.rules.length}
      />
      <RuleRunsPanel />
      <Dialog
        open={!!editing}
        onOpenChange={(v) => {
          if (!v && !saving) setEditing(null);
        }}
      >
        <DialogContent className="flex max-h-[90vh] w-[900px] max-w-[calc(100%-2rem)] flex-col gap-0 overflow-hidden p-0 sm:max-w-[900px]">
          <DialogHeader className="shrink-0 border-b px-6 py-4 pr-12">
            <DialogTitle>
              {editing && data.rules.some((rule) => rule.id === editing.id)
                ? t("rules.editor.editMailRule")
                : t("rules.editor.createMailRule")}
            </DialogTitle>
            <DialogDescription className="sr-only">
              {t("rules.editor.setAccountsConditionsActions")}
            </DialogDescription>
          </DialogHeader>
          {editing && (
            <form
              className="rule-form flex min-h-0 flex-1 flex-col overflow-hidden"
              onSubmit={async (e) => {
                e.preventDefault();
                if (!valid || saving) return;
                setSaving(true);
                try {
                  const rs = data.rules.some((r) => r.id === editing.id)
                    ? data.rules.map((r) => (r.id === editing.id ? editing : r))
                    : [...data.rules, editing];
                  if (await save(rs)) {
                    setEditing(null);
                    toast.success(t("rules.editor.ruleSaved"));
                  }
                } finally {
                  setSaving(false);
                }
              }}
            >
              <ScrollArea fade="vertical" className="min-h-0 flex-1">
                <div className="flex flex-col gap-4 px-6 py-4">
                  <div className="field">
                    <Label>{t("rules.editor.ruleName")}</Label>
                    <Input
                      required
                      value={editing.name}
                      onChange={(e) =>
                        setEditing({ ...editing, name: e.target.value })
                      }
                      placeholder={t("rules.editor.exampleFileProjectMail")}
                    />
                  </div>
                  <div className="field-row">
                    <div className="field">
                      <Label>{t("rules.editor.accounts")}</Label>
                      <SelectField
                        value={editing.accountId}
                        aria-label={t("rules.editor.ruleAccounts")}
                        onValueChange={(value) =>
                          setEditing(
                            withActions(
                              { ...editing, accountId: value },
                              ruleActions(editing).map((step) =>
                                remoteAction(step)
                                  ? {
                                      ...step,
                                      sourceFolder: "",
                                      destination: "",
                                    }
                                  : step,
                              ),
                            ),
                          )
                        }
                      >
                        <SelectGroup>
                          <SelectOption value="" disabled={remote(editing)}>
                            {t("common.accounts")}
                          </SelectOption>
                          {data.accounts.map((a) => (
                            <SelectOption
                              key={a.id}
                              value={a.id}
                              disabled={
                                remote(editing) &&
                                (!a.enabled ||
                                  a.protocol !== "imap" ||
                                  a.provider === "gmail")
                              }
                            >
                              {a.email}
                            </SelectOption>
                          ))}
                        </SelectGroup>
                      </SelectField>
                    </div>
                    <div className="field">
                      <Label>{t("rules.editor.matchMode")}</Label>
                      <SelectField
                        value={editing.mode}
                        onValueChange={(value) =>
                          setEditing({
                            ...editing,
                            mode: value as "all" | "any",
                          })
                        }
                      >
                        <SelectGroup>
                          <SelectOption value="all">
                            {t("rules.editor.matchConditions")}
                          </SelectOption>
                          <SelectOption value="any">
                            {t("rules.editor.matchCondition")}
                          </SelectOption>
                        </SelectGroup>
                      </SelectField>
                    </div>
                  </div>
                  <div className="conditions">
                    {editing.conditions.map((c, i) => (
                      <div className="condition" key={i}>
                        <SelectField
                          aria-label={t("rules.editor.conditionField")}
                          value={c.field}
                          onValueChange={(value) =>
                            setEditing({
                              ...editing,
                              conditions: editing.conditions.map((x, j) =>
                                j === i
                                  ? {
                                      field: value,
                                      operator:
                                        value === "date"
                                          ? "after"
                                          : ["sizeKb", "ageDays"].includes(
                                                value,
                                              )
                                            ? "greaterThan"
                                            : choiceConditions[value]
                                              ? "equals"
                                              : "contains",
                                      value:
                                        value === "priority"
                                          ? "normal"
                                          : choiceConditions[value]
                                            ? "true"
                                            : "",
                                    }
                                  : x,
                              ),
                            })
                          }
                        >
                          <SelectGroup>
                            {Object.entries(fields).map(([k, v]) => (
                              <SelectOption key={k} value={k}>
                                {v}
                              </SelectOption>
                            ))}
                          </SelectGroup>
                        </SelectField>
                        <SelectField
                          aria-label={t("rules.editor.conditionOperator")}
                          key={`${i}-${c.field}`}
                          value={c.operator}
                          onValueChange={(value) =>
                            setEditing({
                              ...editing,
                              conditions: editing.conditions.map((x, j) =>
                                j === i ? { ...x, operator: value } : x,
                              ),
                            })
                          }
                        >
                          <SelectGroup>
                            {(c.field === "date"
                              ? [
                                  ["before", t("rules.editor.before")],
                                  ["after", t("rules.editor.after")],
                                ]
                              : choiceConditions[c.field]
                                ? [["equals", t("rules.editor.equals")]]
                                : c.field === "ageDays"
                                  ? [
                                      [
                                        "greaterThan",
                                        t("rules.editor.greater"),
                                      ],
                                      ["lessThan", t("rules.editor.less")],
                                      ["equals", t("rules.editor.equals")],
                                    ]
                                  : c.field === "sizeKb"
                                    ? [
                                        [
                                          "greaterThan",
                                          t("rules.editor.greater"),
                                        ],
                                        ["lessThan", t("rules.editor.less")],
                                        ["equals", t("rules.editor.equals")],
                                      ]
                                    : [
                                        [
                                          "contains",
                                          t("rules.editor.contains"),
                                        ],
                                        ["equals", t("rules.editor.equals")],
                                        [
                                          "notContains",
                                          t("rules.editor.notContain"),
                                        ],
                                        [
                                          "startsWith",
                                          t("rules.editor.starts"),
                                        ],
                                        ["endsWith", t("rules.editor.ends")],
                                      ]
                            ).map(([k, v]) => (
                              <SelectOption key={k} value={k}>
                                {v}
                              </SelectOption>
                            ))}
                          </SelectGroup>
                        </SelectField>
                        {choiceConditions[c.field] ? (
                          <SelectField
                            className="condition-value"
                            aria-label={t("rules.editor.conditionValue")}
                            value={c.value}
                            onValueChange={(value) =>
                              setEditing({
                                ...editing,
                                conditions: editing.conditions.map((x, j) =>
                                  j === i ? { ...x, value } : x,
                                ),
                              })
                            }
                          >
                            <SelectGroup>
                              {choiceConditions[c.field].map(([k, v]) => (
                                <SelectOption key={k} value={k}>
                                  {t(v)}
                                </SelectOption>
                              ))}
                            </SelectGroup>
                          </SelectField>
                        ) : c.field === "date" ? (
                          <ConditionDatePicker
                            value={c.value}
                            onChange={(value) =>
                              setEditing({
                                ...editing,
                                conditions: editing.conditions.map((x, j) =>
                                  j === i ? { ...x, value } : x,
                                ),
                              })
                            }
                          />
                        ) : (
                          <Input
                            aria-label={t("rules.editor.conditionValue")}
                            required
                            type={
                              ["sizeKb", "ageDays"].includes(c.field)
                                ? "number"
                                : "text"
                            }
                            min={
                              ["sizeKb", "ageDays"].includes(c.field)
                                ? 0
                                : undefined
                            }
                            step={
                              ["sizeKb", "ageDays"].includes(c.field)
                                ? 1
                                : undefined
                            }
                            placeholder={
                              c.field === "sizeKb"
                                ? t("rules.editor.integerKb")
                                : c.field === "ageDays"
                                  ? t("rules.editor.days")
                                  : c.field === "cc"
                                    ? t("rules.editor.exampleCcAddressKeyword")
                                    : c.field === "recipientsOrCc"
                                      ? t("rules.editor.ccAddress")
                                      : t("rules.editor.keyword")
                            }
                            value={c.value}
                            onChange={(e) =>
                              setEditing({
                                ...editing,
                                conditions: editing.conditions.map((x, j) =>
                                  j === i ? { ...x, value: e.target.value } : x,
                                ),
                              })
                            }
                          />
                        )}
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon-sm"
                          className="hover:bg-destructive/10 hover:text-destructive focus-visible:text-destructive"
                          disabled={editing.conditions.length === 1}
                          title={t("rules.editor.removeCondition")}
                          onClick={() =>
                            setEditing({
                              ...editing,
                              conditions: editing.conditions.filter(
                                (_, j) => j !== i,
                              ),
                            })
                          }
                        >
                          <Trash2 size={14} />
                        </Button>
                      </div>
                    ))}
                  </div>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    onClick={() =>
                      setEditing({
                        ...editing,
                        conditions: [
                          ...editing.conditions,
                          { field: "sender", operator: "contains", value: "" },
                        ],
                      })
                    }
                  >
                    <Plus size={14} />
                    {t("rules.editor.addCondition")}
                  </Button>
                  <div className="field">
                    <Label>{t("rules.editor.runActionsOrder")}</Label>
                    {ruleActions(editing).map((step, index) => (
                      <div
                        className="flex flex-col gap-3 rounded-lg bg-secondary/45 p-3"
                        key={index}
                      >
                        <div className="flex flex-wrap items-center gap-3">
                          <span className="shrink-0 text-sm text-muted-foreground tabular-nums">
                            {index + 1}.
                          </span>
                          <SelectField
                            className="min-w-[200px] max-w-full flex-1 sm:w-[260px] sm:flex-none"
                            aria-label={
                              index === 0
                                ? t("rules.editor.ruleAction")
                                : t("rules.editor.actionNumber", {
                                    value0: index + 1,
                                  })
                            }
                            value={step.action}
                            onValueChange={(value) =>
                              setEditing(
                                withActions(
                                  editing,
                                  ruleActions(editing).map((item, position) =>
                                    position === index
                                      ? {
                                          action: value,
                                          destination: "",
                                          sourceFolder: "",
                                        }
                                      : item,
                                  ),
                                ),
                              )
                            }
                          >
                            <SelectGroup>
                              {Object.entries(actions)
                                .filter(
                                  ([key]) =>
                                    !["serverCopy", "serverMove"].includes(
                                      key,
                                    ) || key === step.action,
                                )
                                .map(([key, label]) => (
                                  <SelectOption key={key} value={key}>
                                    {label}
                                  </SelectOption>
                                ))}
                            </SelectGroup>
                          </SelectField>
                          {["folder", "saveFolder"].includes(step.action) && (
                            <div className="flex min-w-0 flex-1 items-center gap-2">
                              <Label
                                className="shrink-0"
                                htmlFor={`rule-local-folder-${index}`}
                              >
                                {t("rules.editor.localFolder")}
                              </Label>
                              <Input
                                id={`rule-local-folder-${index}`}
                                className="min-w-0 flex-1"
                                required
                                placeholder={t(
                                  "rules.editor.exampleProjectsDesign",
                                )}
                                value={step.destination}
                                onChange={(event) =>
                                  setEditing(
                                    withActions(
                                      editing,
                                      ruleActions(editing).map(
                                        (item, position) =>
                                          position === index
                                            ? {
                                                ...item,
                                                destination: event.target.value,
                                              }
                                            : item,
                                      ),
                                    ),
                                  )
                                }
                              />
                            </div>
                          )}
                          {step.action === "tag" && (
                            <div className="flex min-w-0 flex-1 items-center gap-2">
                              <Label
                                className="shrink-0"
                                htmlFor={`rule-tag-${index}`}
                              >
                                {t("rules.editor.tag")}
                              </Label>
                              <Select
                                value={
                                  findMailTag(tags, step.destination) ?? ""
                                }
                                disabled={!tags.length}
                                onValueChange={(destination) =>
                                  setEditing(
                                    withActions(
                                      editing,
                                      ruleActions(editing).map(
                                        (item, position) =>
                                          position === index
                                            ? { ...item, destination }
                                            : item,
                                      ),
                                    ),
                                  )
                                }
                              >
                                <SelectTrigger
                                  id={`rule-tag-${index}`}
                                  aria-label={t("rules.editor.tag")}
                                  className="select-field min-w-0 flex-1"
                                >
                                  <SelectValue
                                    placeholder={
                                      step.destination
                                        ? t("rules.editor.tagNotFound")
                                        : tags.length
                                          ? t("rules.editor.chooseTag")
                                          : t("rules.editor.createTagFirst")
                                    }
                                  />
                                </SelectTrigger>
                                <SelectContent position="popper" align="start">
                                  <SelectGroup>
                                    {tags.map((tag) => (
                                      <SelectItem key={tag} value={tag}>
                                        {tag}
                                      </SelectItem>
                                    ))}
                                  </SelectGroup>
                                </SelectContent>
                              </Select>
                            </div>
                          )}
                          <div className="ml-auto flex shrink-0 items-center gap-1">
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon-sm"
                              title={t("rules.editor.moveAction")}
                              disabled={index === 0}
                              onClick={() => {
                                const next = [...ruleActions(editing)];
                                [next[index - 1], next[index]] = [
                                  next[index],
                                  next[index - 1],
                                ];
                                setEditing(withActions(editing, next));
                              }}
                            >
                              <ArrowUp size={14} />
                            </Button>
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon-sm"
                              title={t("rules.editor.moveActionDown")}
                              disabled={
                                index === ruleActions(editing).length - 1
                              }
                              onClick={() => {
                                const next = [...ruleActions(editing)];
                                [next[index + 1], next[index]] = [
                                  next[index],
                                  next[index + 1],
                                ];
                                setEditing(withActions(editing, next));
                              }}
                            >
                              <ArrowDown size={14} />
                            </Button>
                            <Button
                              type="button"
                              variant="ghost"
                              size="icon-sm"
                              className="hover:bg-destructive/10 hover:text-destructive focus-visible:text-destructive"
                              title={t("rules.editor.removeAction")}
                              disabled={ruleActions(editing).length === 1}
                              onClick={() =>
                                setEditing(
                                  withActions(
                                    editing,
                                    ruleActions(editing).filter(
                                      (_, position) => position !== index,
                                    ),
                                  ),
                                )
                              }
                            >
                              <Trash2 size={14} />
                            </Button>
                          </div>
                        </div>
                        {remoteAction(step) && (
                          <RuleServerFolders
                            rule={{
                              ...editing,
                              action: step.action,
                              destination: step.destination,
                              sourceFolder: step.sourceFolder,
                            }}
                            account={data.accounts.find(
                              (a) => a.id === editing.accountId,
                            )}
                            onChange={(changed) =>
                              setEditing(
                                withActions(
                                  editing,
                                  ruleActions(editing).map((item, position) =>
                                    position === index
                                      ? {
                                          ...item,
                                          destination: changed.destination,
                                          sourceFolder:
                                            changed.sourceFolder || "",
                                        }
                                      : item,
                                  ),
                                ),
                              )
                            }
                          />
                        )}
                      </div>
                    ))}
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      disabled={ruleActions(editing).length >= 8}
                      onClick={() =>
                        setEditing(
                          withActions(editing, [
                            ...ruleActions(editing),
                            {
                              action: "read",
                              destination: "",
                              sourceFolder: "",
                            },
                          ]),
                        )
                      }
                    >
                      <Plus size={14} />
                      {t("rules.editor.addAction")}
                    </Button>
                  </div>
                  <Label className="switch-label">
                    <Checkbox
                      checked={editing.stop}
                      onCheckedChange={(v) =>
                        setEditing({ ...editing, stop: v === true })
                      }
                    />
                    {t("rules.editor.stopProcessingLaterRules")}
                  </Label>
                  <Button
                    type="button"
                    variant="outline"
                    aria-busy={previewing || undefined}
                    disabled={previewing || saving}
                    onClick={async () => {
                      if (previewing) return;
                      setPreviewing(true);
                      try {
                        setPreview(
                          await call<string[]>("preview_rule", {
                            rule: editing,
                          }),
                        );
                      } catch (e) {
                        toast.error(String(e));
                      } finally {
                        setPreviewing(false);
                      }
                    }}
                  >
                    <ButtonLabel
                      reserve={[
                        t("rules.editor.previewingMatches"),
                        t("rules.editor.previewMatchesWithoutRunning"),
                      ]}
                      reserveIcon
                      icon={
                        previewing ? (
                          <LoaderCircle size={14} className="animate-spin" />
                        ) : undefined
                      }
                    >
                      {previewing
                        ? t("rules.editor.previewingMatches")
                        : t("rules.editor.previewMatchesWithoutRunning")}
                    </ButtonLabel>
                  </Button>
                  {preview && (
                    <div className="rule-preview tabular-nums">
                      <p>
                        {matchedPreview === 1
                          ? t("rules.editor.previewMatch")
                          : t("rules.editor.previewMatches", {
                              value0: matchedPreview,
                            })}
                      </p>
                      {waitingPreview > 0 && (
                        <p>
                          {waitingPreview === 1
                            ? t("rules.editor.moreMessageAwaitsComplete")
                            : t("rules.editor.moreMessagesAwaitComplete", {
                                value0: waitingPreview,
                              })}
                        </p>
                      )}
                      {preview.slice(0, 3).map((subject, i) => (
                        <p key={i}>
                          {subject.endsWith(waitingPreviewSuffix)
                            ? t("rules.preview.waitingForOriginal", {
                                value0: subject.slice(
                                  0,
                                  -waitingPreviewSuffix.length,
                                ),
                              })
                            : subject}
                        </p>
                      ))}
                    </div>
                  )}
                </div>
              </ScrollArea>
              <DialogFooter className="shrink-0 border-t px-6 py-4">
                {data.rules.some((r) => r.id === editing.id) && (
                  <Button
                    type="button"
                    variant="outline"
                    className="mr-auto border-destructive/40 text-destructive hover:bg-destructive/10 hover:text-destructive"
                    disabled={saving}
                    onClick={async () => {
                      if (
                        saving ||
                        !(await askConfirmation({
                          title: t("rules.editor.deleteRule"),
                          description: t(
                            "rules.editor.deleteExistingFiledMessages",
                            {
                              value0:
                                editing.name || t("rules.editor.mailRules"),
                            },
                          ),
                          action: t("rules.editor.deleteRule"),
                          destructive: true,
                        }))
                      )
                        return;
                      setSaving(true);
                      try {
                        if (
                          await save(
                            data.rules.filter((r) => r.id !== editing.id),
                          )
                        )
                          setEditing(null);
                      } finally {
                        setSaving(false);
                      }
                    }}
                  >
                    {t("rules.editor.deleteRule")}
                  </Button>
                )}
                <Button
                  type="button"
                  variant="outline"
                  disabled={saving}
                  onClick={() => setEditing(null)}
                >
                  {t("common.cancel")}
                </Button>
                <Button
                  type="submit"
                  aria-busy={saving || undefined}
                  disabled={!valid || saving}
                >
                  <ButtonLabel
                    reserve={[t("common.saving"), t("rules.editor.saveRule")]}
                    reserveIcon
                    icon={
                      saving ? (
                        <LoaderCircle size={14} className="animate-spin" />
                      ) : undefined
                    }
                  >
                    {saving ? t("common.saving") : t("rules.editor.saveRule")}
                  </ButtonLabel>
                </Button>
              </DialogFooter>
            </form>
          )}
        </DialogContent>
      </Dialog>
      {confirmationDialog}
    </section>
  );
}
