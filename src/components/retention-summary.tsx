import { dateLocale, t } from "@/lib/i18n";
import type { ReactNode } from "react";
import { FolderOpen, RefreshCw } from "lucide-react";
import { toast } from "sonner";
import { call } from "@/lib/api";
import { formatSize } from "@/lib/providers";
import type { RetentionSummary } from "@/lib/types";
import {
  Card,
  CardHeader,
  CardTitle,
  CardDescription,
  CardContent,
  CardFooter,
} from "./ui/card";
import { Alert, AlertDescription } from "./ui/alert";
import { Button } from "./ui/button";
import { ArchivePath } from "./archive-path";

export function RetentionSummaryView({
  summary,
  onRefresh,
  busy,
  budgetContent,
  budgetActions,
}: {
  summary: RetentionSummary;
  onRefresh: () => void;
  busy: boolean;
  budgetContent?: ReactNode;
  budgetActions?: ReactNode;
}) {
  const last = summary.lastSync ? new Date(summary.lastSync) : null;
  return (
    <Card>
      <CardHeader>
        <CardTitle>{t("archive.retention.localSavingStatus")}</CardTitle>
        <CardDescription>
          {t("archive.retention.countsCachedMessagesUndiscovered")}
        </CardDescription>
      </CardHeader>
      <CardContent className="flex flex-col gap-3">
        <dl className="grid grid-cols-3 gap-3 text-sm">
          <div>
            <dt className="text-muted-foreground">
              {t("archive.retention.cached")}
            </dt>
            <dd>
              {summary.known}
              {t("archive.retention.messagesStorage")}
            </dd>
          </div>
          <div>
            <dt className="text-muted-foreground">
              {t("archive.retention.saveCompleteMessages")}
            </dt>
            <dd>
              {summary.saved}
              {t("archive.retention.messagesStorage")}
            </dd>
          </div>
          <div>
            <dt className="text-muted-foreground">
              {t("archive.retention.pendingWithinScope")}
            </dt>
            <dd>
              {summary.pending}
              {t("archive.retention.messagesStorage")}
            </dd>
          </div>
        </dl>
        <p className="text-sm text-muted-foreground">
          {t("archive.retention.savedOriginalMessageSize")}
          {formatSize(summary.savedBytes)}
          {t("archive.retention.pendingCountsCurrentSaved")}
        </p>
        <p className="text-sm text-muted-foreground">
          {t("archive.retention.lastSuccessful")}
          {last && !Number.isNaN(last.getTime())
            ? last.toLocaleString(dateLocale())
            : t("archive.retention.noSuccessfulChecksYet")}
        </p>
        <p className="flex min-w-0 flex-wrap items-baseline gap-x-1.5 text-sm">
          <span>{t("archive.retention.saveLocation")}</span>
          <ArchivePath
            path={summary.dataDir}
            defaultPath={summary.defaultDataDir}
          />
        </p>
        {budgetContent}
        {summary.receiveError && (
          <Alert variant="destructive">
            <AlertDescription>
              {t("archive.retention.lastMailError")}
              {summary.receiveError}
            </AlertDescription>
          </Alert>
        )}
        {summary.failedJobs > 0 && (
          <Alert variant="destructive">
            <AlertDescription>
              {t("archive.retention.thereAre")}
              {summary.failedJobs}{" "}
              {t("archive.retention.fullMessageSavingTasks")}
            </AlertDescription>
          </Alert>
        )}
        {summary.warning && (
          <Alert variant="destructive">
            <AlertDescription>{summary.warning}</AlertDescription>
          </Alert>
        )}
      </CardContent>
      <CardFooter className="flex flex-wrap gap-2">
        {budgetActions}
        <Button
          variant="outline"
          size="sm"
          onClick={() =>
            void call("open_data_folder").catch((e) => toast.error(String(e)))
          }
        >
          <FolderOpen data-icon="inline-start" />
          {t("archive.retention.openSaveLocation")}
        </Button>
        <Button variant="ghost" size="sm" disabled={busy} onClick={onRefresh}>
          <RefreshCw data-icon="inline-start" />
          {t("archive.retention.refreshSavingStatus")}
        </Button>
      </CardFooter>
    </Card>
  );
}
