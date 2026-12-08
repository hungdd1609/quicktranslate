use std::sync::Mutex;

use tauri::menu::{CheckMenuItem, IsMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::config::{AppSettings, Tone};
use crate::error::AppError;
use crate::i18n::{self, TrayStrings, SUPPORTED_UI_LOCALES};
use crate::language_catalog::{
    language_english_name, push_recent_language, AUTO_CODE, DEFAULT_RECENT_LANGUAGES,
};
use crate::orchestrator::{self, AppState};

#[cfg(target_os = "macos")]
const TRAY_ICON_BOTH_ON: &[u8] = include_bytes!("../icons/tray-macos-both-on.png");
#[cfg(target_os = "macos")]
const TRAY_ICON_INPUT_ON: &[u8] = include_bytes!("../icons/tray-macos-input-on.png");
#[cfg(target_os = "macos")]
const TRAY_ICON_SCAN_ON: &[u8] = include_bytes!("../icons/tray-macos-scan-on.png");
#[cfg(target_os = "macos")]
const TRAY_ICON_BOTH_OFF: &[u8] = include_bytes!("../icons/tray-macos-both-off.png");

#[cfg(not(target_os = "macos"))]
const TRAY_ICON_BOTH_ON: &[u8] = include_bytes!("../icons/tray-win-both-on.png");
#[cfg(not(target_os = "macos"))]
const TRAY_ICON_INPUT_ON: &[u8] = include_bytes!("../icons/tray-win-input-on.png");
#[cfg(not(target_os = "macos"))]
const TRAY_ICON_SCAN_ON: &[u8] = include_bytes!("../icons/tray-win-scan-on.png");
#[cfg(not(target_os = "macos"))]
const TRAY_ICON_BOTH_OFF: &[u8] = include_bytes!("../icons/tray-win-both-off.png");
const TRAY_ID: &str = "quicktranslate-tray";
const TRAY_LANG_SLOT_COUNT: usize = 10;

const ID_TOGGLE_AUTO_INTERCEPT: &str = "tray_toggle_auto_intercept";
const ID_SELECTION_TRANSLATE: &str = "tray_selection_translate";
const ID_OPEN_BAR: &str = "tray_open_bar";
const ID_OPEN_SETTINGS: &str = "tray_open_settings";
const ID_QUIT: &str = "tray_quit";

const ID_SRC_AUTO: &str = "tray_src_auto";
const SRC_SLOT_PREFIX: &str = "tray_src_slot_";
const TGT_SLOT_PREFIX: &str = "tray_tgt_slot_";
const SEL_SLOT_PREFIX: &str = "tray_sel_slot_";
const ID_MORE_LANGUAGES_SRC: &str = "tray_more_languages_src";
const ID_MORE_LANGUAGES_TGT: &str = "tray_more_languages_tgt";
const ID_MORE_LANGUAGES_SEL: &str = "tray_more_languages_sel";

const ID_TONE_NEUTRAL: &str = "tray_tone_neutral";
const ID_TONE_FORMAL: &str = "tray_tone_formal";
const ID_TONE_CASUAL: &str = "tray_tone_casual";

const ID_UI_LANG_AUTO: &str = "tray_ui_lang_auto";
const UI_LANG_PREFIX: &str = "tray_ui_lang_";

pub struct TrayMenuHandles {
    toggle_auto_intercept: MenuItem<Wry>,
    selection_translate: CheckMenuItem<Wry>,
    open_bar: MenuItem<Wry>,
    source_submenu: Submenu<Wry>,
    target_submenu: Submenu<Wry>,
    selection_submenu: Submenu<Wry>,
    tone_submenu: Submenu<Wry>,
    ui_lang_submenu: Submenu<Wry>,
    src_auto: CheckMenuItem<Wry>,
    src_slots: Vec<CheckMenuItem<Wry>>,
    src_codes: Mutex<Vec<String>>,
    src_more: MenuItem<Wry>,
    tgt_slots: Vec<CheckMenuItem<Wry>>,
    tgt_codes: Mutex<Vec<String>>,
    tgt_more: MenuItem<Wry>,
    sel_slots: Vec<CheckMenuItem<Wry>>,
    sel_codes: Mutex<Vec<String>>,
    sel_more: MenuItem<Wry>,
    tone_neutral: CheckMenuItem<Wry>,
    tone_formal: CheckMenuItem<Wry>,
    tone_casual: CheckMenuItem<Wry>,
    ui_lang_auto: CheckMenuItem<Wry>,
    ui_lang_items: Vec<(String, CheckMenuItem<Wry>)>,
    open_settings: MenuItem<Wry>,
    quit: MenuItem<Wry>,
}

fn format_tray_language_label(code: &str) -> String {
    if code == AUTO_CODE {
        return "Auto Detect".to_string();
    }
    format!("{} ({})", language_english_name(code), code.to_uppercase())
}

fn tray_display_codes(recent: &[String], active_code: Option<&str>) -> Vec<String> {
    let mut base = recent.to_vec();
    for fallback in DEFAULT_RECENT_LANGUAGES {
        if base.len() >= TRAY_LANG_SLOT_COUNT {
            break;
        }
        if !base.iter().any(|c| c == fallback) {
            base.push(fallback.to_string());
        }
    }

    if let Some(active) = active_code {
        if active != AUTO_CODE
            && !base
                .iter()
                .take(TRAY_LANG_SLOT_COUNT)
                .any(|c| c == active)
        {
            base = push_recent_language(&base, active, TRAY_LANG_SLOT_COUNT);
        }
    }

    base.truncate(TRAY_LANG_SLOT_COUNT);
    while base.len() < TRAY_LANG_SLOT_COUNT {
        if let Some(next_default) = DEFAULT_RECENT_LANGUAGES
            .iter()
            .find(|d| !base.iter().any(|c| c == *d))
        {
            base.push((*next_default).to_string());
        } else {
            break;
        }
    }
    base
}

fn normalize_tray_accelerator(raw: &str) -> Option<String> {
    let normalized = orchestrator::normalize_shortcut_str(raw);
    if normalized.trim().is_empty() {
        None
    } else {
        Some(normalized)
    }
}

fn auto_mode_menu_label(strings: &TrayStrings, enabled: bool) -> &'static str {
    if enabled {
        strings.auto_input_mode_on
    } else {
        strings.auto_input_mode_off
    }
}

fn tray_icon_bytes(input_on: bool, scan_on: bool) -> &'static [u8] {
    match (input_on, scan_on) {
        (true, true) => TRAY_ICON_BOTH_ON,
        (true, false) => TRAY_ICON_INPUT_ON,
        (false, true) => TRAY_ICON_SCAN_ON,
        (false, false) => TRAY_ICON_BOTH_OFF,
    }
}

fn format_tray_tooltip(input_on: bool, scan_on: bool) -> String {
    format!(
        "QuickTranslate — Input: {} • Scan: {}",
        if input_on { "ON" } else { "OFF" },
        if scan_on { "ON" } else { "OFF" }
    )
}

fn sync_tray_visual_indicator(
    tray: &tauri::tray::TrayIcon<Wry>,
    input_on: bool,
    scan_on: bool,
) {
    if let Ok(icon) = tauri::image::Image::from_bytes(tray_icon_bytes(input_on, scan_on)) {
        let _ = tray.set_icon(Some(icon));
        let _ = tray.set_icon_as_template(cfg!(target_os = "macos"));
    }
    #[cfg(target_os = "macos")]
    {
        let _ = tray.set_title(Option::<&str>::None);
    }
    let _ = tray.set_tooltip(Some(format_tray_tooltip(input_on, scan_on)));
}

pub fn init_tray(app: &AppHandle, initial: &AppSettings) -> Result<TrayMenuHandles, AppError> {
    let strings = i18n::tray_strings(i18n::resolve_ui_locale(&initial.ui_language));

    let toggle_auto_intercept = MenuItem::with_id(
        app,
        ID_TOGGLE_AUTO_INTERCEPT,
        auto_mode_menu_label(&strings, initial.auto_intercept_enabled),
        true,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    if let Some(accel) = normalize_tray_accelerator(&initial.toggle_mode_hotkey) {
        let _ = toggle_auto_intercept.set_accelerator(Some(accel.as_str()));
    }

    let selection_translate = CheckMenuItem::with_id(
        app,
        ID_SELECTION_TRANSLATE,
        strings.selection_tooltip,
        true,
        initial.selection_translate_enabled,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    if let Some(accel) = normalize_tray_accelerator(&initial.toggle_selection_hotkey) {
        let _ = selection_translate.set_accelerator(Some(accel.as_str()));
    }

    let open_bar = MenuItem::with_id(app, ID_OPEN_BAR, strings.open_bar, true, None::<&str>)
        .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    if let Some(accel) = normalize_tray_accelerator(&initial.hotkey) {
        let _ = open_bar.set_accelerator(Some(accel.as_str()));
    }

    let src_auto = CheckMenuItem::with_id(
        app,
        ID_SRC_AUTO,
        strings.auto_detect,
        true,
        initial.source_lang == AUTO_CODE,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let src_codes_list = tray_display_codes(
        &initial.recent_languages,
        (initial.source_lang != AUTO_CODE).then_some(initial.source_lang.as_str()),
    );
    let mut src_slots = Vec::with_capacity(src_codes_list.len());
    for (idx, code) in src_codes_list.iter().enumerate() {
        let item = CheckMenuItem::with_id(
            app,
            format!("{SRC_SLOT_PREFIX}{idx}"),
            format_tray_language_label(code),
            true,
            initial.source_lang == *code,
            None::<&str>,
        )
        .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
        src_slots.push(item);
    }
    let src_sep = PredefinedMenuItem::separator(app)
        .map_err(|e| AppError::ConfigError(format!("Tray separator error: {e}")))?;
    let src_more = MenuItem::with_id(
        app,
        ID_MORE_LANGUAGES_SRC,
        strings.more_languages,
        true,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let mut src_items: Vec<&dyn IsMenuItem<Wry>> = Vec::with_capacity(src_slots.len() + 3);
    src_items.push(&src_auto);
    for slot in &src_slots {
        src_items.push(slot);
    }
    src_items.push(&src_sep);
    src_items.push(&src_more);

    let source_submenu = Submenu::with_items(app, strings.chat_input_lang, true, &src_items)
        .map_err(|e| AppError::ConfigError(format!("Tray submenu error: {e}")))?;

    let tgt_codes_list =
        tray_display_codes(&initial.recent_languages, Some(initial.target_lang.as_str()));
    let mut tgt_slots = Vec::with_capacity(tgt_codes_list.len());
    for (idx, code) in tgt_codes_list.iter().enumerate() {
        let item = CheckMenuItem::with_id(
            app,
            format!("{TGT_SLOT_PREFIX}{idx}"),
            format_tray_language_label(code),
            true,
            initial.target_lang == *code,
            None::<&str>,
        )
        .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
        tgt_slots.push(item);
    }
    let tgt_sep = PredefinedMenuItem::separator(app)
        .map_err(|e| AppError::ConfigError(format!("Tray separator error: {e}")))?;
    let tgt_more = MenuItem::with_id(
        app,
        ID_MORE_LANGUAGES_TGT,
        strings.more_languages,
        true,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let mut tgt_items: Vec<&dyn IsMenuItem<Wry>> = Vec::with_capacity(tgt_slots.len() + 2);
    for slot in &tgt_slots {
        tgt_items.push(slot);
    }
    tgt_items.push(&tgt_sep);
    tgt_items.push(&tgt_more);

    let target_submenu = Submenu::with_items(app, strings.chat_output_lang, true, &tgt_items)
        .map_err(|e| AppError::ConfigError(format!("Tray submenu error: {e}")))?;

    let sel_codes_list = tray_display_codes(
        &initial.recent_languages,
        Some(initial.selection_target_lang.as_str()),
    );
    let mut sel_slots = Vec::with_capacity(sel_codes_list.len());
    for (idx, code) in sel_codes_list.iter().enumerate() {
        let item = CheckMenuItem::with_id(
            app,
            format!("{SEL_SLOT_PREFIX}{idx}"),
            format_tray_language_label(code),
            true,
            initial.selection_target_lang == *code,
            None::<&str>,
        )
        .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
        sel_slots.push(item);
    }
    let sel_sep = PredefinedMenuItem::separator(app)
        .map_err(|e| AppError::ConfigError(format!("Tray separator error: {e}")))?;
    let sel_more = MenuItem::with_id(
        app,
        ID_MORE_LANGUAGES_SEL,
        strings.more_languages,
        true,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let mut sel_items: Vec<&dyn IsMenuItem<Wry>> = Vec::with_capacity(sel_slots.len() + 2);
    for slot in &sel_slots {
        sel_items.push(slot);
    }
    sel_items.push(&sel_sep);
    sel_items.push(&sel_more);

    let selection_submenu =
        Submenu::with_items(app, strings.reading_tooltip_lang, true, &sel_items)
            .map_err(|e| AppError::ConfigError(format!("Tray submenu error: {e}")))?;

    let tone_neutral = CheckMenuItem::with_id(
        app,
        ID_TONE_NEUTRAL,
        strings.tone_neutral,
        true,
        initial.tone == Tone::Neutral,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let tone_formal = CheckMenuItem::with_id(
        app,
        ID_TONE_FORMAL,
        strings.tone_formal,
        true,
        initial.tone == Tone::Formal,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let tone_casual = CheckMenuItem::with_id(
        app,
        ID_TONE_CASUAL,
        strings.tone_casual,
        true,
        initial.tone == Tone::Casual,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let tone_submenu = Submenu::with_items(
        app,
        strings.tone_menu,
        true,
        &[&tone_neutral, &tone_formal, &tone_casual],
    )
    .map_err(|e| AppError::ConfigError(format!("Tray submenu error: {e}")))?;

    let ui_lang_auto = CheckMenuItem::with_id(
        app,
        ID_UI_LANG_AUTO,
        strings.ui_language_auto,
        true,
        initial.ui_language.eq_ignore_ascii_case("auto"),
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let ui_lang_sep = PredefinedMenuItem::separator(app)
        .map_err(|e| AppError::ConfigError(format!("Tray separator error: {e}")))?;

    let mut ui_lang_items = Vec::with_capacity(SUPPORTED_UI_LOCALES.len());
    for code in SUPPORTED_UI_LOCALES {
        let item = CheckMenuItem::with_id(
            app,
            format!("{UI_LANG_PREFIX}{code}"),
            i18n::ui_language_display_name(code),
            true,
            initial.ui_language == code,
            None::<&str>,
        )
        .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
        ui_lang_items.push((code.to_string(), item));
    }

    let mut ui_lang_menu_refs: Vec<&dyn IsMenuItem<Wry>> =
        Vec::with_capacity(ui_lang_items.len() + 2);
    ui_lang_menu_refs.push(&ui_lang_auto);
    ui_lang_menu_refs.push(&ui_lang_sep);
    for (_, item) in &ui_lang_items {
        ui_lang_menu_refs.push(item);
    }

    let ui_lang_submenu =
        Submenu::with_items(app, strings.ui_language_menu, true, &ui_lang_menu_refs)
            .map_err(|e| AppError::ConfigError(format!("Tray submenu error: {e}")))?;

    let sep1 = PredefinedMenuItem::separator(app)
        .map_err(|e| AppError::ConfigError(format!("Tray separator error: {e}")))?;
    let sep2 = PredefinedMenuItem::separator(app)
        .map_err(|e| AppError::ConfigError(format!("Tray separator error: {e}")))?;

    let open_settings = MenuItem::with_id(
        app,
        ID_OPEN_SETTINGS,
        strings.settings,
        true,
        Some("CommandOrControl+Comma"),
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let quit = MenuItem::with_id(
        app,
        ID_QUIT,
        strings.quit,
        true,
        Some("CommandOrControl+Q"),
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_auto_intercept,
            &selection_translate,
            &open_bar,
            &sep1,
            &source_submenu,
            &target_submenu,
            &selection_submenu,
            &tone_submenu,
            &sep2,
            &ui_lang_submenu,
            &open_settings,
            &quit,
        ],
    )
    .map_err(|e| AppError::ConfigError(format!("Tray build error: {e}")))?;

    let icon = tauri::image::Image::from_bytes(tray_icon_bytes(
        initial.auto_intercept_enabled,
        initial.selection_translate_enabled,
    ))
    .map_err(|e| AppError::ConfigError(format!("Tray icon load error: {e}")))?;

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip(format_tray_tooltip(
            initial.auto_intercept_enabled,
            initial.selection_translate_enabled,
        ))
        .menu(&menu)
        .on_menu_event(|app, event| {
            handle_tray_menu_event(app, event.id().as_ref());
        })
        .build(app)
        .map_err(|e| AppError::ConfigError(format!("Tray icon creation error: {e}")))?;

    let _ = tray;

    Ok(TrayMenuHandles {
        toggle_auto_intercept,
        selection_translate,
        open_bar,
        source_submenu,
        target_submenu,
        selection_submenu,
        tone_submenu,
        ui_lang_submenu,
        src_auto,
        src_slots,
        src_codes: Mutex::new(src_codes_list),
        src_more,
        tgt_slots,
        tgt_codes: Mutex::new(tgt_codes_list),
        tgt_more,
        sel_slots,
        sel_codes: Mutex::new(sel_codes_list),
        sel_more,
        tone_neutral,
        tone_formal,
        tone_casual,
        ui_lang_auto,
        ui_lang_items,
        open_settings,
        quit,
    })
}

pub fn sync_tray_menu(app: &AppHandle, handles: &TrayMenuHandles, settings: &AppSettings) {
    let strings = i18n::tray_strings(i18n::resolve_ui_locale(&settings.ui_language));

    let _ = handles
        .toggle_auto_intercept
        .set_text(auto_mode_menu_label(
            &strings,
            settings.auto_intercept_enabled,
        ));
    let toggle_accel = normalize_tray_accelerator(&settings.toggle_mode_hotkey);
    let _ = handles
        .toggle_auto_intercept
        .set_accelerator(toggle_accel.as_deref());
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        sync_tray_visual_indicator(
            &tray,
            settings.auto_intercept_enabled,
            settings.selection_translate_enabled,
        );
    }

    let _ = handles.selection_translate.set_text(strings.selection_tooltip);
    let _ = handles
        .selection_translate
        .set_checked(settings.selection_translate_enabled);
    let sel_accel = normalize_tray_accelerator(&settings.toggle_selection_hotkey);
    let _ = handles
        .selection_translate
        .set_accelerator(sel_accel.as_deref());

    let _ = handles.open_bar.set_text(strings.open_bar);
    let bar_accel = normalize_tray_accelerator(&settings.hotkey);
    let _ = handles.open_bar.set_accelerator(bar_accel.as_deref());
    let _ = handles.source_submenu.set_text(strings.chat_input_lang);
    let _ = handles.target_submenu.set_text(strings.chat_output_lang);
    let _ = handles.selection_submenu.set_text(strings.reading_tooltip_lang);
    let _ = handles.tone_submenu.set_text(strings.tone_menu);
    let _ = handles.ui_lang_submenu.set_text(strings.ui_language_menu);
    let _ = handles.src_more.set_text(strings.more_languages);
    let _ = handles.tgt_more.set_text(strings.more_languages);
    let _ = handles.sel_more.set_text(strings.more_languages);
    let _ = handles.open_settings.set_text(strings.settings);
    let _ = handles.quit.set_text(strings.quit);

    let _ = handles.src_auto.set_text(strings.auto_detect);
    let _ = handles
        .src_auto
        .set_checked(settings.source_lang == AUTO_CODE);

    let src_codes_list = tray_display_codes(
        &settings.recent_languages,
        (settings.source_lang != AUTO_CODE).then_some(settings.source_lang.as_str()),
    );
    if let Ok(mut guard) = handles.src_codes.lock() {
        *guard = src_codes_list.clone();
    }
    for (idx, slot) in handles.src_slots.iter().enumerate() {
        if let Some(code) = src_codes_list.get(idx) {
            let _ = slot.set_text(format_tray_language_label(code));
            let _ = slot.set_checked(settings.source_lang == *code);
        }
    }

    let tgt_codes_list =
        tray_display_codes(&settings.recent_languages, Some(settings.target_lang.as_str()));
    if let Ok(mut guard) = handles.tgt_codes.lock() {
        *guard = tgt_codes_list.clone();
    }
    for (idx, slot) in handles.tgt_slots.iter().enumerate() {
        if let Some(code) = tgt_codes_list.get(idx) {
            let _ = slot.set_text(format_tray_language_label(code));
            let _ = slot.set_checked(settings.target_lang == *code);
        }
    }

    let sel_codes_list = tray_display_codes(
        &settings.recent_languages,
        Some(settings.selection_target_lang.as_str()),
    );
    if let Ok(mut guard) = handles.sel_codes.lock() {
        *guard = sel_codes_list.clone();
    }
    for (idx, slot) in handles.sel_slots.iter().enumerate() {
        if let Some(code) = sel_codes_list.get(idx) {
            let _ = slot.set_text(format_tray_language_label(code));
            let _ = slot.set_checked(settings.selection_target_lang == *code);
        }
    }

    let _ = handles.tone_neutral.set_text(strings.tone_neutral);
    let _ = handles.tone_neutral.set_checked(settings.tone == Tone::Neutral);
    let _ = handles.tone_formal.set_text(strings.tone_formal);
    let _ = handles.tone_formal.set_checked(settings.tone == Tone::Formal);
    let _ = handles.tone_casual.set_text(strings.tone_casual);
    let _ = handles.tone_casual.set_checked(settings.tone == Tone::Casual);

    let is_auto = settings.ui_language.eq_ignore_ascii_case("auto");
    let _ = handles.ui_lang_auto.set_text(strings.ui_language_auto);
    let _ = handles.ui_lang_auto.set_checked(is_auto);
    for (code, item) in &handles.ui_lang_items {
        let _ = item.set_checked(!is_auto && settings.ui_language == *code);
    }
}

#[derive(Clone, Copy)]
enum TrayLangKind {
    Source,
    Target,
    Selection,
}

fn lookup_slot_code(app: &AppHandle, kind: TrayLangKind, idx: usize) -> Option<String> {
    let state = app.state::<AppState>();
    let guard = state.tray_handles.lock().ok()?;
    let handles = guard.as_ref()?;
    let codes = match kind {
        TrayLangKind::Source => handles.src_codes.lock().ok()?,
        TrayLangKind::Target => handles.tgt_codes.lock().ok()?,
        TrayLangKind::Selection => handles.sel_codes.lock().ok()?,
    };
    codes.get(idx).cloned()
}

fn handle_tray_menu_event(app: &AppHandle, id: &str) {
    let res = if let Some(slot_str) = id.strip_prefix(SRC_SLOT_PREFIX) {
        if let Ok(idx) = slot_str.parse::<usize>() {
            if let Some(code) = lookup_slot_code(app, TrayLangKind::Source, idx) {
                orchestrator::update_settings_from_tray(app, |s| {
                    orchestrator::apply_tray_source_lang(s, &code);
                })
            } else {
                Ok(())
            }
        } else {
            Ok(())
        }
    } else if let Some(slot_str) = id.strip_prefix(TGT_SLOT_PREFIX) {
        if let Ok(idx) = slot_str.parse::<usize>() {
            if let Some(code) = lookup_slot_code(app, TrayLangKind::Target, idx) {
                orchestrator::update_settings_from_tray(app, |s| {
                    orchestrator::apply_tray_target_lang(s, &code);
                })
            } else {
                Ok(())
            }
        } else {
            Ok(())
        }
    } else if let Some(slot_str) = id.strip_prefix(SEL_SLOT_PREFIX) {
        if let Ok(idx) = slot_str.parse::<usize>() {
            if let Some(code) = lookup_slot_code(app, TrayLangKind::Selection, idx) {
                orchestrator::update_settings_from_tray(app, |s| {
                    orchestrator::apply_tray_selection_target_lang(s, &code);
                })
            } else {
                Ok(())
            }
        } else {
            Ok(())
        }
    } else if id == ID_UI_LANG_AUTO {
        orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_ui_language(s, "auto");
        })
    } else if let Some(ui_code) = id.strip_prefix(UI_LANG_PREFIX) {
        orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_ui_language(s, ui_code);
        })
    } else {
        match id {
            ID_TOGGLE_AUTO_INTERCEPT => {
                let current = app
                    .state::<AppState>()
                    .current_settings()
                    .map(|s| s.auto_intercept_enabled)
                    .unwrap_or(true);
                orchestrator::set_auto_intercept(app, !current).map(|_| ())
            }
            ID_SELECTION_TRANSLATE => {
                let current = app
                    .state::<AppState>()
                    .current_settings()
                    .map(|s| s.selection_translate_enabled)
                    .unwrap_or(true);
                orchestrator::set_selection_translate(app, !current).map(|_| ())
            }
            ID_OPEN_BAR => {
                orchestrator::show_floating_bar(app, false);
                Ok(())
            }
            ID_OPEN_SETTINGS
            | ID_MORE_LANGUAGES_SRC
            | ID_MORE_LANGUAGES_TGT
            | ID_MORE_LANGUAGES_SEL => orchestrator::open_settings_window(app, None),
            ID_QUIT => {
                app.exit(0);
                Ok(())
            }
            ID_SRC_AUTO => orchestrator::update_settings_from_tray(app, |s| {
                orchestrator::apply_tray_source_lang(s, AUTO_CODE);
            }),
            ID_TONE_NEUTRAL => orchestrator::update_settings_from_tray(app, |s| {
                orchestrator::apply_tray_tone(s, Tone::Neutral);
            }),
            ID_TONE_FORMAL => orchestrator::update_settings_from_tray(app, |s| {
                orchestrator::apply_tray_tone(s, Tone::Formal);
            }),
            ID_TONE_CASUAL => orchestrator::update_settings_from_tray(app, |s| {
                orchestrator::apply_tray_tone(s, Tone::Casual);
            }),
            _ => Ok(()),
        }
    };

    if let Err(err) = res {
        tracing::warn!(error = %err.code(), "tray_action_failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_display_codes_includes_active_language_within_slots() {
        let recent = vec![
            "vi".to_string(),
            "en".to_string(),
            "zh-CN".to_string(),
            "ja".to_string(),
            "ko".to_string(),
            "es".to_string(),
            "fr".to_string(),
            "pt".to_string(),
            "ru".to_string(),
            "id".to_string(),
        ];
        let slots = tray_display_codes(&recent, Some("tet"));
        assert_eq!(slots.len(), 10);
        assert_eq!(slots[0], "tet");
        assert!(slots.contains(&"vi".to_string()));
    }

    #[test]
    fn normalize_tray_accelerator_formats_custom_and_punctuation_shortcuts() {
        assert_eq!(
            normalize_tray_accelerator("CommandOrControl+E").as_deref(),
            Some("CommandOrControl+E")
        );
        assert_eq!(
            normalize_tray_accelerator("CommandOrControl+;").as_deref(),
            Some("CommandOrControl+Semicolon")
        );
        assert_eq!(
            normalize_tray_accelerator("CommandOrControl+Alt+T").as_deref(),
            Some("CommandOrControl+Alt+T")
        );
        assert_eq!(normalize_tray_accelerator("   "), None);
    }

    #[test]
    fn auto_mode_menu_label_excludes_inline_shortcut_parentheses() {
        let strings = i18n::tray_strings("en");
        let label = auto_mode_menu_label(&strings, false);
        assert_eq!(label, "Auto Input Mode: OFF");
        assert!(!label.contains('('));
    }

    #[test]
    fn tray_icon_bytes_and_tooltip_cover_all_four_mode_states() {
        let b_both = tray_icon_bytes(true, true);
        let b_in = tray_icon_bytes(true, false);
        let b_scan = tray_icon_bytes(false, true);
        let b_off = tray_icon_bytes(false, false);

        assert!(!b_both.is_empty());
        assert_ne!(b_both, b_in);
        assert_ne!(b_in, b_scan);
        assert_ne!(b_scan, b_off);
        assert_eq!(
            format_tray_tooltip(false, true),
            "QuickTranslate — Input: OFF • Scan: ON"
        );
    }
}
