import { useSyncExternalStore } from "react";
import { enUS, zhCN } from "date-fns/locale";
import chinese from "../locales/zh-CN.json";
import english from "../locales/en.json";
import config from "../locales/config.json";

export type InterfaceLanguage = "zh-CN" | "en";
export type TranslationKey = keyof typeof english;
const catalogs: Record<InterfaceLanguage, Record<TranslationKey, string>> = {
  "zh-CN": chinese,
  en: english,
};
const cacheKey = "anser-interface-language";
const preview = import.meta.env.MODE === "preview";
export const languageOptions = config.languages;
let language = config.defaultLanguage as InterfaceLanguage;
try {
  const stored = preview ? null : localStorage.getItem(cacheKey);
  if (stored === "en" || stored === "zh-CN") language = stored;
} catch {
  // Persisted native preferences remain authoritative if browser storage fails.
}
const listeners = new Set<() => void>();
let revision = 0;
export const interfaceLanguageRevision = () => revision;
export const interfaceLanguage = () => language;
export const dateLocale = () =>
  config.languages.find((item) => item.code === language)!.dateLocale;
export const calendarLocale = () => (language === "en" ? enUS : zhCN);
export function formatMailTime(value: string) {
  const date = new Date(value);
  if (Number.isNaN(date.getTime())) return t("common.date.unknownDate");
  if (dateLocale() === "en-US") return date.toLocaleString(dateLocale());
  const pad = (number: number) => String(number).padStart(2, "0");
  return `${date.getFullYear()}/${pad(date.getMonth() + 1)}/${pad(date.getDate())} ${pad(date.getHours())}:${pad(date.getMinutes())}:${pad(date.getSeconds())}`;
}

const mailListTimeFormats = {
  today: { hour: "2-digit", minute: "2-digit", hourCycle: "h23" },
  thisYear: { month: "short", day: "numeric" },
  otherYear: { year: "numeric", month: "short", day: "numeric" },
} satisfies Record<string, Intl.DateTimeFormatOptions>;

// Reuse formatters within a render so each render can pick up the current
// locale, system time zone and local calendar day.
export function createMailListTimeFormatter(now = new Date()) {
  const locale = dateLocale();
  const unknownDate = t("common.date.unknownDate");
  const year = now.getFullYear();
  const month = now.getMonth();
  const day = now.getDate();
  const formatters: Partial<
    Record<keyof typeof mailListTimeFormats, Intl.DateTimeFormat>
  > = {};
  return (value: string) => {
    const date = new Date(value);
    if (Number.isNaN(date.getTime())) return unknownDate;
    const format =
      date.getFullYear() !== year
        ? "otherYear"
        : date.getMonth() === month && date.getDate() === day
          ? "today"
          : "thisYear";
    const formatter = (formatters[format] ??= new Intl.DateTimeFormat(
      locale,
      mailListTimeFormats[format],
    ));
    return formatter.format(date);
  };
}

export function formatMailListTime(value: string, now?: Date) {
  return createMailListTimeFormatter(now)(value);
}

export function setInterfaceLanguage(next: InterfaceLanguage) {
  if (next !== "en" && next !== "zh-CN") throw new Error("Invalid language");
  language = next;
  revision++;
  if (typeof document !== "undefined") {
    document.documentElement.lang = dateLocale();
    document.title = next === "en" ? "Anser" : "雁信";
  }
  try {
    if (!preview) localStorage.setItem(cacheKey, next);
  } catch {
    // The backend stores the preference before this in-memory publication.
  }
  listeners.forEach((listener) => listener());
}

export function useLanguage() {
  return useSyncExternalStore(
    (listener) => {
      listeners.add(listener);
      return () => {
        listeners.delete(listener);
      };
    },
    interfaceLanguage,
    () => config.defaultLanguage as InterfaceLanguage,
  );
}

export function t(key: TranslationKey, values: Record<string, unknown> = {}) {
  const current = catalogs[language];
  const fallback = catalogs[config.fallbackLanguage as InterfaceLanguage];
  const template = Object.hasOwn(current, key)
    ? current[key]
    : Object.hasOwn(fallback, key)
      ? fallback[key]
      : key;
  // Replace only the template's tokens; interpolated user text is never parsed.
  return template.replace(/\{(\w+)\}/g, (token, name: string) =>
    Object.hasOwn(values, name) ? String(values[name]) : token,
  );
}
