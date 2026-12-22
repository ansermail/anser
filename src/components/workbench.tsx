import { useAiEnabled } from "@/hooks/use-ai-preference";
import { TimeSpinbox } from "./time-spinbox";
import {
  createContext,
  Fragment,
  useContext,
  useEffect,
  useId,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type PointerEvent as ReactPointerEvent,
  type ReactNode,
} from "react";
import {
  addDays,
  addMonths,
  endOfMonth,
  endOfWeek,
  parseISO,
  startOfMonth,
  startOfWeek,
} from "date-fns";
import {
  CalendarDays,
  ArrowUpRight,
  Bell,
  Circle,
  CircleDashed,
  CircleDot,
  Clock,
  Copy,
  Download,
  MoreHorizontal,
  Sparkles,
  Trash2,
  Check,
  Columns3,
  FileText,
  Flag,
  FolderOpen,
  Grid2X2,
  LayoutList,
  LoaderCircle,
  Mail,
  Minus,
  Pencil,
  Search,
  Settings2,
  RotateCcw,
  Star,
  ChevronDown,
  ChevronLeft,
  ChevronRight,
  TriangleAlert,
  Plus,
  X,
  Zap,
} from "lucide-react";
import { toast } from "sonner";
import { call, isDemo, native } from "@/lib/api";
import { copyText } from "@/lib/clipboard";
import { printWorkReport } from "@/lib/mail-print";
import { calendarLocale, dateLocale, interfaceLanguage, t } from "@/lib/i18n";
import { cancelMailAi, mailAiConfig, mailAiError } from "@/lib/mail-ai";
import { renderSafeMarkdown } from "@/lib/release-notes";
import {
  isWorkItemOnDate,
  newWorkItem,
  totals,
  updateWorkChecklist,
  updateWorkStatus,
  workDate,
  workPriorities,
  workQuadrants,
  workPriority,
  workStatus,
  workStatuses,
  type WorkItem,
  type WorkProject,
  type WorkbenchData,
  type WorkPriority,
  type WorkStatus,
} from "@/lib/workbench";
import { Alert, AlertDescription } from "./ui/alert";
import { Badge } from "./ui/badge";
import { Switch } from "./ui/switch";
import {
  ContextMenu,
  ContextMenuContent,
  ContextMenuItem,
  ContextMenuLabel,
  ContextMenuRadioGroup,
  ContextMenuRadioItem,
  ContextMenuSeparator,
  ContextMenuSub,
  ContextMenuSubContent,
  ContextMenuSubTrigger,
  ContextMenuTrigger,
} from "./ui/context-menu";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "./ui/dropdown-menu";
import { Button, ButtonLabel } from "./ui/button";
import { Separator } from "./ui/separator";
import { Skeleton } from "./ui/skeleton";
import { Calendar, CalendarDayButton } from "./ui/calendar";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "./ui/card";
import { Checkbox } from "./ui/checkbox";
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "./ui/empty";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "./ui/collapsible";
import { WorkbenchTimeline } from "./workbench-timeline";
import {
  WorkItemContextMenu,
  WorkItemDeleteMenuItem,
} from "./work-item-context-menu";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";
import {
  Field,
  FieldDescription,
  FieldLabel,
  FieldGroup,
  FieldSet,
  FieldLegend,
} from "./ui/field";
import { Input } from "./ui/input";
import {
  Popover,
  PopoverContent,
  PopoverHeader,
  PopoverTitle,
  PopoverTrigger,
} from "./ui/popover";
import { SelectField, SelectOption } from "./ui/select-field";
import {
  Sheet,
  SheetContent,
  SheetDescription,
  SheetHeader,
  SheetFooter,
  SheetTitle,
  SheetTrigger,
} from "./ui/sheet";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "./ui/tabs";
import { Textarea } from "./ui/textarea";
import { ScrollArea } from "./ui/scroll-area";
import { ToggleGroup, ToggleGroupItem } from "./ui/toggle-group";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
  TooltipProvider,
} from "./ui/tooltip";
import { InputGroup, InputGroupAddon, InputGroupInput } from "./ui/input-group";
import { TaskDataTable } from "./task-data-table";
import { WorkbenchProjects } from "./workbench-projects";
import { useConfirmation } from "@/hooks/use-confirmation";

type CalendarMode = "year" | "month" | "week" | "day";

const calendarEventRowHeight = 18;
const calendarEventRowGap = 4;

function WorkbenchCalendarEntries({
  entries,
  projectTone,
  busy,
  loading,
  onOpen,
  onDelete,
}: {
  entries: WorkItem[];
  projectTone: (name: string) => string;
  busy: boolean;
  loading: boolean;
  onOpen: (item: WorkItem) => void;
  onDelete: (item: WorkItem) => void;
}) {
  const itemsRef = useRef<HTMLSpanElement>(null);
  const [rows, setRows] = useState(2);
  useLayoutEffect(() => {
    const node = itemsRef.current;
    if (!node) return;
    const measure = () => {
      const height = node.clientHeight;
      if (height <= 0) return;
      const style = window.getComputedStyle(node);
      const rowHeight =
        Number.parseFloat(
          style.getPropertyValue("--workbench-day-row-height"),
        ) || calendarEventRowHeight;
      const rowGap =
        Number.parseFloat(style.getPropertyValue("--workbench-day-row-gap")) ||
        calendarEventRowGap;
      const nextRows = Math.max(
        1,
        Math.floor((height + rowGap) / (rowHeight + rowGap)),
      );
      setRows((current) => (current === nextRows ? current : nextRows));
    };
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const observer = new ResizeObserver(measure);
    observer.observe(node);
    return () => observer.disconnect();
  }, []);
  const visibleEntries =
    entries.length <= rows ? entries : entries.slice(0, rows - 1);
  const hidden = entries.length - visibleEntries.length;
  return (
    <span className="workbench-day-items" ref={itemsRef}>
      {visibleEntries.map((item) => (
        <WorkItemContextMenu
          key={item.id}
          item={item}
          disabled={busy || loading}
          onOpen={onOpen}
          onDelete={onDelete}
        >
          <span
            className="workbench-day-event"
            data-project-tone={projectTone(item.project)}
            data-work-status={item.status}
          >
            <span className="workbench-project-dot" />
            {item.time && <small>{item.time}</small>}
            <span>{item.title}</span>
          </span>
        </WorkItemContextMenu>
      ))}
      {hidden > 0 && <small className="workbench-day-more">+{hidden}</small>}
    </span>
  );
}

function WorkbenchMonthNavigation({
  month,
  mode,
  onMonthChange,
  onToday,
}: {
  month: Date;
  mode: CalendarMode;
  onMonthChange: (month: Date) => void;
  onToday: () => void;
}) {
  const [open, setOpen] = useState(false);
  const [year, setYear] = useState(String(month.getFullYear()));
  const [customYear, setCustomYear] = useState(false);
  const [monthIndex, setMonthIndex] = useState(month.getMonth());
  const changeOpen = (next: boolean) => {
    if (next) {
      setYear(String(month.getFullYear()));
      setCustomYear(false);
      setMonthIndex(month.getMonth());
    }
    setOpen(next);
  };
  const validYear = /^\d{1,4}$/.test(year) && Number(year) >= 1;
  const firstYear = Math.max(1, month.getFullYear() - 3);
  const lastYear = Math.min(9999, month.getFullYear() + 3);
  const step = (direction: number) =>
    mode === "month" || mode === "year"
      ? addMonths(month, direction * (mode === "year" ? 12 : 1))
      : addDays(month, direction * (mode === "week" ? 7 : 1));
  const dayLabel = (day: Date) =>
    day.toLocaleDateString(dateLocale(), { dateStyle: "medium" });
  const weekStart = startOfWeek(month, { weekStartsOn: 1 });
  const caption =
    mode === "year"
      ? String(month.getFullYear())
      : mode === "month"
        ? month.toLocaleDateString(dateLocale(), {
            year: "numeric",
            month: "long",
          })
        : mode === "day"
          ? dayLabel(month)
          : `${dayLabel(weekStart)} – ${dayLabel(addDays(weekStart, 6))}`;

  return (
    <div className="workbench-month-navigation" data-mode={mode}>
      <Button
        type="button"
        size="icon-sm"
        variant="ghost"
        aria-label={
          mode === "year"
            ? t("workbench.calendar.previousYear")
            : mode === "month"
              ? t("workbench.calendar.previousMonth")
              : mode === "week"
                ? t("workbench.calendar.previousWeek")
                : t("workbench.calendar.previousDay")
        }
        disabled={step(-1).getFullYear() < 1}
        onClick={() => onMonthChange(step(-1))}
      >
        <ChevronLeft />
      </Button>
      <Popover open={open} onOpenChange={changeOpen}>
        <PopoverTrigger asChild>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            aria-label={`${t("workbench.calendar.chooseMonthYear")} · ${caption}`}
          >
            {caption}
            <ChevronDown />
          </Button>
        </PopoverTrigger>
        <PopoverContent className="w-64">
          <form
            className="grid gap-3"
            onSubmit={(event) => {
              event.preventDefault();
              if (!validYear) return;
              const next = startOfMonth(month);
              next.setFullYear(Number(year), monthIndex, 1);
              onMonthChange(next);
              setOpen(false);
            }}
          >
            <div className="grid grid-cols-2 gap-2">
              <Field>
                <FieldLabel htmlFor="workbench-year">
                  {t("workbench.calendar.year")}
                </FieldLabel>
                <SelectField
                  id="workbench-year"
                  value={customYear ? "custom" : year}
                  onValueChange={(value) => {
                    setCustomYear(value === "custom");
                    if (value !== "custom") setYear(value);
                  }}
                >
                  {Array.from(
                    { length: lastYear - firstYear + 1 },
                    (_, index) => {
                      const option = firstYear + index;
                      return (
                        <SelectOption key={option} value={option}>
                          {option}
                        </SelectOption>
                      );
                    },
                  )}
                  <SelectOption value="custom">
                    {t("workbench.calendar.enterYear")}
                  </SelectOption>
                </SelectField>
              </Field>
              <Field>
                <FieldLabel htmlFor="workbench-month">
                  {t("workbench.calendar.month")}
                </FieldLabel>
                <SelectField
                  id="workbench-month"
                  value={monthIndex}
                  onValueChange={(value) => setMonthIndex(Number(value))}
                >
                  {Array.from({ length: 12 }, (_, index) => (
                    <SelectOption key={index} value={index}>
                      {new Date(2000, index, 1).toLocaleDateString(
                        dateLocale(),
                        { month: "long" },
                      )}
                    </SelectOption>
                  ))}
                </SelectField>
              </Field>
            </div>
            {customYear && (
              <Field>
                <FieldLabel htmlFor="workbench-custom-year">
                  {t("workbench.calendar.enterYear")}
                </FieldLabel>
                <Input
                  id="workbench-custom-year"
                  inputMode="numeric"
                  maxLength={4}
                  value={year}
                  onChange={(event) => setYear(event.target.value)}
                />
              </Field>
            )}
            <Button type="submit" size="sm" disabled={!validYear}>
              {t("workbench.calendar.goMonth")}
            </Button>
          </form>
        </PopoverContent>
      </Popover>
      <div className="flex items-center gap-1 justify-self-end">
        <Button type="button" size="sm" variant="outline" onClick={onToday}>
          {t("common.date.today")}
        </Button>
        <Button
          type="button"
          size="icon-sm"
          variant="ghost"
          aria-label={
            mode === "year"
              ? t("workbench.calendar.nextYear")
              : mode === "month"
                ? t("workbench.calendar.nextMonth")
                : mode === "week"
                  ? t("workbench.calendar.nextWeek")
                  : t("workbench.calendar.nextDay")
          }
          disabled={step(1).getFullYear() > 9999}
          onClick={() => onMonthChange(step(1))}
        >
          <ChevronRight />
        </Button>
      </div>
    </div>
  );
}

function DatePicker({
  date,
  onChange,
  label,
  fallback,
  minDate,
  maxDate,
  disabled,
}: {
  fallback?: string;
  minDate?: string;
  maxDate?: string;
  disabled?: boolean;
  date: string;
  onChange: (date: string) => void;
  label: string;
}) {
  const [open, setOpen] = useState(false);
  const selected = date ? parseISO(date) : undefined;
  return (
    <Popover open={open} onOpenChange={setOpen}>
      <PopoverTrigger asChild>
        <Button
          type="button"
          variant="outline"
          aria-label={label}
          disabled={disabled}
        >
          <CalendarDays />
          {date ? (
            <time className="wb-date-value" dateTime={date}>
              {date}
            </time>
          ) : (
            t("common.noEndDate")
          )}
        </Button>
      </PopoverTrigger>
      <PopoverContent className="w-auto p-0">
        <Calendar
          locale={calendarLocale()}
          mode="single"
          selected={selected}
          defaultMonth={selected ?? (fallback ? parseISO(fallback) : undefined)}
          disabled={[
            ...(minDate ? [{ before: parseISO(minDate) }] : []),
            ...(maxDate ? [{ after: parseISO(maxDate) }] : []),
          ]}
          onSelect={(day) => {
            if (day) {
              onChange(workDate(day));
              setOpen(false);
            }
          }}
        />
      </PopoverContent>
    </Popover>
  );
}

function StatusSelect({
  value,
  onChange,
  disabled,
  compact = false,
}: {
  value: WorkStatus;
  onChange: (value: WorkStatus) => void;
  disabled?: boolean;
  compact?: boolean;
}) {
  return (
    <SelectField
      className={compact ? "wb-status-select-compact" : undefined}
      data-status={value}
      aria-label={t("workbench.item.workStatus")}
      value={value}
      onValueChange={(value) => onChange(value as WorkStatus)}
      disabled={disabled}
    >
      {workStatuses.map((status) => (
        <SelectOption key={status} value={status}>
          <span className="wb-status-option" data-status={status}>
            <span className="wb-status-option-dot" />
            {workStatus(status)}
          </span>
        </SelectOption>
      ))}
    </SelectField>
  );
}

const statusIcons = {
  todo: Circle,
  doing: CircleDot,
  waiting: CircleDashed,
  done: Check,
} as const;

const priorityIcons = {
  low: Flag,
  normal: Minus,
  high: TriangleAlert,
} as const;

function newestWorkItemFirst(a: WorkItem, b: WorkItem) {
  return (
    b.date.localeCompare(a.date) ||
    b.time.localeCompare(a.time) ||
    a.title.localeCompare(b.title, undefined, { numeric: true })
  );
}

function StatusLabel({ status }: { status: WorkStatus }) {
  const Icon = statusIcons[status];
  return (
    <span className="wb-status" data-status={status}>
      <Icon />
      {workStatus(status)}
    </span>
  );
}

function PriorityLabel({ priority }: { priority: WorkPriority }) {
  const Icon = priorityIcons[priority];
  return (
    <span className="wb-priority-option" data-priority={priority}>
      <Icon />
      {workPriority(priority)}
    </span>
  );
}

function WorkTableStatusBadge({ status }: { status: WorkStatus }) {
  const Icon = statusIcons[status];
  const label = workStatus(status);
  return (
    <Badge
      variant="outline"
      className="wb-table-badge wb-table-status-badge"
      data-status={status}
      title={label}
    >
      <Icon />
      <span className="wb-table-badge-label">{label}</span>
    </Badge>
  );
}

function WorkTablePriorityBadge({ priority }: { priority: WorkPriority }) {
  const Icon = priorityIcons[priority];
  const label = workPriority(priority);
  return (
    <Badge
      variant="outline"
      className="wb-table-badge wb-table-priority-badge"
      data-priority={priority}
      title={label}
    >
      <Icon />
      <span className="wb-table-badge-label">{label}</span>
    </Badge>
  );
}

function WorkTableFlagBadge({ kind }: { kind: "important" | "urgent" }) {
  const important = kind === "important";
  const Icon = important ? Star : Zap;
  return (
    <Badge
      variant="outline"
      className="wb-table-badge wb-table-flag-badge"
      data-kind={kind}
    >
      <Icon />
      {important
        ? t("workbench.item.importantWorkItem")
        : t("workbench.item.urgent")}
    </Badge>
  );
}

function WorkEditor({
  item,
  setItem,
  busy,
  close,
  save,
  remove,
  openMail,
  error,
  projects,
  manageProjects,
}: {
  projects: WorkProject[];
  manageProjects: () => void;
  error: string;
  item: WorkItem;
  setItem: (item: WorkItem) => void;
  busy: boolean;
  close: () => void;
  save: () => void;
  remove: () => void;
  openMail: (id: string) => void;
}) {
  const timeId = useId();
  const reminderId = useId();
  const reminderMinutes = item.reminderMinutes;
  const [check, setCheck] = useState("");
  const [showEndDate, setShowEndDate] = useState(Boolean(item.endDate));
  const update = (fields: Partial<WorkItem>) => setItem({ ...item, ...fields });
  const [hour = "09", minute = "00"] = item.time ? item.time.split(":") : [];
  return (
    <Sheet
      open
      onOpenChange={(open) => {
        if (!open && !busy) close();
      }}
    >
      <SheetContent className="wb-editor">
        <SheetHeader>
          <SheetTitle>
            {item.revision
              ? t("workbench.item.workRecord")
              : t("workbench.item.addWorkRecord")}
          </SheetTitle>
          <SheetDescription>
            {item.date} · {t("common.storage.savedOnDevice")}
          </SheetDescription>
        </SheetHeader>
        <form
          className="wb-editor-form"
          onSubmit={(event) => {
            event.preventDefault();
            if (!busy) save();
          }}
        >
          <ScrollArea className="wb-editor-scroll">
            <FieldGroup>
              <Field>
                <FieldLabel htmlFor="work-title">
                  {t("workbench.item.recordTitle")}
                </FieldLabel>
                <Input
                  id="work-title"
                  required
                  maxLength={200}
                  placeholder={t("workbench.item.whatWouldLikeRecord")}
                  value={item.title}
                  disabled={busy}
                  onChange={(event) => update({ title: event.target.value })}
                />
              </Field>
              <div className="wb-form-pair">
                <Field>
                  <FieldLabel>{t("workbench.item.recordStatus")}</FieldLabel>
                  <StatusSelect
                    value={item.status}
                    disabled={busy}
                    onChange={(status) =>
                      setItem(updateWorkStatus(item, status))
                    }
                  />
                </Field>
                <Field>
                  <FieldLabel htmlFor="work-priority">
                    {t("workbench.item.workPriority")}
                  </FieldLabel>
                  <SelectField
                    id="work-priority"
                    value={item.priority}
                    disabled={busy}
                    onValueChange={(priority) =>
                      update({ priority: priority as WorkPriority })
                    }
                  >
                    {workPriorities.map((priority) => (
                      <SelectOption key={priority} value={priority}>
                        {workPriority(priority)}
                      </SelectOption>
                    ))}
                  </SelectField>
                </Field>
              </div>
              <div className="wb-form-pair">
                <Field>
                  <div className="wb-editor-field-heading">
                    <FieldLabel>
                      {t("workbench.calendar.recordDate")}
                    </FieldLabel>
                  </div>
                  <DatePicker
                    date={item.date}
                    label={t("workbench.calendar.date")}
                    disabled={busy}
                    onChange={(date) =>
                      update({
                        date,
                        endDate:
                          item.endDate && item.endDate < date
                            ? ""
                            : item.endDate,
                      })
                    }
                  />
                </Field>
                <Field>
                  <div className="wb-editor-field-heading">
                    <FieldLabel htmlFor={timeId}>
                      {t("workbench.calendar.specificTime")}
                    </FieldLabel>
                    <Switch
                      id={timeId}
                      checked={Boolean(item.time)}
                      disabled={busy}
                      onCheckedChange={(specificTime) =>
                        update(
                          specificTime
                            ? { time: "09:00" }
                            : { time: "", reminderMinutes: undefined },
                        )
                      }
                    />
                  </div>
                  <div className="wb-time-controls">
                    {item.time ? (
                      <>
                        <TimeSpinbox
                          id={`${timeId}-hour`}
                          label={t("workbench.calendar.scheduleHour")}
                          value={hour}
                          min={0}
                          max={23}
                          disabled={busy}
                          onChange={(next) =>
                            update({ time: `${next}:${minute}` })
                          }
                        />
                        <span
                          aria-hidden="true"
                          className="text-muted-foreground"
                        >
                          :
                        </span>
                        <TimeSpinbox
                          id={`${timeId}-minute`}
                          label={t("workbench.calendar.scheduleMinute")}
                          value={minute}
                          min={0}
                          max={59}
                          disabled={busy}
                          onChange={(next) =>
                            update({ time: `${hour}:${next}` })
                          }
                        />
                      </>
                    ) : (
                      <Button
                        type="button"
                        variant="outline"
                        className="wb-all-day-trigger h-9 w-full text-muted-foreground"
                        disabled={busy}
                        onClick={() => update({ time: "09:00" })}
                      >
                        <Clock data-icon="inline-start" aria-hidden="true" />
                        {t("workbench.calendar.day")}
                      </Button>
                    )}
                  </div>
                </Field>
              </div>
              {item.time && (
                <Field className="wb-reminder-field">
                  <div className="wb-editor-field-heading">
                    <FieldLabel htmlFor={reminderId}>
                      <Bell aria-hidden="true" />
                      {t("workbench.reminder.title")}
                    </FieldLabel>
                    <Switch
                      id={reminderId}
                      checked={reminderMinutes !== undefined}
                      disabled={busy}
                      onCheckedChange={(enabled) =>
                        update({ reminderMinutes: enabled ? 0 : undefined })
                      }
                    />
                  </div>
                  {reminderMinutes !== undefined && (
                    <>
                      <SelectField
                        aria-label={t("workbench.reminder.time")}
                        value={reminderMinutes}
                        disabled={busy}
                        onValueChange={(value) =>
                          update({ reminderMinutes: Number(value) })
                        }
                      >
                        <SelectOption value={0}>
                          {t("workbench.reminder.onTime")}
                        </SelectOption>
                        <SelectOption value={1}>
                          {t("workbench.reminder.minuteBefore")}
                        </SelectOption>
                        {[5, 10, 15, 30, 60].map((minutes) => (
                          <SelectOption key={minutes} value={minutes}>
                            {t("workbench.reminder.minutesBefore", {
                              value0: minutes,
                            })}
                          </SelectOption>
                        ))}
                      </SelectField>
                      <FieldDescription>
                        {native && !isDemo()
                          ? t("workbench.reminder.requirements")
                          : t("settings.storage.demoModeNotSend")}
                      </FieldDescription>
                    </>
                  )}
                </Field>
              )}
              {showEndDate || item.endDate ? (
                <Field className="wb-end-date-field">
                  <FieldLabel>{t("common.endDate")}</FieldLabel>
                  <div className="flex items-center gap-1">
                    <DatePicker
                      date={item.endDate || ""}
                      fallback={item.date}
                      minDate={item.date}
                      label={t("common.endDate")}
                      disabled={busy}
                      onChange={(endDate) => update({ endDate })}
                    />
                    <Button
                      type="button"
                      size="icon-sm"
                      variant="ghost"
                      aria-label={t("workbench.calendar.clearEndDate")}
                      disabled={busy}
                      onClick={() => {
                        update({ endDate: "" });
                        setShowEndDate(false);
                      }}
                    >
                      <X />
                    </Button>
                  </div>
                </Field>
              ) : (
                <Button
                  type="button"
                  size="sm"
                  variant="ghost"
                  className="wb-end-date-add"
                  disabled={busy}
                  onClick={() => setShowEndDate(true)}
                >
                  <Plus />
                  {t("workbench.calendar.addEndDate")}
                </Button>
              )}
              <Field>
                <div className="wb-editor-field-heading">
                  <FieldLabel htmlFor="work-project">
                    {t("workbench.project.workProject")}
                  </FieldLabel>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="wb-project-manage-link"
                    disabled={busy}
                    onClick={manageProjects}
                  >
                    <Settings2 />
                    {t("workbench.project.newManageProject")}
                  </Button>
                </div>
                <SelectField
                  key={projects
                    .map((project) => project.id + project.name)
                    .join("\0")}
                  id="work-project"
                  value={item.project}
                  disabled={busy}
                  onValueChange={(project) => update({ project })}
                >
                  <SelectOption value="">
                    {t("workbench.project.noProject")}
                  </SelectOption>
                  {item.project &&
                    !projects.some(
                      (project) => project.name === item.project,
                    ) && (
                      <SelectOption value={item.project}>
                        {item.project}
                      </SelectOption>
                    )}
                  {projects.map((project) => (
                    <SelectOption key={project.id} value={project.name}>
                      {project.name}
                    </SelectOption>
                  ))}
                </SelectField>
              </Field>
              <FieldSet>
                <FieldLegend variant="label">
                  {t("workbench.quadrant.fourQuadrants")}
                </FieldLegend>
                <div className="wb-form-checks">
                  <FieldLabel>
                    <Checkbox
                      checked={!!item.important}
                      disabled={busy}
                      onCheckedChange={(value) =>
                        update({ important: value === true })
                      }
                    />
                    {t("workbench.item.importantWorkItem")}
                  </FieldLabel>
                  <FieldLabel>
                    <Checkbox
                      checked={!!item.urgent}
                      disabled={busy}
                      onCheckedChange={(value) =>
                        update({ urgent: value === true })
                      }
                    />
                    {t("workbench.item.urgent")}
                  </FieldLabel>
                </div>
              </FieldSet>
              <Field>
                <FieldLabel htmlFor="work-notes">
                  {t("workbench.item.workContent")}
                </FieldLabel>
                <Textarea
                  id="work-notes"
                  rows={5}
                  maxLength={4000}
                  placeholder={t("workbench.item.writeDownProgressDecisions")}
                  value={item.notes}
                  disabled={busy}
                  onChange={(event) => update({ notes: event.target.value })}
                />
              </Field>
              <Field>
                <FieldLabel htmlFor="work-check">
                  {t("workbench.item.subtasks")}
                </FieldLabel>
                <div className="wb-checklist-group">
                  <div className="wb-checklist-list">
                    {item.checklist.map((entry, index) => (
                      <div className="wb-checklist" key={index}>
                        <Checkbox
                          aria-label={entry.text}
                          disabled={busy}
                          checked={entry.done}
                          onCheckedChange={(done) =>
                            setItem(
                              updateWorkChecklist(
                                item,
                                item.checklist.map((check, n) =>
                                  n === index
                                    ? { ...check, done: done === true }
                                    : check,
                                ),
                              ),
                            )
                          }
                        />
                        <span>{entry.text}</span>
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon-sm"
                          aria-label={t("workbench.item.removeChecklistItem")}
                          disabled={busy}
                          onClick={() =>
                            setItem(
                              updateWorkChecklist(
                                item,
                                item.checklist.filter((_, n) => n !== index),
                              ),
                            )
                          }
                        >
                          <X />
                        </Button>
                      </div>
                    ))}
                  </div>
                  <Input
                    id="work-check"
                    aria-label={t("workbench.item.addSubtask")}
                    maxLength={200}
                    placeholder={t("workbench.item.addSubtaskPressEnter")}
                    value={check}
                    disabled={busy || item.checklist.length >= 50}
                    onChange={(event) => setCheck(event.target.value)}
                    onKeyDown={(event) => {
                      if (
                        event.key !== "Enter" ||
                        event.nativeEvent.isComposing ||
                        event.keyCode === 229
                      )
                        return;
                      event.preventDefault();
                      if (check.trim()) {
                        setItem(
                          updateWorkChecklist(item, [
                            ...item.checklist,
                            { text: check.trim(), done: false },
                          ]),
                        );
                        setCheck("");
                      }
                    }}
                  />
                </div>
              </Field>
              {item.mailId && (
                <Field>
                  <FieldLabel>{t("table.linkedEmail")}</FieldLabel>
                  <Button
                    type="button"
                    variant="outline"
                    className="wb-source-mail"
                    onClick={() => openMail(item.mailId)}
                  >
                    <Mail />
                    {t("workbench.item.openLinkedEmail")}
                    <ArrowUpRight />
                  </Button>
                </Field>
              )}
              {item.endDate && item.endDate < item.date && (
                <Alert variant="destructive">
                  <AlertDescription>
                    {t("workbench.calendar.endDateWorkDate")}
                  </AlertDescription>
                </Alert>
              )}
              {error && (
                <Alert variant="destructive">
                  <AlertDescription>{error}</AlertDescription>
                </Alert>
              )}
            </FieldGroup>
          </ScrollArea>
          <SheetFooter>
            <div className="wb-editor-footer-note">
              <span>
                {item.revision
                  ? t("workbench.item.changesSharedAcrossViews")
                  : t("workbench.calendar.newRecordsAppearCalendar")}
              </span>
              {item.revision > 0 && (
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      type="button"
                      variant="ghost"
                      size="icon-sm"
                      className="hover:bg-destructive/10 hover:text-destructive focus-visible:text-destructive"
                      aria-label={t("workbench.item.deleteWorkItem")}
                      disabled={busy}
                      onClick={remove}
                    >
                      <Trash2 />
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    {t("workbench.item.deleteWorkItem")}
                  </TooltipContent>
                </Tooltip>
              )}
            </div>
            <Button
              type="submit"
              disabled={
                busy ||
                !item.title.trim() ||
                !!(item.endDate && item.endDate < item.date)
              }
            >
              <Check />
              {t("workbench.report.saveRecord")}
            </Button>
          </SheetFooter>
        </form>
      </SheetContent>
    </Sheet>
  );
}

const reportPromptStorageKey = "anser-work-report-prompt";
const reportPromptLimit = 2000;

function WorkReport({
  items,
  projects,
  writeMail,
  from,
  to,
  setFrom,
  setTo,
  projectSelection,
}: {
  items: WorkItem[];
  projects: WorkProject[];
  from: string;
  to: string;
  setFrom: (value: string) => void;
  setTo: (value: string) => void;
  projectSelection: ReactNode;
  writeMail: (subject: string, body: string) => void;
}) {
  const aiEnabled = useAiEnabled();
  const today = new Date();
  const [report, setReport] = useState("");
  const [processing, setProcessing] = useState(false);
  const [reportPrompt, setReportPrompt] = useState(() => {
    try {
      return localStorage.getItem(reportPromptStorageKey) ?? "";
    } catch {
      return "";
    }
  });
  const [promptOpen, setPromptOpen] = useState(false);
  const [promptDraft, setPromptDraft] = useState(reportPrompt);
  const request = useRef("");
  const reportViewport = useRef<HTMLDivElement>(null);
  const filtered = useMemo(
    () =>
      items
        .filter((item) => item.date >= from && item.date <= to)
        .sort(
          (a, b) =>
            b.date.localeCompare(a.date) || b.time.localeCompare(a.time),
        ),
    [items, from, to],
  );
  useLayoutEffect(() => {
    const viewport = reportViewport.current;
    if (viewport) viewport.scrollTop = 0;
  }, [filtered]);
  useEffect(() => {
    setReport("");
    setProcessing(false);
    if (!aiEnabled) setPromptOpen(false);
    return () => {
      cancelMailAi(request.current);
      request.current = "";
    };
  }, [filtered, aiEnabled]);
  useEffect(() => {
    const reset = () => {
      cancelMailAi(request.current);
      request.current = "";
      setReport("");
      setProcessing(false);
    };
    window.addEventListener("anser-translation-config-changed", reset);
    return () =>
      window.removeEventListener("anser-translation-config-changed", reset);
  }, []);
  const subject = t("workbench.report.workReport", {
    value0: from,
    value1: to,
  });
  const total = totals(filtered);
  const rows = filtered.map((item) => [
    item.date,
    item.title,
    workStatus(item.status),
    item.project,
  ]);
  const projectOrder = useMemo(
    () =>
      new Map(projects.map((project, index) => [project.name.trim(), index])),
    [projects],
  );
  const projectTone = (name: string) => {
    const index = projectOrder.get(name.trim());
    return index === undefined ? "none" : String(index % 6);
  };
  const locale = dateLocale();
  const includeYear = from.slice(0, 4) !== to.slice(0, 4);
  const sections = useMemo(() => {
    const itemsByDate = new Map<string, WorkItem[]>();
    for (const item of filtered) {
      const day = itemsByDate.get(item.date);
      if (day) day.push(item);
      else itemsByDate.set(item.date, [item]);
    }
    const formatDate = new Intl.DateTimeFormat(locale, {
      month: "long",
      day: "numeric",
      ...(includeYear ? { year: "numeric" } : {}),
    });
    const formatWeekday = new Intl.DateTimeFormat(locale, { weekday: "long" });
    return [...itemsByDate].map(([date, entries]) => {
      const projects = new Map<string, WorkItem[]>();
      for (const item of entries) {
        const project = item.project?.trim() ?? "";
        const group = projects.get(project);
        if (group) group.push(item);
        else projects.set(project, [item]);
      }
      const orderedProjects = [...projects].sort(([left], [right]) => {
        if (!left) return right ? 1 : 0;
        if (!right) return -1;
        const leftOrder = projectOrder.get(left) ?? Infinity;
        const rightOrder = projectOrder.get(right) ?? Infinity;
        return leftOrder === rightOrder
          ? left.localeCompare(right, undefined, { numeric: true })
          : leftOrder - rightOrder;
      });
      const day = parseISO(date);
      let start = 1;
      const groups = orderedProjects.map(([project, items]) => {
        const group = { project, items, start };
        start += items.length;
        return group;
      });
      return {
        date,
        label: formatDate.format(day),
        weekday: formatWeekday.format(day),
        groups,
      };
    });
  }, [filtered, projectOrder, locale, includeYear]);
  const hasSummary = aiEnabled && Boolean(report);
  const workLines = (format: "markdown" | "text") =>
    sections.flatMap(({ date, groups }) => {
      const lines = [format === "markdown" ? `## ${date}` : date];
      for (const { project, items: projectItems, start } of groups) {
        if (project)
          lines.push(format === "markdown" ? `### ${project}` : `· ${project}`);
        projectItems.forEach((item, index) => {
          lines.push(
            `${start + index}. ${[item.title, workStatus(item.status)].filter(Boolean).join(" · ")}`,
          );
          if (item.notes)
            lines.push(
              ...item.notes
                .split("\n")
                .filter(Boolean)
                .map((line) =>
                  format === "markdown" ? `   ${line}` : `  ${line}`,
                ),
            );
          for (const entry of item.checklist)
            lines.push(`${format === "markdown" ? "   " : "  "}${entry.text}`);
        });
      }
      lines.push("");
      return lines;
    });
  const header = [
    t("workbench.calendar.date"),
    t("table.workItem"),
    t("workbench.item.workStatus"),
    t("common.project"),
  ];
  const overview = [
    subject,
    t("workbench.report.checklistItemsCompleted", {
      value0: total.checked,
      value1: total.checklist,
    }),
  ];
  const markdown = [
    `# ${subject}`,
    "",
    ...overview.slice(1),
    "",
    aiEnabled ? report : "",
    "",
    ...workLines("markdown"),
  ].join("\n");
  function range(a: Date, b: Date) {
    setFrom(workDate(a));
    setTo(workDate(b));
  }
  function download(ext: "csv" | "md") {
    const data =
      ext === "md"
        ? markdown
        : "\uFEFF" +
          [header, ...rows]
            .map((row) =>
              row
                .map((value) => {
                  let cell = String(value);
                  if (/^[\t\r\n ]*[=+\-@]/.test(cell)) cell = "'" + cell;
                  return '"' + cell.replaceAll('"', '""') + '"';
                })
                .join(","),
            )
            .join("\r\n");
    const url = URL.createObjectURL(
      new Blob([data], { type: "text/plain;charset=utf-8" }),
    );
    const link = document.createElement("a");
    link.href = url;
    link.download = `anser-${from}-${to}.${ext}`;
    link.click();
    setTimeout(() => URL.revokeObjectURL(url), 1000);
  }
  async function generate() {
    if (!aiEnabled || request.current) return;
    const id = crypto.randomUUID();
    request.current = id;
    setProcessing(true);
    try {
      const config = await mailAiConfig();
      if (request.current !== id) return;
      if (!config || config.revision === "demo") {
        toast.error(t("reader.summary.setModelMailAi"));
        return;
      }
      const body = JSON.stringify({
        period: [from, to],
        total,
        items: filtered.map((item) => ({
          date: item.date,
          time: item.time,
          endDate: item.endDate || "",
          title: item.title,
          status: item.status,
          statusLabel: workStatus(item.status),
          project: item.project,
          priority: item.priority,
          priorityLabel: workPriority(item.priority),
          important: Boolean(item.important),
          urgent: Boolean(item.urgent),
          notes: item.notes,
          checklist: item.checklist,
          linkedMailSubject: item.mailSubject || "",
        })),
      });
      if (new TextEncoder().encode(body).length > 48_000) {
        toast.error(t("workbench.report.chooseShorterReportingPeriod"));
        return;
      }
      const reply = await call<{ text: string }>("run_mail_ai", {
        requestId: id,
        revision: config.revision,
        input: {
          kind: "report",
          body,
          language: interfaceLanguage(),
          instructions: reportPrompt || undefined,
        },
      });
      if (request.current === id) {
        setReport(reply.text);
      }
    } catch (error) {
      if (request.current === id) toast.error(mailAiError(error));
    } finally {
      if (request.current === id) {
        request.current = "";
        setProcessing(false);
      }
    }
  }
  function savePrompt() {
    const next = promptDraft.trim();
    try {
      if (next) localStorage.setItem(reportPromptStorageKey, next);
      else localStorage.removeItem(reportPromptStorageKey);
    } catch {
      // Keep the prompt for this session when local persistence is unavailable.
    }
    setReportPrompt(next);
    setPromptDraft(next);
    setPromptOpen(false);
    setReport("");
    toast.success(
      t(next ? "workbench.report.promptSaved" : "workbench.report.promptReset"),
    );
  }
  const period =
    from === workDate(today) && to === from
      ? "today"
      : from === workDate(startOfWeek(today, { weekStartsOn: 1 })) &&
          to === workDate(endOfWeek(today, { weekStartsOn: 1 }))
        ? "week"
        : from === workDate(startOfMonth(today)) &&
            to === workDate(endOfMonth(today))
          ? "month"
          : "custom";
  const title =
    period === "today"
      ? t("workbench.report.today")
      : period === "week"
        ? t("workbench.report.week")
        : period === "month"
          ? t("workbench.report.month")
          : t("workbench.report.title");
  return (
    <>
      <div className="wb-report-layout">
        <ScrollArea className="wb-report-sidebar">
          <Card className="wb-report-options">
            <CardHeader>
              <CardTitle>{t("workbench.report.range")}</CardTitle>
            </CardHeader>
            <CardContent>
              <FieldGroup>
                <Field>
                  <div className="wb-report-range-label">
                    <FieldLabel>{t("common.date.range")}</FieldLabel>
                    <Popover>
                      <PopoverTrigger asChild>
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon-sm"
                          aria-label={t("workbench.report.customRange")}
                        >
                          <CalendarDays />
                        </Button>
                      </PopoverTrigger>
                      <PopoverContent
                        align="end"
                        className="wb-report-range-popover w-80 max-w-[calc(100vw-2rem)] p-4"
                      >
                        <PopoverHeader>
                          <PopoverTitle>
                            {t("workbench.report.customRange")}
                          </PopoverTitle>
                        </PopoverHeader>
                        <FieldGroup className="wb-report-range-fields">
                          <Field>
                            <FieldLabel>{t("common.startDate")}</FieldLabel>
                            <DatePicker
                              date={from}
                              maxDate={to}
                              label={t("common.startDate")}
                              onChange={setFrom}
                            />
                          </Field>
                          <Field>
                            <FieldLabel>{t("common.endDate")}</FieldLabel>
                            <DatePicker
                              date={to}
                              minDate={from}
                              label={t("common.endDate")}
                              onChange={setTo}
                            />
                          </Field>
                        </FieldGroup>
                      </PopoverContent>
                    </Popover>
                  </div>
                  <ToggleGroup
                    type="single"
                    value={period}
                    aria-label={t("workbench.report.range")}
                    onValueChange={(value) => {
                      if (value === "today") range(today, today);
                      if (value === "week")
                        range(
                          startOfWeek(today, { weekStartsOn: 1 }),
                          endOfWeek(today, { weekStartsOn: 1 }),
                        );
                      if (value === "month")
                        range(startOfMonth(today), endOfMonth(today));
                    }}
                  >
                    <ToggleGroupItem value="today">
                      {t("common.date.today")}
                    </ToggleGroupItem>
                    <ToggleGroupItem value="week">
                      {t("common.date.thisWeek")}
                    </ToggleGroupItem>
                    <ToggleGroupItem value="month">
                      {t("common.date.thisMonth")}
                    </ToggleGroupItem>
                  </ToggleGroup>
                </Field>
                <Field>
                  <FieldLabel>{t("workbench.project.workProject")}</FieldLabel>
                  {projectSelection}
                </Field>
                {aiEnabled && (
                  <Field>
                    <FieldLabel>
                      {t("workbench.report.aiReportPrompt")}
                    </FieldLabel>
                    <Button
                      type="button"
                      variant="outline"
                      className="wb-report-prompt-trigger"
                      onClick={() => {
                        setPromptDraft(reportPrompt);
                        setPromptOpen(true);
                      }}
                    >
                      <Settings2 />
                      <span>{t("workbench.report.customPrompt")}</span>
                      {reportPrompt && (
                        <Badge variant="secondary">
                          {t("workbench.report.customized")}
                        </Badge>
                      )}
                    </Button>
                  </Field>
                )}
              </FieldGroup>
              <div className="wb-report-numbers tabular-nums">
                <span>
                  {t("workbench.report.workRecords")}
                  <strong>{filtered.length}</strong>
                </span>
                <span>
                  {t("common.completed")}
                  <strong>{total.done}</strong>
                </span>
              </div>
              {aiEnabled && (
                <>
                  <Button
                    variant="outline"
                    aria-busy={processing || undefined}
                    disabled={processing || !filtered.length || from > to}
                    onClick={() => void generate()}
                  >
                    <ButtonLabel
                      reserve={[
                        t("workbench.report.generatingReport"),
                        t("workbench.report.generateAiReport"),
                      ]}
                      reserveIcon
                      icon={
                        processing ? (
                          <LoaderCircle className="animate-spin" />
                        ) : (
                          <Sparkles />
                        )
                      }
                    >
                      {processing
                        ? t("workbench.report.generatingReport")
                        : t("workbench.report.generateAiReport")}
                    </ButtonLabel>
                  </Button>
                  {processing && (
                    <Button
                      variant="ghost"
                      size="sm"
                      onClick={() => {
                        cancelMailAi(request.current);
                        request.current = "";
                        setProcessing(false);
                      }}
                    >
                      {t("common.cancel")}
                    </Button>
                  )}
                </>
              )}
            </CardContent>
          </Card>
        </ScrollArea>
        <Card className="wb-report-paper">
          <CardHeader>
            <div className="wb-report-heading">
              <div>
                <CardTitle>{title}</CardTitle>
                <CardDescription>
                  {from} — {to}
                </CardDescription>
              </div>
              <div className="wb-report-actions">
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={!filtered.length}
                      aria-label={t("workbench.report.copyReport")}
                      onClick={() =>
                        void copyText(markdown).then((copied) => {
                          if (copied)
                            toast.success(t("workbench.report.copied"));
                          else
                            toast.error(t("workbench.report.copyReportFailed"));
                        })
                      }
                    >
                      <Copy />
                      <span className="wb-report-action-label">
                        {t("common.copy")}
                      </span>
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    {t("workbench.report.copyReport")}
                  </TooltipContent>
                </Tooltip>
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="ghost"
                      size="sm"
                      disabled={!filtered.length}
                      aria-label={t("workbench.report.downloadMarkdown")}
                      onClick={() => download("md")}
                    >
                      <Download />
                      <span className="wb-report-action-label">
                        {t("workbench.report.downloadMarkdown")}
                      </span>
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    {t("workbench.report.downloadMarkdown")}
                  </TooltipContent>
                </Tooltip>
                <DropdownMenu>
                  <DropdownMenuTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={t("workbench.report.moreReportActions")}
                      disabled={!filtered.length}
                    >
                      <MoreHorizontal />
                    </Button>
                  </DropdownMenuTrigger>
                  <DropdownMenuContent align="end">
                    <DropdownMenuGroup>
                      <DropdownMenuItem onSelect={() => download("csv")}>
                        {t("workbench.report.exportCsv")}
                      </DropdownMenuItem>
                      <DropdownMenuItem
                        onSelect={() =>
                          void printWorkReport(
                            subject,
                            [
                              ...overview.slice(1),
                              "",
                              report,
                              "",
                              ...workLines("text"),
                            ].join("\n"),
                          ).catch(() =>
                            toast.error(
                              t("workbench.report.printWorkReportFailed"),
                            ),
                          )
                        }
                      >
                        {t("workbench.report.printSavePdf")}
                      </DropdownMenuItem>
                      <DropdownMenuItem
                        onSelect={() => writeMail(subject, markdown)}
                      >
                        {t("workbench.report.openEmailDraft")}
                      </DropdownMenuItem>
                    </DropdownMenuGroup>
                  </DropdownMenuContent>
                </DropdownMenu>
              </div>
            </div>
          </CardHeader>
          <ScrollArea
            className="wb-report-scroll"
            data-empty={!filtered.length || undefined}
            viewportRef={reportViewport}
            viewportProps={{ tabIndex: 0 }}
          >
            <CardContent>
              {hasSummary && (
                <section className="wb-report-summary">
                  <h3>
                    <Sparkles />
                    {t("workbench.report.aiWorkSummary")}
                    <Tooltip>
                      <TooltipTrigger asChild>
                        <Button
                          type="button"
                          variant="ghost"
                          size="icon-sm"
                          className="wb-report-summary-copy"
                          aria-label={t("workbench.report.copySummary")}
                          onClick={() =>
                            void copyText(report).then((copied) =>
                              copied
                                ? toast.success(t("reader.summary.copied"))
                                : toast.error(
                                    t("reader.summary.copySummaryFailed"),
                                  ),
                            )
                          }
                        >
                          <Copy />
                        </Button>
                      </TooltipTrigger>
                      <TooltipContent>
                        {t("workbench.report.copySummary")}
                      </TooltipContent>
                    </Tooltip>
                  </h3>
                  <div
                    className="wb-report-summary-text"
                    dangerouslySetInnerHTML={{
                      __html: renderSafeMarkdown(report, true),
                    }}
                  />
                </section>
              )}
              <div className="wb-report-timeline wb-timeline">
                {sections.map(({ date, label, weekday, groups }) => (
                  <section
                    className="wb-report-date wb-timeline-entry"
                    key={date}
                  >
                    <h3>
                      <time dateTime={date}>{label}</time>
                      {" · "}
                      <span>{weekday}</span>
                    </h3>
                    <div className="wb-report-projects">
                      {groups.map(({ project, items: projectItems, start }) => (
                        <div
                          className="wb-report-project"
                          key={project || "\0"}
                        >
                          {project && (
                            <h4
                              className="wb-report-project-title wb-task-project"
                              data-project-tone={projectTone(project)}
                            >
                              <span className="workbench-project-dot" />
                              <span>{project}</span>
                            </h4>
                          )}
                          <ol start={start}>
                            {projectItems.map((item) => (
                              <li key={item.id}>
                                <div className="wb-report-item-row">
                                  <span className="wb-report-item-title">
                                    {item.time && (
                                      <time dateTime={item.time}>
                                        {item.time}
                                      </time>
                                    )}
                                    <strong>{item.title}</strong>
                                  </span>
                                  <StatusLabel status={item.status} />
                                </div>
                                {item.notes && (
                                  <p className="wb-report-item-notes">
                                    {item.notes}
                                  </p>
                                )}
                                {item.checklist.length > 0 && (
                                  <ul className="wb-report-checklist">
                                    {item.checklist.map((entry, index) => (
                                      <li
                                        key={index}
                                        data-done={entry.done || undefined}
                                      >
                                        {entry.text}
                                      </li>
                                    ))}
                                  </ul>
                                )}
                              </li>
                            ))}
                          </ol>
                        </div>
                      ))}
                    </div>
                  </section>
                ))}
              </div>
              {!filtered.length && (
                <Empty className="wb-structured-empty">
                  <EmptyHeader>
                    <EmptyMedia variant="icon">
                      <FileText aria-hidden="true" />
                    </EmptyMedia>
                    <EmptyTitle>{t("workbench.report.empty")}</EmptyTitle>
                    <EmptyDescription>
                      {t("workbench.project.chooseAnotherDateRange")}
                    </EmptyDescription>
                  </EmptyHeader>
                </Empty>
              )}
            </CardContent>
          </ScrollArea>
        </Card>
      </div>
      <Dialog open={aiEnabled && promptOpen} onOpenChange={setPromptOpen}>
        <DialogContent className="wb-report-prompt-dialog">
          <DialogHeader>
            <DialogTitle>
              {t("workbench.report.customizeAiReportPrompt")}
            </DialogTitle>
            <DialogDescription>
              {t("workbench.report.promptHelp")}
            </DialogDescription>
          </DialogHeader>
          <Field>
            <FieldLabel htmlFor="work-report-prompt">
              {t("workbench.report.additionalReportInstructions")}
            </FieldLabel>
            <Textarea
              id="work-report-prompt"
              value={promptDraft}
              maxLength={reportPromptLimit}
              placeholder={t("workbench.report.exampleGroupProjectList")}
              onChange={(event) => setPromptDraft(event.target.value)}
            />
            <FieldDescription className="wb-report-prompt-count">
              {t("workbench.item.characters", {
                value0: promptDraft.length,
                value1: reportPromptLimit,
              })}
            </FieldDescription>
          </Field>
          <DialogFooter className="wb-report-prompt-actions">
            <Button
              type="button"
              variant="ghost"
              onClick={() => setPromptDraft("")}
            >
              <RotateCcw />
              {t("workbench.report.defaultPrompt")}
            </Button>
            <Button type="button" onClick={savePrompt}>
              {t("workbench.report.savePrompt")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}

const WorkbenchDayContent =
  createContext<
    (props: React.ComponentProps<typeof CalendarDayButton>) => React.JSX.Element
  >(CalendarDayButton);

const workbenchCalendarComponents = {
  DayButton(props: React.ComponentProps<typeof CalendarDayButton>) {
    return useContext(WorkbenchDayContent)(props);
  },
};

function AgendaPane({
  selected,
  count,
  children,
}: {
  selected: Date;
  count: number;
  children: ReactNode;
}) {
  const anchor = useRef<HTMLDivElement>(null);
  const [compact, setCompact] = useState(false);
  useLayoutEffect(() => {
    const workspace = anchor.current?.closest(".workbench");
    if (!workspace) return;
    const observer = new ResizeObserver(([entry]) => {
      const width = entry.contentRect.width;
      if (width > 0) setCompact(width <= 680);
    });
    observer.observe(workspace);
    return () => observer.disconnect();
  }, []);
  const label = t("workbench.agenda.open", {
    value0: selected.toLocaleDateString(dateLocale(), {
      month: "short",
      day: "numeric",
    }),
    value1: count,
  });
  const agenda = <Card className="wb-agenda">{children}</Card>;
  return (
    <div className="wb-agenda-pane" ref={anchor}>
      {compact ? (
        <Sheet>
          <SheetTrigger asChild>
            <Button variant="secondary" className="w-full">
              <CalendarDays data-icon="inline-start" />
              {label}
            </Button>
          </SheetTrigger>
          <SheetContent
            className="workbench wb-agenda-sheet"
            onCloseAutoFocus={(event) => {
              const day =
                anchor.current?.parentElement?.querySelector<HTMLElement>(
                  '[data-selected-single="true"]',
                );
              if (day) {
                event.preventDefault();
                day.focus({ preventScroll: true });
              }
            }}
            aria-describedby={undefined}
          >
            <SheetHeader className="sr-only">
              <SheetTitle>{label}</SheetTitle>
            </SheetHeader>
            {agenda}
          </SheetContent>
        </Sheet>
      ) : (
        agenda
      )}
    </div>
  );
}

export function Workbench({
  seed,
  onSeedConsumed,
  openMail,
  writeMail,
}: {
  seed?: WorkItem;
  onSeedConsumed: () => void;
  openMail: (id: string) => void;
  writeMail: (subject: string, body: string) => void;
}) {
  const [items, setItems] = useState<WorkItem[]>([]);
  const [projects, setProjects] = useState<WorkProject[]>([]);
  const [projectsOpen, setProjectsOpen] = useState(false);
  const [projectFilter, setProjectFilter] = useState("");
  const [query, setQuery] = useState("");
  const [statusFilter, setStatusFilter] = useState("");
  const [layout, setLayout] = useState("table");
  const [selected, setSelected] = useState(
    seed ? parseISO(seed.date) : new Date(),
  );
  const [reportFrom, setReportFrom] = useState(() =>
    workDate(startOfWeek(new Date(), { weekStartsOn: 1 })),
  );
  const [reportTo, setReportTo] = useState(() =>
    workDate(endOfWeek(new Date(), { weekStartsOn: 1 })),
  );
  const [month, setMonth] = useState(selected);
  const today = new Date();
  function selectDate(next: Date) {
    setSelected(next);
    setMonth(next);
  }
  const [view, setView] = useState("calendar");
  const [calendarMode, setCalendarMode] = useState<CalendarMode>("month");
  const [quick, setQuick] = useState("");
  const [editing, setEditing] = useState<WorkItem>();
  const [contextItemId, setContextItemId] = useState<string | null>(null);
  const [error, setError] = useState("");
  const mutation = useRef(false);
  const [busy, setBusy] = useState(false);
  const [savingItem, setSavingItem] = useState(false);
  const [loading, setLoading] = useState(true);
  const [reload, setReload] = useState(0);
  const [groupBy, setGroupBy] = useState("none");
  const [draggingItemId, setDraggingItemId] = useState<string | null>(null);
  const [dropTarget, setDropTarget] = useState<HTMLElement | null>(null);
  const [dragGhost, setDragGhost] = useState<{
    title: string;
    x: number;
    y: number;
    width: number;
  } | null>(null);
  const dragSession = useRef<{
    pointerId: number;
    item: WorkItem;
    board: HTMLElement | null;
    startX: number;
    startY: number;
    offsetX: number;
    offsetY: number;
    active: boolean;
  } | null>(null);
  const suppressedTaskClick = useRef<string | null>(null);
  const { askConfirmation, confirmationDialog } = useConfirmation();
  useEffect(() => {
    let active = true;
    void Promise.all([
      call<WorkItem[]>("list_work_items"),
      call<WorkProject[]>("list_work_projects"),
    ])
      .then(([value, projectList]) => {
        if (active) {
          setItems(value);
          setProjects(projectList);
          setError("");
        }
      })
      .catch(() => {
        if (active) setError(t("workbench.item.loadFailed"));
      })
      .finally(() => {
        if (active) setLoading(false);
      });
    return () => {
      active = false;
    };
  }, [reload]);
  useEffect(() => {
    if (seed) {
      setEditing(seed);
      setSelected(parseISO(seed.date));
      setMonth(parseISO(seed.date));
      onSeedConsumed();
    }
  }, [seed, onSeedConsumed]);
  const activeProject = projects.find(
    (project) => project.id === projectFilter,
  );
  const visible = useMemo(
    () =>
      items
        .filter(
          (item) =>
            (!projectFilter ||
              (projectFilter === "__none__"
                ? !item.project
                : item.project === activeProject?.name)) &&
            (view !== "items" ||
              ((!statusFilter || item.status === statusFilter) &&
                `${item.title} ${item.project} ${item.notes} ${item.mailSubject ?? ""}`
                  .toLocaleLowerCase()
                  .includes(query.trim().toLocaleLowerCase()))),
        )
        .sort(newestWorkItemFirst),
    [items, projectFilter, activeProject, view, statusFilter, query],
  );
  const projectTone = (name: string) => {
    if (!name) return "none";
    const index = projects.findIndex((project) => project.name === name);
    return index < 0 ? "none" : String(index % 6);
  };
  const renderCalendarDay = (
    props: React.ComponentProps<typeof CalendarDayButton>,
  ) => {
    const day = workDate(props.day.date);
    const entries = visible
      .filter((item) => isWorkItemOnDate(item, day))
      .sort(
        (a, b) =>
          a.time.localeCompare(b.time) || a.title.localeCompare(b.title),
      );
    return (
      <CalendarDayButton
        {...props}
        data-has-work={entries.length > 0 || undefined}
        className={`workbench-day ${
          props.modifiers.outside
            ? "workbench-day-outside"
            : "workbench-day-current-month"
        }`}
        aria-label={t("workbench.item.workItems", {
          value0: day,
          value1: entries.length,
        })}
      >
        <span
          className="workbench-day-number"
          data-today={props.modifiers.today || undefined}
        >
          {props.day.date.getDate()}
        </span>
        <WorkbenchCalendarEntries
          entries={entries}
          projectTone={projectTone}
          busy={busy || savingItem}
          loading={loading}
          onOpen={setEditing}
          onDelete={remove}
        />
      </CalendarDayButton>
    );
  };
  const date = workDate(selected);
  const daily = visible
    .filter((item) => isWorkItemOnDate(item, date))
    .sort((a, b) => a.time.localeCompare(b.time));
  const activeDaily = daily.filter((item) => item.status !== "done");
  async function copyDailyWorkItems() {
    const value = [
      date.replaceAll("-", "/"),
      ...daily.flatMap((item, index) => [
        `${index + 1}.${item.title}`,
        ...item.checklist.map((entry) => `  -- ${entry.text}`),
      ]),
    ].join("\n");
    if (await copyText(value)) toast.success(t("workbench.agenda.copied"));
    else toast.error(t("workbench.agenda.copyFailed"));
  }
  const groups = new Map<string, WorkItem[]>();
  for (const item of visible) {
    const label =
      groupBy === "project"
        ? item.project || t("workbench.project.noProject")
        : groupBy === "priority"
          ? workPriority(item.priority)
          : groupBy === "date"
            ? item.date
            : workStatus(item.status);
    const group = groups.get(label);
    if (group) group.push(item);
    else groups.set(label, [item]);
  }
  async function save(item: WorkItem, after?: () => void, quiet = false) {
    if (mutation.current || loading || !item.title.trim()) return;
    mutation.current = true;
    if (quiet) setSavingItem(true);
    else setBusy(true);
    try {
      const saved = await call<WorkItem>("save_work_item", {
        item: { ...item, title: item.title.trim() },
      });
      setItems((previous) => [
        ...previous.filter((current) => current.id !== saved.id),
        saved,
      ]);
      after?.();
      setError("");
    } catch {
      setError(t("workbench.item.saveFailed"));
    } finally {
      mutation.current = false;
      if (quiet) setSavingItem(false);
      else setBusy(false);
    }
  }
  async function remove(item: WorkItem) {
    if (
      mutation.current ||
      loading ||
      !(await askConfirmation({
        title: t("workbench.item.deleteWorkItem"),
        description: item.title,
        action: t("common.delete"),
        destructive: true,
      }))
    )
      return;
    if (mutation.current) return;
    mutation.current = true;
    setBusy(true);
    try {
      await call("delete_work_item", { id: item.id, revision: item.revision });
      setItems((previous) =>
        previous.filter((current) => current.id !== item.id),
      );
      setEditing(undefined);
    } catch {
      setError(t("workbench.item.saveFailed"));
    } finally {
      mutation.current = false;
      setBusy(false);
    }
  }
  function moveToQuadrant(item: WorkItem, important: boolean, urgent: boolean) {
    if (!!item.important === important && !!item.urgent === urgent) return;
    void save({ ...item, important, urgent }, undefined, true);
  }
  function workDropTarget(x: number, y: number, board: HTMLElement | null) {
    const hit = document.elementFromPoint?.(x, y);
    if (!board) return hit?.closest<HTMLElement>(".wb-matrix-quadrant") ?? null;
    const column = hit?.closest<HTMLElement>(".wb-board-column");
    return column?.parentElement === board ? column : null;
  }
  function resetWorkDrag() {
    dragSession.current = null;
    setDraggingItemId(null);
    setDropTarget(null);
    setDragGhost(null);
  }
  function beginWorkDrag(
    event: ReactPointerEvent<HTMLDivElement>,
    item: WorkItem,
  ) {
    if (
      busy ||
      loading ||
      mutation.current ||
      !event.isPrimary ||
      event.pointerType === "touch" ||
      event.button !== 0 ||
      (event.target as Element).closest(
        'button:not(.wb-task-title), a, input, textarea, select, [contenteditable="true"]',
      )
    )
      return;
    suppressedTaskClick.current = null;
    const bounds = event.currentTarget.getBoundingClientRect();
    dragSession.current = {
      pointerId: event.pointerId,
      item,
      board: event.currentTarget.closest(".workbench-board"),
      startX: event.clientX,
      startY: event.clientY,
      offsetX: event.clientX - bounds.left,
      offsetY: event.clientY - bounds.top,
      active: false,
    };
    // Capture on the pressed element so a click without movement still opens the record.
    (event.target as Element).setPointerCapture?.(event.pointerId);
  }
  function updateWorkDrag(event: ReactPointerEvent<HTMLDivElement>) {
    const session = dragSession.current;
    if (!session || session.pointerId !== event.pointerId) return;
    if (
      !session.active &&
      Math.hypot(
        event.clientX - session.startX,
        event.clientY - session.startY,
      ) < 5
    )
      return;
    session.active = true;
    event.preventDefault();
    setDraggingItemId(session.item.id);
    setDropTarget(workDropTarget(event.clientX, event.clientY, session.board));
    setDragGhost({
      title: session.item.title,
      x: event.clientX - session.offsetX,
      y: event.clientY - session.offsetY,
      width: event.currentTarget.getBoundingClientRect().width,
    });
  }
  function finishWorkDrag(
    event: ReactPointerEvent<HTMLDivElement>,
    cancelled = false,
  ) {
    const session = dragSession.current;
    if (!session || session.pointerId !== event.pointerId) return;
    const target =
      session.active && !cancelled
        ? workDropTarget(event.clientX, event.clientY, session.board)
        : null;
    if (session.active && !cancelled) {
      event.preventDefault();
      suppressedTaskClick.current = session.item.id;
      window.setTimeout(() => {
        if (suppressedTaskClick.current === session.item.id)
          suppressedTaskClick.current = null;
      }, 0);
    }
    // Pointer capture is released by the browser after pointerup/pointercancel.
    resetWorkDrag();
    if (!target) return;
    if (session.board) {
      const status = workStatuses.find(
        (value) => value === target.dataset.status,
      );
      if (status && status !== session.item.status)
        void save(updateWorkStatus(session.item, status), undefined, true);
    } else {
      const quadrant = workQuadrants[Number(target.dataset.quadrant)];
      if (quadrant)
        moveToQuadrant(session.item, quadrant.important, quadrant.urgent);
    }
  }
  async function changeProject(project: WorkProject, deleting: boolean) {
    if (mutation.current || loading) return false;
    const name = project.name.trim();
    if (!deleting && (!name || name.length > 80)) {
      toast.error(t("workbench.project.enterProjectName"));
      return false;
    }
    if (
      !deleting &&
      projects.some(
        (entry) =>
          entry.id !== project.id &&
          entry.name.toLocaleLowerCase() === name.toLocaleLowerCase(),
      )
    ) {
      toast.error(t("workbench.project.nameAlreadyExists"));
      return false;
    }
    mutation.current = true;
    setBusy(true);
    try {
      const previous = projects.find((entry) => entry.id === project.id);
      const data = await call<WorkbenchData>(
        deleting ? "delete_work_project" : "save_work_project",
        deleting
          ? { id: project.id, revision: project.revision }
          : { project: { ...project, name } },
      );
      setProjects(data.projects);
      setItems(data.items);
      if (deleting && projectFilter === project.id) setProjectFilter("");
      setEditing((draft) => {
        if (!draft) return draft;
        if (!previous) return { ...draft, project: name };
        if (draft.project !== previous.name) return draft;
        const current = data.items.find((item) => item.id === draft.id);
        const original = items.find((item) => item.id === draft.id);
        const revision =
          original?.project === previous.name &&
          original.revision === draft.revision &&
          (deleting || previous.name !== name) &&
          current?.revision === draft.revision + 1
            ? current.revision
            : draft.revision;
        return { ...draft, project: deleting ? "" : name, revision };
      });
      setError("");
      return true;
    } catch {
      toast.error(t("workbench.project.saveWorkProjectReload"));
      setError(t("workbench.project.saveWorkProjectReload"));
      return false;
    } finally {
      mutation.current = false;
      setBusy(false);
    }
  }
  const saveProject = (project: WorkProject) => changeProject(project, false);
  async function removeProject(project: WorkProject) {
    if (busy || loading) return;
    if (
      await askConfirmation({
        title: t("workbench.project.deleteProject", { value0: project.name }),
        description: t("workbench.project.linkedWorkRecordsKept", {
          value0: items.filter((item) => item.project === project.name).length,
        }),
        action: t("common.delete"),
        destructive: true,
      })
    )
      await changeProject(project, true);
  }
  function workDragBindings(item: WorkItem) {
    return {
      "data-dragging": draggingItemId === item.id || undefined,
      onPointerDown: (event: ReactPointerEvent<HTMLDivElement>) =>
        beginWorkDrag(event, item),
      onPointerMove: updateWorkDrag,
      onPointerUp: finishWorkDrag,
      onPointerCancel: (event: ReactPointerEvent<HTMLDivElement>) =>
        finishWorkDrag(event, true),
      onLostPointerCapture: (event: ReactPointerEvent<HTMLDivElement>) =>
        finishWorkDrag(event, true),
      onClickCapture: (event: React.MouseEvent) => {
        if (suppressedTaskClick.current !== item.id || event.detail === 0)
          return;
        suppressedTaskClick.current = null;
        event.preventDefault();
        event.stopPropagation();
      },
    };
  }
  function taskRow(
    item: WorkItem,
    compact = false,
    agendaKind?: "all-day" | "timed",
  ) {
    const showProject = !compact && !agendaKind && Boolean(item.project);
    const showChecklist = !compact && !agendaKind && item.checklist.length > 0;
    const showContinuation = agendaKind === "all-day" && item.date !== date;
    const showAgendaStatus = Boolean(agendaKind) && item.status !== "done";
    const title = agendaKind ? (
      <span className="wb-agenda-task-heading-text">{item.title}</span>
    ) : (
      <span>{item.title}</span>
    );
    const row = (
      <div
        className={
          compact
            ? "wb-task-row wb-task-compact wb-matrix-task"
            : agendaKind
              ? `wb-task-row wb-agenda-task wb-agenda-task-${agendaKind}`
              : "wb-task-row"
        }
        key={item.id}
        title={
          compact
            ? t("workbench.quadrant.dragAnotherQuadrantUpdate")
            : undefined
        }
        {...(compact && workDragBindings(item))}
      >
        <Checkbox
          aria-label={item.title}
          checked={item.status === "done"}
          disabled={busy || savingItem || loading}
          onCheckedChange={(checked) =>
            void save(
              updateWorkStatus(item, checked === true ? "done" : "todo"),
              undefined,
              true,
            )
          }
        />
        <Button
          variant="ghost"
          className="wb-task-title"
          title={item.title}
          data-done={item.status === "done"}
          onClick={() => setEditing(item)}
        >
          {title}
          {!compact && (showProject || showChecklist || showContinuation) && (
            <small>
              {showProject && (
                <span
                  className="wb-task-project"
                  data-project-tone={projectTone(item.project)}
                >
                  <span className="workbench-project-dot" />
                  <span>
                    {item.project || t("workbench.project.noProject")}
                  </span>
                </span>
              )}
              {showChecklist && (
                <span>
                  <Check />
                  {item.checklist.filter((entry) => entry.done).length}/
                  {item.checklist.length}
                </span>
              )}
              {showContinuation && (
                <span>{t("workbench.calendar.continued")}</span>
              )}
            </small>
          )}
        </Button>
        {item.priority === "high" && <Flag className="wb-priority" />}
        {showAgendaStatus && (
          <span className="wb-agenda-row-status">
            <StatusLabel status={item.status} />
          </span>
        )}
        {compact && (
          <span className="wb-row-date">
            {item.time ||
              parseISO(item.date).toLocaleDateString(dateLocale(), {
                month: "2-digit",
                day: "2-digit",
              })}
          </span>
        )}
      </div>
    );
    // Board cards own their menu, including their footer and status selector.
    if (!compact && view === "items") return row;
    return (
      <WorkItemContextMenu
        key={item.id}
        item={item}
        disabled={busy || loading}
        onOpen={setEditing}
        onDelete={remove}
      >
        {row}
      </WorkItemContextMenu>
    );
  }
  function renderAgendaEntry(item: WorkItem, kind: "all-day" | "timed") {
    return (
      <div
        className={`wb-agenda-entry wb-agenda-${kind}`}
        data-done={item.status === "done" || undefined}
        key={item.id}
      >
        <div className="wb-agenda-content">
          {taskRow(item, false, kind)}
          {item.checklist.length > 0 && (
            <div
              className="wb-agenda-checklist"
              aria-label={t("workbench.item.subtasks")}
            >
              {item.checklist.map((entry, index) => (
                <div
                  className="wb-agenda-checklist-row"
                  data-done={entry.done || undefined}
                  key={index}
                >
                  <Checkbox
                    aria-label={entry.text}
                    checked={entry.done}
                    disabled={busy || savingItem || loading}
                    onCheckedChange={(done) =>
                      void save(
                        updateWorkChecklist(
                          item,
                          item.checklist.map((check, position) =>
                            position === index
                              ? { ...check, done: done === true }
                              : check,
                          ),
                        ),
                        undefined,
                        true,
                      )
                    }
                  />
                  <span>{entry.text}</span>
                </div>
              ))}
            </div>
          )}
          {item.status !== "done" && item.mailId && (
            <Button
              className="wb-mail-link"
              variant="ghost"
              size="sm"
              onClick={() => openMail(item.mailId)}
            >
              <Mail />
              {t("workbench.item.openLinkedEmail")}
            </Button>
          )}
        </div>
      </div>
    );
  }
  function renderAgendaProjects(
    entries: WorkItem[],
    kind: "all-day" | "timed",
  ) {
    const projectGroups = new Map<string, WorkItem[]>();
    for (const item of entries) {
      const group = projectGroups.get(item.project);
      if (group) group.push(item);
      else projectGroups.set(item.project, [item]);
    }
    const projectOrder = new Map(
      projects.map((project, index) => [project.name, index]),
    );
    const compareProjects = (
      [left]: [string, WorkItem[]],
      [right]: [string, WorkItem[]],
    ) => {
      if (!left) return right ? 1 : 0;
      if (!right) return -1;
      const leftOrder = projectOrder.get(left);
      const rightOrder = projectOrder.get(right);
      if (leftOrder !== undefined && rightOrder !== undefined)
        return leftOrder - rightOrder;
      if (leftOrder !== undefined) return -1;
      if (rightOrder !== undefined) return 1;
      return left.localeCompare(right, undefined, { numeric: true });
    };
    const ProjectTitle = kind === "timed" ? "h5" : "h4";
    return (
      <div className="wb-agenda-projects">
        {[...projectGroups]
          .sort(compareProjects)
          .map(([project, items], index) => (
            <Fragment key={project || "\0"}>
              {index > 0 && <Separator className="wb-agenda-project-divider" />}
              <div className="wb-agenda-project">
                {project && (
                  <ProjectTitle
                    className="wb-agenda-project-title wb-task-project"
                    data-project-tone={projectTone(project)}
                  >
                    <span className="workbench-project-dot" />
                    <span>{project}</span>
                  </ProjectTitle>
                )}
                <div className="wb-agenda-project-items wb-agenda-project-items-indented">
                  {items.map((item) => renderAgendaEntry(item, kind))}
                </div>
              </div>
            </Fragment>
          ))}
      </div>
    );
  }
  function renderAgendaItems() {
    const allDay: WorkItem[] = [];
    const timeGroups = new Map<string, WorkItem[]>();
    for (const item of daily) {
      if (!item.time || item.date !== date) {
        allDay.push(item);
        continue;
      }
      const slot = timeGroups.get(item.time);
      if (slot) slot.push(item);
      else timeGroups.set(item.time, [item]);
    }
    return (
      <>
        {allDay.length > 0 && (
          <section
            className="wb-agenda-section"
            aria-label={t("workbench.calendar.day")}
          >
            <h3 className="wb-agenda-section-title">
              {t("workbench.calendar.day")}
            </h3>
            {renderAgendaProjects(allDay, "all-day")}
          </section>
        )}
        {timeGroups.size > 0 && (
          <section
            className="wb-agenda-section"
            aria-label={t("workbench.calendar.schedule")}
          >
            <h3 className="wb-agenda-section-title">
              {t("workbench.calendar.schedule")}
            </h3>
            <div className="wb-agenda-timeline wb-timeline">
              {[...timeGroups].map(([time, items]) => (
                <div
                  className="wb-agenda-time-group wb-timeline-entry"
                  key={time}
                >
                  <h4 className="wb-agenda-time-title">
                    <time dateTime={time}>{time}</time>
                  </h4>
                  {renderAgendaProjects(
                    items.sort((left, right) =>
                      left.title.localeCompare(right.title, undefined, {
                        numeric: true,
                      }),
                    ),
                    "timed",
                  )}
                </div>
              ))}
            </div>
          </section>
        )}
      </>
    );
  }
  const tableRows = (entries: WorkItem[]) =>
    entries.map((item) => ({
      id: item.id,
      complete: (
        <Checkbox
          aria-label={item.title}
          checked={item.status === "done"}
          disabled={busy || savingItem}
          onCheckedChange={(checked) =>
            void save(
              updateWorkStatus(item, checked === true ? "done" : "todo"),
              undefined,
              true,
            )
          }
        />
      ),
      work: (
        <Button
          variant="ghost"
          className="wb-table-title"
          title={item.title}
          onClick={() => setEditing(item)}
        >
          <span className="truncate">{item.title}</span>
        </Button>
      ),
      status: <WorkTableStatusBadge status={item.status} />,
      priority: <WorkTablePriorityBadge priority={item.priority} />,
      important: item.important ? (
        <WorkTableFlagBadge kind="important" />
      ) : null,
      urgent: item.urgent ? <WorkTableFlagBadge kind="urgent" /> : null,
      linkedMail: item.mailId ? (
        <Tooltip>
          <TooltipTrigger asChild>
            <Button
              type="button"
              variant="ghost"
              size="sm"
              className="wb-table-mail-link"
              aria-label={
                item.mailSubject
                  ? t("workbench.item.openLinkedEmailNamed", {
                      value0: item.mailSubject,
                    })
                  : t("workbench.item.openLinkedEmail")
              }
              onClick={() => openMail(item.mailId)}
            >
              <Mail />
              <span>
                {item.mailSubject || t("workbench.item.openLinkedEmail")}
              </span>
            </Button>
          </TooltipTrigger>
          <TooltipContent className="max-w-80 whitespace-normal break-words">
            {item.mailSubject || t("workbench.item.openLinkedEmail")}
          </TooltipContent>
        </Tooltip>
      ) : null,
      project: item.project ? (
        <span
          className="wb-table-project"
          data-project-tone={projectTone(item.project)}
          title={item.project}
        >
          <span className="workbench-project-dot" />
          {item.project}
        </span>
      ) : null,
      workDate: (
        <span
          className="wb-date-value block truncate"
          title={[item.date, item.endDate, item.time]
            .filter(Boolean)
            .join(" · ")}
        >
          {item.date}
          {item.time && ` · ${item.time}`}
          {item.endDate && ` – ${item.endDate}`}
        </span>
      ),
    }));
  const renderTable = (entries: WorkItem[]) => {
    const entriesById = new Map(entries.map((item) => [item.id, item]));
    return (
      <TaskDataTable
        label={t("workbench.item.workTable")}
        rows={tableRows(entries)}
        loadingLabel={loading ? t("common.loading") : undefined}
        fields={[
          ...(entries.length ? ["complete" as const] : []),
          "work",
          "status",
          "project",
          "workDate",
          "priority",
          "important",
          "urgent",
          "linkedMail",
        ]}
        pageSize={14}
        keepEmptyFields
        scrollRows={false}
        showRecordCount
        empty={
          <Empty className="wb-structured-empty">
            <EmptyHeader>
              <EmptyMedia variant="icon">
                <LayoutList aria-hidden="true" />
              </EmptyMedia>
              <EmptyTitle>
                {items.length
                  ? t("workbench.item.searchEmpty")
                  : t("workbench.item.noWorkItemsYet")}
              </EmptyTitle>
              <EmptyDescription>
                {items.length
                  ? t("workbench.item.searchEmptyHint")
                  : t("workbench.item.emptyHint")}
              </EmptyDescription>
            </EmptyHeader>
          </Empty>
        }
        selectedRowId={contextItemId}
        renderRow={(row, rowElement) => {
          const item = entriesById.get(row.id);
          if (!item) return rowElement;
          return (
            <ContextMenu
              onOpenChange={(open) => setContextItemId(open ? item.id : null)}
            >
              <ContextMenuTrigger asChild>{rowElement}</ContextMenuTrigger>
              <ContextMenuContent className="wb-work-item-menu">
                <ContextMenuLabel className="wb-work-item-menu-label">
                  {item.title}
                </ContextMenuLabel>
                <ContextMenuSeparator />
                <ContextMenuItem
                  disabled={busy || loading}
                  onSelect={() => setEditing(item)}
                >
                  <Pencil />
                  <span className="wb-context-label">
                    {t("workbench.item.editWorkItem")}
                  </span>
                </ContextMenuItem>
                <ContextMenuSub>
                  <ContextMenuSubTrigger disabled={busy || loading}>
                    <CircleDot />
                    <span className="wb-context-label">
                      {t("workbench.item.workStatus")}
                    </span>
                  </ContextMenuSubTrigger>
                  <ContextMenuSubContent className="wb-work-item-menu">
                    <ContextMenuRadioGroup
                      value={item.status}
                      onValueChange={(status) =>
                        void save(
                          updateWorkStatus(item, status as WorkStatus),
                          undefined,
                          true,
                        )
                      }
                    >
                      {workStatuses.map((status) => (
                        <ContextMenuRadioItem
                          key={status}
                          value={status}
                          disabled={busy || loading}
                        >
                          <StatusLabel status={status} />
                        </ContextMenuRadioItem>
                      ))}
                    </ContextMenuRadioGroup>
                  </ContextMenuSubContent>
                </ContextMenuSub>
                <ContextMenuSub>
                  <ContextMenuSubTrigger disabled={busy || loading}>
                    <FolderOpen />
                    <span className="wb-context-label">
                      {t("common.project")}
                    </span>
                  </ContextMenuSubTrigger>
                  <ContextMenuSubContent className="wb-work-item-menu wb-project-context-menu">
                    <ContextMenuRadioGroup
                      value={item.project || "__none__"}
                      onValueChange={(project) =>
                        void save(
                          {
                            ...item,
                            project: project === "__none__" ? "" : project,
                          },
                          undefined,
                          true,
                        )
                      }
                    >
                      <ContextMenuRadioItem
                        value="__none__"
                        disabled={busy || loading}
                      >
                        <span
                          className="wb-table-project"
                          data-project-tone="none"
                        >
                          <span className="workbench-project-dot" />
                          {t("workbench.project.noProject")}
                        </span>
                      </ContextMenuRadioItem>
                      {item.project &&
                        !projects.some(
                          (project) => project.name === item.project,
                        ) && (
                          <ContextMenuRadioItem
                            value={item.project}
                            disabled={busy || loading}
                          >
                            <span
                              className="wb-table-project"
                              data-project-tone="none"
                            >
                              <span className="workbench-project-dot" />
                              {item.project}
                            </span>
                          </ContextMenuRadioItem>
                        )}
                      {projects.map((project, index) => (
                        <ContextMenuRadioItem
                          key={project.id}
                          value={project.name}
                          disabled={busy || loading}
                        >
                          <span
                            className="wb-table-project"
                            data-project-tone={index % 6}
                          >
                            <span className="workbench-project-dot" />
                            {project.name}
                          </span>
                        </ContextMenuRadioItem>
                      ))}
                    </ContextMenuRadioGroup>
                  </ContextMenuSubContent>
                </ContextMenuSub>
                <ContextMenuSub>
                  <ContextMenuSubTrigger disabled={busy || loading}>
                    <Flag />
                    <span className="wb-context-label">
                      {t("workbench.item.workPriority")}
                    </span>
                  </ContextMenuSubTrigger>
                  <ContextMenuSubContent className="wb-work-item-menu">
                    <ContextMenuRadioGroup
                      value={item.priority}
                      onValueChange={(priority) =>
                        void save(
                          {
                            ...item,
                            priority: priority as WorkPriority,
                          },
                          undefined,
                          true,
                        )
                      }
                    >
                      {workPriorities.map((priority) => (
                        <ContextMenuRadioItem
                          key={priority}
                          value={priority}
                          disabled={busy || loading}
                        >
                          <PriorityLabel priority={priority} />
                        </ContextMenuRadioItem>
                      ))}
                    </ContextMenuRadioGroup>
                  </ContextMenuSubContent>
                </ContextMenuSub>
                <ContextMenuSub>
                  <ContextMenuSubTrigger disabled={busy || loading}>
                    <Grid2X2 />
                    <span className="wb-context-label">
                      {t("workbench.quadrant.fourQuadrants")}
                    </span>
                  </ContextMenuSubTrigger>
                  <ContextMenuSubContent className="wb-work-item-menu">
                    <ContextMenuRadioGroup
                      value={String(
                        workQuadrants.findIndex(
                          (quadrant) =>
                            quadrant.important === !!item.important &&
                            quadrant.urgent === !!item.urgent,
                        ),
                      )}
                      onValueChange={(quadrant) => {
                        const target = workQuadrants[Number(quadrant)];
                        if (!target) return;
                        void save(
                          {
                            ...item,
                            important: target.important,
                            urgent: target.urgent,
                          },
                          undefined,
                          true,
                        );
                      }}
                    >
                      {workQuadrants.map(
                        ({ important, urgent, label }, index) => (
                          <ContextMenuRadioItem
                            key={index}
                            value={String(index)}
                            disabled={busy || loading}
                          >
                            <span
                              className="wb-quadrant-option"
                              data-quadrant={index}
                            >
                              <span className="wb-quadrant-dot" />
                              {label()}
                            </span>
                          </ContextMenuRadioItem>
                        ),
                      )}
                    </ContextMenuRadioGroup>
                  </ContextMenuSubContent>
                </ContextMenuSub>
                {item.mailId && (
                  <>
                    <ContextMenuSeparator />
                    <ContextMenuItem
                      disabled={busy || loading}
                      onSelect={() => openMail(item.mailId)}
                    >
                      <Mail />
                      <span className="wb-context-label">
                        {t("workbench.item.openLinkedEmail")}
                      </span>
                    </ContextMenuItem>
                  </>
                )}
                <ContextMenuSeparator />
                <WorkItemDeleteMenuItem
                  disabled={busy || loading}
                  onDelete={() => void remove(item)}
                />
              </ContextMenuContent>
            </ContextMenu>
          );
        }}
      />
    );
  };
  const renderBoard = (entries: WorkItem[], group?: string) => {
    const statuses =
      group !== undefined
        ? workStatuses.filter((status) =>
            entries.some((item) => item.status === status),
          )
        : workStatuses;
    return (
      <div
        className="workbench-board"
        data-columns={Math.max(1, statuses.length)}
      >
        {statuses.map((status) => {
          const statusEntries = entries.filter(
            (item) => item.status === status,
          );
          return (
            <section
              key={status}
              className="wb-board-column"
              data-status={status}
              data-board-group={group}
              data-drop-target={
                (dropTarget?.dataset.status === status &&
                  dropTarget?.dataset.boardGroup === group) ||
                undefined
              }
            >
              <header className="wb-board-column-heading">
                <h3>
                  <StatusLabel status={status} />
                </h3>
                <Badge
                  variant="secondary"
                  className="wb-count"
                  data-empty={!statusEntries.length || undefined}
                >
                  {statusEntries.length}
                </Badge>
                <Button
                  variant="ghost"
                  size="icon-xs"
                  className="wb-board-add"
                  aria-label={t("workbench.item.addToGroup", {
                    value0: workStatus(status),
                  })}
                  disabled={busy || loading}
                  onClick={() => {
                    const example = entries[0];
                    setEditing({
                      ...newWorkItem(
                        group !== undefined && groupBy === "date"
                          ? example.date
                          : date,
                      ),
                      status,
                      project:
                        group !== undefined && groupBy === "project"
                          ? example.project
                          : activeProject?.name || "",
                      ...(group !== undefined &&
                        groupBy === "priority" && {
                          priority: example.priority,
                        }),
                    });
                  }}
                >
                  <Plus />
                </Button>
              </header>
              {!statusEntries.length &&
                (loading ? (
                  <div
                    className="flex flex-col gap-2 py-1"
                    role="status"
                    aria-label={t("common.loading")}
                  >
                    <Skeleton className="h-14 w-full rounded-lg" />
                    <Skeleton className="h-14 w-full rounded-lg" />
                  </div>
                ) : (
                  <p className="wb-board-empty">
                    {t("workbench.item.noWorkItemsStatus")}
                  </p>
                ))}
              {statusEntries.map((item) => (
                <WorkItemContextMenu
                  key={item.id}
                  item={item}
                  disabled={busy || loading}
                  onOpen={setEditing}
                  onDelete={remove}
                >
                  <Card
                    className="wb-board-item"
                    data-status={item.status}
                    key={item.id}
                    title={t("workbench.item.dragAnotherStatusColumn")}
                    {...workDragBindings(item)}
                  >
                    <CardContent>
                      {taskRow(item)}
                      <div className="wb-board-footer">
                        <div className="wb-board-meta">
                          <span>{item.date}</span>
                          {item.time && <span>{item.time}</span>}
                        </div>
                        <div className="wb-board-actions">
                          {item.mailId && (
                            <Tooltip>
                              <TooltipTrigger asChild>
                                <Button
                                  variant="ghost"
                                  size="icon-sm"
                                  aria-label={t(
                                    "workbench.item.openLinkedEmail",
                                  )}
                                  onClick={() => openMail(item.mailId)}
                                >
                                  <Mail />
                                </Button>
                              </TooltipTrigger>
                              <TooltipContent>
                                {t("workbench.item.openLinkedEmail")}
                              </TooltipContent>
                            </Tooltip>
                          )}
                          <StatusSelect
                            compact
                            value={item.status}
                            disabled={busy}
                            onChange={(status) =>
                              void save(
                                updateWorkStatus(item, status),
                                undefined,
                                true,
                              )
                            }
                          />
                        </div>
                      </div>
                    </CardContent>
                  </Card>
                </WorkItemContextMenu>
              ))}
            </section>
          );
        })}
      </div>
    );
  };
  const projectSelection = (
    <SelectField
      aria-label={t("workbench.project.filterWorkProjects")}
      value={projectFilter}
      onValueChange={setProjectFilter}
      disabled={loading}
    >
      <SelectOption value="">{t("workbench.project.projects")}</SelectOption>
      <SelectOption value="__none__">
        {t("workbench.project.noProject")}
      </SelectOption>
      {projects.map((project) => (
        <SelectOption key={project.id} value={project.id}>
          {project.name}
        </SelectOption>
      ))}
    </SelectField>
  );
  return (
    <TooltipProvider>
      <div className="workbench">
        {error && (
          <Alert variant="destructive">
            <AlertDescription>
              {error}
              <Button
                size="sm"
                variant="ghost"
                disabled={busy || loading}
                onClick={() => {
                  setLoading(true);
                  setReload((value) => value + 1);
                }}
              >
                {t("common.reload")}
              </Button>
            </AlertDescription>
          </Alert>
        )}
        <Tabs value={view} onValueChange={setView} className="wb-tabs">
          <div className="wb-navigation">
            <TabsList
              variant="line"
              aria-label={t("workbench.item.workbenchView")}
            >
              <TabsTrigger value="calendar">
                <CalendarDays />
                {t("workbench.calendar.calendar")}
              </TabsTrigger>
              <TabsTrigger value="quadrants">
                <Grid2X2 />
                {t("workbench.quadrant.fourQuadrants")}
              </TabsTrigger>
              <TabsTrigger value="items">
                <LayoutList />
                {t("workbench.item.title")}
              </TabsTrigger>
              <TabsTrigger value="report">
                <FileText />
                {t("workbench.report.title")}
              </TabsTrigger>
            </TabsList>
            <Button
              size="sm"
              disabled={loading || busy}
              onClick={() =>
                setEditing({
                  ...newWorkItem(date),
                  project: activeProject?.name || "",
                })
              }
            >
              <Plus />
              {t("workbench.item.addWorkRecord")}
            </Button>
          </div>
          {view !== "report" && (
            <div className="wb-toolbar" data-view={view}>
              <div className="wb-toolbar-left">
                {view === "calendar" ? (
                  <WorkbenchMonthNavigation
                    month={
                      calendarMode === "month" || calendarMode === "year"
                        ? month
                        : selected
                    }
                    mode={calendarMode}
                    onMonthChange={selectDate}
                    onToday={() => selectDate(new Date())}
                  />
                ) : (
                  <h2>
                    {view === "items"
                      ? t("workbench.item.title")
                      : t("workbench.quadrant.importanceUrgency")}
                  </h2>
                )}
                {view === "quadrants" && (
                  <>
                    <div className="wb-quadrant-date">
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        aria-label={t("workbench.calendar.previousDay")}
                        onClick={() => selectDate(addDays(selected, -1))}
                      >
                        <ChevronLeft />
                      </Button>
                      <DatePicker
                        date={date}
                        label={t("workbench.calendar.date")}
                        onChange={(value) => selectDate(parseISO(value))}
                      />
                      <Button
                        variant="ghost"
                        size="icon-sm"
                        aria-label={t("workbench.calendar.nextDay")}
                        onClick={() => selectDate(addDays(selected, 1))}
                      >
                        <ChevronRight />
                      </Button>
                      <Button
                        variant="outline"
                        size="sm"
                        onClick={() => selectDate(new Date())}
                      >
                        {t("common.date.today")}
                      </Button>
                    </div>
                    <span className="wb-toolbar-caption">
                      {t("workbench.project.workRecords", {
                        value0: activeDaily.length,
                      })}
                    </span>
                  </>
                )}
              </div>
              <div className="wb-toolbar-right">
                {view === "items" && (
                  <>
                    <InputGroup className="wb-items-search">
                      <InputGroupAddon>
                        <Search />
                      </InputGroupAddon>
                      <InputGroupInput
                        aria-label={t("workbench.item.searchWorkItems")}
                        placeholder={t("workbench.item.searchWorkItems")}
                        value={query}
                        onChange={(event) => setQuery(event.target.value)}
                      />
                    </InputGroup>
                    <SelectField
                      aria-label={t("workbench.item.filterWorkStatus")}
                      value={statusFilter}
                      onValueChange={setStatusFilter}
                    >
                      <SelectOption value="">
                        {t("workbench.item.workStatuses")}
                      </SelectOption>
                      {workStatuses.map((status) => (
                        <SelectOption key={status} value={status}>
                          {workStatus(status)}
                        </SelectOption>
                      ))}
                    </SelectField>
                    <SelectField
                      aria-label={t("workbench.item.groupWorkItems")}
                      value={groupBy}
                      onValueChange={setGroupBy}
                    >
                      <SelectOption value="none">
                        {t("workbench.item.noGrouping")}
                      </SelectOption>
                      <SelectOption value="status">
                        {t("workbench.item.workStatus")}
                      </SelectOption>
                      <SelectOption value="project">
                        {t("common.project")}
                      </SelectOption>
                      <SelectOption value="priority">
                        {t("workbench.item.workPriority")}
                      </SelectOption>
                      <SelectOption value="date">
                        {t("workbench.calendar.date")}
                      </SelectOption>
                    </SelectField>
                  </>
                )}
                {projectSelection}
                <Tooltip>
                  <TooltipTrigger asChild>
                    <Button
                      variant="ghost"
                      size="icon-sm"
                      aria-label={t("workbench.project.manageWorkProjects")}
                      disabled={loading || busy}
                      onClick={() => setProjectsOpen(true)}
                    >
                      <Settings2 />
                    </Button>
                  </TooltipTrigger>
                  <TooltipContent>
                    {t("workbench.project.manageWorkProjects")}
                  </TooltipContent>
                </Tooltip>
                {view === "calendar" && (
                  <ToggleGroup
                    type="single"
                    value={calendarMode}
                    aria-label={t("workbench.calendar.view")}
                    onValueChange={(value) => {
                      if (value) {
                        if (
                          (calendarMode === "month" ||
                            calendarMode === "year") &&
                          workDate(month).slice(0, 7) !== date.slice(0, 7)
                        )
                          setSelected(startOfMonth(month));
                        if (value === "month" || value === "year")
                          setMonth(selected);
                        setCalendarMode(value as CalendarMode);
                      }
                    }}
                  >
                    <ToggleGroupItem value="year">
                      {t("workbench.calendar.yearView")}
                    </ToggleGroupItem>
                    <ToggleGroupItem value="month">
                      {t("workbench.calendar.monthView")}
                    </ToggleGroupItem>
                    <ToggleGroupItem value="week">
                      {t("workbench.calendar.weekView")}
                    </ToggleGroupItem>
                    <ToggleGroupItem value="day">
                      {t("workbench.calendar.dayView")}
                    </ToggleGroupItem>
                  </ToggleGroup>
                )}
                {view === "items" && (
                  <ToggleGroup
                    type="single"
                    value={layout}
                    aria-label={t("workbench.item.workItemLayout")}
                    onValueChange={(value) => {
                      if (value) setLayout(value);
                    }}
                  >
                    <ToggleGroupItem
                      value="table"
                      aria-label={t("workbench.item.workTable")}
                    >
                      <LayoutList />
                    </ToggleGroupItem>
                    <ToggleGroupItem
                      value="board"
                      aria-label={t("workbench.item.statusBoard")}
                    >
                      <Columns3 />
                    </ToggleGroupItem>
                  </ToggleGroup>
                )}
              </div>
            </div>
          )}
          <TabsContent
            value="calendar"
            className="wb-content wb-calendar-content"
          >
            <div className="workbench-calendar-layout">
              <Card
                className={`workbench-calendar-card${
                  calendarMode === "month"
                    ? " workbench-calendar-card-current-month"
                    : ""
                }`}
              >
                <CardContent className="wb-calendar-main">
                  {calendarMode === "year" ? (
                    <ScrollArea className="wb-year-scroll">
                      <div className="wb-year-grid">
                        {Array.from({ length: 12 }, (_, index) => {
                          const first = new Date(month);
                          first.setFullYear(month.getFullYear(), index, 1);
                          return (
                            <Calendar
                              key={index}
                              className="wb-year-calendar"
                              classNames={{ today: "wb-year-today" }}
                              data-current-month={
                                (first.getFullYear() === today.getFullYear() &&
                                  index === today.getMonth()) ||
                                undefined
                              }
                              locale={calendarLocale()}
                              mode="single"
                              weekStartsOn={1}
                              fixedWeeks
                              showOutsideDays={false}
                              month={first}
                              selected={selected}
                              hideNavigation
                              modifiers={{
                                hasWork: (day) =>
                                  visible.some((item) =>
                                    isWorkItemOnDate(item, workDate(day)),
                                  ),
                              }}
                              modifiersClassNames={{
                                hasWork: "wb-year-has-work",
                              }}
                              onSelect={(day) => {
                                if (day) {
                                  setSelected(day);
                                  setMonth(day);
                                  setCalendarMode("month");
                                }
                              }}
                            />
                          );
                        })}
                      </div>
                    </ScrollArea>
                  ) : calendarMode === "month" ? (
                    <WorkbenchDayContent.Provider value={renderCalendarDay}>
                      <Calendar
                        className="workbench-calendar"
                        hideNavigation
                        showOutsideDays
                        locale={calendarLocale()}
                        weekStartsOn={1}
                        fixedWeeks
                        month={month}
                        onMonthChange={setMonth}
                        mode="single"
                        selected={selected}
                        onSelect={(day) => {
                          if (!day) return;
                          setSelected(day);
                          if (
                            day.getFullYear() !== month.getFullYear() ||
                            day.getMonth() !== month.getMonth()
                          ) {
                            setMonth(startOfMonth(day));
                          }
                        }}
                        components={workbenchCalendarComponents}
                      />
                    </WorkbenchDayContent.Provider>
                  ) : (
                    <WorkbenchTimeline
                      mode={calendarMode}
                      selected={selected}
                      items={visible}
                      disabled={loading || busy}
                      onSelect={setSelected}
                      onOpen={setEditing}
                      onDelete={remove}
                      projectTone={projectTone}
                      onAdd={(day, time) =>
                        setEditing({
                          ...newWorkItem(day),
                          time,
                          project: activeProject?.name || "",
                        })
                      }
                    />
                  )}
                </CardContent>
              </Card>
              <AgendaPane selected={selected} count={daily.length}>
                <CardHeader>
                  <p>
                    {selected.toLocaleDateString(dateLocale(), {
                      weekday: "long",
                    })}
                  </p>
                  <div className="flex items-center justify-between">
                    <CardTitle>
                      {selected.toLocaleDateString(dateLocale(), {
                        month: "long",
                        day: "numeric",
                      })}
                    </CardTitle>
                    <div className="flex items-center gap-1">
                      <Tooltip>
                        <TooltipTrigger asChild>
                          <Button
                            size="icon-sm"
                            variant="ghost"
                            aria-label={t("workbench.agenda.copy")}
                            disabled={loading || busy || !daily.length}
                            onClick={() => void copyDailyWorkItems()}
                          >
                            <Copy />
                          </Button>
                        </TooltipTrigger>
                        <TooltipContent>
                          {t("workbench.agenda.copy")}
                        </TooltipContent>
                      </Tooltip>
                      <Button
                        size="icon-sm"
                        variant="ghost"
                        aria-label={t("workbench.item.addWorkRecord")}
                        disabled={loading || busy}
                        onClick={() =>
                          setEditing({
                            ...newWorkItem(date),
                            project: activeProject?.name || "",
                          })
                        }
                      >
                        <Plus />
                      </Button>
                    </div>
                  </div>
                  <p>
                    {t("workbench.item.workItemsCompleted", {
                      value0: totals(daily).done,
                      value1: daily.length,
                    })}
                  </p>
                </CardHeader>
                <CardContent className="wb-agenda-body">
                  <form
                    className="wb-quick"
                    onSubmit={(event) => {
                      event.preventDefault();
                      void save(
                        {
                          ...newWorkItem(date),
                          title: quick,
                          project: activeProject?.name || "",
                        },
                        () => setQuick(""),
                      );
                    }}
                  >
                    <InputGroup>
                      <InputGroupAddon>
                        <Plus />
                      </InputGroupAddon>
                      <InputGroupInput
                        aria-label={t("workbench.item.quickAddWorkItem")}
                        placeholder={t("workbench.item.quickAddWorkItem")}
                        maxLength={200}
                        value={quick}
                        disabled={loading || busy}
                        onChange={(event) => setQuick(event.target.value)}
                      />
                    </InputGroup>
                  </form>
                  <ScrollArea className="wb-agenda-scroll">
                    <div className="wb-agenda-entries">
                      {renderAgendaItems()}
                      {!daily.length &&
                        (loading ? (
                          <div
                            className="flex flex-col gap-2 py-2"
                            role="status"
                            aria-label={t("common.loading")}
                          >
                            <Skeleton className="h-9 w-full rounded-md" />
                            <Skeleton className="h-9 w-full rounded-md" />
                            <Skeleton className="h-9 w-4/5 rounded-md" />
                          </div>
                        ) : (
                          <Empty className="wb-agenda-empty">
                            <EmptyHeader>
                              <EmptyMedia variant="icon">
                                <CalendarDays aria-hidden="true" />
                              </EmptyMedia>
                              <EmptyTitle>
                                {t("workbench.calendar.noWorkItemsDay")}
                              </EmptyTitle>
                              <EmptyDescription>
                                {t("workbench.item.addSubtaskHint")}
                              </EmptyDescription>
                            </EmptyHeader>
                          </Empty>
                        ))}
                    </div>
                  </ScrollArea>
                </CardContent>
              </AgendaPane>
            </div>
          </TabsContent>
          <TabsContent value="items" className="wb-content">
            <ScrollArea className="wb-view-scroll">
              {layout === "table" ? (
                <Card className="wb-items-card">
                  <CardContent>
                    {groupBy === "none" ? (
                      renderTable(visible)
                    ) : (
                      <div className="flex flex-col gap-4">
                        {Array.from(groups, ([label, entries]) => (
                          <Collapsible key={label} defaultOpen>
                            <CollapsibleTrigger asChild>
                              <Button
                                variant="ghost"
                                className="mb-2 justify-start"
                              >
                                <ChevronDown />
                                {label} · {entries.length}
                              </Button>
                            </CollapsibleTrigger>
                            <CollapsibleContent>
                              {renderTable(entries)}
                            </CollapsibleContent>
                          </Collapsible>
                        ))}
                      </div>
                    )}
                  </CardContent>
                </Card>
              ) : groupBy === "none" || !groups.size ? (
                renderBoard(visible)
              ) : (
                <div className="wb-board-groups">
                  {Array.from(groups, ([label, entries]) => (
                    <Collapsible
                      className="wb-board-group"
                      key={label}
                      defaultOpen
                    >
                      <CollapsibleTrigger asChild>
                        <Button
                          variant="ghost"
                          className="wb-board-group-trigger"
                        >
                          <ChevronDown />
                          <span>{label}</span>
                          <Badge variant="secondary">{entries.length}</Badge>
                        </Button>
                      </CollapsibleTrigger>
                      <CollapsibleContent>
                        {renderBoard(entries, label)}
                      </CollapsibleContent>
                    </Collapsible>
                  ))}
                </div>
              )}
            </ScrollArea>
          </TabsContent>
          <TabsContent value="quadrants" className="wb-content">
            <ScrollArea className="wb-view-scroll wb-quadrants-scroll">
              <div className="workbench-matrix">
                <div className="workbench-matrix-plane">
                  <span
                    className="wb-matrix-axis-line wb-matrix-axis-line-y"
                    aria-hidden="true"
                  />
                  <span
                    className="wb-matrix-axis-line wb-matrix-axis-line-x"
                    aria-hidden="true"
                  />
                  <span className="wb-matrix-axis-label wb-matrix-axis-label-y">
                    {t("workbench.quadrant.importanceAxis")}
                  </span>
                  <span className="wb-matrix-axis-label wb-matrix-axis-label-x">
                    {t("workbench.quadrant.urgencyAxis")}
                  </span>
                  <div className="workbench-matrix-grid">
                    {workQuadrants.map(
                      ({ important, urgent, label }, index) => {
                        const entries = activeDaily.filter(
                          (item) =>
                            !!item.important === important &&
                            !!item.urgent === urgent,
                        );
                        return (
                          <section
                            className="wb-matrix-quadrant"
                            data-quadrant={index}
                            data-drop-target={
                              dropTarget?.dataset.quadrant === String(index) ||
                              undefined
                            }
                            key={index}
                            aria-label={label()}
                          >
                            <header className="wb-matrix-quadrant-header">
                              <div className="wb-matrix-quadrant-title">
                                <span className="wb-quadrant-dot" />
                                <span className="wb-quadrant-code">
                                  Q{index + 1}
                                </span>
                                <span>{label()}</span>
                                <Badge
                                  variant="secondary"
                                  className="wb-count"
                                  data-empty={!entries.length || undefined}
                                >
                                  {entries.length}
                                </Badge>
                              </div>
                              <Button
                                variant="ghost"
                                size="icon-sm"
                                aria-label={t("workbench.item.addToGroup", {
                                  value0: label(),
                                })}
                                disabled={loading || busy}
                                onClick={() =>
                                  setEditing({
                                    ...newWorkItem(date),
                                    important,
                                    urgent,
                                    project: activeProject?.name || "",
                                  })
                                }
                              >
                                <Plus />
                              </Button>
                            </header>
                            <ScrollArea
                              fade="vertical"
                              className="wb-matrix-quadrant-scroll"
                            >
                              <div className="wb-matrix-quadrant-items">
                                {entries.map((item) => taskRow(item, true))}
                                {!entries.length &&
                                  (loading ? (
                                    <div
                                      className="flex flex-wrap gap-2 py-1"
                                      role="status"
                                      aria-label={t("common.loading")}
                                    >
                                      <Skeleton className="h-7 w-28 rounded-full" />
                                      <Skeleton className="h-7 w-24 rounded-full" />
                                    </div>
                                  ) : (
                                    <p className="wb-matrix-empty">
                                      {t("workbench.item.dragWorkAnywhereArea")}
                                    </p>
                                  ))}
                              </div>
                            </ScrollArea>
                          </section>
                        );
                      },
                    )}
                    <span className="wb-matrix-origin" aria-hidden="true" />
                  </div>
                </div>
              </div>
            </ScrollArea>
          </TabsContent>
          <TabsContent
            value="report"
            forceMount
            hidden={view !== "report"}
            className="wb-content wb-report-content"
          >
            <WorkReport
              items={visible}
              projects={projects}
              writeMail={writeMail}
              from={reportFrom}
              to={reportTo}
              setFrom={setReportFrom}
              setTo={setReportTo}
              projectSelection={projectSelection}
            />
          </TabsContent>
        </Tabs>
        {dragGhost && (
          <div
            className="wb-matrix-drag-ghost"
            style={{
              width: dragGhost.width,
              transform: `translate3d(${dragGhost.x}px, ${dragGhost.y}px, 0)`,
            }}
            aria-hidden="true"
          >
            <span />
            {dragGhost.title}
          </div>
        )}
        {editing && (
          <WorkEditor
            key={editing.id}
            item={editing}
            setItem={setEditing}
            projects={projects}
            manageProjects={() => setProjectsOpen(true)}
            error={error}
            busy={busy}
            close={() => setEditing(undefined)}
            save={() => void save(editing, () => setEditing(undefined))}
            remove={() => void remove(editing)}
            openMail={openMail}
          />
        )}
        <WorkbenchProjects
          open={projectsOpen}
          onOpenChange={setProjectsOpen}
          projects={projects}
          items={items}
          busy={busy}
          save={saveProject}
          remove={(project) => void removeProject(project)}
        />
        {confirmationDialog}
      </div>
    </TooltipProvider>
  );
}
