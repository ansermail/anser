import { useEffect, useState } from "react";
import {
  ArrowDown,
  ArrowLeft,
  CalendarDays,
  Check,
  Copy,
  Github,
  Globe,
  LockKeyhole,
  Mail,
  ShieldCheck,
  Sparkles,
  Terminal,
  Trash2,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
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
import { ToggleGroup, ToggleGroupItem } from "@/components/ui/toggle-group";
import { copyText } from "@/lib/clipboard";
import {
  localMcpPlatform,
  mcpAgentPrompt,
  mcpArgs,
  mcpBinaryPath,
  mcpCliCommand,
  mcpPaths,
  mcpPlatforms,
  mcpUniversalJson,
  type McpCliClient,
  type McpPlatform,
} from "@/lib/mcp-setup";
import zh from "@/locales/site.zh-CN.json";
import en from "@/locales/site.en.json";

const base = import.meta.env.BASE_URL;
const repository = "https://github.com/ansermail/anser";

type CopyKey = keyof typeof zh;

type ToolSpec = {
  name: string;
  desc: CopyKey;
  write: boolean;
  destructive?: boolean;
  params: string[];
};

const toolGroups: {
  id: string;
  title: CopyKey;
  subtitle: CopyKey;
  icon: typeof Mail;
  tools: ToolSpec[];
}[] = [
  {
    id: "mail-read",
    title: "mcpMail",
    subtitle: "mcpMailRead",
    icon: Mail,
    tools: [
      {
        name: "list_accounts",
        desc: "mcpToolListAccounts",
        write: false,
        params: [],
      },
      {
        name: "list_folders",
        desc: "mcpToolListFolders",
        write: false,
        params: ["accountId?"],
      },
      {
        name: "get_mailbox_overview",
        desc: "mcpToolGetOverview",
        write: false,
        params: ["accountId?"],
      },
      {
        name: "get_mail_activity",
        desc: "mcpToolGetActivity",
        write: false,
        params: ["year?", "accountId?"],
      },
      {
        name: "list_tags",
        desc: "mcpToolListTags",
        write: false,
        params: ["accountId?"],
      },
      {
        name: "search_mail",
        desc: "mcpToolSearchMail",
        write: false,
        params: [
          "text?",
          "field?",
          "tag?",
          "attachmentsOnly?",
          "unreadOnly?",
          "dateFrom?",
          "cursor?",
        ],
      },
      {
        name: "get_mail",
        desc: "mcpToolGetMail",
        write: false,
        params: ["mailId"],
      },
      {
        name: "get_conversation",
        desc: "mcpToolGetConversation",
        write: false,
        params: ["mailId", "includeBodies?"],
      },
      {
        name: "list_drafts",
        desc: "mcpToolListDrafts",
        write: false,
        params: ["accountId?", "limit?"],
      },
      {
        name: "get_draft",
        desc: "mcpToolGetDraft",
        write: false,
        params: ["draftId"],
      },
    ],
  },
  {
    id: "mail-write",
    title: "mcpMail",
    subtitle: "mcpMailWrite",
    icon: Mail,
    tools: [
      {
        name: "set_mail_flags",
        desc: "mcpToolSetFlags",
        write: true,
        params: ["mailId | mailIds", "read?", "starred?"],
      },
      {
        name: "manage_mail_tag",
        desc: "mcpToolManageTag",
        write: true,
        params: ["action", "tag", "mailIds?", "createIfMissing?"],
      },
      {
        name: "file_mail_local",
        desc: "mcpToolFileLocal",
        write: true,
        params: ["mailIds", "folder", "mode?", "createIfMissing?"],
      },
      {
        name: "create_draft",
        desc: "mcpToolCreateDraft",
        write: true,
        params: [
          "requestId",
          "body",
          "accountId?",
          "replyToMailId?",
          "replyAll?",
          "to?",
          "subject?",
        ],
      },
      {
        name: "update_draft",
        desc: "mcpToolUpdateDraft",
        write: true,
        params: ["draftId", "to?", "cc?", "subject?", "body?"],
      },
      {
        name: "delete_draft",
        desc: "mcpToolDeleteDraft",
        write: true,
        destructive: true,
        params: ["draftId"],
      },
      {
        name: "send_draft",
        desc: "mcpToolSendDraft",
        write: true,
        destructive: true,
        params: ["draftId"],
      },
      {
        name: "unsubscribe_mail",
        desc: "mcpToolUnsubscribe",
        write: true,
        destructive: true,
        params: ["mailId"],
      },
    ],
  },
  {
    id: "workbench-read",
    title: "mcpWorkbench",
    subtitle: "mcpWorkRead",
    icon: CalendarDays,
    tools: [
      {
        name: "list_work_projects",
        desc: "mcpToolProjects",
        write: false,
        params: [],
      },
      {
        name: "list_work_items",
        desc: "mcpToolItems",
        write: false,
        params: [
          "dateFrom?",
          "dateTo?",
          "project?",
          "status?",
          "important?",
          "urgent?",
          "mailId?",
        ],
      },
      {
        name: "get_work_item",
        desc: "mcpToolItem",
        write: false,
        params: ["id"],
      },
      {
        name: "get_work_report",
        desc: "mcpToolReport",
        write: false,
        params: ["dateFrom", "dateTo", "project?"],
      },
    ],
  },
  {
    id: "workbench-write",
    title: "mcpWorkbench",
    subtitle: "mcpWorkWrite",
    icon: CalendarDays,
    tools: [
      {
        name: "save_work_item",
        desc: "mcpToolSaveItem",
        write: true,
        params: [
          "id",
          "revision",
          "title?",
          "date?",
          "time?",
          "reminderMinutes?",
          "checklist?",
          "mailId?",
        ],
      },
      {
        name: "save_work_project",
        desc: "mcpToolSaveProject",
        write: true,
        params: ["id", "revision", "name"],
      },
      {
        name: "delete_work_item",
        desc: "mcpToolDeleteItem",
        write: true,
        destructive: true,
        params: ["id", "revision"],
      },
      {
        name: "delete_work_project",
        desc: "mcpToolDeleteProject",
        write: true,
        destructive: true,
        params: ["id", "revision"],
      },
    ],
  },
];

function CopyButton({ text, copy }: { text: string; copy: typeof zh }) {
  const [result, setResult] = useState<boolean | null>(null);
  return (
    <Button
      type="button"
      size="sm"
      variant="ghost"
      className="mcp-copy-btn"
      onClick={async () => {
        const ok = await copyText(text);
        setResult(ok);
        if (ok) window.setTimeout(() => setResult(null), 1800);
      }}
    >
      {result ? <Check size={14} /> : <Copy size={14} />}
      <span role="status">
        {result === null
          ? copy.mcpCopy
          : result
            ? copy.mcpCopied
            : copy.mcpCopyFailed}
      </span>
    </Button>
  );
}

type Language = "zh-CN" | "en";

function initialLanguage(): Language {
  const query = new URLSearchParams(location.search).get("lang");
  if (query === "en" || query === "zh-CN") return query;
  try {
    return localStorage.getItem("anser-site-language") === "en"
      ? "en"
      : "zh-CN";
  } catch {
    return "zh-CN";
  }
}

export function McpGuide() {
  const [language, setLanguage] = useState(initialLanguage);
  const copy = language === "en" ? en : zh;
  const [platform, setPlatform] = useState<McpPlatform>(localMcpPlatform);
  const [method, setMethod] = useState<"prompt" | "json" | "fields" | "cli">(
    "prompt",
  );
  const [cliClient, setCliClient] = useState<McpCliClient>("claude");
  const [writable, setWritable] = useState(false);
  const [accountId, setAccountId] = useState("");
  const [path, setPath] = useState("");
  const [toolFilter, setToolFilter] = useState<"all" | "read" | "write">("all");

  const options = {
    platform,
    customPath: path,
    writable,
    accountId,
  };
  const binaryPath = mcpBinaryPath(platform, path);
  const argsList = mcpArgs({ writable, accountId });
  const promptText = mcpAgentPrompt(options, language);
  const jsonText = mcpUniversalJson(options);
  const cliText = mcpCliCommand(cliClient, options);

  useEffect(() => {
    document.documentElement.lang = language;
    document.title = `${copy.mcpTitle} · Anser`;
  }, [language, copy.mcpTitle]);

  function changeLanguage() {
    const next = language === "en" ? "zh-CN" : "en";
    setLanguage(next);
    const url = new URL(location.href);
    url.searchParams.set("lang", next);
    history.replaceState(null, "", url);
    try {
      localStorage.setItem("anser-site-language", next);
    } catch {
      /* Keep in memory if storage is blocked. */
    }
  }

  const home = `${base}?lang=${language}`;
  const cliHelp = {
    claude: copy.mcpClaudeHelp,
    codex: copy.mcpCodexHelp,
    opencode: copy.mcpOpenCodeHelp,
  }[cliClient];

  const accessCards = [
    [copy.mcpAccessReadTitle, copy.mcpPermissions],
    [copy.mcpAccessAccountTitle, copy.mcpAccountScope],
    [copy.mcpAccessDirTitle, copy.mcpDirectory],
    [copy.mcpAccessSafetyTitle, copy.mcpDesktopActions],
    [copy.mcpAccessPrivacyTitle, copy.mcpPrivacy],
    [copy.mcpAccessVerifyTitle, copy.mcpVerify],
  ];

  const examples = [
    [
      copy.mcpFlowTriageTitle,
      copy.mcpFlowTriagePrompt,
      "get_mailbox_overview → search_mail → get_conversation",
    ],
    [
      copy.mcpFlowOrganizeTitle,
      copy.mcpFlowOrganizePrompt,
      "search_mail → manage_mail_tag → file_mail_local",
    ],
    [
      copy.mcpFlowTaskTitle,
      copy.mcpFlowTaskPrompt,
      "search_mail → get_mail → save_work_item",
    ],
    [
      copy.mcpFlowReplyTitle,
      copy.mcpFlowReplyPrompt,
      "get_conversation → create_draft",
    ],
    [
      copy.mcpFlowActivityTitle,
      copy.mcpFlowActivityPrompt,
      "get_mail_activity → search_mail",
    ],
    [
      copy.mcpFlowReportTitle,
      copy.mcpFlowReportPrompt,
      "get_work_report → get_work_item → create_draft",
    ],
  ];

  return (
    <div className="anser-site dark mcp-guide">
      <div className="site-header-wrap">
        <header className="mcp-wrap site-header">
          <a href={home} className="site-brand">
            <img src={`${base}app-icon.png`} width={38} height={38} alt="" />
            <span>
              {language === "en" ? (
                <span className="site-wordmark">
                  Anser<span className="brand-dot">.</span>
                </span>
              ) : (
                <>
                  {copy.name}
                  <span className="site-wordmark">
                    Anser<span className="brand-dot">.</span>
                  </span>
                </>
              )}
            </span>
          </a>
          <div className="site-header-actions">
            <Button asChild size="sm" variant="ghost">
              <a href={home}>
                <ArrowLeft size={14} />
                {copy.mcpHome}
              </a>
            </Button>
            <Button size="sm" variant="ghost" onClick={changeLanguage}>
              <Globe size={14} />
              <span>{copy.language}</span>
            </Button>
          </div>
        </header>
      </div>

      <section className="mcp-cover">
        <div className="mcp-wrap mcp-hero">
          <div className="mcp-lead">
            <div className="mcp-kicker">
              <Terminal size={14} />
              <span>MODEL CONTEXT PROTOCOL · 26 LOCAL TOOLS</span>
            </div>
            <h1>{copy.mcpHeadline}</h1>
            <p>{copy.mcpIntro}</p>
            <div className="mcp-hero-badges">
              <span>stdio · Local-only</span>
              <span>14 Read / 26 Write</span>
              <span>0 Auto-resend</span>
              <span>0 Auto-send</span>
            </div>
            <nav aria-label={copy.mcpTitle}>
              {[
                [copy.mcpTools, "tools"],
                [copy.mcpAccess, "access"],
                [copy.mcpExamples, "examples"],
              ].map(([label, id]) => (
                <a key={id} href={`#${id}`}>
                  {label}
                  <ArrowDown size={13} />
                </a>
              ))}
            </nav>
          </div>

          <section id="setup" className="mcp-setup">
            <div className="mcp-setup-head">
              <h2>{copy.mcpSetup}</h2>
              <Badge variant="outline" className="mcp-mode-badge tabular-nums">
                {writable ? "26 Tools" : "14 Read-only"}
              </Badge>
            </div>
            <p className="mcp-setup-sub">{copy.mcpPrerequisite}</p>

            <div className="mcp-controls-row">
              <div className="mcp-control-block">
                <span id="mcp-os-label" className="mcp-control-label">
                  {copy.mcpOs}
                </span>
                <ToggleGroup
                  type="single"
                  size="sm"
                  variant="outline"
                  value={platform}
                  aria-labelledby="mcp-os-label"
                  onValueChange={(v) => {
                    if (v) {
                      setPlatform(v as McpPlatform);
                      setPath("");
                    }
                  }}
                >
                  {Object.entries(mcpPlatforms).map(([id, name]) => (
                    <ToggleGroupItem key={id} value={id}>
                      {name}
                    </ToggleGroupItem>
                  ))}
                </ToggleGroup>
              </div>
              <div className="mcp-write-switch">
                <div className="min-w-0 flex-1">
                  <Label
                    htmlFor="mcp-guide-write"
                    className="mcp-control-label"
                  >
                    {copy.mcpWriteToggle}
                  </Label>
                  <p className="mcp-switch-desc">
                    {writable
                      ? copy.mcpWriteToggleDescWrite
                      : copy.mcpWriteToggleDescRead}
                  </p>
                </div>
                <Switch
                  id="mcp-guide-write"
                  checked={writable}
                  onCheckedChange={setWritable}
                />
              </div>
            </div>

            <div className="mcp-inputs-grid">
              <div className="mcp-path">
                <Label htmlFor="mcp-path">{copy.mcpPath}</Label>
                <Input
                  id="mcp-path"
                  value={path}
                  placeholder={mcpPaths[platform]}
                  onChange={(e) => setPath(e.target.value)}
                  spellCheck={false}
                />
              </div>
              <div className="mcp-path">
                <Label htmlFor="mcp-account">{copy.mcpAccountFilter}</Label>
                <Input
                  id="mcp-account"
                  value={accountId}
                  placeholder={copy.mcpAccountPlaceholder}
                  onChange={(e) => setAccountId(e.target.value)}
                  spellCheck={false}
                />
              </div>
            </div>
            <p className="mcp-hint">
              {
                {
                  macos: copy.mcpMacPath,
                  windows: copy.mcpWinPath,
                  linux: copy.mcpLinuxPath,
                }[platform]
              }
            </p>

            <Tabs
              value={method}
              onValueChange={(v) =>
                setMethod(v as "prompt" | "json" | "fields" | "cli")
              }
              className="mcp-method-tabs"
            >
              <TabsList className="grid w-full grid-cols-4">
                <TabsTrigger value="prompt">{copy.mcpMethodPrompt}</TabsTrigger>
                <TabsTrigger value="json">{copy.mcpMethodJson}</TabsTrigger>
                <TabsTrigger value="fields">{copy.mcpMethodFields}</TabsTrigger>
                <TabsTrigger value="cli">{copy.mcpMethodCli}</TabsTrigger>
              </TabsList>

              <TabsContent value="prompt" className="mcp-method-panel">
                <div className="mcp-codebox">
                  <div>
                    <span>{copy.mcpMethodPrompt}</span>
                    <CopyButton
                      key={promptText}
                      text={promptText}
                      copy={copy}
                    />
                  </div>
                  <pre>
                    <code>{promptText}</code>
                  </pre>
                </div>
                <p className="mcp-method-help">{copy.mcpPromptHelp}</p>
              </TabsContent>

              <TabsContent value="json" className="mcp-method-panel">
                <div className="mcp-codebox">
                  <div>
                    <span>mcpServers JSON</span>
                    <CopyButton key={jsonText} text={jsonText} copy={copy} />
                  </div>
                  <pre>
                    <code>{jsonText}</code>
                  </pre>
                </div>
                <p className="mcp-method-help">{copy.mcpGenericHelp}</p>
              </TabsContent>

              <TabsContent value="fields" className="mcp-method-panel">
                <div className="mcp-fields-list">
                  <div className="mcp-field-item">
                    <span>{copy.mcpFieldTransport}</span>
                    <code>stdio</code>
                  </div>
                  <div className="mcp-field-item">
                    <span>{copy.mcpFieldCommand}</span>
                    <div>
                      <code>{binaryPath}</code>
                      <CopyButton
                        key={binaryPath}
                        text={binaryPath}
                        copy={copy}
                      />
                    </div>
                  </div>
                  <div className="mcp-field-item">
                    <span>{copy.mcpFieldArgs}</span>
                    <div>
                      <code>{argsList.join(" ")}</code>
                      <CopyButton
                        key={argsList.join(" ")}
                        text={argsList.join(" ")}
                        copy={copy}
                      />
                    </div>
                  </div>
                </div>
                <p className="mcp-method-help">{copy.mcpFieldsHelp}</p>
              </TabsContent>

              <TabsContent value="cli" className="mcp-method-panel">
                <div className="mcp-cli-select-row">
                  <span id="mcp-cli-label" className="mcp-control-label">
                    {copy.mcpClient}
                  </span>
                  <Select
                    value={cliClient}
                    onValueChange={(v) => setCliClient(v as McpCliClient)}
                  >
                    <SelectTrigger
                      size="sm"
                      className="w-[168px]"
                      aria-labelledby="mcp-cli-label"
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
                <div className="mcp-codebox">
                  <div>
                    <span>
                      {platform === "windows" ? "PowerShell" : copy.mcpShell}
                    </span>
                    <CopyButton key={cliText} text={cliText} copy={copy} />
                  </div>
                  <pre>
                    <code>{cliText}</code>
                  </pre>
                </div>
                <p className="mcp-method-help">{cliHelp}</p>
              </TabsContent>
            </Tabs>
          </section>
        </div>
      </section>

      <main className="mcp-wrap mcp-manual" id="main">
        <aside>
          <nav aria-label={copy.mcpTools}>
            <a href="#setup">
              <Terminal size={14} />
              {copy.mcpSetup}
            </a>
            <a href="#mail-read">
              <Mail size={14} />
              {copy.mcpMail} (18)
            </a>
            <a href="#workbench-read">
              <CalendarDays size={14} />
              {copy.mcpWorkbench} (8)
            </a>
            <a href="#access">
              <ShieldCheck size={14} />
              {copy.mcpAccess}
            </a>
            <a href="#examples">
              <Sparkles size={14} />
              {copy.mcpExamples}
            </a>
          </nav>
        </aside>

        <div className="mcp-reference">
          <div id="tools" className="mcp-tools-header">
            <h2>{copy.mcpTools}</h2>
            <ToggleGroup
              type="single"
              size="sm"
              variant="outline"
              value={toolFilter}
              onValueChange={(v) => {
                if (v) setToolFilter(v as "all" | "read" | "write");
              }}
            >
              <ToggleGroupItem value="all">{copy.mcpFilterAll}</ToggleGroupItem>
              <ToggleGroupItem value="read">
                {copy.mcpFilterRead}
              </ToggleGroupItem>
              <ToggleGroupItem value="write">
                {copy.mcpFilterWrite}
              </ToggleGroupItem>
            </ToggleGroup>
          </div>

          {toolGroups.map(({ id, title, subtitle, icon: Icon, tools }) => {
            const visible = tools.filter((item) =>
              toolFilter === "all"
                ? true
                : toolFilter === "read"
                  ? !item.write
                  : item.write,
            );
            if (visible.length === 0) return null;
            return (
              <section id={id} key={id} className="mcp-tool-group">
                <div className="mcp-tool-group-head">
                  <h3>
                    <Icon size={17} />
                    <span>{copy[title]}</span>
                  </h3>
                  <p>{copy[subtitle]}</p>
                </div>
                <dl>
                  {visible.map((tool) => (
                    <div key={tool.name}>
                      <dt>
                        <code>{tool.name}</code>
                        <div className="mcp-tool-badges">
                          <span data-write={tool.write}>
                            {tool.write && <LockKeyhole size={11} />}
                            {tool.write ? copy.mcpWrite : copy.mcpRead}
                          </span>
                          {tool.destructive && (
                            <span data-destructive="true">
                              <Trash2 size={11} />
                              {copy.mcpDestructive}
                            </span>
                          )}
                        </div>
                      </dt>
                      <dd>
                        <p>{copy[tool.desc]}</p>
                        {tool.params.length > 0 && (
                          <div className="mcp-param-list">
                            {tool.params.map((param) => (
                              <code key={param}>{param}</code>
                            ))}
                          </div>
                        )}
                      </dd>
                    </div>
                  ))}
                </dl>
              </section>
            );
          })}

          <section id="access" className="mcp-access">
            <h2>{copy.mcpAccess}</h2>
            <div className="mcp-access-grid">
              {accessCards.map(([heading, body]) => (
                <article key={heading}>
                  <h3>{heading}</h3>
                  <p>{body}</p>
                </article>
              ))}
            </div>
          </section>

          <section id="examples" className="mcp-examples">
            <h2>{copy.mcpExamples}</h2>
            <div className="mcp-examples-grid">
              {examples.map(([title, prompt, chain]) => (
                <article key={title}>
                  <div>
                    <h3>{title}</h3>
                    <CopyButton copy={copy} text={prompt} />
                  </div>
                  <p>{prompt}</p>
                  <code>{chain}</code>
                </article>
              ))}
            </div>
          </section>
        </div>
      </main>

      <footer className="mcp-wrap site-footer">
        <div className="site-footer-top">
          <a href={home} className="site-brand">
            <img src={`${base}app-icon.png`} width={34} height={34} alt="" />
            <span>
              {copy.name}
              <small>{copy.tagline}</small>
            </span>
          </a>
          <div>
            <a href={home}>{copy.mcpHome}</a>
            <a href={repository} target="_blank" rel="noreferrer">
              <Github size={14} />
              {copy.source}
            </a>
            <a href={`${base}privacy/`}>{copy.privacy}</a>
            <a href={`${base}terms/`}>{copy.terms}</a>
          </div>
        </div>
      </footer>
    </div>
  );
}
