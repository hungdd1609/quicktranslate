import { useCallback, useEffect, useRef, useState } from "react";
import { useImeSafeInput } from "../../hooks/useImeSafeInput";
import {
  cancelSession,
  commitTranslation,
  copyTextToClipboard,
  getSettings,
  isAuthErrorCode,
  onBarMoved,
  onSessionOpened,
  onSettingsChanged,
  openAccessibilitySettings,
  openSettingsWindow,
  parseIpcError,
  saveBarPosition,
  saveSettings,
  translatePreview,
} from "../../lib/ipc";
import {
  DEFAULT_SETTINGS,
  SOURCE_LANGUAGE_LABELS,
  TARGET_LANGUAGE_LABELS,
  TONE_LABELS,
  type AppSettings,
  type IpcErrorPayload,
  type SourceLanguage,
  type TargetLanguage,
  type Tone,
} from "../../lib/types";

const SOURCE_LANGUAGES: SourceLanguage[] = ["Auto", "Vi", "En", "Pt", "Tet"];
const TARGET_LANGUAGES: TargetLanguage[] = ["En", "Vi", "Pt", "Tet"];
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

  const sourceInputRef = useRef<HTMLTextAreaElement | null>(null);
  const previewSeqRef = useRef(0);
  const moveSaveTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const copyTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);
  const isUserDraggingRef = useRef(false);
  const dragWindowTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const settingsRef = useRef(settings);
  settingsRef.current = settings;

  const sourceTextRef = useRef(sourceText);
  sourceTextRef.current = sourceText;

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

      try {
        const result = await translatePreview({
          text,
          sourceLang,
          targetLang,
          tone,
        });
        if (seq !== previewSeqRef.current) {
          return;
        }
        setTranslatedText(result.translatedText);
        setLatencyMs(result.latencyMs);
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
    []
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

    let unlistenSession: (() => void) | undefined;
    let unlistenSettings: (() => void) | undefined;
    let unlistenMove: (() => void) | undefined;

    void onSessionOpened((fresh) => {
      previewSeqRef.current += 1;
      isUserDraggingRef.current = false;
      if (dragWindowTimerRef.current !== null) {
        clearTimeout(dragWindowTimerRef.current);
        dragWindowTimerRef.current = null;
      }
      setSettings(fresh);
      setSourceText("");
      setTranslatedText("");
      setIsPreviewManuallyEdited(false);
      setLastTranslatedKey("");
      setLatencyMs(null);
      setError(null);
      setWarning(null);
      setIsTranslating(false);
      setIsCommitting(false);
      requestAnimationFrame(() => {
        sourceInputRef.current?.focus();
      });
    }).then((fn) => {
      unlistenSession = fn;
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

    return () => {
      mounted = false;
      unlistenSession?.();
      unlistenSettings?.();
      unlistenMove?.();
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
  }, [runPreview]);

  const handleCancel = useCallback(async () => {
    previewSeqRef.current += 1;
    setIsTranslating(false);
    try {
      await cancelSession();
    } catch {
      // Closing session should remain resilient
    }
  }, []);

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
        message: `Input exceeds ${settings.maxInputChars} characters (${currentCharCount} / ${settings.maxInputChars}).`,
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
          const result = await translatePreview({
            text: currentText,
            sourceLang: settings.sourceLang,
            targetLang: settings.targetLang,
            tone: settings.tone,
          });
          if (seq === previewSeqRef.current) {
            textToCommit = result.translatedText;
            setTranslatedText(result.translatedText);
            setLatencyMs(result.latencyMs);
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

      if (outcome.warningMessage) {
        setWarning(outcome.warningMessage);
      } else if (outcome.pasted) {
        setSourceText("");
        setTranslatedText("");
        setIsPreviewManuallyEdited(false);
        setLastTranslatedKey("");
        setLatencyMs(null);
        setError(null);
        setWarning(null);
      } else if (outcome.copiedFallback) {
        setWarning(
          "Translation copied to clipboard — press Ctrl+V / Cmd+V to paste."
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
    settings.maxInputChars,
    settings.sourceLang,
    settings.targetLang,
    settings.tone,
    sourceText,
    translatedText,
  ]);

  const handleSourceValueChange = useCallback(
    (nextValue: string) => {
      setSourceText(nextValue);
      setIsPreviewManuallyEdited(false);
      setWarning(null);

      const nextCharCount = countUnicodeChars(nextValue);
      if (nextCharCount > settingsRef.current.maxInputChars) {
        setError({
          code: "INPUT_TOO_LONG",
          message: `Input exceeds ${settingsRef.current.maxInputChars} characters (${nextCharCount} / ${settingsRef.current.maxInputChars}).`,
        });
      } else {
        setError(null);
      }

      if (!nextValue.trim()) {
        previewSeqRef.current += 1;
        setTranslatedText("");
        setLatencyMs(null);
        setLastTranslatedKey("");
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
      void handleCancel();
    },
    livePreviewEnabled: settings.livePreviewEnabled,
    debounceMs: settings.livePreviewDebounceMs,
  });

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

  const handleSourceLangChange = (nextSource: SourceLanguage) => {
    let nextTarget = settings.targetLang;
    if (nextSource !== "Auto" && nextSource === settings.targetLang) {
      nextTarget =
        settings.sourceLang !== "Auto"
          ? settings.sourceLang
          : nextSource === "Vi"
            ? "En"
            : "Vi";
    }
    void persistAndRefreshPreview({
      ...settings,
      sourceLang: nextSource,
      targetLang: nextTarget,
    });
  };

  const handleTargetLangChange = (nextTarget: TargetLanguage) => {
    let nextSource = settings.sourceLang;
    if (settings.sourceLang !== "Auto" && nextTarget === settings.sourceLang) {
      nextSource = settings.targetLang;
    }
    void persistAndRefreshPreview({
      ...settings,
      sourceLang: nextSource,
      targetLang: nextTarget,
    });
  };

  const handleSwapLanguages = () => {
    const nextSource: SourceLanguage = settings.targetLang;
    const nextTarget: TargetLanguage =
      settings.sourceLang === "Auto"
        ? settings.targetLang === "Vi"
          ? "En"
          : "Vi"
        : settings.sourceLang;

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
      void handleCancel();
    }
  };

  const sourceCharCount = countUnicodeChars(sourceText);
  const isOverLimit = sourceCharCount > settings.maxInputChars;
  const showAccessibilityButton =
    Boolean(warning) && /accessibility/i.test(warning ?? "");

  return (
    <div className="floating-bar-root">
      <div className="floating-bar-shell">
        <header
          className="fb-header"
          data-tauri-drag-region
          onPointerDown={markUserDragStart}
          onMouseDown={markUserDragStart}
        >
          <div className="fb-brand-drag" data-tauri-drag-region title="Drag bar">
            <span className="fb-drag-dots" aria-hidden="true" data-tauri-drag-region>
              ⋮⋮
            </span>
          </div>

          <div className="fb-lang-group">
            <select
              aria-label="Source language"
              className="fb-select"
              value={settings.sourceLang}
              onChange={(e) =>
                handleSourceLangChange(e.target.value as SourceLanguage)
              }
            >
              {SOURCE_LANGUAGES.map((lang) => (
                <option key={lang} value={lang}>
                  {SOURCE_LANGUAGE_LABELS[lang]}
                </option>
              ))}
            </select>

            <button
              type="button"
              className="fb-icon-btn fb-swap-btn"
              aria-label="Swap languages"
              title="Swap languages"
              onClick={handleSwapLanguages}
            >
              ⇄
            </button>

            <select
              aria-label="Target language"
              className="fb-select"
              value={settings.targetLang}
              onChange={(e) =>
                handleTargetLangChange(e.target.value as TargetLanguage)
              }
            >
              {TARGET_LANGUAGES.map((lang) => (
                <option key={lang} value={lang}>
                  {TARGET_LANGUAGE_LABELS[lang]}
                </option>
              ))}
            </select>
          </div>

          <div className="fb-tone-group" role="group" aria-label="Tone">
            {TONES.map((tone) => (
              <button
                key={tone}
                type="button"
                className={`fb-tone-pill ${settings.tone === tone ? "is-active" : ""}`}
                aria-pressed={settings.tone === tone}
                onClick={() => handleToneChange(tone)}
              >
                {TONE_LABELS[tone]}
              </button>
            ))}
          </div>

          <button
            type="button"
            className="fb-icon-btn"
            aria-label="Open settings"
            title="Open settings"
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
        </header>

        <div className="fb-panes">
          <div className="fb-pane">
            <textarea
              ref={sourceInputRef}
              autoFocus
              aria-label="Source text"
              className={`fb-textarea ${isOverLimit ? "is-invalid" : ""}`}
              placeholder="Gõ nội dung cần dịch... (Enter để chèn, Shift+Enter xuống dòng, Esc để đóng)"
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
                  ? "Bản dịch xem trước..."
                  : "Live preview tắt — nhấn Enter để dịch và chèn"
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
                    {isCommitting ? "Inserting..." : "Translating..."}
                  </span>
                )}
                {!isTranslating && latencyMs !== null && (
                  <span className="fb-badge fb-badge-latency">
                    {latencyMs} ms
                  </span>
                )}
                {isPreviewManuallyEdited && (
                  <span className="fb-badge fb-badge-edited">Edited</span>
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
                {copiedNotice ? "Copied" : "Copy"}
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
                  Grant Accessibility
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
                  Open Settings
                </button>
              )}
            </div>
          </div>
        )}

        <footer className="fb-footer">
          <div className="fb-hints">
            <span>
              <kbd>Enter</kbd> Insert
            </span>
            <span>
              <kbd>Shift+Enter</kbd> Newline
            </span>
            <span>
              <kbd>Esc</kbd> Cancel
            </span>
          </div>
          <div className="fb-actions">
            <button
              type="button"
              className="fb-btn-secondary"
              onClick={() => {
                void handleCancel();
              }}
            >
              Cancel
            </button>
            <button
              type="button"
              className="fb-btn-primary"
              disabled={!sourceText.trim() || isCommitting}
              onClick={() => {
                void handleCommit();
              }}
            >
              {isCommitting ? "Inserting..." : "Insert"}
            </button>
          </div>
        </footer>
      </div>
    </div>
  );
}
