import { useEffect, useState } from "react";
import { FolderPen, LoaderCircle, Trash2 } from "lucide-react";
import { toast } from "sonner";
import { call } from "@/lib/api";
import type { Account, RemoteFolder } from "@/lib/types";
import { t } from "@/lib/i18n";
import { Alert, AlertDescription } from "./ui/alert";
import { Button } from "./ui/button";
import { Checkbox } from "./ui/checkbox";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";
import { Field, FieldError, FieldGroup, FieldLabel } from "./ui/field";
import { Input } from "./ui/input";
import { Label } from "./ui/label";

export interface RemoteFolderTarget {
  account: Account;
  folder: RemoteFolder;
}

export function RenameRemoteFolderDialog({
  target,
  onClose,
  onRenamed,
}: {
  target: RemoteFolderTarget | null;
  onClose: () => void;
  onRenamed: (
    accountId: string,
    folders: RemoteFolder[],
    previousFolder: RemoteFolder,
  ) => void;
}) {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);
  const unchanged = name.trim() === (target?.folder.displayName || "");

  useEffect(() => {
    if (!target) return;
    setName(target.folder.displayName);
    setError("");
    setSaving(false);
  }, [target?.account.id, target?.folder.name]);

  async function rename() {
    if (!target || saving) return;
    const trimmed = name.trim();
    if (!trimmed) {
      setError(t("account.createRemoteFolderNameRequired"));
      return;
    }
    if (unchanged) {
      setError(t("account.remoteFolderNameUnchanged"));
      return;
    }
    setSaving(true);
    setError("");
    try {
      const folders = await call<RemoteFolder[]>("rename_remote_folder", {
        id: target.account.id,
        folder: target.folder.name,
        name: trimmed,
      });
      onRenamed(target.account.id, folders, target.folder);
      toast.success(
        t("account.remoteFolderRenamed", {
          value0: target.folder.displayName,
          value1: trimmed,
        }),
      );
      onClose();
    } catch (cause) {
      setError(String(cause));
    } finally {
      setSaving(false);
    }
  }

  return (
    <Dialog open={!!target} onOpenChange={(open) => !open && onClose()}>
      <DialogContent
        className="sm:max-w-[460px]"
        showCloseButton={!saving}
        onEscapeKeyDown={(event) => {
          if (saving) event.preventDefault();
        }}
        onInteractOutside={(event) => {
          if (saving) event.preventDefault();
        }}
      >
        <DialogHeader>
          <div className="dialog-symbol">
            <FolderPen size={22} />
          </div>
          <DialogTitle>{t("account.renameRemoteFolder")}</DialogTitle>
          <DialogDescription>
            {t("account.renameRemoteFolderDescription", {
              value0: target?.account.email || "",
              value1: target?.folder.displayName || "",
            })}
          </DialogDescription>
        </DialogHeader>
        <form
          className="flex flex-col gap-5"
          onSubmit={(event) => {
            event.preventDefault();
            void rename();
          }}
        >
          <FieldGroup>
            <Field data-invalid={!!error || undefined}>
              <FieldLabel htmlFor="rename-remote-folder-name">
                {t("account.remoteFolderName")}
              </FieldLabel>
              <Input
                id="rename-remote-folder-name"
                autoFocus
                maxLength={120}
                value={name}
                disabled={saving}
                aria-invalid={!!error || undefined}
                onFocus={(event) => event.currentTarget.select()}
                onChange={(event) => {
                  setName(event.target.value);
                  setError("");
                }}
              />
              {error && <FieldError>{error}</FieldError>}
            </Field>
          </FieldGroup>
          <DialogFooter>
            <Button
              type="button"
              variant="outline"
              disabled={saving}
              onClick={onClose}
            >
              {t("common.cancel")}
            </Button>
            <Button type="submit" disabled={saving || !name.trim()}>
              {saving ? (
                <LoaderCircle
                  className="animate-spin"
                  data-icon="inline-start"
                />
              ) : (
                <FolderPen data-icon="inline-start" />
              )}
              {saving
                ? t("account.renamingRemoteFolder")
                : t("account.renameRemoteFolder")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}

export function DeleteRemoteFolderDialog({
  target,
  onClose,
  onDeleted,
}: {
  target: RemoteFolderTarget | null;
  onClose: () => void;
  onDeleted: (
    accountId: string,
    folders: RemoteFolder[],
    deletedFolder: RemoteFolder,
  ) => void;
}) {
  const [confirmed, setConfirmed] = useState(false);
  const [error, setError] = useState("");
  const [deleting, setDeleting] = useState(false);

  useEffect(() => {
    if (!target) return;
    setConfirmed(false);
    setError("");
    setDeleting(false);
  }, [target?.account.id, target?.folder.name]);

  async function remove() {
    if (!target || !confirmed || deleting) return;
    setDeleting(true);
    setError("");
    try {
      const folders = await call<RemoteFolder[]>("delete_remote_folder", {
        id: target.account.id,
        folder: target.folder.name,
      });
      onDeleted(target.account.id, folders, target.folder);
      toast.success(
        t("account.remoteFolderDeleted", {
          value0: target.folder.displayName,
        }),
      );
      onClose();
    } catch (cause) {
      setError(String(cause));
      setConfirmed(false);
    } finally {
      setDeleting(false);
    }
  }

  return (
    <Dialog
      open={!!target}
      onOpenChange={(open) => {
        if (!open && !deleting) onClose();
      }}
    >
      <DialogContent
        className="sm:max-w-[500px]"
        showCloseButton={!deleting}
        onEscapeKeyDown={(event) => {
          if (deleting) event.preventDefault();
        }}
        onPointerDownOutside={(event) => {
          if (deleting) event.preventDefault();
        }}
      >
        <DialogHeader>
          <div className="dialog-symbol">
            <Trash2 size={22} />
          </div>
          <DialogTitle>{t("account.deleteRemoteFolder")}</DialogTitle>
          <DialogDescription>
            {t("account.deleteRemoteFolderDescription", {
              value0: target?.account.email || "",
              value1: target?.folder.displayName || "",
            })}
          </DialogDescription>
        </DialogHeader>
        <Alert variant="destructive">
          <AlertDescription>
            {t("account.deleteRemoteFolderWarning")}
          </AlertDescription>
        </Alert>
        <div className="flex items-start gap-2">
          <Checkbox
            id="delete-remote-folder-confirm"
            checked={confirmed}
            disabled={deleting}
            onCheckedChange={(value) => setConfirmed(value === true)}
          />
          <Label htmlFor="delete-remote-folder-confirm">
            {t("account.deleteRemoteFolderConfirm")}
          </Label>
        </div>
        {error && <FieldError>{error}</FieldError>}
        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            disabled={deleting}
            onClick={onClose}
          >
            {t("common.cancel")}
          </Button>
          <Button
            type="button"
            variant="destructive"
            disabled={deleting || !confirmed}
            onClick={() => void remove()}
          >
            {deleting ? (
              <LoaderCircle className="animate-spin" data-icon="inline-start" />
            ) : (
              <Trash2 data-icon="inline-start" />
            )}
            {deleting
              ? t("account.deletingRemoteFolder")
              : t("account.deleteRemoteFolder")}
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
