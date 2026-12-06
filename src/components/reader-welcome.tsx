import { useEffect, useState, type PointerEvent, type Ref } from "react";
import {
  ArrowRight,
  ArrowUpRight,
  Braces,
  Check,
  Copy,
  Inbox,
  Plug,
  Plus,
  Settings2,
  ShieldCheck,
  SlidersHorizontal,
  Sparkles,
} from "lucide-react";
import { toast } from "sonner";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogHeader,
  DialogTitle,
  DialogTrigger,
} from "@/components/ui/dialog";
import { Label } from "@/components/ui/label";
import {
  Select,
  SelectContent,
  SelectGroup,
  SelectItem,
  SelectTrigger,
  SelectValue,
} from "@/components/ui/select";
import { Switch } from "@/components/ui/switch";
import { Tabs, TabsContent, TabsList, TabsTrigger } from "@/components/ui/tabs";
import {
  Tooltip,
  TooltipContent,
  TooltipTrigger,
} from "@/components/ui/tooltip";
import {
  localMcpPlatform,
  mcpAgentPrompt,
  mcpArgs,
  mcpBinaryPath,
  mcpCliCommand,
  mcpPlatforms,
  mcpUniversalJson,
  type McpCliClient,
} from "@/lib/mcp-setup";
import { call } from "@/lib/api";
import { copyText } from "@/lib/clipboard";
import { interfaceLanguage, t } from "@/lib/i18n";

function InlineCopyButton({
  text,
  label,
  toastMessage,
}: {
  text: string;
  label: string;
  toastMessage?: string;
}) {
  const [copied, setCopied] = useState(false);
  async function handleCopy() {
    if (await copyText(text)) {
      setCopied(true);
      if (toastMessage) toast.success(toastMessage);
      window.setTimeout(() => setCopied(false), 1800);
    } else {
      toast.error(t("reader.mcp.copyFailed"));
    }
  }
  return (
    <Button
      type="button"
      variant="ghost"
      size="sm"
      className="h-7 gap-1.5 px-2 text-xs"
      onClick={() => void handleCopy()}
    >
      {copied ? <Check size={13} /> : <Copy size={13} />}
      <span>{label}</span>
    </Button>
  );
}

export function ReaderWelcome({
  hasAccounts,
  unread,
  syncing,
  syncEmail,
  showBrowserNote,
  onOpenActivity,
  logoRef,
  onAddAccount,
  onOpenDemo,
}: {
  hasAccounts: boolean;
  unread: number;
  syncing: boolean;
  syncEmail: string;
  showBrowserNote: boolean;
  onOpenActivity?: () => void;
  logoRef: Ref<HTMLButtonElement>;
  onAddAccount: () => void;
  onOpenDemo: () => void;
}) {
  const [welcomeHour, setWelcomeHour] = useState(() => new Date().getHours());
  const [welcomeRipple, setWelcomeRipple] = useState(0);
  const [mcpDialogOpen, setMcpDialogOpen] = useState(false);
  const [mcpWritable, setMcpWritable] = useState(false);
  const [mcpCliClient, setMcpCliClient] = useState<McpCliClient>("claude");

  useEffect(() => {
    const updateHour = () => {
      const next = new Date().getHours();
      setWelcomeHour((current) => (current === next ? current : next));
    };
    const timer = window.setInterval(updateHour, 60_000);
    const onVisibility = () => {
      if (document.visibilityState === "visible") updateHour();
    };
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.clearInterval(timer);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);

  function welcomeGreeting(hour: number) {
    if (hour >= 5 && hour < 11) return t("app.goodMorning");
    if (hour >= 11 && hour < 14) return t("app.goodMidday");
    if (hour >= 14 && hour < 18) return t("app.goodAfternoon");
    if (hour >= 18 && hour < 23) return t("app.goodEvening");
    return t("app.quietNight");
  }

  function handleWelcomePointerMove(event: PointerEvent<HTMLDivElement>) {
    if (event.pointerType === "touch") return;
    const rect = event.currentTarget.getBoundingClientRect();
    if (!rect.width || !rect.height) return;
    const nx = Math.max(
      -1,
      Math.min(1, ((event.clientX - rect.left) / rect.width - 0.5) * 2),
    );
    const ny = Math.max(
      -1,
      Math.min(1, ((event.clientY - rect.top) / rect.height - 0.5) * 2),
    );
    event.currentTarget.style.setProperty("--wx", nx.toFixed(3));
    event.currentTarget.style.setProperty("--wy", ny.toFixed(3));
  }

  function resetWelcomePointer(event: PointerEvent<HTMLDivElement>) {
    event.currentTarget.style.setProperty("--wx", "0");
    event.currentTarget.style.setProperty("--wy", "0");
  }

  const lang = interfaceLanguage() === "en" ? "en" : "zh-CN";
  const guidePath = `${import.meta.env.BASE_URL}mcp/?lang=${lang}`;
  const guideUrl = `https://anser.chaizhou.cn${guidePath}`;
  const platform = localMcpPlatform();
  const [executablePath, setExecutablePath] = useState("");
  useEffect(() => {
    if (showBrowserNote) return;
    let active = true;
    void call<string>("mcp_executable_path")
      .then((value) => {
        if (active) setExecutablePath(value);
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  }, [showBrowserNote]);

  const setupOptions = {
    platform,
    customPath: executablePath,
    writable: mcpWritable,
  };
  const binaryPath = mcpBinaryPath(platform, executablePath);
  const argsList = mcpArgs({ writable: mcpWritable });
  const promptText = mcpAgentPrompt(setupOptions, lang);
  const jsonText = mcpUniversalJson(setupOptions);
  const cliText = mcpCliCommand(mcpCliClient, setupOptions);

  async function quickCopyPrompt() {
    if (
      await copyText(
        mcpAgentPrompt({ platform, customPath: executablePath }, lang),
      )
    ) {
      toast.success(t("reader.mcp.copiedPrompt"));
    } else {
      toast.error(t("reader.mcp.copyFailed"));
    }
  }

  async function quickCopyJson() {
    if (
      await copyText(mcpUniversalJson({ platform, customPath: executablePath }))
    ) {
      toast.success(t("reader.mcp.copiedJson"));
    } else {
      toast.error(t("reader.mcp.copyFailed"));
    }
  }

  return (
    <div
      className="reader-welcome"
      onPointerMove={handleWelcomePointerMove}
      onPointerLeave={resetWelcomePointer}
    >
      <div
        className="welcome-art"
        data-syncing={syncing || syncEmail ? "true" : undefined}
      >
        <span className="welcome-aura" aria-hidden="true" />
        {welcomeRipple > 0 && (
          <span
            key={welcomeRipple}
            className="welcome-ripples"
            aria-hidden="true"
          >
            <span className="welcome-ripple one" />
            <span className="welcome-ripple two" />
          </span>
        )}
        <span className="welcome-parallax-core">
          <span className="welcome-logo-float">
            <Tooltip>
              <TooltipTrigger asChild>
                <Button
                  type="button"
                  variant="ghost"
                  className="welcome-logo-trigger"
                  ref={logoRef}
                  aria-label={
                    onOpenActivity ? t("mail.activity.open") : t("app.name")
                  }
                  onClick={
                    onOpenActivity ??
                    (() => setWelcomeRipple((count) => count + 1))
                  }
                >
                  <img
                    src={`${import.meta.env.BASE_URL}app-icon.png`}
                    alt=""
                    draggable={false}
                  />
                </Button>
              </TooltipTrigger>
              <TooltipContent side="bottom" sideOffset={8}>
                {onOpenActivity ? t("mail.activity.open") : t("app.name")}
              </TooltipContent>
            </Tooltip>
          </span>
        </span>
        <span className="welcome-parallax-inner" aria-hidden="true">
          <span className="orbit-wrap one">
            <span className="orbit one">
              <span className="art-dot dot-one" />
            </span>
          </span>
        </span>
        <span className="welcome-parallax-outer" aria-hidden="true">
          <span className="orbit-wrap two">
            <span className="orbit two">
              <span className="art-dot dot-two" />
            </span>
          </span>
        </span>
      </div>
      {syncing || syncEmail ? (
        <span className="eyebrow eyebrow-syncing">
          <span className="welcome-sync-dot" aria-hidden="true" />
          {syncEmail
            ? t("mail.sync.checkingAccount", {
                value0: syncEmail,
              })
            : t("mail.sync.checkingMail")}
        </span>
      ) : (
        <span className="eyebrow">{t("mail.activity.welcomeTagline")}</span>
      )}
      <h1>
        {hasAccounts
          ? welcomeGreeting(welcomeHour)
          : t("reader.mailThoughtfullyOrganized")}
      </h1>
      <p className="tabular-nums">
        {hasAccounts
          ? syncing || syncEmail
            ? t("mail.folder.checkingMailboxesNewMessages")
            : unread === 1
              ? t("mail.list.unreadMessageWaitingSelect")
              : unread > 1
                ? t("mail.list.unreadMessagesWaitingSelect", {
                    value0: unread,
                  })
                : t("reader.caughtMakeRoomWhat")
          : t("mail.folder.bringMailboxesTogetherGive")}
      </p>
      {!hasAccounts && (
        <div className="welcome-actions">
          <Button onClick={onAddAccount}>
            <Plus size={16} />
            {t("mail.folder.connectMyMailbox")}
          </Button>
          <Button variant="ghost" onClick={onOpenDemo}>
            {t("reader.first")}
            <ArrowRight size={15} />
          </Button>
        </div>
      )}
      <div className="welcome-features">
        <span>
          <Inbox size={17} />
          {t("reader.multipleAccounts")}
        </span>
        <span>
          <SlidersHorizontal size={17} />
          {t("reader.automaticFiling")}
        </span>
        <span>
          <ShieldCheck size={17} />
          {t("app.saveLocally")}
        </span>
      </div>
      <div className="welcome-mcp">
        <span className="welcome-mcp-label">
          <Plug size={13} aria-hidden="true" />
          <span>{t("reader.mcp.title")}</span>
        </span>
        <div className="welcome-mcp-actions">
          <Button
            type="button"
            variant="secondary"
            size="sm"
            className="h-7 gap-1.5 rounded-md px-2.5 text-xs font-normal"
            onClick={() => void quickCopyPrompt()}
          >
            <Sparkles size={12} aria-hidden="true" />
            {t("reader.mcp.copyPrompt")}
          </Button>
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-7 gap-1.5 rounded-md px-2 text-xs font-normal text-muted-foreground hover:text-foreground"
            onClick={() => void quickCopyJson()}
          >
            <Braces size={12} aria-hidden="true" />
            {t("reader.mcp.copyJson")}
          </Button>
          <Dialog open={mcpDialogOpen} onOpenChange={setMcpDialogOpen}>
            <DialogTrigger asChild>
              <Button
                type="button"
                variant="ghost"
                size="sm"
                className="h-7 gap-1.5 rounded-md px-2 text-xs font-normal text-muted-foreground hover:text-foreground"
              >
                <Settings2 size={12} aria-hidden="true" />
                {t("reader.mcp.configure")}
              </Button>
            </DialogTrigger>
            <DialogContent className="mcp-setup-dialog sm:max-w-[540px]">
              <DialogHeader>
                <DialogTitle className="flex items-center gap-2">
                  <Plug size={16} aria-hidden="true" />
                  <span>{t("reader.mcp.dialogTitle")}</span>
                  <Badge variant="secondary" className="font-normal">
                    {mcpPlatforms[platform]}
                    {!executablePath ? ` · ${t("reader.mcp.example")}` : ""}
                  </Badge>
                </DialogTitle>
                <DialogDescription>
                  {t("reader.mcp.dialogDesc")}
                </DialogDescription>
              </DialogHeader>
              <div className="mcp-dialog-permission">
                <div className="min-w-0 flex-1 space-y-0.5">
                  <Label
                    htmlFor="welcome-mcp-write"
                    className="text-sm font-medium"
                  >
                    {t("reader.mcp.allowWrite")}
                  </Label>
                  <p className="text-xs leading-relaxed text-muted-foreground">
                    {mcpWritable
                      ? t("reader.mcp.writeHint")
                      : t("reader.mcp.readOnlyHint")}
                  </p>
                </div>
                <Switch
                  id="welcome-mcp-write"
                  checked={mcpWritable}
                  onCheckedChange={setMcpWritable}
                />
              </div>
              <Tabs defaultValue="prompt" className="mcp-dialog-tabs">
                <TabsList className="grid w-full grid-cols-4">
                  <TabsTrigger value="prompt" className="text-xs">
                    {t("reader.mcp.tabPrompt")}
                  </TabsTrigger>
                  <TabsTrigger value="json" className="text-xs">
                    {t("reader.mcp.tabJson")}
                  </TabsTrigger>
                  <TabsTrigger value="fields" className="text-xs">
                    {t("reader.mcp.tabFields")}
                  </TabsTrigger>
                  <TabsTrigger value="cli" className="text-xs">
                    {t("reader.mcp.tabCli")}
                  </TabsTrigger>
                </TabsList>
                <TabsContent value="prompt" className="space-y-2 pt-2">
                  <p className="text-xs leading-relaxed text-muted-foreground">
                    {t("reader.mcp.promptHint")}
                  </p>
                  <div className="mcp-dialog-code">
                    <div className="mcp-dialog-code-head">
                      <span>{t("reader.mcp.tabPrompt")}</span>
                      <InlineCopyButton
                        text={promptText}
                        label={t("reader.mcp.copy")}
                        toastMessage={t("reader.mcp.copiedPrompt")}
                      />
                    </div>
                    <pre>
                      <code>{promptText}</code>
                    </pre>
                  </div>
                </TabsContent>
                <TabsContent value="json" className="space-y-2 pt-2">
                  <p className="text-xs leading-relaxed text-muted-foreground">
                    {t("reader.mcp.jsonHint")}
                  </p>
                  <div className="mcp-dialog-code">
                    <div className="mcp-dialog-code-head">
                      <span>mcpServers JSON</span>
                      <InlineCopyButton
                        text={jsonText}
                        label={t("reader.mcp.copy")}
                        toastMessage={t("reader.mcp.copiedJson")}
                      />
                    </div>
                    <pre>
                      <code>{jsonText}</code>
                    </pre>
                  </div>
                </TabsContent>
                <TabsContent value="fields" className="space-y-2.5 pt-2">
                  <p className="text-xs leading-relaxed text-muted-foreground">
                    {t("reader.mcp.fieldsHint")}
                  </p>
                  <div className="mcp-dialog-fields">
                    <div className="mcp-dialog-field-row">
                      <span className="mcp-dialog-field-label">
                        {t("reader.mcp.fieldTransport")}
                      </span>
                      <code className="mcp-dialog-field-value">stdio</code>
                    </div>
                    <div className="mcp-dialog-field-row">
                      <span className="mcp-dialog-field-label">
                        {t("reader.mcp.fieldCommand")}
                      </span>
                      <div className="mcp-dialog-field-copy">
                        <code>{binaryPath}</code>
                        <InlineCopyButton
                          text={binaryPath}
                          label={t("reader.mcp.copy")}
                          toastMessage={t("reader.mcp.copiedField")}
                        />
                      </div>
                    </div>
                    <div className="mcp-dialog-field-row">
                      <span className="mcp-dialog-field-label">
                        {t("reader.mcp.fieldArgs")}
                      </span>
                      <div className="mcp-dialog-field-copy">
                        <code>{argsList.join(" ")}</code>
                        <InlineCopyButton
                          text={argsList.join(" ")}
                          label={t("reader.mcp.copy")}
                          toastMessage={t("reader.mcp.copiedField")}
                        />
                      </div>
                    </div>
                  </div>
                </TabsContent>
                <TabsContent value="cli" className="space-y-2.5 pt-2">
                  <div className="flex items-center justify-between gap-3">
                    <p className="text-xs leading-relaxed text-muted-foreground">
                      {t("reader.mcp.cliHint")}
                    </p>
                    <Select
                      value={mcpCliClient}
                      onValueChange={(value) =>
                        setMcpCliClient(value as McpCliClient)
                      }
                    >
                      <SelectTrigger
                        size="sm"
                        className="w-[144px] shrink-0"
                        aria-label={t("reader.mcp.clientLabel")}
                      >
                        <SelectValue />
                      </SelectTrigger>
                      <SelectContent>
                        <SelectGroup>
                          <SelectItem value="claude">Claude Code</SelectItem>
                          <SelectItem value="codex">Codex</SelectItem>
                          <SelectItem value="opencode">OpenCode v2</SelectItem>
                        </SelectGroup>
                      </SelectContent>
                    </Select>
                  </div>
                  <div className="mcp-dialog-code">
                    <div className="mcp-dialog-code-head">
                      <span>
                        {platform === "windows" ? "PowerShell" : "Shell"}
                      </span>
                      <InlineCopyButton
                        text={cliText}
                        label={t("reader.mcp.copy")}
                        toastMessage={t("reader.mcp.copiedField")}
                      />
                    </div>
                    <pre>
                      <code>{cliText}</code>
                    </pre>
                  </div>
                </TabsContent>
              </Tabs>
              <div className="mcp-dialog-footer">
                <Button
                  variant="link"
                  size="sm"
                  className="h-auto p-0 text-xs"
                  asChild
                >
                  <a
                    href={showBrowserNote ? guidePath : guideUrl}
                    onClick={
                      showBrowserNote
                        ? undefined
                        : (event) => {
                            event.preventDefault();
                            void call("open_mail_link", {
                              url: guideUrl,
                            }).catch(() =>
                              toast.error(t("reader.mcp.openFailed")),
                            );
                          }
                    }
                  >
                    {t("reader.mcp.guide")}
                    <ArrowUpRight size={13} aria-hidden="true" />
                  </a>
                </Button>
              </div>
            </DialogContent>
          </Dialog>
        </div>
      </div>
      {showBrowserNote && (
        <small className="browser-note">
          {t("reader.browserPreviewDesktopApp")}
        </small>
      )}
    </div>
  );
}
