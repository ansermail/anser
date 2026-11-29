import { Fragment, useEffect, useState, type ReactNode } from "react";
import {
  createColumnHelper,
  createPaginatedRowModel,
  rowPaginationFeature,
  tableFeatures,
  useTable,
} from "@tanstack/react-table";
import { ChevronLeft, ChevronRight } from "lucide-react";
import { t } from "@/lib/i18n";
import { useScrollFade } from "@/lib/scroll-fade";
import { Button } from "./ui/button";
import { Skeleton } from "./ui/skeleton";
import {
  Table,
  TableBody,
  TableCell,
  TableHead,
  TableHeader,
  TableRow,
} from "./ui/table";

const headers = {
  complete: () => "",
  work: () => t("table.workItem"),
  project: () => t("common.project"),
  priority: () => t("workbench.item.workPriority"),
  workDate: () => t("workbench.calendar.date"),
  important: () => t("table.importance"),
  urgent: () => t("table.urgency"),
  linkedMail: () => t("table.linkedEmail"),
  task: () => t("common.subject"),
  recipient: () => t("outbox.recipient"),
  rule: () => t("rules.editor.ruleName"),
  account: () => t("account.email.address"),
  folder: () => t("table.folderName"),
  target: () => t("rules.folder.destinationFolder"),
  operation: () => t("table.taskOperation"),
  step: () => t("rules.run.currentStep"),
  status: () => t("table.taskStatus"),
  progress: () => t("table.taskProgress"),
  matched: () => t("table.matchedCount"),
  added: () => t("table.importedCount"),
  upgraded: () => t("table.completedOriginalsCount"),
  duplicate: () => t("table.duplicateCount"),
  failed: () => t("table.countFailed"),
  warnings: () => t("table.warningCount"),
  reason: () => t("outbox.details"),
  checked: () => t("table.reviewTime"),
  scheduled: () => t("outbox.scheduledTime"),
  time: () => t("common.time"),
  copy: () => t("outbox.serverCopy"),
  activity: () => t("table.activityRecord"),
  actions: () => t("table.taskActions"),
};

type TaskColumn = keyof typeof headers;
type TaskTableRow = { id: string } & Partial<Record<TaskColumn, ReactNode>>;

const features = tableFeatures({
  rowPaginationFeature,
  paginatedRowModel: createPaginatedRowModel(),
});
const column = createColumnHelper<typeof features, TaskTableRow>();
const columnIds = Object.keys(headers) as TaskColumn[];
const columnsById = Object.fromEntries(
  columnIds.map((id) => [
    id,
    column.display({
      id,
      header: headers[id],
      cell: ({ row }) => {
        const value = row.original[id];
        if (value == null || value === "" || typeof value === "boolean")
          return <span className="text-muted-foreground">—</span>;
        return typeof value === "string" ? (
          <TaskCellText text={value} />
        ) : (
          value
        );
      },
    }),
  ]),
);

// Keep cell text on one line. The hover text retains the full value, including
// related diagnostics that would otherwise turn the cell into a paragraph.
export function TaskCellText({
  text,
  detail,
  status,
}: {
  text: string;
  detail?: string;
  status?: boolean;
}) {
  if (!text) return null;
  return (
    <span
      className="block truncate"
      role={status ? "status" : undefined}
      title={detail || text}
    >
      {text}
    </span>
  );
}

const widths: Partial<Record<TaskColumn, number>> = {
  complete: 3,
  work: 20,
  project: 10,
  priority: 8,
  workDate: 13,
  important: 6,
  urgent: 6,
  linkedMail: 9,
  task: 13,
  recipient: 13,
  rule: 10,
  account: 11,
  scheduled: 10,
  time: 6,
  copy: 10,
  operation: 6,
  step: 9,
  status: 10,
  progress: 6,
  matched: 4.5,
  folder: 10,
  target: 10,
  reason: 11,
  checked: 11,
  added: 4,
  upgraded: 5.5,
  duplicate: 5.5,
  failed: 4,
  warnings: 5.5,
};
export function TaskDataTable({
  label,
  rows,
  empty,
  loadingLabel,
  fields,
  actionsWidth = 9,
  columnWidths,
  pageSize = 10,
  keepEmptyFields = false,
  scrollRows = true,
  showRecordCount = false,
  selectedRowId,
  renderRow,
}: {
  label: string;
  rows: TaskTableRow[];
  empty: ReactNode;
  loadingLabel?: string;
  fields: readonly TaskColumn[];
  actionsWidth?: number;
  columnWidths?: Partial<Record<TaskColumn, number>>;
  pageSize?: number;
  keepEmptyFields?: boolean;
  scrollRows?: boolean;
  showRecordCount?: boolean;
  selectedRowId?: string | null;
  renderRow?: (row: TaskTableRow, rowElement: ReactNode) => ReactNode;
}) {
  const viewportRef = useScrollFade("horizontal");
  const showSkeleton = !!loadingLabel && !rows.length;
  const visibleFields =
    keepEmptyFields || showSkeleton
      ? fields
      : rows.length
        ? fields.filter((field) =>
            rows.some((row) => {
              const value = row[field];
              return (
                value != null && value !== "" && typeof value !== "boolean"
              );
            }),
          )
        : fields.slice(0, 1);
  const columns = visibleFields.map((field) => columnsById[field]);
  const widthFor = (field: TaskColumn) =>
    columnWidths?.[field] ??
    (field === "actions" ? actionsWidth : widths[field]);
  const minWidth = visibleFields.reduce(
    (sum, field) => sum + (widthFor(field) ?? 8),
    0,
  );
  const pinActions =
    scrollRows &&
    visibleFields.length > 1 &&
    visibleFields.at(-1) === "actions" &&
    (widthFor("actions") ?? 0) <= 9;
  const [page, setPage] = useState(0);
  const pageCount = Math.max(1, Math.ceil(rows.length / pageSize));
  const pageIndex = Math.min(page, pageCount - 1);
  useEffect(() => {
    if (page !== pageIndex) setPage(pageIndex);
  }, [page, pageIndex]);
  const table = useTable({
    features,
    data: rows,
    columns,
    getRowId: (row) => row.id,
    autoResetPageIndex: false,
    state: { pagination: { pageIndex, pageSize } },
  });

  return (
    <div
      className="task-data-table flex min-w-0 flex-col gap-2"
      data-scroll-rows={scrollRows || undefined}
      data-pin-actions={pinActions || undefined}
    >
      {loadingLabel && (
        <p role="status" className="sr-only">
          {loadingLabel}
        </p>
      )}
      <div className="overflow-hidden rounded-md border">
        <Table
          aria-label={label}
          aria-busy={!!loadingLabel}
          scrollRows={scrollRows}
          viewportRef={scrollRows ? viewportRef : undefined}
          viewportProps={
            scrollRows && rows.length
              ? { tabIndex: 0, role: "region", "aria-label": label }
              : undefined
          }
          style={{ minWidth: `${minWidth}rem` }}
        >
          {(showSkeleton || rows.length > 0 || keepEmptyFields) && (
            <TableHeader className="bg-secondary/60">
              {table.getHeaderGroups().map((group) => (
                <TableRow key={group.id}>
                  {group.headers.map((header) => (
                    <TableHead
                      key={header.id}
                      scope="col"
                      data-column={header.column.id}
                      className="h-8 truncate px-2.5"
                      title={headers[header.column.id as TaskColumn]()}
                      style={{
                        width:
                          widthFor(header.column.id as TaskColumn) &&
                          `${widthFor(header.column.id as TaskColumn)}rem`,
                      }}
                    >
                      <table.FlexRender header={header} />
                    </TableHead>
                  ))}
                </TableRow>
              ))}
            </TableHeader>
          )}
          <TableBody aria-hidden={showSkeleton || undefined}>
            {showSkeleton ? (
              [0, 1, 2].map((index) => (
                <TableRow key={index}>
                  {visibleFields.map((field) => (
                    <TableCell
                      key={field}
                      data-column={field}
                      className="h-9 px-2.5 py-1.5 align-middle"
                    >
                      <Skeleton className="h-3 w-3/4" />
                    </TableCell>
                  ))}
                </TableRow>
              ))
            ) : rows.length ? (
              table.getRowModel().rows.map((row) => {
                const rowElement = (
                  <TableRow
                    data-row-id={row.id}
                    data-state={
                      selectedRowId === row.id ? "selected" : undefined
                    }
                  >
                    {row.getAllCells().map((cell) => (
                      <TableCell
                        key={cell.id}
                        data-column={cell.column.id}
                        className="h-9 px-2.5 py-1.5 align-middle"
                      >
                        <table.FlexRender cell={cell} />
                      </TableCell>
                    ))}
                  </TableRow>
                );
                return (
                  <Fragment key={row.id}>
                    {renderRow?.(row.original, rowElement) ?? rowElement}
                  </Fragment>
                );
              })
            ) : (
              <TableRow>
                <TableCell
                  colSpan={columns.length}
                  className="px-2.5 py-2 whitespace-normal text-muted-foreground"
                >
                  {empty}
                </TableCell>
              </TableRow>
            )}
          </TableBody>
        </Table>
      </div>
      {(showRecordCount || pageCount > 1) && (
        <div className="task-data-table-footer">
          <span>{t("table.records", { value0: rows.length })}</span>
          <div className="task-data-table-pagination">
            {pageCount > 1 && (
              <>
                <span className="tabular-nums">
                  {t("table.page", {
                    page: pageIndex + 1,
                    total: pageCount,
                  })}
                </span>
                <Button
                  variant="outline"
                  size="icon-sm"
                  aria-label={t("common.previousPage")}
                  disabled={!table.getCanPreviousPage()}
                  onClick={() => setPage(pageIndex - 1)}
                >
                  <ChevronLeft />
                </Button>
                <Button
                  variant="outline"
                  size="icon-sm"
                  aria-label={t("common.nextPage")}
                  disabled={!table.getCanNextPage()}
                  onClick={() => setPage(pageIndex + 1)}
                >
                  <ChevronRight />
                </Button>
              </>
            )}
            {showRecordCount && (
              <span>{t("table.perPage", { value0: pageSize })}</span>
            )}
          </div>
        </div>
      )}
    </div>
  );
}
