import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { LanguagePicker } from "../../components/LanguagePicker";
import {
  cancelOfflineDownload,
  checkOsPermissions,
  clearHistory,
  copyTextToClipboard,
  deleteApiKey,
  deleteOfflinePack,
  downloadOfflinePack,
  formatShortcutDisplay,
  getHistory,
  getKeyStatus,
  getSettings,
  listOfflinePacks,
  onOfflineDownloadProgress,
  onOfflinePacksChanged,
  onOpenSettingsTab,
  onSettingsChanged,
  openAccessibilitySettings,
  parseIpcError,
  saveSettings,
  setApiKey,
  setSelectionTranslate,
  testProviderConnection,
  type SettingsTab,
} from "../../lib/ipc";
import {
  getLanguageOption,
  normalizeLanguageCode,
  pushRecentLanguage,
} from "../../lib/languages";
import {
  OFFLINE_LANGUAGE_PACKS,
  type OfflineDownloadProgress,
  type OfflinePackStatus,
} from "../../lib/offlineCatalog";
import {
  clearOfflinePipelineCache,
  translateOffline,
} from "../../lib/offlineEngine";
import {
  DEFAULT_SETTINGS,
  PROVIDER_LABELS,
  TONE_LABELS,
  type AppSettings,
  type HistoryItem,
  type KeyStatus,
  type OsPermissionStatus,
  type ProviderKind,
  type Tone,
} from "../../lib/types";

const VALID_TABS: SettingsTab[] = [
  "provider",
  "shortcuts",
  "offline",
  "history",
  "permissions",
];

function isValidSettingsTab(value: string | null): value is SettingsTab {
  return value !== null && VALID_TABS.includes(value as SettingsTab);
}

function getInitialSettingsTab(): SettingsTab {
  if (typeof window !== "undefined") {
    const params = new URLSearchParams(window.location.search);
    const paramTab = params.get("tab");
    if (isValidSettingsTab(paramTab)) {
      return paramTab;
    }
  }
  return "provider";
}

const CODE_PUNCTUATION_MAP: Record<string, string> = {
  Period: ".",
  Comma: ",",
  Slash: "/",
  Semicolon: ";",
  Quote: "'",
  BracketLeft: "[",
  BracketRight: "]",
  Minus: "-",
  Equal: "=",
  Backquote: "`",
  Backslash: "\\",
};

const TONES: Tone[] = ["Neutral", "Formal", "Casual"];
const TOGGLE_MODE_PRESETS = [
  "CommandOrControl+;",
  "CommandOrControl+'",
  "CommandOrControl+E",
];

function formatAcceleratorFromKeyEvent(
  e: React.KeyboardEvent<HTMLElement>
): string | null {
  const ignoredKeys = new Set([
    "Control",
    "Meta",
    "Alt",
    "Shift",
    "CapsLock",
    "Tab",
    "Escape",
  ]);
  if (ignoredKeys.has(e.key)) {
    return null;
  }

  const parts: string[] = [];
  if (e.ctrlKey || e.metaKey) {
    parts.push("CommandOrControl");
  }
  if (e.altKey) {
    parts.push("Alt");
  }
  if (e.shiftKey) {
    parts.push("Shift");
  }

  if (parts.length === 0) {
    return null;
  }

  let mainKey = e.key;
  if (e.code.startsWith("Key")) {
    mainKey = e.code.slice(3).toUpperCase();
  } else if (e.code.startsWith("Digit")) {
    mainKey = e.code.slice(5);
  } else if (e.code in CODE_PUNCTUATION_MAP) {
    mainKey = CODE_PUNCTUATION_MAP[e.code];
  } else if (mainKey === " ") {
    mainKey = "Space";
  } else if (mainKey.length === 1) {
    mainKey = mainKey.toUpperCase();
  }

  parts.push(mainKey);
  return parts.join("+");
}

function getKeyStatusBadge(
  status: KeyStatus | null,
  activeProvider: ProviderKind
): {
  label: string;
  toneClass: string;
} {
  if (activeProvider === "Offline") {
    return {
      label: "Built-in Local — Không cần API Key",
      toneClass: "status-ok",
    };
  }
  if (activeProvider === "GoogleFree" || status?.source === "builtin") {
    return {
      label: "Built-in Free — Không cần API Key",
      toneClass: "status-ok",
    };
  }
  if (!status || !status.hasKey || status.source === "none") {
    return { label: "Not Configured", toneClass: "status-none" };
  }
  if (status.source === "keychain") {
    return { label: "Saved in OS Keychain", toneClass: "status-ok" };
  }
  return { label: "Loaded from Env Var", toneClass: "status-env" };
}

function formatMb(bytes: number): string {
  return (bytes / (1024 * 1024)).toFixed(0);
}

export function SettingsWindow() {
  const [activeTab, setActiveTab] = useState<SettingsTab>(getInitialSettingsTab);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const lastSavedSettingsRef = useRef<AppSettings>(DEFAULT_SETTINGS);

  const [keyStatus, setKeyStatus] = useState<KeyStatus | null>(null);
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [isSavingKey, setIsSavingKey] = useState(false);

  const [isTesting, setIsTesting] = useState(false);
  const [testResult, setTestResult] = useState<string | null>(null);

  const [isRecordingHotkey, setIsRecordingHotkey] = useState(false);
  const [isRecordingToggleHotkey, setIsRecordingToggleHotkey] = useState(false);
  const [settingsLangPicker, setSettingsLangPicker] = useState<
    "source" | "target" | "selection" | null
  >(null);
  const [isSavingSettings, setIsSavingSettings] = useState(false);
  const [statusMessage, setStatusMessage] = useState<string | null>(null);
  const [errorMessage, setErrorMessage] = useState<string | null>(null);

  const [historyItems, setHistoryItems] = useState<HistoryItem[]>([]);
  const [copiedHistoryKey, setCopiedHistoryKey] = useState<string | null>(null);

  const [permissions, setPermissions] = useState<OsPermissionStatus | null>(
    null
  );

  const [offlinePacks, setOfflinePacks] = useState<OfflinePackStatus[]>([]);
  const [offlineProgress, setOfflineProgress] = useState<
    Record<string, OfflineDownloadProgress>
  >({});
  const [offlineFilter, setOfflineFilter] = useState("");
  const [busyOfflinePackId, setBusyOfflinePackId] = useState<string | null>(
    null
  );

  const loadKeyStatusFor = useCallback(async (provider: ProviderKind) => {
    try {
      const status = await getKeyStatus(provider);
      setKeyStatus(status);
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    }
  }, []);

  const loadHistoryItems = useCallback(async () => {
    try {
      const items = await getHistory();
      setHistoryItems(items.slice(0, 20));
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    }
  }, []);

  const refreshPermissions = useCallback(async () => {
    try {
      const status = await checkOsPermissions();
      setPermissions(status);
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    }
  }, []);

  const refreshOfflinePacks = useCallback(async () => {
    try {
      const packs = await listOfflinePacks();
      setOfflinePacks(packs);
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    }
  }, []);

  useEffect(() => {
    let mounted = true;
    void getSettings()
      .then((loaded) => {
        if (!mounted) {
          return;
        }
        setSettings(loaded);
        lastSavedSettingsRef.current = loaded;
        void loadKeyStatusFor(loaded.activeProvider);
        if (loaded.historyEnabled) {
          void loadHistoryItems();
        }
      })
      .catch((err) => {
        if (mounted) {
          setErrorMessage(parseIpcError(err).message);
        }
      });

    void refreshPermissions();
    void refreshOfflinePacks();

    let unlistenSettings: (() => void) | undefined;
    let unlistenOpenTab: (() => void) | undefined;
    let unlistenOfflineProgress: (() => void) | undefined;
    let unlistenOfflinePacks: (() => void) | undefined;

    void onSettingsChanged((fresh) => {
      setSettings(fresh);
      lastSavedSettingsRef.current = fresh;
    }).then((fn) => {
      unlistenSettings = fn;
    });

    void onOpenSettingsTab((tab) => {
      if (isValidSettingsTab(tab)) {
        setActiveTab(tab);
        setErrorMessage(null);
        setStatusMessage(null);
        if (tab === "history") {
          void loadHistoryItems();
        } else if (tab === "permissions") {
          void refreshPermissions();
        } else if (tab === "offline") {
          void refreshOfflinePacks();
        }
      }
    }).then((fn) => {
      unlistenOpenTab = fn;
    });

    void onOfflineDownloadProgress((progress) => {
      setOfflineProgress((prev) => {
        if (progress.status === "downloading") {
          return { ...prev, [progress.packId]: progress };
        }
        const next = { ...prev };
        delete next[progress.packId];
        return next;
      });
      if (progress.status === "completed") {
        setStatusMessage(`Offline pack "${progress.packId}" downloaded.`);
        void refreshOfflinePacks();
      } else if (progress.status === "error") {
        setErrorMessage(
          progress.errorMessage ??
            `Failed to download offline pack "${progress.packId}".`
        );
      }
    }).then((fn) => {
      unlistenOfflineProgress = fn;
    });

    void onOfflinePacksChanged(() => {
      void refreshOfflinePacks();
    }).then((fn) => {
      unlistenOfflinePacks = fn;
    });

    return () => {
      mounted = false;
      unlistenSettings?.();
      unlistenOpenTab?.();
      unlistenOfflineProgress?.();
      unlistenOfflinePacks?.();
    };
  }, [
    loadHistoryItems,
    loadKeyStatusFor,
    refreshOfflinePacks,
    refreshPermissions,
  ]);

  const handleTabChange = (tab: SettingsTab) => {
    setActiveTab(tab);
    setErrorMessage(null);
    setStatusMessage(null);
    if (tab === "history") {
      void loadHistoryItems();
    } else if (tab === "permissions") {
      void refreshPermissions();
    } else if (tab === "offline") {
      void refreshOfflinePacks();
    } else if (tab === "provider") {
      void loadKeyStatusFor(settings.activeProvider);
    }
  };

  const handleProviderSelect = (provider: ProviderKind) => {
    setErrorMessage(null);
    setStatusMessage(null);
    setTestResult(null);
    setApiKeyInput("");
    setSettings((prev) => ({ ...prev, activeProvider: provider }));
    void loadKeyStatusFor(provider);
  };

  const handleSaveProviderSettings = async () => {
    setErrorMessage(null);
    setStatusMessage(null);
    setIsSavingSettings(true);
    try {
      const saved = await saveSettings(settings);
      setSettings(saved);
      lastSavedSettingsRef.current = saved;
      setStatusMessage("Provider settings saved.");
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    } finally {
      setIsSavingSettings(false);
    }
  };

  const handleSaveApiKey = async () => {
    const trimmed = apiKeyInput.trim();
    if (!trimmed) {
      setErrorMessage("Please enter an API key before saving.");
      return;
    }
    setErrorMessage(null);
    setStatusMessage(null);
    setIsSavingKey(true);
    try {
      const status = await setApiKey(settings.activeProvider, trimmed);
      setKeyStatus(status);
      setApiKeyInput("");
      setStatusMessage("API key saved securely to OS Keychain.");
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    } finally {
      setIsSavingKey(false);
    }
  };

  const handleDeleteApiKey = async () => {
    setErrorMessage(null);
    setStatusMessage(null);
    setIsSavingKey(true);
    try {
      const status = await deleteApiKey(settings.activeProvider);
      setKeyStatus(status);
      setStatusMessage("API key removed from OS Keychain.");
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    } finally {
      setIsSavingKey(false);
    }
  };

  const handleTestConnection = async () => {
    setErrorMessage(null);
    setStatusMessage(null);
    setTestResult(null);
    setIsTesting(true);
    try {
      const saved = await saveSettings(settings);
      setSettings(saved);
      lastSavedSettingsRef.current = saved;

      if (saved.activeProvider === "Offline") {
        const packs = await listOfflinePacks();
        setOfflinePacks(packs);
        const downloaded = packs.filter((p) => p.downloaded);
        if (downloaded.length === 0) {
          setErrorMessage(
            "No offline language packs downloaded yet. Open the Offline Languages tab to download one."
          );
          return;
        }
        const downloadedIds = new Set(downloaded.map((p) => p.id));
        const firstSpec = OFFLINE_LANGUAGE_PACKS.find((p) =>
          downloadedIds.has(p.id)
        );
        const targetLang = firstSpec?.langCodes[0] ?? "vi";
        const result = await translateOffline(
          {
            text: "Hello",
            sourceLang: "en",
            targetLang,
            tone: "Neutral",
          },
          downloadedIds,
          false
        );
        setTestResult(
          `Connected (Offline · ${result.model}) in ${result.latencyMs} ms`
        );
        return;
      }

      const result = await testProviderConnection(saved.activeProvider);
      setTestResult(
        `Connected (${result.provider} · ${result.model}) in ${result.latencyMs} ms`
      );
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    } finally {
      setIsTesting(false);
    }
  };

  const handleSettingsLangSelect = (pickedCode: string) => {
    const mode = settingsLangPicker;
    if (!mode) {
      return;
    }

    setSettings((prev) => {
      const curSource = normalizeLanguageCode(prev.sourceLang, true);
      const curTarget = normalizeLanguageCode(prev.targetLang, false);
      const recentBase =
        prev.recentLanguages ?? DEFAULT_SETTINGS.recentLanguages;

      let nextSource = curSource;
      let nextTarget = curTarget;
      let nextRecent = recentBase;

      if (mode === "selection") {
        const nextSelectionLang = normalizeLanguageCode(pickedCode, false);
        return {
          ...prev,
          selectionTargetLang: nextSelectionLang,
          recentLanguages: pushRecentLanguage(recentBase, nextSelectionLang),
        };
      }

      if (mode === "source") {
        nextSource = normalizeLanguageCode(pickedCode, true);
        if (nextSource !== "auto" && nextSource === curTarget) {
          nextTarget =
            curSource !== "auto"
              ? curSource
              : nextSource === "vi"
                ? "en"
                : "vi";
        }
        nextRecent = pushRecentLanguage(recentBase, nextSource);
      } else {
        nextTarget = normalizeLanguageCode(pickedCode, false);
        if (curSource !== "auto" && nextTarget === curSource) {
          nextSource = curTarget;
        }
        nextRecent = pushRecentLanguage(recentBase, nextTarget);
      }

      return {
        ...prev,
        sourceLang: nextSource,
        targetLang: nextTarget,
        recentLanguages: nextRecent,
      };
    });
    setSettingsLangPicker(null);
  };

  const handleToggleSelectionTranslate = async (enabled: boolean) => {
    setErrorMessage(null);
    setStatusMessage(null);
    setSettings((prev) => ({ ...prev, selectionTranslateEnabled: enabled }));
    try {
      const saved = await setSelectionTranslate(enabled);
      setSettings(saved);
      lastSavedSettingsRef.current = saved;
      setStatusMessage(
        enabled
          ? "Mouse selection translate enabled."
          : "Mouse selection translate disabled."
      );
    } catch (err) {
      setSettings((prev) => ({
        ...prev,
        selectionTranslateEnabled: !enabled,
      }));
      setErrorMessage(parseIpcError(err).message);
    }
  };

  const handleHotkeyKeyDown = (e: React.KeyboardEvent<HTMLButtonElement>) => {
    if (!isRecordingHotkey) {
      return;
    }
    e.preventDefault();
    e.stopPropagation();

    if (e.key === "Escape") {
      setIsRecordingHotkey(false);
      return;
    }

    const combo = formatAcceleratorFromKeyEvent(e);
    if (combo) {
      setSettings((prev) => ({ ...prev, hotkey: combo }));
      setIsRecordingHotkey(false);
      setErrorMessage(null);
    }
  };

  const handleToggleHotkeyKeyDown = (
    e: React.KeyboardEvent<HTMLButtonElement>
  ) => {
    if (!isRecordingToggleHotkey) {
      return;
    }
    e.preventDefault();
    e.stopPropagation();

    if (e.key === "Escape") {
      setIsRecordingToggleHotkey(false);
      return;
    }

    const combo = formatAcceleratorFromKeyEvent(e);
    if (combo) {
      setSettings((prev) => ({ ...prev, toggleModeHotkey: combo }));
      setIsRecordingToggleHotkey(false);
      setErrorMessage(null);
    }
  };

  const handleSaveBehaviorSettings = async () => {
    setErrorMessage(null);
    setStatusMessage(null);
    setIsSavingSettings(true);
    const previousHotkey = lastSavedSettingsRef.current.hotkey;
    const previousToggleHotkey = lastSavedSettingsRef.current.toggleModeHotkey;

    try {
      const saved = await saveSettings(settings);
      setSettings(saved);
      lastSavedSettingsRef.current = saved;
      setStatusMessage("Shortcuts and behavior preferences saved.");
    } catch (err) {
      const parsed = parseIpcError(err);
      setSettings((prev) => ({
        ...prev,
        hotkey: previousHotkey,
        toggleModeHotkey: previousToggleHotkey,
      }));
      setErrorMessage(parsed.message);
    } finally {
      setIsSavingSettings(false);
    }
  };

  const handleToggleHistory = async (enabled: boolean) => {
    setErrorMessage(null);
    setStatusMessage(null);
    const updated = { ...settings, historyEnabled: enabled };
    setSettings(updated);
    try {
      const saved = await saveSettings(updated);
      setSettings(saved);
      lastSavedSettingsRef.current = saved;
      if (enabled) {
        await loadHistoryItems();
      }
      setStatusMessage(
        enabled
          ? "Local translation history enabled."
          : "Local translation history disabled."
      );
    } catch (err) {
      setSettings((prev) => ({ ...prev, historyEnabled: !enabled }));
      setErrorMessage(parseIpcError(err).message);
    }
  };

  const handleClearHistory = async () => {
    setErrorMessage(null);
    setStatusMessage(null);
    try {
      await clearHistory();
      setHistoryItems([]);
      setStatusMessage("Local translation history cleared.");
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    }
  };

  const handleCopyHistoryField = async (
    itemId: string,
    field: "source" | "target",
    text: string
  ) => {
    const ok = await copyTextToClipboard(text);
    if (ok) {
      const key = `${itemId}:${field}`;
      setCopiedHistoryKey(key);
      setTimeout(() => {
        setCopiedHistoryKey((curr) => (curr === key ? null : curr));
      }, 1500);
    }
  };

  const handleToggleOfflineFallback = async (enabled: boolean) => {
    setErrorMessage(null);
    setStatusMessage(null);
    const updated = { ...settings, offlineFallbackEnabled: enabled };
    setSettings(updated);
    try {
      const saved = await saveSettings(updated);
      setSettings(saved);
      lastSavedSettingsRef.current = saved;
      setStatusMessage(
        enabled
          ? "Automatic offline fallback enabled."
          : "Automatic offline fallback disabled."
      );
    } catch (err) {
      setSettings((prev) => ({ ...prev, offlineFallbackEnabled: !enabled }));
      setErrorMessage(parseIpcError(err).message);
    }
  };

  const handleDownloadPack = async (packId: string) => {
    setErrorMessage(null);
    setStatusMessage(null);
    setBusyOfflinePackId(packId);
    try {
      await downloadOfflinePack(packId);
      await refreshOfflinePacks();
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    } finally {
      setBusyOfflinePackId(null);
    }
  };

  const handleCancelPackDownload = async (packId: string) => {
    setErrorMessage(null);
    try {
      await cancelOfflineDownload(packId);
      setOfflineProgress((prev) => {
        const next = { ...prev };
        delete next[packId];
        return next;
      });
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    }
  };

  const handleDeletePack = async (packId: string) => {
    setErrorMessage(null);
    setStatusMessage(null);
    setBusyOfflinePackId(packId);
    try {
      await deleteOfflinePack(packId);
      clearOfflinePipelineCache();
      await refreshOfflinePacks();
      setStatusMessage(`Deleted offline pack "${packId}".`);
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    } finally {
      setBusyOfflinePackId(null);
    }
  };

  const offlineStatusMap = useMemo(() => {
    const map = new Map<string, OfflinePackStatus>();
    for (const status of offlinePacks) {
      map.set(status.id, status);
    }
    return map;
  }, [offlinePacks]);

  const filteredOfflinePacks = useMemo(() => {
    const q = offlineFilter.trim().toLowerCase();
    if (!q) {
      return OFFLINE_LANGUAGE_PACKS;
    }
    return OFFLINE_LANGUAGE_PACKS.filter(
      (pack) =>
        pack.id.toLowerCase().includes(q) ||
        pack.name.toLowerCase().includes(q) ||
        pack.nativeName.toLowerCase().includes(q) ||
        pack.langCodes.some((c) => c.toLowerCase().includes(q))
    );
  }, [offlineFilter]);

  const keyBadge = getKeyStatusBadge(keyStatus, settings.activeProvider);
  const isBuiltinNoKeyProvider =
    settings.activeProvider === "GoogleFree" ||
    settings.activeProvider === "Offline";

  return (
    <div className="settings-window">
      <aside className="settings-sidebar">
        <div className="settings-logo">
          <span className="settings-logo-mark" aria-hidden="true">
            QT
          </span>
          <div>
            <h1 className="settings-title">QuickTranslate</h1>
            <p className="settings-subtitle">Desktop Preferences</p>
          </div>
        </div>

        <nav className="settings-nav" role="tablist" aria-label="Settings tabs">
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "provider"}
            className={`settings-tab ${activeTab === "provider" ? "is-active" : ""}`}
            onClick={() => handleTabChange("provider")}
          >
            Provider &amp; API Keys
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "shortcuts"}
            className={`settings-tab ${activeTab === "shortcuts" ? "is-active" : ""}`}
            onClick={() => handleTabChange("shortcuts")}
          >
            Shortcuts &amp; Behavior
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "offline"}
            className={`settings-tab ${activeTab === "offline" ? "is-active" : ""}`}
            onClick={() => handleTabChange("offline")}
          >
            Offline Languages
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "history"}
            className={`settings-tab ${activeTab === "history" ? "is-active" : ""}`}
            onClick={() => handleTabChange("history")}
          >
            History (Opt-in)
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "permissions"}
            className={`settings-tab ${activeTab === "permissions" ? "is-active" : ""}`}
            onClick={() => handleTabChange("permissions")}
          >
            Permissions
          </button>
        </nav>
      </aside>

      <main className="settings-content">
        {errorMessage && (
          <div className="settings-alert settings-alert-error" role="alert">
            {errorMessage}
          </div>
        )}
        {statusMessage && (
          <div className="settings-alert settings-alert-success" role="status">
            {statusMessage}
          </div>
        )}

        {activeTab === "provider" && (
          <section className="settings-section" aria-label="Provider & API Keys">
            <h2 className="section-heading">Translation Provider</h2>
            <p className="section-desc">
              Choose built-in free Google Translate (no key needed) or
              tone-aware AI providers (Google Gemini / OpenAI-compatible).
            </p>

            <div className="provider-cards provider-cards-3" role="radiogroup" aria-label="Active provider">
              <button
                type="button"
                role="radio"
                aria-checked={settings.activeProvider === "GoogleFree"}
                className={`provider-card ${settings.activeProvider === "GoogleFree" ? "is-selected" : ""}`}
                onClick={() => handleProviderSelect("GoogleFree")}
              >
                <span className="provider-card-title">
                  {PROVIDER_LABELS.GoogleFree}
                </span>
                <span className="provider-card-sub">
                  Nhanh, miễn phí, không cần API Key
                </span>
              </button>

              <button
                type="button"
                role="radio"
                aria-checked={settings.activeProvider === "Gemini"}
                className={`provider-card ${settings.activeProvider === "Gemini" ? "is-selected" : ""}`}
                onClick={() => handleProviderSelect("Gemini")}
              >
                <span className="provider-card-title">
                  {PROVIDER_LABELS.Gemini}
                </span>
                <span className="provider-card-sub">
                  Fast REST API · gemini-2.5-flash
                </span>
              </button>

              <button
                type="button"
                role="radio"
                aria-checked={settings.activeProvider === "OpenAiCompat"}
                className={`provider-card ${settings.activeProvider === "OpenAiCompat" ? "is-selected" : ""}`}
                onClick={() => handleProviderSelect("OpenAiCompat")}
              >
                <span className="provider-card-title">
                  {PROVIDER_LABELS.OpenAiCompat}
                </span>
                <span className="provider-card-sub">
                  Cloud, Corporate Gateway, or Local Ollama
                </span>
              </button>

              <button
                type="button"
                role="radio"
                aria-checked={settings.activeProvider === "Offline"}
                className={`provider-card ${settings.activeProvider === "Offline" ? "is-selected" : ""}`}
                onClick={() => handleProviderSelect("Offline")}
              >
                <span className="provider-card-title">
                  {PROVIDER_LABELS.Offline}
                </span>
                <span className="provider-card-sub">
                  100% Local ONNX · Works without Internet
                </span>
              </button>
            </div>

            {settings.activeProvider === "GoogleFree" ? (
              <div className="provider-builtin-note">
                Dịch trực tiếp qua Google Translate miễn phí — không cần nhập API
                Key. Bấm <strong>Test Connection</strong> để kiểm tra kết nối ngay.
              </div>
            ) : settings.activeProvider === "Offline" ? (
              <div className="provider-builtin-note offline-provider-note">
                <span>
                  Dịch hoàn toàn Offline trên máy bằng mô hình neural Opus-MT
                  (ONNX). Không gửi dữ liệu ra ngoài.
                </span>
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => handleTabChange("offline")}
                >
                  Manage Offline Language Packs
                </button>
              </div>
            ) : settings.activeProvider === "Gemini" ? (
              <div className="form-grid">
                <label className="form-field">
                  <span className="field-label">Gemini Model</span>
                  <input
                    type="text"
                    aria-label="Gemini model"
                    className="text-input"
                    value={settings.gemini.model}
                    onChange={(e) =>
                      setSettings((prev) => ({
                        ...prev,
                        gemini: { ...prev.gemini, model: e.target.value },
                      }))
                    }
                    placeholder="gemini-2.5-flash"
                  />
                </label>
              </div>
            ) : (
              <div className="form-grid">
                <label className="form-field">
                  <span className="field-label">Base URL</span>
                  <input
                    type="url"
                    aria-label="OpenAI-compatible base URL"
                    className="text-input"
                    value={settings.openaiCompat.baseUrl}
                    onChange={(e) =>
                      setSettings((prev) => ({
                        ...prev,
                        openaiCompat: {
                          ...prev.openaiCompat,
                          baseUrl: e.target.value,
                        },
                      }))
                    }
                    placeholder="https://api.openai.com/v1"
                  />
                  <span className="field-hint">
                    HTTPS is required for remote hosts.{" "}
                    <code>http://localhost</code> /{" "}
                    <code>http://127.0.0.1</code> is supported for local Ollama
                    or LM Studio.
                  </span>
                </label>

                <label className="form-field">
                  <span className="field-label">Model</span>
                  <input
                    type="text"
                    aria-label="OpenAI-compatible model"
                    className="text-input"
                    value={settings.openaiCompat.model}
                    onChange={(e) =>
                      setSettings((prev) => ({
                        ...prev,
                        openaiCompat: {
                          ...prev.openaiCompat,
                          model: e.target.value,
                        },
                      }))
                    }
                    placeholder="gpt-4o-mini"
                  />
                </label>
              </div>
            )}

            <div className="button-row">
              <button
                type="button"
                className="btn-primary"
                disabled={isSavingSettings}
                onClick={() => {
                  void handleSaveProviderSettings();
                }}
              >
                Save Provider Settings
              </button>
              <button
                type="button"
                className="btn-secondary"
                disabled={isTesting}
                onClick={() => {
                  void handleTestConnection();
                }}
              >
                {isTesting ? "Testing..." : "Test Connection"}
              </button>
            </div>

            {testResult && (
              <div className="settings-alert settings-alert-success" role="status">
                {testResult}
              </div>
            )}

            <div className="divider" />

            <div className="keychain-header">
              <div>
                <h3 className="subsection-heading">API Key</h3>
                <p className="field-hint">
                  {isBuiltinNoKeyProvider
                    ? "This built-in provider works out of the box without any API key."
                    : "Stored securely in your OS Keychain. Raw keys are never sent back to the UI or written to settings.json."}
                </p>
              </div>
              <span className={`status-pill ${keyBadge.toneClass}`}>
                {keyBadge.label}
              </span>
            </div>

            {!isBuiltinNoKeyProvider && (
              <div className="key-input-row">
                <input
                  type="password"
                  aria-label="API key"
                  className="text-input"
                  value={apiKeyInput}
                  onChange={(e) => setApiKeyInput(e.target.value)}
                  placeholder="Enter API key..."
                  autoComplete="off"
                />
                <button
                  type="button"
                  className="btn-primary"
                  disabled={isSavingKey}
                  onClick={() => {
                    void handleSaveApiKey();
                  }}
                >
                  Save Key
                </button>
                <button
                  type="button"
                  className="btn-danger"
                  disabled={isSavingKey || !keyStatus?.hasKey}
                  onClick={() => {
                    void handleDeleteApiKey();
                  }}
                >
                  Remove Key
                </button>
              </div>
            )}
          </section>
        )}

        {activeTab === "shortcuts" && (
          <section className="settings-section" aria-label="Shortcuts & Behavior">
            <h2 className="section-heading">Shortcuts &amp; Behavior</h2>
            <p className="section-desc">
              Customize your global trigger shortcut, default translation pair,
              live preview timing, and OS login startup.
            </p>

            <div className="form-grid">
              <label className="toggle-row toggle-row-highlight">
                <div>
                  <span className="field-label">
                    Chế độ hoạt động (ON / OFF Input Mode)
                  </span>
                  <span className="field-hint">
                    <strong>ON:</strong> Tự bắt ký tự khi gõ vào bất kỳ input
                    field nào, hiện Box Dịch và bấm <code>Enter</code> để tự
                    điền kết quả.{" "}
                    <strong>OFF:</strong> Không tự bắt bàn phím; thao tác trực
                    tiếp trên cửa sổ QuickTranslate và Copy vào ô cần nhập.
                  </span>
                </div>
                <input
                  type="checkbox"
                  aria-label="ON / OFF Input Mode"
                  checked={settings.autoInterceptEnabled}
                  onChange={(e) =>
                    setSettings((prev) => ({
                      ...prev,
                      autoInterceptEnabled: e.target.checked,
                    }))
                  }
                />
              </label>

              <div className="form-field">
                <span className="field-label">
                  Toggle ON/OFF Shortcut (Bật/Tắt nhanh Bộ gõ)
                </span>
                <div className="hotkey-row">
                  <input
                    type="text"
                    aria-label="Toggle ON/OFF shortcut"
                    className="text-input"
                    value={settings.toggleModeHotkey}
                    onChange={(e) =>
                      setSettings((prev) => ({
                        ...prev,
                        toggleModeHotkey: e.target.value,
                      }))
                    }
                  />
                  <button
                    type="button"
                    aria-label="Record toggle shortcut"
                    className={`btn-secondary ${isRecordingToggleHotkey ? "is-recording" : ""}`}
                    onClick={() => {
                      setIsRecordingHotkey(false);
                      setIsRecordingToggleHotkey((v) => !v);
                    }}
                    onBlur={() => setIsRecordingToggleHotkey(false)}
                    onKeyDown={handleToggleHotkeyKeyDown}
                  >
                    {isRecordingToggleHotkey ? "Stop" : "Record Shortcut"}
                  </button>
                  <button
                    type="button"
                    className="btn-ghost"
                    onClick={() =>
                      setSettings((prev) => ({
                        ...prev,
                        toggleModeHotkey: DEFAULT_SETTINGS.toggleModeHotkey,
                      }))
                    }
                  >
                    Reset
                  </button>
                  <button
                    type="button"
                    className="btn-primary"
                    disabled={isSavingSettings}
                    onClick={() => {
                      void handleSaveBehaviorSettings();
                    }}
                  >
                    Save Shortcut
                  </button>
                </div>
                <div className="preset-row" aria-label="Toggle shortcut presets">
                  <span className="field-hint">Quick presets:</span>
                  {TOGGLE_MODE_PRESETS.map((preset) => (
                    <button
                      key={preset}
                      type="button"
                      className={`btn-secondary btn-sm ${
                        settings.toggleModeHotkey === preset
                          ? "is-recording"
                          : ""
                      }`}
                      aria-label={`Set toggle shortcut ${preset}`}
                      title={preset}
                      onClick={() =>
                        setSettings((prev) => ({
                          ...prev,
                          toggleModeHotkey: preset,
                        }))
                      }
                    >
                      {formatShortcutDisplay(preset)}
                    </button>
                  ))}
                </div>
                <span className="field-hint">
                  Press from anywhere (e.g. Command + ; or Command + E) to
                  switch between ON (Auto-Insert) and OFF (Manual Copy) without
                  leaving your chat app.
                </span>
              </div>

              <div className="form-field">
                <span className="field-label">Global Hotkey</span>
                <div className="hotkey-row">
                  <input
                    type="text"
                    aria-label="Global hotkey"
                    className="text-input"
                    value={settings.hotkey}
                    onChange={(e) =>
                      setSettings((prev) => ({ ...prev, hotkey: e.target.value }))
                    }
                  />
                  <button
                    type="button"
                    aria-label="Record hotkey"
                    className={`btn-secondary ${isRecordingHotkey ? "is-recording" : ""}`}
                    onClick={() => setIsRecordingHotkey((v) => !v)}
                    onBlur={() => setIsRecordingHotkey(false)}
                    onKeyDown={handleHotkeyKeyDown}
                  >
                    {isRecordingHotkey
                      ? "Press keys... (Esc cancels)"
                      : "Record Hotkey"}
                  </button>
                  <button
                    type="button"
                    className="btn-ghost"
                    onClick={() =>
                      setSettings((prev) => ({
                        ...prev,
                        hotkey: DEFAULT_SETTINGS.hotkey,
                      }))
                    }
                  >
                    Reset
                  </button>
                </div>
                <span className="field-hint">
                  Use <code>CommandOrControl</code> for cross-platform{" "}
                  <kbd>Ctrl</kbd> (Windows) / <kbd>Cmd</kbd> (macOS).
                </span>
              </div>

              <div className="two-col-grid">
                <div className="form-field">
                  <span className="field-label">
                    Chat Input Language (Ngôn ngữ gõ Chat)
                  </span>
                  <button
                    type="button"
                    aria-label="Default source language"
                    className="text-input settings-lang-trigger"
                    onClick={() => setSettingsLangPicker("source")}
                  >
                    <span>
                      {normalizeLanguageCode(settings.sourceLang, true) ===
                      "auto"
                        ? "Auto Detect"
                        : getLanguageOption(settings.sourceLang).name}
                    </span>
                    <span aria-hidden="true">▾</span>
                  </button>
                </div>

                <div className="form-field">
                  <span className="field-label">
                    Chat Output Language (Ngôn ngữ đích Chat)
                  </span>
                  <button
                    type="button"
                    aria-label="Default target language"
                    className="text-input settings-lang-trigger"
                    onClick={() => setSettingsLangPicker("target")}
                  >
                    <span>{getLanguageOption(settings.targetLang).name}</span>
                    <span aria-hidden="true">▾</span>
                  </button>
                </div>
              </div>

              {settingsLangPicker !== null && (
                <LanguagePicker
                  mode={settingsLangPicker === "source" ? "source" : "target"}
                  selectedCode={
                    settingsLangPicker === "source"
                      ? settings.sourceLang
                      : settingsLangPicker === "selection"
                        ? settings.selectionTargetLang
                        : settings.targetLang
                  }
                  recentCodes={
                    settings.recentLanguages ?? DEFAULT_SETTINGS.recentLanguages
                  }
                  variant="modal"
                  onSelect={handleSettingsLangSelect}
                  onClose={() => setSettingsLangPicker(null)}
                />
              )}

              <div className="selection-settings-card">
                <h3 className="subsection-heading">
                  Dịch Đọc khi bôi đen bằng chuột (Độc lập với Dịch Chat)
                </h3>
                <label className="toggle-row">
                  <div>
                    <span className="field-label">
                      Enable Mouse Selection Tooltip
                    </span>
                    <span className="field-hint">
                      Bôi đen từ đơn để tra từ điển (IPA, phát âm, từ loại, cách
                      dùng, ví dụ) hoặc bôi đen cả câu/đoạn để xem ý nghĩa.
                    </span>
                  </div>
                  <input
                    type="checkbox"
                    aria-label="Enable mouse selection translate"
                    checked={settings.selectionTranslateEnabled}
                    onChange={(e) => {
                      void handleToggleSelectionTranslate(e.target.checked);
                    }}
                  />
                </label>

                <div className="form-field">
                  <span className="field-label">
                    Reading Language (Ngôn ngữ đọc hiểu khi bôi đen)
                  </span>
                  <button
                    type="button"
                    aria-label="Tooltip translation language"
                    className="text-input settings-lang-trigger"
                    onClick={() => setSettingsLangPicker("selection")}
                  >
                    <span>
                      {getLanguageOption(settings.selectionTargetLang).name}
                    </span>
                    <span aria-hidden="true">▾</span>
                  </button>
                  <span className="field-hint">
                    <strong>Đầu vào:</strong> Tự động nhận diện (<code>Auto</code>)
                    mọi ngoại ngữ bạn bôi đen → <strong>Đầu ra:</strong> Dịch về
                    ngôn ngữ mẹ đẻ để đọc hiểu (mặc định{" "}
                    <code>Vietnamese</code>), tách biệt hoàn toàn với ngôn ngữ
                    Dịch Chat ở trên.
                  </span>
                </div>
              </div>

              <label className="form-field">
                <span className="field-label">Default Tone</span>
                <select
                  aria-label="Default tone"
                  className="text-input"
                  value={settings.tone}
                  onChange={(e) =>
                    setSettings((prev) => ({
                      ...prev,
                      tone: e.target.value as Tone,
                    }))
                  }
                >
                  {TONES.map((tone) => (
                    <option key={tone} value={tone}>
                      {TONE_LABELS[tone]}
                    </option>
                  ))}
                </select>
              </label>

              <label className="toggle-row">
                <div>
                  <span className="field-label">Enable Live Preview</span>
                  <span className="field-hint">
                    Automatically preview translations while you pause typing.
                  </span>
                </div>
                <input
                  type="checkbox"
                  aria-label="Enable live preview"
                  checked={settings.livePreviewEnabled}
                  onChange={(e) =>
                    setSettings((prev) => ({
                      ...prev,
                      livePreviewEnabled: e.target.checked,
                    }))
                  }
                />
              </label>

              <label className="form-field">
                <div className="range-header">
                  <span className="field-label">Live Preview Debounce</span>
                  <span className="range-value">
                    {settings.livePreviewDebounceMs} ms
                  </span>
                </div>
                <input
                  type="range"
                  aria-label="Live preview debounce (ms)"
                  min={200}
                  max={1500}
                  step={50}
                  disabled={!settings.livePreviewEnabled}
                  value={settings.livePreviewDebounceMs}
                  onChange={(e) =>
                    setSettings((prev) => ({
                      ...prev,
                      livePreviewDebounceMs: Number(e.target.value),
                    }))
                  }
                />
              </label>

              <label className="toggle-row">
                <div>
                  <span className="field-label">Launch at Login</span>
                  <span className="field-hint">
                    Start QuickTranslate silently in your system tray / menu bar.
                  </span>
                </div>
                <input
                  type="checkbox"
                  aria-label="Launch at login"
                  checked={settings.autoStartEnabled}
                  onChange={(e) =>
                    setSettings((prev) => ({
                      ...prev,
                      autoStartEnabled: e.target.checked,
                    }))
                  }
                />
              </label>
            </div>

            <div className="button-row">
              <button
                type="button"
                className="btn-primary"
                disabled={isSavingSettings}
                onClick={() => {
                  void handleSaveBehaviorSettings();
                }}
              >
                Save Preferences
              </button>
            </div>
          </section>
        )}

        {activeTab === "offline" && (
          <section className="settings-section" aria-label="Offline Languages">
            <div className="section-header-row">
              <div>
                <h2 className="section-heading">Offline Language Packs</h2>
                <p className="section-desc">
                  Download neural translation packs (~200 MB each) to translate
                  100% locally without Internet access.
                </p>
              </div>
            </div>

            <label className="toggle-row toggle-row-highlight">
              <div>
                <span className="field-label">
                  Automatic Offline Fallback (Tự động chuyển sang Offline khi mất
                  mạng)
                </span>
                <span className="field-hint">
                  QuickTranslate uses fast online translation when connected and
                  automatically falls back to downloaded offline neural packs
                  whenever Wi-Fi/network is unavailable.
                </span>
              </div>
              <input
                type="checkbox"
                aria-label="Automatic offline fallback"
                checked={settings.offlineFallbackEnabled}
                onChange={(e) => {
                  void handleToggleOfflineFallback(e.target.checked);
                }}
              />
            </label>

            <div className="offline-hub-card">
              <div className="offline-hub-info">
                <span className="offline-pack-title">
                  English (Hub Language)
                </span>
                <span className="field-hint">
                  Downloading any pack enables bidirectional translation with
                  English AND offline pivot translation between any two
                  downloaded languages (e.g. Vietnamese ↔ Japanese, Vietnamese ↔
                  Portuguese).
                </span>
              </div>
              <span className="status-pill status-ok">Built-in Ready</span>
            </div>

            <div className="form-field">
              <input
                type="text"
                aria-label="Filter offline packs"
                className="text-input"
                placeholder="Filter offline packs (e.g. Vietnamese, Japanese, pt, zh)..."
                value={offlineFilter}
                onChange={(e) => setOfflineFilter(e.target.value)}
              />
            </div>

            <div className="offline-pack-list">
              {filteredOfflinePacks.map((pack) => {
                const status = offlineStatusMap.get(pack.id);
                const isDownloaded = Boolean(status?.downloaded);
                const progress = offlineProgress[pack.id];
                const isDownloading = progress?.status === "downloading";
                const isBusy = busyOfflinePackId === pack.id;
                const sizeLabel =
                  isDownloaded && status && status.sizeBytes > 0
                    ? `${formatMb(status.sizeBytes)} MB`
                    : `~${pack.approxSizeMb} MB`;

                return (
                  <div key={pack.id} className="offline-pack-card">
                    <div className="offline-pack-main">
                      <div className="offline-pack-header">
                        <span className="offline-pack-title">
                          {pack.name}{" "}
                          <span className="offline-pack-native">
                            ({pack.nativeName})
                          </span>
                        </span>
                        {pack.popular && (
                          <span className="offline-popular-badge">
                            ★ Popular
                          </span>
                        )}
                        <span className="offline-pack-codes">
                          {pack.langCodes.map((c) => c.toUpperCase()).join(", ")}
                        </span>
                        <span className="offline-pack-size">{sizeLabel}</span>
                      </div>

                      {isDownloading && progress && (
                        <div className="offline-progress-wrap">
                          <div
                            className="offline-progress-bar"
                            role="progressbar"
                            aria-valuenow={Math.round(progress.percent)}
                            aria-valuemin={0}
                            aria-valuemax={100}
                          >
                            <div
                              className="offline-progress-fill"
                              style={{
                                width: `${Math.min(100, Math.max(0, progress.percent))}%`,
                              }}
                            />
                          </div>
                          <span className="offline-progress-text">
                            {Math.round(progress.percent)}% ·{" "}
                            {formatMb(progress.downloadedBytes)} /{" "}
                            {formatMb(progress.totalBytes)} MB
                          </span>
                        </div>
                      )}
                    </div>

                    <div className="offline-pack-actions">
                      {isDownloading ? (
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={() => {
                            void handleCancelPackDownload(pack.id);
                          }}
                        >
                          Cancel
                        </button>
                      ) : isDownloaded ? (
                        <>
                          <span className="status-pill status-ok">
                            Downloaded ✓
                          </span>
                          <button
                            type="button"
                            className="btn-danger btn-sm"
                            disabled={isBusy}
                            onClick={() => {
                              void handleDeletePack(pack.id);
                            }}
                          >
                            Delete
                          </button>
                        </>
                      ) : (
                        <button
                          type="button"
                          className="btn-primary btn-sm"
                          disabled={isBusy}
                          onClick={() => {
                            void handleDownloadPack(pack.id);
                          }}
                        >
                          Download
                        </button>
                      )}
                    </div>
                  </div>
                );
              })}
            </div>
          </section>
        )}

        {activeTab === "history" && (
          <section className="settings-section" aria-label="History (Opt-in)">
            <div className="section-header-row">
              <div>
                <h2 className="section-heading">Local History (Opt-in)</h2>
                <p className="section-desc">
                  Disabled by default. When enabled, up to 20 recent translations
                  are stored locally on this device only.
                </p>
              </div>
              <button
                type="button"
                className="btn-danger"
                onClick={() => {
                  void handleClearHistory();
                }}
              >
                Clear History
              </button>
            </div>

            <label className="toggle-row">
              <div>
                <span className="field-label">
                  Save last 20 translations locally
                </span>
                <span className="field-hint">
                  Turning this off immediately stops recording new translations.
                </span>
              </div>
              <input
                type="checkbox"
                aria-label="Enable local translation history"
                checked={settings.historyEnabled}
                onChange={(e) => {
                  void handleToggleHistory(e.target.checked);
                }}
              />
            </label>

            {!settings.historyEnabled ? (
              <div className="empty-state">
                Local translation history is currently OFF. Enable the toggle
                above if you want to keep your last 20 committed translations.
              </div>
            ) : historyItems.length === 0 ? (
              <div className="empty-state">
                No translations recorded yet. Press your global hotkey and
                commit a translation with Enter to see it here.
              </div>
            ) : (
              <ul className="history-list">
                {historyItems.map((item) => (
                  <li key={item.id} className="history-item">
                    <div className="history-item-meta">
                      <span className="history-pair">
                        {(normalizeLanguageCode(item.sourceLang, true) ===
                        "auto"
                          ? "Auto Detect"
                          : getLanguageOption(item.sourceLang).name)}{" "}
                        → {getLanguageOption(item.targetLang).name} ·{" "}
                        {item.tone}
                      </span>
                      <span className="history-time">
                        {new Date(item.timestampMs).toLocaleString()}
                      </span>
                    </div>
                    <p className="history-source">{item.sourceText}</p>
                    <div className="history-target-row">
                      <p className="history-target">{item.translatedText}</p>
                      <div className="history-actions">
                        <button
                          type="button"
                          className="btn-ghost btn-sm"
                          onClick={() => {
                            void handleCopyHistoryField(
                              item.id,
                              "source",
                              item.sourceText
                            );
                          }}
                        >
                          {copiedHistoryKey === `${item.id}:source`
                            ? "Copied"
                            : "Copy Source"}
                        </button>
                        <button
                          type="button"
                          className="btn-secondary btn-sm"
                          onClick={() => {
                            void handleCopyHistoryField(
                              item.id,
                              "target",
                              item.translatedText
                            );
                          }}
                        >
                          {copiedHistoryKey === `${item.id}:target`
                            ? "Copied"
                            : "Copy Translation"}
                        </button>
                      </div>
                    </div>
                  </li>
                ))}
              </ul>
            )}
          </section>
        )}

        {activeTab === "permissions" && (
          <section className="settings-section" aria-label="Permissions">
            <div className="section-header-row">
              <div>
                <h2 className="section-heading">OS Permissions</h2>
                <p className="section-desc">
                  QuickTranslate restores focus and sends a paste keystroke (
                  <kbd>Ctrl+V</kbd> / <kbd>Cmd+V</kbd>) when you press Enter.
                </p>
              </div>
              {permissions && (
                <span
                  className={`status-pill ${
                    permissions.accessibilityGranted ? "status-ok" : "status-none"
                  }`}
                >
                  {permissions.accessibilityGranted
                    ? "Permission Granted"
                    : "Permission Required"}
                </span>
              )}
            </div>

            {permissions?.platform === "macos" && (
              <div className="permission-card">
                <h3 className="subsection-heading">
                  macOS Accessibility Permission
                </h3>
                <p className="section-desc">
                  macOS requires Accessibility permission so QuickTranslate can
                  paste your translation into other apps via{" "}
                  <code>Cmd+V</code>. Without it, translations stay safe in the
                  Floating Bar with a 1-click Copy button.
                </p>
                <ol className="onboarding-steps">
                  <li>
                    Click <strong>Open macOS Accessibility Settings</strong>{" "}
                    below.
                  </li>
                  <li>
                    Find <strong>QuickTranslate</strong> under{" "}
                    <em>Privacy &amp; Security → Accessibility</em> and enable
                    the toggle.
                  </li>
                  <li>
                    Return here and click <strong>Re-check Permission</strong>.
                  </li>
                </ol>
                <div className="button-row">
                  <button
                    type="button"
                    className="btn-primary"
                    onClick={() => {
                      void openAccessibilitySettings();
                    }}
                  >
                    Open macOS Accessibility Settings
                  </button>
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => {
                      void refreshPermissions();
                    }}
                  >
                    Re-check Permission
                  </button>
                </div>
              </div>
            )}

            {permissions?.platform === "windows" && (
              <div className="permission-card">
                <h3 className="subsection-heading">
                  Windows Administrator (UIPI) Behavior
                </h3>
                <p className="section-desc">
                  Windows User Interface Privilege Isolation (UIPI) prevents a
                  standard-user app from sending <code>Ctrl+V</code> keystrokes
                  into an elevated Administrator window (such as an Admin
                  Terminal or elevated IDE).
                </p>
                <p className="section-desc">
                  When an elevated target window is detected, QuickTranslate
                  automatically copies the translated text to your clipboard and
                  shows a notice so you can press <code>Ctrl+V</code> manually.
                </p>
                <div className="button-row">
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => {
                      void refreshPermissions();
                    }}
                  >
                    Re-check Permission
                  </button>
                </div>
              </div>
            )}

            {permissions &&
              permissions.platform !== "macos" &&
              permissions.platform !== "windows" && (
                <div className="permission-card">
                  <h3 className="subsection-heading">System Permissions</h3>
                  <p className="section-desc">
                    Platform: <strong>{permissions.platform}</strong>
                  </p>
                  <div className="button-row">
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => {
                        void refreshPermissions();
                      }}
                    >
                      Re-check Permission
                    </button>
                  </div>
                </div>
              )}
          </section>
        )}
      </main>
    </div>
  );
}
