import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BrandLogo } from "../../components/BrandLogo";
import { LanguagePicker } from "../../components/LanguagePicker";
import {
  formatUiString,
  getUiStrings,
  resolveUiLocale,
  UI_LANGUAGE_OPTIONS,
  type UiStrings,
} from "../../i18n";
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
  type AppSettings,
  type HistoryItem,
  type KeyStatus,
  type OsPermissionStatus,
  type ProviderKind,
  type Tone,
  type UiLanguage,
  type UiLocale,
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
const TOGGLE_SELECTION_PRESETS = [
  "CommandOrControl+Shift+E",
  "CommandOrControl+Alt+S",
  "CommandOrControl+'",
];

const SELECTION_SHORTCUT_COPY: Record<
  UiLocale,
  { label: string; hint: string }
> = {
  en: {
    label: "Selection Scan Toggle Shortcut (ON / OFF)",
    hint: "Toggles highlight-to-translate instantly and updates the bottom pill on the Menu Bar / Tray icon.",
  },
  vi: {
    label: "Phím tắt Bật / Tắt Quét dịch bôi đen",
    hint: "Bật/tắt nhanh chế độ bôi đen chuột để dịch và cập nhật ngay viên trạng thái tầng dưới trên Icon thanh Menu Bar / Khay hệ thống.",
  },
  "zh-CN": {
    label: "划词翻译开关快捷键 (ON / OFF)",
    hint: "一键切换鼠标划词翻译，并同步更新菜单栏/托盘图标下层状态指示。",
  },
  ja: {
    label: "マウス選択翻訳の切替ショートカット (ON / OFF)",
    hint: "選択テキスト翻訳を即座に切り替え、メニューバー/トレイアイコン下段の表示を更新します。",
  },
  ko: {
    label: "마우스 드래그 번역 전환 단축키 (ON / OFF)",
    hint: "드래그 번역을 즉시 켜거나 끄며 메뉴 막대/트레이 아이콘 하단 표시를 업데이트합니다.",
  },
  es: {
    label: "Atajo para activar/desactivar escaneo de selección",
    hint: "Alterna al instante la traducción al seleccionar texto y actualiza el indicador inferior del icono.",
  },
  fr: {
    label: "Raccourci d’activation de la traduction par sélection",
    hint: "Active/désactive instantanément la traduction au surlignage et met à jour l’indicateur inférieur de l’icône.",
  },
  pt: {
    label: "Atalho para ativar/desativar tradução por seleção",
    hint: "Alterna instantaneamente a tradução ao selecionar texto e atualiza o indicador inferior no ícone.",
  },
  ru: {
    label: "Горячая клавиша перевода выделением (ВКЛ / ВЫКЛ)",
    hint: "Мгновенно переключает перевод выделенного текста и обновляет нижний индикатор значка.",
  },
  id: {
    label: "Pintasan Aktif/Nonaktif Terjemahan Sorot Teks",
    hint: "Mengaktifkan/menonaktifkan terjemahan sorot mouse secara instan dan memperbarui indikator bawah ikon.",
  },
};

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

const OPENAI_COMPAT_PRESETS: Array<{
  label: string;
  baseUrl: string;
  model: string;
}> = [
  {
    label: "Ollama (Local / Tailscale)",
    baseUrl: "http://127.0.0.1:11434/api/chat",
    model: "qwen3.5:9b",
  },
  {
    label: "LM Studio",
    baseUrl: "http://127.0.0.1:1234/v1",
    model: "qwen3.5-9b",
  },
  {
    label: "OpenAI Cloud",
    baseUrl: "https://api.openai.com/v1",
    model: "gpt-4o-mini",
  },
];

function isLocalOrPrivateEndpointUrl(rawUrl: string): boolean {
  try {
    const parsed = new URL(rawUrl.trim());
    const host = parsed.hostname
      .replace(/^\[|\]$/g, "")
      .replace(/\.$/, "")
      .toLowerCase();
    if (
      host === "localhost" ||
      host === "::1" ||
      host === "host.docker.internal" ||
      host.endsWith(".localhost") ||
      host.endsWith(".local") ||
      host.endsWith(".ts.net")
    ) {
      return true;
    }
    const ipv4Match = /^(\d{1,3})\.(\d{1,3})\.(\d{1,3})\.(\d{1,3})$/.exec(host);
    if (ipv4Match) {
      const a = Number(ipv4Match[1]);
      const b = Number(ipv4Match[2]);
      if (a === 127 || a === 10) return true;
      if (a === 192 && b === 168) return true;
      if (a === 172 && b >= 16 && b <= 31) return true;
      if (a === 169 && b === 254) return true;
      if (a === 100 && b >= 64 && b <= 127) return true; // Tailscale CGNAT 100.64.0.0/10
    }
    if (host.startsWith("fc") || host.startsWith("fd") || host.startsWith("fe80:")) {
      return true;
    }
    return false;
  } catch {
    return false;
  }
}

function getKeyStatusBadge(
  status: KeyStatus | null,
  activeProvider: ProviderKind,
  openaiBaseUrl: string,
  t: UiStrings
): {
  label: string;
  toneClass: string;
} {
  if (activeProvider === "Offline") {
    return {
      label: t.settings.provider.statusBuiltinLocal,
      toneClass: "status-ok",
    };
  }
  if (activeProvider === "GoogleFree" || status?.source === "builtin") {
    return {
      label: t.settings.provider.statusBuiltinFree,
      toneClass: "status-ok",
    };
  }
  if (!status || !status.hasKey || status.source === "none") {
    if (
      activeProvider === "OpenAiCompat" &&
      isLocalOrPrivateEndpointUrl(openaiBaseUrl)
    ) {
      return {
        label: t.settings.provider.statusBuiltinLocal,
        toneClass: "status-ok",
      };
    }
    return { label: t.settings.provider.statusMissingKey, toneClass: "status-none" };
  }
  if (status.source === "keychain") {
    return { label: t.settings.provider.statusSavedKeychain, toneClass: "status-ok" };
  }
  return { label: t.settings.provider.statusUsingEnv, toneClass: "status-env" };
}

function formatMb(bytes: number): string {
  return (bytes / (1024 * 1024)).toFixed(0);
}

export function SettingsWindow() {
  const [activeTab, setActiveTab] = useState<SettingsTab>(getInitialSettingsTab);
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const lastSavedSettingsRef = useRef<AppSettings>(DEFAULT_SETTINGS);
  const settingsRef = useRef<AppSettings>(DEFAULT_SETTINGS);
  settingsRef.current = settings;

  const uiLocale = resolveUiLocale(settings.uiLanguage);
  const t = getUiStrings(settings.uiLanguage);

  useEffect(() => {
    document.documentElement.lang = uiLocale;
  }, [uiLocale]);

  const [keyStatus, setKeyStatus] = useState<KeyStatus | null>(null);
  const [apiKeyInput, setApiKeyInput] = useState("");
  const [isSavingKey, setIsSavingKey] = useState(false);

  const [isTesting, setIsTesting] = useState(false);
  const [testResult, setTestResult] = useState<string | null>(null);

  const [isRecordingHotkey, setIsRecordingHotkey] = useState(false);
  const [isRecordingToggleHotkey, setIsRecordingToggleHotkey] = useState(false);
  const [isRecordingSelectionHotkey, setIsRecordingSelectionHotkey] =
    useState(false);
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
        setStatusMessage(
          formatUiString(
            getUiStrings(settingsRef.current.uiLanguage).settings.offline
              .packDownloadedNotice,
            { id: progress.packId }
          )
        );
        void refreshOfflinePacks();
      } else if (progress.status === "error") {
        setErrorMessage(
          progress.errorMessage ??
            formatUiString(
              getUiStrings(settingsRef.current.uiLanguage).settings.offline
                .packDownloadError,
              { id: progress.packId }
            )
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
      setStatusMessage(
        getUiStrings(settingsRef.current.uiLanguage).settings.provider
          .savedNotice
      );
    } catch (err) {
      setErrorMessage(parseIpcError(err).message);
    } finally {
      setIsSavingSettings(false);
    }
  };

  const handleSaveApiKey = async () => {
    const trimmed = apiKeyInput.trim();
    if (!trimmed) {
      setErrorMessage(t.settings.provider.keyEmptyError);
      return;
    }
    setErrorMessage(null);
    setStatusMessage(null);
    setIsSavingKey(true);
    try {
      const status = await setApiKey(settings.activeProvider, trimmed);
      setKeyStatus(status);
      setApiKeyInput("");
      setStatusMessage(
        getUiStrings(settingsRef.current.uiLanguage).settings.provider
          .keySavedNotice
      );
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
      setStatusMessage(
        getUiStrings(settingsRef.current.uiLanguage).settings.provider
          .keyRemovedNotice
      );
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
            getUiStrings(settingsRef.current.uiLanguage).settings.provider
              .offlineNoPackError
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
          formatUiString(
            getUiStrings(settingsRef.current.uiLanguage).settings.provider
              .connectedNotice,
            {
              provider: "Offline",
              model: result.model ?? "onnx",
              ms: result.latencyMs,
            }
          )
        );
        return;
      }

      const result = await testProviderConnection(saved.activeProvider);
      setTestResult(
        formatUiString(
          getUiStrings(settingsRef.current.uiLanguage).settings.provider
            .connectedNotice,
          {
            provider: result.provider,
            model: result.model,
            ms: result.latencyMs,
          }
        )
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

  const handleSelectionHotkeyKeyDown = (
    e: React.KeyboardEvent<HTMLButtonElement>
  ) => {
    if (!isRecordingSelectionHotkey) {
      return;
    }
    e.preventDefault();
    e.stopPropagation();

    if (e.key === "Escape") {
      setIsRecordingSelectionHotkey(false);
      return;
    }

    const combo = formatAcceleratorFromKeyEvent(e);
    if (combo) {
      setSettings((prev) => ({ ...prev, toggleSelectionHotkey: combo }));
      setIsRecordingSelectionHotkey(false);
      setErrorMessage(null);
    }
  };

  const handleSaveBehaviorSettings = async () => {
    setErrorMessage(null);
    setStatusMessage(null);
    setIsSavingSettings(true);
    const previousHotkey = lastSavedSettingsRef.current.hotkey;
    const previousToggleHotkey = lastSavedSettingsRef.current.toggleModeHotkey;
    const previousSelectionHotkey =
      lastSavedSettingsRef.current.toggleSelectionHotkey;

    try {
      const saved = await saveSettings(settings);
      setSettings(saved);
      lastSavedSettingsRef.current = saved;
      setStatusMessage(
        formatUiString(
          getUiStrings(settingsRef.current.uiLanguage).settings.shortcuts
            .savedNotice,
          {}
        )
      );
    } catch (err) {
      const parsed = parseIpcError(err);
      setSettings((prev) => ({
        ...prev,
        hotkey: previousHotkey,
        toggleModeHotkey: previousToggleHotkey,
        toggleSelectionHotkey: previousSelectionHotkey,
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
          ? getUiStrings(settingsRef.current.uiLanguage).settings.history
              .enabledNotice
          : getUiStrings(settingsRef.current.uiLanguage).settings.history
              .disabledNotice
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
      setStatusMessage(
        getUiStrings(settingsRef.current.uiLanguage).settings.history
          .clearedNotice
      );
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
          ? getUiStrings(settingsRef.current.uiLanguage).settings.offline
              .fallbackEnabledNotice
          : getUiStrings(settingsRef.current.uiLanguage).settings.offline
              .fallbackDisabledNotice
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
      setStatusMessage(
        formatUiString(
          getUiStrings(settingsRef.current.uiLanguage).settings.offline
            .packDeletedNotice,
          { id: packId }
        )
      );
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

  const handleUiLanguageChange = async (nextUiLanguage: UiLanguage) => {
    setErrorMessage(null);
    setStatusMessage(null);
    const previousUiLanguage = settingsRef.current.uiLanguage;
    const updated: AppSettings = {
      ...settingsRef.current,
      uiLanguage: nextUiLanguage,
    };
    settingsRef.current = updated;
    setSettings(updated);
    try {
      const saved = await saveSettings(updated);
      settingsRef.current = saved;
      setSettings(saved);
      lastSavedSettingsRef.current = saved;
    } catch (err) {
      setSettings((prev) => ({ ...prev, uiLanguage: previousUiLanguage }));
      setErrorMessage(parseIpcError(err).message);
    }
  };

  const keyBadge = getKeyStatusBadge(
    keyStatus,
    settings.activeProvider,
    settings.openaiCompat.baseUrl,
    t
  );
  const isBuiltinNoKeyProvider =
    settings.activeProvider === "GoogleFree" ||
    settings.activeProvider === "Offline";

  return (
    <div className="settings-window">
      <aside className="settings-sidebar">
        <div className="settings-logo">
          <BrandLogo size={36} className="settings-logo-svg" />
          <div>
            <h1 className="settings-title">QuickTranslate</h1>
            <p className="settings-subtitle">{t.settings.sidebar.subtitle}</p>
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
            {t.settings.sidebar.tabs.provider}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "shortcuts"}
            className={`settings-tab ${activeTab === "shortcuts" ? "is-active" : ""}`}
            onClick={() => handleTabChange("shortcuts")}
          >
            {t.settings.sidebar.tabs.shortcuts}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "offline"}
            className={`settings-tab ${activeTab === "offline" ? "is-active" : ""}`}
            onClick={() => handleTabChange("offline")}
          >
            {t.settings.sidebar.tabs.offline}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "history"}
            className={`settings-tab ${activeTab === "history" ? "is-active" : ""}`}
            onClick={() => handleTabChange("history")}
          >
            {t.settings.sidebar.tabs.history}
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={activeTab === "permissions"}
            className={`settings-tab ${activeTab === "permissions" ? "is-active" : ""}`}
            onClick={() => handleTabChange("permissions")}
          >
            {t.settings.sidebar.tabs.permissions}
          </button>
        </nav>

        <div className="settings-ui-lang-box">
          <label className="settings-ui-lang-label" htmlFor="ui-language-select">
            <span aria-hidden="true">🌐</span>{" "}
            <span>{t.settings.sidebar.uiLanguage}</span>
          </label>
          <select
            id="ui-language-select"
            aria-label="UI language"
            className="settings-ui-lang-select"
            value={settings.uiLanguage}
            onChange={(e) => {
              void handleUiLanguageChange(e.target.value as UiLanguage);
            }}
          >
            {UI_LANGUAGE_OPTIONS.map((opt) => (
              <option key={opt.code} value={opt.code}>
                {opt.label}
              </option>
            ))}
          </select>
        </div>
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
            <h2 className="section-heading">{t.settings.provider.heading}</h2>
            <p className="section-desc">{t.settings.provider.desc}</p>

            <div className="provider-cards provider-cards-3" role="radiogroup" aria-label="Active provider">
              <button
                type="button"
                role="radio"
                aria-checked={settings.activeProvider === "GoogleFree"}
                className={`provider-card ${settings.activeProvider === "GoogleFree" ? "is-selected" : ""}`}
                onClick={() => handleProviderSelect("GoogleFree")}
              >
                <span className="provider-card-title">
                  {t.settings.provider.cards.GoogleFree.title}
                </span>
                <span className="provider-card-sub">
                  {t.settings.provider.cards.GoogleFree.sub}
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
                  {t.settings.provider.cards.Gemini.title}
                </span>
                <span className="provider-card-sub">
                  {t.settings.provider.cards.Gemini.sub}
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
                  {t.settings.provider.cards.OpenAiCompat.title}
                </span>
                <span className="provider-card-sub">
                  {t.settings.provider.cards.OpenAiCompat.sub}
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
                  {t.settings.provider.cards.Offline.title}
                </span>
                <span className="provider-card-sub">
                  {t.settings.provider.cards.Offline.sub}
                </span>
              </button>
            </div>

            {settings.activeProvider === "GoogleFree" ? (
              <div className="provider-builtin-note">
                {t.settings.provider.googleFreeNote}
              </div>
            ) : settings.activeProvider === "Offline" ? (
              <div className="provider-builtin-note offline-provider-note">
                <span>{t.settings.provider.offlineNote}</span>
                <button
                  type="button"
                  className="btn-secondary btn-sm"
                  onClick={() => handleTabChange("offline")}
                >
                  {t.settings.provider.manageOfflinePacks}
                </button>
              </div>
            ) : settings.activeProvider === "Gemini" ? (
              <div className="form-grid">
                <label className="form-field">
                  <span className="field-label">
                    {t.settings.provider.geminiModelLabel}
                  </span>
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
                  <span className="field-label">
                    {t.settings.provider.baseUrlLabel}
                  </span>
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
                    {t.settings.provider.baseUrlHint}
                  </span>
                </label>

                <label className="form-field">
                  <span className="field-label">
                    {t.settings.provider.modelLabel}
                  </span>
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
                    placeholder="qwen3.5:9b"
                  />
                </label>

                <div className="preset-row" aria-label="OpenAI-compatible presets">
                  <span className="field-hint">
                    {t.settings.shortcuts.quickPresetsLabel}
                  </span>
                  {OPENAI_COMPAT_PRESETS.map((preset) => (
                    <button
                      key={preset.label}
                      type="button"
                      className={`btn-secondary btn-sm ${
                        settings.openaiCompat.baseUrl === preset.baseUrl
                          ? "is-recording"
                          : ""
                      }`}
                      onClick={() =>
                        setSettings((prev) => ({
                          ...prev,
                          openaiCompat: {
                            baseUrl: preset.baseUrl,
                            model: preset.model,
                          },
                        }))
                      }
                    >
                      {preset.label}
                    </button>
                  ))}
                </div>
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
                {t.settings.provider.saveBtn}
              </button>
              <button
                type="button"
                className="btn-secondary"
                disabled={isTesting}
                onClick={() => {
                  void handleTestConnection();
                }}
              >
                {isTesting
                  ? t.settings.provider.testingBtn
                  : t.settings.provider.testBtn}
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
                <h3 className="subsection-heading">
                  {t.settings.provider.apiKeyHeading}
                </h3>
                <p className="field-hint">
                  {isBuiltinNoKeyProvider
                    ? t.settings.provider.apiKeyBuiltinHint
                    : t.settings.provider.apiKeyKeychainHint}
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
                  placeholder={t.settings.provider.apiKeyPlaceholder}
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
                  {t.settings.provider.saveKeyBtn}
                </button>
                <button
                  type="button"
                  className="btn-danger"
                  disabled={isSavingKey || !keyStatus?.hasKey}
                  onClick={() => {
                    void handleDeleteApiKey();
                  }}
                >
                  {t.settings.provider.removeKeyBtn}
                </button>
              </div>
            )}
          </section>
        )}

        {activeTab === "shortcuts" && (
          <section className="settings-section" aria-label="Shortcuts & Behavior">
            <h2 className="section-heading">{t.settings.shortcuts.heading}</h2>
            <p className="section-desc">{t.settings.shortcuts.desc}</p>

            <div className="form-grid">
              <label className="toggle-row toggle-row-highlight">
                <div>
                  <span className="field-label">
                    {t.settings.shortcuts.inputModeLabel}
                  </span>
                  <span className="field-hint">
                    {t.settings.shortcuts.inputModeDesc}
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
                  {t.settings.shortcuts.toggleShortcutLabel}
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
                      setIsRecordingSelectionHotkey(false);
                      setIsRecordingToggleHotkey((v) => !v);
                    }}
                    onBlur={() => setIsRecordingToggleHotkey(false)}
                    onKeyDown={handleToggleHotkeyKeyDown}
                  >
                    {isRecordingToggleHotkey
                      ? t.settings.shortcuts.stopRecordingBtn
                      : t.settings.shortcuts.recordShortcutBtn}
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
                    {t.common.reset}
                  </button>
                  <button
                    type="button"
                    className="btn-primary"
                    disabled={isSavingSettings}
                    onClick={() => {
                      void handleSaveBehaviorSettings();
                    }}
                  >
                    {t.settings.shortcuts.saveShortcutBtn}
                  </button>
                </div>
                <div className="preset-row" aria-label="Toggle shortcut presets">
                  <span className="field-hint">
                    {t.settings.shortcuts.quickPresetsLabel}
                  </span>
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
                  {t.settings.shortcuts.toggleShortcutHint}
                </span>
              </div>

              <div className="form-field">
                <span className="field-label">
                  {t.settings.shortcuts.globalHotkeyLabel}
                </span>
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
                    onClick={() => {
                      setIsRecordingToggleHotkey(false);
                      setIsRecordingSelectionHotkey(false);
                      setIsRecordingHotkey((v) => !v);
                    }}
                    onBlur={() => setIsRecordingHotkey(false)}
                    onKeyDown={handleHotkeyKeyDown}
                  >
                    {isRecordingHotkey
                      ? t.settings.shortcuts.pressKeysCancelHint
                      : t.settings.shortcuts.recordHotkeyBtn}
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
                    {t.common.reset}
                  </button>
                </div>
                <span className="field-hint">
                  {t.settings.shortcuts.globalHotkeyHint}
                </span>
              </div>

              <div className="two-col-grid">
                <div className="form-field">
                  <span className="field-label">
                    {t.settings.shortcuts.chatInputLangLabel}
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
                        ? t.common.autoDetect
                        : getLanguageOption(settings.sourceLang).name}
                    </span>
                    <span aria-hidden="true">▾</span>
                  </button>
                </div>

                <div className="form-field">
                  <span className="field-label">
                    {t.settings.shortcuts.chatOutputLangLabel}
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
                  uiLanguage={settings.uiLanguage}
                  onSelect={handleSettingsLangSelect}
                  onClose={() => setSettingsLangPicker(null)}
                />
              )}

              <div className="selection-settings-card">
                <h3 className="subsection-heading">
                  {t.settings.shortcuts.selectionCardHeading}
                </h3>
                <label className="toggle-row">
                  <div>
                    <span className="field-label">
                      {t.settings.shortcuts.selectionToggleLabel}
                    </span>
                    <span className="field-hint">
                      {t.settings.shortcuts.selectionToggleDesc}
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
                    {SELECTION_SHORTCUT_COPY[uiLocale].label}
                  </span>
                  <div className="hotkey-row">
                    <input
                      type="text"
                      aria-label="Toggle selection scan shortcut"
                      className="text-input"
                      value={settings.toggleSelectionHotkey}
                      onChange={(e) =>
                        setSettings((prev) => ({
                          ...prev,
                          toggleSelectionHotkey: e.target.value,
                        }))
                      }
                    />
                    <button
                      type="button"
                      aria-label="Record selection scan shortcut"
                      className={`btn-secondary ${isRecordingSelectionHotkey ? "is-recording" : ""}`}
                      onClick={() => {
                        setIsRecordingHotkey(false);
                        setIsRecordingToggleHotkey(false);
                        setIsRecordingSelectionHotkey((v) => !v);
                      }}
                      onBlur={() => setIsRecordingSelectionHotkey(false)}
                      onKeyDown={handleSelectionHotkeyKeyDown}
                    >
                      {isRecordingSelectionHotkey
                        ? t.settings.shortcuts.stopRecordingBtn
                        : t.settings.shortcuts.recordShortcutBtn}
                    </button>
                    <button
                      type="button"
                      className="btn-ghost"
                      onClick={() =>
                        setSettings((prev) => ({
                          ...prev,
                          toggleSelectionHotkey:
                            DEFAULT_SETTINGS.toggleSelectionHotkey,
                        }))
                      }
                    >
                      {t.common.reset}
                    </button>
                    <button
                      type="button"
                      aria-label="Save selection scan shortcut"
                      className="btn-primary"
                      disabled={isSavingSettings}
                      onClick={() => {
                        void handleSaveBehaviorSettings();
                      }}
                    >
                      {t.settings.shortcuts.saveShortcutBtn}
                    </button>
                  </div>
                  <div
                    className="preset-row"
                    aria-label="Selection scan shortcut presets"
                  >
                    <span className="field-hint">
                      {t.settings.shortcuts.quickPresetsLabel}
                    </span>
                    {TOGGLE_SELECTION_PRESETS.map((preset) => (
                      <button
                        key={preset}
                        type="button"
                        className={`btn-secondary btn-sm ${
                          settings.toggleSelectionHotkey === preset
                            ? "is-recording"
                            : ""
                        }`}
                        aria-label={`Set selection scan shortcut ${preset}`}
                        title={preset}
                        onClick={() =>
                          setSettings((prev) => ({
                            ...prev,
                            toggleSelectionHotkey: preset,
                          }))
                        }
                      >
                        {formatShortcutDisplay(preset)}
                      </button>
                    ))}
                  </div>
                  <span className="field-hint">
                    {SELECTION_SHORTCUT_COPY[uiLocale].hint}
                  </span>
                </div>

                <div className="form-field">
                  <span className="field-label">
                    {t.settings.shortcuts.selectionTargetLabel}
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
                    {formatUiString(t.settings.shortcuts.selectionTargetHint, {
                      typingTarget: getLanguageOption(settings.targetLang).name,
                    })}
                  </span>
                </div>
              </div>

              <label className="form-field">
                <span className="field-label">
                  {t.settings.shortcuts.defaultToneLabel}
                </span>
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
                      {t.common.tones[tone]}
                    </option>
                  ))}
                </select>
              </label>

              <label className="toggle-row">
                <div>
                  <span className="field-label">
                    {t.settings.shortcuts.livePreviewLabel}
                  </span>
                  <span className="field-hint">
                    {t.settings.shortcuts.livePreviewDesc}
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
                  <span className="field-label">
                    {t.settings.shortcuts.livePreviewDebounceLabel}
                  </span>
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
                  <span className="field-label">
                    {t.settings.shortcuts.launchAtLoginLabel}
                  </span>
                  <span className="field-hint">
                    {t.settings.shortcuts.launchAtLoginDesc}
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
                {t.settings.shortcuts.savePreferencesBtn}
              </button>
            </div>
          </section>
        )}

        {activeTab === "offline" && (
          <section className="settings-section" aria-label="Offline Languages">
            <div className="section-header-row">
              <div>
                <h2 className="section-heading">{t.settings.offline.heading}</h2>
                <p className="section-desc">{t.settings.offline.desc}</p>
              </div>
            </div>

            <label className="toggle-row toggle-row-highlight">
              <div>
                <span className="field-label">
                  {t.settings.offline.fallbackLabel}
                </span>
                <span className="field-hint">
                  {t.settings.offline.fallbackDesc}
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
                  {t.settings.offline.englishHubTitle}
                </span>
                <span className="field-hint">
                  {t.settings.offline.englishHubDesc}
                </span>
              </div>
              <span className="status-pill status-ok">
                {t.settings.offline.builtInReady}
              </span>
            </div>

            <div className="form-field">
              <input
                type="text"
                aria-label="Filter offline packs"
                className="text-input"
                placeholder={t.settings.offline.filterPlaceholder}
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
                            {t.settings.offline.popularBadge}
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
                          {t.common.cancel}
                        </button>
                      ) : isDownloaded ? (
                        <>
                          <span className="status-pill status-ok">
                            {t.settings.offline.downloadedBadge}
                          </span>
                          <button
                            type="button"
                            className="btn-danger btn-sm"
                            disabled={isBusy}
                            onClick={() => {
                              void handleDeletePack(pack.id);
                            }}
                          >
                            {t.settings.offline.deleteBtn}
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
                          {t.settings.offline.downloadBtn}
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
                <h2 className="section-heading">{t.settings.history.heading}</h2>
                <p className="section-desc">{t.settings.history.desc}</p>
              </div>
              <button
                type="button"
                className="btn-danger"
                onClick={() => {
                  void handleClearHistory();
                }}
              >
                {t.settings.history.clearBtn}
              </button>
            </div>

            <label className="toggle-row">
              <div>
                <span className="field-label">
                  {t.settings.history.optInLabel}
                </span>
                <span className="field-hint">
                  {t.settings.history.optInDesc}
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
              <div className="empty-state">{t.settings.history.offEmpty}</div>
            ) : historyItems.length === 0 ? (
              <div className="empty-state">{t.settings.history.onEmpty}</div>
            ) : (
              <ul className="history-list">
                {historyItems.map((item) => (
                  <li key={item.id} className="history-item">
                    <div className="history-item-meta">
                      <span className="history-pair">
                        {(normalizeLanguageCode(item.sourceLang, true) ===
                        "auto"
                          ? t.common.autoDetect
                          : getLanguageOption(item.sourceLang).name)}{" "}
                        → {getLanguageOption(item.targetLang).name} ·{" "}
                        {t.common.tones[item.tone] ?? item.tone}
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
                            ? t.common.copied
                            : t.settings.history.copySourceBtn}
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
                            ? t.common.copied
                            : t.settings.history.copyTranslationBtn}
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
                <h2 className="section-heading">
                  {t.settings.permissions.heading}
                </h2>
                <p className="section-desc">{t.settings.permissions.desc}</p>
              </div>
              {permissions && (
                <span
                  className={`status-pill ${
                    permissions.accessibilityGranted ? "status-ok" : "status-none"
                  }`}
                >
                  {permissions.accessibilityGranted
                    ? t.settings.permissions.grantedBadge
                    : t.settings.permissions.requiredBadge}
                </span>
              )}
            </div>

            {permissions?.platform === "macos" && (
              <div className="permission-card">
                <h3 className="subsection-heading">
                  {t.settings.permissions.macHeading}
                </h3>
                <p className="section-desc">{t.settings.permissions.macDesc}</p>
                <ol className="onboarding-steps">
                  <li>{t.settings.permissions.macStep1}</li>
                  <li>{t.settings.permissions.macStep2}</li>
                  <li>{t.settings.permissions.macStep3}</li>
                </ol>
                <div className="button-row">
                  <button
                    type="button"
                    className="btn-primary"
                    onClick={() => {
                      void openAccessibilitySettings();
                    }}
                  >
                    {t.settings.permissions.openMacSettingsBtn}
                  </button>
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => {
                      void refreshPermissions();
                    }}
                  >
                    {t.settings.permissions.recheckBtn}
                  </button>
                </div>
              </div>
            )}

            {permissions?.platform === "windows" && (
              <div className="permission-card">
                <h3 className="subsection-heading">
                  {t.settings.permissions.winHeading}
                </h3>
                <p className="section-desc">{t.settings.permissions.winDesc1}</p>
                <p className="section-desc">{t.settings.permissions.winDesc2}</p>
                <div className="button-row">
                  <button
                    type="button"
                    className="btn-secondary"
                    onClick={() => {
                      void refreshPermissions();
                    }}
                  >
                    {t.settings.permissions.recheckBtn}
                  </button>
                </div>
              </div>
            )}

            {permissions &&
              permissions.platform !== "macos" &&
              permissions.platform !== "windows" && (
                <div className="permission-card">
                  <h3 className="subsection-heading">
                    {t.settings.permissions.otherHeading}
                  </h3>
                  <p className="section-desc">
                    {t.settings.permissions.platformLabel}{" "}
                    <strong>{permissions.platform}</strong>
                  </p>
                  <div className="button-row">
                    <button
                      type="button"
                      className="btn-secondary"
                      onClick={() => {
                        void refreshPermissions();
                      }}
                    >
                      {t.settings.permissions.recheckBtn}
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
