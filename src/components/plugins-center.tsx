import { useEffect, useRef, useState, type ReactNode } from "react";
import {
  ArrowLeft,
  CircleArrowUp,
  Ellipsis,
  ExternalLink,
  Plus,
  Puzzle,
} from "lucide-react";
import { toast } from "sonner";
import { call, native } from "@/lib/api";
import {
  t,
  useLanguage,
  type InterfaceLanguage,
  type TranslationKey,
} from "@/lib/i18n";
import type { Snapshot } from "@/lib/types";
import { WebTagProviderSettings } from "./web-tag-provider-settings";
import { Alert, AlertDescription } from "./ui/alert";
import { Badge } from "./ui/badge";
import { Button } from "./ui/button";
import {
  Card,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "./ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";
import {
  DropdownMenu,
  DropdownMenuContent,
  DropdownMenuGroup,
  DropdownMenuItem,
  DropdownMenuTrigger,
} from "./ui/dropdown-menu";
import {
  Empty,
  EmptyDescription,
  EmptyHeader,
  EmptyMedia,
  EmptyTitle,
} from "./ui/empty";
import { Field, FieldError, FieldLabel } from "./ui/field";
import { Input } from "./ui/input";
import { Skeleton } from "./ui/skeleton";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "./ui/tabs";
import {
  Tooltip,
  TooltipContent,
  TooltipProvider,
  TooltipTrigger,
} from "./ui/tooltip";

type Localized = { en: string; "zh-CN"?: string };
type Source = { kind: "github"; repo: string } | { kind: "local" };
type Contribution =
  | { kind: "settingsPanel"; content: Localized }
  | { kind: "retiredPanel" }
  | {
      kind: "webTagProvider";
      configuration: {
        accountTypes: { provider: string }[];
        domains: string[];
      };
    };
interface PluginPackage {
  manifest: {
    id: string;
    name: Localized;
    description: Localized;
    version: string;
    permissions: string[];
    contributes: Contribution;
  };
  source: Source;
}
interface InstalledItem {
  package: PluginPackage;
  enabled: boolean;
  previousVersion?: string;
}
interface Installed {
  items: InstalledItem[];
}
interface Candidate {
  token: string;
  package: PluginPackage;
  update: boolean;
}
interface CommunityPage {
  items: {
    repo: string;
    name: string;
    author: string;
    description: string | null;
  }[];
  hasMore: boolean;
}
type Mutation = "enable" | "disable" | "remove" | "rollback";
type DialogState = "github" | "confirm" | "remove" | "rollback" | null;

const errorKeys: TranslationKey[] = [
  "plugin.invalidPackage",
  "plugin.invalidSource",
  "plugin.sourceChanged",
  "plugin.unavailable",
  "plugin.stale",
  "plugin.network",
  "plugin.rateLimit",
  "plugin.storage",
  "plugin.incompatible",
  "plugin.executionFailed",
  "plugin.invalidResult",
  "plugin.loginCanceled",
  "plugin.loginTimeout",
  "plugin.loginWindow",
  "plugin.sessionRequired",
  "plugin.actionBusy",
  "plugin.upToDate",
];
function pluginError(error: unknown) {
  const code = String(error);
  return t(errorKeys.find((key) => key === code) ?? "plugin.failed");
}
const sourceLabel = (source: Source) =>
  source.kind === "github" ? source.repo : t("plugin.localSource");

function EmptyPlugins({
  title,
  children,
}: {
  title: string;
  children?: ReactNode;
}) {
  return (
    <Empty className="min-h-48">
      <EmptyHeader>
        <EmptyMedia variant="icon">
          <Puzzle />
        </EmptyMedia>
        <EmptyTitle>{title}</EmptyTitle>
        {children && <EmptyDescription>{children}</EmptyDescription>}
      </EmptyHeader>
    </Empty>
  );
}

export function PluginsCenter({
  data,
  onChanged,
}: {
  data: Pick<Snapshot, "accounts">;
  onChanged: () => void;
}) {
  const language: InterfaceLanguage = useLanguage();
  const text = (value: Localized) => value[language] ?? value.en;
  const [tab, setTab] = useState("installed");
  const [search, setSearch] = useState("");
  const [page, setPage] = useState(1);
  const [installed, setInstalled] = useState<Installed>();
  const [updateVersions, setUpdateVersions] = useState<{
    installed: Installed;
    versions: Record<string, string>;
  }>();
  const [community, setCommunity] = useState<CommunityPage>();
  const [communityLoading, setCommunityLoading] = useState(false);
  const [loadError, setLoadError] = useState("");
  const [communityError, setCommunityError] = useState("");
  const [reload, setReload] = useState(0);
  const [detailId, setDetailId] = useState("");
  const [dialog, setDialog] = useState<DialogState>(null);
  const [candidate, setCandidate] = useState<Candidate>();
  const [repo, setRepo] = useState("");
  const [dialogError, setDialogError] = useState("");
  const [busy, setBusy] = useState(false);
  const [target, setTarget] = useState<InstalledItem>();
  const mounted = useRef(false);
  const pending = useRef<Candidate | undefined>(undefined);
  const ticket = useRef(0);
  const addTrigger = useRef<HTMLButtonElement>(null);
  const detailHeading = useRef<HTMLHeadingElement>(null);
  const installedFocus = useRef("");

  useEffect(() => {
    mounted.current = true;
    return () => {
      mounted.current = false;
      ticket.current++;
      if (pending.current)
        void call("plugin_cancel", { token: pending.current.token }).catch(
          () => {},
        );
    };
  }, []);

  useEffect(() => {
    if (!native) return;
    let ignore = false;
    void call<Installed>("plugin_installed").then(
      (response) => {
        if (ignore) return;
        setInstalled(response);
        setLoadError("");
      },
      (error) => {
        if (!ignore) setLoadError(pluginError(error));
      },
    );
    return () => {
      ignore = true;
    };
  }, [reload]);

  useEffect(() => {
    if (!native || !installed || tab !== "installed" || detailId) return;
    let ignore = false;
    const reviewed = installed;
    async function checkUpdates() {
      for (const { package: bundle } of reviewed.items) {
        if (ignore) return;
        if (bundle.source.kind !== "github") continue;
        const id = bundle.manifest.id;
        const version = await call<string | null>("plugin_check_update", {
          id,
        }).catch(() => undefined);
        if (ignore || version === undefined) continue;
        setUpdateVersions((current) => ({
          installed: reviewed,
          versions: {
            ...(current?.installed === reviewed ? current.versions : {}),
            [id]: version ?? "",
          },
        }));
      }
    }
    void checkUpdates();
    return () => {
      ignore = true;
    };
  }, [detailId, installed, tab]);

  useEffect(() => {
    if (!native || tab !== "community" || detailId) return;
    let ignore = false;
    const timer = window.setTimeout(
      () => {
        setCommunityLoading(true);
        setCommunityError("");
        void call<CommunityPage>("plugin_community", { query: search, page })
          .then(
            (response) => {
              if (!ignore) setCommunity(response);
            },
            (error) => {
              if (!ignore) setCommunityError(pluginError(error));
            },
          )
          .finally(() => {
            if (!ignore) setCommunityLoading(false);
          });
      },
      search ? 300 : 0,
    );
    return () => {
      ignore = true;
      window.clearTimeout(timer);
    };
  }, [detailId, page, reload, search, tab]);

  useEffect(() => {
    if (detailId) detailHeading.current?.focus();
    if (
      installedFocus.current &&
      installed?.items.some(
        (item) => item.package.manifest.id === installedFocus.current,
      )
    ) {
      document.getElementById(`plugin-card-${installedFocus.current}`)?.focus();
      installedFocus.current = "";
    }
  }, [detailId, installed]);

  const goCommunity = () => {
    setDetailId("");
    setSearch("");
    setPage(1);
    setTab("community");
  };
  function openGithub(value = "") {
    setRepo(value);
    setDialogError("");
    setDialog("github");
  }
  function dismiss() {
    ticket.current++;
    if (pending.current)
      void call("plugin_cancel", { token: pending.current.token }).catch(
        () => {},
      );
    pending.current = undefined;
    setCandidate(undefined);
    setDialog(null);
    setBusy(false);
    setDialogError("");
  }
  async function prepare(command: string, args: Record<string, string>) {
    const request = ++ticket.current;
    setBusy(true);
    setDialogError("");
    try {
      const result = await call<Candidate>(command, args);
      if (!mounted.current || request !== ticket.current) {
        void call("plugin_cancel", { token: result.token }).catch(() => {});
        return;
      }
      pending.current = result;
      setCandidate(result);
      setDialog("confirm");
    } catch (error) {
      if (!mounted.current || request !== ticket.current) return;
      if (command === "plugin_prepare_github")
        setDialogError(pluginError(error));
      else toast.error(pluginError(error));
    } finally {
      if (request === ticket.current) setBusy(false);
    }
  }
  async function chooseZip() {
    try {
      const { open } = await import("@tauri-apps/plugin-dialog");
      const path = await open({
        multiple: false,
        filters: [{ name: "ZIP", extensions: ["zip"] }],
      });
      if (typeof path === "string" && mounted.current)
        await prepare("plugin_prepare_local", { path });
    } catch (error) {
      if (mounted.current) toast.error(pluginError(error));
    }
  }
  async function commit(enabled: boolean) {
    if (!candidate || busy) return;
    setBusy(true);
    setDialogError("");
    try {
      await call("plugin_commit", { token: candidate.token, enabled });
      if (mounted.current) {
        const id = candidate.package.manifest.id;
        pending.current = undefined;
        dismiss();
        setSearch("");
        setTab("installed");
        setDetailId("");
        installedFocus.current = id;
        setReload((value) => value + 1);
        toast.success(
          t(candidate.update ? "plugin.updated" : "plugin.installedSuccess"),
        );
      }
      onChanged();
    } catch (error) {
      if (mounted.current) {
        setDialogError(pluginError(error));
        pending.current = undefined;
      }
    } finally {
      if (mounted.current) setBusy(false);
    }
  }
  async function change(item: InstalledItem, operation: Mutation) {
    setBusy(true);
    try {
      await call("plugin_mutate", { id: item.package.manifest.id, operation });
      if (mounted.current) {
        if (operation === "remove") setDetailId("");
        dismiss();
        setReload((value) => value + 1);
        toast.success(t("plugin.saved"));
      }
      onChanged();
    } catch (error) {
      if (mounted.current) toast.error(pluginError(error));
    } finally {
      if (mounted.current) setBusy(false);
    }
  }
  function openSource(source: Source) {
    if (source.kind === "github")
      void call("open_mail_link", {
        url: `https://github.com/${source.repo}`,
      }).catch((error) => toast.error(pluginError(error)));
  }

  const detail = installed?.items.find(
    (item) => item.package.manifest.id === detailId,
  );
  const visibleInstalled = installed?.items.filter(({ package: item }) =>
    [
      text(item.manifest.name),
      text(item.manifest.description),
      sourceLabel(item.source),
    ].some((value) =>
      value.toLowerCase().includes(search.trim().toLowerCase()),
    ),
  );
  const detailContribution = detail?.package.manifest.contributes;

  return (
    <>
      {!native ? (
        <EmptyPlugins title={t("plugin.desktopOnly")} />
      ) : detail ? (
        <div className="flex max-w-5xl flex-col gap-4">
          <div>
            <Button variant="ghost" size="sm" onClick={() => setDetailId("")}>
              <ArrowLeft data-icon="inline-start" />
              {t("plugin.back")}
            </Button>
          </div>
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="min-w-0">
              <h2
                tabIndex={-1}
                ref={detailHeading}
                className="text-xl font-semibold"
              >
                {text(detail.package.manifest.name)}
              </h2>
              {detail && (
                <p className="break-words text-sm text-muted-foreground">
                  {sourceLabel(detail.package.source)} ·{" "}
                  {detail.package.manifest.version}
                </p>
              )}
            </div>
            {detail && (
              <Button
                variant="outline"
                disabled={busy || detailContribution?.kind === "retiredPanel"}
                onClick={() =>
                  void change(detail, detail.enabled ? "disable" : "enable")
                }
              >
                {t(detail.enabled ? "plugin.disable" : "plugin.enable")}
              </Button>
            )}
          </div>
          {detail && !detail.enabled && (
            <Alert>
              <AlertDescription>
                {t(
                  detailContribution?.kind === "retiredPanel"
                    ? "plugin.whenIncompatible"
                    : "plugin.disabledDetail",
                )}
              </AlertDescription>
            </Alert>
          )}
          {detailContribution?.kind === "settingsPanel" && detail?.enabled && (
            <Card>
              <CardHeader>
                <CardDescription className="whitespace-pre-wrap break-words">
                  {text(detailContribution.content)}
                </CardDescription>
              </CardHeader>
            </Card>
          )}
          {detail?.enabled && detailContribution?.kind === "webTagProvider" && (
            <WebTagProviderSettings
              id={detail.package.manifest.id}
              accountTypes={detailContribution.configuration.accountTypes}
              accounts={data.accounts}
              onChanged={onChanged}
              errorMessage={pluginError}
            />
          )}
        </div>
      ) : (
        <Tabs
          value={tab}
          onValueChange={(value) => {
            setTab(value);
            setPage(1);
            setSearch("");
          }}
          className="flex flex-col gap-4"
        >
          <div className="flex flex-wrap items-center justify-between gap-3">
            <TabsList>
              <TabsTrigger value="installed">
                {t("plugin.installed")}
              </TabsTrigger>
              <TabsTrigger value="community">
                {t("plugin.community")}
              </TabsTrigger>
            </TabsList>
            <div className="flex flex-wrap items-center gap-2">
              <Input
                className="w-48 max-w-full"
                value={search}
                placeholder={t("plugin.search")}
                aria-label={t("plugin.search")}
                onChange={(event) => {
                  setSearch(event.target.value);
                  setPage(1);
                }}
              />
              <DropdownMenu>
                <DropdownMenuTrigger asChild>
                  <Button ref={addTrigger} variant="outline" disabled={busy}>
                    <Plus data-icon="inline-start" />
                    {t("plugin.add")}
                  </Button>
                </DropdownMenuTrigger>
                <DropdownMenuContent align="end">
                  <DropdownMenuGroup>
                    <DropdownMenuItem onSelect={() => openGithub()}>
                      {t("plugin.fromGithub")}
                    </DropdownMenuItem>
                    <DropdownMenuItem onSelect={() => void chooseZip()}>
                      {t("plugin.fromZip")}
                    </DropdownMenuItem>
                  </DropdownMenuGroup>
                </DropdownMenuContent>
              </DropdownMenu>
            </div>
          </div>
          <TabsContent value="installed">
            {loadError && (
              <Alert variant="destructive">
                <AlertDescription>
                  {loadError}
                  <Button
                    variant="link"
                    onClick={() => setReload((value) => value + 1)}
                  >
                    {t("common.retry")}
                  </Button>
                </AlertDescription>
              </Alert>
            )}
            {!loadError && !installed && <Skeleton className="h-40 w-full" />}
            {installed && !visibleInstalled?.length && (
              <EmptyPlugins
                title={t(
                  search.trim() ? "plugin.noResults" : "plugin.noneInstalled",
                )}
              >
                {!search.trim() && (
                  <Button variant="link" onClick={goCommunity}>
                    {t("plugin.community")}
                  </Button>
                )}
              </EmptyPlugins>
            )}
            <div className="grid max-w-6xl grid-cols-[repeat(auto-fill,minmax(min(100%,18rem),1fr))] gap-3">
              {visibleInstalled?.map((item) => {
                const { manifest, source } = item.package;
                const name = text(manifest.name);
                const updateVersion =
                  updateVersions?.installed === installed
                    ? updateVersions?.versions[manifest.id]
                    : undefined;
                return (
                  <Card
                    key={manifest.id}
                    className="min-w-0"
                    tabIndex={-1}
                    id={`plugin-card-${manifest.id}`}
                  >
                    <CardHeader>
                      <CardTitle className="break-words">{name}</CardTitle>
                      <CardDescription className="break-words">
                        {sourceLabel(source)} · {manifest.version}
                      </CardDescription>
                      <p className="break-words text-sm text-muted-foreground">
                        {text(manifest.description)}
                      </p>
                    </CardHeader>
                    <CardFooter className="mt-auto flex flex-wrap justify-between gap-2">
                      <Badge variant={item.enabled ? "secondary" : "outline"}>
                        {t(item.enabled ? "plugin.enabled" : "plugin.disabled")}
                      </Badge>
                      <div className="flex items-center gap-1">
                        {updateVersion && (
                          <TooltipProvider>
                            <Tooltip>
                              <TooltipTrigger asChild>
                                <Button
                                  size="icon-sm"
                                  disabled={busy}
                                  aria-label={t("plugin.updateAvailable", {
                                    version: updateVersion,
                                  })}
                                  onClick={() =>
                                    void prepare("plugin_prepare_update", {
                                      id: manifest.id,
                                    })
                                  }
                                >
                                  <CircleArrowUp aria-hidden="true" />
                                </Button>
                              </TooltipTrigger>
                              <TooltipContent>
                                {t("plugin.updateAvailable", {
                                  version: updateVersion,
                                })}
                              </TooltipContent>
                            </Tooltip>
                          </TooltipProvider>
                        )}
                        <Button
                          variant="outline"
                          size="sm"
                          onClick={() => setDetailId(manifest.id)}
                        >
                          {t("plugin.details")}
                        </Button>
                        <DropdownMenu>
                          <DropdownMenuTrigger asChild>
                            <Button
                              size="icon-sm"
                              variant="ghost"
                              disabled={busy}
                              aria-label={t("plugin.actions", { name })}
                            >
                              <Ellipsis />
                            </Button>
                          </DropdownMenuTrigger>
                          <DropdownMenuContent align="end">
                            <DropdownMenuGroup>
                              <DropdownMenuItem
                                onSelect={() =>
                                  void change(
                                    item,
                                    item.enabled ? "disable" : "enable",
                                  )
                                }
                              >
                                {t(
                                  item.enabled
                                    ? "plugin.disable"
                                    : "plugin.enable",
                                )}
                              </DropdownMenuItem>
                              {source.kind === "github" && (
                                <>
                                  <DropdownMenuItem
                                    onSelect={() =>
                                      void prepare("plugin_prepare_update", {
                                        id: manifest.id,
                                      })
                                    }
                                  >
                                    {t("plugin.checkUpdate")}
                                  </DropdownMenuItem>
                                  <DropdownMenuItem
                                    onSelect={() => openSource(source)}
                                  >
                                    {t("plugin.viewSource")}
                                  </DropdownMenuItem>
                                </>
                              )}
                              {item.previousVersion && (
                                <DropdownMenuItem
                                  onSelect={() => {
                                    setTarget(item);
                                    setDialog("rollback");
                                  }}
                                >
                                  {t("plugin.rollback")}
                                </DropdownMenuItem>
                              )}
                              <DropdownMenuItem
                                variant="destructive"
                                onSelect={() => {
                                  setTarget(item);
                                  setDialog("remove");
                                }}
                              >
                                {t("plugin.remove")}
                              </DropdownMenuItem>
                            </DropdownMenuGroup>
                          </DropdownMenuContent>
                        </DropdownMenu>
                      </div>
                    </CardFooter>
                  </Card>
                );
              })}
            </div>
          </TabsContent>
          <TabsContent value="community">
            <div className="flex flex-col gap-4">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-sm text-muted-foreground">
                  {t("plugin.communitySource")}
                </p>
              </div>
              {communityError && (
                <Alert variant="destructive">
                  <AlertDescription>
                    {communityError}
                    <Button
                      variant="link"
                      onClick={() => setReload((value) => value + 1)}
                    >
                      {t("common.retry")}
                    </Button>
                  </AlertDescription>
                </Alert>
              )}
              {!community && !communityError && (
                <Skeleton className="h-40 w-full" />
              )}
              {!communityLoading &&
                !communityError &&
                community?.items.length === 0 && (
                  <EmptyPlugins title={t("plugin.noResults")} />
                )}
              {!!community?.items.length && (
                <div
                  className="grid max-w-6xl grid-cols-[repeat(auto-fill,minmax(min(100%,18rem),1fr))] gap-3"
                  aria-busy={communityLoading}
                >
                  {community.items.map((item) => {
                    const added = installed?.items.some(
                      ({ package: plugin }) =>
                        plugin.source.kind === "github" &&
                        plugin.source.repo.toLowerCase() ===
                          item.repo.toLowerCase(),
                    );
                    return (
                      <Card key={item.repo} className="min-w-0">
                        <CardHeader>
                          <CardTitle className="break-words">
                            {item.name}
                          </CardTitle>
                          <CardDescription className="break-words">
                            {item.author}
                          </CardDescription>
                          {item.description && (
                            <p className="break-words text-sm text-muted-foreground">
                              {item.description}
                            </p>
                          )}
                        </CardHeader>
                        <CardFooter className="mt-auto flex justify-between gap-2">
                          <Button
                            size="icon-sm"
                            variant="ghost"
                            aria-label={t("plugin.viewSource")}
                            onClick={() =>
                              openSource({ kind: "github", repo: item.repo })
                            }
                          >
                            <ExternalLink />
                          </Button>
                          {added ? (
                            <Badge variant="secondary">
                              {t("plugin.installed")}
                            </Badge>
                          ) : (
                            <Button
                              variant="outline"
                              size="sm"
                              onClick={() => openGithub(item.repo)}
                            >
                              {t("plugin.install")}
                            </Button>
                          )}
                        </CardFooter>
                      </Card>
                    );
                  })}
                </div>
              )}
              {(page > 1 || community?.hasMore) && (
                <div className="flex justify-end gap-2">
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={page === 1 || communityLoading}
                    onClick={() => setPage((value) => value - 1)}
                  >
                    {t("plugin.previousPage")}
                  </Button>
                  <Button
                    variant="outline"
                    size="sm"
                    disabled={!community?.hasMore || communityLoading}
                    onClick={() => setPage((value) => value + 1)}
                  >
                    {t("plugin.nextPage")}
                  </Button>
                </div>
              )}
            </div>
          </TabsContent>
        </Tabs>
      )}
      <Dialog
        open={dialog !== null}
        onOpenChange={(open) => {
          if (!open && !(busy && dialog !== "github")) dismiss();
        }}
      >
        <DialogContent
          onCloseAutoFocus={(event) => {
            if (addTrigger.current && !installedFocus.current) {
              event.preventDefault();
              addTrigger.current.focus();
            }
          }}
        >
          {dialog === "github" && (
            <form
              className="flex flex-col gap-4"
              onSubmit={(event) => {
                event.preventDefault();
                if (!busy && repo.trim())
                  void prepare("plugin_prepare_github", { repo });
              }}
            >
              <DialogHeader>
                <DialogTitle>{t("plugin.fromGithub")}</DialogTitle>
                <DialogDescription>{t("plugin.githubHint")}</DialogDescription>
              </DialogHeader>
              <Field data-invalid={!!dialogError}>
                <FieldLabel htmlFor="plugin-repo">
                  {t("plugin.repository")}
                </FieldLabel>
                <Input
                  id="plugin-repo"
                  value={repo}
                  disabled={busy}
                  aria-invalid={!!dialogError}
                  maxLength={200}
                  onChange={(event) => {
                    setRepo(event.target.value);
                    setDialogError("");
                  }}
                />
                {dialogError && <FieldError>{dialogError}</FieldError>}
              </Field>
              <DialogFooter>
                <Button type="button" variant="outline" onClick={dismiss}>
                  {t("common.cancel")}
                </Button>
                <Button type="submit" disabled={busy || !repo.trim()}>
                  {t(busy ? "plugin.loadingPackage" : "plugin.continue")}
                </Button>
              </DialogFooter>
            </form>
          )}
          {dialog === "confirm" && candidate && (
            <>
              <DialogHeader>
                <DialogTitle>
                  {text(candidate.package.manifest.name)}
                </DialogTitle>
                <DialogDescription>
                  {text(candidate.package.manifest.description)}
                </DialogDescription>
              </DialogHeader>
              <div className="flex flex-col gap-2 break-words text-sm">
                <p>
                  {sourceLabel(candidate.package.source)} ·{" "}
                  {candidate.package.manifest.version}
                </p>
                <p className="text-muted-foreground">
                  {candidate.package.manifest.contributes.kind ===
                  "webTagProvider"
                    ? t("plugin.permissionWebTags", {
                        domains:
                          candidate.package.manifest.contributes.configuration.domains.join(
                            ", ",
                          ),
                      })
                    : t("plugin.permissionNone")}
                </p>
                {dialogError && <FieldError>{dialogError}</FieldError>}
              </div>
              <DialogFooter>
                <Button variant="ghost" disabled={busy} onClick={dismiss}>
                  {t("common.cancel")}
                </Button>
                {!candidate.update && (
                  <Button
                    variant="outline"
                    disabled={busy || !!dialogError}
                    onClick={() => void commit(false)}
                  >
                    {t("plugin.installOnly")}
                  </Button>
                )}
                <Button
                  disabled={busy || !!dialogError}
                  onClick={() => void commit(true)}
                >
                  {t(
                    candidate.update ? "plugin.update" : "plugin.installEnable",
                  )}
                </Button>
              </DialogFooter>
            </>
          )}
          {(dialog === "remove" || dialog === "rollback") && target && (
            <>
              <DialogHeader>
                <DialogTitle>
                  {t(dialog === "remove" ? "plugin.remove" : "plugin.rollback")}
                </DialogTitle>
                <DialogDescription>
                  {dialog === "remove"
                    ? t("plugin.removeHint")
                    : t("plugin.rollbackHint", {
                        version: target.previousVersion,
                      })}
                </DialogDescription>
              </DialogHeader>
              <DialogFooter>
                <Button variant="outline" disabled={busy} onClick={dismiss}>
                  {t("common.cancel")}
                </Button>
                <Button
                  variant={dialog === "remove" ? "destructive" : "default"}
                  disabled={busy}
                  onClick={() => void change(target, dialog)}
                >
                  {t(dialog === "remove" ? "plugin.remove" : "plugin.rollback")}
                </Button>
              </DialogFooter>
            </>
          )}
        </DialogContent>
      </Dialog>
    </>
  );
}
