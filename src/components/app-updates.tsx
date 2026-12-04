import { dateLocale, t } from "@/lib/i18n";
import { isLinux } from "@/lib/platform";
import {
  useCallback,
  useEffect,
  useMemo,
  useRef,
  useState,
  type MouseEvent,
  type ReactNode,
} from "react";
import { version as buildVersion } from "../../package.json";
import { BundleType, getBundleType, getVersion } from "@tauri-apps/api/app";
import { invoke, isTauri } from "@tauri-apps/api/core";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { Download, RefreshCw, RotateCw, Github } from "lucide-react";
import { toast } from "sonner";
import { Button, ButtonLabel } from "./ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "./ui/card";
import { Badge } from "./ui/badge";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";
import { Progress } from "./ui/progress";
import { Separator } from "./ui/separator";
import { Skeleton } from "./ui/skeleton";
import { Alert, AlertDescription } from "./ui/alert";
import { externalUrl, renderReleaseNotes } from "../lib/release-notes";

import {
  checkedHistory,
  releaseRange,
  releaseVersion,
  type ReleaseRecord,
} from "../lib/release-history";

type HistoryState = {
  range: string;
  phase: "loading" | "ready" | "error";
  releases: ReleaseRecord[];
  error: string;
};
const releasePage = "https://github.com/ansermail/anser/releases";
type Phase =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "ready"
  | "installing"
  | "installed"
  | "restarting";

export function useAppUpdate() {
  const [update, setUpdate] = useState<Update | null>(null);
  const [version, setVersion] = useState(buildVersion);
  const [phase, setPhase] = useState<Phase>("idle");
  const [error, setError] = useState("");
  const [open, setOpen] = useState(false);
  const [progress, setProgress] = useState<number | null>(null);
  const [history, setHistory] = useState<HistoryState | null>(null);
  const historyRequest = useRef(0);
  const resource = useRef<Update | null>(null);
  const busy = useRef(false);
  const pinned = useRef(false);
  const mounted = useRef(false);
  const native = isTauri();
  const preview = import.meta.env.DEV;
  const linux = native && isLinux();
  const [linuxUpdater, setLinuxUpdater] = useState<boolean | null>(null);
  const detectingLinuxBundle = linux && linuxUpdater === null;
  const manual = linux && linuxUpdater === false;
  const supportsUpdater = !linux || linuxUpdater === true;

  const checkNow = useCallback(async () => {
    if (!native || !supportsUpdater || busy.current || pinned.current) return;
    busy.current = true;
    setError("");
    setPhase("checking");
    try {
      const next = await check({ timeout: 15000 });
      if (!mounted.current) {
        await next?.close();
        return;
      }
      const previous = resource.current;
      resource.current = next;
      setUpdate(next);
      setHistory(null);
      setPhase(next ? "available" : "idle");
      await previous?.close().catch(() => {});
    } catch (e) {
      if (mounted.current) {
        setError(t("update.updatesFailed", { value0: String(e) }));
        setPhase(resource.current ? "available" : "idle");
      }
    } finally {
      busy.current = false;
    }
  }, [native, supportsUpdater]);

  useEffect(() => {
    if (!linux) return;
    let active = true;
    void getBundleType()
      .then((bundle) => {
        if (active) setLinuxUpdater(bundle === BundleType.AppImage);
      })
      .catch(() => {
        if (active) setLinuxUpdater(false);
      });
    return () => {
      active = false;
    };
  }, [linux]);

  useEffect(() => {
    mounted.current = true;
    let active = true;
    if (native) {
      void getVersion()
        .then((v) => {
          if (active && mounted.current) setVersion(v);
        })
        .catch(() => {});
    }
    const timer =
      native && supportsUpdater && !preview
        ? window.setTimeout(() => void checkNow(), 3000)
        : undefined;
    const interval =
      native && supportsUpdater && !preview
        ? window.setInterval(() => void checkNow(), 6 * 60 * 60 * 1000)
        : undefined;
    return () => {
      active = false;
      mounted.current = false;
      historyRequest.current++;
      window.clearTimeout(timer);
      window.clearInterval(interval);
      void resource.current?.close().catch(() => {});
      resource.current = null;
    };
  }, [checkNow, linux, native, preview, supportsUpdater]);

  const loadHistory = useCallback(async () => {
    const current = resource.current;
    if (!native || !current || !mounted.current) return;
    const request = ++historyRequest.current;
    const range = releaseRange(current.currentVersion, current.version);
    setHistory({ range, phase: "loading", releases: [], error: "" });
    try {
      const value = await invoke("update_release_history", {
        currentVersion: current.currentVersion,
        targetVersion: current.version,
      });
      const data = checkedHistory(
        value,
        current.currentVersion,
        current.version,
      );
      if (
        !mounted.current ||
        historyRequest.current !== request ||
        resource.current !== current
      )
        return;
      setHistory({ range, phase: "ready", releases: data.releases, error: "" });
    } catch (error) {
      if (
        !mounted.current ||
        historyRequest.current !== request ||
        resource.current !== current
      )
        return;
      setHistory({ range, phase: "error", releases: [], error: String(error) });
    }
  }, [native]);
  useEffect(() => {
    if (!native || !open || !update) return;
    void loadHistory();
    return () => {
      historyRequest.current++;
    };
  }, [native, open, update, loadHistory]);

  const download = async () => {
    const current = resource.current;
    if (!current || busy.current || preview) return;
    busy.current = true;
    setPhase("downloading");
    setError("");
    setProgress(null);
    let received = 0,
      total: number | undefined;
    try {
      await current.download(
        (event) => {
          if (!mounted.current) return;
          if (event.event === "Started") total = event.data.contentLength;
          if (event.event === "Progress") received += event.data.chunkLength;
          setProgress(
            event.event === "Finished"
              ? 100
              : total
                ? Math.min(100, Math.round((received / total) * 100))
                : null,
          );
        },
        { timeout: 120000 },
      );
      if (mounted.current) {
        pinned.current = true;
        setPhase("ready");
      }
    } catch (e) {
      if (mounted.current) {
        setError(
          t("update.download.verifyFailed", {
            value0: String(e),
          }),
        );
        setPhase("available");
      }
    } finally {
      busy.current = false;
    }
  };
  const restart = async () => {
    if (busy.current || preview) return;
    busy.current = true;
    setError("");
    setPhase("restarting");
    try {
      await invoke("restart_for_update");
    } catch (e) {
      setError(t("update.installedButRestartFailed", { value0: String(e) }));
      setPhase("installed");
    } finally {
      busy.current = false;
    }
  };
  const install = async () => {
    const current = resource.current;
    if (!current || phase !== "ready" || busy.current || preview) return;
    busy.current = true;
    setError("");
    setPhase("installing");
    try {
      await current.install();
      setPhase("installed");
    } catch (e) {
      setError(t("update.installationFailed", { value0: String(e) }));
      setPhase("ready");
      busy.current = false;
      return;
    }
    busy.current = false;
    await restart();
  };
  return {
    update,
    version,
    phase,
    error,
    open,
    setOpen,
    progress,
    history,
    loadHistory,
    native,
    preview,
    detectingLinuxBundle,
    manual,
    checkNow,
    download,
    install,
    restart,
  };
}
type Updates = ReturnType<typeof useAppUpdate>;

function ReleaseNotes({ body, native }: { body: string; native: boolean }) {
  const html = useMemo(() => renderReleaseNotes(body), [body]);
  const openLink = (event: MouseEvent<HTMLDivElement>) => {
    if (!native) return;
    const target = event.target;
    const anchor = target instanceof Element ? target.closest("a[href]") : null;
    if (!anchor || !event.currentTarget.contains(anchor)) return;
    event.preventDefault();
    const url = externalUrl(anchor.getAttribute("href") || "");
    if (url)
      void invoke("open_mail_link", { url }).catch((error) =>
        toast.error(
          t("update.openReleaseNotesLink", {
            value0: String(error),
          }),
        ),
      );
  };
  return (
    <div
      className="release-notes text-sm leading-relaxed"
      onClick={openLink}
      dangerouslySetInnerHTML={{ __html: html }}
    />
  );
}

function VersionNotes({
  release,
  native,
}: {
  release: ReleaseRecord;
  native: boolean;
}) {
  const date = new Date(release.publishedAt);
  return (
    <Card>
      <CardHeader>
        <CardTitle>v{release.version}</CardTitle>
        <CardDescription>
          {release.name && <span>{release.name}</span>}
          {release.name && !Number.isNaN(date.getTime()) && " · "}
          {!Number.isNaN(date.getTime()) && (
            <time dateTime={release.publishedAt}>
              {date.toLocaleDateString(dateLocale(), {
                year: "numeric",
                month: "long",
                day: "numeric",
              })}
            </time>
          )}
        </CardDescription>
      </CardHeader>
      <CardContent>
        {release.body.trim() ? (
          <ReleaseNotes body={release.body} native={native} />
        ) : (
          <p className="text-sm text-muted-foreground">
            {t("update.noReleaseNotesAvailable")}
          </p>
        )}
      </CardContent>
    </Card>
  );
}
function UpdateHistory({ updates: u }: { updates: Updates }) {
  const next = u.update!;
  const state =
    u.history?.range === releaseRange(next.currentVersion, next.version)
      ? u.history
      : null;
  if (!state || state.phase === "loading")
    return (
      <div role="status" className="flex flex-col gap-3">
        <p className="text-sm text-muted-foreground">
          {t("update.loadingReleaseHistory")}
        </p>
        <Skeleton className="h-24 w-full" />
        <Skeleton className="h-24 w-full" />
      </div>
    );
  if (state.phase === "ready")
    return (
      <div className="flex flex-col gap-6">
        {state.releases.map((release) => (
          <VersionNotes
            key={release.version}
            release={release}
            native={u.native}
          />
        ))}
      </div>
    );
  return (
    <div className="flex flex-col gap-6">
      <Alert>
        <AlertDescription className="flex flex-col gap-3">
          <p>
            {t("update.loadCompleteHistoryTarget")}
            {state.error}
          </p>
          <Button
            variant="outline"
            size="sm"
            className="self-start"
            onClick={() => void u.loadHistory()}
          >
            {t("update.reloadReleaseHistory")}
          </Button>
        </AlertDescription>
      </Alert>
      <VersionNotes
        native={u.native}
        release={{
          version: releaseVersion(next.version),
          name: t("update.targetVersionNotes"),
          body: next.body || "",
          publishedAt: "",
        }}
      />
    </div>
  );
}

export function UpdateIndicator({ updates }: { updates: Updates }) {
  if (!updates.update) return null;
  return (
    <Button
      variant="secondary"
      size="icon-sm"
      aria-label={t("update.newVersionAvailableOpen")}
      title={t("update.anserAvailable", {
        value0: updates.update.version,
      })}
      onClick={() => updates.setOpen(true)}
    >
      <Download />
    </Button>
  );
}
export function UpdateSettings({
  updates,
  children,
}: {
  updates: Updates;
  children?: ReactNode;
}) {
  const checking = updates.phase === "checking";
  return (
    <Card>
      <CardHeader>
        <CardTitle>{t("update.aboutUpdates")}</CardTitle>
        <CardDescription>
          {t("update.updatesPublishedGithubReleases")}
        </CardDescription>
        {updates.version && (
          <CardAction>
            <Badge variant="secondary" className="tabular-nums">
              v{updates.version}
            </Badge>
          </CardAction>
        )}
      </CardHeader>
      <CardContent className="flex flex-col gap-5">
        <div className="flex flex-wrap items-center gap-3">
          <Button
            variant={updates.update ? "outline" : "default"}
            aria-busy={checking}
            disabled={
              !updates.native ||
              updates.detectingLinuxBundle ||
              checking ||
              [
                "downloading",
                "ready",
                "installing",
                "installed",
                "restarting",
              ].includes(updates.phase)
            }
            onClick={() => {
              if (updates.manual) {
                void invoke("open_mail_link", { url: releasePage }).catch(
                  (error) =>
                    toast.error(
                      t("update.openReleasePageFailed", {
                        value0: String(error),
                      }),
                    ),
                );
                return;
              }
              updates.setOpen(true);
              void updates.checkNow();
            }}
          >
            <RefreshCw
              data-icon="inline-start"
              className={checking ? "animate-spin" : undefined}
            />
            <ButtonLabel
              reserve={[t("update.updates"), t("update.checkingUpdates")]}
            >
              {updates.manual
                ? t("update.openReleasePage")
                : checking
                  ? t("update.checkingUpdates")
                  : t("update.updates")}
            </ButtonLabel>
          </Button>
          <Button variant="ghost" asChild>
            <a
              href="https://github.com/ansermail/anser"
              target="_blank"
              rel="noopener noreferrer"
              onClick={(event) => {
                if (!updates.native) return;
                event.preventDefault();
                void invoke("open_mail_link", {
                  url: "https://github.com/ansermail/anser",
                }).catch((error) =>
                  toast.error(
                    t("update.openProjectRepositoryFailed", {
                      value0: String(error),
                    }),
                  ),
                );
              }}
            >
              <Github data-icon="inline-start" />
              {t("update.projectRepository")}
            </a>
          </Button>
          {updates.update && (
            <Button onClick={() => updates.setOpen(true)}>
              {t("update.viewUpdate")}
            </Button>
          )}
        </div>
        {children && (
          <>
            <Separator />
            {children}
          </>
        )}
      </CardContent>
    </Card>
  );
}
export function UpdateDialog({
  updates: u,
  blocked,
}: {
  updates: Updates;
  blocked: boolean;
}) {
  const locked = u.phase === "installing" || u.phase === "restarting";
  const history =
    u.update &&
    u.history?.range === releaseRange(u.update.currentVersion, u.update.version)
      ? u.history
      : null;
  return (
    <Dialog
      open={u.open}
      onOpenChange={(value) => {
        if (!locked) u.setOpen(value);
      }}
    >
      <DialogContent
        className="flex max-h-[80vh] flex-col sm:max-w-2xl"
        showCloseButton={!locked}
        onEscapeKeyDown={(e) => {
          if (locked) e.preventDefault();
        }}
        onInteractOutside={(e) => {
          if (locked) e.preventDefault();
        }}
      >
        <DialogHeader>
          <DialogTitle>{t("update.center")}</DialogTitle>
          <DialogDescription>
            {u.update
              ? `${u.update.currentVersion} → ${u.update.version}${history?.phase === "ready" ? t("update.releases", { value0: history.releases.length }) : t("update.releaseHistory")}`
              : t("update.currentVersion", { value0: u.version || "—" })}
          </DialogDescription>
        </DialogHeader>
        <div
          className="min-h-0 flex-1 overflow-y-auto"
          role="region"
          aria-label={t("update.history.title")}
        >
          {u.update ? (
            <UpdateHistory updates={u} />
          ) : (
            <p className="text-sm leading-relaxed">
              {u.phase === "checking"
                ? t("update.checkingUpdates")
                : u.error
                  ? t("update.informationTemporarilyUnavailable")
                  : t("update.noUpdatesAvailable")}
            </p>
          )}
        </div>
        {u.preview && (
          <Alert>
            <AlertDescription>
              {t("update.preview.installInstructions")}
            </AlertDescription>
          </Alert>
        )}
        {u.error && (
          <Alert variant="destructive">
            <AlertDescription>{u.error}</AlertDescription>
          </Alert>
        )}
        {blocked && (
          <Alert>
            <AlertDescription>
              {t("update.finishComposingCloseEditor")}
            </AlertDescription>
          </Alert>
        )}
        {u.phase === "downloading" && (
          <div className="flex flex-col gap-2" role="status">
            <Progress
              value={u.progress}
              aria-label={t("update.downloadProgress")}
            />
            <p className="text-sm text-muted-foreground">
              {u.progress === null
                ? t("update.downloading")
                : t("update.downloaded", { value0: u.progress })}
            </p>
          </div>
        )}
        {u.phase === "ready" && (
          <p role="status" className="text-sm">
            {t("update.download.ready")}
          </p>
        )}
        {u.phase === "restarting" && (
          <p role="status" className="text-sm">
            {t("update.waitingCurrentMailOperations")}
          </p>
        )}
        <DialogFooter>
          <Button
            variant="outline"
            onClick={() =>
              void invoke("open_mail_link", { url: releasePage }).catch(
                (error) =>
                  toast.error(
                    t("update.openReleasePageFailed", {
                      value0: String(error),
                    }),
                  ),
              )
            }
            disabled={!u.native || locked}
          >
            {t("update.openReleasePage")}
          </Button>
          {u.update && u.phase === "available" && (
            <Button disabled={u.preview} onClick={() => void u.download()}>
              <Download data-icon="inline-start" />
              {t("update.downloadUpdate")}
            </Button>
          )}
          {u.phase === "ready" && (
            <Button
              disabled={blocked || u.preview}
              onClick={() => void u.install()}
            >
              <RotateCw data-icon="inline-start" />
              {t("update.installRestart")}
            </Button>
          )}
          {u.phase === "installed" && (
            <Button disabled={blocked} onClick={() => void u.restart()}>
              {t("update.install.restartAgain")}
            </Button>
          )}
          {locked && (
            <Button disabled>
              {t("update.progress")}
              {u.phase === "installing"
                ? t("update.install")
                : t("update.restart")}
              …
            </Button>
          )}
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
