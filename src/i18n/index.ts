import type { UiLanguage, UiLocale } from "../lib/types";
import { UI_LOCALES, type UiStrings } from "./locales";

export type { UiStrings };
export { UI_LOCALES };

export interface UiLanguageOption {
  code: UiLanguage;
  label: string;
}

export const UI_LANGUAGE_OPTIONS: UiLanguageOption[] = [
  { code: "auto", label: "Auto (System)" },
  { code: "en", label: "English" },
  { code: "vi", label: "Tiếng Việt" },
  { code: "zh-CN", label: "中文 (简体)" },
  { code: "ja", label: "日本語" },
  { code: "ko", label: "한국어" },
  { code: "es", label: "Español" },
  { code: "fr", label: "Français" },
  { code: "pt", label: "Português" },
  { code: "ru", label: "Русский" },
  { code: "id", label: "Bahasa Indonesia" },
];

const SUPPORTED_LOCALES = new Set<UiLocale>([
  "en",
  "vi",
  "zh-CN",
  "ja",
  "ko",
  "es",
  "fr",
  "pt",
  "ru",
  "id",
]);

function mapBrowserLanguage(raw?: string | null): UiLocale {
  if (!raw) {
    return "en";
  }
  const normalized = raw.trim().toLowerCase();
  if (!normalized) {
    return "en";
  }
  if (normalized.startsWith("zh")) {
    return "zh-CN";
  }
  const base = normalized.split(/[-_]/)[0];
  switch (base) {
    case "en":
      return "en";
    case "vi":
      return "vi";
    case "ja":
      return "ja";
    case "ko":
      return "ko";
    case "es":
      return "es";
    case "fr":
      return "fr";
    case "pt":
      return "pt";
    case "ru":
      return "ru";
    case "id":
    case "in":
      return "id";
    default:
      return "en";
  }
}

export function resolveUiLocale(uiLanguage?: UiLanguage | string | null): UiLocale {
  if (!uiLanguage || uiLanguage === "auto") {
    const navLang =
      typeof navigator !== "undefined" ? navigator.language : "en";
    return mapBrowserLanguage(navLang);
  }
  if (SUPPORTED_LOCALES.has(uiLanguage as UiLocale)) {
    return uiLanguage as UiLocale;
  }
  return mapBrowserLanguage(uiLanguage);
}

export function getUiStrings(uiLanguage?: UiLanguage | string | null): UiStrings {
  const locale = resolveUiLocale(uiLanguage);
  return UI_LOCALES[locale] ?? UI_LOCALES.en;
}

export function formatUiString(
  template: string,
  vars: Record<string, string | number>,
): string {
  return template.replace(/\{(\w+)\}/g, (_, key: string) =>
    key in vars ? String(vars[key]) : `{${key}}`,
  );
}
