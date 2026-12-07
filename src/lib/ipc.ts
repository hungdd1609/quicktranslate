import { invoke } from "@tauri-apps/api/core";
import { LogicalSize } from "@tauri-apps/api/dpi";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import {
  OFFLINE_LANGUAGE_PACKS,
  type OfflineDownloadProgress,
  type OfflinePackStatus,
} from "./offlineCatalog";
import {
  DEFAULT_SETTINGS,
  type AppSettings,
  type CommitOutcome,
  type CommitRequest,
  type HistoryItem,
  type IpcErrorPayload,
  type KeyStatus,
  type OsPermissionStatus,
  type ProviderKind,
  type SelectionEventPayload,
  type SelectionLookupRequest,
  type SelectionLookupResult,
  type SessionOpenedPayload,
  type TranslatePreviewRequest,
  type TranslateResult,
  type WindowPosition,
} from "./types";

export type AppWindowLabel =
  | "floating-bar"
  | "settings"
  | "selection-tooltip";
export type SettingsTab =
  | "provider"
  | "shortcuts"
  | "offline"
  | "history"
  | "permissions";

export function isTauriRuntime(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function getWindowLabel(): AppWindowLabel {
  if (typeof window !== "undefined") {
    const params = new URLSearchParams(window.location.search);
    const paramWindow = params.get("window");
    if (paramWindow === "settings") {
      return "settings";
    }
    if (paramWindow === "selection-tooltip") {
      return "selection-tooltip";
    }
    if (paramWindow === "floating-bar") {
      return "floating-bar";
    }
    if (window.location.hash === "#settings") {
      return "settings";
    }
    if (window.location.hash === "#selection-tooltip") {
      return "selection-tooltip";
    }
    if (window.location.hash === "#floating-bar") {
      return "floating-bar";
    }
  }

  if (isTauriRuntime()) {
    try {
      const label = getCurrentWindow().label;
      if (label === "settings") {
        return "settings";
      }
      if (label === "selection-tooltip") {
        return "selection-tooltip";
      }
    } catch {
      // Fallback to floating-bar if window metadata is unavailable
    }
  }

  return "floating-bar";
}

// Browser/dev fallback state when running outside Tauri runtime (e.g., `npm run dev` in Chrome)
let mockSettings: AppSettings = {
  ...DEFAULT_SETTINGS,
  recentLanguages: [...DEFAULT_SETTINGS.recentLanguages],
};
const mockKeys: Record<ProviderKind, boolean> = {
  GoogleFree: true,
  Gemini: false,
  OpenAiCompat: false,
  Offline: true,
};
let mockHistory: HistoryItem[] = [];
const mockOfflineDownloaded = new Set<string>();

export async function getSettings(): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    return {
      ...mockSettings,
      recentLanguages: [
        ...(mockSettings.recentLanguages ?? DEFAULT_SETTINGS.recentLanguages),
      ],
    };
  }
  return invoke<AppSettings>("get_settings");
}

export async function saveSettings(settings: AppSettings): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    mockSettings = {
      ...settings,
      recentLanguages: [
        ...(settings.recentLanguages ?? DEFAULT_SETTINGS.recentLanguages),
      ],
      gemini: { ...settings.gemini },
      openaiCompat: { ...settings.openaiCompat },
    };
    return {
      ...mockSettings,
      recentLanguages: [...mockSettings.recentLanguages],
    };
  }
  return invoke<AppSettings>("save_settings", { settings });
}

export async function setFloatingBarExpanded(expanded: boolean): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  try {
    await invoke<void>("set_floating_bar_expanded", { expanded });
  } catch {
    try {
      await getCurrentWindow().setSize(
        new LogicalSize(620, expanded ? 440 : 230)
      );
    } catch {
      // Gracefully ignore resize errors in restricted window environments
    }
  }
}

export async function setAutoIntercept(enabled: boolean): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    mockSettings = { ...mockSettings, autoInterceptEnabled: enabled };
    return { ...mockSettings };
  }
  return invoke<AppSettings>("set_auto_intercept", { enabled });
}

export async function getKeyStatus(provider: ProviderKind): Promise<KeyStatus> {
  if (!isTauriRuntime()) {
    if (provider === "GoogleFree" || provider === "Offline") {
      return {
        provider,
        hasKey: true,
        source: "builtin",
      };
    }
    return {
      provider,
      hasKey: mockKeys[provider],
      source: mockKeys[provider] ? "keychain" : "none",
    };
  }
  return invoke<KeyStatus>("get_key_status", { provider });
}

export async function setApiKey(
  provider: ProviderKind,
  apiKey: string
): Promise<KeyStatus> {
  if (!isTauriRuntime()) {
    const trimmed = apiKey.trim();
    mockKeys[provider] = trimmed.length > 0;
    return {
      provider,
      hasKey: mockKeys[provider],
      source: mockKeys[provider] ? "keychain" : "none",
    };
  }
  return invoke<KeyStatus>("set_api_key", { provider, apiKey });
}

export async function deleteApiKey(provider: ProviderKind): Promise<KeyStatus> {
  if (!isTauriRuntime()) {
    mockKeys[provider] = false;
    return {
      provider,
      hasKey: false,
      source: "none",
    };
  }
  return invoke<KeyStatus>("delete_api_key", { provider });
}

export async function testProviderConnection(
  provider: ProviderKind
): Promise<TranslateResult> {
  if (!isTauriRuntime()) {
    if (provider === "Gemini" && !mockKeys.Gemini) {
      throw {
        code: "AUTH_FAILED",
        message: "No API key configured for Gemini.",
      } satisfies IpcErrorPayload;
    }
    const model =
      provider === "GoogleFree"
        ? "google-translate-free"
        : provider === "Offline"
          ? "opus-mt-local"
          : provider === "Gemini"
            ? mockSettings.gemini.model
            : mockSettings.openaiCompat.model;
    return {
      translatedText: "Hello",
      provider,
      model,
      latencyMs: 120,
    };
  }
  return invoke<TranslateResult>("test_provider_connection", { provider });
}

export async function translatePreview(
  req: TranslatePreviewRequest
): Promise<TranslateResult> {
  if (!isTauriRuntime()) {
    const model =
      mockSettings.activeProvider === "GoogleFree"
        ? "google-translate-free"
        : mockSettings.activeProvider === "Offline"
          ? "opus-mt-local"
          : mockSettings.activeProvider === "Gemini"
            ? mockSettings.gemini.model
            : mockSettings.openaiCompat.model;
    return {
      translatedText: `[${req.targetLang}/${req.tone}] ${req.text}`,
      provider: mockSettings.activeProvider,
      model,
      latencyMs: 85,
    };
  }
  return invoke<TranslateResult>("translate_preview", { req });
}

export async function commitTranslation(
  req: CommitRequest
): Promise<CommitOutcome> {
  if (!isTauriRuntime()) {
    if (mockSettings.historyEnabled) {
      mockHistory = [
        {
          id: `${Date.now()}`,
          timestampMs: Date.now(),
          sourceLang: req.sourceLang,
          targetLang: req.targetLang,
          tone: req.tone,
          sourceText: req.sourceText,
          translatedText: req.translatedText,
        },
        ...mockHistory,
      ].slice(0, 20);
    }
    return {
      pasted: true,
      copiedFallback: false,
      warningMessage: null,
    };
  }
  return invoke<CommitOutcome>("commit_translation", { req });
}

export async function cancelSession(): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("cancel_session");
}

export async function saveBarPosition(position: WindowPosition): Promise<void> {
  if (!isTauriRuntime()) {
    mockSettings = { ...mockSettings, floatingBarPosition: position };
    return;
  }
  return invoke<void>("save_bar_position", { position });
}

export async function getHistory(): Promise<HistoryItem[]> {
  if (!isTauriRuntime()) {
    return [...mockHistory];
  }
  return invoke<HistoryItem[]>("get_history");
}

export async function clearHistory(): Promise<void> {
  if (!isTauriRuntime()) {
    mockHistory = [];
    return;
  }
  return invoke<void>("clear_history");
}

export async function checkOsPermissions(): Promise<OsPermissionStatus> {
  if (!isTauriRuntime()) {
    const isMac =
      typeof navigator !== "undefined" &&
      /Mac/i.test(navigator.platform || navigator.userAgent);
    const isWin =
      typeof navigator !== "undefined" &&
      /Win/i.test(navigator.platform || navigator.userAgent);
    return {
      platform: isMac ? "macos" : isWin ? "windows" : "other",
      accessibilityGranted: true,
      canOpenAccessibilitySettings: isMac,
    };
  }
  return invoke<OsPermissionStatus>("check_os_permissions");
}

export async function openAccessibilitySettings(): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("open_accessibility_settings");
}

export async function openSettingsWindow(tab?: SettingsTab): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("open_settings_window", { tab: tab ?? null });
}

export async function onOpenSettingsTab(
  handler: (tab: string) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<string>("qt://open-settings-tab", (event) => {
    handler(event.payload);
  });
}

export async function copyTextToClipboard(text: string): Promise<boolean> {
  if (!text) {
    return false;
  }
  try {
    if (navigator?.clipboard?.writeText) {
      await navigator.clipboard.writeText(text);
      return true;
    }
  } catch {
    // Fallback below if Clipboard API is unavailable or denied
  }
  try {
    const el = document.createElement("textarea");
    el.value = text;
    el.setAttribute("readonly", "");
    el.style.position = "fixed";
    el.style.opacity = "0";
    document.body.appendChild(el);
    el.select();
    const ok = document.execCommand("copy");
    document.body.removeChild(el);
    return ok;
  } catch {
    return false;
  }
}

export async function onSessionOpened(
  handler: (payload: SessionOpenedPayload) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<SessionOpenedPayload | AppSettings>(
    "qt://session-opened",
    (event) => {
      const raw = event.payload;
      const normalized: SessionOpenedPayload =
        raw && typeof raw === "object" && "settings" in raw
          ? raw
          : { settings: raw as AppSettings, initialText: "" };
      handler(normalized);
    }
  );
}

export async function onAppendCapturedText(
  handler: (chunk: string) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<string>("qt://append-captured-text", (event) => {
    handler(event.payload);
  });
}

export async function onSettingsChanged(
  handler: (settings: AppSettings) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<AppSettings>("qt://settings-changed", (event) => {
    handler(event.payload);
  });
}

export async function onBarMoved(
  handler: (position: WindowPosition) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return getCurrentWindow().onMoved(({ payload }) => {
    handler({ x: payload.x, y: payload.y });
  });
}

export async function listOfflinePacks(): Promise<OfflinePackStatus[]> {
  if (!isTauriRuntime()) {
    return OFFLINE_LANGUAGE_PACKS.map((pack) => ({
      id: pack.id,
      downloaded: mockOfflineDownloaded.has(pack.id),
      sizeBytes: mockOfflineDownloaded.has(pack.id)
        ? pack.approxSizeMb * 1024 * 1024
        : 0,
    }));
  }
  return invoke<OfflinePackStatus[]>("list_offline_packs");
}

export async function downloadOfflinePack(
  packId: string
): Promise<OfflinePackStatus> {
  if (!isTauriRuntime()) {
    mockOfflineDownloaded.add(packId);
    const spec = OFFLINE_LANGUAGE_PACKS.find((p) => p.id === packId);
    return {
      id: packId,
      downloaded: true,
      sizeBytes: (spec?.approxSizeMb ?? 200) * 1024 * 1024,
    };
  }
  return invoke<OfflinePackStatus>("download_offline_pack", { packId });
}

export async function cancelOfflineDownload(packId: string): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("cancel_offline_download", { packId });
}

export async function deleteOfflinePack(packId: string): Promise<void> {
  if (!isTauriRuntime()) {
    mockOfflineDownloaded.delete(packId);
    return;
  }
  return invoke<void>("delete_offline_pack", { packId });
}

export async function onOfflineDownloadProgress(
  handler: (p: OfflineDownloadProgress) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<OfflineDownloadProgress>(
    "qt://offline-download-progress",
    (event) => {
      handler(event.payload);
    }
  );
}

export async function onOfflinePacksChanged(
  handler: () => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<void>("qt://offline-packs-changed", () => {
    handler();
  });
}

export async function lookupSelection(
  req: SelectionLookupRequest
): Promise<SelectionLookupResult> {
  if (!isTauriRuntime()) {
    const isSingleWord = req.text.trim().split(/\s+/).length === 1;
    return {
      mode: isSingleWord ? "dictionary" : "sentence",
      sourceText: req.text,
      detectedSourceLang: "en",
      targetLang: req.targetLang,
      primaryTranslation: `[${req.targetLang}] ${req.text}`,
      phonetic: isSingleWord ? "/ˈsɑːmpəl/" : null,
      audioUrl: null,
      entries: isSingleWord
        ? [
            {
              partOfSpeech: "noun",
              meanings: [`[${req.targetLang}] ${req.text}`],
              usageNote: "Commonly used in everyday communication.",
            },
          ]
        : [],
      examples: isSingleWord
        ? [
            {
              source: `This is an example with ${req.text}.`,
              translation: `Đây là ví dụ với ${req.text}.`,
            },
          ]
        : [],
      provider: mockSettings.activeProvider,
      latencyMs: 65,
    };
  }
  return invoke<SelectionLookupResult>("lookup_selection", { req });
}

export async function getLastSelectionEvent(): Promise<SelectionEventPayload | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<SelectionEventPayload | null>("get_last_selection_event");
}

export async function dismissSelectionTooltip(): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  return invoke<void>("dismiss_selection_tooltip");
}

export async function setSelectionTranslate(
  enabled: boolean
): Promise<AppSettings> {
  if (!isTauriRuntime()) {
    mockSettings = { ...mockSettings, selectionTranslateEnabled: enabled };
    return { ...mockSettings };
  }
  return invoke<AppSettings>("set_selection_translate", { enabled });
}

export async function setSelectionTooltipSize(
  width: number,
  height: number
): Promise<void> {
  if (!isTauriRuntime()) {
    return;
  }
  try {
    await invoke<void>("set_selection_tooltip_size", { width, height });
  } catch {
    // Gracefully ignore resize failures
  }
}

export async function onSelectionTriggered(
  handler: (payload: SelectionEventPayload) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<SelectionEventPayload>("qt://selection-triggered", (e) => {
    handler(e.payload);
  });
}

export function parseIpcError(err: unknown): IpcErrorPayload {
  if (typeof err === "object" && err !== null) {
    const record = err as Record<string, unknown>;
    if (
      typeof record.code === "string" &&
      typeof record.message === "string"
    ) {
      return { code: record.code, message: record.message };
    }
    if (typeof record.message === "string") {
      try {
        const parsed = JSON.parse(record.message) as Partial<IpcErrorPayload>;
        if (
          typeof parsed.code === "string" &&
          typeof parsed.message === "string"
        ) {
          return { code: parsed.code, message: parsed.message };
        }
      } catch {
        return { code: "UNKNOWN_ERROR", message: record.message };
      }
      return { code: "UNKNOWN_ERROR", message: record.message };
    }
  }

  if (typeof err === "string") {
    try {
      const parsed = JSON.parse(err) as Partial<IpcErrorPayload>;
      if (
        typeof parsed.code === "string" &&
        typeof parsed.message === "string"
      ) {
        return { code: parsed.code, message: parsed.message };
      }
    } catch {
      return { code: "UNKNOWN_ERROR", message: err };
    }
    return { code: "UNKNOWN_ERROR", message: err };
  }

  return {
    code: "UNKNOWN_ERROR",
    message: "An unexpected error occurred.",
  };
}

export function isAuthErrorCode(code: string): boolean {
  const normalized = code.toLowerCase();
  return (
    normalized.includes("auth") ||
    normalized.includes("key") ||
    normalized === "unauthorized" ||
    normalized === "forbidden"
  );
}

export function isNetworkOrTimeoutError(code: string): boolean {
  const normalized = code.toUpperCase();
  return (
    normalized === "NETWORK_UNAVAILABLE" ||
    normalized === "NETWORK_ERROR" ||
    normalized === "TIMEOUT" ||
    normalized === "NETWORKUNAVAILABLE"
  );
}

export function formatShortcutDisplay(
  accel: string,
  isMacOverride?: boolean
): string {
  if (!accel) {
    return "";
  }
  const isMac =
    isMacOverride ??
    (typeof navigator !== "undefined" &&
      /Mac/i.test(navigator.platform || navigator.userAgent));

  const tokens = accel
    .split("+")
    .map((t) => t.trim())
    .filter(Boolean);

  if (isMac) {
    return tokens
      .map((token) => {
        switch (token) {
          case "CommandOrControl":
          case "CmdOrCtrl":
          case "Command":
          case "Cmd":
          case "Super":
            return "⌘";
          case "Control":
          case "Ctrl":
            return "⌃";
          case "Alt":
          case "Option":
            return "⌥";
          case "Shift":
            return "⇧";
          default:
            return token;
        }
      })
      .join("");
  }

  return tokens
    .map((token) => {
      switch (token) {
        case "CommandOrControl":
        case "CmdOrCtrl":
          return "Ctrl";
        default:
          return token;
      }
    })
    .join("+");
}
