import { DEFAULT_RECENT_LANGUAGES } from "./languages";

/**
 * Source language code: "auto" or any Google Translate / BCP-47 code
 * ("vi", "en", "pt", "tet", "zh-CN", "ja", "ko", "fr", ...).
 */
export type SourceLanguage = string;

/**
 * Target language code: any Google Translate / BCP-47 code except "auto".
 */
export type TargetLanguage = string;

export type Tone = "Neutral" | "Formal" | "Casual";
export type ProviderKind = "GoogleFree" | "Gemini" | "OpenAiCompat" | "Offline";
export type UiLocale =
  | "en"
  | "vi"
  | "zh-CN"
  | "ja"
  | "ko"
  | "es"
  | "fr"
  | "pt"
  | "ru"
  | "id";
export type UiLanguage = UiLocale | "auto";

export interface GeminiConfig {
  model: string;
}

export interface OpenAiCompatConfig {
  baseUrl: string;
  model: string;
}

export interface WindowPosition {
  x: number;
  y: number;
}

export interface AppSettings {
  schemaVersion: number;
  uiLanguage: UiLanguage;
  hotkey: string;
  toggleModeHotkey: string;
  toggleSelectionHotkey: string;
  autoInterceptEnabled: boolean;
  selectionTranslateEnabled: boolean;
  selectionTargetLang: TargetLanguage;
  offlineFallbackEnabled: boolean;
  sourceLang: SourceLanguage;
  targetLang: TargetLanguage;
  recentLanguages: string[];
  tone: Tone;
  livePreviewEnabled: boolean;
  livePreviewDebounceMs: number;
  maxInputChars: number;
  activeProvider: ProviderKind;
  gemini: GeminiConfig;
  openaiCompat: OpenAiCompatConfig;
  floatingBarPosition: WindowPosition | null;
  historyEnabled: boolean;
  autoStartEnabled: boolean;
}

export interface SessionOpenedPayload {
  settings: AppSettings;
  initialText: string;
}

export interface DictionaryPosEntry {
  partOfSpeech: string;
  meanings: string[];
  usageNote: string | null;
}

export interface DictionaryExample {
  source: string;
  translation: string;
}

export interface SelectionLookupRequest {
  text: string;
  targetLang: TargetLanguage;
}

export interface SelectionLookupResult {
  mode: "dictionary" | "sentence";
  sourceText: string;
  detectedSourceLang: string;
  targetLang: TargetLanguage;
  primaryTranslation: string;
  phonetic: string | null;
  audioUrl: string | null;
  entries: DictionaryPosEntry[];
  examples: DictionaryExample[];
  provider: ProviderKind;
  latencyMs: number;
  usedOfflineFallback?: boolean;
}

export interface SelectionEventPayload {
  text: string;
  targetLang: TargetLanguage;
  requestId?: number;
}

export interface KeyStatus {
  provider: ProviderKind;
  hasKey: boolean;
  source: "keychain" | "env" | "builtin" | "none";
}

export interface TranslatePreviewRequest {
  text: string;
  sourceLang: SourceLanguage;
  targetLang: TargetLanguage;
  tone: Tone;
}

export interface TranslateResult {
  translatedText: string;
  provider: ProviderKind;
  model: string;
  latencyMs: number;
  usedOfflineFallback?: boolean;
}

export interface CommitRequest {
  sourceText: string;
  translatedText: string;
  sourceLang: SourceLanguage;
  targetLang: TargetLanguage;
  tone: Tone;
}

export interface CommitOutcome {
  pasted: boolean;
  copiedFallback: boolean;
  warningMessage: string | null;
}

export interface HistoryItem {
  id: string;
  timestampMs: number;
  sourceLang: SourceLanguage;
  targetLang: TargetLanguage;
  tone: Tone;
  sourceText: string;
  translatedText: string;
}

export interface OsPermissionStatus {
  platform: "macos" | "windows" | "other";
  accessibilityGranted: boolean;
  canOpenAccessibilitySettings: boolean;
}

export interface IpcErrorPayload {
  code: string;
  message: string;
}

export const PROVIDER_LABELS: Record<ProviderKind, string> = {
  GoogleFree: "Google Translate (Free — No API Key)",
  Gemini: "Google Gemini AI (Tone-Aware)",
  OpenAiCompat: "OpenAI-Compatible / Local LLM",
  Offline: "Offline Neural Model (100% Local)",
};

export const TONE_LABELS: Record<Tone, string> = {
  Neutral: "Neutral",
  Formal: "Formal",
  Casual: "Casual",
};

export const DEFAULT_SETTINGS: AppSettings = {
  schemaVersion: 6,
  uiLanguage: "en",
  hotkey: "CommandOrControl+Alt+T",
  toggleModeHotkey: "CommandOrControl+;",
  toggleSelectionHotkey: "CommandOrControl+Shift+E",
  autoInterceptEnabled: true,
  selectionTranslateEnabled: true,
  selectionTargetLang: "vi",
  offlineFallbackEnabled: true,
  sourceLang: "vi",
  targetLang: "en",
  recentLanguages: [...DEFAULT_RECENT_LANGUAGES],
  tone: "Neutral",
  livePreviewEnabled: true,
  livePreviewDebounceMs: 350,
  maxInputChars: 5000,
  activeProvider: "GoogleFree",
  gemini: {
    model: "gemini-2.5-flash",
  },
  openaiCompat: {
    baseUrl: "https://api.openai.com/v1",
    model: "gpt-4o-mini",
  },
  floatingBarPosition: null,
  historyEnabled: false,
  autoStartEnabled: false,
};
