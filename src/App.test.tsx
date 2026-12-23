// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { beforeEach, afterEach, describe, it, expect, vi } from "vitest";
import App from "./App";
import { setInterfaceLanguage } from "./lib/i18n";
import { enterDemo, leaveDemo, snapshot } from "./lib/api";
import * as api from "./lib/api";
import type { Detail, Preferences, Query, RemoteFolder } from "./lib/types";
import { toast } from "sonner";
import { resetThemeForTest } from "./lib/theme";
const notificationFixture = vi.hoisted(() => ({
  open: (_token: string) => {},
}));
vi.mock("./hooks/use-notification-mail", () => ({
  useNotificationMail: (_enabled: boolean, open: (token: string) => void) => {
    notificationFixture.open = open;
  },
}));

let root: Root;
let host: HTMLDivElement;
const localQuery: Query = {
  view: "local",
  accountId: "",
  folder: "",
  search: "",
  limit: 200,
  unreadOnly: false,
};
async function click(element: Element | null) {
  expect(element).not.toBeNull();
  await act(async () => {
    element!.dispatchEvent(
      new MouseEvent("mousedown", { bubbles: true, button: 0 }),
    );
    (element as HTMLElement).click();
  });
}
function nav(title: string) {
  return (
    [...host.querySelectorAll("button.nav-item")].find((b) =>
      [...b.querySelectorAll("span")].some(
        (span) => span.childNodes[0]?.textContent === title,
      ),
    ) ?? null
  );
}
function filter(title: string) {
  return (
    [...host.querySelectorAll(".list-filters button")].find(
      (b) => b.textContent === title,
    ) ?? null
  );
}
function sectionTrigger(title: string) {
  return host.querySelector(
    `.nav-section-heading button[aria-label="${title}"]`,
  );
}
async function setInputValue(input: HTMLInputElement, value: string) {
  await act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )!.set!.call(input, value);
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
}
it("collapses account, local storage and tag sections from their headings", async () => {
  for (const [label, content] of [
    ["我的账号", ".account-nav"],
    ["保存在这台设备", ".sidebar-folder-nav"],
    ["标签", ".sidebar-tag-nav"],
  ]) {
    const trigger = sectionTrigger(label);
    expect(trigger?.getAttribute("aria-expanded")).toBe("true");
    await click(trigger);
    expect(trigger?.getAttribute("aria-expanded")).toBe("false");
    expect(host.querySelector(content)?.hasAttribute("hidden")).toBe(true);
    await click(trigger);
    expect(trigger?.getAttribute("aria-expanded")).toBe("true");
    expect(host.querySelector(content)?.hasAttribute("hidden")).toBe(false);
  }
});
it("shows provider marks instead of color dots for sidebar accounts", async () => {
  const rows = [...host.querySelectorAll(".account-navigation .account-item")];
  expect(rows.length).toBeGreaterThan(0);
  for (const row of rows) {
    expect(row.querySelector(".mail-provider-icon")).not.toBeNull();
    expect(row.querySelector(".account-dot")).toBeNull();
  }
});
it("opens common account actions from the sidebar context menu", async () => {
  const row = host.querySelector(".account-navigation")!;
  const folderToggle = row.querySelector(
    'button[aria-label^="展开 "]',
  ) as HTMLButtonElement;
  expect(folderToggle.getAttribute("aria-expanded")).toBe("false");
  await act(async () => {
    row.dispatchEvent(
      new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        button: 2,
        clientX: 20,
        clientY: 20,
      }),
    );
  });
  const items = [
    ...document.querySelectorAll<HTMLElement>(
      '[data-slot="context-menu-item"]',
    ),
  ];
  expect(items.map((item) => item.textContent?.trim())).toEqual(
    expect.arrayContaining([
      "编辑账号配置",
      "新建远程文件夹",
      "特殊文件夹",
      "立即检查收件箱",
      "暂停收取",
      "本地保存设置",
      "移除账号…",
    ]),
  );
  expect(
    items
      .find((item) => item.textContent?.trim() === "新建远程文件夹")
      ?.hasAttribute("data-disabled"),
  ).toBe(true);
  expect(folderToggle.getAttribute("aria-expanded")).toBe("false");

  await click(
    items.find((item) => item.textContent?.trim() === "编辑账号配置")!,
  );
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain(
    "编辑邮箱配置",
  );
});
it("tracks fading edges on the mail and settings scroll viewports", async () => {
  const scroll = (element: HTMLElement, offset: number) => {
    element.scrollTop = offset;
    element.dispatchEvent(new Event("scroll"));
  };
  const setOverflow = (element: HTMLElement) => {
    Object.defineProperties(element, {
      clientHeight: { value: 200 },
      scrollHeight: { value: 500 },
    });
  };
  const mail = host.querySelector<HTMLElement>(".mail-rows")!;
  setOverflow(mail);
  scroll(mail, 150);
  expect(mail.hasAttribute("data-scroll-fade-top")).toBe(true);
  expect(mail.hasAttribute("data-scroll-fade-bottom")).toBe(true);

  await click(nav("设置与账号"));
  expect(mail.hasAttribute("data-scroll-fade-top")).toBe(false);
  expect(mail.hasAttribute("data-scroll-fade-bottom")).toBe(false);
  const settings = host.querySelector<HTMLElement>(".settings-panels")!;
  setOverflow(settings);
  scroll(settings, 0);
  expect(settings.hasAttribute("data-scroll-fade-top")).toBe(false);
  expect(settings.hasAttribute("data-scroll-fade-bottom")).toBe(true);
  scroll(settings, 300);
  expect(settings.hasAttribute("data-scroll-fade-top")).toBe(true);
  expect(settings.hasAttribute("data-scroll-fade-bottom")).toBe(false);
});
it("keeps mail-row selection in the keyboard tab order", async () => {
  const checkbox = host.querySelector<HTMLButtonElement>(
    '.row-check [role="checkbox"]',
  )!;
  expect(checkbox.tabIndex).toBe(0);
  await act(async () => checkbox.focus());
  expect(document.activeElement).toBe(checkbox);
  expect(checkbox.getAttribute("aria-checked")).toBe("false");

  await act(async () => {
    checkbox.dispatchEvent(
      new MouseEvent("click", { bubbles: true, detail: 0 }),
    );
  });
  expect(checkbox.getAttribute("aria-checked")).toBe("true");
  expect(document.activeElement).toBe(checkbox);
});
it("creates a local tag, assigns it from the reader and filters the list", async () => {
  await click(host.querySelector('button[aria-label="新增标签"]'));
  const input = document.querySelector(
    'input[aria-label="标签名称"]',
  ) as HTMLInputElement;
  await setInputValue(input, "重要客户");
  await click(
    [...document.querySelectorAll('[role="dialog"] button')].find(
      (button) => button.textContent === "创建标签",
    ) || null,
  );
  await vi.waitFor(() =>
    expect(
      [...host.querySelectorAll("button.tag-item")].some(
        (button) => button.textContent?.trim() === "重要客户",
      ),
    ).toBe(true),
  );

  await click(host.querySelector("button.mail-row-main"));
  const more = host.querySelector('[aria-label="更多邮件操作"]')!;
  await act(async () =>
    more.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
    ),
  );
  await click(
    [...document.querySelectorAll('[role="menuitem"]')].find(
      (item) => item.textContent === "管理标签",
    ) || null,
  );
  const tagRow = [...document.querySelectorAll(".tag-selection-row")].find(
    (row) => row.textContent?.includes("重要客户"),
  )!;
  await click(tagRow.querySelector('[role="checkbox"]'));
  await click(
    [...document.querySelectorAll('[role="dialog"] button')].find(
      (button) => button.textContent === "保存标签",
    ) || null,
  );
  await vi.waitFor(() =>
    expect(document.querySelector('[role="dialog"]')).toBeNull(),
  );

  await click(
    [...host.querySelectorAll("button.tag-item")].find(
      (button) => button.textContent?.trim() === "重要客户",
    ) || null,
  );
  await vi.waitFor(() =>
    expect(host.querySelectorAll(".mail-row")).toHaveLength(1),
  );
  expect(host.querySelector(".mail-row-tags")?.getAttribute("title")).toContain(
    "重要客户",
  );
  expect(host.querySelector(".tag-item .tag-dot")).not.toBeNull();
  expect(nav("全部邮件")?.classList.contains("active")).toBe(false);
  expect(nav("重要客户")?.classList.contains("active")).toBe(true);
  await click(host.querySelector("button.mail-row-main"));
  await vi.waitFor(() =>
    expect(
      host.querySelector(".message-metadata .message-tags")?.textContent,
    ).toContain("重要客户"),
  );
  expect(host.querySelector(".message-title-row .message-tags")).toBeNull();
});
it("creates an empty local folder from the saved section", async () => {
  await click(host.querySelector('button[aria-label="新建本地文件夹"]'));
  const input = document.querySelector(
    'input[aria-label="本地文件夹名称"]',
  ) as HTMLInputElement;
  expect(document.querySelector('[role="dialog"]')).toBeNull();
  expect(input.closest(".sidebar-folder-nav")).not.toBeNull();
  const trash = nav("本地废纸篓");
  expect(trash).not.toBeNull();
  expect(
    trash!.compareDocumentPosition(input) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  await setInputValue(input, "客户资料");
  await act(async () => {
    input.focus();
    input.blur();
  });
  await vi.waitFor(() => expect(nav("客户资料")).not.toBeNull());
  expect(
    document.querySelector('input[aria-label="本地文件夹名称"]'),
  ).toBeNull();

  await click(nav("客户资料"));
  await vi.waitFor(() =>
    expect(host.querySelectorAll(".mail-row")).toHaveLength(0),
  );
  expect(nav("客户资料")?.classList.contains("active")).toBe(true);

  await click(host.querySelector('button[aria-label="新建本地文件夹"]'));
  const duplicateInput = document.querySelector(
    'input[aria-label="本地文件夹名称"]',
  ) as HTMLInputElement;
  await setInputValue(duplicateInput, "客户资料");
  await act(async () => {
    duplicateInput.focus();
    duplicateInput.blur();
  });
  await vi.waitFor(() =>
    expect(
      duplicateInput.closest(".sidebar-folder-nav")?.textContent,
    ).toContain("已有同名本地文件夹"),
  );
  expect(document.querySelector('[role="dialog"]')).toBeNull();
});
it("explains an empty search without discarding the opened message and offers filter recovery", async () => {
  await click(host.querySelector("button.mail-row-main"));
  const previous = host.querySelector(".message-title-row h1")?.textContent;
  const input = host.querySelector(
    '[aria-label="搜索邮件"]',
  ) as HTMLInputElement;
  await act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )!.set!.call(input, "no-matching-mail-ux-1108");
    input.dispatchEvent(new Event("input", { bubbles: true }));
    await new Promise((resolve) => setTimeout(resolve, 250));
  });
  await vi.waitFor(() =>
    expect(host.querySelector(".list-empty")?.textContent).toContain(
      "没有找到邮件",
    ),
  );
  expect(host.querySelector(".message-title-row h1")?.textContent).toBe(
    previous,
  );
  expect(host.querySelector(".reader-search-notice")?.textContent).toContain(
    "不在当前搜索结果中",
  );
  expect(host.querySelector(".search-scope")?.textContent).toContain(
    "排除已发送",
  );
  await click(
    [...host.querySelectorAll(".list-empty button")].find(
      (button) => button.textContent === "检查筛选条件",
    ) || null,
  );
  expect(document.querySelector('[role="dialog"]')?.textContent).toContain(
    "排除已发送邮件",
  );
  await act(async () =>
    document
      .querySelector('[role="dialog"]')!
      .dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
      ),
  );
  await click(
    [...host.querySelectorAll(".list-empty button")].find(
      (button) => button.textContent === "清除搜索",
    ) || null,
  );
  await vi.waitFor(() =>
    expect(host.querySelector(".reader-search-notice")).toBeNull(),
  );
});

it("keeps daily reading actions direct and groups local and server operations in More", async () => {
  await click(host.querySelector("button.mail-row-main"));
  expect(
    host.querySelector('.reader-toolbar [aria-label="回复"]'),
  ).not.toBeNull();
  expect(
    host.querySelector('.reader-toolbar [title="导出完整原始邮件"]'),
  ).toBeNull();
  const more = host.querySelector('[aria-label="更多邮件操作"]')!;
  await act(async () =>
    more.dispatchEvent(
      new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
    ),
  );
  const menu = document.querySelector('[role="menu"]')!;
  expect(menu.textContent).toContain("本地整理与导出");
  expect(menu.textContent).toContain("打印这封邮件");
  expect(menu.textContent).toContain("服务器文件夹操作");
  expect(menu.textContent).toContain("复制到服务器文件夹");
});
it("shows the all-folder unread count beside All Mail", async () => {
  const seed = await snapshot(localQuery);
  seed.messages[0].sourceFolder = "Archive";
  localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
  api.restoreDemo();
  await click(nav("全部邮件"));
  expect(nav("全部邮件")?.querySelector("em")?.textContent).toBe("3");
  await click(filter("未读"));
  expect(
    host.querySelector(".list-heading > div > span")?.textContent,
  ).toContain("3");
});
async function seedReplyThread() {
  const seed = await snapshot(localQuery);
  const mail = seed.messages[0];
  mail.messageId = "<root@example.com>";
  seed.messages.push({
    ...mail,
    id: "older-reply",
    messageId: "<older@example.com>",
    inReplyTo: [mail.messageId],
    references: [mail.messageId],
    date: new Date(new Date(mail.date).getTime() - 1000).toISOString(),
  });
  localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
  api.restoreDemo();
}
async function chooseListMode(label: string) {
  await act(async () => {
    host
      .querySelector('[aria-label="邮件显示方式"]')!
      .dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
      );
  });
  await click(
    [...document.querySelectorAll('[role="menuitemradio"]')].find(
      (item) => item.textContent === label,
    ) ?? null,
  );
}
async function seedLargeMailbox(count = 205) {
  const seed = await snapshot(localQuery);
  const mail = seed.messages[0];
  const newest = new Date(mail.date).getTime();
  seed.messages = Array.from({ length: count }, (_, index) => ({
    ...mail,
    id: `page-${index}`,
    subject: `Pagination mail ${index}`,
    date: new Date(newest - index * 1000).toISOString(),
    messageId: `<page-${index}@example.com>`,
    isRead: false,
    starred: true,
  }));
  localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
  api.restoreDemo();
  await click(nav("本地存档"));
}
beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  vi.stubGlobal(
    "matchMedia",
    vi.fn(() => ({
      matches: false,
      addEventListener: vi.fn(),
      removeEventListener: vi.fn(),
    })),
  );
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  HTMLElement.prototype.scrollTo = vi.fn();
  HTMLElement.prototype.scrollIntoView = vi.fn();
  localStorage.clear();
  resetThemeForTest();
  enterDemo();
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await act(async () => {
    root.render(<App />);
  });
});
afterEach(async () => {
  await act(async () => toast.dismiss());
  // Sonner keeps its exit-animation timeout alive after an immediate unmount.
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 250));
  });
  await act(async () => root.unmount());
  host.remove();
  leaveDemo();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
});
it("keeps selection and keyboard focus across single-pane reading and navigation", async () => {
  vi.stubGlobal("innerWidth", 390);
  await act(async () => root.render(<App key="compact" />));
  const list = host.querySelector(".mail-rows")!;
  const row = list.querySelector("button.mail-row-main")!;
  await click(row);
  const back = host.querySelector(".reader-back");
  expect(document.activeElement).toBe(back);
  const toolbar = host.querySelector(".reader-toolbar")!;
  expect(
    back!.compareDocumentPosition(toolbar) & Node.DOCUMENT_POSITION_FOLLOWING,
  ).toBeTruthy();
  expect(toolbar.nextElementSibling?.classList.contains("sender-block")).toBe(
    true,
  );
  expect(list.closest("[inert]")).not.toBeNull();
  await click(back);
  expect(document.activeElement).toBe(row);
  expect(list.closest("[inert]")).toBeNull();
  await click(row);
  expect(
    host.querySelector(".mail-workspace")?.getAttribute("data-single"),
  ).toBe("reader");
  await act(async () => {
    window.dispatchEvent(
      new KeyboardEvent("keydown", { key: "k", ctrlKey: true, bubbles: true }),
    );
  });
  await act(
    async () =>
      new Promise<void>((resolve) => requestAnimationFrame(() => resolve())),
  );
  expect(document.activeElement).toBe(
    host.querySelector(".mail-search-row input"),
  );
  await click(host.querySelector(".message-list [data-slot=sidebar-trigger]"));
  const starred = [
    ...document.querySelectorAll(".navigation-drawer .nav-item"),
  ].find((e) => e.textContent?.includes("星标邮件"));
  await click(starred ?? null);
  expect(document.querySelector(".navigation-drawer")).toBeNull();
  expect(host.querySelector(".list-heading h1")?.textContent).toBe("星标邮件");
  expect(
    host.querySelector(".mail-workspace")?.getAttribute("data-single"),
  ).toBe("list");
});
it("expands a clipped subject and resets it on the next message", async () => {
  const height = Object.getOwnPropertyDescriptor(
    Element.prototype,
    "scrollHeight",
  )!.get!;
  vi.spyOn(Element.prototype, "scrollHeight", "get").mockImplementation(
    function (this: Element) {
      return this.classList.contains("reader-subject-clamped")
        ? 120
        : height.call(this);
    },
  );
  const rows = host.querySelectorAll("button.mail-row-main");
  await click(rows[0]);
  const toggle = host.querySelector(
    '.message-title-row button[aria-expanded="false"]',
  );
  await click(toggle);
  expect(toggle?.getAttribute("aria-expanded")).toBe("true");
  expect(host.querySelector(".reader-subject-clamped")).toBeNull();
  await click(rows[1]);
  expect(host.querySelector(".reader-subject-clamped")).not.toBeNull();
  expect(
    host.querySelector('.message-title-row button[aria-expanded="false"]'),
  ).not.toBeNull();
});
it("opens sidebar tools and reads the new folder while the startup mail page is pending", async () => {
  const readPage = api.mailPage;
  let finishStartup!: () => void;
  const startup = new Promise<void>((resolve) => {
    finishStartup = resolve;
  });
  const pages = vi
    .spyOn(api, "mailPage")
    .mockImplementation(async (q, cursor) => {
      if (q.view === "all") await startup;
      return readPage(q, cursor);
    });
  try {
    await act(async () => root.unmount());
    root = createRoot(host);
    await act(async () => root.render(<App />));
    expect(pages).toHaveBeenCalledWith(
      expect.objectContaining({ view: "all" }),
    );

    await click(nav("设置与账号"));
    expect(nav("设置与账号")?.classList.contains("active")).toBe(true);
    await click(nav("通讯录"));
    expect(nav("通讯录")?.classList.contains("active")).toBe(true);
    await click(nav("过滤规则"));
    expect(nav("过滤规则")?.classList.contains("active")).toBe(true);
    await click(nav("星标邮件"));
    expect(pages).toHaveBeenCalledWith(
      expect.objectContaining({ view: "starred" }),
    );
    expect(host.querySelector(".mail-rows .mail-row-main")).not.toBeNull();
  } finally {
    await act(async () => finishStartup());
  }
  expect(host.querySelector(".list-heading h1")?.textContent).toBe("星标邮件");
});
it("renders plugin management directly in the settings category", async () => {
  expect(nav("插件")).toBeNull();

  await click(nav("设置与账号"));
  const pluginsTab = [...host.querySelectorAll('[role="tab"]')].find(
    (tab) => tab.textContent?.trim() === "插件",
  );
  await click(pluginsTab ?? null);
  const panel = host.querySelector('[role="tabpanel"]:not([hidden])');
  expect(panel?.getAttribute("aria-labelledby")).toBe(pluginsTab?.id);
  expect(panel?.textContent).toContain("桌面客户端支持安装插件");
  expect(panel?.textContent).not.toContain("打开插件中心");
  expect(host.querySelector("main h1")?.textContent).toBe("设置与账号");
});
it("hides the optional workbench and restores it from persisted preferences", async () => {
  await vi.waitFor(() => expect(nav("工作台")).not.toBeNull());
  await click(nav("设置与账号"));
  const preferencesTab = () =>
    [...host.querySelectorAll('[role="tab"]')].find((element) =>
      element.textContent?.includes("应用偏好"),
    ) || null;
  await click(preferencesTab());
  const toggle = host.querySelector<HTMLButtonElement>("#show-workbench")!;
  await vi.waitFor(() => expect(toggle.disabled).toBe(false));
  await click(toggle);
  await vi.waitFor(() => {
    expect(nav("工作台")).toBeNull();
  });
  expect((await api.call<Preferences>("get_preferences")).showWorkbench).toBe(
    false,
  );

  await act(async () => root.unmount());
  root = createRoot(host);
  await act(async () => root.render(<App />));
  await vi.waitFor(() => expect(nav("工作台")).toBeNull());
  await click(nav("设置与账号"));
  await click(preferencesTab());
  const restoredToggle =
    host.querySelector<HTMLButtonElement>("#show-workbench")!;
  await vi.waitFor(() => expect(restoredToggle.disabled).toBe(false));
  await click(restoredToggle);
  await vi.waitFor(() => expect(nav("工作台")).not.toBeNull());
  expect((await api.call<Preferences>("get_preferences")).showWorkbench).toBe(
    true,
  );
});
describe("mail reader tabs", () => {
  const tab = (name: string) =>
    [...host.querySelectorAll<HTMLButtonElement>('[role="tab"]')].find(
      (item) => item.textContent?.trim() === name,
    ) ?? null;
  async function openPreferences() {
    await click(nav("设置与账号"));
    await click(tab("应用偏好"));
    const toggle = host.querySelector<HTMLButtonElement>("#mail-tabs-enabled")!;
    await vi.waitFor(() => expect(toggle.disabled).toBe(false));
    return toggle;
  }
  const rows = () => [
    ...host.querySelectorAll<HTMLButtonElement>(".mail-row-main"),
  ];
  const subject = (row: HTMLButtonElement) =>
    row.querySelector(".row-subject-text")!.textContent!;
  const reading = () =>
    host.querySelector(".reader .message-title-row h1")?.textContent;
  const body = () => host.querySelector(".reader .message-body")?.textContent;
  async function mailboxRows() {
    await click(nav("全部邮件"));
    await vi.waitFor(() => expect(rows().length).toBeGreaterThanOrEqual(2));
    expect(host.querySelector(".mail-reader-tab-bar")).toBeNull();
    const [first, second] = rows().slice(0, 2).map(subject);
    const row = (name: string) =>
      rows().find((item) => subject(item) === name)!;
    return { first, second, row };
  }
  it("persists the preference but clears open tabs on restart", async () => {
    const enabled = await openPreferences();
    const stalePreferences = await api.call<Preferences>("get_preferences");
    expect(enabled.getAttribute("aria-checked")).toBe("false");
    await click(enabled);
    await api.call("save_preferences", { preferences: stalePreferences });
    expect(
      (await api.call<Preferences>("get_preferences")).mailTabsEnabled,
    ).toBe(true);
    const { first, row } = await mailboxRows();
    await click(row(first));
    expect(tab(first)).not.toBeNull();
    await act(async () => root.unmount());
    root = createRoot(host);
    await act(async () => root.render(<App />));
    expect(host.querySelector(".mail-reader-tab-bar")).toBeNull();
    const restored = await openPreferences();
    expect(restored.getAttribute("aria-checked")).toBe("true");
    await click(restored);
    await click(nav("全部邮件"));
    await vi.waitFor(() => expect(rows().length).toBeGreaterThanOrEqual(2));
    await click(row(first));
    expect(host.querySelector(".mail-reader-tab-bar")).toBeNull();
    expect(
      (await api.call<Preferences>("get_preferences")).mailTabsEnabled,
    ).toBe(false);
  });
  // Full reader swaps and Radix menus took 6.5–7.2s on hosted macOS.
  const tabInteractionTimeout = process.env.CI ? 15_000 : 5_000;
  it(
    "switches the rendered body and keeps open tabs across folders",
    async () => {
      await click(await openPreferences());
      const { first, second, row } = await mailboxRows();
      await click(row(first));
      expect(reading()).toBe(first);
      expect(body()).toContain("周末愉快");
      await click(row(second));
      expect(reading()).toBe(second);
      expect(body()).toContain("把好的想法放在一起");
      expect(tab(second)?.getAttribute("aria-selected")).toBe("true");
      await click(tab(first));
      expect(body()).toContain("周末愉快");
      expect(body()).not.toContain("把好的想法放在一起");
      await click(tab(second));
      expect(body()).toContain("把好的想法放在一起");
      await act(async () => {
        row(first).dispatchEvent(
          new MouseEvent("contextmenu", {
            bubbles: true,
            cancelable: true,
            button: 2,
          }),
        );
      });
      const menuItem = [...document.querySelectorAll('[role="menuitem"]')].find(
        (item) => item.textContent?.trim() === "在新标签页打开",
      );
      await click(menuItem ?? null);
      expect(reading()).toBe(first);
      expect(body()).toContain("周末愉快");
      expect(host.querySelectorAll(".mail-reader-tab-close")).toHaveLength(2);
      await click(nav("星标邮件"));
      expect(tab(first)?.getAttribute("aria-selected")).toBe("true");
      expect(reading()).toBe(first);
      await click(host.querySelector(`[aria-label="关闭标签页：${first}"]`));
      expect(tab(first)).toBeNull();
      expect(reading()).toBe(second);
      expect(body()).toContain("把好的想法放在一起");
      await click(host.querySelector(`[aria-label="关闭标签页：${second}"]`));
      expect(host.querySelector(".mail-reader-tab-bar")).toBeNull();
      expect(body()).toBeUndefined();
    },
    tabInteractionTimeout,
  );
  it(
    "closes tabs relative to the context menu target",
    async () => {
      await click(await openPreferences());
      const { first, second, row } = await mailboxRows();
      await click(row(first));
      await click(row(second));
      await click(tab(first));
      async function tabMenu(
        name: string,
        action: string,
        disabled: string[] = [],
      ) {
        await act(async () => {
          tab(name)!.dispatchEvent(
            new MouseEvent("contextmenu", {
              bubbles: true,
              cancelable: true,
              button: 2,
            }),
          );
        });
        const items = [...document.querySelectorAll('[role="menuitem"]')];
        expect(
          items
            .filter((item) => item.getAttribute("aria-disabled") === "true")
            .map((item) => item.textContent),
        ).toEqual(disabled);
        await click(items.find((item) => item.textContent === action) ?? null);
      }
      await tabMenu(second, "关闭左侧标签页", ["关闭右侧标签页"]);
      expect(tab(first)).toBeNull();
      expect(body()).toContain("把好的想法放在一起");
      await click(row(first));
      await tabMenu(second, "关闭右侧标签页", ["关闭左侧标签页"]);
      expect(tab(first)).toBeNull();
      expect(reading()).toBe(second);
      await click(row(first));
      await tabMenu(first, "关闭其他标签页", ["关闭右侧标签页"]);
      expect(tab(second)).toBeNull();
      expect(body()).toContain("周末愉快");
      await click(row(second));
      await tabMenu(first, "关闭标签页", ["关闭左侧标签页"]);
      expect(reading()).toBe(second);
      await tabMenu(second, "关闭全部标签页", [
        "关闭其他标签页",
        "关闭左侧标签页",
        "关闭右侧标签页",
      ]);
      expect(host.querySelector(".mail-reader-tab-bar")).toBeNull();
      expect(body()).toBeUndefined();
    },
    tabInteractionTimeout,
  );
});
it("persists the AI switch, blocks model actions and restores their settings when enabled", async () => {
  const preferences = await api.call<Preferences>("get_preferences");
  const config = await api.call("save_translation_settings", {
    config: { model: "test-model", baseUrl: "https://example.com/v1" },
  });
  const tab = (name: string) =>
    [...host.querySelectorAll('[role="tab"]')].find((element) =>
      element.textContent?.includes(name),
    ) ?? null;
  await click(nav("设置与账号"));
  await click(tab("应用偏好"));
  const toggle = () => host.querySelector<HTMLButtonElement>("#ai-enabled")!;
  expect(toggle().getAttribute("aria-checked")).toBe("true");
  await click(toggle());
  expect(toggle().getAttribute("aria-checked")).toBe("false");
  await api.call("save_preferences", { preferences });
  expect(await api.call<Preferences>("get_preferences")).toMatchObject({
    aiEnabled: false,
  });
  for (const command of [
    "run_mail_ai",
    "get_translation_models",
    "translate_mail_parts",
    "test_translation_settings",
    "save_translation_settings",
  ]) {
    await expect(api.call(command)).rejects.toThrow("AI 功能已关闭");
  }
  expect(await api.call("get_translation_settings")).toEqual(config);

  await act(async () => root.unmount());
  root = createRoot(host);
  await act(async () => root.render(<App />));
  await click(host.querySelector("button.mail-row-main"));
  await vi.waitFor(() =>
    expect(host.querySelector(".translatable-mail-body")).not.toBeNull(),
  );
  expect(host.querySelector('button[aria-label="翻译"]')).toBeNull();
  expect(host.querySelector('button[aria-label="生成邮件摘要"]')).toBeNull();
  await click(nav("设置与账号"));
  await click(tab("阅读与写信"));
  expect(host.querySelector("#translation-model")).toBeNull();
  await click(tab("应用偏好"));
  expect(toggle().getAttribute("aria-checked")).toBe("false");
  await click(toggle());
  await click(tab("阅读与写信"));
  await vi.waitFor(() =>
    expect(
      host.querySelector<HTMLInputElement>("#translation-model")?.value,
    ).toBe("test-model"),
  );
});
it("keeps unsaved translation input when switching settings categories", async () => {
  await click(nav("设置与账号"));
  const tab = (name: string) =>
    [...host.querySelectorAll('[role="tab"]')].find((element) =>
      element.textContent?.includes(name),
    ) || null;
  const visiblePanel = () =>
    host.querySelector(".settings-section:not([hidden])");
  expect(visiblePanel()?.querySelector("h2")?.textContent).toBe("邮箱账号");
  expect(
    visiblePanel()?.querySelector(".settings-section-heading button")
      ?.textContent,
  ).toBe("添加账号");
  expect(
    host.querySelectorAll(
      ".settings-workspace > .panel-heading p, .settings-section-heading p",
    ),
  ).toHaveLength(0);
  await click(tab("阅读与写信"));
  expect(visiblePanel()?.textContent).toContain("邮件签名");
  const input = host.querySelector(
    'input[placeholder="输入模型 ID，或从列表选择"]',
  ) as HTMLInputElement;
  await act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )!.set!.call(input, "unsaved-model-fixture");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  const backend = vi.spyOn(api, "call");
  await click(tab("应用偏好"));
  expect(visiblePanel()?.textContent).toContain("系统通知与启动");
  expect(visiblePanel()?.textContent).not.toContain("邮件签名");
  await click(tab("后台任务"));
  expect(visiblePanel()?.textContent).toContain("最近活动");
  expect(
    visiblePanel()
      ?.querySelector('[aria-label="展开或收起最近活动"]')
      ?.getAttribute("aria-expanded"),
  ).toBe("false");
  await click(tab("阅读与写信"));
  expect(visiblePanel()?.contains(input)).toBe(true);
  expect(input.value).toBe("unsaved-model-fixture");
  expect(
    backend.mock.calls.some(
      ([command]) => command === "save_translation_settings",
    ),
  ).toBe(false);
  await click(tab("本地存档"));
  expect(visiblePanel()?.textContent).toContain("备份存档");
  expect(visiblePanel()?.textContent).not.toContain("系统通知与启动");
});

it("refreshes recent activity immediately after a translation connection test without navigation", async () => {
  await click(nav("设置与账号"));
  await click(
    host.querySelector(
      '[role="tab"][data-state="inactive"][id$="-trigger-tasks"]',
    ),
  );
  await click(host.querySelector('[aria-label="展开或收起最近活动"]'));
  const before = host.querySelector(".activity-list")!.textContent;
  expect(before).not.toContain("大模型翻译连接测试完成");
  await act(async () => {
    await api.call("test_translation_settings", {
      requestId: crypto.randomUUID(),
      revision: "demo",
    });
  });
  expect(host.querySelector(".activity-list")!.textContent).toContain(
    "大模型翻译连接测试完成",
  );
  expect(host.querySelector(".activity-list")!.textContent).toContain(
    "【演示记录】",
  );
});

it("manually refreshes recent activity without collapsing it", async () => {
  await click(nav("设置与账号"));
  await click(host.querySelector('[role="tab"][id$="-trigger-tasks"]'));
  const trigger = host.querySelector(
    '[aria-label="展开或收起最近活动"]',
  ) as HTMLButtonElement;
  await click(trigger.querySelector("span span:first-child"));
  const realPage = api.mailPage;
  const read = vi
    .spyOn(api, "mailPage")
    .mockImplementationOnce(async (query) => ({
      ...(await realPage(query)),
      logs: [
        "11-14 16:59  example@example.com Fresh manual activity fixture",
        "Legacy activity",
      ],
    }));
  const refresh = host.querySelector(
    '[aria-label="刷新最近活动"]',
  ) as HTMLButtonElement;
  await click(refresh);
  expect(read).toHaveBeenCalledTimes(1);
  expect(host.querySelector(".activity-list")?.textContent).toContain(
    "Fresh manual activity fixture",
  );
  const activity = host.querySelector(".activity-list tbody tr")!;
  expect(activity.querySelector('[data-column="time"]')?.textContent).toBe(
    "11-14 16:59",
  );
  expect(activity.querySelector('[data-column="account"]')?.textContent).toBe(
    "example@example.com",
  );
  expect(
    activity
      .querySelector('[data-column="activity"] span')
      ?.getAttribute("title"),
  ).toContain("11-14 16:59  example@example.com");
  expect(trigger.getAttribute("aria-expanded")).toBe("true");
  expect(refresh.getAttribute("aria-busy")).toBe("true");
  expect(refresh.disabled).toBe(true);
  await click(nav("全部邮件"));
  expect(host.querySelector(".settings-workspace")).toBeNull();
  await click(host.querySelector('button.connection[title="后台任务"]'));
  expect(
    host
      .querySelector('[aria-label="展开或收起最近活动"]')
      ?.getAttribute("aria-expanded"),
  ).toBe("true");
});

describe("title translation action", () => {
  function readerCalls() {
    const original = api.call;
    return vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string, args?: Record<string, unknown>) => {
          if (command === "get_translation_settings")
            return {
              model: "preview",
              targetLanguage: "zh-CN",
              revision: "preview",
            } as T;
          const result = await original<T>(command, args);
          if (command === "mail_detail") {
            const detail = result as Detail;
            return {
              ...detail,
              html: "",
              mail: { ...detail.mail, body: `Body for ${detail.mail.id}` },
            } as T;
          }
          return result;
        },
      );
  }
  it("shows only an icon at the end of the title row and resets it when switching messages", async () => {
    const calls = readerCalls();
    await chooseListMode("逐封邮件");
    await click(host.querySelector("button.mail-row-main"));
    const row = host.querySelector(".message-title-row")!;
    const button = row.querySelector('button[aria-label="翻译"]')!;
    expect(button.textContent).toBe("");
    expect(button.querySelector("svg")).not.toBeNull();
    expect(row.firstElementChild?.tagName).toBe("H1");
    expect(row.lastElementChild?.contains(button)).toBe(true);
    expect(
      host.querySelector('.reader-scroll button[aria-label="翻译"]'),
    ).toBeNull();
    expect(
      calls.mock.calls.some(([command]) => command === "translate_mail_parts"),
    ).toBe(false);
    await click(button);
    expect(host.querySelectorAll("[data-anser-translation]")).toHaveLength(1);
    expect(row.querySelector('button[aria-label="隐藏译文"]')).not.toBeNull();
    await click(host.querySelectorAll("button.mail-row-main")[1]);
    expect(
      [...host.querySelectorAll(".message-title-row button")].map((action) => [
        action.getAttribute("aria-label"),
        action.textContent,
      ]),
    ).toEqual([
      ["翻译", ""],
      ["生成邮件摘要", ""],
    ]);
    expect(
      host.querySelector('.message-title-row button[aria-label="翻译"]'),
    ).not.toBeNull();
    expect(host.querySelector("[data-anser-translation]")).toBeNull();
  });
  it("binds the title icon to the selected mail while other conversation turns translate independently", async () => {
    await seedReplyThread();
    const calls = readerCalls();
    await click(nav("本地存档"));
    await chooseListMode("按对话分组");
    await click(host.querySelector("button.mail-row-main"));
    const turns = [...host.querySelectorAll(".conversation-turn")];
    expect(turns).toHaveLength(2);
    const other = turns.find((turn) =>
      turn.querySelector('.turn-byline button[aria-label="翻译"]'),
    )!;
    const selected = turns.find((turn) => turn !== other)!;
    await click(
      host.querySelector('.message-title-row button[aria-label="翻译"]'),
    );
    expect(selected.querySelectorAll("[data-anser-translation]")).toHaveLength(
      1,
    );
    expect(other.querySelector("[data-anser-translation]")).toBeNull();
    const requests = calls.mock.calls.filter(
      ([command]) => command === "translate_mail_parts",
    );
    expect(requests).toHaveLength(1);
    expect(requests[0][1]?.parts).toEqual([
      {
        id: "p0_t0",
        text: `Body for ${selected.getAttribute("data-mail-id")}`,
      },
    ]);
    await click(other.querySelector('.turn-byline button[aria-label="翻译"]'));
    expect(other.querySelectorAll("[data-anser-translation]")).toHaveLength(1);
    await click(
      host.querySelector('.message-title-row button[aria-label="隐藏译文"]'),
    );
    expect(selected.querySelector("[data-anser-translation]")).toBeNull();
    expect(other.querySelectorAll("[data-anser-translation]")).toHaveLength(1);
  });
});
describe("draft list after composing", () => {
  async function openDraft() {
    const seed = await snapshot(localQuery);
    const draft = {
      ...api.newDraft(seed.accounts[0].id),
      to: "receiver@example.com",
      subject: "Draft before editing",
      signature: {
        accountId: seed.accounts[0].id,
        included: false,
        body: "",
        html: "",
      },
    };
    await api.call("save_draft", { draft });
    await click(nav("草稿箱"));
    await click(host.querySelector(".draft-card button"));
    return draft;
  }
  async function change(selector: string, text: string) {
    const field = document.querySelector(selector) as HTMLInputElement;
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        HTMLInputElement.prototype,
        "value",
      )!.set!.call(field, text);
      field.dispatchEvent(new Event("input", { bubbles: true }));
      field.dispatchEvent(new Event("change", { bubbles: true }));
    });
  }
  function composeButton(label: string) {
    return (
      [...document.querySelectorAll(".compose-dialog button")].find(
        (button) =>
          button.textContent?.trim() === label ||
          button.getAttribute("aria-label") === label,
      ) ?? null
    );
  }
  it("refreshes saved edits and removes a cleared draft on close without leaving the drafts page", async () => {
    await openDraft();
    await change("#subject", "Draft after editing");
    await click(composeButton("保存草稿并关闭"));
    expect(host.querySelector(".draft-card h3")?.textContent).toBe(
      "Draft after editing",
    );
    await click(host.querySelector(".draft-card button"));
    await change("#subject", "");
    await change("#to", "");
    await click(composeButton("舍弃空白邮件"));
    expect(host.querySelector(".draft-card")).toBeNull();
    expect(host.textContent).toContain("暂时没有草稿");
    expect(host.querySelector("h1")?.textContent).toBe("草稿箱");
  });
  it("removes a successfully scheduled draft from the visible list", async () => {
    const draft = await openDraft();
    await click(composeButton("定时发送"));
    await click(
      [...document.querySelectorAll("button")].find(
        (button) => button.textContent?.trim() === "确认定时发送",
      ) ?? null,
    );
    expect(document.querySelector(".compose-dialog")).toBeNull();
    expect(host.querySelector(".draft-card")).toBeNull();
    expect(host.textContent).toContain("暂时没有草稿");
    const records =
      await api.call<import("./lib/types").OutboxRecord[]>("list_outbox");
    expect(
      records.some(
        (record) => record.id === draft.id && record.status === "scheduled",
      ),
    ).toBe(true);
  });
});
describe("bulk draft clearing", () => {
  const clearButton = () =>
    [...host.querySelectorAll("button")].find(
      (button) => button.textContent?.trim() === "清空草稿",
    ) as HTMLButtonElement;
  const confirmation = (text: string) =>
    [...document.querySelectorAll('[role="alertdialog"] button')].find(
      (button) => button.textContent?.trim() === text,
    ) || null;
  async function seedDrafts() {
    const seed = await snapshot(localQuery);
    for (const subject of ["First draft", "Second draft"])
      await api.call("save_draft", {
        draft: { ...api.newDraft(seed.accounts[0].id), subject },
      });
    await click(nav("草稿箱"));
    return api.call<import("./lib/types").Compose[]>("list_drafts");
  }
  it("shows clearing only with drafts and clears only after confirmation", async () => {
    await click(nav("草稿箱"));
    expect(clearButton()).toBeUndefined();
    await seedDrafts();
    await click(clearButton());
    expect(
      document.querySelector('[role="alertdialog"]')?.textContent,
    ).toContain("2 份本地草稿");
    await click(confirmation("取消"));
    expect(await api.call("list_drafts")).toHaveLength(2);
    expect(host.querySelectorAll(".draft-card")).toHaveLength(2);
    await click(clearButton());
    await click(confirmation("清空草稿"));
    expect(await api.call("list_drafts")).toHaveLength(0);
    expect(host.querySelector(".draft-card")).toBeNull();
    expect(clearButton()).toBeUndefined();
    expect(host.textContent).toContain("暂时没有草稿");
  });
  it("keeps drafts and reports a clearing failure", async () => {
    await seedDrafts();
    const original = api.call;
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(command: string, args: Record<string, unknown> = {}) => {
        if (command === "clear_drafts")
          throw new Error("fixture database unavailable");
        return original<T>(command, args);
      },
    );
    const error = vi.spyOn(toast, "error");
    await click(clearButton());
    await click(confirmation("清空草稿"));
    expect(error).toHaveBeenCalledWith("Error: fixture database unavailable");
    expect(host.querySelectorAll(".draft-card")).toHaveLength(2);
    expect(clearButton().disabled).toBe(false);
  });
  it("blocks new composing while clearing and ignores a stale draft list response", async () => {
    const old = await seedDrafts();
    const original = api.call;
    let releaseClear: (() => Promise<void>) | undefined;
    let releaseOld: ((drafts: unknown) => void) | undefined;
    let captureOld = false;
    const calls = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string, args: Record<string, unknown> = {}) => {
          if (command === "clear_drafts")
            return new Promise<T>((resolve) => {
              releaseClear = async () =>
                resolve(await original<T>(command, args));
            });
          if (command === "list_drafts" && captureOld) {
            captureOld = false;
            return new Promise<T>((resolve) => {
              releaseOld = resolve as (value: unknown) => void;
            });
          }
          return original<T>(command, args);
        },
      );
    await click(clearButton());
    await click(confirmation("清空草稿"));
    await act(async () =>
      document.body.dispatchEvent(
        new KeyboardEvent("keydown", {
          key: "n",
          metaKey: true,
          bubbles: true,
          cancelable: true,
        }),
      ),
    );
    expect(document.querySelector(".compose-dialog")).toBeNull();
    captureOld = true;
    await click(nav("草稿箱"));
    await act(async () => {
      await releaseClear!();
    });
    expect(host.querySelector(".draft-card")).toBeNull();
    await act(async () => releaseOld!(old));
    expect(host.querySelector(".draft-card")).toBeNull();
    expect(
      calls.mock.calls.filter(([command]) => command === "clear_drafts"),
    ).toHaveLength(1);
  });
});
describe("mail action shortcuts", () => {
  async function key(
    target: Element,
    key: string,
    options: KeyboardEventInit = {},
    prevented = false,
  ) {
    const event = new KeyboardEvent("keydown", {
      key,
      metaKey: true,
      bubbles: true,
      cancelable: true,
      ...options,
    });
    if (prevented) event.preventDefault();
    await act(async () => target.dispatchEvent(event));
    return event;
  }
  it.each([
    ["r", false, "reply", "Re:"],
    ["R", true, "reply", "Re:"],
    ["F", true, "forward", "Fwd:"],
  ] as const)(
    "opens the current message with %s/shift=%s without submitting it",
    async (shortcut, shiftKey, kind, prefix) => {
      const seed = await snapshot({ ...localQuery, view: "all" });
      const original = api.call;
      vi.spyOn(api, "call").mockImplementation(
        async <T,>(command: string, args: Record<string, unknown> = {}) => {
          const result = await original<T>(command, args);
          if (command !== "mail_detail") return result;
          return {
            ...(result as import("./lib/types").Detail),
            replyTo: [{ name: "Reply", email: "reply@example.org" }],
            to: [
              {
                name: "Own",
                email: seed.accounts.find(
                  (a) => a.id === seed.messages[0].accountId,
                )!.email,
              },
              { name: "Colleague", email: "colleague@example.org" },
            ],
            cc: [{ name: "Copy", email: "copy@example.org" }],
          } as T;
        },
      );
      await click(host.querySelector("button.mail-row-main"));
      const event = await key(host.querySelector(".reader")!, shortcut, {
        shiftKey,
      });
      expect(event.defaultPrevented).toBe(true);
      expect(
        (document.querySelector("#subject") as HTMLInputElement).value,
      ).toBe(`${prefix} ${seed.messages[0].subject}`);
      await click(
        document.querySelector('button[aria-label="保存草稿并关闭"]'),
      );
      const drafts =
        await api.call<import("./lib/types").Compose[]>("list_drafts");
      expect(drafts[0].quote).toMatchObject({
        kind,
        subject: seed.messages[0].subject,
      });
      expect(drafts[0].to === "").toBe(kind === "forward");
      if (kind === "reply") {
        expect(drafts[0].to).toContain("reply@example.org");
        expect(drafts[0].to.includes("colleague@example.org")).toBe(shiftKey);
        expect(drafts[0].cc.includes("copy@example.org")).toBe(shiftKey);
      } else expect(drafts[0].cc).toBe("");
      expect(await api.call("list_outbox")).toEqual([]);
    },
  );
  it("read and star shortcuts act on the current mail, leaving other conversation members unchanged", async () => {
    await seedReplyThread();
    await click(nav("本地存档"));
    await click(host.querySelector("button.mail-row-main"));
    const before = structuredClone(
      await snapshot({ ...localQuery, listMode: "messages" }),
    );
    const current = before.messages[0];
    await key(host.querySelector(".reader")!, "U", { shiftKey: true });
    await key(host.querySelector(".reader")!, "L", {
      metaKey: false,
      ctrlKey: true,
      shiftKey: true,
    });
    const after = await snapshot({ ...localQuery, listMode: "messages" });
    expect(after.messages.find((m) => m.id === current.id)).toMatchObject({
      isRead: !current.isRead,
      starred: !current.starred,
    });
    for (const mail of before.messages.filter((m) => m.id !== current.id))
      expect(after.messages.find((m) => m.id === mail.id)).toMatchObject({
        isRead: mail.isRead,
        starred: mail.starred,
      });
  });
  it("ignores editor, composition, held-key and already-handled events and preserves an existing draft", async () => {
    await click(host.querySelector("button.mail-row-main"));
    const calls = vi.spyOn(api, "call");
    const reader = host.querySelector(".reader")!;
    const search = host.querySelector(
      'input[placeholder="搜索当前范围的邮件…"]',
    )!;
    expect((await key(search, "r")).defaultPrevented).toBe(false);
    for (const options of [
      { repeat: true },
      { isComposing: true },
      { altKey: true },
    ])
      expect(
        (await key(reader, "L", { shiftKey: true, ...options }))
          .defaultPrevented,
      ).toBe(false);
    await key(reader, "L", { shiftKey: true }, true);
    expect(calls.mock.calls.some(([cmd]) => cmd === "update_mail")).toBe(false);
    await key(reader, "n");
    const subject = document.querySelector("#subject")!;
    await key(subject, "n");
    await key(document.body, "n");
    await key(document.body, "r");
    expect(document.querySelectorAll(".compose-dialog")).toHaveLength(1);
    expect(document.querySelector("#subject")).toBe(subject);
    expect((subject as HTMLInputElement).value).toBe("");
  });
  it("ignores action shortcuts during multi-selection and an open menu", async () => {
    await click(host.querySelector("button.mail-row-main"));
    const calls = vi.spyOn(api, "call");
    await click(host.querySelector(".row-check button"));
    await key(host.querySelector(".reader")!, "L", { shiftKey: true });
    await click(host.querySelector(".row-check button"));
    await act(async () => {
      host
        .querySelector('button[aria-label="更多回复操作"]')!
        .dispatchEvent(
          new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
        );
    });
    expect(document.querySelector('[role="menu"]')).not.toBeNull();
    await key(document.body, "L", { shiftKey: true });
    expect(calls.mock.calls.some(([cmd]) => cmd === "update_mail")).toBe(false);
    expect(document.querySelector(".compose-dialog")).toBeNull();
  });
  it("does not duplicate a mutation while an earlier shortcut write is pending", async () => {
    await click(host.querySelector("button.mail-row-main"));
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const original = api.call;
    const calls = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string, args: Record<string, unknown> = {}) => {
          if (command === "update_mail" && args.action === "star") await gate;
          return original<T>(command, args);
        },
      );
    await key(host.querySelector(".reader")!, "L", { shiftKey: true });
    await key(host.querySelector(".reader")!, "L", { shiftKey: true });
    expect(
      calls.mock.calls.filter(([cmd]) => cmd === "update_mail"),
    ).toHaveLength(1);
    await act(async () => {
      release();
      await gate;
    });
  });
  it("does not reply or mark the old message while another detail is loading", async () => {
    await click(host.querySelector("button.mail-row-main"));
    const seed = await snapshot({ ...localQuery, view: "all" });
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const original = api.call;
    const calls = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string, args: Record<string, unknown> = {}) => {
          if (command === "mail_detail" && args.id === seed.messages[1].id)
            await gate;
          return original<T>(command, args);
        },
      );
    await click(host.querySelectorAll("button.mail-row-main")[1]);
    await key(document.body, "r");
    await key(document.body, "L", { shiftKey: true });
    expect(document.querySelector(".compose-dialog")).toBeNull();
    expect(
      calls.mock.calls.some(
        ([cmd, args]) => cmd === "update_mail" && args?.action === "star",
      ),
    ).toBe(false);
    await act(async () => {
      release();
      await gate;
    });
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[1].subject,
    );
  });
  it("ignores the old reader as soon as a new search is entered", async () => {
    await click(host.querySelector("button.mail-row-main"));
    const calls = vi.spyOn(api, "call");
    const search = host.querySelector(
      'input[placeholder="搜索当前范围的邮件…"]',
    ) as HTMLInputElement;
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        HTMLInputElement.prototype,
        "value",
      )!.set!.call(search, "no fictional matches");
      search.dispatchEvent(new Event("input", { bubbles: true }));
      search.dispatchEvent(new Event("change", { bubbles: true }));
    });
    await key(document.body, "r");
    await key(document.body, "L", { shiftKey: true });
    expect(document.querySelector(".compose-dialog")).toBeNull();
    expect(
      calls.mock.calls.some(
        ([cmd, args]) => cmd === "update_mail" && args?.action === "star",
      ),
    ).toBe(false);
  });
});
describe("mail filter panel", () => {
  it("keeps the calendar inside filters and retains other conditions when applying or clearing dates", async () => {
    const pages = vi.spyOn(api, "mailPage");
    const filter = host.querySelector('button[aria-label="筛选邮件"]')!;
    expect(
      document.querySelector('button[aria-label="按时间筛选邮件"]'),
    ).toBeNull();
    await click(filter);
    const panel = document.querySelector('[role="dialog"]')!;
    expect(panel.textContent).toContain("邮件筛选");
    expect(
      panel.querySelector('button[aria-label="按时间筛选邮件"]'),
    ).not.toBeNull();
    await click([...panel.querySelectorAll('[role="checkbox"]')][0]);
    await click([...panel.querySelectorAll('[role="checkbox"]')][1]);
    await click(panel.querySelector('button[aria-label="按时间筛选邮件"]'));
    const calendar = document.querySelector('[aria-label="邮件时间范围"]')!;
    expect(calendar).not.toBeNull();
    const today = new Date();
    await click(
      [...calendar.querySelectorAll("button[data-day]")].find(
        (button) =>
          button.getAttribute("data-day") === today.toLocaleDateString(),
      )!,
    );
    await click(
      [...calendar.querySelectorAll("button")].find(
        (button) => button.textContent === "应用筛选",
      )!,
    );
    expect(document.querySelector('[aria-label="邮件时间范围"]')).toBeNull();
    expect(document.querySelector('[role="dialog"]')).not.toBeNull();
    expect(filter.getAttribute("title")).toBe("筛选邮件（已启用）");
    const lastQuery = pages.mock.calls.at(-1)![0];
    expect(lastQuery).toMatchObject({
      starredOnly: true,
      attachmentsOnly: true,
      limit: 200,
    });
    expect(new Date(lastQuery.dateFrom!).getHours()).toBe(0);
    expect(lastQuery.dateBefore).toBeTruthy();
    await click(document.querySelector('button[aria-label="按时间筛选邮件"]'));
    const clear = [
      ...document
        .querySelector('[aria-label="邮件时间范围"]')!
        .querySelectorAll("button"),
    ].find((button) => button.textContent === "不限时间")!;
    await click(clear);
    expect(pages.mock.calls.at(-1)![0]).toMatchObject({
      starredOnly: true,
      attachmentsOnly: true,
      dateFrom: undefined,
      dateBefore: undefined,
    });
    await act(async () =>
      document.dispatchEvent(
        new KeyboardEvent("keydown", { key: "Escape", bubbles: true }),
      ),
    );
    expect(
      document.querySelector('button[aria-label="按时间筛选邮件"]'),
    ).toBeNull();
  });
  it("shows an active filter for dates alone and allows the search-field select inside the panel", async () => {
    const pages = vi.spyOn(api, "mailPage");
    await click(host.querySelector('button[aria-label="筛选邮件"]'));
    const select = document.querySelector('button[aria-label="搜索字段"]')!;
    await act(async () =>
      select.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
      ),
    );
    await click(
      [...document.querySelectorAll('[role="option"]')].find(
        (option) => option.textContent === "主题",
      )!,
    );
    expect(pages.mock.calls.at(-1)![0].searchField).toBe("subject");
    expect(
      document.querySelector('button[aria-label="按时间筛选邮件"]'),
    ).not.toBeNull();
    await act(async () =>
      select.dispatchEvent(
        new KeyboardEvent("keydown", { key: "ArrowDown", bubbles: true }),
      ),
    );
    await click(
      [...document.querySelectorAll('[role="option"]')].find(
        (option) => option.textContent === "全部字段",
      )!,
    );
    await click(document.querySelector('button[aria-label="按时间筛选邮件"]'));
    const calendar = document.querySelector('[aria-label="邮件时间范围"]')!;
    await click(
      [...calendar.querySelectorAll("button[data-day]")].find(
        (button) =>
          button.getAttribute("data-day") === new Date().toLocaleDateString(),
      )!,
    );
    await click(
      [...calendar.querySelectorAll("button")].find(
        (button) => button.textContent === "应用筛选",
      )!,
    );
    expect(
      host
        .querySelector('button[aria-label="筛选邮件"]')
        ?.getAttribute("title"),
    ).toBe("筛选邮件（已启用）");
    await click(document.querySelector('button[aria-label="按时间筛选邮件"]'));
    await click(
      [
        ...document
          .querySelector('[aria-label="邮件时间范围"]')!
          .querySelectorAll("button"),
      ].find((button) => button.textContent === "不限时间")!,
    );
    expect(
      host
        .querySelector('button[aria-label="筛选邮件"]')
        ?.getAttribute("title"),
    ).toBe("筛选邮件");
  });
  it("excludes sent mail by default in All Mail and shows it when unchecked", async () => {
    const seed = await snapshot(localQuery);
    seed.messages = [
      {
        ...seed.messages[0],
        id: "inbox-item",
        subject: "Inbox item",
        sourceFolder: "INBOX",
        messageId: "<inbox-item@example.com>",
      },
      {
        ...seed.messages[0],
        id: "sent-item",
        subject: "Sent item",
        sourceFolder: "Sent",
        isRead: true,
        messageId: "<sent-item@example.com>",
      },
    ];
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    await click(nav("全部邮件"));
    expect(
      [...host.querySelectorAll(".row-subject-text")].map(
        (node) => node.textContent,
      ),
    ).toEqual(["Inbox item"]);
    const filterButton = host.querySelector('button[aria-label="筛选邮件"]')!;
    expect(filterButton.getAttribute("title")).toBe("筛选邮件");
    await click(filterButton);
    const panel = document.querySelector('[role="dialog"]')!;
    const excludeSentCheckbox = [
      ...panel.querySelectorAll('[role="checkbox"]'),
    ][2];
    expect(excludeSentCheckbox?.getAttribute("aria-checked")).toBe("true");
    await click(excludeSentCheckbox);
    expect(excludeSentCheckbox?.getAttribute("aria-checked")).toBe("false");
    expect(filterButton.getAttribute("title")).toBe("筛选邮件（已启用）");
    expect(
      [...host.querySelectorAll(".row-subject-text")].map(
        (node) => node.textContent,
      ),
    ).toEqual(["Inbox item", "Sent item"]);
    await click(excludeSentCheckbox);
    expect(excludeSentCheckbox?.getAttribute("aria-checked")).toBe("true");
    expect(filterButton.getAttribute("title")).toBe("筛选邮件");
    expect(
      [...host.querySelectorAll(".row-subject-text")].map(
        (node) => node.textContent,
      ),
    ).toEqual(["Inbox item"]);
  });
});
describe("message and conversation display modes", () => {
  it("keeps unread status separate from account color on long subjects in both list modes", async () => {
    const seed = await snapshot(localQuery);
    const base = seed.messages[0];
    seed.messages = [
      {
        ...base,
        id: "long-unread",
        subject: "长标题".repeat(100),
        isRead: false,
        messageId: "<unread@example.com>",
      },
      {
        ...base,
        id: "long-read",
        subject: "已读长标题".repeat(100),
        isRead: true,
        messageId: "<read@example.com>",
      },
    ];
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    await click(nav("本地存档"));
    for (const label of ["逐封邮件", "按对话分组"]) {
      await chooseListMode(label);
      const rows = [...host.querySelectorAll(".mail-row")];
      expect(rows).toHaveLength(2);
      for (const row of rows) {
        expect(row.querySelectorAll('[aria-label="未读"]')).toHaveLength(
          row.classList.contains("unread") ? 1 : 0,
        );
        expect(row.querySelector(".row-subject-text")?.textContent).toContain(
          "长标题",
        );
        expect(
          row
            .querySelector('.row-meta .mini-dot[aria-hidden="true"]')
            ?.getAttribute("title"),
        ).toBe("邮箱颜色标识");
      }
    }
  });
  it("reloads selected content when archival changes the original hash", async () => {
    const seed = await snapshot(localQuery);
    seed.messages = [{ ...seed.messages[0], savedLocally: false }];
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    await click(nav("全部邮件"));
    await chooseListMode("逐封邮件");
    let archived = false;
    const original = api.call;
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(command: string, args: Record<string, unknown> = {}) => {
        if (command === "queue_archives") {
          archived = true;
          return { queued: 1, alreadySaved: 0, blocked: 0 } as T;
        }
        const result = await original<unknown>(command, args);
        if (command === "mail_detail") {
          const d = result as import("./lib/types").Detail;
          return {
            ...d,
            html: "",
            mail: {
              ...d.mail,
              hash: archived ? "full-hash" : "header-hash",
              savedLocally: archived,
              body: archived ? "Full archived original" : "Online body preview",
            },
          } as T;
        }
        if (command === "mail_metadata") {
          const m = result as import("./lib/types").Mail;
          return {
            ...m,
            hash: archived ? "full-hash" : "header-hash",
            savedLocally: archived,
            body: "",
          } as T;
        }
        return result as T;
      },
    );
    await click(host.querySelector("button.mail-row-main"));
    expect(host.textContent).toContain("Online body preview");
    await click(
      [...host.querySelectorAll(".message-metadata button")].find((b) =>
        b.textContent?.includes("完整保存到本地"),
      ) ?? null,
    );
    await click(
      host.querySelector(
        '.reader-toolbar [aria-label="星标"], .reader-toolbar [aria-label="取消星标"]',
      ),
    );
    expect(host.textContent).toContain("Full archived original");
    expect(host.textContent).not.toContain("Online body preview");
  });
  it("queues a single online mail explicitly without changing account retention", async () => {
    const seed = await snapshot(localQuery);
    const mail = { ...seed.messages[0], savedLocally: false };
    seed.messages = [mail];
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    await click(nav("全部邮件"));
    await chooseListMode("逐封邮件");
    const original = api.call;
    const calls = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string, args: Record<string, unknown> = {}) =>
          command === "queue_archives"
            ? ({ queued: 1, alreadySaved: 0, blocked: 0 } as T)
            : original<T>(command, args),
      );
    await click(host.querySelector("button.mail-row-main"));
    await click(
      [...host.querySelectorAll(".message-metadata button")].find((b) =>
        b.textContent?.includes("完整保存到本地"),
      ) ?? null,
    );
    expect(calls).toHaveBeenCalledWith("queue_archives", {
      ids: [mail.id],
      conversations: false,
    });
    expect(
      calls.mock.calls.some(
        ([c]) => c === "edit_account_preferences" || c === "send_mail",
      ),
    ).toBe(false);
  });
  it("keeps grouped versus individual batch archival scope in the command", async () => {
    await seedReplyThread();
    await click(nav("本地存档"));
    const original = api.call;
    const calls = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string, args: Record<string, unknown> = {}) =>
          command === "queue_archives"
            ? ({ queued: 1, alreadySaved: 1, blocked: 0 } as T)
            : original<T>(command, args),
      );
    await click(host.querySelector('.row-check [role="checkbox"]'));
    await click(host.querySelector('.batch-toolbar [title="完整保存到本地"]'));
    expect(calls).toHaveBeenLastCalledWith("queue_archives", {
      ids: ["demo-0"],
      conversations: true,
    });
    await click(host.querySelector('[aria-label="取消选择"]'));
    await chooseListMode("逐封邮件");
    await click(host.querySelector('.row-check [role="checkbox"]'));
    await click(host.querySelector('.batch-toolbar [title="完整保存到本地"]'));
    expect(calls).toHaveBeenLastCalledWith("queue_archives", {
      ids: ["demo-0"],
      conversations: false,
    });
  });
  it("changes counts and keeps its preference across categories and reopening", async () => {
    await seedReplyThread();
    await click(nav("本地存档"));
    expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(8);
    await chooseListMode("逐封邮件");
    expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(9);
    expect(host.querySelector(".conversation-count")).toBeNull();
    expect(host.querySelector(".list-heading")?.textContent).toContain(
      "9 封邮件",
    );
    await click(nav("星标邮件"));
    expect(
      host.querySelector('[aria-label="邮件显示方式"]')?.textContent,
    ).toContain("逐封邮件");
    await act(async () => root.unmount());
    root = createRoot(host);
    await act(async () => root.render(<App />));
    expect(
      host.querySelector('[aria-label="邮件显示方式"]')?.textContent,
    ).toContain("逐封邮件");
    await chooseListMode("按对话分组");
    expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(8);
    expect(localStorage.getItem("mail-list-mode")).toBe("conversations");
  });
  it(
    "reads and navigates single turns without loading or marking the rest of a thread",
    async () => {
      await seedReplyThread();
      await click(nav("本地存档"));
      await chooseListMode("逐封邮件");
      const calls = vi.spyOn(api, "call");
      await click(host.querySelector("button.mail-row-main"));
      expect(host.querySelector(".conversation-stream")).toBeNull();
      expect(host.querySelector(".reader-scroll .message-body")).not.toBeNull();
      expect(
        calls.mock.calls.some(([command]) => command === "mail_conversation"),
      ).toBe(false);
      const single = await snapshot({ ...localQuery, listMode: "messages" });
      expect(single.messages.find((m) => m.id === "demo-0")?.isRead).toBe(true);
      expect(single.messages.find((m) => m.id === "older-reply")?.isRead).toBe(
        false,
      );
      await click(host.querySelector('[aria-label="下一封邮件"]'));
      expect(calls).toHaveBeenCalledWith("mail_detail", { id: "older-reply" });
      expect(host.querySelectorAll(".mail-row.selected")).toHaveLength(1);
      await click(host.querySelector('[aria-label="上一封邮件"]'));
      expect(host.querySelectorAll(".mail-row.selected")).toHaveLength(1);
      await chooseListMode("按对话分组");
      expect(host.querySelectorAll(".conversation-turn")).toHaveLength(2);
    },
    process.platform === "win32" ? 15_000 : 5_000,
  );
  it("applies a selected single-mail batch action without trashing its reply", async () => {
    await seedReplyThread();
    await click(nav("本地存档"));
    await chooseListMode("逐封邮件");
    await click(host.querySelector('.row-check [role="checkbox"]'));
    expect(host.querySelector(".batch-toolbar")?.textContent).toContain(
      "已选 1 封邮件",
    );
    await click(host.querySelector('.batch-toolbar [title="移到本地废纸篓"]'));
    const list = await snapshot({ ...localQuery, listMode: "messages" });
    expect(list.messages.some((m) => m.id === "demo-0")).toBe(false);
    expect(list.messages.some((m) => m.id === "older-reply")).toBe(true);
  });
  it("cancels late conversation loading when the user switches to individual messages", async () => {
    await seedReplyThread();
    await click(nav("本地存档"));
    const originalCall = api.call;
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(
        command: string,
        args: Record<string, unknown> = {},
      ): Promise<T> => {
        if (command === "mail_conversation") await gate;
        return originalCall<T>(command, args);
      },
    );
    await click(host.querySelector("button.mail-row-main"));
    await chooseListMode("逐封邮件");
    await act(async () => {
      release();
      await gate;
    });
    expect(host.querySelector(".conversation-stream")).toBeNull();
    const list = await snapshot({ ...localQuery, listMode: "messages" });
    expect(list.messages.find((m) => m.id === "older-reply")?.isRead).toBe(
      false,
    );
  });
});
// Two unchanged Windows runner attempts measured 7-20s for these 205-row
// render/refresh cases; the macOS 15 runner that replaced retired macOS 14
// measured up to 14s. Keep only the two page-refresh cases at a bounded 30s
// CI budget while retaining the local 5s regression guard.
describe(
  "fixed cursor list loading",
  { timeout: process.platform === "win32" ? 30_000 : 5_000 },
  () => {
    const pageRefreshTimeout =
      process.platform === "win32" || process.env.CI ? 30_000 : 5_000;
    it(
      "requests only the next fixed page and appends without changing the query prefix",
      async () => {
        await seedLargeMailbox();
        const original = api.mailPage,
          calls = vi.spyOn(api, "mailPage").mockImplementation(original);
        await click(host.querySelector(".load-more"));
        expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(205);
        expect(
          calls.mock.calls.some(([q, cursor]) => q.limit === 200 && !!cursor),
        ).toBe(true);
        expect(calls.mock.calls.every(([q]) => q.limit === 200)).toBe(true);
        expect(host.querySelector(".load-more")).toBeNull();
      },
      pageRefreshTimeout,
    );
    it(
      "keeps loaded pages and the final cursor through an unchanged refresh",
      async () => {
        await seedLargeMailbox();
        const base = JSON.parse(
          localStorage.getItem("mail-desktop-demo-v1")!,
        ) as import("./lib/types").Snapshot;
        base.messages[0].isRead = true;
        localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(base));
        api.restoreDemo();
        await click(nav("本地存档"));
        await click(host.querySelector(".load-more"));
        expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(205);
        await click(host.querySelector("button.mail-row-main"));
        expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(205);
        expect(host.querySelector(".load-more")).toBeNull();
      },
      pageRefreshTimeout,
    );
    it(
      "replaces a stale page on a new message rather than combining generations",
      async () => {
        await seedLargeMailbox();
        const base = JSON.parse(
          localStorage.getItem("mail-desktop-demo-v1")!,
        ) as import("./lib/types").Snapshot;
        base.messages.push({
          ...base.messages[0],
          id: "new-arrival",
          messageId: "<new-arrival@example.com>",
          subject: "New arrival",
          date: new Date(
            Date.parse(base.messages[0].date) + 10000,
          ).toISOString(),
        });
        localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(base));
        api.restoreDemo();
        await click(host.querySelector(".load-more"));
        expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(200);
        expect(host.querySelector(".row-subject-text")?.textContent).toBe(
          "New arrival",
        );
        expect(document.body.textContent).toContain("已重新加载最新结果");
      },
      pageRefreshTimeout,
    );
    it(
      "discards a delayed cursor page after moving to a different category",
      async () => {
        await seedLargeMailbox();
        const original = api.mailPage;
        let release!: () => void;
        const gate = new Promise<void>((resolve) => {
          release = resolve;
        });
        vi.spyOn(api, "mailPage").mockImplementation(async (q, cursor) => {
          if (cursor) await gate;
          return original(q, cursor);
        });
        await click(host.querySelector(".load-more"));
        await click(nav("星标邮件"));
        await act(async () => {
          release();
          await gate;
        });
        expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(200);
        expect(host.querySelector(".list-heading h1")?.textContent).toBe(
          "星标邮件",
        );
        expect(
          host.querySelector(".load-more")?.getAttribute("aria-busy"),
        ).not.toBe("true");
      },
      pageRefreshTimeout,
    );
  },
);
// These integration cases exercise the real 200-row boundary. Keep two mails
// outside the loaded page for the round trip, consecutive seeks and final stop.
describe(
  "reading across loaded page boundaries",
  { timeout: process.env.CI ? 30_000 : 15_000 },
  () => {
    it.each(["按对话分组", "逐封邮件"])(
      "navigates both ways across a page boundary and stops at the final mail in %s mode",
      async (mode) => {
        await seedLargeMailbox(202);
        if (mode === "逐封邮件") await chooseListMode(mode);
        expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(200);
        await click(host.querySelectorAll("button.mail-row-main")[199]);
        await click(host.querySelector('[aria-label="下一封邮件"]'));
        expect(host.querySelector(".message-heading h1")?.textContent).toBe(
          "Pagination mail 200",
        );
        expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(200);
        await click(host.querySelector('[aria-label="上一封邮件"]'));
        expect(host.querySelector(".message-heading h1")?.textContent).toBe(
          "Pagination mail 199",
        );
        await click(host.querySelector('[aria-label="下一封邮件"]'));
        expect(host.querySelector(".message-heading h1")?.textContent).toBe(
          "Pagination mail 200",
        );
        await click(host.querySelector('[aria-label="下一封邮件"]'));
        expect(host.querySelector(".message-heading h1")?.textContent).toBe(
          "Pagination mail 201",
        );
        expect(
          (host.querySelector('[aria-label="下一封邮件"]') as HTMLButtonElement)
            .disabled,
        ).toBe(true);
      },
      process.platform === "win32" || process.env.CI ? 60_000 : 30_000,
    );
    it("extends an unread boundary when the opened mail disappears from its filter", async () => {
      await seedLargeMailbox();
      await chooseListMode("逐封邮件");
      await click(filter("未读"));
      await click(host.querySelectorAll("button.mail-row-main")[199]);
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        "Pagination mail 199",
      );
      expect(host.querySelectorAll(".mail-row.selected")).toHaveLength(0);
      await click(host.querySelector('[aria-label="下一封邮件"]'));
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        "Pagination mail 200",
      );
    });
    it("does not extend an old position when a new filter excludes the current mail", async () => {
      await seedLargeMailbox();
      await click(host.querySelector("button.mail-row-main"));
      await click(filter("未读"));
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        "Pagination mail 0",
      );
      expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(200);
      expect(
        (host.querySelector('[aria-label="下一封邮件"]') as HTMLButtonElement)
          .disabled,
      ).toBe(true);
    });
    it("keeps the current mail on seek failure, prevents duplicate navigation and allows retry", async () => {
      await seedLargeMailbox();
      const original = api.mailNeighbor;
      let reject!: (error: Error) => void;
      const gate = new Promise<never>((_, fail) => {
        reject = fail;
      });
      const calls = vi
        .spyOn(api, "mailNeighbor")
        .mockImplementation(async (q, id, direction) =>
          id === "page-199" && direction === "next"
            ? gate
            : original(q, id, direction),
        );
      await click(host.querySelectorAll("button.mail-row-main")[199]);
      await click(host.querySelector('[aria-label="下一封邮件"]'));
      expect(
        host
          .querySelector('[aria-label="下一封邮件"]')
          ?.getAttribute("aria-busy"),
      ).toBe("true");
      const before = calls.mock.calls.length;
      await act(async () =>
        host.querySelector(".reader")!.dispatchEvent(
          new KeyboardEvent("keydown", {
            key: "ArrowDown",
            altKey: true,
            bubbles: true,
          }),
        ),
      );
      expect(calls.mock.calls).toHaveLength(before);
      await act(async () => reject(new Error("Test unavailable")));
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        "Pagination mail 199",
      );
      expect(document.body.textContent).toContain("加载相邻邮件失败");
      calls.mockImplementation(original);
      await click(host.querySelector('[aria-label="下一封邮件"]'));
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        "Pagination mail 200",
      );
      expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(200);
    });
    it.each(["category", "mode", "selection"])(
      "discards a delayed page after changing %s",
      async (change) => {
        await seedLargeMailbox();
        const original = api.mailNeighbor;
        let release!: () => void;
        const gate = new Promise<void>((resolve) => {
          release = resolve;
        });
        vi.spyOn(api, "mailNeighbor").mockImplementation(
          async (q, id, direction) => {
            if (id === "page-199" && direction === "next") await gate;
            return original(q, id, direction);
          },
        );
        await click(host.querySelectorAll("button.mail-row-main")[199]);
        await click(host.querySelector('[aria-label="下一封邮件"]'));
        if (change === "category") await click(nav("星标邮件"));
        if (change === "mode") await chooseListMode("逐封邮件");
        if (change === "selection")
          await click(host.querySelector("button.mail-row-main"));
        await act(async () => {
          release();
          await gate;
        });
        expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(200);
        expect(host.querySelector(".message-heading h1")?.textContent).toBe(
          change === "category"
            ? undefined
            : change === "mode"
              ? "Pagination mail 199"
              : "Pagination mail 0",
        );
        expect(
          host
            .querySelector('[aria-label="下一封邮件"]')
            ?.getAttribute("aria-busy"),
        ).not.toBe("true");
      },
    );
  },
);
describe("reading unread mail within its current category", () => {
  it("shows the message header before the online body finishes loading", async () => {
    const seed = await snapshot(localQuery);
    const original = api.call;
    const detail = await original<Detail>("mail_detail", {
      id: seed.messages[0].id,
    });
    let finishBody!: (value: Detail) => void;
    const pendingBody = new Promise<Detail>((resolve) => {
      finishBody = resolve;
    });
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(command: string, args?: Record<string, unknown>) =>
        command === "mail_detail"
          ? (pendingBody as Promise<T>)
          : original<T>(command, args),
    );

    await click(host.querySelector("button.mail-row-main"));
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[0].subject,
    );
    expect(host.querySelector(".mail-body-skeleton")).not.toBeNull();

    await act(async () => finishBody(detail));
    expect(
      host.querySelector(".message-body")?.textContent?.length,
    ).toBeGreaterThan(10);
  });
  it("resets recipient expansion and keeps the old headers out of a newly selected message", async () => {
    await chooseListMode("逐封邮件");
    const rows = host.querySelectorAll("button.mail-row-main");
    await click(rows[0]);
    const seed = await snapshot({ ...localQuery, view: "all" });
    const original = api.call;
    const ids = seed.messages.slice(0, 2).map((mail) => mail.id);
    const recipients = (prefix: string) =>
      Array.from({ length: 4 }, (_, i) => ({
        name: "",
        email: `${prefix}-${i + 1}@example.com`,
      }));
    let release!: () => void;
    const delay = new Promise<void>((resolve) => {
      release = resolve;
    });
    const first = {
      ...(await original<Detail>("mail_detail", { id: ids[0] })),
      to: recipients("first"),
    };
    const second = {
      ...(await original<Detail>("mail_detail", { id: ids[1] })),
      to: recipients("second"),
    };
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(command: string, args?: Record<string, unknown>) => {
        if (command === "mail_detail" && args?.id === ids[0]) return first as T;
        if (command === "mail_detail" && args?.id === ids[1]) {
          await delay;
          return second as T;
        }
        return original<T>(command, args);
      },
    );
    await click(rows[2]);
    await click(rows[0]);
    const recipientsPanel = () =>
      host.querySelector(".message-heading .recipient-fields");
    await click(
      recipientsPanel()!.querySelector(".recipient-overflow-control"),
    );
    expect(recipientsPanel()?.textContent).toContain("first-4@example.com");

    await click(rows[1]);
    expect(recipientsPanel()?.textContent).not.toContain("first-");
    expect(host.querySelector(".mail-body-skeleton")).not.toBeNull();
    await act(async () => release());
    expect(recipientsPanel()?.textContent).toContain("second-1@example.com");
    expect(recipientsPanel()?.textContent).not.toContain(
      "second-4@example.com",
    );
    expect(
      recipientsPanel()
        ?.querySelector(".recipient-overflow-control")
        ?.getAttribute("aria-expanded"),
    ).toBe("false");
  });

  it("reconciles a local star change and allows a later backend refresh to update it", async () => {
    await chooseListMode("逐封邮件");
    await click(host.querySelector("button.mail-row-main"));
    const star = () =>
      host.querySelector<HTMLButtonElement>(
        '.reader-toolbar [aria-label="星标"], .reader-toolbar [aria-label="取消星标"]',
      )!;
    const previous = star().getAttribute("aria-label");
    const mail = (await snapshot({ ...localQuery, view: "all" })).messages[0];
    await click(star());
    expect(star().getAttribute("aria-label")).not.toBe(previous);

    await act(async () => {
      await api.call("update_mail", {
        id: mail.id,
        action: "star",
        value: String(mail.starred),
      });
      window.dispatchEvent(new Event("anser-activity-changed"));
    });
    expect(star().getAttribute("aria-label")).toBe(previous);
  });

  it("leaves the conversation loaded when a refresh returns the same revision", async () => {
    const commands = vi.spyOn(api, "call");
    await click(host.querySelector("button.mail-row-main"));
    const reads = () =>
      commands.mock.calls.filter(([name]) => name === "mail_conversation")
        .length;
    const before = reads();
    expect(before).toBeGreaterThan(0);
    await act(async () =>
      window.dispatchEvent(new Event("anser-activity-changed")),
    );
    expect(reads()).toBe(before);
  });

  it("shows a detail-only delegating sender and the complete sender address", async () => {
    await chooseListMode("逐封邮件");
    const original = api.call;
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(command: string, args?: Record<string, unknown>) => {
        const result = await original<T>(command, args);
        if (command !== "mail_detail" && command !== "mail_metadata")
          return result;
        const detail = result as Detail;
        const mail =
          command === "mail_metadata"
            ? (result as unknown as Detail["mail"])
            : detail.mail;
        return {
          ...(command === "mail_detail"
            ? {
                ...detail,
                mail: {
                  ...mail,
                  sender: "Apple News <news@insideapple.apple.com>",
                  senderOnBehalfOf: "bounce@mail.example.com",
                },
              }
            : {
                ...mail,
                sender: "Apple News <news@insideapple.apple.com>",
                senderOnBehalfOf: "bounce@mail.example.com",
              }),
        } as T;
      },
    );
    await click(host.querySelector("button.mail-row-main"));
    for (let i = 0; i < 20 && !host.querySelector(".sender-on-behalf-of"); i++)
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 10));
      });
    expect(host.querySelector(".sender-on-behalf-of")?.textContent).toBe(
      "由 bounce@mail.example.com 代发",
    );
    expect(
      host.querySelector(".sender-block .contact-address-label")?.textContent,
    ).toBe("news@insideapple.apple.com");
  });
  it("navigates adjacent messages in the current list and protects its boundary", async () => {
    const seed = await snapshot({ ...localQuery, view: "all" });
    await click(host.querySelector("button.mail-row-main"));
    expect(
      (host.querySelector('[aria-label="上一封邮件"]') as HTMLButtonElement)
        .disabled,
    ).toBe(true);
    await click(host.querySelector('[aria-label="下一封邮件"]'));
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[1].subject,
    );
    await click(host.querySelector('[aria-label="上一封邮件"]'));
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[0].subject,
    );
  });
  it("continues to the next unread message after the open message leaves the filter", async () => {
    const seed = await snapshot({
      ...localQuery,
      view: "all",
      unreadOnly: true,
    });
    await click(filter("未读"));
    await click(host.querySelector("button.mail-row-main"));
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[0].subject,
    );
    expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(
      seed.messages.length - 1,
    );
    await click(host.querySelector('[aria-label="下一封邮件"]'));
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[1].subject,
    );
  });
  it("supports Alt navigation but leaves input and compose dialog keystrokes alone", async () => {
    const seed = await snapshot({ ...localQuery, view: "all" });
    await click(host.querySelector("button.mail-row-main"));
    async function key(target: Element, key: string) {
      await act(async () =>
        target.dispatchEvent(
          new KeyboardEvent("keydown", {
            key,
            altKey: true,
            bubbles: true,
            cancelable: true,
          }),
        ),
      );
    }
    await key(host.querySelector('[aria-label="搜索邮件"]')!, "ArrowDown");
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[0].subject,
    );
    await key(host.querySelector(".reader")!, "ArrowDown");
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[1].subject,
    );
    await key(host.querySelector(".reader")!, "ArrowUp");
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[0].subject,
    );
    await click(
      [...host.querySelectorAll("button")].find((b) =>
        b.textContent?.startsWith("写邮件"),
      )!,
    );
    await key(document.querySelector('[role="dialog"] button')!, "ArrowDown");
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[0].subject,
    );
  });
  it.each(["回复", "转发"])(
    "%s retains the selected original HTML and sets the expected quoting default",
    async (action) => {
      await import("./components/rich-editor");
      const originalCall = api.call;
      vi.spyOn(api, "call").mockImplementation(
        async <T,>(
          command: string,
          args: Record<string, unknown> = {},
        ): Promise<T> => {
          const result = await originalCall<T>(command, args);
          if (command === "mail_detail")
            return {
              ...result,
              html: "<style>td{color:red}</style><table><tr><td>Original report</td></tr></table>",
            };
          return result;
        },
      );
      await click(host.querySelector("button.mail-row-main"));
      await click(
        [...host.querySelectorAll("button")].find(
          (b) =>
            b.getAttribute("aria-label") === action ||
            b.textContent?.trim() === action,
        ) ?? null,
      );
      expect(
        document.querySelector(
          'button[aria-label="正文格式"] svg.lucide-pilcrow',
        ),
      ).toBeTruthy();
      await act(async () => {
        await new Promise((resolve) => setTimeout(resolve, 20));
      });
      expect(document.querySelector(".rich-body")?.textContent).toBe("");
      const toggle = document.querySelector(
        '[role="switch"]',
      ) as HTMLButtonElement;
      expect(toggle.getAttribute("aria-checked")).toBe(
        String(action === "转发"),
      );
      if (action === "回复") await click(toggle);
      expect(
        document
          .querySelector('iframe[title="引用原文"]')
          ?.getAttribute("srcdoc"),
      ).toContain("Original report");
      expect(
        document
          .querySelector('iframe[title="引用原文"]')
          ?.getAttribute("srcdoc"),
      ).toContain("td{color:red}");
    },
  );
  it("shows inbox and sent turns in order and preserves a quick reply across navigation", async () => {
    const sendSpy = vi.spyOn(api, "call");
    const seed = await snapshot(localQuery);
    const original = seed.messages[0];
    original.messageId = "<root@example.com>";
    original.date = new Date(Date.now() - 180000).toISOString();
    const own = {
      ...original,
      id: "own-turn",
      messageId: "<own@example.com>",
      references: [original.messageId],
      inReplyTo: [original.messageId],
      sender: "Alex <alex@example.com>",
      recipients: "Lin <lin@example.com>",
      subject: "Re: Chat",
      body: "My outgoing reply",
      date: new Date(Date.now() - 120000).toISOString(),
      sourceFolder: "Sent",
      isRead: true,
    };
    const incoming = {
      ...original,
      id: "newest-turn",
      messageId: "<latest@example.com>",
      references: [original.messageId, own.messageId],
      inReplyTo: [own.messageId],
      subject: "Re: Chat",
      body: "Latest response",
      date: new Date(Date.now() - 60000).toISOString(),
    };
    seed.messages.push(own, incoming);
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    await click(nav("全部邮件"));
    await click(host.querySelector("button.mail-row-main"));
    await vi.waitFor(async () => {
      await act(async () => {});
      expect(
        [...host.querySelectorAll(".conversation-turn")].map((e) =>
          e.getAttribute("data-mail-id"),
        ),
      ).toEqual([original.id, own.id, incoming.id]);
    });
    expect(
      host.querySelector(".conversation-turn.outgoing")?.textContent,
    ).toContain("我");
    expect(
      host.querySelector(".conversation-turn.outgoing")?.textContent,
    ).toContain("My outgoing reply");
    expect(host.querySelector(".quick-reply-heading")?.textContent).toContain(
      "lin@example.com",
    );
    const input = host.querySelector(
      'textarea[aria-label="对话回复正文"]',
    ) as HTMLTextAreaElement;
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        HTMLTextAreaElement.prototype,
        "value",
      )!.set!.call(input, "Chat reply draft");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await click(nav("星标邮件"));
    const drafts =
      await api.call<import("./lib/types").Compose[]>("list_drafts");
    expect(drafts).toHaveLength(1);
    expect(drafts[0]).toMatchObject({
      body: "Chat reply draft",
      inReplyTo: incoming.messageId,
      to: expect.stringContaining("lin@example.com"),
      replyAnchorId: incoming.id,
    });
    await click(nav("全部邮件"));
    await click(host.querySelector("button.mail-row-main"));
    expect(
      (
        host.querySelector(
          'textarea[aria-label="对话回复正文"]',
        ) as HTMLTextAreaElement
      ).value,
    ).toBe("Chat reply draft");
    await click(
      [...host.querySelectorAll("button")].find((b) =>
        b.textContent?.includes("完整编辑"),
      )!,
    );
    expect(
      (
        document.querySelector(
          'textarea[aria-label="邮件正文"]',
        ) as HTMLTextAreaElement
      ).value,
    ).toBe("Chat reply draft");
    expect(
      host.querySelector('textarea[aria-label="对话回复正文"]'),
    ).toBeNull();
  });
  it("queues a quick reply durably and leaves the reader usable", async () => {
    await seedReplyThread();
    const calls = vi.spyOn(api, "call");
    await click(nav("全部邮件"));
    await click(host.querySelector("button.mail-row-main"));
    const input = host.querySelector(
      'textarea[aria-label="对话回复正文"]',
    ) as HTMLTextAreaElement;
    expect(input).not.toBeNull();
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        HTMLTextAreaElement.prototype,
        "value",
      )!.set!.call(input, "Queued reply");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await click(
      [...host.querySelectorAll("button")].find(
        (b) => b.textContent?.trim() === "发送回复",
      ) ?? null,
    );
    expect(calls.mock.calls.some(([command]) => command === "queue_send")).toBe(
      true,
    );
    expect(calls.mock.calls.some(([command]) => command === "send_mail")).toBe(
      false,
    );
    const outbox =
      await api.call<import("./lib/types").OutboxRecord[]>("list_outbox");
    expect(outbox[0]).toMatchObject({
      status: "scheduled",
      sendKind: "undo",
      draft: { body: "Queued reply" },
    });
    expect(
      (
        host.querySelector(
          'textarea[aria-label="对话回复正文"]',
        ) as HTMLTextAreaElement
      ).value,
    ).toBe("");
  });
  it("does not flush a quick reply draft again while its send is queued", async () => {
    await seedReplyThread();
    let finishQueue!: () => void;
    const pending = new Promise<void>((resolve) => {
      finishQueue = resolve;
    });
    const original = api.call;
    const calls = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string, args?: Record<string, unknown>) => {
          if (command === "queue_send") await pending;
          return original<T>(command, args);
        },
      );
    await click(host.querySelector("button.mail-row-main"));
    const input = host.querySelector<HTMLTextAreaElement>(
      'textarea[aria-label="对话回复正文"]',
    )!;
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        HTMLTextAreaElement.prototype,
        "value",
      )!.set!.call(input, "A single queued reply");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await click(
      [...host.querySelectorAll("button")].find(
        (b) => b.textContent?.trim() === "发送回复",
      ) ?? null,
    );
    expect(calls.mock.calls.some(([command]) => command === "queue_send")).toBe(
      true,
    );
    const saves = () =>
      calls.mock.calls.filter(([command]) => command === "save_draft").length;
    expect(saves()).toBe(1);
    await click(nav("星标邮件"));
    expect(
      host.querySelector('textarea[aria-label="对话回复正文"]'),
    ).toBeNull();
    expect(saves()).toBe(1);
    await act(async () => finishQueue());
    expect(await original("list_drafts")).toEqual([]);
  });

  it("opens a new editable draft from a sent message without changing the original", async () => {
    const seed = await snapshot(localQuery);
    const original = seed.messages[0];
    const account = seed.accounts.find((a) => a.id === original.accountId)!;
    seed.messages = [
      {
        ...original,
        id: "old-sent",
        sourceFolder: "Sent",
        sender: account.email,
        subject: "Previously sent",
        body: "Original sent body",
        recipients: "recipient@example.com",
      },
    ];
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    await click(nav("已发送"));
    await click(host.querySelector("button.mail-row-main"));
    await click(
      [...host.querySelectorAll("button")].find(
        (b) => b.textContent?.trim() === "重新编辑",
      ) ?? null,
    );
    const subject = document.querySelector("input#subject") as HTMLInputElement;
    expect(subject?.value).toBe("Previously sent");
    expect(
      (
        document.querySelector(
          'textarea[aria-label="邮件正文"]',
        ) as HTMLTextAreaElement
      )?.value,
    ).toBe("Original sent body");
    expect(
      (await api.snapshot({ ...localQuery, view: "sent" })).messages[0].id,
    ).toBe("old-sent");
  });
  it("does not overwrite a restored formatted reply through the plain quick editor", async () => {
    await seedReplyThread();
    const seed = await snapshot(localQuery);
    const mail = seed.messages[0];
    await api.call("save_draft", {
      draft: {
        ...api.newDraft(mail.accountId),
        replyAnchorId: mail.id,
        body: "Rich draft",
        html: "<b>Rich draft</b>",
        format: "rich",
        attachments: ["/tmp/report.pdf"],
      },
    });
    await click(host.querySelector("button.mail-row-main"));
    expect(
      host.querySelector('textarea[aria-label="对话回复正文"]'),
    ).toBeNull();
    expect(host.querySelector(".quick-rich-draft")?.textContent).toContain(
      "保留原格式和附件",
    );
    await click(nav("星标邮件"));
    const drafts =
      await api.call<import("./lib/types").Compose[]>("list_drafts");
    expect(drafts[0].html).toBe("<b>Rich draft</b>");
    expect(drafts[0].attachments).toEqual(["/tmp/report.pdf"]);
  });
  it("persists clearing a saved quick reply instead of reviving deleted text", async () => {
    await seedReplyThread();
    const seed = await snapshot(localQuery),
      mail = seed.messages[0];
    await api.call("save_draft", {
      draft: {
        ...api.newDraft(mail.accountId),
        replyAnchorId: mail.id,
        body: "Previously saved text",
        format: "plain",
      },
    });
    await click(host.querySelector("button.mail-row-main"));
    const input = host.querySelector(
      'textarea[aria-label="对话回复正文"]',
    ) as HTMLTextAreaElement;
    expect(input.value).toBe("Previously saved text");
    await act(async () => {
      Object.getOwnPropertyDescriptor(
        HTMLTextAreaElement.prototype,
        "value",
      )!.set!.call(input, "");
      input.dispatchEvent(new Event("input", { bubbles: true }));
    });
    await click(nav("星标邮件"));
    const drafts =
      await api.call<import("./lib/types").Compose[]>("list_drafts");
    expect(drafts[0].body).toBe("");
  });
  it("keeps the selected body loaded while changing list filters", async () => {
    const calls = vi.spyOn(api, "call");
    await click(host.querySelector("button.mail-row-main"));
    const before = calls.mock.calls.filter(
      ([command]) => command === "mail_detail",
    ).length;
    expect(before).toBeGreaterThan(0);
    await click(filter("未读"));
    await click(filter("全部"));
    expect(
      calls.mock.calls.filter(([command]) => command === "mail_detail"),
    ).toHaveLength(before);
    expect(
      host.querySelector(".message-body")?.textContent?.length,
    ).toBeGreaterThan(10);
  });
  it("reads a standalone mail without chat cards or a quick reply", async () => {
    await click(host.querySelector("button.mail-row-main"));
    expect(host.querySelector(".conversation-turn")).toBeNull();
    expect(host.querySelector(".quick-reply")).toBeNull();
    expect(host.querySelector(".conversation-start")).toBeNull();
    expect(
      host.querySelector(".message-body")?.textContent?.length,
    ).toBeGreaterThan(10);
    expect(host.querySelector(".storage-note")).toBeNull();
  });
  it("expands server folders and filters mail by the selected server folder", async () => {
    await click(
      host.querySelector('button[aria-label="展开 工作邮箱 的服务器文件夹"]'),
    );
    const sent = [...host.querySelectorAll(".remote-folder-list button")].find(
      (b) => b.querySelector("span")?.textContent === "已发送",
    )!;
    await click(sent);
    expect(host.querySelector(".list-heading h1")?.textContent).toBe("已发送");
    expect(host.querySelectorAll(".mail-row-main")).toHaveLength(0);
    const inbox = [...host.querySelectorAll(".remote-folder-list button")].find(
      (b) => b.querySelector("span")?.textContent === "收件箱",
    )!;
    await click(inbox);
    expect(host.querySelector(".list-heading h1")?.textContent).toBe("收件箱");
    expect(host.querySelectorAll(".mail-row-main").length).toBeGreaterThan(0);
  });
  it("keeps folder failure feedback compact and restores discovery after retry", async () => {
    const original = api.call;
    let first = true;
    const diagnostic =
      "14:00 Gmail 文件夹目录加载失败：连接或登录邮件服务器失败：连接超时";
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(command: string, args?: Record<string, unknown>) => {
        if (command === "account_folders" && first) {
          first = false;
          const seed = await snapshot(localQuery);
          seed.logs.unshift(diagnostic);
          localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
          api.restoreDemo();
          throw new Error("连接或登录邮件服务器失败：连接超时");
        }
        return original<T>(command, args);
      },
    );
    await click(
      host.querySelector('button[aria-label="展开 工作邮箱 的服务器文件夹"]'),
    );
    expect(host.querySelector(".remote-folder-list")?.textContent).toContain(
      "加载失败，重试",
    );
    expect(
      host.querySelector(".remote-folder-list")?.textContent,
    ).not.toContain("连接超时");
    expect(host.querySelector(".remote-folder-list .folder-item")).toBeNull();
    await click(nav("设置与账号"));
    await click(
      host.querySelector(
        '[role="tab"][data-state="inactive"][id$="-trigger-tasks"]',
      ),
    );
    await click(host.querySelector('[aria-label="展开或收起最近活动"]'));
    expect(host.querySelector(".activity-list")?.textContent).toContain(
      diagnostic,
    );
    const retry = [...host.querySelectorAll(".remote-folder-list button")].find(
      (button) => button.textContent === "加载失败，重试",
    );
    await click(retry || null);
    expect(
      host.querySelector(".remote-folder-list")?.textContent,
    ).not.toContain("加载失败，重试");
    expect(
      host.querySelectorAll(".remote-folder-list .folder-item").length,
    ).toBeGreaterThan(0);
  });
  it("re-expands already loaded folders immediately without redundant server calls", async () => {
    const toggle = host.querySelector(
      'button[aria-label="展开 工作邮箱 的服务器文件夹"]',
    );
    await click(toggle);
    const count = host.querySelectorAll(
      ".remote-folder-list .folder-item",
    ).length;
    expect(count).toBeGreaterThan(0);
    await click(toggle);
    const original = api.call;
    const folderSpy = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string, args?: Record<string, unknown>) => {
          if (command === "account_folders")
            throw new Error("should not refetch already loaded folders");
          return original<T>(command, args);
        },
      );
    await click(toggle);
    expect(
      host.querySelector('[role="status"][aria-label="正在加载服务器文件夹"]'),
    ).toBeNull();
    expect(
      host.querySelectorAll(".remote-folder-list .folder-item"),
    ).toHaveLength(count);
    expect(folderSpy).not.toHaveBeenCalledWith(
      "account_folders",
      expect.anything(),
    );
  });
  it("shows cached folders immediately on expand and silently merges fresh directory changes", async () => {
    const seed = await snapshot(localQuery);
    const accountId = seed.accounts[0].id;
    const cached: RemoteFolder = {
      accountId,
      name: "INBOX",
      displayName: "收件箱",
      delimiter: "/",
      selectable: true,
      roles: ["inbox"],
    };
    const fresh: RemoteFolder = {
      ...cached,
      name: "Sent",
      displayName: "已发送",
      roles: ["sent"],
    };
    await act(async () => root.unmount());
    leaveDemo();
    vi.spyOn(api, "mailPage").mockResolvedValue({
      ...seed,
      remoteFolders: [cached],
      nextCursor: null,
      revision: 1,
      reset: false,
      bodyCoverage: { known: 0, unknown: 0 },
    });
    let finishLoading!: (folders: RemoteFolder[]) => void;
    const loading = new Promise<RemoteFolder[]>((resolve) => {
      finishLoading = resolve;
    });
    const realCall = api.call;
    const commands = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(
          command: string,
          args?: Record<string, unknown>,
        ): Promise<T> =>
          command === "account_folders"
            ? (loading as T)
            : realCall<T>(command, args),
      );
    root = createRoot(host);
    await act(async () => root.render(<App />));

    const account = host.querySelector(".account-navigation .account-item");
    await click(account);
    expect(account?.getAttribute("aria-expanded")).toBe("true");
    expect(commands).toHaveBeenCalledWith("account_folders", { id: accountId });
    expect(
      host.querySelector('[role="status"][aria-label="正在加载服务器文件夹"]'),
    ).toBeNull();
    expect(
      [...host.querySelectorAll(".remote-folder-list .folder-item")].map(
        (item) => item.textContent,
      ),
    ).toEqual(["收件箱", "星标邮件"]);

    await act(async () => finishLoading([cached, fresh]));
    expect(
      [...host.querySelectorAll(".remote-folder-list .folder-item")].map(
        (item) => item.textContent,
      ),
    ).toEqual(["收件箱", "星标邮件", "已发送"]);

    await click(account);
    expect(account?.getAttribute("aria-expanded")).toBe("false");
    expect(
      host.querySelector(".remote-folder-list")?.hasAttribute("hidden"),
    ).toBe(true);
  });
  it("reorders accounts via sidebar pointer drag with live ghost slot and persists via reorder_accounts", async () => {
    const groups = [
      ...host.querySelectorAll<HTMLElement>(".account-nav-group"),
    ];
    expect(groups).toHaveLength(2);
    const firstId = groups[0].dataset.accountDragId!;
    const secondId = groups[1].dataset.accountDragId!;
    vi.spyOn(groups[0], "getBoundingClientRect").mockReturnValue({
      top: 0,
      bottom: 40,
      left: 0,
      right: 200,
      width: 200,
      height: 40,
      x: 0,
      y: 0,
      toJSON: () => {},
    });
    vi.spyOn(groups[1], "getBoundingClientRect").mockReturnValue({
      top: 48,
      bottom: 88,
      left: 0,
      right: 200,
      width: 200,
      height: 40,
      x: 0,
      y: 48,
      toJSON: () => {},
    });
    const callSpy = vi.spyOn(api, "call");
    const row = groups[0].querySelector<HTMLElement>(".account-navigation")!;
    await act(async () => {
      row.dispatchEvent(
        new PointerEvent("pointerdown", {
          bubbles: true,
          pointerId: 1,
          isPrimary: true,
          button: 0,
          clientX: 40,
          clientY: 20,
        }),
      );
      window.dispatchEvent(
        new PointerEvent("pointermove", {
          bubbles: true,
          pointerId: 1,
          isPrimary: true,
          clientX: 40,
          clientY: 80,
        }),
      );
    });
    // Live displacement happens immediately while dragging, with ghost slot and floating card (no drop-position bar)
    const liveOrder = [
      ...host.querySelectorAll<HTMLElement>(".account-nav-group"),
    ].map((el) => el.dataset.accountDragId);
    expect(liveOrder).toEqual([secondId, firstId]);
    expect(
      host
        .querySelector(`[data-account-drag-id="${firstId}"]`)
        ?.getAttribute("data-drag-ghost"),
    ).toBe("true");
    expect(host.querySelector("[data-drop-position]")).toBeNull();
    expect(
      document.body.querySelector(".account-drag-floating"),
    ).not.toBeNull();

    await act(async () => {
      window.dispatchEvent(
        new PointerEvent("pointerup", {
          bubbles: true,
          pointerId: 1,
          isPrimary: true,
          clientX: 40,
          clientY: 80,
        }),
      );
    });
    expect(callSpy).toHaveBeenCalledWith("reorder_accounts", {
      ids: [secondId, firstId],
    });
    expect(document.body.querySelector(".account-drag-floating")).toBeNull();
    const reordered = [
      ...host.querySelectorAll<HTMLElement>(".account-nav-group"),
    ].map((el) => el.dataset.accountDragId);
    expect(reordered).toEqual([secondId, firstId]);
  });
  it("places local diagnostic logs inside the About Anser settings tab", async () => {
    const settingsButton =
      host.querySelector<HTMLElement>('button[title="设置与账号"]') ??
      [...host.querySelectorAll<HTMLElement>("button")].find((b) =>
        b.textContent?.includes("设置与账号"),
      ) ??
      null;
    await click(settingsButton);
    const aboutTab =
      [...host.querySelectorAll<HTMLElement>('[role="tab"]')].find((tab) =>
        tab.textContent?.includes("关于雁信"),
      ) ?? null;
    expect(aboutTab).toBeTruthy();
    await click(aboutTab);
    expect(host.textContent).toContain("后台收取范围");
    expect(host.textContent).toContain("本地诊断日志");
    const aboutPanel = host.querySelector(
      '[role="tabpanel"][data-state="active"]',
    );
    expect(aboutPanel?.querySelectorAll('[data-slot="card"]').length).toBe(2);
  });
  it("keeps the welcome emblem on the first-run reader with no mailboxes", async () => {
    leaveDemo();
    await act(async () => root.render(<App key="first-run" />));
    const welcome = host.querySelector<HTMLElement>(".reader-welcome");
    expect(welcome).not.toBeNull();
    vi.spyOn(welcome!, "getBoundingClientRect").mockReturnValue({
      top: 0,
      bottom: 400,
      left: 0,
      right: 400,
      width: 400,
      height: 400,
      x: 0,
      y: 0,
      toJSON: () => {},
    });
    await act(async () => {
      welcome!.dispatchEvent(
        new PointerEvent("pointermove", {
          bubbles: true,
          clientX: 300,
          clientY: 100,
        }),
      );
    });
    expect(welcome!.style.getPropertyValue("--wx")).toBe("0.500");
    expect(welcome!.style.getPropertyValue("--wy")).toBe("-0.500");
    const emblem = host.querySelector<HTMLElement>(".welcome-logo-trigger");
    expect(emblem).not.toBeNull();
    await click(emblem);
    expect(host.querySelector(".welcome-ripples")).not.toBeNull();
    expect(host.querySelector(".welcome-actions button")).not.toBeNull();
  });
  it("switches the welcome reader in both directions via its logo and shows scoped rankings", async () => {
    const seed = await snapshot(localQuery);
    const date = new Date();
    date.setHours(12, 0, 0, 0);
    const earlier = new Date(date);
    earlier.setDate(earlier.getDate() - 1);
    const first = seed.messages[0];
    seed.messages = [
      {
        ...first,
        sender: "Activity Sender <SENDER@Example.test>",
        date: date.toISOString(),
        subject: "Activity inbox",
      },
      {
        ...first,
        id: "activity-sent",
        date: date.toISOString(),
        subject: "Activity sent",
        sourceFolder: "Sent",
        recipients:
          "Activity Recipient <recipient@example.test>, Repeated <RECIPIENT@example.test>",
      },
      {
        ...first,
        id: "activity-draft",
        date: date.toISOString(),
        subject: "Activity draft",
        sourceFolder: "Drafts",
      },
      {
        ...first,
        id: "activity-older",
        date: earlier.toISOString(),
        subject: "Activity older",
      },
    ];
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    await act(async () => root.render(<App key="activity" />));
    expect(host.querySelector(".welcome-features")?.textContent).toContain(
      "多账号管理",
    );
    expect(host.querySelector(".reader-welcome p")?.textContent).toMatch(
      /未读邮件|全部已读/,
    );
    expect(host.querySelector(".mail-activity-overview")).toBeNull();
    await click(host.querySelector(".welcome-logo-trigger"));
    const backLogo = host.querySelector('button[aria-label="返回欢迎页"]');
    expect(document.activeElement).toBe(backLogo);
    expect(
      host.querySelector('[data-contact-direction="received"] ol')?.textContent,
    ).toContain("sender@example.test");
    const sentRanking = host.querySelector(
      '[data-contact-direction="sent"] ol',
    );
    expect(sentRanking?.textContent).toBe("recipient@example.test1 封");
    await click(backLogo);
    const welcomeLogo = host.querySelector(".welcome-logo-trigger");
    expect(document.activeElement).toBe(welcomeLogo);
    expect(host.querySelector(".mail-activity-overview")).toBeNull();
    await click(welcomeLogo);
    const day = [
      ...host.querySelectorAll(".mail-activity-cell[aria-label]"),
    ].find((cell) => cell.getAttribute("aria-label")?.endsWith(" · 2 封"));
    expect(day).toBeDefined();
    await click(day ?? null);
    expect(day?.getAttribute("aria-pressed")).toBe("true");
    const messages = () => host.querySelector(".mail-rows")?.textContent;
    expect(messages()).toContain("Activity inbox");
    expect(messages()).toContain("Activity sent");
    expect(messages()).not.toContain("Activity draft");
    expect(messages()).not.toContain("Activity older");
    const inbox = [...host.querySelectorAll("button.mail-row-main")].find(
      (row) => row.textContent?.includes("Activity inbox"),
    );
    await click(inbox ?? null);
    expect(host.querySelector(".mail-activity-overview")).toBeNull();
    await click(nav("全部邮件"));
    expect(host.querySelector(".mail-activity-overview")).not.toBeNull();
  });
  it("shows a parent folder union, per-folder unread counts, account stars and a direct read action", async () => {
    const seed = await snapshot(localQuery);
    const accountId = seed.accounts[0].id;
    const first = {
      ...seed.messages[0],
      id: "folder-first",
      accountId,
      sourceFolder: "其他文件夹/归档",
      isRead: false,
      starred: true,
    };
    const second = {
      ...seed.messages[1],
      id: "folder-second",
      accountId,
      sourceFolder: "其他文件夹/恰饭",
      isRead: false,
      starred: false,
    };
    const sibling = {
      ...seed.messages[2],
      id: "folder-sibling",
      accountId,
      sourceFolder: "其他文件夹X",
      isRead: false,
      starred: false,
    };
    seed.messages = [first, second, sibling];
    const folder = (name: string): RemoteFolder => ({
      accountId,
      name,
      displayName: name,
      delimiter: "/",
      selectable: true,
    });
    seed.remoteFolders = [
      { ...folder("其他文件夹"), syncError: "目录响应不可靠" },
      folder("其他文件夹/归档"),
      folder("其他文件夹/恰饭"),
      folder("其他文件夹X"),
    ];
    await act(async () => root.unmount());
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    const realCall = api.call;
    const commands = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(
          command: string,
          args?: Record<string, unknown>,
        ): Promise<T> =>
          command === "account_folders"
            ? (seed.remoteFolders as T)
            : realCall<T>(command, args),
      );
    root = createRoot(host);
    await act(async () => root.render(<App />));
    await click(host.querySelector(".account-navigation .account-item"));
    const folderButton = (label: string) =>
      [...host.querySelectorAll(".remote-folder-list .folder-item")].find(
        (button) => button.querySelector("span")?.textContent === label,
      ) ?? null;
    await click(folderButton("其他文件夹"));
    expect(host.querySelector(".account-navigation.active")).toBeNull();
    expect(folderButton("其他文件夹")?.classList.contains("active")).toBe(true);
    expect(host.querySelector(".list-heading h1")?.textContent).toBe(
      "其他文件夹",
    );
    expect(host.querySelectorAll(".mail-row-main")).toHaveLength(2);
    expect(host.textContent).not.toContain("此目录的服务器响应不可靠");
    expect(folderButton("其他文件夹")?.textContent).toContain("2");
    expect(folderButton("归档")?.textContent).toContain("1");

    const row = host.querySelector(".mail-row-main");
    await act(async () => {
      row!.dispatchEvent(
        new MouseEvent("contextmenu", {
          bubbles: true,
          cancelable: true,
          button: 2,
          clientX: 20,
          clientY: 20,
        }),
      );
    });
    const markRead = [
      ...document.querySelectorAll('[data-slot="context-menu-item"]'),
    ].find((item) => item.textContent?.includes("标记为已读"));
    await click(markRead ?? null);
    expect(
      commands.mock.calls.some(
        ([command, args]) =>
          command === "update_mail" && args?.action === "read",
      ),
    ).toBe(true);
    expect(folderButton("其他文件夹")?.textContent).toContain("1");

    await act(async () => {
      folderButton("其他文件夹")!.dispatchEvent(
        new MouseEvent("contextmenu", {
          bubbles: true,
          cancelable: true,
          button: 2,
          clientX: 20,
          clientY: 20,
        }),
      );
    });
    const markFolderRead = [
      ...document.querySelectorAll('[data-slot="context-menu-item"]'),
    ].find((item) => item.textContent?.includes("标记为已读"));
    await click(markFolderRead ?? null);
    expect(
      commands.mock.calls.some(
        ([command, args]) =>
          command === "mark_folder_read" &&
          args?.folder === "其他文件夹" &&
          args?.tree === true,
      ),
    ).toBe(true);
    expect(folderButton("其他文件夹")?.textContent).not.toContain("1");
    expect(folderButton("其他文件夹X")?.textContent).toContain("1");

    await act(async () => {
      folderButton("星标邮件")!.dispatchEvent(
        new MouseEvent("contextmenu", {
          bubbles: true,
          cancelable: true,
          button: 2,
          clientX: 20,
          clientY: 20,
        }),
      );
    });
    await click(
      [...document.querySelectorAll('[data-slot="context-menu-item"]')].find(
        (item) => item.textContent?.includes("标记为已读"),
      ) ?? null,
    );
    expect(
      commands.mock.calls.some(
        ([command, args]) =>
          command === "mark_folder_read" && args?.starred === true,
      ),
    ).toBe(true);

    await click(folderButton("归档"));
    expect(host.querySelectorAll(".mail-row-main")).toHaveLength(1);
    await click(folderButton("星标邮件"));
    expect(host.querySelector(".account-navigation.active")).toBeNull();
    expect(folderButton("星标邮件")?.classList.contains("active")).toBe(true);
    expect(host.querySelector(".list-heading h1")?.textContent).toBe(
      "星标邮件",
    );
    expect(host.querySelectorAll(".mail-row-main")).toHaveLength(1);
  });
  it("opens an isolated directory explanation without automatically retrying its server selection", async () => {
    const seed = await snapshot(localQuery);
    const folder = {
      accountId: seed.accounts[0].id,
      name: "Unsafe",
      displayName: "异常目录",
      delimiter: "/",
      selectable: true,
      roles: [],
      syncError: "服务器响应不可靠",
    };
    await act(async () => root.unmount());
    leaveDemo();
    vi.spyOn(api, "mailPage").mockResolvedValue({
      ...seed,
      messages: [],
      remoteFolders: [folder],
      nextCursor: null,
      revision: 1,
      reset: false,
      bodyCoverage: { known: 0, unknown: 0 },
    });
    const commands = vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string): Promise<T> =>
          (command === "account_folders" ? [folder] : []) as T,
      );
    root = createRoot(host);
    await act(async () => root.render(<App />));
    await click(
      host.querySelector('button[aria-label="展开 工作邮箱 的服务器文件夹"]'),
    );
    await click(
      [...host.querySelectorAll(".remote-folder-list button")].find((button) =>
        button.textContent?.includes("异常目录"),
      ) ?? null,
    );
    expect(host.textContent).toContain("目录来源已隔离");
    expect(
      commands.mock.calls.some(([command]) => command === "sync_remote_folder"),
    ).toBe(false);
  });
  it("blocks native context menus on blank areas and inputs without stopping custom handlers", () => {
    const input = host.querySelector('input[aria-label="搜索邮件"]')!;
    const custom = vi.fn();
    input.addEventListener("contextmenu", custom);
    const event = new MouseEvent("contextmenu", {
      bubbles: true,
      cancelable: true,
    });
    expect(input.dispatchEvent(event)).toBe(false);
    expect(event.defaultPrevented).toBe(true);
    expect(custom).toHaveBeenCalledOnce();
    expect(
      document.body.dispatchEvent(
        new MouseEvent("contextmenu", { bubbles: true, cancelable: true }),
      ),
    ).toBe(false);
  });
  it("keeps manually saved contact names in recipient suggestions", async () => {
    const seed = await snapshot(localQuery);
    const sender = seed.messages.find((m) => m.sender.includes("<"))!.sender;
    const email = sender.match(/<([^>]+)>/)![1];
    await api.call("save_contact", {
      contact: { id: "manual-contact", name: "My saved name", email },
    });
    const suggestions = await api.call<{ name: string; email: string }[]>(
      "contact_suggestions",
    );
    expect(
      suggestions.filter((a) => a.email.toLowerCase() === email.toLowerCase()),
    ).toEqual([{ id: "manual-contact", name: "My saved name", email }]);
  });
  it("shows loading while fetching and ignores a previous mail arriving late", async () => {
    const seed = await snapshot({ ...localQuery, view: "all" });
    const [first, second] = seed.messages;
    const originalCall = api.call;
    let releaseFirst!: () => void;
    let releaseSecond!: () => void;
    const firstGate = new Promise<void>((resolve) => {
      releaseFirst = resolve;
    });
    const secondGate = new Promise<void>((resolve) => {
      releaseSecond = resolve;
    });
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(
        command: string,
        args: Record<string, unknown> = {},
      ): Promise<T> => {
        if (command === "mail_detail") {
          if (args.id === first.id) await firstGate;
          if (args.id === second.id) await secondGate;
        }
        return originalCall<T>(command, args);
      },
    );
    try {
      await click(host.querySelector("button.mail-row-main"));
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        first.subject,
      );
      expect(host.querySelector(".mail-body-skeleton")).not.toBeNull();
      expect(host.querySelector(".reader-loading")).toBeNull();
      await click(host.querySelectorAll("button.mail-row-main")[1]);
      await act(async () => {
        releaseSecond();
        await secondGate;
      });
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        second.subject,
      );
      expect(host.querySelector(".mail-body-skeleton")).toBeNull();
      expect(host.querySelector(".reader-loading")).toBeNull();
      await act(async () => {
        releaseFirst();
        await firstGate;
      });
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        second.subject,
      );
    } finally {
      releaseFirst();
      releaseSecond();
    }
  });
  it("offers retry after a mail load fails and removes the redundant folder badge", async () => {
    const originalCall = api.call;
    let fail = true;
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(
        command: string,
        args: Record<string, unknown> = {},
      ): Promise<T> => {
        if (command === "mail_detail" && fail) throw new Error("模拟读取失败");
        return originalCall<T>(command, args);
      },
    );
    await click(host.querySelector("button.mail-row-main"));
    expect(host.querySelector(".reader-loading")?.textContent).toContain(
      "正文加载失败",
    );
    expect(host.querySelector(".reader-loading .animate-spin")).toBeNull();
    expect(host.querySelector(".message-heading h1")).not.toBeNull();
    fail = false;
    await click(host.querySelector(".reader-loading button"));
    expect(host.querySelector(".message-heading")).not.toBeNull();
    expect(host.querySelector(".message-metadata time")).not.toBeNull();
    expect(
      host.querySelector(".message-title-row [data-slot=badge]"),
    ).toBeNull();
    expect(
      host.querySelector(".message-metadata .message-tags [data-slot=badge]"),
    ).not.toBeNull();
    expect(
      host
        .querySelector(".message-metadata")
        ?.firstElementChild?.classList.contains("message-tags"),
    ).toBe(true);
    expect(host.querySelector(".message-metadata .saved-chip")).not.toBeNull();
  });
  it("expands and restores the current unread reader without remounting its content", async () => {
    await click(nav("本地存档"));
    await click(filter("未读"));
    await click(host.querySelector("button.mail-row-main"));
    const content = host.querySelector(".reader-scroll")!;
    const subject = host.querySelector(".message-heading h1")?.textContent;
    content.scrollTop = 120;
    await click(host.querySelector('button[aria-label="最大化阅读区域"]'));
    expect(host.querySelector(".app-shell.reader-expanded")).not.toBeNull();
    expect(host.querySelector(".reader-scroll")).toBe(content);
    expect(content.scrollTop).toBe(120);
    await click(host.querySelector('button[aria-label="还原阅读区域"]'));
    expect(host.querySelector(".app-shell.reader-expanded")).toBeNull();
    await click(host.querySelector('button[aria-label="最大化阅读区域"]'));
    await act(async () => {
      window.dispatchEvent(new KeyboardEvent("keydown", { key: "Escape" }));
    });
    expect(host.querySelector(".app-shell.reader-expanded")).toBeNull();
    expect(host.querySelector(".reader-scroll")).toBe(content);
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      subject,
    );
    expect(host.querySelector(".list-heading h1")?.textContent).toBe(
      "本地存档",
    );
    expect(
      filter("未读")?.getAttribute("aria-checked") === "true" ||
        filter("未读")?.getAttribute("data-state") === "on",
    ).toBe(true);
  });
  it.each(["全部邮件", "本地存档", "项目协作", "星标邮件", "工作邮箱"])(
    "keeps an opened message readable in %s after marking it read",
    async (scope) => {
      await click(nav(scope));
      await click(filter("未读"));
      const row = host.querySelector("button.mail-row-main");
      const subject = row?.querySelector(".row-subject")?.textContent;
      expect(subject).toBeTruthy();
      const before = host.querySelectorAll("button.mail-row-main").length;
      await click(row);
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        subject,
      );
      expect(
        host.querySelector(".message-body")?.textContent?.length,
      ).toBeGreaterThan(10);
      expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(
        before - 1,
      );
      expect(
        host.querySelector('button[aria-label="标记未读"]'),
      ).not.toBeNull();
      const title = host.querySelector(".list-heading h1")?.textContent;
      await click(filter("全部"));
      expect(host.querySelector(".list-heading h1")?.textContent).toBe(title);
      expect(host.querySelector(".message-heading h1")?.textContent).toBe(
        subject,
      );
    },
  );
  it("keeps the final unread message open when the category becomes empty and supports marking unread again", async () => {
    await click(nav("项目协作"));
    await click(filter("未读"));
    let lastSubject = "";
    while (host.querySelector("button.mail-row-main")) {
      const row = host.querySelector("button.mail-row-main")!;
      lastSubject = row.querySelector(".row-subject")!.textContent!;
      await click(row);
    }
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      lastSubject,
    );
    await click(host.querySelector('button[aria-label="标记未读"]'));
    expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(1);
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      lastSubject,
    );
    await click(
      [...host.querySelectorAll("button")].find(
        (b) => b.textContent === "撤销",
      ) ?? null,
    );
    expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(0);
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      lastSubject,
    );
    await click(nav("本地存档"));
    expect(host.querySelector(".message-heading")).toBeNull();
    expect(
      host.querySelectorAll("button.mail-row-main").length,
    ).toBeGreaterThan(1);
  });
  it("refreshes the current category when a read operation finishes after navigation", async () => {
    const seed = await snapshot(localQuery);
    seed.messages[0].sourceFolder = "Archive";
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    await click(nav("全部邮件"));
    await click(filter("未读"));
    let release!: () => void;
    const gate = new Promise<void>((resolve) => {
      release = resolve;
    });
    const originalCall = api.call;
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(
        command: string,
        args: Record<string, unknown> = {},
      ): Promise<T> => {
        if (command === "update_mail" && args.action === "read") await gate;
        return originalCall<T>(command, args);
      },
    );
    try {
      await click(host.querySelector("button.mail-row-main"));
      await click(nav("本地存档"));
      expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(
        seed.messages.length,
      );
      await act(async () => {
        release();
        await gate;
      });
      expect(host.querySelector(".list-heading h1")?.textContent).toBe(
        "本地存档",
      );
      expect(host.querySelectorAll("button.mail-row-main")).toHaveLength(
        seed.messages.length,
      );
      expect(host.querySelector(".message-heading")).toBeNull();
    } finally {
      release();
    }
  });
  it("returns only unread messages within each demo category", async () => {
    for (const query of [
      { ...localQuery, view: "all" },
      { ...localQuery, view: "starred" },
      { ...localQuery, view: "sent" },
      { ...localQuery, view: "trash" },
      { ...localQuery, folder: "项目协作" },
      { ...localQuery, accountId: "demo-work" },
    ]) {
      const all = await snapshot(query);
      const unread = await snapshot({ ...query, unreadOnly: true });
      expect(unread.messages.map((m) => m.id)).toEqual(
        all.messages.filter((m) => !m.isRead).map((m) => m.id),
      );
      expect(unread.matched).toBe(unread.messages.length);
    }
  });
});

it("opens saving guidance after a new account connects without submitting folder changes", async () => {
  await click(nav("设置与账号"));
  await click(
    [...host.querySelectorAll("button")].find(
      (b) => b.textContent?.trim() === "添加账号",
    ) || null,
  );
  await click(
    [...document.querySelectorAll("button.provider")].find((b) =>
      b.textContent?.includes("QQ 邮箱"),
    ) || null,
  );
  const input = document.querySelector("#email") as HTMLInputElement;
  await act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )!.set!.call(input, "fictional-test");
    input.dispatchEvent(new Event("input", { bubbles: true }));
    input.dispatchEvent(new Event("change", { bubbles: true }));
  });
  const realCall = api.call;
  let connected: import("./lib/types").Account | undefined;
  const mock = vi
    .spyOn(api, "call")
    .mockImplementation(async (command, args) => {
      if (command === "connect_account") {
        connected = args?.account as import("./lib/types").Account;
        expect(connected.email).toBe("fictional-test@qq.com");
        return "verified fixture" as never;
      }
      if (command === "retention_settings" && args?.id === connected?.id)
        return {
          account: connected,
          defaultSave: true,
          folders: [],
          overrides: [],
          summary: {
            dataDir: "/fixture",
            known: 0,
            saved: 0,
            savedBytes: 0,
            pending: 0,
            failedJobs: 0,
            lastSync: null,
            receiveError: null,
            warning: null,
          },
        } as never;
      return realCall(command, args);
    });
  await act(async () =>
    document
      .querySelector("form.account-form")!
      .dispatchEvent(new Event("submit", { bubbles: true, cancelable: true })),
  );
  expect(document.body.textContent).toContain("邮箱已连接");
  expect(document.body.textContent).toContain("本地保存状态");
  expect(document.body.textContent).toContain("fictional-test@qq.com");
  expect(mock).not.toHaveBeenCalledWith("save_retention", expect.anything());
  await click(
    [...document.querySelectorAll("button")].find(
      (b) => b.textContent?.trim() === "以后再设置",
    ) || null,
  );
  expect(document.querySelector('[role="dialog"]')).toBeNull();
});

it("cycles light, dark and system appearance and persists system mode", async () => {
  const toggle = host.querySelector<HTMLButtonElement>(
    'button[title="浅色模式 · 切换到深色模式"]',
  )!;
  expect(toggle.querySelector(".lucide-sun")).not.toBeNull();
  await click(toggle);
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  expect(document.documentElement.classList.contains("dark")).toBe(true);
  expect(localStorage.getItem("mail-theme")).toBe("dark");
  expect(toggle.getAttribute("title")).toBe("深色模式 · 切换为跟随系统外观");
  expect(toggle.querySelector(".lucide-moon")).not.toBeNull();
  await click(toggle);
  await act(async () => {
    await new Promise((resolve) => setTimeout(resolve, 0));
  });
  expect(localStorage.getItem("mail-theme")).toBe("system");
  expect(document.documentElement.classList.contains("dark")).toBe(false);
  expect(toggle.getAttribute("title")).toBe(
    "正在跟随系统外观 · 切换到浅色模式",
  );
  expect(toggle.querySelector(".lucide-monitor")).not.toBeNull();
});

it("renames and removes an imported local folder from its context menu", async () => {
  await click(nav("项目协作"));
  const folder = nav("项目协作")!;
  const openMenu = async () =>
    act(async () => {
      folder.dispatchEvent(
        new MouseEvent("contextmenu", {
          bubbles: true,
          cancelable: true,
          button: 2,
          clientX: 20,
          clientY: 20,
        }),
      );
    });
  const menuItem = (text: string) =>
    [...document.querySelectorAll('[data-slot="context-menu-item"]')].find(
      (item) => item.textContent?.trim() === text,
    ) ?? null;

  await openMenu();
  await click(menuItem("重命名"));
  const input = document.querySelector(
    '[role="dialog"] input[aria-label="本地文件夹名称"]',
  ) as HTMLInputElement;
  await act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )!.set!.call(input, "改名后的项目");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await click(
    [...document.querySelectorAll('[role="dialog"] button')].find(
      (button) => button.textContent === "重命名",
    ) ?? null,
  );
  expect(nav("改名后的项目")).not.toBeNull();
  expect(nav("项目协作")).toBeNull();
  expect(host.querySelector(".list-heading h1")?.textContent).toBe(
    "改名后的项目",
  );

  const renamed = nav("改名后的项目")!;
  await act(async () => {
    renamed.dispatchEvent(
      new MouseEvent("contextmenu", {
        bubbles: true,
        cancelable: true,
        button: 2,
        clientX: 20,
        clientY: 20,
      }),
    );
  });
  await click(menuItem("删除文件夹"));
  await click(
    [...document.querySelectorAll('[role="alertdialog"] button')].find(
      (button) => button.textContent === "删除文件夹",
    ) ?? null,
  );
  expect(nav("改名后的项目")).toBeNull();
  expect(host.querySelector(".list-heading h1")?.textContent).toBe("本地存档");
  expect(
    (await snapshot({ ...localQuery, folder: "改名后的项目" })).messages,
  ).toHaveLength(0);
  expect(
    (await snapshot(localQuery)).messages.filter(
      (mail) => mail.localFolder === "改名后的项目",
    ).length,
  ).toBe(0);
});

describe("notification mail opening", () => {
  beforeEach(async () => {
    await act(async () => root.unmount());
    vi.spyOn(api, "isDemo").mockReturnValue(false);
    root = createRoot(host);
    await act(async () => root.render(<App />));
  });
  function notificationMail() {
    const original = api.call;
    return vi
      .spyOn(api, "call")
      .mockImplementation(
        async <T,>(command: string, args: Record<string, unknown> = {}) => {
          if (command === "notification_mail")
            return original<T>("mail_metadata", { id: args.token });
          return original<T>(command, args);
        },
      );
  }
  it("opens the exact mail from settings, clears filters, and only marks that mail read", async () => {
    await seedReplyThread();
    const seed = await snapshot({ ...localQuery, listMode: "messages" });
    for (const mail of seed.messages) mail.isRead = false;
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    const target = seed.messages.find((mail) => mail.id === "older-reply")!;
    const calls = notificationMail();
    await click(
      [...host.querySelectorAll("button.nav-item")].find((b) =>
        b.textContent?.includes("设置"),
      )!,
    );
    await act(async () => notificationFixture.open(target.id));
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      target.subject,
    );
    expect(host.querySelector(".conversation-stream")).toBeNull();
    expect(
      calls.mock.calls
        .filter(([command]) => command === "update_mail")
        .map(([, args]) => args?.id),
    ).toEqual([target.id]);
    expect(localStorage.getItem("mail-list-mode")).toBe("conversations");
    expect(
      host.querySelector<HTMLInputElement>(
        'input[placeholder="搜索当前范围的邮件…"]',
      )?.value,
    ).toBe("");
  });
  it("defers while composing and opens after closing without replacing the draft", async () => {
    const seed = await snapshot({ ...localQuery, listMode: "messages" });
    const calls = notificationMail();
    await click(
      [...host.querySelectorAll("button")].find((b) =>
        b.textContent?.startsWith("写邮件"),
      )!,
    );
    const composer = document.querySelector(".compose-dialog");
    expect(composer).not.toBeNull();
    await act(async () => notificationFixture.open(seed.messages[0].id));
    expect(document.querySelector(".compose-dialog")).toBe(composer);
    expect(
      calls.mock.calls.some(([command]) => command === "notification_mail"),
    ).toBe(false);
    await click(
      [...document.querySelectorAll(".compose-dialog button")].find(
        (b) => b.getAttribute("aria-label") === "舍弃空白邮件",
      )!,
    );
    expect(document.querySelector(".compose-dialog")).toBeNull();
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[0].subject,
    );
  });
  it("repositions a repeated notification to the exact message instead of retaining its old scroll", async () => {
    await seedReplyThread();
    const seed = await snapshot({ ...localQuery, listMode: "messages" });
    const target = seed.messages.find((mail) => mail.id === "older-reply")!;
    notificationMail();
    await act(async () => notificationFixture.open(target.id));
    const viewport = host.querySelector<HTMLDivElement>(
      "#mail-reader-content",
    )!;
    viewport.scrollTop = 1200;
    await act(async () => notificationFixture.open(target.id));
    const reopened = host.querySelector<HTMLDivElement>(
      "#mail-reader-content",
    )!;
    expect(reopened).not.toBe(viewport);
    expect(reopened.scrollTop).toBe(0);
    expect(host.querySelector(".conversation-stream")).toBeNull();
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      target.subject,
    );
  });
  it("ignores a late earlier click and a late result after manual navigation", async () => {
    const seed = await snapshot({ ...localQuery, listMode: "messages" });
    const original = api.call;
    const pending = new Map<string, (mail: unknown) => void>();
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(command: string, args: Record<string, unknown> = {}) => {
        if (command === "notification_mail")
          return new Promise<T>((resolve) =>
            pending.set(String(args.token), resolve as (mail: unknown) => void),
          );
        return original<T>(command, args);
      },
    );
    await act(async () => notificationFixture.open("first"));
    await act(async () => notificationFixture.open("second"));
    // Let the startup search debounce expire while notification metadata is
    // pending. An unchanged empty search must not invalidate the latest click.
    await act(async () => {
      await new Promise((resolve) => setTimeout(resolve, 250));
    });
    await act(async () => pending.get("second")!(seed.messages[1]));
    await act(async () => pending.get("first")!(seed.messages[0]));
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      seed.messages[1].subject,
    );
    await act(async () => notificationFixture.open("third"));
    await click(nav("草稿箱"));
    await act(async () => pending.get("third")!(seed.messages[0]));
    expect(host.querySelector(".message-heading")).toBeNull();
    expect(host.querySelector("h1")?.textContent).toBe("草稿箱");
  });
  it("reports an unavailable target without changing the reading mail", async () => {
    await click(host.querySelector("button.mail-row-main"));
    const subject = host.querySelector(".message-heading h1")?.textContent;
    const original = api.call;
    vi.spyOn(api, "call").mockImplementation(
      async <T,>(command: string, args: Record<string, unknown> = {}) => {
        if (command === "notification_mail") throw new Error("通知邮件已移除");
        return original<T>(command, args);
      },
    );
    const error = vi.spyOn(toast, "error");
    await act(async () => notificationFixture.open("missing"));
    expect(host.querySelector(".message-heading h1")?.textContent).toBe(
      subject,
    );
    expect(error).toHaveBeenCalledWith(
      "无法打开通知邮件：Error: 通知邮件已移除",
    );
  });
});

it("switches interface language without remounting settings or altering unsaved model input", async () => {
  await click(nav("设置与账号"));
  const tab = (name: string) =>
    [...host.querySelectorAll('[role="tab"]')].find((element) =>
      element.textContent?.includes(name),
    ) || null;
  await click(tab("阅读与写信"));
  const input = host.querySelector(
    'input[placeholder="输入模型 ID，或从列表选择"]',
  ) as HTMLInputElement;
  await act(async () => {
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )!.set!.call(input, "unsaved-i18n-fixture");
    input.dispatchEvent(new Event("input", { bubbles: true }));
  });
  await click(tab("应用偏好"));
  try {
    await act(async () => setInterfaceLanguage("en"));
    expect(nav("All mail")).not.toBeNull();
    expect(
      host.querySelector(
        'input[placeholder="Enter a model ID or choose from the list"]',
      ),
    ).toBe(input);
    expect(input.value).toBe("unsaved-i18n-fixture");
    expect(
      host.querySelector(".settings-section:not([hidden])")?.textContent,
    ).toContain("Interface language");
    await click(tab("About Anser"));
    await click(tab("Reading & composing"));
    expect(
      host.querySelector(".settings-section:not([hidden])")?.contains(input),
    ).toBe(true);
    expect(input.value).toBe("unsaved-i18n-fixture");
  } finally {
    await act(async () => setInterfaceLanguage("zh-CN"));
  }
});

describe("message row context menu", () => {
  const openMenu = async (row: Element) => {
    await act(async () => {
      row.dispatchEvent(
        new MouseEvent("contextmenu", {
          bubbles: true,
          cancelable: true,
          button: 2,
          clientX: 20,
          clientY: 20,
        }),
      );
    });
  };
  const item = (label: string) =>
    [...document.querySelectorAll('[data-slot="context-menu-item"]')].find(
      (element) => element.textContent?.includes(label),
    ) ?? null;
  it("offers the reader actions with state-aware labels", async () => {
    const seed = await snapshot(localQuery);
    const mail = { ...seed.messages[0], starred: true, isRead: true };
    seed.messages = [mail, ...seed.messages.slice(1)];
    await act(async () => root.unmount());
    localStorage.setItem("mail-desktop-demo-v1", JSON.stringify(seed));
    api.restoreDemo();
    root = createRoot(host);
    await act(async () => root.render(<App />));
    await click(nav("本地存档"));
    const commands = vi.spyOn(api, "call");
    await openMenu(host.querySelector(".mail-row-main")!);
    for (const label of [
      "取消星标",
      "标记为未读",
      "导出完整原始邮件",
      "打印这封邮件",
      "归入本地文件夹",
      "移到本地废纸篓",
      "回复",
      "全部回复",
      "转发",
    ])
      expect(item(label)).not.toBeNull();
    await click(item("取消星标"));
    expect(
      commands.mock.calls.some(
        ([command, args]) =>
          command === "update_mail" &&
          args?.id === mail.id &&
          args?.action === "star" &&
          args?.value === "false",
      ),
    ).toBe(true);
  });
});
