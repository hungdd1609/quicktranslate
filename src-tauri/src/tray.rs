use tauri::menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::TrayIconBuilder;
use tauri::{AppHandle, Manager, Wry};

use crate::config::{AppSettings, SourceLanguage, TargetLanguage, Tone};
use crate::error::AppError;
use crate::orchestrator::{self, AppState};

const TRAY_ICON_BYTES: &[u8] = include_bytes!("../icons/tray-icon.png");
const TRAY_ID: &str = "quicktranslate-tray";

const ID_TOGGLE_AUTO_INTERCEPT: &str = "tray_toggle_auto_intercept";
const ID_OPEN_BAR: &str = "tray_open_bar";
const ID_OPEN_SETTINGS: &str = "tray_open_settings";
const ID_QUIT: &str = "tray_quit";

const ID_SRC_AUTO: &str = "tray_src_auto";
const ID_SRC_VI: &str = "tray_src_vi";
const ID_SRC_EN: &str = "tray_src_en";
const ID_SRC_PT: &str = "tray_src_pt";
const ID_SRC_TET: &str = "tray_src_tet";

const ID_TGT_EN: &str = "tray_tgt_en";
const ID_TGT_VI: &str = "tray_tgt_vi";
const ID_TGT_PT: &str = "tray_tgt_pt";
const ID_TGT_TET: &str = "tray_tgt_tet";

const ID_TONE_NEUTRAL: &str = "tray_tone_neutral";
const ID_TONE_FORMAL: &str = "tray_tone_formal";
const ID_TONE_CASUAL: &str = "tray_tone_casual";

pub struct TrayMenuHandles {
    toggle_auto_intercept: MenuItem<Wry>,
    src_auto: CheckMenuItem<Wry>,
    src_vi: CheckMenuItem<Wry>,
    src_en: CheckMenuItem<Wry>,
    src_pt: CheckMenuItem<Wry>,
    src_tet: CheckMenuItem<Wry>,
    tgt_en: CheckMenuItem<Wry>,
    tgt_vi: CheckMenuItem<Wry>,
    tgt_pt: CheckMenuItem<Wry>,
    tgt_tet: CheckMenuItem<Wry>,
    tone_neutral: CheckMenuItem<Wry>,
    tone_formal: CheckMenuItem<Wry>,
    tone_casual: CheckMenuItem<Wry>,
}

fn format_hotkey_hint(raw: &str) -> String {
    let mod_label = if cfg!(target_os = "macos") {
        "Cmd"
    } else {
        "Ctrl"
    };
    let alt_label = if cfg!(target_os = "macos") {
        "Opt"
    } else {
        "Alt"
    };

    raw.trim()
        .split('+')
        .map(|part| match part.trim() {
            "CommandOrControl" | "CmdOrCtrl" => mod_label,
            "Alt" => alt_label,
            "Semicolon" => ";",
            "Quote" => "'",
            other => other,
        })
        .collect::<Vec<_>>()
        .join("+")
}

fn auto_mode_menu_label(enabled: bool, toggle_hotkey: &str) -> String {
    let state_label = if enabled { "ON" } else { "OFF" };
    let hint = format_hotkey_hint(toggle_hotkey);
    if hint.is_empty() {
        format!("Auto Input Mode: {state_label}")
    } else {
        format!("Auto Input Mode: {state_label} ({hint})")
    }
}

fn set_macos_tray_title(tray: &tauri::tray::TrayIcon<Wry>, enabled: bool) {
    #[cfg(target_os = "macos")]
    {
        let _ = tray.set_title(Some(if enabled { "ON" } else { "OFF" }));
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (tray, enabled);
    }
}

pub fn init_tray(app: &AppHandle, initial: &AppSettings) -> Result<TrayMenuHandles, AppError> {
    let toggle_auto_intercept = MenuItem::with_id(
        app,
        ID_TOGGLE_AUTO_INTERCEPT,
        auto_mode_menu_label(initial.auto_intercept_enabled, &initial.toggle_mode_hotkey),
        true,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let open_bar = MenuItem::with_id(app, ID_OPEN_BAR, "Open Translate Bar", true, None::<&str>)
        .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let src_auto = CheckMenuItem::with_id(
        app,
        ID_SRC_AUTO,
        SourceLanguage::Auto.display_label(),
        true,
        initial.source_lang == SourceLanguage::Auto,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let src_vi = CheckMenuItem::with_id(
        app,
        ID_SRC_VI,
        SourceLanguage::Vi.display_label(),
        true,
        initial.source_lang == SourceLanguage::Vi,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let src_en = CheckMenuItem::with_id(
        app,
        ID_SRC_EN,
        SourceLanguage::En.display_label(),
        true,
        initial.source_lang == SourceLanguage::En,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let src_pt = CheckMenuItem::with_id(
        app,
        ID_SRC_PT,
        SourceLanguage::Pt.display_label(),
        true,
        initial.source_lang == SourceLanguage::Pt,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let src_tet = CheckMenuItem::with_id(
        app,
        ID_SRC_TET,
        SourceLanguage::Tet.display_label(),
        true,
        initial.source_lang == SourceLanguage::Tet,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let source_submenu = Submenu::with_items(
        app,
        "Input Language",
        true,
        &[&src_auto, &src_vi, &src_en, &src_pt, &src_tet],
    )
    .map_err(|e| AppError::ConfigError(format!("Tray submenu error: {e}")))?;

    let tgt_en = CheckMenuItem::with_id(
        app,
        ID_TGT_EN,
        TargetLanguage::En.display_label(),
        true,
        initial.target_lang == TargetLanguage::En,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let tgt_vi = CheckMenuItem::with_id(
        app,
        ID_TGT_VI,
        TargetLanguage::Vi.display_label(),
        true,
        initial.target_lang == TargetLanguage::Vi,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let tgt_pt = CheckMenuItem::with_id(
        app,
        ID_TGT_PT,
        TargetLanguage::Pt.display_label(),
        true,
        initial.target_lang == TargetLanguage::Pt,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let tgt_tet = CheckMenuItem::with_id(
        app,
        ID_TGT_TET,
        TargetLanguage::Tet.display_label(),
        true,
        initial.target_lang == TargetLanguage::Tet,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let target_submenu = Submenu::with_items(
        app,
        "Output Language",
        true,
        &[&tgt_en, &tgt_vi, &tgt_pt, &tgt_tet],
    )
    .map_err(|e| AppError::ConfigError(format!("Tray submenu error: {e}")))?;

    let tone_neutral = CheckMenuItem::with_id(
        app,
        ID_TONE_NEUTRAL,
        Tone::Neutral.display_label(),
        true,
        initial.tone == Tone::Neutral,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let tone_formal = CheckMenuItem::with_id(
        app,
        ID_TONE_FORMAL,
        Tone::Formal.display_label(),
        true,
        initial.tone == Tone::Formal,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let tone_casual = CheckMenuItem::with_id(
        app,
        ID_TONE_CASUAL,
        Tone::Casual.display_label(),
        true,
        initial.tone == Tone::Casual,
        None::<&str>,
    )
    .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let tone_submenu = Submenu::with_items(
        app,
        "Tone",
        true,
        &[&tone_neutral, &tone_formal, &tone_casual],
    )
    .map_err(|e| AppError::ConfigError(format!("Tray submenu error: {e}")))?;

    let sep1 = PredefinedMenuItem::separator(app)
        .map_err(|e| AppError::ConfigError(format!("Tray separator error: {e}")))?;
    let sep2 = PredefinedMenuItem::separator(app)
        .map_err(|e| AppError::ConfigError(format!("Tray separator error: {e}")))?;

    let open_settings = MenuItem::with_id(app, ID_OPEN_SETTINGS, "Settings...", true, None::<&str>)
        .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;
    let quit = MenuItem::with_id(app, ID_QUIT, "Quit QuickTranslate", true, None::<&str>)
        .map_err(|e| AppError::ConfigError(format!("Tray menu error: {e}")))?;

    let menu = Menu::with_items(
        app,
        &[
            &toggle_auto_intercept,
            &open_bar,
            &sep1,
            &source_submenu,
            &target_submenu,
            &tone_submenu,
            &sep2,
            &open_settings,
            &quit,
        ],
    )
    .map_err(|e| AppError::ConfigError(format!("Tray build error: {e}")))?;

    let icon = tauri::image::Image::from_bytes(TRAY_ICON_BYTES)
        .map_err(|e| AppError::ConfigError(format!("Tray icon load error: {e}")))?;

    let tray = TrayIconBuilder::with_id(TRAY_ID)
        .icon(icon)
        .icon_as_template(cfg!(target_os = "macos"))
        .tooltip("QuickTranslate")
        .menu(&menu)
        .on_menu_event(|app, event| {
            handle_tray_menu_event(app, event.id().as_ref());
        })
        .build(app)
        .map_err(|e| AppError::ConfigError(format!("Tray icon creation error: {e}")))?;

    set_macos_tray_title(&tray, initial.auto_intercept_enabled);

    Ok(TrayMenuHandles {
        toggle_auto_intercept,
        src_auto,
        src_vi,
        src_en,
        src_pt,
        src_tet,
        tgt_en,
        tgt_vi,
        tgt_pt,
        tgt_tet,
        tone_neutral,
        tone_formal,
        tone_casual,
    })
}

pub fn sync_tray_menu(app: &AppHandle, handles: &TrayMenuHandles, settings: &AppSettings) {
    let _ = handles
        .toggle_auto_intercept
        .set_text(auto_mode_menu_label(
            settings.auto_intercept_enabled,
            &settings.toggle_mode_hotkey,
        ));
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        set_macos_tray_title(&tray, settings.auto_intercept_enabled);
    }
    let _ = handles
        .src_auto
        .set_checked(settings.source_lang == SourceLanguage::Auto);
    let _ = handles
        .src_vi
        .set_checked(settings.source_lang == SourceLanguage::Vi);
    let _ = handles
        .src_en
        .set_checked(settings.source_lang == SourceLanguage::En);
    let _ = handles
        .src_pt
        .set_checked(settings.source_lang == SourceLanguage::Pt);
    let _ = handles
        .src_tet
        .set_checked(settings.source_lang == SourceLanguage::Tet);

    let _ = handles
        .tgt_en
        .set_checked(settings.target_lang == TargetLanguage::En);
    let _ = handles
        .tgt_vi
        .set_checked(settings.target_lang == TargetLanguage::Vi);
    let _ = handles
        .tgt_pt
        .set_checked(settings.target_lang == TargetLanguage::Pt);
    let _ = handles
        .tgt_tet
        .set_checked(settings.target_lang == TargetLanguage::Tet);

    let _ = handles.tone_neutral.set_checked(settings.tone == Tone::Neutral);
    let _ = handles.tone_formal.set_checked(settings.tone == Tone::Formal);
    let _ = handles.tone_casual.set_checked(settings.tone == Tone::Casual);
}

fn handle_tray_menu_event(app: &AppHandle, id: &str) {
    let res = match id {
        ID_TOGGLE_AUTO_INTERCEPT => {
            let current = app
                .state::<AppState>()
                .current_settings()
                .map(|s| s.auto_intercept_enabled)
                .unwrap_or(true);
            orchestrator::set_auto_intercept(app, !current).map(|_| ())
        }
        ID_OPEN_BAR => {
            orchestrator::show_floating_bar(app, false);
            Ok(())
        }
        ID_OPEN_SETTINGS => orchestrator::open_settings_window(app, None),
        ID_QUIT => {
            app.exit(0);
            Ok(())
        }
        ID_SRC_AUTO => orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_source_lang(s, SourceLanguage::Auto);
        }),
        ID_SRC_VI => orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_source_lang(s, SourceLanguage::Vi);
        }),
        ID_SRC_EN => orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_source_lang(s, SourceLanguage::En);
        }),
        ID_SRC_PT => orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_source_lang(s, SourceLanguage::Pt);
        }),
        ID_SRC_TET => orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_source_lang(s, SourceLanguage::Tet);
        }),
        ID_TGT_EN => orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_target_lang(s, TargetLanguage::En);
        }),
        ID_TGT_VI => orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_target_lang(s, TargetLanguage::Vi);
        }),
        ID_TGT_PT => orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_target_lang(s, TargetLanguage::Pt);
        }),
        ID_TGT_TET => orchestrator::update_settings_from_tray(app, |s| {
            orchestrator::apply_tray_target_lang(s, TargetLanguage::Tet);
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
    };

    if let Err(err) = res {
        tracing::warn!(error = %err.code(), "tray_action_failed");
    }
}
