pub const SUPPORTED_UI_LOCALES: [&str; 10] = [
    "en", "vi", "zh-CN", "ja", "ko", "es", "fr", "pt", "ru", "id",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrayStrings {
    pub auto_input_mode_on: &'static str,
    pub auto_input_mode_off: &'static str,
    pub selection_tooltip: &'static str,
    pub open_bar: &'static str,
    pub chat_input_lang: &'static str,
    pub chat_output_lang: &'static str,
    pub reading_tooltip_lang: &'static str,
    pub auto_detect: &'static str,
    pub more_languages: &'static str,
    pub tone_menu: &'static str,
    pub tone_neutral: &'static str,
    pub tone_formal: &'static str,
    pub tone_casual: &'static str,
    pub ui_language_menu: &'static str,
    pub ui_language_auto: &'static str,
    pub settings: &'static str,
    pub quit: &'static str,
}

fn canonical_locale_or_en(lower_hyphen: &str) -> &'static str {
    if lower_hyphen == "en" || lower_hyphen.starts_with("en-") {
        "en"
    } else if lower_hyphen == "vi" || lower_hyphen.starts_with("vi-") {
        "vi"
    } else if lower_hyphen == "zh" || lower_hyphen.starts_with("zh-") {
        "zh-CN"
    } else if lower_hyphen == "ja" || lower_hyphen.starts_with("ja-") {
        "ja"
    } else if lower_hyphen == "ko" || lower_hyphen.starts_with("ko-") {
        "ko"
    } else if lower_hyphen == "es" || lower_hyphen.starts_with("es-") {
        "es"
    } else if lower_hyphen == "fr" || lower_hyphen.starts_with("fr-") {
        "fr"
    } else if lower_hyphen == "pt" || lower_hyphen.starts_with("pt-") {
        "pt"
    } else if lower_hyphen == "ru" || lower_hyphen.starts_with("ru-") {
        "ru"
    } else if lower_hyphen == "id"
        || lower_hyphen == "in"
        || lower_hyphen.starts_with("id-")
        || lower_hyphen.starts_with("in-")
    {
        "id"
    } else {
        "en"
    }
}

/// Normalizes a UI language preference to `"auto"` or one of `SUPPORTED_UI_LOCALES`,
/// falling back to `"en"` for empty or unrecognized values.
pub fn normalize_ui_language(raw: &str) -> String {
    let cleaned = raw.trim().to_ascii_lowercase().replace('_', "-");
    if cleaned == "auto" {
        return "auto".to_string();
    }
    canonical_locale_or_en(&cleaned).to_string()
}

fn map_os_locale_tag(tag: &str) -> &'static str {
    let base = tag
        .split(['.', '@'])
        .next()
        .unwrap_or("")
        .trim()
        .to_ascii_lowercase()
        .replace('_', "-");
    canonical_locale_or_en(&base)
}

#[cfg(target_os = "macos")]
fn macos_preferred_language() -> Option<String> {
    use std::ffi::CStr;
    use std::os::raw::c_char;

    use objc2::runtime::AnyObject;

    objc2::rc::autoreleasepool(|_| unsafe {
        let cls = objc2::class!(NSLocale);
        let langs: *const AnyObject = objc2::msg_send![cls, preferredLanguages];
        if langs.is_null() {
            return None;
        }
        let first: *const AnyObject = objc2::msg_send![langs, firstObject];
        if first.is_null() {
            return None;
        }
        let utf8: *const c_char = objc2::msg_send![first, UTF8String];
        if utf8.is_null() {
            return None;
        }
        Some(CStr::from_ptr(utf8).to_string_lossy().into_owned())
    })
}

fn detect_env_locale() -> Option<String> {
    for key in ["LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(val) = std::env::var(key) {
            let trimmed = val.trim();
            if !trimmed.is_empty() && trimmed != "C" && trimmed != "POSIX" {
                return Some(trimmed.to_string());
            }
        }
    }
    None
}

/// Detects the OS UI locale and maps it to one of the 10 supported locales (fallback `"en"`).
pub fn detect_os_ui_locale() -> &'static str {
    #[cfg(target_os = "macos")]
    if let Some(tag) = macos_preferred_language() {
        return map_os_locale_tag(&tag);
    }

    if let Some(tag) = detect_env_locale() {
        return map_os_locale_tag(&tag);
    }

    "en"
}

/// Resolves `"auto"` or any `uiLanguage` value to a concrete static locale in `SUPPORTED_UI_LOCALES`.
pub fn resolve_ui_locale(ui_language: &str) -> &'static str {
    let trimmed = ui_language.trim();
    if trimmed.eq_ignore_ascii_case("auto") {
        return detect_os_ui_locale();
    }
    let cleaned = trimmed.to_ascii_lowercase().replace('_', "-");
    canonical_locale_or_en(&cleaned)
}

pub fn ui_language_display_name(locale: &str) -> &'static str {
    match locale {
        "en" => "English",
        "vi" => "Tiếng Việt",
        "zh-CN" => "中文 (简体)",
        "ja" => "日本語",
        "ko" => "한국어",
        "es" => "Español",
        "fr" => "Français",
        "pt" => "Português",
        "ru" => "Русский",
        "id" => "Bahasa Indonesia",
        _ => "English",
    }
}

pub fn usage_prefix(target_lang: &str) -> &'static str {
    match target_lang {
        "vi" => "Cách dùng",
        "zh-CN" | "zh-TW" => "用法",
        "ja" => "用法",
        "ko" => "용법",
        "es" | "pt" => "Uso",
        "fr" => "Usage",
        "ru" => "Употребление",
        "id" => "Penggunaan",
        _ => "Usage",
    }
}

pub fn nuances_prefix(target_lang: &str) -> &'static str {
    match target_lang {
        "vi" => "Sắc thái / từ đồng nghĩa",
        "zh-CN" | "zh-TW" => "近义词 / 语感",
        "ja" => "ニュアンス / 類義語",
        "ko" => "뉘앙스 / 유의어",
        "es" => "Matices / sinónimos",
        "fr" => "Nuances / synonymes",
        "pt" => "Nuances / sinônimos",
        "ru" => "Оттенки / синонимы",
        "id" => "Nuansa / sinonim",
        _ => "Nuances / synonyms",
    }
}

pub fn tray_strings(locale: &str) -> TrayStrings {
    match resolve_ui_locale(locale) {
        "vi" => TrayStrings {
            auto_input_mode_on: "Chế độ tự điền: BẬT",
            auto_input_mode_off: "Chế độ tự điền: TẮT",
            selection_tooltip: "Dịch khi bôi đen bằng chuột (Tooltip)",
            open_bar: "Mở thanh dịch nhanh",
            chat_input_lang: "Ngôn ngữ gõ Chat",
            chat_output_lang: "Ngôn ngữ đích Chat",
            reading_tooltip_lang: "Ngôn ngữ đọc (Bôi đen)",
            auto_detect: "Tự phát hiện",
            more_languages: "Thêm ngôn ngữ... (Cài đặt)",
            tone_menu: "Văn phong",
            tone_neutral: "Trung tính",
            tone_formal: "Trang trọng",
            tone_casual: "Thân mật",
            ui_language_menu: "Ngôn ngữ giao diện",
            ui_language_auto: "Tự động (Hệ thống)",
            settings: "Cài đặt...",
            quit: "Thoát QuickTranslate",
        },
        "zh-CN" => TrayStrings {
            auto_input_mode_on: "自动输入模式：开启",
            auto_input_mode_off: "自动输入模式：关闭",
            selection_tooltip: "划词翻译悬浮窗 (高亮即译)",
            open_bar: "打开翻译栏",
            chat_input_lang: "输入语言 (聊天)",
            chat_output_lang: "目标语言 (聊天)",
            reading_tooltip_lang: "划词目标语言",
            auto_detect: "自动检测",
            more_languages: "更多语言... (设置)",
            tone_menu: "语气风格",
            tone_neutral: "中性",
            tone_formal: "正式",
            tone_casual: "随和",
            ui_language_menu: "界面语言",
            ui_language_auto: "自动（系统）",
            settings: "设置...",
            quit: "退出 QuickTranslate",
        },
        "ja" => TrayStrings {
            auto_input_mode_on: "自動入力モード: ON",
            auto_input_mode_off: "自動入力モード: OFF",
            selection_tooltip: "選択テキスト翻訳 (ハイライトで翻訳)",
            open_bar: "翻訳バーを開く",
            chat_input_lang: "入力言語 (チャット)",
            chat_output_lang: "出力言語 (チャット)",
            reading_tooltip_lang: "選択翻訳の言語",
            auto_detect: "自動検出",
            more_languages: "その他の言語... (設定)",
            tone_menu: "トーン",
            tone_neutral: "標準",
            tone_formal: "フォーマル",
            tone_casual: "カジュアル",
            ui_language_menu: "表示言語",
            ui_language_auto: "自動 (システム)",
            settings: "設定...",
            quit: "QuickTranslate を終了",
        },
        "ko" => TrayStrings {
            auto_input_mode_on: "자동 입력 모드: 켜짐",
            auto_input_mode_off: "자동 입력 모드: 꺼짐",
            selection_tooltip: "마우스 드래그 번역 (선택 시 번역)",
            open_bar: "번역 바 열기",
            chat_input_lang: "입력 언어 (채팅)",
            chat_output_lang: "출력 언어 (채팅)",
            reading_tooltip_lang: "선택 번역 언어",
            auto_detect: "자동 감지",
            more_languages: "더 많은 언어... (설정)",
            tone_menu: "어조",
            tone_neutral: "중립",
            tone_formal: "격식체",
            tone_casual: "일상체",
            ui_language_menu: "UI 언어",
            ui_language_auto: "자동 (시스템)",
            settings: "설정...",
            quit: "QuickTranslate 종료",
        },
        "es" => TrayStrings {
            auto_input_mode_on: "Modo de entrada automática: ON",
            auto_input_mode_off: "Modo de entrada automática: OFF",
            selection_tooltip: "Traducción al seleccionar texto",
            open_bar: "Abrir barra de traducción",
            chat_input_lang: "Idioma de entrada (Chat)",
            chat_output_lang: "Idioma de salida (Chat)",
            reading_tooltip_lang: "Idioma al seleccionar",
            auto_detect: "Detección automática",
            more_languages: "Más idiomas... (Ajustes)",
            tone_menu: "Tono",
            tone_neutral: "Neutro",
            tone_formal: "Formal",
            tone_casual: "Informal",
            ui_language_menu: "Idioma de la interfaz",
            ui_language_auto: "Automático (Sistema)",
            settings: "Ajustes...",
            quit: "Salir de QuickTranslate",
        },
        "fr" => TrayStrings {
            auto_input_mode_on: "Mode saisie auto : ON",
            auto_input_mode_off: "Mode saisie auto : OFF",
            selection_tooltip: "Traduction à la sélection (Infobulle)",
            open_bar: "Ouvrir la barre de traduction",
            chat_input_lang: "Langue de saisie (Chat)",
            chat_output_lang: "Langue cible (Chat)",
            reading_tooltip_lang: "Langue de lecture (Sélection)",
            auto_detect: "Détection automatique",
            more_languages: "Plus de langues... (Paramètres)",
            tone_menu: "Ton",
            tone_neutral: "Neutre",
            tone_formal: "Formel",
            tone_casual: "Décontracté",
            ui_language_menu: "Langue de l'interface",
            ui_language_auto: "Auto (Système)",
            settings: "Paramètres...",
            quit: "Quitter QuickTranslate",
        },
        "pt" => TrayStrings {
            auto_input_mode_on: "Modo de entrada automática: ON",
            auto_input_mode_off: "Modo de entrada automática: OFF",
            selection_tooltip: "Traduzir ao selecionar texto",
            open_bar: "Abrir barra de tradução",
            chat_input_lang: "Idioma de entrada (Chat)",
            chat_output_lang: "Idioma de saída (Chat)",
            reading_tooltip_lang: "Idioma de leitura (Seleção)",
            auto_detect: "Detecção automática",
            more_languages: "Mais idiomas... (Definições)",
            tone_menu: "Tom",
            tone_neutral: "Neutro",
            tone_formal: "Formal",
            tone_casual: "Informal",
            ui_language_menu: "Idioma da interface",
            ui_language_auto: "Automático (Sistema)",
            settings: "Definições...",
            quit: "Sair do QuickTranslate",
        },
        "ru" => TrayStrings {
            auto_input_mode_on: "Авто-ввод: ВКЛ",
            auto_input_mode_off: "Авто-ввод: ВЫКЛ",
            selection_tooltip: "Перевод выделенного текста",
            open_bar: "Открыть панель перевода",
            chat_input_lang: "Язык ввода (Чат)",
            chat_output_lang: "Язык перевода (Чат)",
            reading_tooltip_lang: "Язык при выделении",
            auto_detect: "Автоопределение",
            more_languages: "Другие языки... (Настройки)",
            tone_menu: "Тон",
            tone_neutral: "Нейтральный",
            tone_formal: "Официальный",
            tone_casual: "Разговорный",
            ui_language_menu: "Язык интерфейса",
            ui_language_auto: "Авто (Система)",
            settings: "Настройки...",
            quit: "Выйти из QuickTranslate",
        },
        "id" => TrayStrings {
            auto_input_mode_on: "Mode Input Otomatis: ON",
            auto_input_mode_off: "Mode Input Otomatis: OFF",
            selection_tooltip: "Terjemahan Sorot Mouse (Tooltip)",
            open_bar: "Buka Bilah Terjemahan",
            chat_input_lang: "Bahasa Input (Chat)",
            chat_output_lang: "Bahasa Target (Chat)",
            reading_tooltip_lang: "Bahasa Sorot Teks",
            auto_detect: "Deteksi Otomatis",
            more_languages: "Bahasa Lainnya... (Pengaturan)",
            tone_menu: "Gaya Bahasa",
            tone_neutral: "Netral",
            tone_formal: "Formal",
            tone_casual: "Santai",
            ui_language_menu: "Bahasa Antarmuka",
            ui_language_auto: "Otomatis (Sistem)",
            settings: "Pengaturan...",
            quit: "Keluar dari QuickTranslate",
        },
        _ => TrayStrings {
            auto_input_mode_on: "Auto Input Mode: ON",
            auto_input_mode_off: "Auto Input Mode: OFF",
            selection_tooltip: "Mouse Selection Tooltip (Highlight to Translate)",
            open_bar: "Open Translate Bar",
            chat_input_lang: "Chat Input Language",
            chat_output_lang: "Chat Output Language",
            reading_tooltip_lang: "Reading Tooltip Language",
            auto_detect: "Auto Detect",
            more_languages: "More Languages... (Settings)",
            tone_menu: "Tone",
            tone_neutral: "Neutral",
            tone_formal: "Formal",
            tone_casual: "Casual",
            ui_language_menu: "UI Language",
            ui_language_auto: "Auto (System)",
            settings: "Settings...",
            quit: "Quit QuickTranslate",
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_ui_languages_and_defaults_unknown_to_en() {
        assert_eq!(normalize_ui_language("auto"), "auto");
        assert_eq!(normalize_ui_language("  AUTO "), "auto");
        assert_eq!(normalize_ui_language("en-US"), "en");
        assert_eq!(normalize_ui_language("en_GB"), "en");
        assert_eq!(normalize_ui_language("vi-VN"), "vi");
        assert_eq!(normalize_ui_language("zh"), "zh-CN");
        assert_eq!(normalize_ui_language("zh-TW"), "zh-CN");
        assert_eq!(normalize_ui_language("zh-Hans"), "zh-CN");
        assert_eq!(normalize_ui_language("zh_Hant"), "zh-CN");
        assert_eq!(normalize_ui_language("ja-JP"), "ja");
        assert_eq!(normalize_ui_language("ko_KR"), "ko");
        assert_eq!(normalize_ui_language("es-MX"), "es");
        assert_eq!(normalize_ui_language("fr-CA"), "fr");
        assert_eq!(normalize_ui_language("pt-BR"), "pt");
        assert_eq!(normalize_ui_language("ru-RU"), "ru");
        assert_eq!(normalize_ui_language("in-ID"), "id");
        assert_eq!(normalize_ui_language("id"), "id");
        assert_eq!(normalize_ui_language(""), "en");
        assert_eq!(normalize_ui_language("xx-unknown"), "en");
    }

    #[test]
    fn all_supported_locales_have_non_empty_tray_strings_and_prefixes() {
        for locale in SUPPORTED_UI_LOCALES {
            let s = tray_strings(locale);
            assert!(!s.auto_input_mode_on.is_empty());
            assert!(!s.auto_input_mode_off.is_empty());
            assert!(!s.selection_tooltip.is_empty());
            assert!(!s.open_bar.is_empty());
            assert!(!s.chat_input_lang.is_empty());
            assert!(!s.chat_output_lang.is_empty());
            assert!(!s.reading_tooltip_lang.is_empty());
            assert!(!s.auto_detect.is_empty());
            assert!(!s.more_languages.is_empty());
            assert!(!s.tone_menu.is_empty());
            assert!(!s.ui_language_menu.is_empty());
            assert!(!s.ui_language_auto.is_empty());
            assert!(!s.settings.is_empty());
            assert!(!s.quit.is_empty());
            assert!(!usage_prefix(locale).is_empty());
            assert!(!nuances_prefix(locale).is_empty());
            assert!(!ui_language_display_name(locale).is_empty());
        }
        assert_eq!(map_os_locale_tag("vi_VN.UTF-8"), "vi");
        assert_eq!(map_os_locale_tag("zh_CN@hans"), "zh-CN");
        assert_eq!(map_os_locale_tag("C"), "en");
    }
}
