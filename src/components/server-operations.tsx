import { useSettingsTabActive } from "./settings-layout";
import { TaskCellText, TaskDataTable } from "./task-data-table";
import { t } from "@/lib/i18n";
import { TaskPanelHeader, TaskPanelCollapsible } from "./task-panel-header";
import { CollapsibleContent } from "./ui/collapsible";
import { useEffect, useState } from "react";
import { listen } from "@tauri-apps/api/event";
import { AlertCircle } from "lucide-react";
import { call, native, isDemo } from "@/lib/api";
import { coalesceRefresh } from "@/lib/refresh-queue";
import { Button, ButtonLabel } from "./ui/button";
import { Badge } from "./ui/badge";
import { Card, CardContent } from "./ui/card";
import { Alert, AlertTitle, AlertDescription } from "./ui/alert";

export type ServerOperation = {
  id: string;
  accountEmail: string;
  subject: string;
  folder: string;
  action: "read" | "star";
  value: boolean;
  status:
    "queued" | "running" | "completed" | "blocked" | "paused" | "isolated";
  attempts: number;
  revision: number;
  error: string;
};
export type OperationSnapshot = {
  pending: number;
  blocked: number;
  completed: number;
  isolated?: number;
  retired?: string[];
  items: ServerOperation[];
};
const states = {
  get queued() {
    return t("server.operation.syncPending");
  },
  get running() {
    return t("server.operation.syncing");
  },
  get completed() {
    return t("server.operation.synced");
  },
  get blocked() {
    return t("common.needsAttention");
  },
  get paused() {
    return t("account.paused");
  },
  get isolated() {
    return t("server.health.sourceQuarantined");
  },
};
export function ServerOperations({
  defaultCollapsed = false,
}: { defaultCollapsed?: boolean } = {}) {
  const tabActive = useSettingsTabActive();
  const [data, setData] = useState<OperationSnapshot | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState<string | null>(null);
  // The effect owns requests and event subscriptions, including pending listen().
  const [reload, setReload] = useState<() => Promise<void>>(
    () => async () => {},
  );
  useEffect(() => {
    if (!tabActive) return;
    let live = true;
    const update = coalesceRefresh(async () => {
      if (!live) return;
      try {
        const result = await call<OperationSnapshot>("server_operations");
        if (live) {
          setData(result);
          setError("");
        }
      } catch (e) {
        if (live) setError(String(e));
      }
    });
    setReload(() => update);
    void update();
    const timer = setInterval(() => void update(), 5000);
    let unlisten: (() => void) | undefined;
    if (native && !isDemo()) {
      void listen("server-operations-updated", () => void update())
        .then((off) => {
          if (live) unlisten = off;
          else off();
        })
        .catch((e) => {
          if (live) setError(String(e));
        });
    }
    return () => {
      live = false;
      clearInterval(timer);
      unlisten?.();
    };
  }, [tabActive]);
  async function updateTask(item: ServerOperation, dismiss: boolean) {
    if (busy) return;
    setBusy(item.id);
    try {
      if (dismiss) {
        const changed = await call<boolean>(
          "dismiss_retired_server_operation",
          {
            id: item.id,
            revision: item.revision,
          },
        );
        await reload();
        if (!changed) setError(t("server.operation.syncTaskChangedReview"));
        return;
      }
      await call("retry_server_operation", { id: item.id });
      await reload();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(null);
    }
  }
  return (
    <TaskPanelCollapsible
      defaultOpen={!defaultCollapsed}
      remember={defaultCollapsed ? "server-flags" : undefined}
    >
      <Card>
        <TaskPanelHeader
          title={t("server.operation.serverFlagSynchronization")}
          description={<>{t("server.operation.readStarFlagsSync")}</>}
          onRefresh={() => reload()}
        />
        <CollapsibleContent asChild>
          <CardContent className="flex flex-col gap-4">
            {error && (
              <Alert variant="destructive">
                <AlertCircle />
                <AlertTitle>
                  {t("server.operation.updateSyncTaskFailed")}
                </AlertTitle>
                <AlertDescription>{error}</AlertDescription>
              </Alert>
            )}
            {data && (
              <div className="flex flex-wrap gap-2 tabular-nums">
                <Badge variant="secondary">
                  {t("server.operation.pending")}
                  {data.pending}
                </Badge>
                <Badge variant={data.blocked ? "destructive" : "secondary"}>
                  {t("server.operation.needsAttention")}
                  {data.blocked}
                </Badge>
                <Badge variant="outline">
                  {t("server.operation.syncedPrefix")}
                  {data.completed}
                </Badge>
                {!!data.isolated && (
                  <Badge variant="secondary">
                    {t("server.operation.sourceQuarantined")}
                    {data.isolated}
                  </Badge>
                )}
              </div>
            )}
            {(data || !error) && (
              <TaskDataTable
                loadingLabel={
                  !data ? t("server.operation.loadingSyncTasks") : undefined
                }
                actionsWidth={9}
                columnWidths={{
                  task: 10,
                  account: 9,
                  folder: 7,
                  operation: 5.5,
                  status: 8,
                  reason: 8,
                }}
                label={t("server.operation.serverSyncTasks")}
                empty={t("server.operation.noSyncTasks")}
                fields={[
                  "task",
                  "account",
                  "folder",
                  "operation",
                  "status",
                  "reason",
                  "actions",
                ]}
                rows={(data?.items ?? []).map((item) => {
                  const retired = data?.retired?.includes(item.id);
                  return {
                    id: item.id,
                    task: (
                      <TaskCellText
                        text={item.subject || t("outbox.noSubject")}
                      />
                    ),
                    account: item.accountEmail && (
                      <TaskCellText text={item.accountEmail} />
                    ),
                    folder: item.folder && <TaskCellText text={item.folder} />,
                    operation: (
                      <TaskCellText
                        text={
                          item.action === "read"
                            ? item.value
                              ? t("reader.markRead")
                              : t("reader.action.markUnread")
                            : item.value
                              ? t("rules.editor.addStar")
                              : t("reader.unstar")
                        }
                      />
                    ),
                    reason: retired ? (
                      <TaskCellText
                        text={t("server.operation.accountRemovedLocalArchives")}
                        detail={item.error}
                      />
                    ) : (
                      item.error && <TaskCellText text={item.error} />
                    ),
                    status: (
                      <Badge
                        variant={
                          item.status === "blocked" ? "destructive" : "outline"
                        }
                      >
                        {retired
                          ? t("common.removedAccount")
                          : item.status === "queued" && item.error
                            ? t("server.operation.waitingRetry")
                            : states[item.status]}
                      </Badge>
                    ),
                    actions:
                      item.status === "blocked" ||
                      (item.status === "queued" && item.error) ? (
                        <div className="flex flex-wrap items-center justify-end gap-1">
                          <Button
                            variant="outline"
                            size="xs"
                            disabled={busy !== null}
                            aria-busy={busy === item.id}
                            onClick={() => void updateTask(item, !!retired)}
                          >
                            <ButtonLabel
                              reserve={[
                                t("server.operation.dismiss"),
                                t("server.sync.retrying"),
                                t("common.retry"),
                              ]}
                            >
                              {retired
                                ? t("server.operation.dismiss")
                                : busy === item.id
                                  ? t("server.sync.retrying")
                                  : t("common.retry")}
                            </ButtonLabel>
                          </Button>
                        </div>
                      ) : undefined,
                  };
                })}
              />
            )}
            {(data?.items.length ?? 0) >= 50 && (
              <p className="text-xs text-muted-foreground">
                {t("server.operation.entriesPendingTasksFirst")}
              </p>
            )}
          </CardContent>
        </CollapsibleContent>
      </Card>
    </TaskPanelCollapsible>
  );
}
