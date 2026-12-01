// @vitest-environment jsdom
import { act } from "react";
import { createRoot } from "react-dom/client";
import { expect, it, vi } from "vitest";
import type { Account } from "@/lib/types";
import { WebTagProviderSettings } from "./web-tag-provider-settings";

const call = vi.hoisted(() => vi.fn());
vi.mock("@/lib/api", () => ({ call }));

it("lists empty web tags in the plugin card with an explicit visibility note", async () => {
  call.mockResolvedValue({
    localSync: false,
    statuses: [
      {
        accountId: "account-1",
        connected: true,
        lastSync: "2026-11-30T12:00:00+08:00",
        tagCount: 2,
        matchedTagCount: 1,
        remoteMailCount: 2,
        matchedMailCount: 1,
        truncated: false,
        tags: [
          {
            id: "used",
            name: "Used",
            color: "#2f6c57",
            groupName: "Project",
            matchedMailCount: 1,
          },
          {
            id: "empty",
            name: "Empty",
            color: "#b86543",
            groupName: "Project",
            matchedMailCount: 0,
          },
        ],
      },
    ],
  });
  const account = {
    id: "account-1",
    name: "网易邮箱",
    email: "fixture@163.com",
    provider: "netease",
  } as Account;
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  const element = document.createElement("div");
  document.body.append(element);
  const root = createRoot(element);
  try {
    await act(async () =>
      root.render(
        <WebTagProviderSettings
          id="io.github.ansermail.netease-tags"
          accountTypes={[{ provider: "netease" }]}
          accounts={[account]}
          onChanged={() => {}}
          errorMessage={String}
        />,
      ),
    );
    await act(async () => new Promise((resolve) => setTimeout(resolve, 0)));

    expect(element.textContent).toContain("Used");
    expect(element.textContent).toContain("Empty");
    expect(element.textContent).toContain("0 封");
    expect(element.textContent).toContain(
      "侧栏和本地标签只显示有本地邮件的标签",
    );
  } finally {
    await act(async () => root.unmount());
    element.remove();
    call.mockReset();
  }
});
