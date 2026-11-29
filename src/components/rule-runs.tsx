import { formatMailListTime, formatMailTime, t } from "@/lib/i18n";
import { useEffect, useRef, useState } from "react";
import { call } from "@/lib/api";
import { coalesceRefresh } from "@/lib/refresh-queue";
import { Collapsible, CollapsibleContent } from "./ui/collapsible";
import { Button } from "./ui/button";
import { Badge } from "./ui/badge";
import { Alert, AlertDescription } from "./ui/alert";
import { Skeleton } from "./ui/skeleton";
import { TaskCellText, TaskDataTable } from "./task-data-table";
import { TaskPanelHeader } from "./task-panel-header";
import { Card, CardContent } from "./ui/card";
export type RuleRun = {
  id: string;
  accountEmail: string;
  subject: string;
  step: string;
  cursor: number;
  total: number;
  applied: number;
  status: string;
  error: string;
  updatedAt: string;
};
const states: Record<string, string> = {
  get queued() {
    return t("common.pending");
  },
  get running() {
    return t("rules.run.checkingProcessing");
  },
  get paused() {
    return t("rules.run.paused");
  },
  get blocked() {
    return t("common.needsAttention");
  },
  get completed() {
    return t("rules.run.stepProcessed");
  },
  get cancelled() {
    return t("common.canceled");
  },
};
export function RuleRunsPanel() {
  const [open, setOpen] = useState(false);
  const [items, setItems] = useState<RuleRun[] | null>(null),
    [error, setError] = useState(""),
    [busy, setBusy] = useState(false);
  const active = useRef(false),
    reload = useRef<() => Promise<void>>(async () => {});
  useEffect(() => {
    let live = true;
    const update = coalesceRefresh(async () => {
      try {
        const rows = await call<RuleRun[]>("rule_runs");
        if (live) {
          setItems(rows);
          setError("");
        }
      } catch (e) {
        if (live) setError(String(e));
      }
    });
    reload.current = update;
    void update();
    const timer = setInterval(() => void update(), 5000);
    return () => {
      live = false;
      clearInterval(timer);
    };
  }, []);
  async function action(id: string, kind: string) {
    if (active.current) return;
    active.current = true;
    setBusy(true);
    try {
      await call("rule_run_action", { id, action: kind });
      await reload.current();
    } catch (e) {
      setError(String(e));
    } finally {
      active.current = false;
      setBusy(false);
    }
  }
  return (
    <Collapsible open={open} onOpenChange={setOpen} asChild>
      <Card className="mt-6">
        <TaskPanelHeader
          title={t("rules.run.ruleProcessingTasks")}
          badge={
            <Badge
              variant={
                items?.some((item) => item.status === "blocked")
                  ? "destructive"
                  : "secondary"
              }
            >
              {items?.filter(
                (item) => !["completed", "cancelled"].includes(item.status),
              ).length ?? 0}{" "}
              {t("rules.run.itemsPending")}
            </Badge>
          }
          description={t("rules.run.latestTasksFailuresStop")}
          onRefresh={() => reload.current()}
        />
        {error && !open && (
          <div className="px-4">
            <Alert variant="destructive">
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          </div>
        )}
        <CollapsibleContent>
          <CardContent className="flex flex-col gap-4">
            {error && (
              <Alert variant="destructive">
                <AlertDescription>{error}</AlertDescription>
              </Alert>
            )}
            {!items && !error && (
              <Skeleton
                className="h-24"
                aria-label={t("rules.run.loadingRuleTasks")}
              />
            )}
            {items && (
              <TaskDataTable
                actionsWidth={14}
                label={t("rules.run.ruleProcessingTasks")}
                empty={t("rules.run.noAsynchronousRulesProcess")}
                fields={[
                  "task",
                  "account",
                  "step",
                  "progress",
                  "matched",
                  "status",
                  "reason",
                  "time",
                  "actions",
                ]}
                rows={items.map((item) => {
                  const step = item.step || t("rules.run.ruleReview");
                  const actionable = !["completed", "cancelled"].includes(
                    item.status,
                  );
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
                    step: (
                      <TaskCellText
                        text={`${item.status === "completed" ? t("rules.run.last") : t("rules.run.currentStep")}：${step}`}
                      />
                    ),
                    progress: (
                      <TaskCellText text={`${item.cursor}/${item.total}`} />
                    ),
                    matched: <TaskCellText text={String(item.applied)} />,
                    status: (
                      <Badge
                        variant={
                          item.status === "blocked" ? "destructive" : "outline"
                        }
                      >
                        {states[item.status] || item.status}
                      </Badge>
                    ),
                    reason: item.error && <TaskCellText text={item.error} />,
                    time: item.updatedAt ? (
                      <TaskCellText
                        text={formatMailListTime(item.updatedAt)}
                        detail={formatMailTime(item.updatedAt)}
                      />
                    ) : undefined,
                    actions: actionable ? (
                      <div className="flex items-center justify-end gap-1">
                        {["queued", "running"].includes(item.status) && (
                          <Button
                            size="xs"
                            variant="outline"
                            disabled={busy}
                            onClick={() => void action(item.id, "pause")}
                          >
                            {t("rules.run.pause")}
                          </Button>
                        )}
                        {item.status === "paused" && (
                          <Button
                            size="xs"
                            variant="outline"
                            disabled={busy}
                            onClick={() => void action(item.id, "resume")}
                          >
                            {t("common.continue")}
                          </Button>
                        )}
                        {item.status === "blocked" && (
                          <Button
                            size="xs"
                            variant="outline"
                            disabled={busy}
                            onClick={() => void action(item.id, "retry")}
                          >
                            {t("rules.run.recheckRunRemainingRules")}
                          </Button>
                        )}
                        <Button
                          size="xs"
                          variant="ghost"
                          disabled={busy}
                          onClick={() => void action(item.id, "cancel")}
                        >
                          {t("rules.run.cancelRemainingRules")}
                        </Button>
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
