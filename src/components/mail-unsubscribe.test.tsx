// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, expect, it, vi } from "vitest";
import { MailUnsubscribe } from "./mail-unsubscribe";
import type { UnsubscribeInfo, UnsubscribeOutcome } from "@/lib/api";

const backend = vi.hoisted(() => ({
  getUnsubscribeInfo: vi.fn(),
  unsubscribeMail: vi.fn(),
}));
vi.mock("@/lib/api", () => ({
  getUnsubscribeInfo: backend.getUnsubscribeInfo,
  unsubscribeMail: backend.unsubscribeMail,
}));

let root: Root, host: HTMLDivElement;
const onOpenLink = vi.fn();
const onComposeUnsubscribe = vi.fn();

function info(value: Partial<UnsubscribeInfo>): UnsubscribeInfo {
  return { httpsUrl: null, mailto: null, oneClick: false, ...value };
}
async function render(mailId = "mail-1") {
  await act(async () =>
    root.render(
      <MailUnsubscribe
        mailId={mailId}
        onOpenLink={onOpenLink}
        onComposeUnsubscribe={onComposeUnsubscribe}
      />,
    ),
  );
}
function button(label: string) {
  return [...document.querySelectorAll("button")].find((b) =>
    b.textContent?.includes(label),
  );
}
async function click(label: string) {
  const target = button(label);
  expect(target).toBeDefined();
  await act(async () => target!.click());
}
beforeEach(async () => {
  Object.assign(globalThis, { IS_REACT_ACT_ENVIRONMENT: true });
  vi.clearAllMocks();
  backend.getUnsubscribeInfo.mockResolvedValue(info({}));
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
});

it("hides the button when the message has no unsubscribe headers", async () => {
  await render();
  expect(button("退订")).toBeUndefined();
});

it("hides the button when the archive cannot be read", async () => {
  backend.getUnsubscribeInfo.mockRejectedValue(new Error("archive missing"));
  await render();
  expect(button("退订")).toBeUndefined();
});

it("one-click asks for confirmation with the target host before any request", async () => {
  backend.getUnsubscribeInfo.mockResolvedValue(
    info({
      httpsUrl: "https://list.example.com/unsub?t=token",
      oneClick: true,
    }),
  );
  backend.unsubscribeMail.mockResolvedValue({
    status: "unsubscribed",
  } satisfies UnsubscribeOutcome);
  await render();
  await click("退订");
  const dialog = document.querySelector('[role="alertdialog"]');
  expect(dialog?.textContent).toContain("list.example.com");
  expect(dialog?.textContent).not.toContain("t=token");
  expect(backend.unsubscribeMail).not.toHaveBeenCalled();
  await click("确认退订");
  expect(backend.unsubscribeMail).toHaveBeenCalledWith("mail-1");
  expect(document.querySelector('[role="alertdialog"]')).toBeNull();
});

it("one-click keeps the dialog open and shows the error inline on failure", async () => {
  backend.getUnsubscribeInfo.mockResolvedValue(
    info({ httpsUrl: "https://list.example.com/unsub", oneClick: true }),
  );
  backend.unsubscribeMail.mockRejectedValue(new Error("HTTP 500"));
  await render();
  await click("退订");
  await click("确认退订");
  const dialog = document.querySelector('[role="alertdialog"]');
  expect(dialog).not.toBeNull();
  expect(dialog?.textContent).toContain("HTTP 500");
});

it("one-click disables the confirm action while the request is in flight", async () => {
  backend.getUnsubscribeInfo.mockResolvedValue(
    info({ httpsUrl: "https://list.example.com/unsub", oneClick: true }),
  );
  let settle: (value: UnsubscribeOutcome) => void = () => {};
  backend.unsubscribeMail.mockReturnValue(
    new Promise<UnsubscribeOutcome>((resolve) => {
      settle = resolve;
    }),
  );
  await render();
  await click("退订");
  await click("确认退订");
  const confirm = button("确认退订") as HTMLButtonElement;
  expect(confirm.disabled).toBe(true);
  expect(confirm.getAttribute("aria-busy")).toBe("true");
  await act(async () => settle({ status: "unsubscribed" }));
  expect(document.querySelector('[role="alertdialog"]')).toBeNull();
});

it("manual https shows the link dialog and never issues a request", async () => {
  backend.getUnsubscribeInfo.mockResolvedValue(
    info({ httpsUrl: "https://list.example.com/manual" }),
  );
  await render();
  await click("退订");
  expect(backend.unsubscribeMail).not.toHaveBeenCalled();
  const dialog = document.querySelector('[role="dialog"]');
  expect(dialog?.textContent).toContain("https://list.example.com/manual");
  await click("在浏览器中打开");
  expect(onOpenLink).toHaveBeenCalledWith("https://list.example.com/manual");
  expect(backend.unsubscribeMail).not.toHaveBeenCalled();
});

it("mailto-only opens a prefilled compose without any request", async () => {
  backend.getUnsubscribeInfo.mockResolvedValue(
    info({ mailto: "leave@list.example.com" }),
  );
  await render();
  await click("退订");
  expect(onComposeUnsubscribe).toHaveBeenCalledWith("leave@list.example.com");
  expect(backend.unsubscribeMail).not.toHaveBeenCalled();
  expect(document.querySelector('[role="alertdialog"]')).toBeNull();
});

it("one-click without https falls back to the manual link dialog", async () => {
  backend.getUnsubscribeInfo.mockResolvedValue(
    info({ mailto: "leave@list.example.com", oneClick: true }),
  );
  await render();
  await click("退订");
  expect(onComposeUnsubscribe).toHaveBeenCalledWith("leave@list.example.com");
  expect(backend.unsubscribeMail).not.toHaveBeenCalled();
});
