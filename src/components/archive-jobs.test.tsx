// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { beforeEach, afterEach, expect, it, vi } from "vitest";
import { ArchiveJobsPanel, type ArchiveJob } from "./archive-jobs";
import { SettingsLayout } from "./settings-layout";
import { Input } from "./ui/input";
import * as api from "@/lib/api";
let root: Root, host: HTMLDivElement, items: ArchiveJob[];
async function click(label: string) {
  const b = [...document.querySelectorAll("button")].find(
    (b) => b.textContent?.trim() === label,
  );
  expect(b).toBeTruthy();
  await act(async () => b!.click());
}
async function render() {
  await act(async () => root.render(<ArchiveJobsPanel />));
}
beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  items = [];
  vi.spyOn(api, "call").mockImplementation(async (command) =>
    command === "archive_jobs" ? (items as never) : (undefined as never),
  );
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  vi.restoreAllMocks();
});
function job(status: string, error = ""): ArchiveJob {
  return {
    id: status,
    mailId: "mail",
    accountEmail: "test@example.com",
    subject: "example",
    folder: "收件箱",
    status,
    error,
    updatedAt: "",
  };
}
it("separates pending, paused, failed and actual complete tasks and keeps reasons", async () => {
  items = [
    job("queued"),
    job("paused"),
    job("blocked", "来源已失效"),
    job("completed"),
  ];
  await render();
  expect(document.body.textContent).toContain("来源已失效");
  expect(document.body.textContent).toContain("完整已保存");
  await click("继续保存");
  expect(api.call).toHaveBeenCalledWith("archive_job_action", {
    id: "paused",
    action: "resume",
  });
  await click("重新检查并保存");
  expect(api.call).toHaveBeenCalledWith("archive_job_action", {
    id: "blocked",
    action: "retry",
  });
});
it("splits messages, accounts and folders and omits actions for completed records", async () => {
  items = [job("completed")];
  await render();
  const table = host.querySelector("table")!;
  expect(
    [...table.querySelectorAll("th")].map((head) => head.dataset.column),
  ).toEqual(["task", "account", "folder", "status"]);
  const row = table.querySelector("tbody tr")!;
  expect(row.querySelector('td[data-column="account"]')?.textContent).toBe(
    items[0].accountEmail,
  );
  expect(host.textContent).not.toContain("暂停全部待保存");
});
it("applies global controls to all tasks and refuses duplicate clicks while in flight", async () => {
  items = [job("running")];
  await render();
  let resolve!: () => void;
  vi.mocked(api.call).mockImplementation(async (command) =>
    command === "archive_job_action"
      ? (new Promise<void>((r) => {
          resolve = r;
        }) as never)
      : (items as never),
  );
  await click("暂停全部待保存");
  const button = [...document.querySelectorAll("button")].find(
    (b) => b.textContent === "取消全部未完成",
  )!;
  expect(button.disabled).toBe(true);
  await click("暂停全部待保存");
  expect(
    vi.mocked(api.call).mock.calls.filter(([c]) => c === "archive_job_action"),
  ).toHaveLength(1);
  expect(api.call).toHaveBeenCalledWith("archive_job_action", {
    id: "",
    action: "pause",
  });
  await act(async () => resolve());
});
it("shows load and action failures without pretending a save completed", async () => {
  items = [job("blocked")];
  await render();
  vi.mocked(api.call).mockRejectedValue(new Error("不能读取来源"));
  await click("重新检查并保存");
  expect(document.body.textContent).toContain("不能读取来源");
  expect(document.body.textContent).not.toContain("完整已保存");
});
it("collapses records and task actions until the settings section is opened", async () => {
  items = [job("queued")];
  await act(async () => root.render(<ArchiveJobsPanel defaultCollapsed />));
  expect(host.querySelector('[aria-label="完整保存任务记录"]')).toBeNull();
  const trigger = host.querySelector(
    '[aria-label="展开或收起完整保存任务"]',
  ) as HTMLButtonElement;
  expect(trigger.getAttribute("aria-expanded")).toBe("false");
  await act(async () => trigger.click());
  expect(host.textContent).toContain("example");
  await click("暂停");
  expect(api.call).toHaveBeenCalledWith("archive_job_action", {
    id: "queued",
    action: "pause",
  });
});

it("pauses polling in an inactive settings tab while preserving the mounted panel", async () => {
  vi.useFakeTimers();
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  const renderSettings = (section: string) =>
    act(async () =>
      root.render(
        <SettingsLayout
          value={section}
          onValueChange={() => {}}
          accountCount={0}
          accounts={null}
          archive={null}
          preferences={null}
          plugins={null}
          composing={null}
          tasks={
            <>
              <Input defaultValue="Unsaved" />
              <ArchiveJobsPanel />
            </>
          }
          about={null}
        />,
      ),
    );
  try {
    await renderSettings("accounts");
    const input = host.querySelector("input")!;
    await act(async () => vi.advanceTimersByTimeAsync(5000));
    expect(api.call).not.toHaveBeenCalled();
    await renderSettings("tasks");
    expect(api.call).toHaveBeenCalledExactlyOnceWith("archive_jobs");
    await act(async () => vi.advanceTimersByTimeAsync(5000));
    expect(api.call).toHaveBeenCalledTimes(2);
    await renderSettings("accounts");
    await act(async () => vi.advanceTimersByTimeAsync(10000));
    expect(api.call).toHaveBeenCalledTimes(2);
    await renderSettings("tasks");
    expect(api.call).toHaveBeenCalledTimes(3);
    expect(host.querySelector("input")).toBe(input);
  } finally {
    vi.useRealTimers();
    vi.unstubAllGlobals();
  }
});
