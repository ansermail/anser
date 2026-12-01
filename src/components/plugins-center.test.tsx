// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { expect, it, vi } from "vitest";
import { PluginsCenter } from "./plugins-center";

const call = vi.hoisted(() => vi.fn());
vi.mock("@/lib/api", () => ({ call, native: true }));

it("confirms the GitHub package and opens its declared web tag provider settings", async () => {
  const repo = "ansermail/anser-plugin-netease-tags";
  const manifest = {
    id: "io.github.ansermail.netease-tags",
    name: { en: "NetEase Tags Test", "zh-CN": "测试网易标签" },
    description: { en: "NetEase plugin fixture" },
    version: "2.0.0",
    permissions: ["web.session.request", "mail.tags.project"],
    contributes: {
      kind: "webTagProvider",
      configuration: {
        accountTypes: [{ provider: "netease" }],
        domains: ["163.com"],
      },
    },
  };
  const bundle = { manifest, source: { kind: "github", repo } };
  let installed = false;
  call.mockImplementation(async (command: string) => {
    switch (command) {
      case "plugin_installed":
        return {
          items: installed ? [{ package: bundle, enabled: true }] : [],
        };
      case "plugin_community":
        return {
          items: [
            {
              repo,
              name: "测试网易标签",
              author: "ansermail",
              description: null,
            },
          ],
          hasMore: false,
        };
      case "plugin_prepare_github":
        return { package: bundle, token: "candidate-token", update: false };
      case "plugin_tag_status":
        return { statuses: [], localSync: false };
      case "plugin_check_update":
        return null;
      case "plugin_commit":
        installed = true;
        return;
      default:
        throw new Error(command);
    }
  });

  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  const element = document.createElement("div");
  document.body.append(element);
  const root = createRoot(element);
  const changed = vi.fn();
  async function press(text: string) {
    const button = [...document.querySelectorAll("button")].find(
      (node) => node.textContent?.trim() === text,
    );
    expect(button, text).toBeTruthy();
    await act(async () => button!.click());
  }
  try {
    await act(async () =>
      root.render(
        <PluginsCenter data={{ accounts: [] }} onChanged={changed} />,
      ),
    );
    const community = [...element.querySelectorAll("button")].find(
      (node) =>
        node.getAttribute("role") === "tab" && node.textContent === "社区",
    );
    expect(community).toBeTruthy();
    await act(async () =>
      community!.dispatchEvent(
        new MouseEvent("mousedown", { bubbles: true, button: 0 }),
      ),
    );
    await act(async () => new Promise((resolve) => setTimeout(resolve, 10)));
    await press("安装");
    await press("继续");
    expect(call).toHaveBeenCalledWith("plugin_prepare_github", { repo });
    expect(call).not.toHaveBeenCalledWith("plugin_commit", expect.anything());
    expect(document.querySelector("[role=dialog]")?.textContent).toContain(
      "163.com",
    );
    await press("安装并启用");
    expect(call).toHaveBeenCalledWith("plugin_commit", {
      token: "candidate-token",
      enabled: true,
    });
    expect(changed).toHaveBeenCalledTimes(1);
    expect(element.textContent).toContain("测试网易标签");
    await press("详情");
    expect(element.textContent).toContain(
      "先在「设置与账号」添加此插件支持的邮箱",
    );
    expect(element.textContent).toContain("同步为本地标签");
  } finally {
    await act(async () => root.unmount());
    element.remove();
    call.mockReset();
  }
});

it("offers an upgrade on the installed card and clears it after confirmation", async () => {
  const id = "io.github.example.plugin";
  const bundle = {
    source: { kind: "github", repo: "example/anser-plugin" },
    manifest: {
      id,
      name: { en: "Example plugin" },
      description: { en: "Plugin fixture" },
      version: "1.0.0",
      permissions: [],
      contributes: { kind: "settingsPanel", content: { en: "Example" } },
    },
  };
  const updated = {
    ...bundle,
    manifest: { ...bundle.manifest, version: "1.1.0" },
  };
  let upgraded = false;
  call.mockImplementation(async (command: string) => {
    switch (command) {
      case "plugin_installed":
        return {
          items: [
            { enabled: false, package: upgraded ? updated : bundle },
            {
              enabled: true,
              package: {
                source: { kind: "local" },
                manifest: { ...bundle.manifest, id: "io.example.local" },
              },
            },
          ],
        };
      case "plugin_check_update":
        return upgraded ? null : updated.manifest.version;
      case "plugin_prepare_update":
        return { token: "update-token", package: updated, update: true };
      case "plugin_commit":
        upgraded = true;
        return;
      default:
        throw new Error(command);
    }
  });

  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  const element = document.createElement("div");
  document.body.append(element);
  const root = createRoot(element);
  const upgradeSelector = 'button[aria-label="可升级至 1.1.0"]';
  try {
    await act(async () =>
      root.render(
        <PluginsCenter data={{ accounts: [] }} onChanged={() => {}} />,
      ),
    );
    expect(call).toHaveBeenCalledWith("plugin_check_update", { id });
    expect(call).not.toHaveBeenCalledWith("plugin_check_update", {
      id: "io.example.local",
    });
    const upgrade = element.querySelector<HTMLButtonElement>(upgradeSelector);
    expect(upgrade).toBeTruthy();
    expect(call).not.toHaveBeenCalledWith("plugin_prepare_update", { id });
    await act(async () => upgrade!.click());
    expect(call).toHaveBeenCalledWith("plugin_prepare_update", { id });
    expect(call).not.toHaveBeenCalledWith("plugin_commit", expect.anything());
    const dialog = document.querySelector('[role="dialog"]');
    expect(dialog?.textContent).toContain("1.1.0");
    const confirm = [...(dialog?.querySelectorAll("button") ?? [])].find(
      (button) => button.textContent === "更新",
    );
    expect(confirm).toBeTruthy();
    await act(async () => confirm!.click());
    expect(call).toHaveBeenCalledWith("plugin_commit", {
      token: "update-token",
      enabled: true,
    });
    expect(element.textContent).toContain("1.1.0");
    expect(element.querySelector(upgradeSelector)).toBeNull();
  } finally {
    await act(async () => root.unmount());
    element.remove();
    call.mockReset();
  }
});
