import { t } from "./i18n";
import type { Account } from "./types";

export const icloudMailDomains = ["icloud.com", "me.com", "mac.com"] as const;

export const providers = [
  {
    id: "gmail",
    name: "account.provider.gmail",
    domain: "gmail.com",
    imap: "imap.gmail.com",
    pop: "pop.gmail.com",
    smtp: "smtp.gmail.com",
    oauth: true,
  },
  {
    id: "icloud",
    name: "account.provider.icloudMail",
    domain: icloudMailDomains[0],
    imap: "imap.mail.me.com",
    pop: null,
    smtp: "smtp.mail.me.com",
    smtpPort: 587,
    oauth: false,
  },
  {
    id: "microsoft365",
    name: "account.provider.microsoft",
    domain: "",
    imap: "outlook.office365.com",
    pop: "outlook.office365.com",
    smtp: "smtp.office365.com",
    oauth: true,
  },
  {
    id: "outlook",
    name: "account.provider.outlook",
    domain: "outlook.com",
    imap: "outlook.office365.com",
    pop: "outlook.office365.com",
    smtp: "smtp-mail.outlook.com",
    oauth: true,
  },
  {
    id: "qq",
    name: "account.provider.qqMail",
    domain: "qq.com",
    imap: "imap.qq.com",
    pop: "pop.qq.com",
    smtp: "smtp.qq.com",
    oauth: false,
  },
  {
    id: "exmail",
    name: "account.provider.tencentExmail",
    domain: "",
    imap: "imap.exmail.qq.com",
    pop: "pop.exmail.qq.com",
    smtp: "smtp.exmail.qq.com",
    oauth: false,
  },
  {
    id: "netease",
    name: "account.provider.neteaseMail",
    domain: "163.com",
    imap: "imap.163.com",
    pop: "pop.163.com",
    smtp: "smtp.163.com",
    oauth: false,
  },
  {
    id: "neteaseWork",
    name: "account.provider.neteaseEnterpriseMail",
    domain: "",
    imap: "imap.qiye.163.com",
    pop: "pop.qiye.163.com",
    smtp: "smtp.qiye.163.com",
    oauth: false,
  },
  {
    id: "exchange",
    name: "account.provider.exchange",
    domain: "",
    imap: "",
    pop: "",
    smtp: "",
    oauth: false,
    ews: true,
  },
  {
    id: "custom",
    name: "account.provider.customEmail",
    domain: "",
    imap: "",
    pop: "",
    smtp: "",
    oauth: false,
  },
] as const;
export type Provider = (typeof providers)[number];
export function makeAccount(provider = "custom"): Account {
  const p = providers.find((p) => p.id === provider)!;
  const isEws = "ews" in p && p.ews;
  const smtpPort = isEws
    ? 443
    : "smtpPort" in p
      ? p.smtpPort
      : p.oauth
        ? 587
        : 465;
  return {
    id: crypto.randomUUID(),
    name: t(p.name),
    email: "",
    provider,
    protocol: isEws ? "ews" : "imap",
    // EWS accounts keep empty placeholder hosts until the dialog derives
    // them from the entered URL; network entry points branch on protocol.
    incomingHost: isEws ? "" : p.imap,
    incomingPort: isEws ? 443 : 993,
    incomingTls: "tls",
    smtpHost: isEws ? "" : p.smtp,
    smtpPort,
    smtpTls: isEws ? "tls" : tlsForServerPort("smtp", smtpPort, "tls"),
    username: "",
    smtpUsername: "",
    auth: isEws ? "password" : p.oauth ? "oauth" : "password",
    oauthClientId: "",
    ewsUrl: "",
    enabled: true,
    saveLocally: true,
    lastSync: null,
    error: null,
  };
}
export function tlsForServerPort(
  kind: "incoming" | "smtp",
  port: number,
  current: "tls" | "starttls",
): "tls" | "starttls" {
  if (kind === "incoming") {
    if (port === 993 || port === 995) return "tls";
    if (port === 143 || port === 110) return "starttls";
  } else {
    if (port === 465) return "tls";
    if (port === 587) return "starttls";
  }
  return current;
}

export function portForServerEncryption(
  kind: "incoming" | "smtp",
  tls: "tls" | "starttls",
  currentPort: number,
): number {
  if (kind === "smtp") {
    return currentPort === 465 || currentPort === 587
      ? tls === "tls"
        ? 465
        : 587
      : currentPort;
  }
  if (currentPort === 993 || currentPort === 143) {
    return tls === "tls" ? 993 : 143;
  }
  if (currentPort === 995 || currentPort === 110) {
    return tls === "tls" ? 995 : 110;
  }
  return currentPort;
}

export function serverEncryptionMatchesPort(
  kind: "incoming" | "smtp",
  port: number,
  tls: "tls" | "starttls",
): boolean {
  return tlsForServerPort(kind, port, tls) === tls;
}

export function senderName(sender: string) {
  return (
    sender
      .replace(/<.*>/, "")
      .replaceAll('"', "")
      .replace(/[;,]\s*$/, "")
      .trim() || sender
  );
}
export function senderAddress(sender: string) {
  return sender.match(/<([^>]+)>/)?.[1] || sender;
}
export function formatSize(n: number) {
  if (n < 1024) return `${n} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(0)} KB`;
  return `${(n / 1024 / 1024).toFixed(1)} MB`;
}
