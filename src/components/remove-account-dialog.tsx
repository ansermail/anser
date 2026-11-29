import { useEffect, useState } from "react";
import { LoaderCircle, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { t } from "@/lib/i18n";
import { call } from "@/lib/api";
import { formatSize } from "@/lib/providers";
import type { Account } from "@/lib/types";
import { Button, ButtonLabel } from "./ui/button";
import { Checkbox } from "./ui/checkbox";
import { Label } from "./ui/label";
import { Skeleton } from "./ui/skeleton";
import { Alert, AlertDescription } from "./ui/alert";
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

export function RemoveAccountDialog({
  account,
  onRemoved,
}: {
  account: Account | null;
  onRemoved: () => void;
}) {
  const [deleteArchives, setDeleteArchives] = useState(false);
  const [preview, setPreview] = useState<ArchiveDeletionPreview | null>(null);
  const [confirmed, setConfirmed] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [revision, setRevision] = useState(0);

  useEffect(() => {
    setDeleteArchives(false);
    setPreview(null);
    setConfirmed(false);
    setError("");
    if (!account) return;
    let live = true;
    void call<ArchiveDeletionPreview>("archive_deletion_preview", {
      accountId: account.id,
    })
      .then((value) => {
        if (live) setPreview(value);
      })
      .catch((e) => {
        if (live) setError(String(e));
      });
    return () => {
      live = false;
    };
  }, [account, revision]);

  async function remove() {
    if (!account || busy || !confirmed) return;
    setBusy(true);
    setError("");
    try {
      const result = await call<{
        deleted: number;
        freedBytes: number;
        cleanupPending: boolean;
      }>("account_action", {
        id: account.id,
        remove: true,
        deleteArchives,
        expectedCount: deleteArchives ? (preview?.count ?? 0) : 0,
        expectedToken: deleteArchives ? (preview?.reviewToken ?? "") : "",
      });
      if (result.cleanupPending)
        toast.warning(t("account.remove.fileCleanupIncompleteContinue"));
      toast.success(
        deleteArchives && result.deleted
          ? t("account.remove.removedDeletedLocalArchives", {
              value0: account.email,
              value1: result.deleted,
            })
          : t("account.remove.removedLocalArchivesWere", {
              value0: account.email,
            }),
      );
      onRemoved();
    } catch (e) {
      setError(String(e));
      setConfirmed(false);
    } finally {
      setBusy(false);
    }
  }

  return (
    <Dialog
      open={!!account}
      onOpenChange={(open) => {
        if (!busy && !open) onRemoved();
      }}
    >
      <DialogContent
        showCloseButton={!busy}
        onEscapeKeyDown={(event) => {
          if (busy) event.preventDefault();
        }}
        onPointerDownOutside={(event) => {
          if (busy) event.preventDefault();
        }}
      >
        <DialogHeader>
          <DialogTitle>{t("account.remove.account")}</DialogTitle>
          <DialogDescription>
            {t("account.remove.removingStopsMailChecks", {
              value0: account?.email ?? "",
            })}
          </DialogDescription>
        </DialogHeader>

        {!preview && !error && <Skeleton className="h-20 w-full" />}
        {preview && (
          <div className="flex flex-col gap-2 text-sm">
            <p className="tabular-nums">
              {t("account.remove.localArchives", {
                value0: preview.count,
                value1: formatSize(preview.bytes),
              })}
            </p>
            <div className="flex items-start gap-2">
              <Checkbox
                id="remove-account-delete-archives"
                checked={deleteArchives}
                onCheckedChange={(value) => {
                  setDeleteArchives(value === true);
                  setConfirmed(false);
                }}
                disabled={busy || !preview.count}
              />
              <Label htmlFor="remove-account-delete-archives">
                {t("account.remove.deleteAccountLocalArchives")}
              </Label>
            </div>
            {deleteArchives && (
              <Alert variant="destructive">
                <AlertDescription>
                  {t("account.remove.serverMessagesNotDeleted", {
                    value0: preview.offlineOnly,
                  })}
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
            id="remove-account-confirm"
            checked={confirmed}
            onCheckedChange={(value) => setConfirmed(value === true)}
            disabled={busy || !!error}
          />
          <Label htmlFor="remove-account-confirm">
            {t(
              deleteArchives
                ? "account.remove.iConfirmRemovalDeletion"
                : "account.remove.iConfirmRemovalAccount",
            )}
          </Label>
        </div>
        {error && (
          <Alert variant="destructive">
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}
        <DialogFooter>
          {error && deleteArchives && (
            <Button
              variant="outline"
              disabled={busy}
              onClick={() => setRevision((value) => value + 1)}
            >
              {t("account.remove.reviewScope")}
            </Button>
          )}
          <Button variant="outline" disabled={busy} onClick={onRemoved}>
            {t("common.cancel")}
          </Button>
          <Button
            variant="destructive"
            aria-busy={busy || undefined}
            disabled={
              busy ||
              !confirmed ||
              !!error ||
              (deleteArchives && (!preview?.count || !preview.reviewToken))
            }
            onClick={() => void remove()}
          >
            <ButtonLabel
              reserve={[
                t("account.remove.removing"),
                t("account.remove.removeAccount"),
              ]}
              reserveIcon
              icon={
                busy ? (
                  <LoaderCircle size={15} className="animate-spin" />
                ) : undefined
              }
            >
              {busy
                ? t("account.remove.removing")
                : t("account.remove.removeAccount")}
            </ButtonLabel>
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
