import { useEffect, useRef, useState } from "react";
import { RefreshCw } from "lucide-react";
import { toast } from "sonner";
import { call, isDemo, native } from "@/lib/api";
import { t } from "@/lib/i18n";
import { isWindows } from "@/lib/platform";
import {
  Card,
  CardHeader,
  CardTitle,
  CardDescription,
  CardAction,
  CardContent,
} from "./ui/card";
import { Button, ButtonLabel } from "./ui/button";
import { Badge } from "./ui/badge";
import { Label } from "./ui/label";
import { Switch } from "./ui/switch";
import { Separator } from "./ui/separator";
import { Alert, AlertDescription } from "./ui/alert";

type Association = {
  extension: string;
  currentName: string;
  currentId: string;
  isDefault: boolean;
};
type Associations = { supported: boolean; busy: boolean; items: Association[] };
type DefaultMailClient = {
  supported: boolean;
  busy: boolean;
  currentName: string;
  currentId: string;
  isDefault: boolean;
};
function errorText(error: unknown) {
  const code = error instanceof Error ? error.message : String(error);
  switch (code) {
    case "associationDenied":
      return t("file.association.macosNotCompleteChange");
    case "associationBusy":
    case "associationPending":
      return t("file.association.macosStillProcessingChange");
    case "associationNoPrevious":
      return t("file.association.noPreviousDefaultApplication");
    case "associationApplicationChanged":
      return t("file.association.selectedApplicationNoLonger");
    default:
      return t("file.association.readChangeDefaultApplication");
  }
}
export function FileAssociations() {
  const enabled = native && !isDemo();
  const windows = isWindows();
  const [data, setData] = useState<Associations>({
    supported: enabled,
    busy: false,
    items: [],
  });
  const [mailClient, setMailClient] = useState<DefaultMailClient>({
    supported: enabled && !windows,
    busy: false,
    currentName: "",
    currentId: "",
    isDefault: false,
  });
  const [busy, setBusy] = useState(false),
    [refreshing, setRefreshing] = useState(false),
    [mailClientBusy, setMailClientBusy] = useState(false),
    [error, setError] = useState("");
  const live = useRef(false),
    ticket = useRef(0),
    pending = useRef(false);
  async function read() {
    const request = ++ticket.current;
    const [next, client] = await Promise.all([
      call<Associations>("get_file_associations"),
      call<DefaultMailClient>("get_default_mail_client"),
    ]);
    if (live.current && request === ticket.current) {
      setData(next);
      setMailClient(client);
    }
    return { associations: next, mailClient: client };
  }
  useEffect(() => {
    live.current = true;
    if (enabled)
      void read().catch((e) => {
        if (live.current) setError(errorText(e));
      });
    const focus = () => {
      if (enabled && !pending.current) void read().catch(() => {});
    };
    window.addEventListener("focus", focus);
    return () => {
      live.current = false;
      ticket.current++;
      window.removeEventListener("focus", focus);
    };
  }, [enabled]);
  useEffect(() => {
    if (!enabled || (!data.busy && !mailClient.busy)) return;
    const interval = setInterval(() => {
      if (!pending.current) void read().catch(() => {});
    }, 3000);
    return () => clearInterval(interval);
  }, [enabled, data.busy, mailClient.busy]);
  async function refresh() {
    if (pending.current) return;
    pending.current = true;
    setRefreshing(true);
    setError("");
    try {
      await Promise.all([read(), new Promise((r) => setTimeout(r, 600))]);
    } catch (e) {
      if (live.current) setError(errorText(e));
    } finally {
      pending.current = false;
      if (live.current) setRefreshing(false);
    }
  }
  async function change(extension: string, checked: boolean) {
    if (!enabled || pending.current || data.busy) return;
    pending.current = true;
    const operation = ++ticket.current;
    setBusy(true);
    setError("");
    try {
      await call("set_file_association", {
        extension,
        application: checked ? "self" : "previous",
      });
      if (!live.current || operation !== ticket.current) return;
      const { associations: actual } = await read();
      if (
        actual.items.find((x) => x.extension === extension)?.isDefault !==
        checked
      )
        throw new Error("associationPending");
      toast.success(t("file.association.defaultApplicationUpdated"));
    } catch (e) {
      if (live.current) {
        setError(errorText(e));
        await read().catch(() => {});
      }
    } finally {
      pending.current = false;
      if (live.current) setBusy(false);
    }
  }
  async function setDefaultMailClient() {
    if (
      !enabled ||
      windows ||
      pending.current ||
      mailClient.busy ||
      mailClientBusy
    )
      return;
    pending.current = true;
    setMailClientBusy(true);
    setError("");
    try {
      await call("set_default_mail_client");
      const { mailClient: actual } = await read();
      if (!actual.isDefault) throw new Error("associationDenied");
      toast.success(t("file.association.anserDefaultMailApp"));
    } catch (e) {
      if (live.current) {
        setError(errorText(e));
        await read().catch(() => {});
      }
    } finally {
      pending.current = false;
      if (live.current) setMailClientBusy(false);
    }
  }
  function openDefaultApps() {
    void call("open_file_association_settings").catch((cause) =>
      toast.error(
        t("file.association.openSystemSettingsFailed", {
          value0: String(cause),
        }),
      ),
    );
  }
  const disabled =
    busy ||
    refreshing ||
    mailClientBusy ||
    data.busy ||
    mailClient.busy ||
    !enabled ||
    !data.supported;
  const items = enabled
    ? data.items
    : ["eml", "emlx", "msg"].map((extension) => ({
        extension,
        currentName: "",
        currentId: "",
        isDefault: false,
      }));
  const mailApplication =
    mailClient.currentName || t("file.association.notAssociated");
  return (
    <Card className="system-defaults-card">
      <CardHeader>
        <CardTitle>{t("file.association.systemDefaultApps")}</CardTitle>
        <CardDescription>
          {t("file.association.anserOpensEmlEmlx")}
        </CardDescription>
        <CardAction>
          <Button
            variant="outline"
            size="sm"
            aria-busy={refreshing}
            disabled={busy || refreshing || !enabled || !data.supported}
            onClick={() => void refresh()}
          >
            <RefreshCw className={refreshing ? "animate-spin" : ""} />
            <ButtonLabel
              reserve={[t("common.refresh"), t("file.association.refreshing")]}
            >
              {refreshing
                ? t("file.association.refreshing")
                : t("common.refresh")}
            </ButtonLabel>
          </Button>
        </CardAction>
      </CardHeader>
      <CardContent className="flex flex-col gap-4">
        {!enabled && (
          <p className="text-sm text-muted-foreground">
            {t("file.association.sampleModeNotRead")}
          </p>
        )}
        {data.busy && (
          <p className="text-sm" role="status">
            {t("file.association.macosStillProcessingChange")}
          </p>
        )}
        {error && (
          <Alert variant="destructive">
            <AlertDescription>{error}</AlertDescription>
          </Alert>
        )}
        {enabled && (
          <div className="system-default-mail">
            <div className="grid min-w-0 gap-1">
              <h3 className="text-sm font-semibold">
                {t("file.association.defaultMailApp")}
              </h3>
              <p className="text-sm leading-snug text-muted-foreground [overflow-wrap:anywhere]">
                {windows
                  ? t("file.association.windowsManagesDefaultMail")
                  : mailApplication}
              </p>
            </div>
            {windows ? (
              <Button variant="outline" size="sm" onClick={openDefaultApps}>
                {t("file.association.openWindowsDefaultApps")}
              </Button>
            ) : mailClient.isDefault ? (
              <Badge variant="secondary">
                {t("file.association.alreadyDefault")}
              </Badge>
            ) : (
              <Button
                variant="default"
                size="sm"
                aria-busy={mailClientBusy}
                disabled={disabled || !mailClient.supported}
                onClick={() => void setDefaultMailClient()}
              >
                <ButtonLabel
                  reserve={[
                    t("file.association.setDefaultMailApp"),
                    t("file.association.setting"),
                  ]}
                >
                  {mailClientBusy
                    ? t("file.association.setting")
                    : t("file.association.setDefaultMailApp")}
                </ButtonLabel>
              </Button>
            )}
          </div>
        )}
        {enabled && !data.supported && !windows && (
          <p className="text-xs text-muted-foreground">
            {t("file.association.settingsCurrentlyAvailableMacos")}
          </p>
        )}
        {!!items.length && (
          <>
            {enabled && <Separator />}
            <section
              className="grid gap-2"
              aria-label={t("file.association.mailFiles")}
            >
              <div className="system-file-row text-sm font-semibold">
                <h3>{t("file.association.mailFiles")}</h3>
                <span>{t("file.association.defaultApplication")}</span>
              </div>
              <div>
                {items.map((item) => (
                  <div
                    key={item.extension}
                    className="system-file-row py-2 first:pt-0 last:pb-0"
                  >
                    <Label
                      htmlFor={`file-association-${item.extension}`}
                      className="font-normal"
                    >
                      .{item.extension}
                    </Label>
                    <span
                      id={`file-association-app-${item.extension}`}
                      className="min-w-0 text-sm text-muted-foreground [overflow-wrap:anywhere]"
                    >
                      {item.currentName || t("file.association.notAssociated")}
                    </span>
                    <Switch
                      id={`file-association-${item.extension}`}
                      className="justify-self-end"
                      checked={item.isDefault}
                      disabled={disabled}
                      aria-label={t("file.association.openFilesAnser", {
                        extension: `.${item.extension}`,
                      })}
                      aria-describedby={`file-association-app-${item.extension}`}
                      onCheckedChange={(checked) =>
                        void change(item.extension, checked)
                      }
                    />
                  </div>
                ))}
              </div>
            </section>
          </>
        )}
      </CardContent>
    </Card>
  );
}
