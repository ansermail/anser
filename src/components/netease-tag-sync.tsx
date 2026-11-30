import { useEffect, useState } from "react";
import { toast } from "sonner";
import { dateLocale, t } from "@/lib/i18n";
import { groupRemoteTags } from "@/lib/mail-tags";
import { tagColorClass } from "@/lib/tag-colors";
import { call } from "@/lib/api";
import type { Account, NeteaseRemoteTag, NeteaseTagAccount } from "@/lib/types";
import { Badge } from "./ui/badge";
import { Button } from "./ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "./ui/card";

const supported = new Set(["netease", "neteaseWork"]);
const hexColor = /^#[0-9a-f]{6}$/i;

function tagDot(tag: NeteaseRemoteTag) {
  return `tag-dot${hexColor.test(tag.color) ? "" : ` ${tagColorClass(tag.name)}`}`;
}

export function NeteaseTagSync({
  accounts,
  statuses,
  tags,
  enabled = true,
  onChanged,
}: {
  accounts: Account[];
  statuses?: NeteaseTagAccount[];
  tags?: NeteaseRemoteTag[];
  enabled?: boolean;
  onChanged: () => void;
}) {
  const [busy, setBusy] = useState<Record<string, string>>({});
  const [confirming, setConfirming] = useState("");
  const netease = accounts.filter((account) => supported.has(account.provider));

  useEffect(() => {
    if (!confirming) return;
    const timer = setTimeout(() => setConfirming(""), 6000);
    return () => clearTimeout(timer);
  }, [confirming]);

  if (!enabled || !netease.length) return null;

  async function run(
    account: Account,
    action: "connect" | "sync" | "disconnect",
  ) {
    if (busy[account.id]) return;
    setBusy((current) => ({ ...current, [account.id]: action }));
    try {
      if (action === "connect") {
        await call<NeteaseTagAccount>("connect_netease_web", {
          accountId: account.id,
        });
        toast.success(t("account.neteaseTags.connectedToast"));
      } else if (action === "sync") {
        const result = await call<NeteaseTagAccount>("sync_netease_tags", {
          accountId: account.id,
        });
        toast.success(
          t("account.neteaseTags.syncedToast", {
            value0: String(result.matchedMailCount),
            value1: String(result.tagCount),
          }),
        );
      } else {
        await call("disconnect_netease_tags", { accountId: account.id });
        setConfirming("");
        toast.success(t("account.neteaseTags.disconnectedToast"));
      }
      onChanged();
    } catch (error) {
      toast.error(String(error));
    } finally {
      setBusy((current) => {
        const next = { ...current };
        delete next[account.id];
        return next;
      });
    }
  }

  return (
    <section className="mt-6 space-y-3">
      <div className="space-y-1">
        <h2>{t("account.neteaseTags.title")}</h2>
        <p className="text-sm text-muted-foreground">
          {t("account.neteaseTags.description")}
        </p>
      </div>
      <div className="grid gap-3">
        {netease.map((account) => {
          const status = statuses?.find(
            (item) => item.accountId === account.id,
          );
          const connected = !!status?.connected;
          const active = busy[account.id] || "";
          const accountTags = (tags || []).filter(
            (tag) => tag.accountId === account.id && !tag.isHidden,
          );
          const tagGroups = groupRemoteTags(
            accountTags,
            t("app.neteaseTags.defaultGroup"),
          );
          let budget = 24;
          const visibleGroups = tagGroups
            .map((group) => {
              const visible = group.tags.slice(0, budget);
              budget -= visible.length;
              return { ...group, tags: visible };
            })
            .filter((group) => group.tags.length);
          return (
            <Card key={account.id}>
              <CardHeader>
                <CardTitle className="flex items-center gap-2 text-base">
                  {account.name}
                  <Badge variant={connected ? "secondary" : "outline"}>
                    {connected
                      ? t("account.neteaseTags.connected")
                      : t("account.neteaseTags.notConnected")}
                  </Badge>
                  {status?.truncated && (
                    <Badge variant="destructive">
                      {t("account.neteaseTags.truncated")}
                    </Badge>
                  )}
                </CardTitle>
                <CardDescription>{account.email}</CardDescription>
                <CardAction>
                  <div className="flex items-center gap-2">
                    {connected ? (
                      <>
                        <Button
                          size="sm"
                          variant="outline"
                          disabled={!!active}
                          onClick={() => void run(account, "sync")}
                        >
                          {active === "sync"
                            ? t("account.neteaseTags.syncing")
                            : t("account.neteaseTags.sync")}
                        </Button>
                        <Button
                          size="sm"
                          variant={
                            confirming === account.id ? "destructive" : "ghost"
                          }
                          disabled={!!active}
                          onClick={() => {
                            if (confirming !== account.id) {
                              setConfirming(account.id);
                              return;
                            }
                            void run(account, "disconnect");
                          }}
                        >
                          {active === "disconnect"
                            ? t("account.neteaseTags.disconnecting")
                            : confirming === account.id
                              ? t("account.neteaseTags.confirmDisconnect")
                              : t("account.neteaseTags.disconnect")}
                        </Button>
                      </>
                    ) : (
                      <Button
                        size="sm"
                        disabled={!!active}
                        onClick={() => void run(account, "connect")}
                      >
                        {active === "connect"
                          ? t("account.neteaseTags.connecting")
                          : t("account.neteaseTags.connect")}
                      </Button>
                    )}
                  </div>
                </CardAction>
              </CardHeader>
              <CardContent className="space-y-3">
                <dl className="grid grid-cols-3 gap-3 text-sm">
                  <div>
                    <dt className="text-muted-foreground">
                      {t("account.neteaseTags.tagCount")}
                    </dt>
                    <dd className="tabular-nums">{status?.tagCount ?? 0}</dd>
                  </div>
                  <div>
                    <dt className="text-muted-foreground">
                      {t("account.neteaseTags.remoteMailCount")}
                    </dt>
                    <dd className="tabular-nums">
                      {status?.remoteMailCount ?? 0}
                    </dd>
                  </div>
                  <div>
                    <dt className="text-muted-foreground">
                      {t("account.neteaseTags.matchedMailCount")}
                    </dt>
                    <dd className="tabular-nums">
                      {status?.matchedMailCount ?? 0}
                    </dd>
                  </div>
                </dl>
                {!!accountTags.length && (
                  <div className="space-y-2">
                    {visibleGroups.map((group) => (
                      <div
                        key={group.name}
                        className="flex flex-wrap items-center gap-1.5"
                      >
                        <span className="min-w-10 text-xs text-muted-foreground">
                          {group.name}
                        </span>
                        {group.tags.map((tag) => (
                          <Badge
                            key={tag.name}
                            variant="outline"
                            className="gap-1.5"
                          >
                            <span
                              className={tagDot(tag)}
                              style={
                                hexColor.test(tag.color)
                                  ? { background: tag.color }
                                  : undefined
                              }
                              aria-hidden="true"
                            />
                            {tag.name}
                          </Badge>
                        ))}
                      </div>
                    ))}
                    {accountTags.length > 24 && (
                      <Badge variant="outline">
                        +{accountTags.length - 24}
                      </Badge>
                    )}
                  </div>
                )}
                {status?.lastError && (
                  <p className="text-sm text-destructive">{status.lastError}</p>
                )}
              </CardContent>
              <CardFooter className="text-xs text-muted-foreground">
                {status?.lastSync
                  ? t("account.neteaseTags.lastSync", {
                      value0: new Date(status.lastSync).toLocaleString(
                        dateLocale(),
                      ),
                    })
                  : connected
                    ? t("account.neteaseTags.neverSynced")
                    : t("account.neteaseTags.connectHint")}
              </CardFooter>
            </Card>
          );
        })}
      </div>
    </section>
  );
}
