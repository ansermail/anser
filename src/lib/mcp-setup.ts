import { isLinux, isWindows } from "./platform";

export const mcpPlatforms = {
  macos: "macOS",
  windows: "Windows",
  linux: "Linux",
} as const;
export type McpPlatform = keyof typeof mcpPlatforms;

export function localMcpPlatform(): McpPlatform {
  if (isWindows()) return "windows";
  return isLinux() ? "linux" : "macos";
}

export const mcpPaths = {
  macos: "/Applications/雁信.app/Contents/MacOS/anser",
  windows: "C:\\Users\\YourName\\AppData\\Local\\雁信\\anser.exe",
  linux: "/usr/bin/anser",
};

export const mcpClients = {
  prompt: "AI Auto-Setup",
  generic: "Generic JSON",
  fields: "Manual Fields",
  codex: "Codex",
  claude: "Claude Code",
  cursor: "Cursor / Claude Desktop",
  opencode: "OpenCode v2",
} as const;
export type McpClient = keyof typeof mcpClients;

export type McpCliClient = "codex" | "claude" | "opencode";

export type McpSetupOptions = {
  platform: McpPlatform;
  customPath?: string;
  writable?: boolean;
  accountId?: string;
};

export function mcpBinaryPath(platform: McpPlatform, customPath = "") {
  return customPath.trim() || mcpPaths[platform];
}

export function mcpArgs(
  options: { writable?: boolean; accountId?: string } = {},
) {
  const args = ["--mcp"];
  if (options.writable) args.push("--mcp-write");
  const account = options.accountId?.trim();
  if (account) args.push("--mcp-account", account);
  return args;
}

function quoteShellArg(value: string, platform: McpPlatform) {
  if (platform === "windows") {
    return "'" + value.replaceAll("'", "''") + "'";
  }
  return "'" + value.replaceAll("'", "'\"'\"'") + "'";
}

export function mcpUniversalJson(options: McpSetupOptions) {
  const command = mcpBinaryPath(options.platform, options.customPath);
  const args = mcpArgs(options);
  return JSON.stringify({ mcpServers: { anser: { command, args } } }, null, 2);
}

export function mcpAgentPrompt(
  options: McpSetupOptions,
  language: "zh-CN" | "en",
) {
  const command = mcpBinaryPath(options.platform, options.customPath);
  const args = mcpArgs(options);
  const json = mcpUniversalJson(options);
  const argsJson = JSON.stringify(args);
  if (language === "en") {
    const modeNote = options.writable
      ? "Write mode is enabled (--mcp-write): Anser can manage flags, local tags/folders, drafts and Workbench items, and sends an existing draft only via the explicit send_draft tool. It never auto-resends when the outcome is uncertain."
      : "Read-only mode is enabled by default. Append --mcp-write to args later if you want to allow tags, drafts or Workbench edits.";
    return [
      "Please connect Anser's local stdio MCP server in your current client:",
      "- Server name: anser",
      "- Transport: stdio",
      `- Command: ${command}`,
      `- Args: ${argsJson}`,
      "",
      modeNote,
      "",
      "Standard mcpServers JSON:",
      json,
      "",
      "After configuring it, call list_accounts or get_mailbox_overview to verify the connection.",
    ].join("\n");
  }
  const modeNote = options.writable
    ? "当前已开启写入权限（--mcp-write）：支持标记邮件、标签与本地归档、草稿与工作台读写；对外发信仅在显式调用 send_draft 发送已有草稿时执行，结果不明的发送绝不自动重发。"
    : "当前为默认只读模式；如需标签归档、草稿或工作台写入，可在 args 中追加 --mcp-write。";
  return [
    "请帮我把雁信（Anser）本机 stdio MCP 服务接入你当前的客户端：",
    "- 服务名称：anser",
    "- 传输方式：stdio",
    `- 命令路径：${command}`,
    `- 启动参数：${argsJson}`,
    "",
    modeNote,
    "",
    "通用 mcpServers JSON 参考：",
    json,
    "",
    "配置完成后，请调用 list_accounts 或 get_mailbox_overview 验证连接是否正常。",
  ].join("\n");
}

export function mcpCliCommand(client: McpCliClient, options: McpSetupOptions) {
  const { platform, customPath = "" } = options;
  const trimmedPath = customPath.trim();
  let binaryArg: string;
  if (platform === "windows" && !trimmedPath) {
    binaryArg = '"$env:LOCALAPPDATA\\雁信\\anser.exe"';
  } else {
    binaryArg = quoteShellArg(mcpBinaryPath(platform, trimmedPath), platform);
  }
  const trailingArgs = mcpArgs(options)
    .map((arg) =>
      /^[a-zA-Z0-9._:/-]+$/.test(arg) ? arg : quoteShellArg(arg, platform),
    )
    .join(" ");
  const prefix = {
    codex: "codex mcp add anser",
    claude: "claude mcp add --transport stdio --scope local anser",
    opencode: "opencode mcp add anser",
  }[client];
  return `${prefix} -- ${binaryArg} ${trailingArgs}`;
}

export function mcpConfiguration(
  platform: McpPlatform,
  client: McpClient,
  customPath = "",
  extra: {
    writable?: boolean;
    accountId?: string;
    language?: "zh-CN" | "en";
  } = {},
) {
  const options: McpSetupOptions = {
    platform,
    customPath,
    writable: extra.writable,
    accountId: extra.accountId,
  };
  if (client === "prompt") {
    return mcpAgentPrompt(options, extra.language ?? "zh-CN");
  }
  if (client === "generic" || client === "cursor" || client === "fields") {
    return mcpUniversalJson(options);
  }
  return mcpCliCommand(client, options);
}
