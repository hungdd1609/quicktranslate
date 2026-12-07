import { afterEach, describe, expect, it, vi } from "vitest";
import type { UiLocale } from "../lib/types";
import {
  formatUiString,
  getUiStrings,
  resolveUiLocale,
  UI_LANGUAGE_OPTIONS,
  UI_LOCALES,
} from "./index";

const ALL_LOCALES: UiLocale[] = [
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
];

function collectLeafStrings(obj: unknown, prefix = ""): Array<[string, unknown]> {
  if (typeof obj !== "object" || obj === null) {
    return [[prefix, obj]];
  }
  const entries: Array<[string, unknown]> = [];
  for (const [key, value] of Object.entries(obj)) {
    const path = prefix ? `${prefix}.${key}` : key;
    if (typeof value === "object" && value !== null) {
      entries.push(...collectLeafStrings(value, path));
    } else {
      entries.push([path, value]);
    }
  }
  return entries;
}

describe("i18n", () => {
  afterEach(() => {
    vi.restoreAllMocks();
  });

  it("includes auto + all 10 UI locales in UI_LANGUAGE_OPTIONS", () => {
    expect(UI_LANGUAGE_OPTIONS.map((opt) => opt.code)).toEqual([
      "auto",
      ...ALL_LOCALES,
    ]);
  });

  it("resolves explicit locales, regional variants, auto OS detection, and unknown fallbacks", () => {
    expect(resolveUiLocale("en")).toBe("en");
    expect(resolveUiLocale("vi")).toBe("vi");
    expect(resolveUiLocale("zh-TW")).toBe("zh-CN");
    expect(resolveUiLocale("pt-BR")).toBe("pt");
    expect(resolveUiLocale("unknown-xx")).toBe("en");

    const langSpy = vi.spyOn(window.navigator, "language", "get");
    langSpy.mockReturnValue("ja-JP");
    expect(resolveUiLocale("auto")).toBe("ja");

    langSpy.mockReturnValue("vi-VN");
    expect(resolveUiLocale(undefined)).toBe("vi");

    langSpy.mockReturnValue("zz-ZZ");
    expect(resolveUiLocale("auto")).toBe("en");
  });

  it("provides complete non-empty strings across all 10 locales matching English keys", () => {
    const enLeaves = collectLeafStrings(UI_LOCALES.en);
    const enKeys = enLeaves.map(([k]) => k);
    expect(enKeys.length).toBeGreaterThan(50);

    for (const locale of ALL_LOCALES) {
      const strings = getUiStrings(locale);
      const leaves = collectLeafStrings(strings);
      expect(leaves.map(([k]) => k)).toEqual(enKeys);
      for (const [path, value] of leaves) {
        expect(typeof value, `${locale}.${path}`).toBe("string");
        expect((value as string).trim().length, `${locale}.${path}`).toBeGreaterThan(0);
      }
    }
  });

  it("formats template placeholders cleanly", () => {
    expect(
      formatUiString("Input ({current}/{max} chars)", { current: 12, max: 4000 }),
    ).toBe("Input (12/4000 chars)");
  });
});
