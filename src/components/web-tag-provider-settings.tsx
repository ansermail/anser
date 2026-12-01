import { useEffect, useState } from "react";
import { toast } from "sonner";
import { call } from "@/lib/api";
import { formatMailTime, t } from "@/lib/i18n";
import type { Account } from "@/lib/types";
import { Badge } from "./ui/badge";
import { Button } from "./ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "./ui/card";
import { Switch } from "./ui/switch";
import { Alert, AlertDescription } from "./ui/alert";
import {
  AlertDialog,
  AlertDialogAction,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogFooter,
  AlertDialogHeader,
  AlertDialogTitle,
} from "./ui/alert-dialog";

interface Status {
  accountId: string;
  connected: boolean;
  sessionExpired?: boolean;
  lastSync: string;
  tagCount: number;
  matchedTagCount: number;
  remoteMailCount: number;
  matchedMailCount: number;
  truncated: boolean;
  tags: {
    id: string;
    name: string;
    color: string;
    groupName: string;
    matchedMailCount: number;
  }[];
}
interface Settings {
  statuses: Status[];
  localSync: boolean;
}
type Operation = "connect" | "sync" | "disconnect";

export function WebTagProviderSettings({
  id,
  accountTypes,
  accounts,
  onChanged,
  errorMessage,
}: {
  id: string;
  accountTypes: readonly { provider: string }[];
  accounts: readonly Account[];
  onChanged: () => void;
  errorMessage: (error: unknown) => string;
}) {
  const [data, setData] = useState<Settings>();
  const [refresh, setRefresh] = useState(0);
  const [error, setError] = useState("");
  const [busy, setBusy] = useState<Record<string, Operation>>({});
  const [changing, setChanging] = useState(false);
  const [disconnect, setDisconnect] = useState<Account>();
  const eligible = accounts.filter((account) =>
    accountTypes.some((type) => type.provider === account.provider),
  );

  useEffect(() => {
    let ignore = false;
    void call<Settings>("plugin_tag_status", { id }).then(
      (value) => {
        if (!ignore) {
          setData(value);
          setError("");
        }
      },
      (error) => {
        if (!ignore) setError(errorMessage(error));
      },
    );
    return () => {
      ignore = true;
    };
  }, [id, refresh, errorMessage]);

  async function operate(accountId: string, operation: Operation) {
    if (busy[accountId]) return;
    setBusy((state) => ({ ...state, [accountId]: operation }));
    try {
      await call("plugin_tag_action", { id, accountId, operation });
      onChanged();
      setRefresh((value) => value + 1);
      toast.success(
        t(
          operation === "sync"
            ? "plugin.tagSyncComplete"
            : operation === "connect"
              ? "plugin.tagConnectComplete"
              : "plugin.tagDisconnectComplete",
        ),
      );
    } catch (error) {
      if (String(error) === "plugin.sessionRequired") {
        setRefresh((value) => value + 1);
      }
      toast.error(errorMessage(error));
    } finally {
      setBusy((state) => {
        const next = { ...state };
        delete next[accountId];
        return next;
      });
    }
  }
  async function changeLocal(allow: boolean) {
    setChanging(true);
    try {
      await call("plugin_tag_set_local", { id, enabled: allow });
      onChanged();
      setRefresh((value) => value + 1);
    } catch (error) {
      toast.error(errorMessage(error));
    } finally {
      setChanging(false);
    }
  }

  return (
    <div className="flex flex-col gap-3">
      {error && (
        <Alert variant="destructive">
          <AlertDescription>
            {error}
            <Button
              variant="link"
              onClick={() => setRefresh((value) => value + 1)}
            >
              {t("common.retry")}
            </Button>
          </AlertDescription>
        </Alert>
      )}
      <Card>
        <CardHeader className="flex flex-row items-start justify-between gap-3">
          <div>
            <CardTitle>{t("plugin.tagLocalSync")}</CardTitle>
            <CardDescription>{t("plugin.tagLocalSyncHint")}</CardDescription>
          </div>
          <Switch
            aria-label={t("plugin.tagLocalSync")}
            checked={data?.localSync ?? false}
            disabled={!data || changing}
            onCheckedChange={(value) => void changeLocal(value)}
          />
        </CardHeader>
      </Card>
      {!eligible.length && (
        <Card>
          <CardHeader>
            <CardTitle>{t("plugin.tagAccounts")}</CardTitle>
            <CardDescription>{t("plugin.tagAccountRequired")}</CardDescription>
          </CardHeader>
        </Card>
      )}
      {eligible.map((account) => {
        const status = data?.statuses.find(
          (item) => item.accountId === account.id,
        );
        const working = busy[account.id];
        return (
          <Card key={account.id}>
            <CardHeader>
              <CardTitle className="flex items-center gap-2">
                <span className="min-w-0 truncate">
                  {account.name || account.email}
                </span>
                {data && (
                  <Badge
                    variant={
                      status?.connected && !status.sessionExpired
                        ? "secondary"
                        : "outline"
                    }
                  >
                    {t(
                      status?.sessionExpired
                        ? "plugin.tagSessionExpired"
                        : status?.connected
                          ? "plugin.tagConnected"
                          : "plugin.tagNotConnected",
                    )}
                  </Badge>
                )}
              </CardTitle>
              {account.name && (
                <CardDescription>{account.email}</CardDescription>
              )}
            </CardHeader>
            {status?.lastSync && (
              <CardContent className="flex flex-col gap-3">
                <div className="flex flex-wrap gap-x-5 gap-y-1 text-sm text-muted-foreground">
                  <span>
                    {t("plugin.tagSyncCounts", {
                      tags: status.tagCount,
                      matchedTags: status.matchedTagCount,
                      matched: status.matchedMailCount,
                      total: status.remoteMailCount,
                    })}
                  </span>
                  <span>
                    {t("plugin.tagLastSync", {
                      time: formatMailTime(status.lastSync),
                    })}
                  </span>
                  {status.truncated && (
                    <Badge variant="outline">{t("plugin.tagSyncLimit")}</Badge>
                  )}
                </div>
                {!!status.tags?.length && (
                  <div className="flex flex-col gap-2">
                    <div className="flex max-h-32 flex-wrap gap-1.5 overflow-y-auto pe-1">
                      {status.tags.map((tag) => {
                        const matched = tag.matchedMailCount > 0;
                        return (
                          <Badge
                            key={tag.id}
                            variant={matched ? "secondary" : "outline"}
                            className={
                              matched
                                ? "max-w-full gap-1.5 font-normal"
                                : "max-w-full gap-1.5 font-normal text-muted-foreground"
                            }
                            title={
                              tag.groupName
                                ? `${tag.groupName} · ${tag.name}`
                                : tag.name
                            }
                          >
                            {tag.color && (
                              <span
                                aria-hidden="true"
                                className="size-1.5 shrink-0 rounded-full"
                                style={{ backgroundColor: tag.color }}
                              />
                            )}
                            <span className="truncate">{tag.name}</span>
                            <span className="shrink-0 tabular-nums opacity-70">
                              {t("plugin.tagMailCount", {
                                count: tag.matchedMailCount,
                              })}
                            </span>
                          </Badge>
                        );
                      })}
                    </div>
                    <p className="text-xs leading-5 text-muted-foreground">
                      {t("plugin.tagVisibilityHint")}
                    </p>
                  </div>
                )}
              </CardContent>
            )}
            <CardFooter className="flex flex-wrap gap-2">
              {status?.connected ? (
                <>
                  <Button
                    size="sm"
                    disabled={!!working || status.sessionExpired}
                    onClick={() => void operate(account.id, "sync")}
                  >
                    {t(
                      working === "sync"
                        ? "plugin.tagSyncing"
                        : "plugin.tagSync",
                    )}
                  </Button>
                  <Button
                    size="sm"
                    variant={status.sessionExpired ? "default" : "outline"}
                    disabled={!!working}
                    onClick={() => void operate(account.id, "connect")}
                  >
                    {t(
                      working === "connect"
                        ? "plugin.tagConnecting"
                        : "plugin.tagReconnect",
                    )}
                  </Button>
                  <Button
                    size="sm"
                    variant="ghost"
                    disabled={!!working}
                    onClick={() => setDisconnect(account)}
                  >
                    {t("plugin.tagDisconnect")}
                  </Button>
                </>
              ) : (
                <Button
                  size="sm"
                  disabled={!data || !!working}
                  onClick={() => void operate(account.id, "connect")}
                >
                  {t(working ? "plugin.tagConnecting" : "plugin.tagConnect")}
                </Button>
              )}
            </CardFooter>
          </Card>
        );
      })}
      <AlertDialog
        open={!!disconnect}
        onOpenChange={(open) => {
          if (!open) setDisconnect(undefined);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>{t("plugin.tagDisconnect")}</AlertDialogTitle>
            <AlertDialogDescription>
              {t("plugin.tagDisconnectHint", {
                account: disconnect?.name || disconnect?.email || "",
              })}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <AlertDialogFooter>
            <AlertDialogCancel>{t("common.cancel")}</AlertDialogCancel>
            <AlertDialogAction
              onClick={() => {
                if (disconnect) void operate(disconnect.id, "disconnect");
              }}
            >
              {t("plugin.tagDisconnect")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
    </div>
  );
}
