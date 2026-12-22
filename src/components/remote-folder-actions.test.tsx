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
import {
  DeleteRemoteFolderDialog,
  RenameRemoteFolderDialog,
  type RemoteFolderTarget,
} from "./remote-folder-actions";
import * as api from "@/lib/api";
import type { Account, RemoteFolder } from "@/lib/types";

let root: Root, host: HTMLDivElement;
let calls: MockInstance<typeof api.call>;
const account: Account = {
  id: "a",
  name: "测试邮箱",
  email: "a@example.com",
  provider: "neteaseWork",
  protocol: "imap",
  incomingHost: "imap.qiye.163.com",
  incomingPort: 993,
  incomingTls: "tls",
  smtpHost: "smtp.qiye.163.com",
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
const folder: RemoteFolder = {
  accountId: account.id,
  name: "Projects/2026",
  displayName: "Projects/2026",
  delimiter: "/",
  selectable: true,
};
const target: RemoteFolderTarget = { account, folder };
const renamed: RemoteFolder = {
  ...folder,
  name: "Projects/2027",
  displayName: "Projects/2027",
};

function button(label: string) {
  return [...document.querySelectorAll<HTMLButtonElement>("button")].find(
    (item) => item.textContent?.trim() === label,
  )!;
}

async function click(element: HTMLElement) {
  await act(async () => element.click());
}

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  vi.stubGlobal(
    "ResizeObserver",
    class {
      observe() {}
      unobserve() {}
      disconnect() {}
    },
  );
  calls = vi
    .spyOn(api, "call")
    .mockImplementation(
      async <T,>(command: string, _args: Record<string, unknown> = {}) => {
        if (command === "rename_remote_folder") return [renamed] as T;
        if (command === "delete_remote_folder") return [] as T;
        throw new Error(command);
      },
    );
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

it("renames the exact server folder path", async () => {
  const onRenamed = vi.fn();
  const onClose = vi.fn();
  await act(async () =>
    root.render(
      <RenameRemoteFolderDialog
        target={target}
        onClose={onClose}
        onRenamed={onRenamed}
      />,
    ),
  );
  const input = document.getElementById(
    "rename-remote-folder-name",
  ) as HTMLInputElement;
  expect(input.value).toBe("Projects/2026");
  Object.getOwnPropertyDescriptor(
    HTMLInputElement.prototype,
    "value",
  )!.set!.call(input, "Projects/2027");
  await act(async () =>
    input.dispatchEvent(new Event("input", { bubbles: true })),
  );
  await click(button("重命名远程文件夹"));
  expect(calls).toHaveBeenCalledWith("rename_remote_folder", {
    id: account.id,
    folder: "Projects/2026",
    name: "Projects/2027",
  });
  expect(onRenamed).toHaveBeenCalledWith(account.id, [renamed], folder);
  expect(onClose).toHaveBeenCalledOnce();
});

it("requires destructive confirmation before deleting the exact server folder path", async () => {
  const onDeleted = vi.fn();
  const onClose = vi.fn();
  await act(async () =>
    root.render(
      <DeleteRemoteFolderDialog
        target={target}
        onClose={onClose}
        onDeleted={onDeleted}
      />,
    ),
  );
  const remove = button("删除远程文件夹");
  expect(remove.disabled).toBe(true);
  await click(document.getElementById("delete-remote-folder-confirm")!);
  expect(remove.disabled).toBe(false);
  await click(remove);
  expect(calls).toHaveBeenCalledWith("delete_remote_folder", {
    id: account.id,
    folder: "Projects/2026",
  });
  expect(onDeleted).toHaveBeenCalledWith(account.id, [], folder);
  expect(onClose).toHaveBeenCalledOnce();
});
