import { useSettingsTabActive } from "./settings-layout";
import { TaskCellText, TaskDataTable } from "./task-data-table";
import { t } from "@/lib/i18n";
import { TaskPanelHeader, TaskPanelCollapsible } from "./task-panel-header";
import { useEffect, useState } from "react";
import { call } from "@/lib/api";
import { coalesceRefresh } from "@/lib/refresh-queue";
import { Button } from "./ui/button";
import { CollapsibleContent } from "./ui/collapsible";
import { Badge } from "./ui/badge";
import { Alert, AlertDescription } from "./ui/alert";
import { Card, CardContent, CardFooter } from "./ui/card";
export type ArchiveJob = {
  id: string;
  mailId: string;
  accountEmail: string;
  subject: string;
  folder: string;
  status: string;
  error: string;
  updatedAt: string;
};
const states: Record<string, string> = {
  get queued() {
    return t("archive.jobs.waitingSave");
  },
  get running() {
    return t("archive.jobs.downloadingVerifying");
  },
  get paused() {
    return t("rules.run.paused");
  },
  get blocked() {
    return t("archive.jobs.saveFailed");
  },
  get completed() {
    return t("archive.jobs.fullySaved");
  },
  get cancelled() {
    return t("common.canceled");
  },
};
const unfinished = ["queued", "running", "paused", "blocked"];

export function ArchiveJobsPanel({
  defaultCollapsed = false,
}: { defaultCollapsed?: boolean } = {}) {
  const tabActive = useSettingsTabActive();
  const [items, setItems] = useState<ArchiveJob[] | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [reload, setReload] = useState<() => Promise<void>>(
    () => async () => {},
  );
  useEffect(() => {
    if (!tabActive) return;
    let live = true;
    const update = coalesceRefresh(async () => {
      if (!live) return;
      try {
        const next = await call<ArchiveJob[]>("archive_jobs");
        if (live) {
          setItems(next);
          setError("");
        }
      } catch (e) {
        if (live) setError(String(e));
      }
    });
    setReload(() => update);
    void update();
    const timer = setInterval(() => void update(), 5000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, [tabActive]);
  async function action(id: string, action: string) {
    if (busy) return;
    setBusy(true);
    try {
      await call("archive_job_action", { id, action });
      await reload();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <TaskPanelCollapsible
      defaultOpen={!defaultCollapsed}
      remember={defaultCollapsed ? "archive" : undefined}
    >
      <Card>
        <TaskPanelHeader
          title={t("archive.jobs.fullMessageSavingTasks")}
          description={t("archive.jobs.lastManualSavesContinue")}
          onRefresh={() => reload()}
        />
        <CollapsibleContent className="flex flex-col gap-6">
          <CardContent className="flex flex-col gap-4">
            {error && (
              <Alert variant="destructive">
                <AlertDescription>{error}</AlertDescription>
              </Alert>
            )}
            {(items || !error) && (
              <TaskDataTable
                loadingLabel={
                  !items ? t("archive.jobs.loadingSavingTasks") : undefined
                }
                actionsWidth={16}
                label={t("archive.jobs.fullMessageSavingHistory")}
                empty={t("archive.jobs.noManualSavingTasks")}
                fields={[
                  "task",
                  "account",
                  "folder",
                  "status",
                  "reason",
                  "actions",
                ]}
                rows={(items ?? []).map((job) => ({
                  id: job.id,
                  task: (
                    <TaskCellText text={job.subject || t("outbox.noSubject")} />
                  ),
                  account: job.accountEmail && (
                    <TaskCellText text={job.accountEmail} />
                  ),
                  folder: (
                    <TaskCellText
                      text={job.folder || t("archive.jobs.sourceNeedsReview")}
                    />
                  ),
                  reason: job.error && <TaskCellText text={job.error} />,
                  status: (
                    <Badge
                      variant={
                        job.status === "blocked" ? "destructive" : "outline"
                      }
                    >
                      {states[job.status] || job.status}
                    </Badge>
                  ),
                  actions: unfinished.includes(job.status) ? (
                    <div className="flex items-center justify-end gap-1">
                      {["queued", "running"].includes(job.status) && (
                        <Button
                          variant="outline"
                          size="xs"
                          disabled={busy}
                          onClick={() => void action(job.id, "pause")}
                        >
                          {t("rules.run.pause")}
                        </Button>
                      )}
                      {job.status === "paused" && (
                        <Button
                          variant="outline"
                          size="xs"
                          disabled={busy}
                          onClick={() => void action(job.id, "resume")}
                        >
                          {t("archive.jobs.resumeSaving")}
                        </Button>
                      )}
                      {job.status === "blocked" && (
                        <Button
                          variant="outline"
                          size="xs"
                          disabled={busy}
                          onClick={() => void action(job.id, "retry")}
                        >
                          {t("archive.jobs.recheckSave")}
                        </Button>
                      )}
                      <Button
                        variant="ghost"
                        size="xs"
                        disabled={busy}
                        onClick={() => void action(job.id, "cancel")}
                      >
                        {t("server.copy.cancelTask")}
                      </Button>
                    </div>
                  ) : undefined,
                }))}
              />
            )}
          </CardContent>
          {items?.some((job) => unfinished.includes(job.status)) && (
            <CardFooter className="flex flex-wrap gap-2">
              <Button
                variant="outline"
                size="sm"
                disabled={busy}
                onClick={() => void action("", "pause")}
              >
                {t("archive.jobs.pausePendingSaves")}
              </Button>
              <Button
                variant="outline"
                size="sm"
                disabled={busy}
                onClick={() => void action("", "resume")}
              >
                {t("archive.jobs.resumePausedSaves")}
              </Button>
              <Button
                variant="ghost"
                size="sm"
                disabled={busy}
                onClick={() => void action("", "cancel")}
              >
                {t("archive.jobs.cancelUnfinished")}
              </Button>
            </CardFooter>
          )}
        </CollapsibleContent>
      </Card>
    </TaskPanelCollapsible>
  );
}
