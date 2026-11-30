// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { NeteaseTagPluginSettings } from "./netease-tag-plugin";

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

const enabledState = {
  enabled: true,
  localSync: false,
  connectedAccounts: 2,
  importedTagCount: 3,
  importedTags: ["gpt", "客户"],
};

function switches() {
  return [...host.querySelectorAll<HTMLButtonElement>("[role=switch]")];
}

async function click(node: HTMLElement) {
  await act(async () =>
    node.dispatchEvent(new MouseEvent("click", { bubbles: true })),
  );
}

it("toggles the plugin and refreshes the snapshot", async () => {
  const onChanged = vi.fn();
  callMock.mockResolvedValue({ ...enabledState, enabled: false });
  await act(async () =>
    root.render(
      <NeteaseTagPluginSettings state={enabledState} onChanged={onChanged} />,
    ),
  );
  expect(host.textContent).toContain("2");
  expect(host.textContent).toContain("3");
  await click(switches()[0]);
  expect(callMock).toHaveBeenCalledWith("set_netease_tag_plugin", {
    enabled: false,
  });
  expect(onChanged).toHaveBeenCalled();
});

it("enables local tag sync and disables it while the plugin is off", async () => {
  callMock.mockResolvedValue({ ...enabledState, localSync: true });
  await act(async () =>
    root.render(
      <NeteaseTagPluginSettings state={enabledState} onChanged={() => {}} />,
    ),
  );
  await click(switches()[1]);
  expect(callMock).toHaveBeenCalledWith("set_netease_tag_local_sync", {
    enabled: true,
  });

  callMock.mockClear();
  await act(async () =>
    root.render(
      <NeteaseTagPluginSettings
        state={{ ...enabledState, enabled: false }}
        onChanged={() => {}}
      />,
    ),
  );
  expect(switches()[1].disabled).toBe(true);
  await click(switches()[1]);
  expect(callMock).not.toHaveBeenCalled();
});
