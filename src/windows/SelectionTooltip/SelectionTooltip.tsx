import { useCallback, useEffect, useMemo, useRef, useState } from "react";
import { BrandLogo } from "../../components/BrandLogo";
import { getUiStrings, resolveUiLocale } from "../../i18n";
import {
  copyTextToClipboard,
  dismissSelectionTooltip,
  getLastSelectionEvent,
  getSettings,
  isAuthErrorCode,
  isNetworkOrTimeoutError,
  listOfflinePacks,
  lookupSelection,
  onOfflineDownloadProgress,
  onOfflinePacksChanged,
  onSelectionTriggered,
  onSettingsChanged,
  openSettingsWindow,
  parseIpcError,
  saveSettings,
  setSelectionTooltipSize,
} from "../../lib/ipc";
import {
  GOOGLE_LANGUAGES,
  POPULAR_LANGUAGES,
  getLanguageOption,
  normalizeLanguageCode,
  pushRecentLanguage,
} from "../../lib/languages";
import {
  inferOfflineSourceLang,
  resolveOfflineRoute,
} from "../../lib/offlineCatalog";
import { translateOffline } from "../../lib/offlineEngine";
import {
  DEFAULT_SETTINGS,
  type AppSettings,
  type IpcErrorPayload,
  type SelectionEventPayload,
  type SelectionLookupResult,
} from "../../lib/types";

function speakWithSpeechSynthesis(text: string, langCode: string): void {
  if (
    typeof window === "undefined" ||
    !("speechSynthesis" in window) ||
    typeof SpeechSynthesisUtterance === "undefined"
  ) {
    return;
  }
  try {
    window.speechSynthesis.cancel();
    const utterance = new SpeechSynthesisUtterance(text);
    utterance.lang = langCode || "en";
    window.speechSynthesis.speak(utterance);
  } catch {
    // Ignore speech synthesis failures in unsupported WebViews
  }
}

function buildOfflineSelectionResult(
  text: string,
  detectedSourceLang: string,
  targetLang: string,
  translatedText: string,
  latencyMs: number,
  usedFallback: boolean
): SelectionLookupResult {
  const isSingleWord = text.trim().split(/\s+/).length === 1;
  return {
    mode: isSingleWord ? "dictionary" : "sentence",
    sourceText: text,
    detectedSourceLang,
    targetLang,
    primaryTranslation: translatedText,
    phonetic: null,
    audioUrl: null,
    entries: [],
    examples: [],
    provider: "Offline",
    latencyMs,
    usedOfflineFallback: usedFallback,
  };
}

function computeTooltipSize(res: SelectionLookupResult): [number, number] {
  if (res.mode === "dictionary") {
    return [420, res.examples.length > 0 ? 350 : 280];
  }
  const lines = res.primaryTranslation.split("\n").length;
  const len = res.primaryTranslation.length;
  const height = Math.min(
    290,
    Math.max(165, 135 + Math.ceil(len / 45) * 22 + (lines - 1) * 18)
  );
  return [410, height];
}

export function SelectionTooltip() {
  const [settings, setSettings] = useState<AppSettings>(DEFAULT_SETTINGS);
  const [activeText, setActiveText] = useState("");
  const [activeTargetLang, setActiveTargetLang] = useState(
    DEFAULT_SETTINGS.selectionTargetLang
  );
  const [result, setResult] = useState<SelectionLookupResult | null>(null);
  const [isLoading, setIsLoading] = useState(false);
  const [error, setError] = useState<IpcErrorPayload | null>(null);
  const [copiedNotice, setCopiedNotice] = useState(false);

  const settingsRef = useRef(settings);
  settingsRef.current = settings;

  const uiLocale = resolveUiLocale(settings.uiLanguage);
  const t = getUiStrings(settings.uiLanguage);

  useEffect(() => {
    document.documentElement.lang = uiLocale;
  }, [uiLocale]);

  const downloadedPackIdsRef = useRef<Set<string>>(new Set());
  const lastRequestIdRef = useRef<number | undefined>(undefined);
  const lookupSeqRef = useRef(0);
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const refreshDownloadedPacks = useCallback(async () => {
    try {
      const packs = await listOfflinePacks();
      downloadedPackIdsRef.current = new Set(
        packs.filter((p) => p.downloaded).map((p) => p.id)
      );
    } catch {
      // Keep prior cache if listing fails
    }
  }, []);

  const runLookup = useCallback(
    async (text: string, targetLang: string, currentSettings: AppSettings) => {
      const trimmed = text.trim();
      if (!trimmed) {
        return;
      }

      const normTarget = normalizeLanguageCode(targetLang, false);
      const seq = ++lookupSeqRef.current;

      setActiveText(text);
      setActiveTargetLang(normTarget);
      setIsLoading(true);
      setError(null);
      setResult(null);
      setCopiedNotice(false);
      void setSelectionTooltipSize(380, 135);

      const guessedSource =
        inferOfflineSourceLang(
          text,
          normTarget,
          downloadedPackIdsRef.current
        ) ?? (normTarget !== "en" ? "en" : "vi");

      const tryOfflineTranslate = async (
        usedFallback: boolean
      ): Promise<SelectionLookupResult> => {
        const route = resolveOfflineRoute(
          guessedSource,
          normTarget,
          text,
          downloadedPackIdsRef.current
        );
        if (!route) {
          throw {
            code: "OFFLINE_PACK_MISSING",
            message:
              "Offline language pack not downloaded yet for this language pair.",
          } satisfies IpcErrorPayload;
        }
        const offlineRes = await translateOffline(
          {
            text,
            sourceLang: guessedSource,
            targetLang: normTarget,
            tone: currentSettings.tone,
          },
          downloadedPackIdsRef.current,
          usedFallback
        );
        return buildOfflineSelectionResult(
          text,
          route.resolvedSourceLang,
          normTarget,
          offlineRes.translatedText,
          offlineRes.latencyMs,
          usedFallback
        );
      };

      try {
        let lookupResult: SelectionLookupResult;
        if (currentSettings.activeProvider === "Offline") {
          lookupResult = await tryOfflineTranslate(false);
        } else {
          try {
            lookupResult = await lookupSelection({
              text,
              targetLang: normTarget,
            });
          } catch (err) {
            const parsed = parseIpcError(err);
            const shouldFallback =
              parsed.code === "OFFLINE_FRONTEND_REQUIRED" ||
              (currentSettings.offlineFallbackEnabled &&
                isNetworkOrTimeoutError(parsed.code));

            if (shouldFallback) {
              const hasRoute =
                resolveOfflineRoute(
                  guessedSource,
                  normTarget,
                  text,
                  downloadedPackIdsRef.current
                ) !== null;
              if (hasRoute) {
                lookupResult = await tryOfflineTranslate(true);
              } else if (parsed.code === "OFFLINE_FRONTEND_REQUIRED") {
                throw {
                  code: "OFFLINE_PACK_MISSING",
                  message:
                    "Offline language pack not downloaded yet for this language pair.",
                } satisfies IpcErrorPayload;
              } else {
                throw err;
              }
            } else {
              throw err;
            }
          }
        }

        if (seq !== lookupSeqRef.current) {
          return;
        }
        setResult(lookupResult);
        const [width, height] = computeTooltipSize(lookupResult);
        void setSelectionTooltipSize(width, height);
      } catch (err) {
        if (seq !== lookupSeqRef.current) {
          return;
        }
        setError(parseIpcError(err));
      } finally {
        if (seq === lookupSeqRef.current) {
          setIsLoading(false);
        }
      }
    },
    []
  );

  const handleSelectionPayload = useCallback(
    (payload: SelectionEventPayload | null, activeSettings: AppSettings) => {
      if (!payload || !payload.text.trim()) {
        return;
      }
      if (
        payload.requestId !== undefined &&
        payload.requestId === lastRequestIdRef.current
      ) {
        return;
      }
      if (payload.requestId !== undefined) {
        lastRequestIdRef.current = payload.requestId;
      }
      const target = payload.targetLang || activeSettings.selectionTargetLang;
      void runLookup(payload.text, target, activeSettings);
    },
    [runLookup]
  );

  useEffect(() => {
    let mounted = true;
    let unlistenSettings: (() => void) | undefined;
    let unlistenSelection: (() => void) | undefined;
    let unlistenPacks: (() => void) | undefined;
    let unlistenProgress: (() => void) | undefined;

    const handleGlobalKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        e.preventDefault();
        void dismissSelectionTooltip();
      }
    };
    window.addEventListener("keydown", handleGlobalKeyDown);

    void onSettingsChanged((fresh) => {
      settingsRef.current = fresh;
      setSettings(fresh);
      setActiveTargetLang(
        normalizeLanguageCode(fresh.selectionTargetLang, false)
      );
    }).then((fn) => {
      unlistenSettings = fn;
    });

    void onSelectionTriggered((payload) => {
      handleSelectionPayload(payload, settingsRef.current);
    }).then((fn) => {
      unlistenSelection = fn;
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

    void Promise.all([
      getSettings(),
      refreshDownloadedPacks(),
      getLastSelectionEvent(),
    ])
      .then(([loadedSettings, , lastEvent]) => {
        if (!mounted) {
          return;
        }
        settingsRef.current = loadedSettings;
        setSettings(loadedSettings);
        setActiveTargetLang(
          normalizeLanguageCode(loadedSettings.selectionTargetLang, false)
        );
        if (lastEvent) {
          handleSelectionPayload(lastEvent, loadedSettings);
        }
      })
      .catch((err) => {
        if (mounted) {
          setError(parseIpcError(err));
        }
      });

    return () => {
      mounted = false;
      window.removeEventListener("keydown", handleGlobalKeyDown);
      unlistenSettings?.();
      unlistenSelection?.();
      unlistenPacks?.();
      unlistenProgress?.();
      if (copyTimerRef.current !== null) {
        clearTimeout(copyTimerRef.current);
      }
    };
  }, [handleSelectionPayload, refreshDownloadedPacks]);

  const { popularTargetOptions, otherTargetOptions } = useMemo(() => {
    const seen = new Set<string>();
    const popular: Array<{ code: string; name: string }> = [];
    const others: Array<{ code: string; name: string }> = [];

    for (const raw of POPULAR_LANGUAGES) {
      const code = normalizeLanguageCode(raw, false);
      if (code && code !== "auto" && !seen.has(code)) {
        seen.add(code);
        popular.push({ code, name: getLanguageOption(code).name });
      }
    }
    const recent = settings.recentLanguages ?? DEFAULT_SETTINGS.recentLanguages;
    for (const raw of recent) {
      const code = normalizeLanguageCode(raw, false);
      if (code && code !== "auto" && !seen.has(code)) {
        seen.add(code);
        popular.push({ code, name: getLanguageOption(code).name });
      }
    }
    for (const lang of GOOGLE_LANGUAGES) {
      if (!seen.has(lang.code)) {
        seen.add(lang.code);
        others.push({ code: lang.code, name: lang.name });
      }
    }
    return { popularTargetOptions: popular, otherTargetOptions: others };
  }, [settings.recentLanguages]);

  const handleCopyPrimary = async () => {
    const textToCopy = result?.primaryTranslation ?? "";
    if (!textToCopy) {
      return;
    }
    const ok = await copyTextToClipboard(textToCopy);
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

  const handlePronounce = () => {
    if (!result) {
      return;
    }
    if (result.audioUrl) {
      try {
        const audio = new Audio(result.audioUrl);
        void audio.play().catch(() => {
          speakWithSpeechSynthesis(result.sourceText, result.detectedSourceLang);
        });
        return;
      } catch {
        // Fallback below
      }
    }
    speakWithSpeechSynthesis(result.sourceText, result.detectedSourceLang);
  };

  const handleTargetLangSwitch = (nextTarget: string) => {
    const normalized = normalizeLanguageCode(nextTarget, false);
    setActiveTargetLang(normalized);
    const cur = settingsRef.current;
    const recentBase = cur.recentLanguages ?? DEFAULT_SETTINGS.recentLanguages;
    const updated: AppSettings = {
      ...cur,
      selectionTargetLang: normalized,
      recentLanguages: pushRecentLanguage(recentBase, normalized),
    };
    settingsRef.current = updated;
    setSettings(updated);
    void saveSettings(updated).catch(() => {});
    if (activeText.trim()) {
      void runLookup(activeText, normalized, updated);
    }
  };

  const modeBadgeLabel =
    result?.mode === "dictionary"
      ? t.selectionTooltip.dictionaryBadge
      : t.selectionTooltip.sentenceBadge;
  const detectedLabel = result?.detectedSourceLang
    ? result.detectedSourceLang.toUpperCase()
    : "AUTO";
  const targetLabel = (result?.targetLang ?? activeTargetLang).toUpperCase();

  const showDownloadOfflineBtn =
    Boolean(error) &&
    (error?.code === "OFFLINE_PACK_MISSING" ||
      isNetworkOrTimeoutError(error?.code ?? ""));

  return (
    <div className="st-root">
      <div className="st-shell">
        <header className="st-header" data-tauri-drag-region>
          <div className="st-header-left" data-tauri-drag-region>
            <BrandLogo size={17} variant="mark" className="st-brand-icon" />
            <span className="st-mode-badge">{modeBadgeLabel}</span>
            <span className="st-pair-badge">
              {detectedLabel} → {targetLabel}
            </span>
          </div>

          <div className="st-header-actions">
            <select
              aria-label="Tooltip target language"
              className="st-lang-select"
              value={activeTargetLang}
              onChange={(e) => handleTargetLangSwitch(e.target.value)}
            >
              <optgroup label={t.selectionTooltip.popularGroupLabel}>
                {popularTargetOptions.map((opt) => (
                  <option key={opt.code} value={opt.code}>
                    {opt.name}
                  </option>
                ))}
              </optgroup>
              <optgroup label={t.selectionTooltip.allLanguagesGroupLabel}>
                {otherTargetOptions.map((opt) => (
                  <option key={opt.code} value={opt.code}>
                    {opt.name}
                  </option>
                ))}
              </optgroup>
            </select>

            <button
              type="button"
              className="st-action-btn"
              aria-label="Copy translation"
              disabled={!result?.primaryTranslation}
              onClick={() => {
                void handleCopyPrimary();
              }}
            >
              {copiedNotice ? t.selectionTooltip.copiedCheck : t.common.copy}
            </button>

            <button
              type="button"
              className="st-close-btn"
              aria-label="Close tooltip"
              title={t.selectionTooltip.closeTitle}
              onClick={() => {
                void dismissSelectionTooltip();
              }}
            >
              ×
            </button>
          </div>
        </header>

        <div className="st-body">
          {isLoading && (
            <div className="st-loading" role="status">
              <span className="fb-spinner" aria-hidden="true" />
              <span>{t.selectionTooltip.loading}</span>
            </div>
          )}

          {!isLoading && error && (
            <div className="st-error-box" role="alert">
              <p className="st-error-text">{error.message}</p>
              <div className="st-error-actions">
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
                {isAuthErrorCode(error.code) && (
                  <button
                    type="button"
                    className="fb-banner-btn"
                    onClick={() => {
                      void openSettingsWindow("provider");
                    }}
                  >
                    {t.common.openSettings}
                  </button>
                )}
              </div>
            </div>
          )}

          {!isLoading && !error && result && result.mode === "dictionary" && (
            <div className="st-dictionary">
              <div className="st-hero-row">
                <div className="st-headword-group">
                  <span className="st-headword">{result.sourceText}</span>
                  {result.phonetic && (
                    <span className="st-phonetic">{result.phonetic}</span>
                  )}
                  <button
                    type="button"
                    className="st-audio-btn"
                    aria-label="Pronounce word"
                    title={t.selectionTooltip.pronounceTitle}
                    onClick={handlePronounce}
                  >
                    🔊
                  </button>
                </div>
                <span className="st-primary-pill">
                  {result.primaryTranslation}
                </span>
              </div>

              {result.entries.length > 0 && (
                <div className="st-section">
                  <div className="st-section-title">
                    {t.selectionTooltip.meaningsUsageTitle}
                  </div>
                  <ul className="st-entries-list">
                    {result.entries.map((entry, idx) => (
                      <li
                        key={`${entry.partOfSpeech}-${idx}`}
                        className="st-entry-item"
                      >
                        <div className="st-entry-row">
                          <span className="st-pos-chip">
                            {entry.partOfSpeech}
                          </span>
                          <span className="st-entry-meanings">
                            {entry.meanings.join(", ")}
                          </span>
                        </div>
                        {entry.usageNote && (
                          <div className="st-usage-note">
                            💡 {entry.usageNote}
                          </div>
                        )}
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              {result.examples.length > 0 && (
                <div className="st-section">
                  <div className="st-section-title">
                    {t.selectionTooltip.examplesTitle}
                  </div>
                  <ul className="st-examples-list">
                    {result.examples.slice(0, 3).map((ex, idx) => (
                      <li key={idx} className="st-example-item">
                        <div className="st-example-source">“{ex.source}”</div>
                        <div className="st-example-translation">
                          → {ex.translation}
                        </div>
                      </li>
                    ))}
                  </ul>
                </div>
              )}
            </div>
          )}

          {!isLoading && !error && result && result.mode === "sentence" && (
            <div className="st-sentence">
              <div className="st-source-caption" title={result.sourceText}>
                {result.sourceText}
              </div>
              <div className="st-section-title">
                {t.selectionTooltip.meaningTitle}
              </div>
              <div className="st-sentence-meaning">
                {result.primaryTranslation}
              </div>
            </div>
          )}

          {!isLoading && !error && !result && (
            <div className="st-empty">{t.selectionTooltip.emptyPrompt}</div>
          )}
        </div>

        {(result?.usedOfflineFallback || result?.provider === "Offline") && (
          <footer className="st-footer">
            <span className="fb-badge fb-badge-offline">
              {result.usedOfflineFallback
                ? t.selectionTooltip.offlineFallback
                : t.selectionTooltip.offlineNeural}
            </span>
          </footer>
        )}
      </div>
    </div>
  );
}
