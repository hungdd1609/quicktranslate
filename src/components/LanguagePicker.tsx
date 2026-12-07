import { useEffect, useMemo, useRef, useState } from "react";
import { getUiStrings } from "../i18n";
import {
  AUTO_LANGUAGE_OPTION,
  POPULAR_LANGUAGES,
  getLanguageOption,
  normalizeLanguageCode,
  searchLanguages,
  type LanguageOption,
} from "../lib/languages";
import type { UiLanguage } from "../lib/types";

export interface LanguagePickerProps {
  mode: "source" | "target";
  selectedCode: string;
  recentCodes: string[];
  onSelect: (code: string) => void;
  onClose: () => void;
  variant?: "compact" | "modal";
  uiLanguage?: UiLanguage;
}

export function LanguagePicker({
  mode,
  selectedCode,
  recentCodes,
  onSelect,
  onClose,
  variant = "compact",
  uiLanguage = "en",
}: LanguagePickerProps) {
  const t = getUiStrings(uiLanguage);
  const includeAuto = mode === "source";
  const normalizedSelected = normalizeLanguageCode(selectedCode, includeAuto);

  const [query, setQuery] = useState("");
  const searchInputRef = useRef<HTMLInputElement | null>(null);

  useEffect(() => {
    searchInputRef.current?.focus();
  }, [mode]);

  const filtered = useMemo(
    () => searchLanguages(query, includeAuto),
    [query, includeAuto]
  );

  const { popularChips, extraRecentChips } = useMemo(() => {
    const popular: LanguageOption[] = [];
    const seen = new Set<string>();

    if (includeAuto) {
      popular.push(AUTO_LANGUAGE_OPTION);
      seen.add(AUTO_LANGUAGE_OPTION.code);
    }

    for (const rawCode of POPULAR_LANGUAGES) {
      const code = normalizeLanguageCode(rawCode, false);
      if (code && code !== "auto" && !seen.has(code)) {
        seen.add(code);
        popular.push(getLanguageOption(code));
      }
    }

    const extra: LanguageOption[] = [];
    for (const rawCode of recentCodes) {
      const code = normalizeLanguageCode(rawCode, false);
      if (code && code !== "auto" && !seen.has(code)) {
        seen.add(code);
        extra.push(getLanguageOption(code));
      }
    }

    return { popularChips: popular, extraRecentChips: extra };
  }, [includeAuto, recentCodes]);

  const handleContainerKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onClose();
    }
  };

  const handleSearchKeyDown = (e: React.KeyboardEvent<HTMLInputElement>) => {
    if (e.key === "Escape") {
      e.preventDefault();
      e.stopPropagation();
      onClose();
      return;
    }
    if (e.key === "Enter" && filtered.length > 0) {
      e.preventDefault();
      e.stopPropagation();
      onSelect(filtered[0].code);
    }
  };

  const panel = (
    <div
      className={`lp-panel lp-variant-${variant}`}
      role="dialog"
      aria-modal={variant === "modal" ? "true" : undefined}
      aria-label={
        mode === "source" ? "Select source language" : "Select target language"
      }
      onKeyDown={handleContainerKeyDown}
    >
      <div className="lp-search-row">
        <span className="lp-search-icon" aria-hidden="true">
          <svg
            width="14"
            height="14"
            viewBox="0 0 24 24"
            fill="none"
            stroke="currentColor"
            strokeWidth="2"
            strokeLinecap="round"
            strokeLinejoin="round"
          >
            <circle cx="11" cy="11" r="8" />
            <path d="m21 21-4.3-4.3" />
          </svg>
        </span>
        <input
          ref={searchInputRef}
          type="text"
          autoFocus
          aria-label="Search languages"
          className="lp-search-input"
          placeholder={t.languagePicker.searchPlaceholder}
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={handleSearchKeyDown}
        />
        {query && (
          <button
            type="button"
            className="lp-clear-btn"
            aria-label="Clear language search"
            title={t.languagePicker.clearSearchTitle}
            onClick={() => {
              setQuery("");
              searchInputRef.current?.focus();
            }}
          >
            ×
          </button>
        )}
        <button
          type="button"
          className="lp-close-btn"
          aria-label="Close language picker"
          title={t.languagePicker.closeTitle}
          onClick={onClose}
        >
          ×
        </button>
      </div>

      {query.trim() === "" && popularChips.length > 0 && (
        <div className="lp-recent-row" aria-label="Popular languages">
          <span className="lp-recent-label lp-popular-label">
            {t.languagePicker.popularLabel}
          </span>
          <div className="lp-recent-chips">
            {popularChips.map((chip) => {
              const isSelected = chip.code === normalizedSelected;
              return (
                <button
                  key={chip.code}
                  type="button"
                  className={`lp-chip ${isSelected ? "is-active" : ""}`}
                  aria-pressed={isSelected}
                  onClick={() => onSelect(chip.code)}
                >
                  {chip.code === "auto" ? t.common.autoDetect : chip.name}
                </button>
              );
            })}
          </div>
        </div>
      )}

      {query.trim() === "" && extraRecentChips.length > 0 && (
        <div className="lp-recent-row" aria-label="Recent languages">
          <span className="lp-recent-label">{t.languagePicker.recentLabel}</span>
          <div className="lp-recent-chips">
            {extraRecentChips.map((chip) => {
              const isSelected = chip.code === normalizedSelected;
              return (
                <button
                  key={chip.code}
                  type="button"
                  className={`lp-chip ${isSelected ? "is-active" : ""}`}
                  aria-pressed={isSelected}
                  onClick={() => onSelect(chip.code)}
                >
                  {chip.name}
                </button>
              );
            })}
          </div>
        </div>
      )}

      <div
        className="lp-grid"
        role="listbox"
        aria-label="All languages"
      >
        {filtered.length === 0 ? (
          <div className="lp-empty">{t.languagePicker.emptyResult}</div>
        ) : (
          filtered.map((opt) => {
            const isSelected = opt.code === normalizedSelected;
            const showNative =
              opt.nativeName &&
              opt.nativeName.toLowerCase() !== opt.name.toLowerCase();
            return (
              <button
                key={opt.code}
                type="button"
                role="option"
                aria-selected={isSelected}
                className={`lp-option ${isSelected ? "is-selected" : ""}`}
                onClick={() => onSelect(opt.code)}
              >
                <span className="lp-option-check" aria-hidden="true">
                  {isSelected ? "✓" : ""}
                </span>
                <span className="lp-option-labels">
                  <span className="lp-option-name">
                    {opt.code === "auto" ? t.common.autoDetect : opt.name}
                  </span>
                  {showNative && (
                    <span className="lp-option-native">{opt.nativeName}</span>
                  )}
                </span>
              </button>
            );
          })
        )}
      </div>
    </div>
  );

  if (variant === "modal") {
    return (
      <div
        className="lp-modal-backdrop"
        onClick={(e) => {
          if (e.target === e.currentTarget) {
            onClose();
          }
        }}
      >
        {panel}
      </div>
    );
  }

  return panel;
}
