import { dateLocale, t } from "@/lib/i18n";
import type { RetentionBudget } from "@/lib/types";
import { formatSize } from "@/lib/providers";
import { Alert, AlertDescription } from "./ui/alert";
import { Separator } from "./ui/separator";
import { ArchivePath } from "./archive-path";

function budgetSize(bytes: number) {
  return bytes >= 1024 ** 3
    ? `${(bytes / 1024 ** 3).toFixed(1)} GB`
    : formatSize(bytes);
}
export function RetentionBudgetView({
  budget,
  currentPath,
  defaultPath,
}: {
  budget: RetentionBudget;
  currentPath: string;
  defaultPath?: string;
}) {
  const total = budget.folders.reduce((n, f) => n + (f.total ?? 0), 0);
  const uncached = budget.folders.reduce((n, f) => n + (f.uncached ?? 0), 0);
  const pending = budget.folders.reduce((n, f) => n + (f.pending ?? 0), 0);
  return (
    <section
      className="flex flex-col gap-3"
      aria-label={t("archive.budget.serverCountSpaceEstimate")}
    >
      <Separator />
      <p className="text-sm font-medium">
        {t("archive.budget.serverReviewSelectedRetention")}
      </p>
      <dl className="grid grid-cols-2 gap-3 text-sm tabular-nums">
        <div>
          <dt className="text-muted-foreground">
            {t("archive.budget.serverMessageLocations")}
          </dt>
          <dd>
            {budget.complete
              ? t("archive.budget.items", { value0: total })
              : t("archive.budget.incomplete")}
          </dd>
        </div>
        <div>
          <dt className="text-muted-foreground">
            {t("archive.budget.locationsNotCached")}
          </dt>
          <dd>
            {budget.complete
              ? t("archive.budget.items", { value0: uncached })
              : t("common.unknown")}
          </dd>
        </div>
        <div>
          <dt className="text-muted-foreground">
            {t("archive.budget.estimatedRemainingSave")}
          </dt>
          <dd>
            {budget.complete
              ? t("archive.budget.items", { value0: pending })
              : t("common.unknown")}
          </dd>
        </div>
        <div>
          <dt className="text-muted-foreground">
            {t("archive.budget.availableSpaceArchiveDisk")}
          </dt>
          <dd>
            {budget.availableBytes === null
              ? t("common.readFailed")
              : budgetSize(budget.availableBytes)}
          </dd>
        </div>
      </dl>
      <p className="text-sm text-muted-foreground tabular-nums">
        {t("archive.budget.estimatedSpaceNeeded")}
        {budget.requiredBytes === null
          ? t("archive.budget.estimateCompletelyUnable")
          : budgetSize(budget.requiredBytes)}
        {t("archive.budget.estimatesOriginalSizesLocal")}
      </p>
      {budget.dataDir !== currentPath && (
        <p className="min-w-0 text-sm text-muted-foreground">
          <span>{t("archive.budget.estimatedDiskLocation")}</span>
          <ArchivePath path={budget.dataDir} defaultPath={defaultPath} />
          <span>{t("archive.budget.saveLocationChangedRefresh")}</span>
        </p>
      )}
      <p className="text-sm text-muted-foreground tabular-nums">
        {t("archive.budget.checked")}
        {new Date(budget.checkedAt).toLocaleString(dateLocale())}
        {t("archive.budget.countsSizesNoMessages")}
      </p>
      {budget.folders.map((f) => (
        <p key={f.folder} className="text-sm break-words tabular-nums">
          {t("common.value", {
            value0: f.displayName,
            value1: f.error
              ? t("archive.budget.incompleteWithReason", { value0: f.error })
              : t("archive.budget.itemsEstimatedRemaining", {
                  value0: f.total,
                  value1: f.pending,
                  value2: budgetSize(f.pendingBytes ?? 0),
                }),
          })}
          {f.conservative && t("archive.budget.noStableServerIds")}
        </p>
      ))}
      {(budget.diskError || budget.lowSpace || !budget.complete) && (
        <Alert variant="destructive">
          <AlertDescription>
            {budget.diskError ||
              (budget.lowSpace
                ? t("archive.budget.archiveDiskUnableCover")
                : t("archive.budget.foldersFailedCheckedRemaining"))}
          </AlertDescription>
        </Alert>
      )}
    </section>
  );
}
