use std::collections::HashSet;

pub const AUTO_CODE: &str = "auto";
pub const MAX_RECENT_LANGUAGES: usize = 10;
pub const POPULAR_COMMUNITY_LANGUAGES: [&str; 10] = [
    "vi", "en", "zh-CN", "ja", "ko", "es", "fr", "pt", "ru", "id",
];
pub const DEFAULT_RECENT_LANGUAGES: [&str; 10] = POPULAR_COMMUNITY_LANGUAGES;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LanguageEntry {
    pub code: &'static str,
    pub name: &'static str,
}

/// Canonical Google Translate language catalog matching `src/lib/languages.ts`.
pub const GOOGLE_LANGUAGES: &[LanguageEntry] = &[
    LanguageEntry { code: "af", name: "Afrikaans" },
    LanguageEntry { code: "sq", name: "Albanian" },
    LanguageEntry { code: "am", name: "Amharic" },
    LanguageEntry { code: "ar", name: "Arabic" },
    LanguageEntry { code: "hy", name: "Armenian" },
    LanguageEntry { code: "az", name: "Azerbaijani" },
    LanguageEntry { code: "eu", name: "Basque" },
    LanguageEntry { code: "be", name: "Belarusian" },
    LanguageEntry { code: "bn", name: "Bengali" },
    LanguageEntry { code: "bs", name: "Bosnian" },
    LanguageEntry { code: "bg", name: "Bulgarian" },
    LanguageEntry { code: "my", name: "Burmese (Myanmar)" },
    LanguageEntry { code: "ca", name: "Catalan" },
    LanguageEntry { code: "ceb", name: "Cebuano" },
    LanguageEntry { code: "zh-CN", name: "Chinese (Simplified)" },
    LanguageEntry { code: "zh-TW", name: "Chinese (Traditional)" },
    LanguageEntry { code: "hr", name: "Croatian" },
    LanguageEntry { code: "cs", name: "Czech" },
    LanguageEntry { code: "da", name: "Danish" },
    LanguageEntry { code: "nl", name: "Dutch" },
    LanguageEntry { code: "en", name: "English" },
    LanguageEntry { code: "eo", name: "Esperanto" },
    LanguageEntry { code: "et", name: "Estonian" },
    LanguageEntry { code: "tl", name: "Filipino (Tagalog)" },
    LanguageEntry { code: "fi", name: "Finnish" },
    LanguageEntry { code: "fr", name: "French" },
    LanguageEntry { code: "gl", name: "Galician" },
    LanguageEntry { code: "ka", name: "Georgian" },
    LanguageEntry { code: "de", name: "German" },
    LanguageEntry { code: "el", name: "Greek" },
    LanguageEntry { code: "gu", name: "Gujarati" },
    LanguageEntry { code: "ht", name: "Haitian Creole" },
    LanguageEntry { code: "ha", name: "Hausa" },
    LanguageEntry { code: "haw", name: "Hawaiian" },
    LanguageEntry { code: "he", name: "Hebrew" },
    LanguageEntry { code: "hi", name: "Hindi" },
    LanguageEntry { code: "hmn", name: "Hmong" },
    LanguageEntry { code: "hu", name: "Hungarian" },
    LanguageEntry { code: "is", name: "Icelandic" },
    LanguageEntry { code: "ig", name: "Igbo" },
    LanguageEntry { code: "id", name: "Indonesian" },
    LanguageEntry { code: "ga", name: "Irish" },
    LanguageEntry { code: "it", name: "Italian" },
    LanguageEntry { code: "ja", name: "Japanese" },
    LanguageEntry { code: "jv", name: "Javanese" },
    LanguageEntry { code: "kn", name: "Kannada" },
    LanguageEntry { code: "kk", name: "Kazakh" },
    LanguageEntry { code: "km", name: "Khmer" },
    LanguageEntry { code: "rw", name: "Kinyarwanda" },
    LanguageEntry { code: "ko", name: "Korean" },
    LanguageEntry { code: "ku", name: "Kurdish (Kurmanji)" },
    LanguageEntry { code: "ky", name: "Kyrgyz" },
    LanguageEntry { code: "lo", name: "Lao" },
    LanguageEntry { code: "la", name: "Latin" },
    LanguageEntry { code: "lv", name: "Latvian" },
    LanguageEntry { code: "lt", name: "Lithuanian" },
    LanguageEntry { code: "lb", name: "Luxembourgish" },
    LanguageEntry { code: "mk", name: "Macedonian" },
    LanguageEntry { code: "mg", name: "Malagasy" },
    LanguageEntry { code: "ms", name: "Malay" },
    LanguageEntry { code: "ml", name: "Malayalam" },
    LanguageEntry { code: "mt", name: "Maltese" },
    LanguageEntry { code: "mi", name: "Maori" },
    LanguageEntry { code: "mr", name: "Marathi" },
    LanguageEntry { code: "mn", name: "Mongolian" },
    LanguageEntry { code: "ne", name: "Nepali" },
    LanguageEntry { code: "no", name: "Norwegian" },
    LanguageEntry { code: "ny", name: "Nyanja (Chichewa)" },
    LanguageEntry { code: "or", name: "Odia (Oriya)" },
    LanguageEntry { code: "ps", name: "Pashto" },
    LanguageEntry { code: "fa", name: "Persian" },
    LanguageEntry { code: "pl", name: "Polish" },
    LanguageEntry { code: "pt", name: "Portuguese" },
    LanguageEntry { code: "pa", name: "Punjabi" },
    LanguageEntry { code: "ro", name: "Romanian" },
    LanguageEntry { code: "ru", name: "Russian" },
    LanguageEntry { code: "sm", name: "Samoan" },
    LanguageEntry { code: "gd", name: "Scots Gaelic" },
    LanguageEntry { code: "sr", name: "Serbian" },
    LanguageEntry { code: "st", name: "Sesotho" },
    LanguageEntry { code: "sn", name: "Shona" },
    LanguageEntry { code: "sd", name: "Sindhi" },
    LanguageEntry { code: "si", name: "Sinhala" },
    LanguageEntry { code: "sk", name: "Slovak" },
    LanguageEntry { code: "sl", name: "Slovenian" },
    LanguageEntry { code: "so", name: "Somali" },
    LanguageEntry { code: "es", name: "Spanish" },
    LanguageEntry { code: "su", name: "Sundanese" },
    LanguageEntry { code: "sw", name: "Swahili" },
    LanguageEntry { code: "sv", name: "Swedish" },
    LanguageEntry { code: "tg", name: "Tajik" },
    LanguageEntry { code: "ta", name: "Tamil" },
    LanguageEntry { code: "tt", name: "Tatar" },
    LanguageEntry { code: "te", name: "Telugu" },
    LanguageEntry { code: "tet", name: "Tetum" },
    LanguageEntry { code: "th", name: "Thai" },
    LanguageEntry { code: "bo", name: "Tibetan" },
    LanguageEntry { code: "tr", name: "Turkish" },
    LanguageEntry { code: "tk", name: "Turkmen" },
    LanguageEntry { code: "uk", name: "Ukrainian" },
    LanguageEntry { code: "ur", name: "Urdu" },
    LanguageEntry { code: "ug", name: "Uyghur" },
    LanguageEntry { code: "uz", name: "Uzbek" },
    LanguageEntry { code: "vi", name: "Vietnamese" },
    LanguageEntry { code: "cy", name: "Welsh" },
    LanguageEntry { code: "xh", name: "Xhosa" },
    LanguageEntry { code: "yi", name: "Yiddish" },
    LanguageEntry { code: "yo", name: "Yoruba" },
    LanguageEntry { code: "zu", name: "Zulu" },
];

pub fn default_recent_languages() -> Vec<String> {
    DEFAULT_RECENT_LANGUAGES
        .iter()
        .map(|code| (*code).to_string())
        .collect()
}

/// Validates that `code` is 2..=10 ASCII alphanumeric/hyphen chars and exists in the catalog.
pub fn is_valid_lang_code(code: &str) -> bool {
    if !(2..=10).contains(&code.len())
        || !code
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    {
        return false;
    }
    code == AUTO_CODE || GOOGLE_LANGUAGES.iter().any(|entry| entry.code == code)
}

fn find_canonical_code(raw: &str) -> Option<&'static str> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }

    match trimmed {
        "auto" | "Auto" => return Some(AUTO_CODE),
        "vi" | "Vi" => return Some("vi"),
        "en" | "En" => return Some("en"),
        "pt" | "Pt" => return Some("pt"),
        "tet" | "Tet" => return Some("tet"),
        _ => {}
    }

    if trimmed.eq_ignore_ascii_case(AUTO_CODE) {
        return Some(AUTO_CODE);
    }

    GOOGLE_LANGUAGES
        .iter()
        .find(|entry| entry.code.eq_ignore_ascii_case(trimmed))
        .map(|entry| entry.code)
}

/// Normalizes a source language code (`"auto"`, `"vi"`, `"zh-CN"`, legacy `"Vi"`, etc.).
/// Falls back to `"vi"` when empty or unrecognized.
pub fn normalize_source_lang(raw: &str) -> String {
    find_canonical_code(raw).unwrap_or("vi").to_string()
}

/// Normalizes a target language code (`"en"`, `"tet"`, `"zh-CN"`, legacy `"Tet"`, etc.).
/// Rejects `"auto"` and falls back to `"en"` when empty or unrecognized.
pub fn normalize_target_lang(raw: &str) -> String {
    match find_canonical_code(raw) {
        Some(AUTO_CODE) | None => "en".to_string(),
        Some(code) => code.to_string(),
    }
}

/// Returns the English display name for a language code (e.g. `"zh-CN"` -> `"Chinese (Simplified)"`).
pub fn language_english_name(code: &str) -> &'static str {
    let trimmed = code.trim();
    if trimmed.eq_ignore_ascii_case(AUTO_CODE) {
        return "Auto Detect";
    }
    if let Some(entry) = GOOGLE_LANGUAGES
        .iter()
        .find(|entry| entry.code.eq_ignore_ascii_case(trimmed))
    {
        return entry.name;
    }
    "Unknown"
}

/// Pushes a normalized non-`"auto"` language code to the front of `recent`,
/// deduplicating and capping at `max_items`.
pub fn push_recent_language(recent: &[String], code: &str, max_items: usize) -> Vec<String> {
    let mut out = Vec::with_capacity(max_items);
    let mut seen = HashSet::new();

    if let Some(canonical) = find_canonical_code(code) {
        if canonical != AUTO_CODE {
            out.push(canonical.to_string());
            seen.insert(canonical);
        }
    }

    for item in recent {
        if out.len() >= max_items {
            break;
        }
        if let Some(canonical) = find_canonical_code(item) {
            if canonical != AUTO_CODE && seen.insert(canonical) {
                out.push(canonical.to_string());
            }
        }
    }

    out.truncate(max_items);
    out
}

/// Normalizes and deduplicates `recent_languages`, ensuring non-auto `source_lang` and
/// `target_lang` are present and falling back to defaults if empty.
pub fn normalize_recent_languages(
    recent: &[String],
    source_lang: &str,
    target_lang: &str,
) -> Vec<String> {
    let mut out = Vec::with_capacity(MAX_RECENT_LANGUAGES);
    let mut seen = HashSet::new();

    for item in recent {
        if let Some(canonical) = find_canonical_code(item) {
            if canonical != AUTO_CODE && seen.insert(canonical) {
                out.push(canonical.to_string());
            }
        }
    }

    if out.is_empty() {
        for default_code in DEFAULT_RECENT_LANGUAGES {
            if seen.insert(default_code) {
                out.push(default_code.to_string());
            }
        }
    }

    if let Some(src_canonical) = find_canonical_code(source_lang) {
        if src_canonical != AUTO_CODE && !seen.contains(src_canonical) {
            out = push_recent_language(&out, src_canonical, MAX_RECENT_LANGUAGES);
            seen.insert(src_canonical);
        }
    }

    if let Some(tgt_canonical) = find_canonical_code(target_lang) {
        if tgt_canonical != AUTO_CODE && !seen.contains(tgt_canonical) {
            out = push_recent_language(&out, tgt_canonical, MAX_RECENT_LANGUAGES);
        }
    }

    out.truncate(MAX_RECENT_LANGUAGES);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_legacy_and_case_insensitive_codes() {
        assert_eq!(normalize_source_lang("Auto"), "auto");
        assert_eq!(normalize_source_lang("Vi"), "vi");
        assert_eq!(normalize_source_lang("zh-cn"), "zh-CN");
        assert_eq!(normalize_source_lang("JA"), "ja");
        assert_eq!(normalize_source_lang("invalid_lang"), "vi");

        assert_eq!(normalize_target_lang("Tet"), "tet");
        assert_eq!(normalize_target_lang("En"), "en");
        assert_eq!(normalize_target_lang("zh-tw"), "zh-TW");
        assert_eq!(normalize_target_lang("auto"), "en");
        assert_eq!(normalize_target_lang("unknown"), "en");
    }

    #[test]
    fn validates_catalog_codes_and_looks_up_english_names() {
        assert!(is_valid_lang_code("vi"));
        assert!(is_valid_lang_code("tet"));
        assert!(is_valid_lang_code("zh-CN"));
        assert!(is_valid_lang_code("ja"));
        assert!(is_valid_lang_code("auto"));
        assert!(!is_valid_lang_code("vi&tl=en"));
        assert!(!is_valid_lang_code("xx"));
        assert!(!is_valid_lang_code("a"));

        assert_eq!(language_english_name("vi"), "Vietnamese");
        assert_eq!(language_english_name("tet"), "Tetum");
        assert_eq!(language_english_name("zh-CN"), "Chinese (Simplified)");
        assert_eq!(language_english_name("ja"), "Japanese");
        assert_eq!(language_english_name("auto"), "Auto Detect");
    }

    #[test]
    fn push_recent_language_maintains_mru_order_deduplicates_and_skips_auto() {
        let initial = default_recent_languages();
        let after_ja = push_recent_language(&initial, "JA", 8);
        assert_eq!(after_ja[0], "ja");
        assert_eq!(
            after_ja.iter().filter(|c| c.as_str() == "ja").count(),
            1
        );

        let after_fr = push_recent_language(&after_ja, "fr", 8);
        assert_eq!(after_fr[0], "fr");
        assert_eq!(after_fr[1], "ja");
        assert!(after_fr.len() <= 8);

        let after_ko = push_recent_language(&after_fr, "ko", 8);
        let after_de = push_recent_language(&after_ko, "de", 8);
        let after_es = push_recent_language(&after_de, "es", 8);
        assert_eq!(after_es.len(), 8);
        assert_eq!(after_es[0], "es");

        // Pushing "auto" does not inject "auto" or alter MRU
        let unchanged = push_recent_language(&after_es, "auto", 8);
        assert_eq!(unchanged, after_es);
    }
}
