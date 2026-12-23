import { ScrollArea } from "./ui/scroll-area";
import { PasswordInput } from "./password-input";
import { t } from "@/lib/i18n";
import { Checkbox } from "./ui/checkbox";
import { SelectField, SelectOption } from "@/components/ui/select-field";
import { useEffect, useId, useState } from "react";
import {
  ArrowLeft,
  ArrowRight,
  ChevronDown,
  KeyRound,
  LoaderCircle,
  LockKeyhole,
  Mail,
  ShieldCheck,
} from "lucide-react";
import {
  Dialog,
  DialogContent,
  DialogHeader,
  DialogFooter,
  DialogTitle,
  DialogDescription,
} from "@/components/ui/dialog";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { call, native, isDemo, ewsAutodiscover } from "@/lib/api";
import { FieldDescription } from "./ui/field";
import { Channel } from "@tauri-apps/api/core";
import {
  icloudMailDomains,
  makeAccount,
  portForServerEncryption,
  providers,
  tlsForServerPort,
  serverEncryptionMatchesPort,
} from "@/lib/providers";
import type { Account } from "@/lib/types";
import { toast } from "sonner";
import { AccountEmailField } from "./account-email-field";
import { MailProviderIcon } from "./mail-provider-icon";

const icloudPasswordHelpUrl = "https://support.apple.com/102654";

export function AccountDialog({
  open,
  onOpenChange,
  onDone,
  editing,
}: {
  open: boolean;
  onOpenChange: (v: boolean) => void;
  onDone: (connected?: Account) => void;
  editing?: Account | null;
}) {
  const [account, setAccount] = useState<Account | null>(null),
    [password, setPassword] = useState(""),
    [smtpPassword, setSmtpPassword] = useState(""),
    [advanced, setAdvanced] = useState(false),
    [busy, setBusy] = useState(false),
    [detecting, setDetecting] = useState(false),
    [reauthorize, setReauthorize] = useState(false),
    [smtpUseIncoming, setSmtpUseIncoming] = useState(false),
    [stage, setStage] = useState(""),
    [cancelling, setCancelling] = useState(false),
    [error, setError] = useState("");
  const advancedId = useId();
  const provider = providers.find((preset) => preset.id === account?.provider);
  const isICloud = provider?.id === "icloud";
  const isEws = account?.protocol === "ews";
  useEffect(() => {
    if (!open) return;
    setAccount(editing ? { ...editing } : null);
    setAdvanced(!!editing);
    setPassword("");
    setSmtpPassword("");
    setReauthorize(false);
    setSmtpUseIncoming(false);
    setDetecting(false);
    setError("");
  }, [open, editing]);
  function close(v: boolean) {
    if (busy || detecting) return;
    onOpenChange(v);
    if (!v) {
      setAccount(null);
      setPassword("");
      setSmtpPassword("");
      setError("");
    }
  }
  function update(p: Partial<Account>) {
    setAccount((a) => (a ? { ...a, ...p } : a));
  }
  async function autodetect() {
    if (!account) return;
    setDetecting(true);
    setError("");
    try {
      const url = await ewsAutodiscover(
        account.email.trim(),
        account.username.trim(),
        password.replace(/[\r\n]/g, ""),
      );
      update({ ewsUrl: url });
      setError("");
    } catch (e) {
      setError(String(e));
    } finally {
      setDetecting(false);
    }
  }
  async function connect() {
    if (!account) return;
    if (isEws) {
      if (!/^https:\/\/[^\s/]+(\/\S*)?$/.test(account.ewsUrl.trim())) {
        setError(t("account.editor.ewsUrlInvalid"));
        return;
      }
    } else {
      if (
        [account.incomingPort, account.smtpPort].some(
          (port) => !Number.isInteger(port) || port < 1 || port > 65535,
        )
      ) {
        setAdvanced(true);
        setError(t("account.editor.enterServerPorts"));
        return;
      }
      if (
        !serverEncryptionMatchesPort(
          "incoming",
          account.incomingPort,
          account.incomingTls,
        ) ||
        !serverEncryptionMatchesPort("smtp", account.smtpPort, account.smtpTls)
      ) {
        setAdvanced(true);
        setError(t("account.editor.encryptionMatchServerPort"));
        return;
      }
    }
    setBusy(true);
    setStage("");
    setCancelling(false);
    setError("");
    let active = true;
    try {
      const progress = native && !isDemo() ? new Channel<string>() : undefined;
      if (progress)
        progress.onmessage = (value) => {
          if (active) setStage(value);
        };
      const trimmedEmail = account.email.trim();
      const trimmedEwsUrl = account.ewsUrl.trim();
      // Placeholder hosts for generic display/fingerprint code only; EWS
      // network entry points branch on protocol and never open IMAP/SMTP.
      const ewsHost = isEws ? new URL(trimmedEwsUrl).host : "";
      const cleanedAccount: Account = {
        ...account,
        email: trimmedEmail,
        username: account.username.trim() || trimmedEmail,
        smtpUsername:
          account.smtpUsername.trim() || (isICloud ? trimmedEmail : ""),
        incomingHost: isEws ? ewsHost : account.incomingHost.trim(),
        smtpHost: isEws ? ewsHost : account.smtpHost.trim(),
        name: (account.name || trimmedEmail).trim(),
        ewsUrl: trimmedEwsUrl,
      };
      const cleanedPassword = password.replace(/[\r\n]/g, "");
      const cleanedSmtpPassword = smtpPassword.replace(/[\r\n]/g, "");
      const result = await call<string>(
        editing ? "edit_account" : "connect_account",
        editing
          ? {
              account: cleanedAccount,
              password: cleanedPassword,
              smtpPassword: cleanedSmtpPassword,
              reauthorize,
              smtpUseIncoming,
              onProgress: progress,
            }
          : {
              account: cleanedAccount,
              password: cleanedPassword,
              smtpPassword: cleanedSmtpPassword,
              onProgress: progress,
            },
      );
      setPassword("");
      setSmtpPassword("");
      onDone(editing ? undefined : cleanedAccount);
      onOpenChange(false);
      setAccount(null);
      toast.success(
        result ||
          (editing
            ? t("account.editor.accountSettingsSaved")
            : isEws
              ? t("account.editor.ewsConnected")
              : t("account.editor.mailboxConnectedIncomingOutgoing")),
      );
    } catch (e) {
      setError(String(e));
    } finally {
      active = false;
      setBusy(false);
      setStage("");
      setCancelling(false);
    }
  }
  const needsValidation =
    !editing ||
    !account ||
    !!password ||
    !!smtpPassword ||
    reauthorize ||
    smtpUseIncoming ||
    (
      [
        "email",
        "provider",
        "protocol",
        "incomingHost",
        "incomingPort",
        "incomingTls",
        "smtpHost",
        "smtpPort",
        "smtpTls",
        "username",
        "smtpUsername",
        "auth",
        "oauthClientId",
        "ewsUrl",
      ] as const
    ).some((key) => account[key] !== editing[key]);
  return (
    <Dialog open={open} onOpenChange={close}>
      <DialogContent
        className="flex max-h-[90dvh] flex-col overflow-hidden sm:max-w-[590px]"
        onInteractOutside={(e) => {
          if (busy || detecting) e.preventDefault();
        }}
      >
        <DialogHeader>
          <div className="dialog-symbol">
            <Mail size={22} />
          </div>
          <DialogTitle>
            {editing
              ? t("account.editor.editEmailSettings")
              : account
                ? t("account.editor.connectMailbox")
                : t("account.addAccount")}
          </DialogTitle>
          <DialogDescription className="sr-only">
            {account
              ? t("account.editor.configureMailServersLocal")
              : t("account.editor.chooseEmailProvider")}
          </DialogDescription>
        </DialogHeader>
        {!account ? (
          <ScrollArea fade="vertical" className="dialog-form-scroll">
            <div className="providers">
              {providers.map((p) => (
                <Button
                  variant="ghost"
                  key={p.id}
                  className="provider"
                  onClick={() => {
                    setAccount(makeAccount(p.id));
                    setAdvanced(p.id === "custom");
                  }}
                >
                  <MailProviderIcon provider={p.id} />
                  <strong>{t(p.name)}</strong>
                  <ArrowRight size={15} />
                </Button>
              ))}
            </div>
            <div className="privacy-note">
              <LockKeyhole size={15} />
              {t("account.editor.passwordsTokensEncryptedLocally")}
            </div>
          </ScrollArea>
        ) : (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              void connect();
            }}
            className="account-form min-h-0"
          >
            <ScrollArea fade="vertical" className="dialog-form-scroll">
              <div className="account-form-fields pb-1">
                {!editing && (
                  <Button
                    variant="ghost"
                    type="button"
                    className="text-link self-start justify-start"
                    onClick={() => {
                      setAccount(null);
                      setPassword("");
                      setSmtpPassword("");
                      setError("");
                    }}
                    disabled={busy}
                  >
                    <ArrowLeft size={14} />
                    {t("account.editor.backProviders")}
                  </Button>
                )}
                <fieldset disabled={busy || detecting}>
                  <AccountEmailField
                    key={account.id}
                    provider={account.provider}
                    value={account.email}
                    disabled={!!editing}
                    onChange={(email) => {
                      const [localPart, domain] = email.split("@");
                      update({
                        email,
                        username:
                          // NTLM 域账号通常用 @ 前的本地部分（完整邮箱常被拒绝）。
                          isEws ||
                          (isICloud &&
                            icloudMailDomains.some(
                              (suffix) => suffix === domain,
                            ))
                            ? localPart
                            : email,
                        ...(account.provider === "netease" &&
                        ["163.com", "126.com", "yeah.net"].includes(domain)
                          ? {
                              incomingHost: `${account.protocol === "imap" ? "imap" : "pop"}.${domain}`,
                              smtpHost: `smtp.${domain}`,
                            }
                          : {}),
                      });
                    }}
                  />
                  <div className="field">
                    <Label htmlFor="name">
                      {t("account.editor.accountName")}
                    </Label>
                    <Input
                      id="name"
                      placeholder={t("account.editor.exampleWork")}
                      value={account.name}
                      onChange={(e) => update({ name: e.target.value })}
                    />
                  </div>
                  {isEws && (
                    <>
                      <div className="field">
                        <Label htmlFor="ews-url">
                          {t("account.editor.ewsUrl")}
                        </Label>
                        <div className="flex items-center gap-2">
                          <Input
                            id="ews-url"
                            required
                            value={account.ewsUrl}
                            placeholder={t("account.editor.ewsUrlPlaceholder")}
                            onChange={(e) => update({ ewsUrl: e.target.value })}
                          />
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            className="shrink-0"
                            disabled={
                              detecting ||
                              !account.email.trim() ||
                              !account.username.trim() ||
                              !password
                            }
                            onClick={() => void autodetect()}
                          >
                            {detecting && (
                              <LoaderCircle className="animate-spin" />
                            )}
                            {t("account.editor.ewsUrlAutodetect")}
                          </Button>
                        </div>
                      </div>
                      <div className="field">
                        <Label htmlFor="account-username">
                          {t("account.editor.incomingUsername")}
                        </Label>
                        <Input
                          id="account-username"
                          aria-describedby="ews-username-hint"
                          value={account.username}
                          onChange={(e) => update({ username: e.target.value })}
                        />
                        <FieldDescription id="ews-username-hint">
                          {t("account.editor.ewsUsernameHint")}
                        </FieldDescription>
                      </div>
                    </>
                  )}
                  {account.auth === "password" ? (
                    <div className="field">
                      <Label htmlFor="password">
                        {isICloud
                          ? t("account.editor.icloudAppPassword")
                          : editing
                            ? t("account.editor.newPasswordAppPassword")
                            : t("account.editor.passwordAppPassword")}
                      </Label>
                      <PasswordInput
                        id="password"
                        autoComplete="off"
                        required={!editing || editing.auth !== "password"}
                        value={password}
                        onChange={(e) => setPassword(e.target.value)}
                        placeholder={
                          editing
                            ? t("account.editor.leaveBlankKeepCurrent")
                            : isICloud || isEws
                              ? undefined
                              : t("account.editor.providersRequireEnablingImap")
                        }
                      />
                      {isICloud && (
                        <Button
                          variant="link"
                          className="h-auto justify-self-start p-0"
                          asChild
                        >
                          <a
                            href={icloudPasswordHelpUrl}
                            target="_blank"
                            rel="noopener noreferrer"
                            onClick={(event) => {
                              if (!native || isDemo()) return;
                              event.preventDefault();
                              void call("open_mail_link", {
                                url: icloudPasswordHelpUrl,
                              }).catch((e) => toast.error(String(e)));
                            }}
                          >
                            {t("account.editor.icloudPasswordHelp")}
                          </a>
                        </Button>
                      )}
                    </div>
                  ) : (
                    <div className="oauth-note">
                      <ShieldCheck size={19} />
                      <div>
                        {t("account.editor.sign")}
                        {account.provider === "gmail"
                          ? "Google"
                          : "Microsoft"}{" "}
                        {t("account.editor.secureSign")}
                        <small>
                          {t("account.editor.authorizationOpensSystemBrowser")}
                        </small>
                      </div>
                    </div>
                  )}
                  {editing && account.auth === "oauth" && (
                    <Label className="check-line">
                      <Checkbox
                        checked={reauthorize}
                        onCheckedChange={(value) =>
                          setReauthorize(value === true)
                        }
                      />
                      {t("account.editor.authorizeBrowser")}
                    </Label>
                  )}
                  {!isEws && (
                    <Button
                      variant="ghost"
                      className="advanced-toggle"
                      type="button"
                      aria-expanded={advanced}
                      aria-controls={advanced ? advancedId : undefined}
                      onClick={() => setAdvanced(!advanced)}
                    >
                      {t("account.editor.serversAdvancedSettings")}
                      <ChevronDown
                        size={15}
                        className={advanced ? "rotate-180" : ""}
                      />
                    </Button>
                  )}
                  {advanced && !isEws && (
                    <div className="advanced-fields" id={advancedId}>
                      <div className="field-row">
                        <div className="field">
                          <Label htmlFor="account-protocol">
                            {t("account.editor.incomingProtocol")}
                          </Label>
                          <SelectField
                            id="account-protocol"
                            value={account.protocol}
                            disabled={provider?.pop === null}
                            onValueChange={(value) => {
                              const protocol = value as "imap" | "pop3";
                              update({
                                protocol,
                                incomingHost:
                                  account.provider === "custom"
                                    ? account.incomingHost
                                    : account.provider === "netease" &&
                                        [
                                          "163.com",
                                          "126.com",
                                          "yeah.net",
                                        ].includes(account.email.split("@")[1])
                                      ? `${protocol === "imap" ? "imap" : "pop"}.${account.email.split("@")[1]}`
                                      : protocol === "imap"
                                        ? (provider?.imap ?? "")
                                        : (provider?.pop ?? ""),
                                incomingPort: protocol === "imap" ? 993 : 995,
                                incomingTls: "tls",
                              });
                            }}
                          >
                            <SelectOption value="imap">
                              {t("account.editor.imapSyncMailbox")}
                            </SelectOption>
                            {provider?.pop !== null && (
                              <SelectOption value="pop3">
                                {t("account.editor.pop3DownloadMail")}
                              </SelectOption>
                            )}
                          </SelectField>
                        </div>
                        <div className="field">
                          <Label htmlFor="account-auth">
                            {t("account.editor.authentication")}
                          </Label>
                          <SelectField
                            id="account-auth"
                            value={account.auth}
                            onValueChange={(value) =>
                              update({ auth: value as Account["auth"] })
                            }
                          >
                            <SelectOption value="password">
                              {t(
                                isICloud
                                  ? "account.editor.icloudAppPassword"
                                  : "account.editor.passwordAppPassword",
                              )}
                            </SelectOption>
                            {["gmail", "outlook", "microsoft365"].includes(
                              account.provider,
                            ) && (
                              <SelectOption value="oauth">
                                OAuth 2.0
                              </SelectOption>
                            )}
                          </SelectField>
                        </div>
                      </div>
                      <ServerFields
                        kind="incoming"
                        account={account}
                        update={update}
                      />
                      <ServerFields
                        kind="smtp"
                        account={account}
                        update={update}
                      />
                      <div className="field">
                        <Label htmlFor="account-username">
                          {t("account.editor.incomingUsername")}
                        </Label>
                        <Input
                          id="account-username"
                          value={account.username}
                          onChange={(e) => update({ username: e.target.value })}
                        />
                      </div>
                      <div className="field">
                        <Label htmlFor="account-smtp-username">
                          {t(
                            isICloud
                              ? "account.editor.icloudSmtpUsername"
                              : "account.editor.smtpUsernameBlankUses",
                          )}
                        </Label>
                        <Input
                          id="account-smtp-username"
                          value={account.smtpUsername}
                          placeholder={isICloud ? account.email : undefined}
                          onChange={(e) =>
                            update({ smtpUsername: e.target.value })
                          }
                        />
                      </div>
                      {account.auth === "password" ? (
                        <div className="field">
                          <Label htmlFor="account-smtp-password">
                            {editing
                              ? t("account.editor.newSmtpPasswordLeave")
                              : t("account.editor.smtpPasswordBlankUses")}
                          </Label>
                          <PasswordInput
                            id="account-smtp-password"
                            value={smtpPassword}
                            disabled={smtpUseIncoming}
                            onChange={(e) => setSmtpPassword(e.target.value)}
                          />
                          {editing && (
                            <Label className="check-line">
                              <Checkbox
                                checked={smtpUseIncoming}
                                onCheckedChange={(value) =>
                                  setSmtpUseIncoming(value === true)
                                }
                              />
                              {t("account.editor.incomingPasswordAppPassword")}
                            </Label>
                          )}
                        </div>
                      ) : (
                        <div className="field">
                          <Label htmlFor="account-oauth-client">
                            OAuth Client ID
                          </Label>
                          <Input
                            id="account-oauth-client"
                            value={account.oauthClientId}
                            placeholder={t(
                              "account.editor.desktopPublicClientApplication",
                            )}
                            onChange={(e) =>
                              update({ oauthClientId: e.target.value })
                            }
                          />
                        </div>
                      )}
                    </div>
                  )}
                </fieldset>
                <div className="archive-promise">
                  <Checkbox
                    id="save-locally"
                    aria-describedby="account-storage-description"
                    checked={account.saveLocally !== false}
                    disabled={busy}
                    onCheckedChange={(value) =>
                      update({ saveLocally: value === true })
                    }
                  />
                  <div>
                    <Label htmlFor="save-locally">
                      {t("account.editor.saveReceivedMessagesLocally")}
                    </Label>
                    <small id="account-storage-description">
                      {account.saveLocally !== false
                        ? t("account.editor.keepFullMessagesAttachments")
                        : t("account.editor.keepListInformationLoad")}
                      {account.protocol === "imap" &&
                        t("account.editor.accountDefaultChooseFolder")}
                    </small>
                  </div>
                </div>
                {error && (
                  <p role="alert" className="form-error">
                    {error}
                  </p>
                )}
              </div>
            </ScrollArea>
            <DialogFooter className="shrink-0 sm:flex-col">
              <Button
                className="w-full"
                type="submit"
                disabled={busy || detecting}
              >
                {busy ? (
                  <LoaderCircle className="animate-spin" />
                ) : (
                  <KeyRound />
                )}
                {busy
                  ? cancelling
                    ? t("account.editor.cancelingAuthorization")
                    : stage === "browser"
                      ? t("account.editor.waitingBrowserAuthorization")
                      : stage === "token"
                        ? t("account.editor.exchangingAuthorizationTokens")
                        : stage === "incoming"
                          ? t("account.editor.verifyingIncomingServer")
                          : stage === "smtp"
                            ? t("account.editor.verifyingOutgoingServer")
                            : stage === "saving"
                              ? t("account.editor.savingAccount")
                              : needsValidation
                                ? t("account.editor.verifyingConnection")
                                : t("account.editor.savingSettings")
                  : editing
                    ? needsValidation
                      ? t("account.editor.verifySaveConfiguration")
                      : t("account.editor.saveSettings")
                    : account.auth === "oauth"
                      ? t("account.editor.authorizeConnect")
                      : t("account.editor.verifyConnectMailbox")}
              </Button>
              {busy && stage === "browser" && (
                <div className="flex flex-col gap-2" role="status">
                  <p className="text-sm text-muted-foreground">
                    {t("account.oauth.returnInstructions")}
                  </p>
                  <Button
                    type="button"
                    variant="outline"
                    disabled={cancelling}
                    onClick={async () => {
                      setCancelling(true);
                      try {
                        await call("cancel_authorization", { id: account.id });
                      } catch (e) {
                        setCancelling(false);
                        setError(String(e));
                      }
                    }}
                  >
                    {t("account.editor.cancelAuthorization")}
                  </Button>
                </div>
              )}
            </DialogFooter>
          </form>
        )}
      </DialogContent>
    </Dialog>
  );
}
function ServerFields({
  kind,
  account,
  update,
}: {
  kind: "incoming" | "smtp";
  account: Account;
  update: (p: Partial<Account>) => void;
}) {
  const portId = useId();
  const hostId = useId();
  const encryptionId = useId();
  const host = kind === "incoming" ? "incomingHost" : "smtpHost",
    port = kind === "incoming" ? "incomingPort" : "smtpPort",
    tls = kind === "incoming" ? "incomingTls" : "smtpTls";
  return (
    <div className="server-row">
      <div className="field">
        <Label htmlFor={hostId}>
          {kind === "incoming"
            ? t("account.editor.incomingServer")
            : t("account.editor.smtpServer")}
        </Label>
        <Input
          id={hostId}
          required
          value={account[host]}
          placeholder="mail.example.com"
          onChange={(e) => update({ [host]: e.target.value })}
        />
      </div>
      <div className="field">
        <Label htmlFor={portId}>{t("account.editor.port")}</Label>
        <Input
          id={portId}
          type="number"
          className="tabular-nums"
          min={1}
          max={65535}
          required
          value={account[port] || ""}
          onChange={(e) => {
            const nextPort = Number(e.target.value);
            update({
              [port]: nextPort,
              [tls]: tlsForServerPort(kind, nextPort, account[tls]),
            });
          }}
        />
      </div>
      <div className="field">
        <Label htmlFor={encryptionId}>{t("account.editor.encryption")}</Label>
        <SelectField
          id={encryptionId}
          value={account[tls]}
          onValueChange={(value) =>
            update({
              [tls]: value,
              [port]: portForServerEncryption(
                kind,
                value as Account[typeof tls],
                account[port],
              ),
            })
          }
        >
          <SelectOption value="tls">TLS</SelectOption>
          <SelectOption value="starttls">STARTTLS</SelectOption>
        </SelectField>
      </div>
    </div>
  );
}
