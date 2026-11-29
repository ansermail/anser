import { formatMailListTime, formatMailTime, t } from "@/lib/i18n";
import { useEffect, useState } from "react";
import { call } from "@/lib/api";
import { coalesceRefresh } from "@/lib/refresh-queue";
import { TaskCellText, TaskDataTable } from "./task-data-table";
import { Button } from "./ui/button";
import { Badge } from "./ui/badge";
import { Alert, AlertDescription } from "./ui/alert";
import { Skeleton } from "./ui/skeleton";
import { Card, CardContent } from "./ui/card";
import { Collapsible, CollapsibleContent } from "./ui/collapsible";
import { TaskPanelHeader } from "./task-panel-header";

export type RuleExecution = {
  id: string;
  ruleName: string;
  accountEmail: string;
  subject: string;
  action: string;
  source: string;
  target: string;
  status: string;
  error: string;
  operationId: string | null;
  updatedAt: string;
};
const states: Record<string, string> = {
  get queued() {
    return t("common.pending");
  },
  get preparing() {
    return t("rules.execution.preparing");
  },
  get submitted() {
    return t("rules.execution.awaitingReceipt");
  },
  get confirmed() {
    return t("rules.execution.needsVerification");
  },
  get verifying() {
    return t("rules.execution.verifying");
  },
  get completed() {
    return t("common.completed");
  },
  get uncertain() {
    return t("common.resultUnconfirmed");
  },
  get blocked() {
    return t("common.needsAttention");
  },
  get cancelled() {
    return t("common.canceled");
  },
  get cleanup_pending() {
    return t("rules.execution.sourceRemovalPending");
  },
  get cleanup_running() {
    return t("rules.execution.checkingSource");
  },
  get cleanup_submitted() {
    return t("rules.execution.sourceRemovalAwaitingConfirmation");
  },
  get cleanup_uncertain() {
    return t("rules.execution.sourceRemovalUnconfirmed");
  },
  get cleanup_blocked() {
    return t("rules.execution.sourceRemovalNeedsAttention");
  },
};
export function RuleExecutions({
  onShowTasks,
  defaultCollapsed,
}: {
  onShowTasks: () => void;
  defaultCollapsed?: boolean;
}) {
  const [items, setItems] = useState<RuleExecution[] | null>(null);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [reload, setReload] = useState<() => Promise<void>>(
    () => async () => {},
  );
  useEffect(() => {
    let live = true;
    const update = coalesceRefresh(async () => {
      try {
        const data = await call<RuleExecution[]>("rule_executions");
        if (live) {
          setItems(data);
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
  }, []);
  async function retry(id: string) {
    if (busy) return;
    setBusy(true);
    try {
      await call("retry_rule_execution", { id });
      await reload();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  return (
    <Collapsible defaultOpen={!defaultCollapsed} asChild>
      <Card className="mt-6">
        <TaskPanelHeader
          title={t("rules.execution.serverRuleHistory")}
          description={t("rules.execution.latestMatchesUnconfirmedActions")}
          onRefresh={reload}
        />
        <CollapsibleContent asChild>
          <CardContent className="flex flex-col gap-4">
            {error && (
              <Alert variant="destructive">
                <AlertDescription>{error}</AlertDescription>
              </Alert>
            )}
            {!items && !error && (
              <Skeleton
                className="h-16"
                aria-label={t("rules.execution.loadingRuleHistory")}
              />
            )}
            {items && (
              <TaskDataTable
                actionsWidth={12}
                label={t("rules.execution.serverRuleMatches")}
                empty={t("rules.execution.noServerRuleMatches")}
                fields={[
                  "rule",
                  "task",
                  "account",
                  "operation",
                  "folder",
                  "target",
                  "status",
                  "time",
                  "reason",
                  "actions",
                ]}
                rows={items.map((item) => {
                  const retryable =
                    !item.operationId && item.status === "blocked";
                  const viewTasks =
                    !!item.operationId &&
                    !["completed", "cancelled"].includes(item.status);
                  return {
                    id: item.id,
                    rule: item.ruleName && (
                      <TaskCellText text={item.ruleName} />
                    ),
                    task: (
                      <TaskCellText
                        text={item.subject || t("outbox.noSubject")}
                      />
                    ),
                    account: item.accountEmail && (
                      <TaskCellText text={item.accountEmail} />
                    ),
                    operation: (
                      <TaskCellText
                        text={
                          item.action === "serverMove"
                            ? t("common.move")
                            : t("common.copy")
                        }
                      />
                    ),
                    folder: item.source && <TaskCellText text={item.source} />,
                    target: item.target && <TaskCellText text={item.target} />,
                    status: (
                      <Badge
                        variant={
                          item.status === "blocked" ? "destructive" : "outline"
                        }
                      >
                        {states[item.status] || item.status}
                      </Badge>
                    ),
                    time: item.updatedAt ? (
                      <TaskCellText
                        text={formatMailListTime(item.updatedAt)}
                        detail={formatMailTime(item.updatedAt)}
                      />
                    ) : undefined,
                    reason: item.error && <TaskCellText text={item.error} />,
                    actions:
                      retryable || viewTasks ? (
                        <div className="flex items-center justify-end gap-1">
                          {retryable && (
                            <Button
                              variant="outline"
                              size="xs"
                              disabled={busy}
                              onClick={() => void retry(item.id)}
                            >
                              {t("rules.execution.recheckQueue")}
                            </Button>
                          )}
                          {viewTasks && (
                            <Button
                              variant="outline"
                              size="xs"
                              onClick={onShowTasks}
                            >
                              {t("rules.execution.viewServerTasks")}
                            </Button>
                          )}
                        </div>
                      ) : undefined,
                  };
                })}
              />
            )}
          </CardContent>
        </CollapsibleContent>
      </Card>
    </Collapsible>
  );
}
