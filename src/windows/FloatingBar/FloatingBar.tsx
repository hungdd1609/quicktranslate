import { useCallback, useEffect, useRef, useState } from "react";
import { BrandLogo } from "../../components/BrandLogo";
import { LanguagePicker } from "../../components/LanguagePicker";
import { formatUiString, getUiStrings, resolveUiLocale } from "../../i18n";
import { useImeSafeInput } from "../../hooks/useImeSafeInput";
import {
  cancelSession,
  commitTranslation,
  copyTextToClipboard,
  formatShortcutDisplay,
  getSettings,
  isAuthErrorCode,
  isNetworkOrTimeoutError,
  listOfflinePacks,
  onAppendCapturedText,
  onBarMoved,
  onOfflineDownloadProgress,
  onOfflinePacksChanged,
  onSessionOpened,
  onSettingsChanged,
  openAccessibilitySettings,
  openSettingsWindow,
  parseIpcError,
  saveBarPosition,
  saveSettings,
  setAutoIntercept,
  setFloatingBarExpanded,
  translatePreview,
} from "../../lib/ipc";
import {
  getLanguageOption,
  normalizeLanguageCode,
  pushRecentLanguage,
} from "../../lib/languages";
import { resolveOfflineRoute } from "../../lib/offlineCatalog";
import { translateOffline } from "../../lib/offlineEngine";
import {
  DEFAULT_SETTINGS,
  type AppSettings,
  type IpcErrorPayload,
  type SessionOpenedPayload,
  type SourceLanguage,
  type TargetLanguage,
  type Tone,
  type TranslatePreviewRequest,
  type TranslateResult,
} from "../../lib/types";

const TONES: Tone[] = ["Neutral", "Formal", "Casual"];

function makeTranslationKey(
  text: string,
  sourceLang: SourceLanguage,
  targetLang: TargetLanguage,
  tone: Tone
): string {
  return `${sourceLang}:${targetLang}:${tone}:${text}`;
}

function countUnicodeChars(text: string): number {
  return Array.from(text).length;
}

export function FloatingBar() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [sourceText, setSourceText] = useState("");
  const [translatedText, setTranslatedText] = useState("");
  const [isPreviewManuallyEdited, setIsPreviewManuallyEdited] = useState(false);
  const [lastTranslatedKey, setLastTranslatedKey] = useState("");
  const [latencyMs, setLatencyMs] = useState<number | null>(null);
  const [isTranslating, setIsTranslating] = useState(false);
  const [isCommitting, setIsCommitting] = useState(false);
  const [error, setError] = useState<IpcErrorPayload | null>(null);
  const [warning, setWarning] = useState<string | null>(null);
  const [copiedNotice, setCopiedNotice] = useState(false);
  const [offCopiedNotice, setOffCopiedNotice] = useState(false);
  const [usedOfflineFallback, setUsedOfflineFallback] = useState(false);
  const [activeLangPicker, setActiveLangPicker] = useState<
    "source" | "target" | null
  >(null);

  const sourceInputRef = useRef<HTMLTextAreaElement | null>(null);
  const previewSeqRef = useRef(0);
  const moveSaveTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const isUserDraggingRef = useRef(false);
  const dragWindowTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const downloadedPackIdsRef = useRef<Set<string>>(new Set());
  const scheduleDebouncedRef = useRef<
    (nextValue: string, enabledOverride?: boolean, delayOverrideMs?: number) => void
  >(() => {});
  const cancelDebounceRef = useRef<() => void>(() => {});

  const settingsRef = useRef(settings);
  settingsRef.current = settings;

  const uiLocale = resolveUiLocale(settings.uiLanguage);
  const t = getUiStrings(settings.uiLanguage);

  useEffect(() => {
    document.documentElement.lang = uiLocale;
  }, [uiLocale]);

  const sourceTextRef = useRef(sourceText);
  sourceTextRef.current = sourceText;

  const refreshDownloadedPacks = useCallback(async () => {
    try {
      const packs = await listOfflinePacks();
      downloadedPackIdsRef.current = new Set(
        packs.filter((p) => p.downloaded).map((p) => p.id)
      );
    } catch {
      // Keep previous pack cache if query fails
    }
  }, []);

  const performTranslation = useCallback(
    async (
      req: TranslatePreviewRequest,
      currentSettings: AppSettings
    ): Promise<TranslateResult> => {
      if (currentSettings.activeProvider === "Offline") {
        return translateOffline(req, downloadedPackIdsRef.current, false);
      }

      try {
        return await translatePreview(req);
      } catch (err) {
        const parsed = parseIpcError(err);
        const normSource = normalizeLanguageCode(req.sourceLang, true);
        const normTarget = normalizeLanguageCode(req.targetLang, false);
        const canFallback =
          currentSettings.offlineFallbackEnabled &&
          isNetworkOrTimeoutError(parsed.code) &&
          resolveOfflineRoute(
            normSource,
            normTarget,
            req.text,
            downloadedPackIdsRef.current
          ) !== null;

        if (canFallback) {
          return translateOffline(req, downloadedPackIdsRef.current, true);
        }
        throw err;
      }
    },
    []
  );

  const runPreview = useCallback(
    async (
      text: string,
      sourceLang: SourceLanguage,
      targetLang: TargetLanguage,
      tone: Tone
    ) => {
      const trimmed = text.trim();
      if (!trimmed) {
        setTranslatedText("");
        setLatencyMs(null);
        setLastTranslatedKey("");
        setUsedOfflineFallback(false);
        return;
      }

      const charCount = countUnicodeChars(text);
      if (charCount > settingsRef.current.maxInputChars) {
        setError({
          code: "INPUT_TOO_LONG",
          message: `Input exceeds ${settingsRef.current.maxInputChars} characters (${charCount} / ${settingsRef.current.maxInputChars}).`,
        });
        return;
      }

      const seq = ++previewSeqRef.current;
      setIsTranslating(true);
      setError(null);
      setUsedOfflineFallback(false);

      try {
        const result = await performTranslation(
          {
            text,
            sourceLang,
            targetLang,
            tone,
          },
          settingsRef.current
        );
        if (seq !== previewSeqRef.current) {
          return;
        }
        setTranslatedText(result.translatedText);
        setLatencyMs(result.latencyMs);
        setUsedOfflineFallback(Boolean(result.usedOfflineFallback));
        setLastTranslatedKey(
          makeTranslationKey(text, sourceLang, targetLang, tone)
        );
        setIsPreviewManuallyEdited(false);
      } catch (err) {
        if (seq !== previewSeqRef.current) {
          return;
        }
        const parsed = parseIpcError(err);
        if (parsed.code.toLowerCase().includes("cancel")) {
          return;
        }
        setError(parsed);
      } finally {
        if (seq === previewSeqRef.current) {
          setIsTranslating(false);
        }
      }
    },
    [performTranslation]
  );

  useEffect(() => {
    let mounted = true;
    void getSettings()
      .then((loaded) => {
        if (mounted) {
          setSettings(loaded);
        }
      })
      .catch((err) => {
        if (mounted) {
          setError(parseIpcError(err));
        }
      });

    void refreshDownloadedPacks();

    let unlistenSession: (() => void) | undefined;
    let unlistenAppend: (() => void) | undefined;
    let unlistenSettings: (() => void) | undefined;
    let unlistenMove: (() => void) | undefined;
    let unlistenPacks: (() => void) | undefined;
    let unlistenProgress: (() => void) | undefined;

    void onSessionOpened((payload) => {
      const raw = payload as SessionOpenedPayload | AppSettings;
      const fresh = "settings" in raw ? raw.settings : raw;
      const initialText = "settings" in raw ? (raw.initialText ?? "") : "";

      previewSeqRef.current += 1;
      cancelDebounceRef.current();
      isUserDraggingRef.current = false;
      if (dragWindowTimerRef.current !== null) {
        clearTimeout(dragWindowTimerRef.current);
        dragWindowTimerRef.current = null;
      }
      settingsRef.current = fresh;
      sourceTextRef.current = initialText;
      setSettings(fresh);
      setSourceText(initialText);
      setTranslatedText("");
      setIsPreviewManuallyEdited(false);
      setLastTranslatedKey("");
      setLatencyMs(null);
      setError(null);
      setWarning(null);
      setOffCopiedNotice(false);
      setUsedOfflineFallback(false);
      setActiveLangPicker(null);
      void setFloatingBarExpanded(false);
      setIsTranslating(false);
      setIsCommitting(false);

      requestAnimationFrame(() => {
        const el = sourceInputRef.current;
        if (el) {
          el.focus();
          if (initialText.length > 0) {
            el.setSelectionRange(initialText.length, initialText.length);
          }
        }
      });

      if (
        initialText.trim().length > 0 &&
        countUnicodeChars(initialText) <= fresh.maxInputChars
      ) {
        scheduleDebouncedRef.current(
          initialText,
          fresh.livePreviewEnabled,
          fresh.livePreviewDebounceMs
        );
      }
    }).then((fn) => {
      unlistenSession = fn;
    });

    void onAppendCapturedText((chunk) => {
      if (!chunk) {
        return;
      }
      const nextText = sourceTextRef.current + chunk;
      sourceTextRef.current = nextText;
      setSourceText(nextText);
      setIsPreviewManuallyEdited(false);
      setWarning(null);
      setOffCopiedNotice(false);

      const nextCount = countUnicodeChars(nextText);
      if (nextCount > settingsRef.current.maxInputChars) {
        setError({
          code: "INPUT_TOO_LONG",
          message: `Input exceeds ${settingsRef.current.maxInputChars} characters (${nextCount} / ${settingsRef.current.maxInputChars}).`,
        });
      } else {
        setError(null);
        if (nextText.trim().length > 0) {
          scheduleDebouncedRef.current(nextText);
        }
      }

      requestAnimationFrame(() => {
        const el = sourceInputRef.current;
        if (el) {
          el.setSelectionRange(nextText.length, nextText.length);
        }
      });
    }).then((fn) => {
      unlistenAppend = fn;
    });

    void onSettingsChanged((fresh) => {
      const prev = settingsRef.current;
      setSettings(fresh);
      const langOrToneChanged =
        prev.sourceLang !== fresh.sourceLang ||
        prev.targetLang !== fresh.targetLang ||
        prev.tone !== fresh.tone;
      if (langOrToneChanged) {
        setIsPreviewManuallyEdited(false);
        setLastTranslatedKey("");
        if (!fresh.livePreviewEnabled) {
          setTranslatedText("");
          setLatencyMs(null);
        } else if (
          sourceTextRef.current.trim().length > 0 &&
          countUnicodeChars(sourceTextRef.current) <= fresh.maxInputChars
        ) {
          void runPreview(
            sourceTextRef.current,
            fresh.sourceLang,
            fresh.targetLang,
            fresh.tone
          );
        }
      }
    }).then((fn) => {
      unlistenSettings = fn;
    });

    void onBarMoved((pos) => {
      if (!isUserDraggingRef.current) {
        return;
      }
      if (moveSaveTimerRef.current !== null) {
        clearTimeout(moveSaveTimerRef.current);
      }
      moveSaveTimerRef.current = setTimeout(() => {
        moveSaveTimerRef.current = null;
        void saveBarPosition(pos).catch(() => {
          // Non-critical position save failure
        });
      }, 250);
    }).then((fn) => {
      unlistenMove = fn;
    });

    void onOfflinePacksChanged(() => {
      void refreshDownloadedPacks();
    }).then((fn) => {
      unlistenPacks = fn;
    });

    void onOfflineDownloadProgress((progress) => {
      if (progress.status === "completed") {
        void refreshDownloadedPacks();
      }
    }).then((fn) => {
      unlistenProgress = fn;
    });

    return () => {
      mounted = false;
      unlistenSession?.();
      unlistenAppend?.();
      unlistenSettings?.();
      unlistenMove?.();
      unlistenPacks?.();
      unlistenProgress?.();
      if (moveSaveTimerRef.current !== null) {
        clearTimeout(moveSaveTimerRef.current);
      }
      if (copyTimerRef.current !== null) {
        clearTimeout(copyTimerRef.current);
      }
      if (dragWindowTimerRef.current !== null) {
        clearTimeout(dragWindowTimerRef.current);
      }
    };
  }, [refreshDownloadedPacks, runPreview]);

  const handleQuickClear = useCallback(() => {
    previewSeqRef.current += 1;
    cancelDebounceRef.current();
    sourceTextRef.current = "";
    setSourceText("");
    setTranslatedText("");
    setIsPreviewManuallyEdited(false);
    setLastTranslatedKey("");
    setLatencyMs(null);
    setError(null);
    setWarning(null);
    setOffCopiedNotice(false);
    setUsedOfflineFallback(false);
    setIsTranslating(false);
    requestAnimationFrame(() => {
      sourceInputRef.current?.focus();
    });
  }, []);

  const handleCancel = useCallback(async () => {
    previewSeqRef.current += 1;
    setIsTranslating(false);
    setActiveLangPicker(null);
    void setFloatingBarExpanded(false);
    try {
      await cancelSession();
    } catch {
      // Closing session should remain resilient
    }
  }, []);

  const handleEscapeKey = useCallback(async () => {
    if (!settingsRef.current.autoInterceptEnabled) {
      handleQuickClear();
      return;
    }
    await handleCancel();
  }, [handleCancel, handleQuickClear]);

  const handleCommit = useCallback(async () => {
    if (isCommitting) {
      return;
    }

    const currentText = sourceText;
    if (!currentText.trim()) {
      return;
    }

    const currentCharCount = countUnicodeChars(currentText);
    if (currentCharCount > settings.maxInputChars) {
      setError({
        code: "INPUT_TOO_LONG",
        message: formatUiString(
          getUiStrings(settings.uiLanguage).floatingBar.inputTooLong,
          { current: currentCharCount, max: settings.maxInputChars }
        ),
      });
      return;
    }

    setError(null);
    setWarning(null);
    setIsCommitting(true);

    try {
      const currentKey = makeTranslationKey(
        currentText,
        settings.sourceLang,
        settings.targetLang,
        settings.tone
      );

      let textToCommit = translatedText;
      const needsFreshTranslation =
        !textToCommit.trim() ||
        (!isPreviewManuallyEdited && lastTranslatedKey !== currentKey);

      if (needsFreshTranslation) {
        const seq = ++previewSeqRef.current;
        setIsTranslating(true);
        try {
          const result = await performTranslation(
            {
              text: currentText,
              sourceLang: settings.sourceLang,
              targetLang: settings.targetLang,
              tone: settings.tone,
            },
            settings
          );
          if (seq === previewSeqRef.current) {
            textToCommit = result.translatedText;
            setTranslatedText(result.translatedText);
            setLatencyMs(result.latencyMs);
            setUsedOfflineFallback(Boolean(result.usedOfflineFallback));
            setLastTranslatedKey(currentKey);
          } else {
            textToCommit = result.translatedText;
          }
        } finally {
          setIsTranslating(false);
        }
      }

      const outcome = await commitTranslation({
        sourceText: currentText,
        translatedText: textToCommit,
        sourceLang: settings.sourceLang,
        targetLang: settings.targetLang,
        tone: settings.tone,
      });

      if (!settings.autoInterceptEnabled) {
        await copyTextToClipboard(textToCommit);
        setOffCopiedNotice(true);
      } else if (outcome.warningMessage) {
        setWarning(outcome.warningMessage);
      } else if (outcome.pasted) {
        setSourceText("");
        setTranslatedText("");
        setIsPreviewManuallyEdited(false);
        setLastTranslatedKey("");
        setLatencyMs(null);
        setError(null);
        setWarning(null);
        setUsedOfflineFallback(false);
        setActiveLangPicker(null);
        void setFloatingBarExpanded(false);
      } else if (outcome.copiedFallback) {
        setWarning(
          getUiStrings(settings.uiLanguage).floatingBar.clipboardFallbackWarning
        );
      }
    } catch (err) {
      setError(parseIpcError(err));
    } finally {
      setIsCommitting(false);
    }
  }, [
    isCommitting,
    isPreviewManuallyEdited,
    lastTranslatedKey,
    performTranslation,
    settings,
    sourceText,
    translatedText,
  ]);

  const handleSourceValueChange = useCallback(
    (nextValue: string) => {
      setSourceText(nextValue);
      setIsPreviewManuallyEdited(false);
      setWarning(null);
      setOffCopiedNotice(false);

      const nextCharCount = countUnicodeChars(nextValue);
      if (nextCharCount > settingsRef.current.maxInputChars) {
        setError({
          code: "INPUT_TOO_LONG",
          message: formatUiString(
            getUiStrings(settingsRef.current.uiLanguage).floatingBar
              .inputTooLong,
            {
              current: nextCharCount,
              max: settingsRef.current.maxInputChars,
            }
          ),
        });
      } else {
        setError(null);
      }

      if (!nextValue.trim()) {
        previewSeqRef.current += 1;
        setTranslatedText("");
        setLatencyMs(null);
        setLastTranslatedKey("");
        setUsedOfflineFallback(false);
        setIsTranslating(false);
      }
    },
    []
  );

  const handleDebouncedSourceChange = useCallback(
    (nextValue: string) => {
      if (!nextValue.trim()) {
        return;
      }
      const current = settingsRef.current;
      void runPreview(
        nextValue,
        current.sourceLang,
        current.targetLang,
        current.tone
      );
    },
    [runPreview]
  );

  const ime = useImeSafeInput({
    value: sourceText,
    onValueChange: handleSourceValueChange,
    onDebouncedChange: handleDebouncedSourceChange,
    onCommit: () => {
      void handleCommit();
    },
    onCancel: () => {
      void handleEscapeKey();
    },
    livePreviewEnabled: settings.livePreviewEnabled,
    debounceMs: settings.livePreviewDebounceMs,
  });

  scheduleDebouncedRef.current = ime.scheduleDebounced;
  cancelDebounceRef.current = ime.cancelPendingDebounce;

  const persistAndRefreshPreview = useCallback(
    async (nextSettings: AppSettings) => {
      setSettings(nextSettings);
      setIsPreviewManuallyEdited(false);
      setLastTranslatedKey("");
      try {
        const saved = await saveSettings(nextSettings);
        setSettings(saved);
      } catch (err) {
        setError(parseIpcError(err));
        return;
      }

      if (!nextSettings.livePreviewEnabled) {
        ime.cancelPendingDebounce();
        setTranslatedText("");
        setLatencyMs(null);
        return;
      }

      if (
        sourceTextRef.current.trim().length > 0 &&
        countUnicodeChars(sourceTextRef.current) <= nextSettings.maxInputChars
      ) {
        ime.cancelPendingDebounce();
        void runPreview(
          sourceTextRef.current,
          nextSettings.sourceLang,
          nextSettings.targetLang,
          nextSettings.tone
        );
      }
    },
    [ime, runPreview]
  );

  const markUserDragStart = useCallback((e: React.SyntheticEvent<HTMLElement>) => {
    const targetTag = (e.target as HTMLElement | null)?.tagName;
    if (
      targetTag === "BUTTON" ||
      targetTag === "SELECT" ||
      targetTag === "OPTION" ||
      targetTag === "INPUT" ||
      targetTag === "TEXTAREA"
    ) {
      return;
    }
    isUserDraggingRef.current = true;
    if (dragWindowTimerRef.current !== null) {
      clearTimeout(dragWindowTimerRef.current);
    }
    dragWindowTimerRef.current = setTimeout(() => {
      isUserDraggingRef.current = false;
      dragWindowTimerRef.current = null;
    }, 1500);
  }, []);

  const openLangPicker = useCallback((next: "source" | "target" | null) => {
    setActiveLangPicker(next);
    void setFloatingBarExpanded(next !== null);
  }, []);

  const handlePickerSelect = (pickedCode: string) => {
    const mode = activeLangPicker;
    if (!mode) {
      return;
    }

    const curSource = normalizeLanguageCode(settings.sourceLang, true);
    const curTarget = normalizeLanguageCode(settings.targetLang, false);
    const recentBase =
      settings.recentLanguages ?? DEFAULT_SETTINGS.recentLanguages;

    let nextSource = curSource;
    let nextTarget = curTarget;
    let nextRecent = recentBase;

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

    openLangPicker(null);
    requestAnimationFrame(() => {
      sourceInputRef.current?.focus();
    });

    void persistAndRefreshPreview({
      ...settings,
      sourceLang: nextSource,
      targetLang: nextTarget,
      recentLanguages: nextRecent,
    });
  };

  const handleSwapLanguages = () => {
    const curSource = normalizeLanguageCode(settings.sourceLang, true);
    const curTarget = normalizeLanguageCode(settings.targetLang, false);
    const nextSource: SourceLanguage = curTarget;
    const nextTarget: TargetLanguage =
      curSource === "auto"
        ? curTarget === "vi"
          ? "en"
          : "vi"
        : curSource;

    void persistAndRefreshPreview({
      ...settings,
      sourceLang: nextSource,
      targetLang: nextTarget,
    });
  };

  const handleToneChange = (tone: Tone) => {
    if (tone === settings.tone) {
      return;
    }
    void persistAndRefreshPreview({
      ...settings,
      tone,
    });
  };

  const handleCopyPreview = async () => {
    const ok = await copyTextToClipboard(translatedText);
    if (ok) {
      setCopiedNotice(true);
      if (copyTimerRef.current !== null) {
        clearTimeout(copyTimerRef.current);
      }
      copyTimerRef.current = setTimeout(() => {
        setCopiedNotice(false);
        copyTimerRef.current = null;
      }, 1500);
    }
  };

  const handleToggleAutoIntercept = async () => {
    const nextEnabled = !settings.autoInterceptEnabled;
    setError(null);
    setOffCopiedNotice(false);
    setSettings((prev) => ({ ...prev, autoInterceptEnabled: nextEnabled }));
    try {
      const updated = await setAutoIntercept(nextEnabled);
      setSettings(updated);
    } catch (err) {
      setSettings((prev) => ({ ...prev, autoInterceptEnabled: !nextEnabled }));
      setError(parseIpcError(err));
    }
  };

  const handlePreviewKeyDown = (
    e: React.KeyboardEvent<HTMLTextAreaElement>
  ) => {
    if (e.nativeEvent.isComposing || e.keyCode === 229) {
      return;
    }
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      ime.cancelPendingDebounce();
      void handleCommit();
    } else if (e.key === "Escape") {
      e.preventDefault();
      ime.cancelPendingDebounce();
      void handleEscapeKey();
    }
  };

  const sourceCharCount = countUnicodeChars(sourceText);
  const isOverLimit = sourceCharCount > settings.maxInputChars;
  const showAccessibilityButton =
    Boolean(warning) && /accessibility/i.test(warning ?? "");
  const isAutoMode = settings.autoInterceptEnabled;
  const isDimmedTone =
    settings.activeProvider === "GoogleFree" ||
    settings.activeProvider === "Offline";
  const showDownloadOfflineBtn =
    Boolean(error) &&
    (error?.code === "OFFLINE_PACK_MISSING" ||
      isNetworkOrTimeoutError(error?.code ?? ""));
  const toggleModeShortcut = formatShortcutDisplay(
    settings.toggleModeHotkey || "CommandOrControl+;"
  );
  const normalizedSource = normalizeLanguageCode(settings.sourceLang, true);
  const normalizedTarget = normalizeLanguageCode(settings.targetLang, false);
  const sourceDisplayName =
    normalizedSource === "auto"
      ? t.common.autoDetect
      : getLanguageOption(normalizedSource).name;
  const targetDisplayName = getLanguageOption(normalizedTarget).name;

  return (
    <div className="floating-bar-root">
      <div className="floating-bar-shell">
        <header
          className="fb-header"
          data-tauri-drag-region
          onPointerDown={markUserDragStart}
          onMouseDown={markUserDragStart}
        >
          <div
            className="fb-brand-drag"
            data-tauri-drag-region
            title={t.floatingBar.dragTitle}
          >
            <BrandLogo size={18} variant="mark" className="fb-brand-icon" />
            <span className="fb-drag-dots" aria-hidden="true" data-tauri-drag-region>
              ⋮⋮
            </span>
          </div>

          <button
            type="button"
            className={`fb-mode-pill ${isAutoMode ? "is-on" : "is-off"}`}
            aria-label="Toggle auto input mode"
            aria-pressed={isAutoMode}
            title={formatUiString(
              isAutoMode
                ? t.floatingBar.modeOnTitle
                : t.floatingBar.modeOffTitle,
              { shortcut: toggleModeShortcut }
            )}
            onClick={() => {
              void handleToggleAutoIntercept();
            }}
          >
            <span className="fb-mode-dot" aria-hidden="true" />
            {formatUiString(
              isAutoMode
                ? t.floatingBar.modeOnLabel
                : t.floatingBar.modeOffLabel,
              { shortcut: toggleModeShortcut }
            )}
          </button>

          <div className="fb-lang-group">
            <button
              type="button"
              aria-label="Source language"
              aria-expanded={activeLangPicker === "source"}
              className={`fb-lang-trigger ${activeLangPicker === "source" ? "is-open" : ""}`}
              onClick={() =>
                openLangPicker(activeLangPicker === "source" ? null : "source")
              }
            >
              <span className="fb-lang-trigger-label">{sourceDisplayName}</span>
              <span className="fb-lang-chevron" aria-hidden="true">
                ▾
              </span>
            </button>

            <button
              type="button"
              className="fb-icon-btn fb-swap-btn"
              aria-label="Swap languages"
              title={t.floatingBar.swapTitle}
              onClick={handleSwapLanguages}
            >
              ⇄
            </button>

            <button
              type="button"
              aria-label="Target language"
              aria-expanded={activeLangPicker === "target"}
              className={`fb-lang-trigger ${activeLangPicker === "target" ? "is-open" : ""}`}
              onClick={() =>
                openLangPicker(activeLangPicker === "target" ? null : "target")
              }
            >
              <span className="fb-lang-trigger-label">{targetDisplayName}</span>
              <span className="fb-lang-chevron" aria-hidden="true">
                ▾
              </span>
            </button>
          </div>

          <div
            className={`fb-tone-group ${isDimmedTone ? "is-dimmed" : ""}`}
            role="group"
            aria-label="Tone"
            title={
              isDimmedTone ? t.floatingBar.toneDimmedTitle : undefined
            }
          >
            {TONES.map((tone) => (
              <button
                key={tone}
                type="button"
                className={`fb-tone-pill ${settings.tone === tone ? "is-active" : ""}`}
                aria-pressed={settings.tone === tone}
                onClick={() => handleToneChange(tone)}
              >
                {t.common.tones[tone]}
              </button>
            ))}
          </div>

          <div className="fb-header-end">
            <button
              type="button"
              className="fb-icon-btn"
              aria-label="Open settings"
              title={t.floatingBar.openSettingsTitle}
              onClick={() => {
                void openSettingsWindow();
              }}
            >
              <svg
                width="15"
                height="15"
                viewBox="0 0 24 24"
                fill="none"
                stroke="currentColor"
                strokeWidth="2"
                strokeLinecap="round"
                strokeLinejoin="round"
                aria-hidden="true"
              >
                <circle cx="12" cy="12" r="3" />
                <path d="M19.4 15a1.65 1.65 0 0 0 .33 1.82l.06.06a2 2 0 1 1-2.83 2.83l-.06-.06a1.65 1.65 0 0 0-1.82-.33 1.65 1.65 0 0 0-1 1.51V21a2 2 0 1 1-4 0v-.09a1.65 1.65 0 0 0-1-1.51 1.65 1.65 0 0 0-1.82.33l-.06.06a2 2 0 1 1-2.83-2.83l.06-.06a1.65 1.65 0 0 0 .33-1.82 1.65 1.65 0 0 0-1.51-1H3a2 2 0 1 1 0-4h.09a1.65 1.65 0 0 0 1.51-1 1.65 1.65 0 0 0-.33-1.82l-.06-.06a2 2 0 1 1 2.83-2.83l.06.06a1.65 1.65 0 0 0 1.82.33h.09a1.65 1.65 0 0 0 1-1.51V3a2 2 0 1 1 4 0v.09a1.65 1.65 0 0 0 1 1.51h.09a1.65 1.65 0 0 0 1.82-.33l.06-.06a2 2 0 1 1 2.83 2.83l-.06.06a1.65 1.65 0 0 0-.33 1.82v.09a1.65 1.65 0 0 0 1.51 1H21a2 2 0 1 1 0 4h-.09a1.65 1.65 0 0 0-1.51 1Z" />
              </svg>
            </button>

            <button
              type="button"
              className="fb-icon-btn fb-close-btn"
              aria-label="Close bar"
              title={t.floatingBar.closeTitle}
              onClick={() => {
                void handleCancel();
              }}
            >
              ×
            </button>
          </div>
        </header>

        {activeLangPicker !== null && (
          <LanguagePicker
            mode={activeLangPicker}
            selectedCode={
              activeLangPicker === "source"
                ? normalizedSource
                : normalizedTarget
            }
            recentCodes={
              settings.recentLanguages ?? DEFAULT_SETTINGS.recentLanguages
            }
            variant="compact"
            uiLanguage={settings.uiLanguage}
            onSelect={handlePickerSelect}
            onClose={() => {
              openLangPicker(null);
              requestAnimationFrame(() => {
                sourceInputRef.current?.focus();
              });
            }}
          />
        )}

        <div className={`fb-panes ${activeLangPicker !== null ? "is-hidden" : ""}`}>
          <div className="fb-pane">
            <textarea
              ref={sourceInputRef}
              autoFocus
              aria-label="Source text"
              className={`fb-textarea ${isOverLimit ? "is-invalid" : ""}`}
              placeholder={t.floatingBar.sourcePlaceholder}
              value={sourceText}
              onChange={ime.handleChange}
              onCompositionStart={ime.handleCompositionStart}
              onCompositionEnd={ime.handleCompositionEnd}
              onKeyDown={ime.handleKeyDown}
            />
            <div className="fb-pane-meta">
              <span
                className={`fb-char-count ${isOverLimit ? "is-over" : ""}`}
              >
                {sourceCharCount} / {settings.maxInputChars}
              </span>
              {ime.isComposing && (
                <span className="fb-badge fb-badge-muted">IME</span>
              )}
            </div>
          </div>

          <div className="fb-pane fb-pane-preview">
            <textarea
              aria-label="Translated preview"
              className="fb-textarea fb-textarea-preview"
              placeholder={
                settings.livePreviewEnabled
                  ? t.floatingBar.previewPlaceholderOn
                  : t.floatingBar.previewPlaceholderOff
              }
              value={translatedText}
              onChange={(e) => {
                setTranslatedText(e.target.value);
                setIsPreviewManuallyEdited(true);
              }}
              onKeyDown={handlePreviewKeyDown}
            />
            <div className="fb-pane-meta">
              <div className="fb-status-badges">
                {(isTranslating || isCommitting) && (
                  <span className="fb-badge fb-badge-loading" role="status">
                    <span className="fb-spinner" aria-hidden="true" />
                    {isCommitting
                      ? t.floatingBar.inserting
                      : t.floatingBar.translating}
                  </span>
                )}
                {!isTranslating && latencyMs !== null && (
                  <span className="fb-badge fb-badge-latency">
                    {latencyMs} ms
                  </span>
                )}
                {usedOfflineFallback && (
                  <span className="fb-badge fb-badge-offline">
                    {t.floatingBar.offlineFallback}
                  </span>
                )}
                {!usedOfflineFallback &&
                  settings.activeProvider === "Offline" &&
                  latencyMs !== null && (
                    <span className="fb-badge fb-badge-offline">
                      {t.floatingBar.offlineLocal}
                    </span>
                  )}
                {isPreviewManuallyEdited && (
                  <span className="fb-badge fb-badge-edited">
                    {t.floatingBar.edited}
                  </span>
                )}
                {offCopiedNotice && (
                  <span className="fb-badge fb-badge-latency" role="status">
                    {t.floatingBar.copiedToClipboardNotice}
                  </span>
                )}
              </div>
              <button
                type="button"
                className="fb-mini-btn"
                aria-label="Copy translation"
                disabled={!translatedText}
                onClick={() => {
                  void handleCopyPreview();
                }}
              >
                {copiedNotice ? t.common.copied : t.common.copy}
              </button>
            </div>
          </div>
        </div>

        {(error || warning) && (
          <div
            className={`fb-banner ${error ? "fb-banner-error" : "fb-banner-warning"}`}
            role={error ? "alert" : "status"}
          >
            <span className="fb-banner-text">
              {error ? error.message : warning}
            </span>
            <div className="fb-banner-actions">
              {showAccessibilityButton && (
                <button
                  type="button"
                  className="fb-banner-btn"
                  onClick={() => {
                    void openAccessibilitySettings();
                    void openSettingsWindow("permissions");
                  }}
                >
                  {t.common.grantAccessibility}
                </button>
              )}
              {showDownloadOfflineBtn && (
                <button
                  type="button"
                  className="fb-banner-btn"
                  onClick={() => {
                    void openSettingsWindow("offline");
                  }}
                >
                  {t.common.downloadOfflinePack}
                </button>
              )}
              {(Boolean(warning) ||
                (error && isAuthErrorCode(error.code))) && (
                <button
                  type="button"
                  className="fb-banner-btn"
                  onClick={() => {
                    void openSettingsWindow(
                      warning ? "permissions" : "provider"
                    );
                  }}
                >
                  {t.common.openSettings}
                </button>
              )}
            </div>
          </div>
        )}

        <footer className="fb-footer">
          <div className="fb-footer-left">
            <span className="fb-provider-badge" title="Active translation provider">
              {t.common.compactProviders[settings.activeProvider]}
            </span>
            <span className="fb-hints-text">
              {isAutoMode
                ? t.floatingBar.footerHintOn
                : t.floatingBar.footerHintOff}
            </span>
          </div>
          <div className="fb-actions">
            {isAutoMode ? (
              <button
                type="button"
                className="fb-btn-secondary"
                onClick={() => {
                  void handleCancel();
                }}
              >
                {t.common.cancel}
              </button>
            ) : (
              <button
                type="button"
                className="fb-btn-secondary"
                disabled={!sourceText && !translatedText}
                onClick={handleQuickClear}
              >
                {t.floatingBar.clearDraft}
              </button>
            )}
            <button
              type="button"
              className="fb-btn-primary"
              disabled={!sourceText.trim() || isCommitting}
              onClick={() => {
                void handleCommit();
              }}
            >
              {isCommitting
                ? isAutoMode
                  ? t.floatingBar.inserting
                  : t.floatingBar.copying
                : isAutoMode
                  ? t.floatingBar.insertAction
                  : t.floatingBar.copyAction}
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}
