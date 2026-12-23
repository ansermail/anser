// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import {
  afterEach,
  beforeEach,
  expect,
  it,
  vi,
  type MockInstance,
} from "vitest";
import { RemoveAccountDialog } from "./remove-account-dialog";
import * as api from "@/lib/api";
import type { Account } from "@/lib/types";

let root: Root, host: HTMLDivElement;
const done = vi.fn();
const account: Account = {
  id: "a",
  name: "测试邮箱",
  email: "a@example.com",
  provider: "custom",
  protocol: "imap",
  incomingHost: "imap.example.com",
  incomingPort: 993,
  incomingTls: "tls",
  smtpHost: "smtp.example.com",
  smtpPort: 465,
  smtpTls: "tls",
  username: "a@example.com",
  smtpUsername: "",
  auth: "password",
  oauthClientId: "",
  ewsUrl: "",
  enabled: true,
  saveLocally: true,
  lastSync: null,
  error: null,
};
const preview = {
  count: 3,
  bytes: 1024,
  offlineOnly: 1,
  reviewToken: "reviewed-scope",
  accounts: [
    { accountId: "a", name: account.name, email: account.email, count: 3 },
  ],
};
let calls: MockInstance<typeof api.call>;
function button(label: string) {
  return [...document.querySelectorAll<HTMLButtonElement>("button")].find(
    (item) => item.textContent?.trim() === label,
  )!;
}
async function click(element: HTMLElement) {
  await act(async () => element.click());
}
beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  done.mockClear();
  calls = vi
    .spyOn(api, "call")
    .mockImplementation(
      async <T,>(command: string, _args: Record<string, unknown> = {}) => {
        if (command === "archive_deletion_preview") return preview as T;
        if (command === "account_action")
          return {
            deleted: 3,
            freedBytes: 1024,
            cleanupPending: false,
          } as T;
        throw new Error(command);
      },
    );
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
  await act(async () =>
    root.render(<RemoveAccountDialog account={account} onRemoved={done} />),
  );
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("keeps archives by default and submits no deletion scope", async () => {
  expect(document.body.textContent).toContain("3 份本地存档");
  expect(
    document
      .getElementById("remove-account-delete-archives")
      ?.getAttribute("aria-checked"),
  ).toBe("false");
  await click(document.getElementById("remove-account-confirm")!);
  await click(button("移除账号"));
  expect(calls).toHaveBeenCalledWith("account_action", {
    id: "a",
    remove: true,
    deleteArchives: false,
    expectedCount: 0,
    expectedToken: "",
  });
  expect(done).toHaveBeenCalledOnce();
});

it("requires acknowledgement and sends the reviewed scope when deleting archives", async () => {
  await click(document.getElementById("remove-account-delete-archives")!);
  expect(document.body.textContent).toContain("不会删除服务器邮件");
  expect(button("移除账号").disabled).toBe(true);
  await click(document.getElementById("remove-account-confirm")!);
  await click(button("移除账号"));
  expect(calls).toHaveBeenCalledWith("account_action", {
    id: "a",
    remove: true,
    deleteArchives: true,
    expectedCount: 3,
    expectedToken: "reviewed-scope",
  });
});

it("keeps the dialog open and resets confirmation after a rejected scope", async () => {
  const base = calls.getMockImplementation()!;
  calls.mockImplementation(
    async <T,>(command: string, args: Record<string, unknown> = {}) => {
      if (command === "account_action")
        throw new Error("存档范围已变化，请重新查看删除范围后确认");
      return base(command, args);
    },
  );
  await click(document.getElementById("remove-account-delete-archives")!);
  await click(document.getElementById("remove-account-confirm")!);
  await click(button("移除账号"));
  expect(document.body.textContent).toContain("存档范围已变化");
  expect(document.querySelector('[role="dialog"]')).not.toBeNull();
  expect(button("移除账号").disabled).toBe(true);
  expect(done).not.toHaveBeenCalled();
});
