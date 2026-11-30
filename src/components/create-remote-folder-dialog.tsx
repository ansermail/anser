import { useEffect, useState } from "react";
import { FolderPlus, LoaderCircle } from "lucide-react";
import { toast } from "sonner";
import { call } from "@/lib/api";
import type { Account, RemoteFolder } from "@/lib/types";
import { t } from "@/lib/i18n";
import { Button } from "./ui/button";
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

export function CreateRemoteFolderDialog({
  account,
  onClose,
  onCreated,
}: {
  account: Account | null;
  onClose: () => void;
  onCreated: (folders: RemoteFolder[]) => void;
}) {
  const [name, setName] = useState("");
  const [error, setError] = useState("");
  const [saving, setSaving] = useState(false);

  useEffect(() => {
    if (!account) return;
    setName("");
    setError("");
    setSaving(false);
  }, [account?.id]);

  async function create() {
    if (!account || saving) return;
    const trimmed = name.trim();
    if (!trimmed) {
      setError(t("account.createRemoteFolderNameRequired"));
      return;
    }
    setSaving(true);
    setError("");
    try {
      const folders = await call<RemoteFolder[]>("create_remote_folder", {
        id: account.id,
        name: trimmed,
      });
      onCreated(folders);
      toast.success(
        t("account.remoteFolderCreated", {
          value0: trimmed,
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
    <Dialog open={!!account} onOpenChange={(open) => !open && onClose()}>
      <DialogContent
        className="sm:max-w-[460px]"
        onInteractOutside={(event) => saving && event.preventDefault()}
      >
        <DialogHeader>
          <div className="dialog-symbol">
            <FolderPlus size={22} />
          </div>
          <DialogTitle>{t("account.createRemoteFolder")}</DialogTitle>
          <DialogDescription>
            {t("account.createRemoteFolderDescription", {
              value0: account?.email || "",
            })}
          </DialogDescription>
        </DialogHeader>
        <form
          className="flex flex-col gap-5"
          onSubmit={(event) => {
            event.preventDefault();
            void create();
          }}
        >
          <FieldGroup>
            <Field data-invalid={!!error || undefined}>
              <FieldLabel htmlFor="remote-folder-name">
                {t("account.remoteFolderName")}
              </FieldLabel>
              <Input
                id="remote-folder-name"
                autoFocus
                maxLength={120}
                value={name}
                disabled={saving}
                aria-invalid={!!error || undefined}
                placeholder={t("account.remoteFolderNameExample")}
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
                <FolderPlus data-icon="inline-start" />
              )}
              {saving
                ? t("account.creatingRemoteFolder")
                : t("account.createRemoteFolder")}
            </Button>
          </DialogFooter>
        </form>
      </DialogContent>
    </Dialog>
  );
}
