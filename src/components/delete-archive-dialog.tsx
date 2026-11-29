import { t } from "@/lib/i18n";
import { useEffect, useState } from "react";
import { LoaderCircle, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { call, isDemo } from "@/lib/api";
import { formatSize } from "@/lib/providers";
import { Button, ButtonLabel } from "./ui/button";
import { Checkbox } from "./ui/checkbox";
import { Label } from "./ui/label";
import { Skeleton } from "./ui/skeleton";
import { Alert, AlertDescription } from "./ui/alert";
import { SelectField, SelectOption } from "./ui/select-field";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogTitle,
  DialogDescription,
  DialogFooter,
} from "./ui/dialog";

export interface ArchiveDeletionPreview {
  count: number;
  bytes: number;
  offlineOnly: number;
  reviewToken: string;
  accounts: { accountId: string; name: string; email: string; count: number }[];
}
export function DeleteArchiveDialog({ onDeleted }: { onDeleted: () => void }) {
  const [open, setOpen] = useState(false);
  const [accountId, setAccountId] = useState("");
  const [preview, setPreview] = useState<ArchiveDeletionPreview | null>(null);
  const [accounts, setAccounts] = useState<ArchiveDeletionPreview["accounts"]>(
    [],
  );
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  const [stopSaving, setStopSaving] = useState(true);
  const [confirmed, setConfirmed] = useState(false);
  const [revision, setRevision] = useState(0);
  useEffect(() => {
    if (!open) return;
    let live = true;
    setPreview(null);
    setConfirmed(false);
    setError("");
    void call<ArchiveDeletionPreview>("archive_deletion_preview", { accountId })
      .then((value) => {
        if (!live) return;
        setPreview(value);
        if (!accountId) setAccounts(value.accounts);
      })
      .catch((e) => {
        if (live) setError(String(e));
      });
    return () => {
      live = false;
    };
  }, [open, accountId, revision]);
  async function remove() {
    if (!preview || !confirmed || busy || !preview.count) return;
    setBusy(true);
    setError("");
    try {
      const result = await call<{
        deleted: number;
        freedBytes: number;
        cleanupPending: boolean;
      }>("delete_local_archives", {
        accountId,
        stopSaving,
        expectedCount: preview.count,
        expectedToken: preview.reviewToken,
      });
      setOpen(false);
      onDeleted();
      toast.success(
        result.freedBytes
          ? t("archive.delete.deletedArchivedMessagesFreed", {
              value0: isDemo()
                ? t("archive.delete.demo")
                : t("archive.delete.local"),
              value1: result.deleted,
              value2: formatSize(result.freedBytes),
            })
          : t("archive.delete.deletedArchivedMessages", {
              value0: isDemo()
                ? t("archive.delete.demo")
                : t("archive.delete.local"),
              value1: result.deleted,
              value2: "",
            }),
      );
      if (result.cleanupPending)
        toast.warning(t("account.remove.fileCleanupIncompleteContinue"));
    } catch (e) {
      setError(String(e));
      setConfirmed(false);
    } finally {
      setBusy(false);
    }
  }
  return (
    <>
      <Button
        variant="outline"
        className="border-destructive/40 text-destructive hover:bg-destructive/10 hover:text-destructive"
        onClick={() => {
          setAccountId("");
          setStopSaving(true);
          setOpen(true);
        }}
      >
        <Trash2 size={15} />
        {t("archive.delete.localArchives")}
      </Button>
      <Dialog
        open={open}
        onOpenChange={(value) => {
          if (!busy) setOpen(value);
        }}
      >
        <DialogContent
          showCloseButton={!busy}
          onEscapeKeyDown={(e) => {
            if (busy) e.preventDefault();
          }}
          onPointerDownOutside={(e) => {
            if (busy) e.preventDefault();
          }}
        >
          <DialogHeader>
            <DialogTitle>{t("archive.delete.localArchives")}</DialogTitle>
            <DialogDescription>
              {t("archive.delete.removeLocallySavedMessage")}
            </DialogDescription>
          </DialogHeader>
          <div className="grid gap-2">
            <Label htmlFor="archive-delete-scope">
              {t("archive.delete.deletionScope")}
            </Label>
            <SelectField
              id="archive-delete-scope"
              aria-label={t("archive.delete.deletionScope")}
              value={accountId}
              onValueChange={setAccountId}
              disabled={busy || !preview}
            >
              <SelectOption value="">{t("common.accounts")}</SelectOption>
              {accounts.map((a) => (
                <SelectOption key={a.accountId} value={a.accountId}>
                  {t("archive.delete.messages", {
                    value0: a.name,
                    value1: a.email,
                    value2: a.count,
                  })}
                </SelectOption>
              ))}
            </SelectField>
          </div>
          {!preview && !error && <Skeleton className="h-16 w-full" />}
          {preview && (
            <div className="flex flex-col gap-2 text-sm">
              <p className="tabular-nums">
                {t("archive.delete.localArchivesOriginalSize", {
                  value0: preview.count,
                  value1: formatSize(preview.bytes),
                })}
              </p>
              <p className="text-muted-foreground">
                {t("archive.delete.messagesServerSourceRemain")}
              </p>
              {preview.offlineOnly > 0 && (
                <Alert variant="destructive">
                  <AlertDescription className="tabular-nums">
                    {preview.offlineOnly}{" "}
                    {t("archive.delete.messagesNoAvailableServer")}
                  </AlertDescription>
                </Alert>
              )}
              <p className="text-muted-foreground">
                {t("account.remove.sendHistoryDraftsExported")}
              </p>
            </div>
          )}
          <div className="flex items-start gap-2">
            <Checkbox
              id="archive-stop-saving"
              checked={stopSaving}
              onCheckedChange={(value) => setStopSaving(value === true)}
              disabled={busy}
            />
            <Label htmlFor="archive-stop-saving">
              {t("archive.delete.disableFutureAutomaticLocal")}
            </Label>
          </div>
          {!stopSaving && (
            <p className="text-sm text-muted-foreground">
              {t("archive.delete.accountsLocalSavingEnabled")}
            </p>
          )}
          <div className="flex items-start gap-2">
            <Checkbox
              id="archive-delete-confirm"
              checked={confirmed}
              disabled={busy || !preview?.count}
              onCheckedChange={(value) => setConfirmed(value === true)}
            />
            <Label htmlFor="archive-delete-confirm">
              {t("archive.delete.iConfirmDeletionSelected")}
            </Label>
          </div>
          {error && (
            <Alert variant="destructive">
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          )}
          {isDemo() && (
            <p className="text-sm text-muted-foreground">
              {t("archive.delete.demoModeClearsSample")}
            </p>
          )}
          <DialogFooter>
            {error && (
              <Button
                variant="outline"
                disabled={busy}
                onClick={() => setRevision((v) => v + 1)}
              >
                {t("account.remove.reviewScope")}
              </Button>
            )}
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => setOpen(false)}
            >
              {t("common.cancel")}
            </Button>
            <Button
              variant="destructive"
              aria-busy={busy || undefined}
              disabled={busy || !preview?.count || !confirmed}
              onClick={() => void remove()}
            >
              <ButtonLabel
                reserve={[
                  t("archive.delete.deleting"),
                  t("archive.delete.confirmDeletion"),
                ]}
                reserveIcon
                icon={
                  busy ? (
                    <LoaderCircle size={15} className="animate-spin" />
                  ) : undefined
                }
              >
                {busy
                  ? t("archive.delete.deleting")
                  : t("archive.delete.confirmDeletion")}
              </ButtonLabel>
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
