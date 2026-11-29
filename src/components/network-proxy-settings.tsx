import { PasswordInput } from "./password-input";
import { ScrollArea } from "./ui/scroll-area";
import { t } from "@/lib/i18n";
import { useEffect, useRef, useState } from "react";
import { toast } from "sonner";
import { Button, ButtonLabel } from "@/components/ui/button";
import {
  Card,
  CardAction,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import {
  Field,
  FieldDescription,
  FieldError,
  FieldGroup,
  FieldLabel,
  FieldLegend,
  FieldSet,
} from "@/components/ui/field";
import { Input } from "@/components/ui/input";
import { Checkbox } from "@/components/ui/checkbox";
import { Switch } from "@/components/ui/switch";
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { call } from "@/lib/api";
import type { NetworkProxy, Preferences } from "@/lib/types";

const emptyProxy: NetworkProxy = {
  get name() {
    return t("settings.proxy.localProxy");
  },
  kind: "socks5",
  host: "127.0.0.1",
  port: 7890,
  username: "",
  directOnFailure: false,
};

export function NetworkProxySettings() {
  const [proxy, setProxy] = useState<NetworkProxy | null>(null);
  const [draft, setDraft] = useState<NetworkProxy>(emptyProxy);
  const [password, setPassword] = useState("");
  const [open, setOpen] = useState(false);
  const [busy, setBusy] = useState(false);
  const [ready, setReady] = useState(false);
  const [validated, setValidated] = useState(false);
  const trigger = useRef<HTMLButtonElement>(null);
  const editButton = useRef<HTMLButtonElement>(null);
  const returnFocus = useRef<HTMLButtonElement | null>(null);
  const nameInput = useRef<HTMLInputElement>(null);
  const hostInput = useRef<HTMLInputElement>(null);
  const portInput = useRef<HTMLInputElement>(null);
  const missingName = !draft.name.trim();
  const missingHost = !draft.host.trim();
  const invalidPort =
    !Number.isInteger(draft.port) || draft.port < 1 || draft.port > 65535;

  useEffect(() => {
    let active = true;
    void call<Preferences>("get_preferences")
      .then((value) => {
        if (active) {
          setProxy(value.proxy || null);
          setReady(true);
        }
      })
      .catch((error) => toast.error(String(error)));
    return () => {
      active = false;
    };
  }, []);

  async function save(next: NetworkProxy | null, nextPassword = "") {
    setBusy(true);
    try {
      await call("save_network_proxy", { proxy: next, password: nextPassword });
      setProxy(next);
      setOpen(false);
      setPassword("");
      toast.success(
        next
          ? t("settings.proxy.savedNewConnectionsImmediately")
          : t("settings.proxy.disabled"),
      );
    } catch (error) {
      toast.error(String(error));
    } finally {
      setBusy(false);
    }
  }

  return (
    <>
      <Card className="network-proxy-card">
        <CardHeader>
          <CardTitle>{t("settings.proxy.networkProxy")}</CardTitle>
          <CardDescription>
            {t("settings.proxy.oneProxyCoversIncoming")}
          </CardDescription>
          <CardAction>
            <Switch
              ref={trigger}
              aria-label={t("settings.proxy.enableNetworkProxy")}
              checked={!!proxy}
              disabled={!ready || busy}
              onCheckedChange={(enabled) => {
                if (enabled) {
                  setDraft(proxy || emptyProxy);
                  setPassword("");
                  setValidated(false);
                  returnFocus.current = trigger.current;
                  setOpen(true);
                } else {
                  void save(null);
                }
              }}
            />
          </CardAction>
        </CardHeader>
        <CardContent className="settings-proxy-summary">
          {proxy ? (
            <>
              <div className="grid min-w-0 gap-1 [overflow-wrap:anywhere]">
                <p className="text-sm font-medium">{proxy.name}</p>
                <p className="text-xs text-muted-foreground tabular-nums">
                  {proxy.kind.toUpperCase()} · {proxy.host}:{proxy.port}
                </p>
              </div>
              <Button
                ref={editButton}
                variant="outline"
                size="sm"
                onClick={() => {
                  setDraft(proxy);
                  setPassword("");
                  setValidated(false);
                  returnFocus.current = editButton.current;
                  setOpen(true);
                }}
              >
                {t("settings.proxy.editProxy")}
              </Button>
            </>
          ) : (
            ready && (
              <p className="text-sm text-muted-foreground">
                {t("settings.proxy.directConnection")}
              </p>
            )
          )}
        </CardContent>
      </Card>
      <Dialog
        open={open}
        onOpenChange={(value) => {
          if (!busy) setOpen(value);
        }}
      >
        <DialogContent
          className="settings-proxy-dialog"
          onCloseAutoFocus={(event) => {
            const target = returnFocus.current;
            if (target?.isConnected) {
              event.preventDefault();
              target.focus();
            }
          }}
        >
          <DialogHeader className="shrink-0 border-b px-6 py-4 pr-12">
            <DialogTitle>
              {proxy
                ? t("settings.proxy.editProxy")
                : t("settings.proxy.configureProxy")}
            </DialogTitle>
            <DialogDescription className="sr-only">
              {t("settings.proxy.enterLocalAddressPort")}
            </DialogDescription>
          </DialogHeader>
          <form
            noValidate
            className="flex min-h-0 flex-1 flex-col overflow-hidden"
            onSubmit={(event) => {
              event.preventDefault();
              if (busy) return;
              setValidated(true);
              const name = draft.name.trim();
              const host = draft.host.trim();
              if (missingName || missingHost || invalidPort) {
                (missingName
                  ? nameInput
                  : missingHost
                    ? hostInput
                    : portInput
                ).current?.focus();
                return;
              }
              void save({ ...draft, name, host }, password);
            }}
          >
            <ScrollArea fade="vertical" className="min-h-0 flex-1">
              <div className="px-6 py-4">
                <FieldGroup className="settings-proxy-fields">
                  <Field data-invalid={validated && missingName}>
                    <FieldLabel htmlFor="proxy-name">
                      {t("settings.proxy.name")}
                    </FieldLabel>
                    <Input
                      id="proxy-name"
                      ref={nameInput}
                      aria-invalid={validated && missingName}
                      aria-describedby={
                        validated && missingName
                          ? "proxy-name-error"
                          : undefined
                      }
                      value={draft.name}
                      onChange={(event) =>
                        setDraft({ ...draft, name: event.target.value })
                      }
                      required
                    />
                    {validated && missingName && (
                      <FieldError id="proxy-name-error">
                        {t("settings.proxy.enterProxyName")}
                      </FieldError>
                    )}
                  </Field>
                  <Field>
                    <FieldLabel>{t("common.type")}</FieldLabel>
                    <ToggleGroup
                      type="single"
                      variant="outline"
                      value={draft.kind}
                      onValueChange={(kind) => {
                        if (kind)
                          setDraft({
                            ...draft,
                            kind: kind as NetworkProxy["kind"],
                          });
                      }}
                      aria-label={t("settings.proxy.type")}
                    >
                      <ToggleGroupItem value="socks5">SOCKS5</ToggleGroupItem>
                      <ToggleGroupItem value="http">HTTP</ToggleGroupItem>
                      <ToggleGroupItem value="https">HTTPS</ToggleGroupItem>
                    </ToggleGroup>
                  </Field>
                  <Field data-invalid={validated && missingHost}>
                    <FieldLabel htmlFor="proxy-host">
                      {t("settings.proxy.serverAddress")}
                    </FieldLabel>
                    <Input
                      id="proxy-host"
                      ref={hostInput}
                      aria-invalid={validated && missingHost}
                      aria-describedby={
                        validated && missingHost
                          ? "proxy-host-error"
                          : undefined
                      }
                      value={draft.host}
                      onChange={(event) =>
                        setDraft({ ...draft, host: event.target.value })
                      }
                      required
                    />
                    {validated && missingHost && (
                      <FieldError id="proxy-host-error">
                        {t("settings.proxy.enterServerAddress")}
                      </FieldError>
                    )}
                  </Field>
                  <Field data-invalid={validated && invalidPort}>
                    <FieldLabel htmlFor="proxy-port">
                      {t("account.editor.port")}
                    </FieldLabel>
                    <Input
                      id="proxy-port"
                      ref={portInput}
                      aria-invalid={validated && invalidPort}
                      aria-describedby={
                        validated && invalidPort
                          ? "proxy-port-error"
                          : undefined
                      }
                      className="tabular-nums"
                      type="number"
                      min={1}
                      max={65535}
                      value={draft.port || ""}
                      onChange={(event) =>
                        setDraft({ ...draft, port: Number(event.target.value) })
                      }
                      required
                    />
                    {validated && invalidPort && (
                      <FieldError id="proxy-port-error">
                        {t("settings.proxy.enterPort")}
                      </FieldError>
                    )}
                  </Field>
                  <FieldSet className="settings-proxy-auth">
                    <FieldLegend variant="label">
                      {t("account.editor.authentication")}
                    </FieldLegend>
                    <FieldGroup className="settings-proxy-fields">
                      <Field>
                        <FieldLabel htmlFor="proxy-username">
                          {t("settings.proxy.usernameOptional")}
                        </FieldLabel>
                        <Input
                          id="proxy-username"
                          autoComplete="off"
                          value={draft.username}
                          onChange={(event) =>
                            setDraft({ ...draft, username: event.target.value })
                          }
                        />
                      </Field>
                      <Field>
                        <FieldLabel htmlFor="proxy-password">
                          {t("settings.proxy.passwordOptional")}
                        </FieldLabel>
                        <PasswordInput
                          id="proxy-password"
                          aria-describedby="proxy-password-hint"
                          autoComplete="new-password"
                          value={password}
                          onChange={(event) => setPassword(event.target.value)}
                          placeholder={
                            proxy
                              ? t("account.editor.leaveBlankKeepCurrent")
                              : ""
                          }
                        />
                      </Field>
                    </FieldGroup>
                    <FieldDescription id="proxy-password-hint">
                      {t("settings.proxy.passwordsStoredLocalCredential")}
                    </FieldDescription>
                  </FieldSet>
                  <Field className="settings-proxy-fallback">
                    <Field orientation="horizontal">
                      <Checkbox
                        id="proxy-fallback"
                        aria-describedby="proxy-fallback-hint"
                        checked={draft.directOnFailure}
                        onCheckedChange={(checked) =>
                          setDraft({
                            ...draft,
                            directOnFailure: checked === true,
                          })
                        }
                      />
                      <FieldLabel htmlFor="proxy-fallback">
                        {t("settings.proxy.connectDirectlyIfProxy")}
                      </FieldLabel>
                    </Field>
                    <FieldDescription id="proxy-fallback-hint">
                      {t("settings.proxy.fallbackLimitedProxyConnection")}
                    </FieldDescription>
                  </Field>
                </FieldGroup>
              </div>
            </ScrollArea>
            <DialogFooter className="shrink-0 border-t px-6 py-4">
              <Button
                type="button"
                variant="outline"
                onClick={() => setOpen(false)}
                disabled={busy}
              >
                {t("common.cancel")}
              </Button>
              <Button type="submit" disabled={busy} aria-busy={busy}>
                <ButtonLabel
                  reserve={[t("common.action.save"), t("common.saving")]}
                >
                  {busy ? t("common.saving") : t("common.action.save")}
                </ButtonLabel>
              </Button>
            </DialogFooter>
          </form>
        </DialogContent>
      </Dialog>
    </>
  );
}
