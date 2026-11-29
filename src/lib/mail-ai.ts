import { call, isDemo, native } from "./api";
import { interfaceLanguage, t, type TranslationKey } from "./i18n";
import type { TranslationConfig } from "./mail-translation";

export type MailSummary = {
  conclusion: string;
  points: string[];
  reminders: { title: string; date: string; time: string; evidence: string }[];
};

export type MailRepair = {
  message: string;
  edits: { index: number; text: string }[];
  reasoning?: string;
};

export const mailAiSettingsEvent = "anser-open-ai-settings";

export async function openMailAiSettings() {
  if (native && !isDemo()) await call("open_mail_ai_settings");
  else window.dispatchEvent(new Event(mailAiSettingsEvent));
}

export async function mailAiConfig() {
  const config = await call<TranslationConfig | null>(
    "get_translation_settings",
  );
  if (!config && !isDemo()) return null;
  return {
    revision: config?.revision ?? "demo",
    model: config?.model ?? "",
    targetLanguage: config?.targetLanguage ?? interfaceLanguage(),
  };
}

export function cancelMailAi(requestId: string) {
  if (requestId) void call("cancel_translation", { requestId }).catch(() => {});
}

const httpErrors: Partial<Record<string, TranslationKey>> = {
  "401": "ai.error.apiKeyRejected",
  "402": "ai.error.insufficientQuota",
  "403": "ai.error.accessDenied",
  "404": "ai.error.endpointNotFound",
  "429": "ai.error.rateLimited",
};

export function mailAiError(error: unknown) {
  const detail = String(error);
  const status = /HTTP\s*(\d{3})/.exec(detail)?.[1];
  if (status) {
    const hint =
      httpErrors[status] ??
      (Number(status) >= 500
        ? "ai.error.serviceUnavailable"
        : "ai.error.requestRejected");
    return t(hint);
  }
  const known: [RegExp, TranslationKey][] = [
    [/^AI 功能已关闭/, "demo.aiFeaturesTurnedOff"],
    [/^模型配置已变化/, "ai.error.configurationChanged"],
    [/^AI 请求已取消/, "ai.error.cancelled"],
    [/^AI 请求超时/, "ai.error.requestTimeout"],
    [/^连接模型服务超时/, "ai.error.connectionTimeout"],
    [/^(等待模型响应|读取完整模型响应)超时/, "ai.error.responseTimeout"],
    [/^(无法建立模型连接|模型连接初始化失败)/, "ai.error.unreachable"],
    [/^模型响应读取中断/, "ai.error.responseInterrupted"],
    [/^模型请求传输失败/, "ai.error.transportFailed"],
    [/^模型返回的内容不符合格式/, "ai.error.invalidFormat"],
    [/^模型输出提前结束/, "ai.error.outputIncomplete"],
    [/^模型响应过大/, "ai.error.responseTooLarge"],
    [
      /^(无法访问翻译密钥钥匙串|无法读取本地凭据库密钥|凭据库保存失败)/,
      "ai.error.credentialsUnavailable",
    ],
    [
      /^模型返回的内容|^模型没有返回|^模型返回了|^模型未返回/,
      "ai.error.invalidRevision",
    ],
    [/^模型已(停止|取消)|^AI 请求已取消/, "ai.error.cancelled"],
    [/^Invalid repair$/, "ai.error.repairInvalidRevision"],
  ];
  const match = known.find(([pattern]) => pattern.test(detail));
  return match ? t(match[1]) : t("ai.error.requestFailed");
}
