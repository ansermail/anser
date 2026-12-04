// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import { setInterfaceLanguage } from "../lib/i18n";
import { DesktopTitlebar } from "./desktop-titlebar";
import { Dialog, DialogContent, DialogTitle } from "./ui/dialog";
import { Sheet, SheetContent, SheetTitle } from "./ui/sheet";

const state = vi.hoisted(() => ({
  native: true,
  windows: true,
  linux: false,
  maximized: false,
  resized: undefined as (() => void) | undefined,
  minimize: vi.fn(),
  maximize: vi.fn(),
  close: vi.fn(),
  stop: vi.fn(),
  error: vi.fn(),
}));
vi.mock("../lib/api", () => ({
  get native() {
    return state.native;
  },
}));
vi.mock("../lib/platform", () => ({
  isWindows: () => state.windows,
  isLinux: () => state.linux,
}));
vi.mock("sonner", () => ({ toast: { error: state.error } }));
vi.mock("@tauri-apps/api/window", () => ({
  getCurrentWindow: () => ({
    minimize: state.minimize,
    toggleMaximize: state.maximize,
    close: state.close,
    isMaximized: async () => state.maximized,
    onResized: async (callback: () => void) => {
      state.resized = callback;
      return state.stop;
    },
  }),
}));

let host: HTMLDivElement;
let root: Root;
beforeEach(() => {
  vi.clearAllMocks();
  setInterfaceLanguage("en");
  state.native = true;
  state.windows = true;
  state.linux = false;
  state.maximized = false;
  state.resized = undefined;
  state.minimize.mockResolvedValue(undefined);
  state.close.mockResolvedValue(undefined);
  state.maximize.mockImplementation(async () => {
    state.maximized = !state.maximized;
  });
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  setInterfaceLanguage("zh-CN");
});
async function render() {
  await act(async () => root.render(<DesktopTitlebar />));
}
async function click(label: string) {
  const button = host.querySelector<HTMLButtonElement>(
    `button[aria-label="${label}"]`,
  );
  expect(button).not.toBeNull();
  await act(async () => button!.click());
}

it("uses three accessible shadcn window actions without a duplicated app caption", async () => {
  await render();
  expect(host.querySelectorAll('button[data-slot="button"]')).toHaveLength(3);
  expect(host.textContent).toBe("");
  expect(host.querySelector("img")).toBeNull();
  await click("Minimize window");
  expect(state.minimize).toHaveBeenCalledOnce();
  await click("Maximize window");
  expect(state.maximize).toHaveBeenCalledOnce();
  expect(
    host.querySelector('button[aria-label="Restore window"]'),
  ).not.toBeNull();
  await click("Restore window");
  expect(state.maximized).toBe(false);
  await click("Close window");
  expect(state.close).toHaveBeenCalledOnce();
});

it("tracks maximization changed by native dragging and releases its resize listener", async () => {
  await render();
  expect(document.documentElement.dataset.windowMaximized).toBe("false");
  state.maximized = true;
  await act(async () => state.resized?.());
  expect(
    host.querySelector('button[aria-label="Restore window"]'),
  ).not.toBeNull();
  expect(document.documentElement.dataset.windowMaximized).toBe("true");
  await act(async () => root.unmount());
  expect(state.stop).toHaveBeenCalledOnce();
  expect(document.documentElement.dataset.windowMaximized).toBeUndefined();
  root = createRoot(host);
});

it.each([
  [false, true, false],
  [true, false, false],
])(
  "keeps native controls out of browsers and Mac windows (%s, %s, %s)",
  async (native, windows, linux) => {
    state.native = native;
    state.windows = windows;
    state.linux = linux;
    await render();
    expect(host.querySelectorAll("button")).toHaveLength(0);
    expect(state.resized).toBeUndefined();
    expect(host.querySelector("[data-tauri-drag-region]")).not.toBeNull();
  },
);

it("uses system-style caption controls without an extra Linux title row", async () => {
  state.windows = false;
  state.linux = true;
  await render();
  expect(host.querySelectorAll('button[data-slot="button"]')).toHaveLength(3);
  expect(host.textContent).toBe("");
  await click("Minimize window");
  expect(state.minimize).toHaveBeenCalledOnce();
  await click("Maximize window");
  expect(state.maximize).toHaveBeenCalledOnce();
  await click("Close window");
  expect(state.close).toHaveBeenCalledOnce();
});

it("reports a failed native action and keeps the controls usable", async () => {
  state.minimize.mockRejectedValueOnce(new Error("native operation failed"));
  await render();
  await click("Minimize window");
  expect(state.error).toHaveBeenCalledWith("Unable to control this window");
  expect(host.querySelector<HTMLButtonElement>("button")!.disabled).toBe(false);
  await click("Close window");
  expect(state.close).toHaveBeenCalledOnce();
});

it("keeps an open draft dialog intact when a caption action is clicked", async () => {
  const changed = vi.fn();
  await act(async () =>
    root.render(
      <>
        <DesktopTitlebar />
        <Dialog open onOpenChange={changed}>
          <DialogContent aria-describedby={undefined}>
            <DialogTitle>Mail draft</DialogTitle>
          </DialogContent>
        </Dialog>
      </>,
    ),
  );
  await act(async () => new Promise((resolve) => setTimeout(resolve, 0)));
  const button = host.querySelector<HTMLButtonElement>(
    'button[aria-label="Minimize window"]',
  )!;
  await act(async () => {
    button.dispatchEvent(
      new MouseEvent("pointerdown", { bubbles: true, cancelable: true }),
    );
    button.click();
  });
  expect(changed).not.toHaveBeenCalled();
  expect(state.minimize).toHaveBeenCalledOnce();
});

it("marks right-side sheets with data-side and offsets them below the Windows titlebar", async () => {
  await act(async () =>
    root.render(
      <>
        <DesktopTitlebar />
        <Sheet open>
          <SheetContent
            side="right"
            className="wb-editor"
            aria-describedby={undefined}
          >
            <SheetTitle>Add work record</SheetTitle>
          </SheetContent>
        </Sheet>
      </>,
    ),
  );
  const sheet = document.body.querySelector<HTMLElement>(
    '[data-slot="sheet-content"]',
  );
  expect(sheet?.getAttribute("data-side")).toBe("right");
  const css = readFileSync(resolve(process.cwd(), "src/index.css"), "utf8");
  expect(css).toMatch(
    /:is\(\s*:root\[data-platform="windows"\],\s*:root\[data-platform="linux"\]\s*\)\[data-desktop="true"\][\s\S]*?\[data-slot="sheet-overlay"\][\s\S]*?top:\s*var\(--window-titlebar-height\)/,
  );
  expect(css).toMatch(
    /:is\(\s*:root\[data-platform="windows"\],\s*:root\[data-platform="linux"\]\s*\)\[data-desktop="true"\][\s\S]*?\[data-slot="sheet-content"\]\[data-side="right"\][\s\S]*?top:\s*var\(--window-titlebar-height\)[\s\S]*?height:\s*calc\(100dvh\s*-\s*var\(--window-titlebar-height\)\)/,
  );
  expect(css).toMatch(
    /:root\[data-platform="linux"\]\s+\.window-control\[data-slot="button"\][\s\S]*?border-radius:\s*9999px/,
  );
  expect(css).toMatch(
    /:root\[data-platform="linux"\]\[data-desktop="true"\]\s*\{[\s\S]*?--window-titlebar-height:\s*36px/,
  );
  expect(css).toMatch(
    /:root\[data-platform="linux"\]\[data-desktop="true"\]\s*\.app-shell,[\s\S]*?\.external-mail\s*\{[\s\S]*?border-radius:\s*var\(--window-radius\)[\s\S]*?clip-path:\s*inset\(0 round var\(--window-radius\)\)/,
  );
  expect(css).toMatch(
    /:root\[data-platform="linux"\]\s+\.window-controls\s*\{[\s\S]*?top:\s*6px[\s\S]*?right:\s*18px/,
  );
  expect(css).toMatch(
    /:root\[data-platform="linux"\]\[data-desktop="true"\]\s+\.app-actions\s*\{[\s\S]*?right:\s*112px/,
  );
  expect(css).toMatch(
    /:root\[data-platform="linux"\]\[data-desktop="true"\]\s+\.mail-sidebar\[data-slot="sidebar-container"\]\s*\{[\s\S]*?top:\s*0;[\s\S]*?height:\s*100dvh/,
  );
  expect(css).toMatch(
    /:root\[data-platform="linux"\]\[data-desktop="true"\]\s+\.mail-sidebar-header\s*\{[\s\S]*?padding-top:\s*0/,
  );
  expect(css).toMatch(
    /\.brand img\s*\{[\s\S]*?width:\s*36px;[\s\S]*?height:\s*36px/,
  );
  expect(css).toMatch(
    /\.mail-sidebar-header\s*\{[\s\S]*?padding:\s*4px 8px 8px/,
  );
  expect(css).toMatch(
    /:is\(\s*:root\[data-platform="windows"\],\s*:root\[data-platform="linux"\]\s*\)\[data-desktop="true"\]\s+\.mail-sidebar-header\s*\{[\s\S]*?padding-top:\s*0/,
  );
});
