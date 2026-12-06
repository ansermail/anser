import { describe, expect, it } from "vitest";
import {
  mcpAgentPrompt,
  mcpArgs,
  mcpCliCommand,
  mcpConfiguration,
  mcpPaths,
  mcpUniversalJson,
} from "./mcp-setup";

describe("MCP client setup", () => {
  it("builds read-only, writable and account-scoped argument arrays", () => {
    expect(mcpArgs()).toEqual(["--mcp"]);
    expect(mcpArgs({ writable: true })).toEqual(["--mcp", "--mcp-write"]);
    expect(mcpArgs({ writable: true, accountId: "work-1" })).toEqual([
      "--mcp",
      "--mcp-write",
      "--mcp-account",
      "work-1",
    ]);
  });

  it("uses the current Windows user in PowerShell, and a literal path in JSON", () => {
    expect(mcpConfiguration("windows", "codex")).toContain(
      '"$env:LOCALAPPDATA\\雁信\\anser.exe"',
    );
    expect(
      JSON.parse(
        mcpUniversalJson({
          platform: "windows",
          writable: true,
        }),
      ).mcpServers.anser,
    ).toEqual({ command: mcpPaths.windows, args: ["--mcp", "--mcp-write"] });
  });

  it("generates a universal bilingual AI auto-setup prompt with embedded JSON", () => {
    const zh = mcpAgentPrompt(
      {
        platform: "macos",
        customPath: "/Applications/雁信.app/Contents/MacOS/anser",
        writable: true,
      },
      "zh-CN",
    );
    expect(zh).toContain("stdio");
    expect(zh).toContain("--mcp-write");
    expect(zh).toContain('"mcpServers"');
    const en = mcpAgentPrompt({ platform: "linux" }, "en");
    expect(en).toContain("/usr/bin/anser");
    expect(en).toContain("list_accounts");
  });

  it("quotes custom PowerShell and POSIX paths without expanding their contents", () => {
    expect(
      mcpCliCommand("claude", {
        platform: "windows",
        customPath: "C:\\O'Brien\\anser.exe",
      }),
    ).toContain("'C:\\O''Brien\\anser.exe'");
    expect(
      mcpCliCommand("codex", {
        platform: "linux",
        customPath: "/opt/O'Brien/$anser.AppImage",
        writable: true,
      }),
    ).toBe(
      `codex mcp add anser -- '/opt/O'"'"'Brien/$anser.AppImage' --mcp --mcp-write`,
    );
  });

  it("preserves a full macOS path in the OpenCode command", () => {
    expect(mcpConfiguration("macos", "opencode")).toBe(
      `opencode mcp add anser -- '${mcpPaths.macos}' --mcp`,
    );
  });
});
