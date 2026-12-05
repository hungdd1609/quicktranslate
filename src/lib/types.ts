export type SourceLanguage = "Auto" | "Vi" | "En" | "Pt" | "Tet";
export type TargetLanguage = "En" | "Vi" | "Pt" | "Tet";
export type Tone = "Neutral" | "Formal" | "Casual";
export type ProviderKind = "Gemini" | "OpenAiCompat";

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
  hotkey: string;
  sourceLang: SourceLanguage;
  targetLang: TargetLanguage;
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

export interface KeyStatus {
  provider: ProviderKind;
  hasKey: boolean;
  source: "keychain" | "env" | "none";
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

export const SOURCE_LANGUAGE_LABELS: Record<SourceLanguage, string> = {
  Auto: "Auto Detect",
  Vi: "Tiếng Việt (VI)",
  En: "English (EN)",
  Pt: "Português (PT)",
  Tet: "Tetun (TET)",
};

export const TARGET_LANGUAGE_LABELS: Record<TargetLanguage, string> = {
  En: "English (EN)",
  Vi: "Tiếng Việt (VI)",
  Pt: "Português (PT)",
  Tet: "Tetun (TET)",
};

export const TONE_LABELS: Record<Tone, string> = {
  Neutral: "Neutral",
  Formal: "Formal",
  Casual: "Casual",
};

export const DEFAULT_SETTINGS: AppSettings = {
  schemaVersion: 1,
  hotkey: "CommandOrControl+Alt+T",
  sourceLang: "Vi",
  targetLang: "En",
  tone: "Neutral",
  livePreviewEnabled: true,
  livePreviewDebounceMs: 500,
  maxInputChars: 5000,
  activeProvider: "Gemini",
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
