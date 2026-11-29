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
        toast.warning(
          t("File cleanup is incomplete and will continue after relaunch"),
        );
      toast.success(
        deleteArchives && result.deleted
          ? t("Removed {value0} and deleted {value1} local archives", {
              value0: account.email,
              value1: result.deleted,
            })
          : t("Removed {value0}; local archives were kept", {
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
          <DialogTitle>{t("Remove account?")}</DialogTitle>
          <DialogDescription>
            {t(
              "Removing {value0} stops mail checks. Full local archives remain; unarchived list entries are removed.",
              { value0: account?.email ?? "" },
            )}
          </DialogDescription>
        </DialogHeader>

        {!preview && !error && <Skeleton className="h-20 w-full" />}
        {preview && (
          <div className="flex flex-col gap-2 text-sm">
            <p className="tabular-nums">
              {t("{value0} local archives · {value1}", {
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
                {t("Also delete this account's local archives")}
              </Label>
            </div>
            {deleteArchives && (
              <Alert variant="destructive">
                <AlertDescription>
                  {t(
                    "Server messages are not deleted. {value0} messages without an available server source will be permanently removed.",
                    { value0: preview.offlineOnly },
                  )}
                </AlertDescription>
              </Alert>
            )}
            <p className="text-muted-foreground">
              {t(
                "Send history, drafts and exported backups are kept separately.",
              )}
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
                ? "I confirm removal and deletion of the reviewed local archives"
                : "I confirm removal of this account",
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
              {t("Review scope again")}
            </Button>
          )}
          <Button variant="outline" disabled={busy} onClick={onRemoved}>
            {t("Cancel")}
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
              reserve={[t("Removing…"), t("Remove account")]}
              reserveIcon
              icon={
                busy ? (
                  <LoaderCircle size={15} className="animate-spin" />
                ) : undefined
              }
            >
              {busy ? t("Removing…") : t("Remove account")}
            </ButtonLabel>
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
