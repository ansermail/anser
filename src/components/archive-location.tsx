import { TaskRefreshButton } from "./task-panel-header";
import { useSettingsTabActive } from "./settings-layout";
import { t } from "@/lib/i18n";
import { useEffect, useRef, useState, type ReactNode } from "react";
import { FolderOpen, HardDrive } from "lucide-react";
import { toast } from "sonner";
import { call, native, isDemo } from "@/lib/api";
import { useConfirmation } from "@/hooks/use-confirmation";
import { Button } from "./ui/button";
import { Separator } from "./ui/separator";
import { Alert, AlertDescription } from "./ui/alert";
import { Progress } from "./ui/progress";
import { ArchivePath } from "./archive-path";
export interface ArchiveLocationStatus {
  path: string;
  defaultPath: string;
  available: boolean;
  error: string;
  external: boolean;
  cleanupPending: boolean;
  migrating: boolean;
  completed: number;
  total: number;
}
export function ArchiveLocation({
  onChanged,
  initialPath,
  children,
}: {
  onChanged: () => void;
  initialPath?: string;
  children?: ReactNode;
}) {
  const tabActive = useSettingsTabActive();
  const [status, setStatus] = useState<ArchiveLocationStatus | null>(null),
    [busy, setBusy] = useState(false),
    [error, setError] = useState("");
  const { askConfirmation, confirmationDialog } = useConfirmation();
  const live = useRef(true),
    request = useRef(false),
    loading = useRef(false);
  async function reload() {
    if (loading.current) return;
    loading.current = true;
    try {
      const value = await call<ArchiveLocationStatus>("archive_location");
      if (live.current) {
        setStatus(value);
      }
    } catch (e) {
      if (live.current) setError(String(e));
    } finally {
      loading.current = false;
    }
  }
  useEffect(() => {
    live.current = true;
    return () => {
      live.current = false;
    };
  }, []);
  useEffect(() => {
    if (!tabActive) return;
    void reload();
    const timer = setInterval(() => void reload(), 2000);
    return () => {
      clearInterval(timer);
    };
  }, [tabActive]);
  async function move(parent: string) {
    if (request.current || !native || isDemo()) return;
    if (
      !(await askConfirmation({
        title: t("archive.location.moveLocalArchives"),
        description: t("archive.location.originalMessagesAttachmentsMove", {
          value0: parent
            ? `${parent}/Anser-Archive/archive`
            : status?.defaultPath,
        }),
        action: t("archive.location.startMigration"),
      }))
    )
      return;
    request.current = true;
    setBusy(true);
    setError("");
    try {
      const result = await call<ArchiveLocationStatus>(
        "move_archive_location",
        { parent },
      );
      if (live.current) {
        setStatus(result);
        onChanged();
        toast.success(t("archive.location.migrationComplete"));
      }
    } catch (e) {
      if (live.current) {
        setError(String(e));
        await reload();
        onChanged();
      }
    } finally {
      request.current = false;
      if (live.current) setBusy(false);
    }
  }
  async function select() {
    if (!native || isDemo() || request.current) return;
    const { open } = await import("@tauri-apps/plugin-dialog");
    const selected = await open({
      directory: true,
      multiple: false,
      title: t("archive.location.selectArchiveDiskFolder"),
    });
    if (typeof selected === "string") await move(selected);
  }
  async function cleanup() {
    if (request.current) return;
    request.current = true;
    setBusy(true);
    setError("");
    try {
      const value = await call<ArchiveLocationStatus>(
        "cleanup_archive_migration",
      );
      if (live.current) setStatus(value);
    } catch (e) {
      if (live.current) setError(String(e));
    } finally {
      request.current = false;
      if (live.current) setBusy(false);
    }
  }
  return (
    <>
      <div
        className="flex flex-col gap-4"
        role="group"
        aria-label={t("archive.location.archiveManagement")}
      >
        {children && (
          <div className="storage-actions flex-wrap">{children}</div>
        )}
        <Separator />
        <div className="settings-archive-location">
          <div className="min-w-0">
            <h4>{t("archive.location.storageLocation")}</h4>
            <div className="min-w-0 text-xs text-muted-foreground">
              {status ? (
                <ArchivePath
                  path={status.path}
                  defaultPath={status.defaultPath}
                />
              ) : error && initialPath ? (
                <ArchivePath path={initialPath} />
              ) : (
                t("archive.location.readingArchiveLocation")
              )}
            </div>
          </div>
          <div className="storage-actions flex-wrap">
            <Button
              variant="outline"
              disabled={
                !native ||
                isDemo() ||
                busy ||
                !!status?.migrating ||
                !status?.available
              }
              onClick={() => void select()}
            >
              <HardDrive data-icon="inline-start" />
              {t("archive.location.changeArchiveLocation")}
            </Button>
            {status?.external && (
              <Button
                variant="outline"
                disabled={busy || status.migrating || !status.available}
                onClick={() => void move("")}
              >
                {t("archive.location.restoreDefaultLocation")}
              </Button>
            )}
            <Button
              variant="ghost"
              disabled={!status?.available}
              onClick={() =>
                void call("open_data_folder").catch((e) =>
                  toast.error(String(e)),
                )
              }
            >
              <FolderOpen data-icon="inline-start" />
              {t("archive.location.openStorageLocation")}
            </Button>
            <TaskRefreshButton
              iconOnly
              label={t("archive.location.refreshArchiveLocation")}
              onRefresh={reload}
            />
          </div>
        </div>
        {(error || status?.error) && (
          <Alert variant="destructive">
            <AlertDescription>{error || status?.error}</AlertDescription>
          </Alert>
        )}
        {status?.external && (
          <p className="text-sm text-muted-foreground">
            {t("archive.location.keepArchiveDiskConnected")}
          </p>
        )}
        {(busy || status?.migrating) && (
          <div className="flex flex-col gap-2">
            <Progress
              value={
                status?.total ? (status.completed / status.total) * 100 : null
              }
            />
            <p className="text-sm text-muted-foreground">
              {t("archive.location.migratingVerifying")}
              {status?.completed || 0} / {status?.total || 0}{" "}
              {t("archive.location.originalsLocationSwitchesComplete")}
            </p>
          </div>
        )}
        {status?.cleanupPending && (
          <Alert>
            <AlertDescription>
              {t("archive.location.newLocationHoldsOriginals")}
              <Button
                variant="outline"
                size="sm"
                disabled={busy || status.migrating}
                onClick={() => void cleanup()}
              >
                {t("archive.location.continueCleanupOldLocation")}
              </Button>
            </AlertDescription>
          </Alert>
        )}
        {(!native || isDemo()) && (
          <p className="text-sm text-muted-foreground">
            {t("archive.location.webPreviewsSampleMailboxes")}
          </p>
        )}
      </div>
      {confirmationDialog}
    </>
  );
}
