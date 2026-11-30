// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { NeteaseTagSync } from "./netease-tag-sync";
import { makeAccount } from "@/lib/providers";
import type { Account, NeteaseTagAccount } from "@/lib/types";

const callMock = vi.hoisted(() => vi.fn());
vi.mock("@/lib/api", () => ({ call: callMock }));

let root: Root;
let host: HTMLDivElement;

beforeEach(() => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  callMock.mockReset();
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});

afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  vi.restoreAllMocks();
});

function neteaseAccount(): Account {
  return {
    ...makeAccount("neteaseWork"),
    id: "netease-1",
    name: "网易企业邮",
    email: "user@corp.example",
  };
}

const connectedStatus: NeteaseTagAccount = {
  accountId: "netease-1",
  connected: true,
  baseUrl: "https://mail.qiye.163.com/",
  lastSync: "2026-11-30T10:00:00+08:00",
  lastError: "",
  tagCount: 2,
  remoteMailCount: 12,
  matchedMailCount: 8,
  truncated: false,
};

function button(label: string) {
  return [...host.querySelectorAll("button")].find(
    (node) => node.textContent?.trim() === label,
  );
}

async function click(node: HTMLElement) {
  await act(async () =>
    node.dispatchEvent(new MouseEvent("click", { bubbles: true })),
  );
}

it("only renders NetEase accounts and shows synced counts", async () => {
  await act(async () =>
    root.render(
      <NeteaseTagSync
        accounts={[neteaseAccount(), makeAccount("gmail")]}
        statuses={[connectedStatus]}
        tags={[
          {
            accountId: "netease-1",
            name: "客户",
            remoteId: "客户",
            color: "#12AB34",
            groupName: "",
            isSystem: false,
            isHidden: false,
            position: 0,
          },
        ]}
        onChanged={() => {}}
      />,
    ),
  );
  expect(host.textContent).toContain("网易企业邮");
  expect(host.textContent).toContain("12");
  expect(host.textContent).toContain("8");
  expect(host.textContent).toContain("客户");
  expect(host.textContent).not.toContain("Gmail");
});

it("connects a new web session and refreshes the snapshot", async () => {
  const onChanged = vi.fn();
  callMock.mockResolvedValue({ ...connectedStatus, connected: true });
  await act(async () =>
    root.render(
      <NeteaseTagSync accounts={[neteaseAccount()]} onChanged={onChanged} />,
    ),
  );
  await click(button("连接网易网页")!);
  expect(callMock).toHaveBeenCalledWith("connect_netease_web", {
    accountId: "netease-1",
  });
  expect(onChanged).toHaveBeenCalled();
});

it("syncs immediately and requires a second click to disconnect", async () => {
  callMock.mockResolvedValue(connectedStatus);
  await act(async () =>
    root.render(
      <NeteaseTagSync
        accounts={[neteaseAccount()]}
        statuses={[connectedStatus]}
        onChanged={() => {}}
      />,
    ),
  );
  await click(button("立即同步")!);
  expect(callMock).toHaveBeenCalledWith("sync_netease_tags", {
    accountId: "netease-1",
  });
  await click(button("断开")!);
  expect(callMock).not.toHaveBeenCalledWith("disconnect_netease_tags", {
    accountId: "netease-1",
  });
  await click(button("确认断开")!);
  expect(callMock).toHaveBeenCalledWith("disconnect_netease_tags", {
    accountId: "netease-1",
  });
});

it("renders nothing when no NetEase account is configured", async () => {
  await act(async () =>
    root.render(
      <NeteaseTagSync accounts={[makeAccount("qq")]} onChanged={() => {}} />,
    ),
  );
  expect(host.textContent).toBe("");
});

it("renders nothing when the plugin is disabled", async () => {
  await act(async () =>
    root.render(
      <NeteaseTagSync
        accounts={[neteaseAccount()]}
        statuses={[connectedStatus]}
        enabled={false}
        onChanged={() => {}}
      />,
    ),
  );
  expect(host.textContent).toBe("");
});
