// @vitest-environment jsdom
import { act } from "react";
import { createRoot, type Root } from "react-dom/client";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { AccountDialog } from "./account-dialog";
import * as api from "@/lib/api";
import {
  makeAccount,
  portForServerEncryption,
  serverEncryptionMatchesPort,
  tlsForServerPort,
} from "@/lib/providers";
import type { Account } from "@/lib/types";

let root: Root, host: HTMLDivElement, account: Account;
const query = {
  view: "all",
  accountId: "",
  folder: "",
  search: "",
  limit: 10,
  unreadOnly: false,
};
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
  localStorage.clear();
  api.enterDemo();
  account = (await api.snapshot(query)).accounts[0];
  host = document.createElement("div");
  document.body.append(host);
  root = createRoot(host);
});
afterEach(async () => {
  await act(async () => root.unmount());
  host.remove();
  api.leaveDemo();
  vi.restoreAllMocks();
  vi.unstubAllGlobals();
});

describe("provider order", () => {
  it("keeps the requested two-column card order", async () => {
    await act(async () =>
      root.render(
        <AccountDialog open onOpenChange={() => {}} onDone={() => {}} />,
      ),
    );
    expect(
      [...document.querySelectorAll(".providers .provider strong")].map(
        (label) => label.textContent,
      ),
    ).toEqual([
      "Gmail",
      "iCloud 邮件",
      "Microsoft 365",
      "Outlook",
      "QQ 邮箱",
      "腾讯企业邮箱",
      "网易邮箱",
      "网易企业邮箱",
      "Exchange（EWS）",
      "自定义邮箱",
    ]);
  });
});

describe("per-account local retention", () => {
  it("defaults new accounts to full local retention", () => {
    expect(makeAccount("qq").saveLocally).toBe(true);
  });
  it("persists online reading on edit and restores the switch when reopened", async () => {
    const done = vi.fn();
    const render = async (editing: Account) => {
      await act(async () =>
        root.render(
          <AccountDialog
            open
            editing={editing}
            onOpenChange={() => {}}
            onDone={done}
          />,
        ),
      );
    };
    await render(account);
    const toggle = () =>
      document.querySelector("#save-locally") as HTMLButtonElement;
    expect(toggle().getAttribute("aria-checked")).toBe("true");
    expect(document.body.textContent).toContain("保存设置");
    await act(async () => toggle().click());
    expect(document.body.textContent).toContain("已有存档保留");
    await act(async () =>
      document
        .querySelector("form")!
        .dispatchEvent(
          new Event("submit", { bubbles: true, cancelable: true }),
        ),
    );
    expect(done).toHaveBeenCalledOnce();
    const updated = (await api.snapshot(query)).accounts.find(
      (a) => a.id === account.id,
    )!;
    expect(updated.saveLocally).toBe(false);
    expect(updated.email).toBe(account.email);
    await render(updated);
    expect(toggle().getAttribute("aria-checked")).toBe("false");
  });
});

describe("server encryption and standard ports", () => {
  it("links IMAP and SMTP ports to their encryption mode", () => {
    expect(tlsForServerPort("incoming", 993, "starttls")).toBe("tls");
    expect(tlsForServerPort("incoming", 143, "tls")).toBe("starttls");
    expect(tlsForServerPort("incoming", 995, "starttls")).toBe("tls");
    expect(tlsForServerPort("incoming", 110, "tls")).toBe("starttls");
    expect(tlsForServerPort("smtp", 465, "starttls")).toBe("tls");
    expect(tlsForServerPort("smtp", 587, "tls")).toBe("starttls");
    expect(portForServerEncryption("incoming", "starttls", 993)).toBe(143);
    expect(portForServerEncryption("incoming", "starttls", 995)).toBe(110);
    expect(portForServerEncryption("smtp", "tls", 587)).toBe(465);
    expect(serverEncryptionMatchesPort("incoming", 993, "tls")).toBe(true);
    expect(serverEncryptionMatchesPort("incoming", 993, "starttls")).toBe(
      false,
    );
  });

  it("preserves encryption on custom ports", () => {
    expect(tlsForServerPort("incoming", 1143, "tls")).toBe("tls");
    expect(portForServerEncryption("smtp", "starttls", 2525)).toBe(2525);
    expect(serverEncryptionMatchesPort("smtp", 2525, "starttls")).toBe(true);
  });

  it("rejects an invalid standard-port combination before connecting", async () => {
    const invalid = {
      ...makeAccount("neteaseWork"),
      email: "fixture@example.com",
      username: "fixture@example.com",
      incomingPort: 993,
      incomingTls: "starttls" as const,
    };
    const done = vi.fn();
    await act(async () =>
      root.render(
        <AccountDialog
          open
          editing={invalid}
          onOpenChange={() => {}}
          onDone={done}
        />,
      ),
    );
    await act(async () =>
      document
        .querySelector("form")!
        .dispatchEvent(
          new Event("submit", { bubbles: true, cancelable: true }),
        ),
    );
    expect(done).not.toHaveBeenCalled();
    expect(document.body.textContent).toContain("加密方式与服务器端口不匹配");
    expect(document.body.textContent).toContain("993");
  });
});

describe("Exchange EWS setup", () => {
  function input(id: string, text: string) {
    const element = document.getElementById(id) as HTMLInputElement;
    Object.getOwnPropertyDescriptor(
      HTMLInputElement.prototype,
      "value",
    )!.set!.call(element, text);
    element.dispatchEvent(new Event("input", { bubbles: true }));
  }
  async function openExchange(done = vi.fn()) {
    await act(async () =>
      root.render(<AccountDialog open onOpenChange={() => {}} onDone={done} />),
    );
    const provider = [...document.querySelectorAll(".providers button")].find(
      (button) => button.textContent === "Exchange（EWS）",
    ) as HTMLButtonElement;
    expect(provider).toBeTruthy();
    await act(async () => provider.click());
    return done;
  }
  async function submit() {
    await act(async () =>
      document
        .querySelector("form")!
        .dispatchEvent(
          new Event("submit", { bubbles: true, cancelable: true }),
        ),
    );
  }

  it("creates an EWS preset with password auth and empty placeholder hosts", () => {
    expect(makeAccount("exchange")).toMatchObject({
      provider: "exchange",
      protocol: "ews",
      auth: "password",
      ewsUrl: "",
      incomingHost: "",
      smtpHost: "",
      incomingPort: 443,
      smtpPort: 443,
      incomingTls: "tls",
      smtpTls: "tls",
    });
  });

  it("shows the EWS URL field and hides server/port/TLS sections", async () => {
    await openExchange();
    expect(document.querySelector('label[for="ews-url"]')?.textContent).toBe(
      "EWS URL",
    );
    expect(
      (document.getElementById("ews-url") as HTMLInputElement)?.placeholder,
    ).toBe("https://mail.example.com/EWS/Exchange.asmx");
    expect(document.body.textContent).not.toContain("SMTP 服务器");
    expect(document.body.textContent).not.toContain("收件服务器");
    expect(document.body.textContent).not.toContain("STARTTLS");
    expect(document.querySelector(".advanced-toggle")).toBeNull();
  });

  it("rejects an invalid EWS URL before connecting", async () => {
    const connect = vi.spyOn(api, "call");
    const done = await openExchange();
    await act(async () => {
      input("email", "fixture@example.com");
      input("password", "fake-password");
      input("ews-url", "ftp://x");
    });
    await submit();
    expect(done).not.toHaveBeenCalled();
    expect(connect).not.toHaveBeenCalledWith(
      "connect_account",
      expect.anything(),
    );
    expect(document.body.textContent).toContain(
      "EWS URL 无效：需 https 完整地址",
    );
  });

  it("connects with the trimmed EWS URL and derived placeholder hosts", async () => {
    const connect = vi.spyOn(api, "call").mockResolvedValue(undefined);
    const done = await openExchange();
    await act(async () => {
      input("email", "fixture@example.com");
      input("password", "fake-password");
      input("ews-url", " https://mail.example.com/EWS/Exchange.asmx ");
    });
    await submit();
    expect(connect).toHaveBeenCalledWith(
      "connect_account",
      expect.objectContaining({
        account: expect.objectContaining({
          provider: "exchange",
          protocol: "ews",
          auth: "password",
          email: "fixture@example.com",
          username: "fixture",
          ewsUrl: "https://mail.example.com/EWS/Exchange.asmx",
          incomingHost: "mail.example.com",
          smtpHost: "mail.example.com",
          incomingPort: 443,
          smtpPort: 443,
          incomingTls: "tls",
          smtpTls: "tls",
        }),
      }),
    );
    expect(done).toHaveBeenCalledOnce();
  });

  it("autofills the username with the local part and shows the domain hint", async () => {
    await openExchange();
    await act(async () => input("email", "testuser@example.com"));
    expect(
      (document.getElementById("account-username") as HTMLInputElement).value,
    ).toBe("testuser");
    expect(document.body.textContent).toContain("通常为邮箱 @ 前的部分");
    expect(document.body.textContent).toContain("DOMAIN\\用户名");
  });

  it("keeps the full email as username for non-EWS providers", async () => {
    await act(async () =>
      root.render(
        <AccountDialog open onOpenChange={() => {}} onDone={() => {}} />,
      ),
    );
    const provider = [...document.querySelectorAll(".providers button")].find(
      (button) => button.textContent === "自定义邮箱",
    ) as HTMLButtonElement;
    await act(async () => provider.click());
    await act(async () => input("email", "someone@example.com"));
    expect(
      (document.getElementById("account-username") as HTMLInputElement).value,
    ).toBe("someone@example.com");
  });

  function autodetectButton() {
    return [...document.querySelectorAll("button")].find((button) =>
      button.textContent?.includes("自动获取"),
    ) as HTMLButtonElement;
  }

  it("fills the EWS URL via autodetect and clears the URL error", async () => {
    const detect = vi
      .spyOn(api, "ewsAutodiscover")
      .mockResolvedValue("https://mail.example.com/EWS/Exchange.asmx");
    await openExchange();
    await act(async () => {
      input("email", "fixture@example.com");
      input("password", "fake-password");
      input("ews-url", "ftp://x");
    });
    await submit();
    expect(document.body.textContent).toContain(
      "EWS URL 无效：需 https 完整地址",
    );
    await act(async () => autodetectButton().click());
    expect(detect).toHaveBeenCalledWith(
      "fixture@example.com",
      "fixture",
      "fake-password",
    );
    expect((document.getElementById("ews-url") as HTMLInputElement).value).toBe(
      "https://mail.example.com/EWS/Exchange.asmx",
    );
    expect(document.body.textContent).not.toContain(
      "EWS URL 无效：需 https 完整地址",
    );
  });

  it("shows autodetect failures and keeps the entered URL", async () => {
    vi.spyOn(api, "ewsAutodiscover").mockRejectedValue(
      new Error("EWS 自动发现失败：示例错误"),
    );
    await openExchange();
    await act(async () => {
      input("email", "fixture@example.com");
      input("password", "fake-password");
      input("ews-url", "https://old.example.com/EWS/Exchange.asmx");
    });
    await act(async () => autodetectButton().click());
    expect(document.body.textContent).toContain("EWS 自动发现失败：示例错误");
    expect((document.getElementById("ews-url") as HTMLInputElement).value).toBe(
      "https://old.example.com/EWS/Exchange.asmx",
    );
  });

  it("disables autodetect until email, username and password are present", async () => {
    await openExchange();
    expect(autodetectButton().disabled).toBe(true);
    await act(async () => input("email", "fixture@example.com"));
    expect(autodetectButton().disabled).toBe(true);
    await act(async () => input("password", "fake-password"));
    expect(autodetectButton().disabled).toBe(false);
    await act(async () => input("account-username", ""));
    expect(autodetectButton().disabled).toBe(true);
  });
});

describe("iCloud Mail setup", () => {
  const localPart = "anser-icloud-fixture";
  const primary = `${localPart}@icloud.com`;
  const legacy = `${localPart}@me.com`;
  it.each([
    [localPart, primary, localPart, localPart],
    [legacy, legacy, localPart, primary],
  ])(
    "connects %s with the iCloud servers and separate usernames",
    async (value, email, defaultUsername, username) => {
      const connect = vi.spyOn(api, "call").mockResolvedValue(undefined);
      const done = vi.fn();
      await act(async () =>
        root.render(
          <AccountDialog open onOpenChange={() => {}} onDone={done} />,
        ),
      );
      const provider = [...document.querySelectorAll(".providers button")].find(
        (button) => button.textContent === "iCloud 邮件",
      ) as HTMLButtonElement;
      expect(provider.querySelector("img")?.getAttribute("src")).toContain(
        "data:image/svg+xml",
      );
      await act(async () => provider.click());
      expect(document.querySelector('label[for="password"]')?.textContent).toBe(
        "App 专用密码",
      );
      expect(
        document.querySelector('a[href="https://support.apple.com/102654"]'),
      ).not.toBeNull();

      function input(id: string, text: string) {
        const element = document.getElementById(id) as HTMLInputElement;
        Object.getOwnPropertyDescriptor(
          HTMLInputElement.prototype,
          "value",
        )!.set!.call(element, text);
        element.dispatchEvent(new Event("input", { bubbles: true }));
      }
      await act(async () => {
        input("email", value);
        input("password", "fake-app-password");
      });
      const advanced = document.querySelector(
        ".advanced-toggle",
      ) as HTMLButtonElement;
      await act(async () => advanced.click());
      const protocol =
        document.querySelector<HTMLButtonElement>("#account-protocol")!;
      expect(protocol.disabled).toBe(true);
      expect(protocol.textContent).toContain("IMAP");
      expect(
        document.querySelector<HTMLInputElement>("#account-username")?.value,
      ).toBe(defaultUsername);
      if (username !== defaultUsername) {
        await act(async () => input("account-username", username));
      }
      await act(async () =>
        document
          .querySelector<HTMLButtonElement>('button[type="submit"]')!
          .click(),
      );
      expect(connect).toHaveBeenCalledWith(
        "connect_account",
        expect.objectContaining({
          password: "fake-app-password",
          smtpPassword: "",
          account: expect.objectContaining({
            provider: "icloud",
            auth: "password",
            protocol: "imap",
            email,
            username,
            smtpUsername: email,
            incomingHost: "imap.mail.me.com",
            incomingPort: 993,
            incomingTls: "tls",
            smtpHost: "smtp.mail.me.com",
            smtpPort: 587,
            smtpTls: "starttls",
          }),
        }),
      );
      expect(done).toHaveBeenCalledOnce();
    },
  );
});
