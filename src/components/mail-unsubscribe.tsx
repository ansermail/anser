import { useEffect, useState } from "react";
import { ExternalLink, LoaderCircle, MailX } from "lucide-react";
import { toast } from "sonner";
import { t } from "@/lib/i18n";
import {
  getUnsubscribeInfo,
  unsubscribeMail,
  type UnsubscribeInfo,
} from "@/lib/api";
import { Button } from "./ui/button";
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
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "./ui/dialog";
import {
  Collapsible,
  CollapsibleContent,
  CollapsibleTrigger,
} from "./ui/collapsible";
import { Alert, AlertDescription } from "./ui/alert";

// RFC 2369 / RFC 8058 mailing-list unsubscribe. One-click asks for an
// explicit confirmation naming the target host before any external request;
// manual HTTPS only offers the browser link and mailto only prefills a draft
// the user sends themselves. The original MIME archive is never modified.
export function MailUnsubscribe({
  mailId,
  onOpenLink,
  onComposeUnsubscribe,
}: {
  mailId: string;
  onOpenLink: (url: string) => void;
  onComposeUnsubscribe: (mailto: string) => void;
}) {
  const [info, setInfo] = useState<UnsubscribeInfo | null>(null);
  const [confirmOpen, setConfirmOpen] = useState(false);
  const [manualOpen, setManualOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => {
    let live = true;
    setInfo(null);
    setError("");
    setConfirmOpen(false);
    setManualOpen(false);
    getUnsubscribeInfo(mailId)
      .then((value) => {
        if (live) setInfo(value);
      })
      .catch(() => {
        if (live) setInfo(null);
      });
    return () => {
      live = false;
    };
  }, [mailId]);
  const httpsUrl = info?.httpsUrl || "";
  const mailto = info?.mailto || "";
  if (!httpsUrl && !mailto) return null;
  const oneClick = Boolean(info?.oneClick && httpsUrl);
  let host = httpsUrl;
  try {
    host = new URL(httpsUrl).host;
  } catch {
    // Keep the raw value when the URL cannot be parsed for display.
  }
  async function execute() {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      const outcome = await unsubscribeMail(mailId);
      setConfirmOpen(false);
      if (outcome.status === "unsubscribed")
        toast.success(t("reader.unsubscribe.success"));
      else if (outcome.status === "manual") setManualOpen(true);
      else onComposeUnsubscribe(outcome.mailto || mailto);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  function activate() {
    if (oneClick) {
      setError("");
      setConfirmOpen(true);
    } else if (httpsUrl) setManualOpen(true);
    else onComposeUnsubscribe(mailto);
  }
  return (
    <>
      <Button
        variant="ghost"
        size="sm"
        aria-label={t("reader.unsubscribe")}
        onClick={activate}
      >
        <MailX size={15} />
        <span className="action-label">{t("reader.unsubscribe")}</span>
      </Button>
      <AlertDialog
        open={confirmOpen}
        onOpenChange={(open) => {
          if (!busy) setConfirmOpen(open);
        }}
      >
        <AlertDialogContent>
          <AlertDialogHeader>
            <AlertDialogTitle>
              {t("reader.unsubscribe.confirmTitle")}
            </AlertDialogTitle>
            <AlertDialogDescription>
              {t("reader.unsubscribe.confirmHost", { value0: host })}{" "}
              {t("reader.unsubscribe.confirmWarning")}
            </AlertDialogDescription>
          </AlertDialogHeader>
          <Collapsible>
            <CollapsibleTrigger asChild>
              <Button variant="link" size="sm" className="px-0">
                {t("reader.unsubscribe.showFullUrl")}
              </Button>
            </CollapsibleTrigger>
            <CollapsibleContent className="break-all text-sm text-muted-foreground">
              {httpsUrl}
            </CollapsibleContent>
          </Collapsible>
          {error && (
            <Alert variant="destructive">
              <AlertDescription>{error}</AlertDescription>
            </Alert>
          )}
          <AlertDialogFooter>
            <AlertDialogCancel disabled={busy}>
              {t("common.cancel")}
            </AlertDialogCancel>
            <AlertDialogAction
              aria-busy={busy}
              disabled={busy}
              onClick={(event) => {
                event.preventDefault();
                void execute();
              }}
            >
              {busy && <LoaderCircle size={14} className="animate-spin" />}
              {t("reader.unsubscribe.confirmAction")}
            </AlertDialogAction>
          </AlertDialogFooter>
        </AlertDialogContent>
      </AlertDialog>
      <Dialog open={manualOpen} onOpenChange={setManualOpen}>
        <DialogContent>
          <DialogHeader>
            <DialogTitle>{t("reader.unsubscribe.manualTitle")}</DialogTitle>
            <DialogDescription>
              {t("reader.unsubscribe.manualDesc")}
            </DialogDescription>
          </DialogHeader>
          <p className="break-all text-sm">{httpsUrl}</p>
          <DialogFooter>
            <Button variant="outline" onClick={() => setManualOpen(false)}>
              {t("common.cancel")}
            </Button>
            <Button
              onClick={() => {
                setManualOpen(false);
                onOpenLink(httpsUrl);
              }}
            >
              <ExternalLink size={14} />
              {t("reader.unsubscribe.openBrowser")}
            </Button>
          </DialogFooter>
        </DialogContent>
      </Dialog>
    </>
  );
}
