use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::{AppHandle, Emitter, LogicalPosition, LogicalSize, Manager, PhysicalPosition};
use tauri_plugin_autostart::ManagerExt as AutostartManagerExt;
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};
use tokio_util::sync::CancellationToken;
use uuid::Uuid;

use crate::clipboard_guard::{
    execute_with_clipboard_guard, ClipboardBackend, TauriClipboardBackend,
    POST_PASTE_RESTORE_DELAY,
};
use crate::config::{
    AppSettings, CommitOutcome, CommitRequest, HistoryItem, HistoryStore, KeyStatus,
    ProviderKind, SelectionEventPayload, SelectionLookupRequest, SelectionLookupResult,
    SessionOpenedPayload, SettingsRepository, Tone, TranslatePreviewRequest, TranslateResult,
    WindowPosition,
};
use crate::error::AppError;
use crate::input_watcher::InputWatcherState;
use crate::language_catalog::{
    normalize_source_lang, normalize_target_lang, push_recent_language, AUTO_CODE,
    MAX_RECENT_LANGUAGES,
};
use crate::offline::{OfflineDownloadProgress, OfflineModelManager, OfflinePackStatus};
use crate::os_focus::{self, TargetWindowHandle};
use crate::secrets::SecretManager;
use crate::selection_lookup;
use crate::telemetry::SecretText;
use crate::translator::{
    build_http_client, build_translator_for_provider, execute_translation, TranslateRequest,
};
use crate::tray::{self, TrayMenuHandles};

pub const EVENT_SESSION_OPENED: &str = "qt://session-opened";
pub const EVENT_SETTINGS_CHANGED: &str = "qt://settings-changed";
pub const EVENT_OPEN_SETTINGS_TAB: &str = "qt://open-settings-tab";
pub const EVENT_APPEND_CAPTURED_TEXT: &str = "qt://append-captured-text";
pub const EVENT_OFFLINE_DOWNLOAD_PROGRESS: &str = "qt://offline-download-progress";
pub const EVENT_OFFLINE_PACKS_CHANGED: &str = "qt://offline-packs-changed";
pub const EVENT_SELECTION_TRIGGERED: &str = "qt://selection-triggered";

pub struct AppState {
    pub settings_repo: SettingsRepository,
    pub history_store: HistoryStore,
    pub offline_manager: OfflineModelManager,
    pub secret_manager: Arc<SecretManager>,
    pub settings: RwLock<AppSettings>,
    pub active_preview_cancel: Mutex<Option<CancellationToken>>,
    pub target_window: Mutex<Option<TargetWindowHandle>>,
    pub active_hotkey: Mutex<Option<String>>,
    pub active_toggle_hotkey: Mutex<Option<String>>,
    pub active_selection_hotkey: Mutex<Option<String>>,
    pub pre_expand_position: Mutex<Option<WindowPosition>>,
    pub tray_handles: Mutex<Option<TrayMenuHandles>>,
    pub last_selection_event: Mutex<Option<SelectionEventPayload>>,
    pub selection_request_counter: AtomicU64,
    pub selection_anchor: Mutex<Option<(f64, f64)>>,
    pub input_watcher: Arc<InputWatcherState>,
    pub http_client: reqwest::Client,
}

impl AppState {
    pub fn initialize(
        settings_repo: SettingsRepository,
        history_store: HistoryStore,
        models_dir: PathBuf,
        secret_manager: Arc<SecretManager>,
    ) -> Result<Self, AppError> {
        let loaded_settings = settings_repo.load().unwrap_or_else(|err| {
            tracing::warn!(error = %err.code(), "settings_load_failed_using_defaults");
            AppSettings::default()
        });

        let http_client = build_http_client(false, true)?;
        let input_watcher = InputWatcherState::new(
            loaded_settings.auto_intercept_enabled,
            loaded_settings.selection_translate_enabled,
        );
        let offline_manager = OfflineModelManager::new(models_dir)?;

        Ok(Self {
            settings_repo,
            history_store,
            offline_manager,
            secret_manager,
            settings: RwLock::new(loaded_settings),
            active_preview_cancel: Mutex::new(None),
            target_window: Mutex::new(None),
            active_hotkey: Mutex::new(None),
            active_toggle_hotkey: Mutex::new(None),
            active_selection_hotkey: Mutex::new(None),
            pre_expand_position: Mutex::new(None),
            tray_handles: Mutex::new(None),
            last_selection_event: Mutex::new(None),
            selection_request_counter: AtomicU64::new(0),
            selection_anchor: Mutex::new(None),
            input_watcher,
            http_client,
        })
    }

    pub fn current_settings(&self) -> Result<AppSettings, AppError> {
        self.settings
            .read()
            .map(|guard| guard.clone())
            .map_err(|_| AppError::ConfigError("Settings lock poisoned.".into()))
    }

    pub fn new_preview_token(&self) -> CancellationToken {
        let new_token = CancellationToken::new();
        if let Ok(mut guard) = self.active_preview_cancel.lock() {
            if let Some(prev) = guard.take() {
                prev.cancel();
            }
            *guard = Some(new_token.clone());
        }
        new_token
    }

    pub fn cancel_active_preview(&self) {
        if let Ok(mut guard) = self.active_preview_cancel.lock() {
            if let Some(prev) = guard.take() {
                prev.cancel();
            }
        }
    }

    pub fn set_target_window(&self, handle: Option<TargetWindowHandle>) {
        if let Ok(mut guard) = self.target_window.lock() {
            *guard = handle;
        }
    }

    pub fn take_target_window(&self) -> Option<TargetWindowHandle> {
        self.target_window
            .lock()
            .ok()
            .and_then(|mut guard| guard.take())
    }
}

/// Normalizes punctuation key tokens so strings like `"CommandOrControl+;"` parse
/// cleanly into `tauri_plugin_global_shortcut::Shortcut`.
pub fn normalize_shortcut_str(raw: &str) -> String {
    raw.trim()
        .split('+')
        .map(|part| {
            let token = part.trim();
            match token {
                ";" => "Semicolon",
                "'" => "Quote",
                "." => "Period",
                "," => "Comma",
                "/" => "Slash",
                "\\" => "Backslash",
                "`" => "Backquote",
                "-" => "Minus",
                "=" => "Equal",
                "[" => "BracketLeft",
                "]" => "BracketRight",
                other => other,
            }
        })
        .collect::<Vec<_>>()
        .join("+")
}

pub fn parse_shortcut(raw: &str) -> Result<Shortcut, AppError> {
    let normalized = normalize_shortcut_str(raw);
    normalized.parse::<Shortcut>().map_err(|_| {
        AppError::ShortcutConflict(format!("Invalid shortcut combination: '{raw}'."))
    })
}

pub fn ensure_distinct_hotkeys(
    bar_hotkey: &str,
    toggle_hotkey: &str,
    toggle_selection_hotkey: &str,
) -> Result<(), AppError> {
    let s1 = parse_shortcut(bar_hotkey)?;
    let s2 = parse_shortcut(toggle_hotkey)?;
    let s3 = parse_shortcut(toggle_selection_hotkey)?;
    if s1 == s2 || s1 == s3 || s2 == s3 {
        return Err(AppError::ShortcutConflict(
            "Floating Bar, Auto Input Toggle, and Selection Scan Toggle shortcuts must all be distinct.".into(),
        ));
    }
    Ok(())
}

fn swap_shortcut_registration<F>(
    app: &AppHandle,
    slot: &Mutex<Option<String>>,
    hotkey: &str,
    handler: F,
) -> Result<(), AppError>
where
    F: Fn(&AppHandle) + Send + Sync + 'static + Clone,
{
    let normalized_str = normalize_shortcut_str(hotkey);
    let shortcut = parse_shortcut(hotkey)?;

    let previous_hotkey = slot.lock().ok().and_then(|guard| guard.clone());
    if previous_hotkey.as_deref() == Some(normalized_str.as_str())
        && app.global_shortcut().is_registered(shortcut)
    {
        return Ok(());
    }

    if let Some(ref prev_str) = previous_hotkey {
        if let Ok(prev_shortcut) = parse_shortcut(prev_str) {
            let _ = app.global_shortcut().unregister(prev_shortcut);
        }
    }

    let handler_for_new = handler.clone();
    if let Err(err) = app.global_shortcut().on_shortcut(shortcut, move |app, _s, event| {
        if event.state == ShortcutState::Pressed {
            handler_for_new(app);
        }
    }) {
        if let Some(prev_str) = previous_hotkey {
            if let Ok(prev_shortcut) = parse_shortcut(&prev_str) {
                let handler_for_prev = handler;
                let _ = app.global_shortcut().on_shortcut(prev_shortcut, move |app, _s, event| {
                    if event.state == ShortcutState::Pressed {
                        handler_for_prev(app);
                    }
                });
            }
        }
        return Err(AppError::ShortcutConflict(format!(
            "Global shortcut '{hotkey}' could not be registered ({err}). Choose a different combination."
        )));
    }

    if let Ok(mut guard) = slot.lock() {
        *guard = Some(normalized_str);
    }
    Ok(())
}

pub fn register_global_shortcut(app: &AppHandle, hotkey: &str) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    swap_shortcut_registration(app, &state.active_hotkey, hotkey, handle_hotkey_pressed)
}

pub fn register_toggle_mode_shortcut(app: &AppHandle, hotkey: &str) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    swap_shortcut_registration(
        app,
        &state.active_toggle_hotkey,
        hotkey,
        handle_toggle_mode_hotkey,
    )
}

pub fn register_toggle_selection_shortcut(app: &AppHandle, hotkey: &str) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    swap_shortcut_registration(
        app,
        &state.active_selection_hotkey,
        hotkey,
        handle_toggle_selection_hotkey,
    )
}

pub fn sync_autostart(app: &AppHandle, enabled: bool) {
    let manager = app.autolaunch();
    let is_enabled = manager.is_enabled().unwrap_or(false);
    if enabled && !is_enabled {
        if let Err(err) = manager.enable() {
            tracing::warn!(error = %err, "autostart_enable_failed");
        }
    } else if !enabled && is_enabled {
        if let Err(err) = manager.disable() {
            tracing::warn!(error = %err, "autostart_disable_failed");
        }
    }
}

pub fn handle_hotkey_pressed(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("floating-bar") {
        if window.is_visible().unwrap_or(false) {
            cancel_session(app);
            return;
        }
    }
    show_floating_bar(app, true);
}

pub fn handle_toggle_mode_hotkey(app: &AppHandle) {
    let state = app.state::<AppState>();
    let mut next = state.current_settings().unwrap_or_default();
    let next_enabled = !next.auto_intercept_enabled;
    next.auto_intercept_enabled = next_enabled;

    if let Err(err) = save_settings(app, next) {
        tracing::warn!(error = %err.code(), "toggle_mode_hotkey_save_failed");
        return;
    }

    // Never open or steal focus when toggling via global hotkey; if the Floating Bar
    // was open while switching ON -> OFF, hide it and restore focus to target_window.
    if let Some(window) = app.get_webview_window("floating-bar") {
        if window.is_visible().unwrap_or(false) {
            let _ = window.hide();
            state.input_watcher.set_bar_visible(false);
            if !next_enabled {
                if let Some(handle) = state.take_target_window() {
                    let _ = os_focus::restore_target_window(&handle);
                }
            }
        }
    }
}

pub fn handle_toggle_selection_hotkey(app: &AppHandle) {
    let state = app.state::<AppState>();
    let current = state
        .current_settings()
        .map(|s| s.selection_translate_enabled)
        .unwrap_or(true);
    if let Err(err) = set_selection_translate(app, !current) {
        tracing::warn!(error = %err.code(), "toggle_selection_hotkey_save_failed");
    }
}

pub fn show_floating_bar(app: &AppHandle, capture_target: bool) {
    let state = app.state::<AppState>();

    if capture_target {
        // Capture foreground app BEFORE showing Floating Bar steals focus.
        let target = os_focus::capture_target_window();
        state.set_target_window(target);
    } else {
        // Clear any stale target window when opened from the Tray menu.
        state.set_target_window(None);
    }

    let settings = state.current_settings().unwrap_or_default();

    state.input_watcher.activating_until_ms.store(
        crate::input_watcher::InputWatcherState::now_ms().saturating_add(300),
        std::sync::atomic::Ordering::Relaxed,
    );
    state.input_watcher.set_bar_visible(true);

    if let Some(window) = app.get_webview_window("floating-bar") {
        os_focus::configure_floating_panel(&window);
        position_floating_bar(app, &window, settings.floating_bar_position, None);
        os_focus::activate_own_window(&window);
    }

    let payload = SessionOpenedPayload {
        settings,
        initial_text: String::new(),
    };
    let _ = app.emit(EVENT_SESSION_OPENED, &payload);
}

pub fn open_from_input_intercept(
    app: &AppHandle,
    initial_text: String,
    cursor_point: Option<(f64, f64)>,
) {
    let state = app.state::<AppState>();
    let target = os_focus::capture_target_window();
    state.set_target_window(target);

    let settings = state.current_settings().unwrap_or_default();

    if let Some(window) = app.get_webview_window("floating-bar") {
        os_focus::configure_floating_panel(&window);
        position_floating_bar(app, &window, settings.floating_bar_position, cursor_point);
        os_focus::activate_own_window(&window);
    }

    state.input_watcher.set_bar_visible(true);
    let payload = SessionOpenedPayload {
        settings,
        initial_text,
    };
    let _ = app.emit(EVENT_SESSION_OPENED, &payload);
}

fn position_floating_bar(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    saved_position: Option<WindowPosition>,
    cursor_point: Option<(f64, f64)>,
) {
    let monitors = window.available_monitors().unwrap_or_default();

    if let Some(pos) = saved_position {
        let is_on_screen = monitors.iter().any(|m| {
            let m_pos = m.position();
            let m_size = m.size();
            pos.x >= m_pos.x - 100
                && pos.x < m_pos.x + m_size.width as i32 - 80
                && pos.y >= m_pos.y
                && pos.y < m_pos.y + m_size.height as i32 - 60
        });

        if is_on_screen || monitors.is_empty() {
            let _ = window.set_position(PhysicalPosition::new(pos.x, pos.y));
            return;
        }
    }

    if let Some((cx, cy)) = cursor_point {
        let matched_monitor = monitors
            .iter()
            .find(|m| {
                let p = m.position();
                let s = m.size();
                let scale = m.scale_factor();
                let px = cx * scale;
                let py = cy * scale;
                px >= p.x as f64
                    && px < (p.x + s.width as i32) as f64
                    && py >= p.y as f64
                    && py < (p.y + s.height as i32) as f64
            })
            .cloned()
            .or_else(|| window.current_monitor().ok().flatten())
            .or_else(|| app.primary_monitor().ok().flatten());

        if let Some(monitor) = matched_monitor {
            let m_pos = monitor.position();
            let m_size = monitor.size();
            let scale = monitor.scale_factor();
            let win_size = window.outer_size().unwrap_or(tauri::PhysicalSize::new(
                (620.0 * scale) as u32,
                (230.0 * scale) as u32,
            ));

            let cursor_phys_x = (cx * scale) as i32;
            let cursor_phys_y = (cy * scale) as i32;
            let min_x = m_pos.x + 12;
            let max_x = (m_pos.x + m_size.width as i32 - win_size.width as i32 - 12).max(min_x);
            let min_y = m_pos.y + 24;
            let max_y = (m_pos.y + m_size.height as i32 - win_size.height as i32 - 12).max(min_y);

            let desired_x = (cursor_phys_x - (win_size.width as i32 / 2)).clamp(min_x, max_x);
            let below_y = cursor_phys_y + (28.0 * scale) as i32;
            let desired_y = if below_y <= max_y {
                below_y
            } else {
                (cursor_phys_y - win_size.height as i32 - (24.0 * scale) as i32).clamp(min_y, max_y)
            };

            let _ = window.set_position(PhysicalPosition::new(desired_x, desired_y));
            return;
        }
    }

    let active_monitor = app
        .cursor_position()
        .ok()
        .and_then(|cursor| {
            monitors.iter().find(|m| {
                let p = m.position();
                let s = m.size();
                cursor.x >= p.x as f64
                    && cursor.x < (p.x + s.width as i32) as f64
                    && cursor.y >= p.y as f64
                    && cursor.y < (p.y + s.height as i32) as f64
            })
        })
        .cloned()
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());

    if let Some(monitor) = active_monitor {
        let m_pos = monitor.position();
        let m_size = monitor.size();
        let scale = monitor.scale_factor();
        let win_size = window
            .outer_size()
            .unwrap_or(tauri::PhysicalSize::new((620.0 * scale) as u32, (230.0 * scale) as u32));
        let margin_bottom = (72.0 * scale) as i32;

        let x = m_pos.x + ((m_size.width as i32 - win_size.width as i32) / 2).max(0);
        let y = (m_pos.y + m_size.height as i32 - win_size.height as i32 - margin_bottom)
            .max(m_pos.y + 24);
        let _ = window.set_position(PhysicalPosition::new(x, y));
    }
}

pub fn open_settings_window(app: &AppHandle, tab: Option<String>) -> Result<(), AppError> {
    if let Some(window) = app.get_webview_window("settings") {
        os_focus::activate_own_window(&window);
    }
    if let Some(tab_name) = tab {
        let _ = app.emit(EVENT_OPEN_SETTINGS_TAB, tab_name);
    }
    Ok(())
}

pub fn set_floating_bar_expanded(app: &AppHandle, expanded: bool) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    let Some(window) = app.get_webview_window("floating-bar") else {
        return Ok(());
    };

    if expanded {
        if let Ok(cur_pos) = window.outer_position() {
            let monitor = window
                .current_monitor()
                .ok()
                .flatten()
                .or_else(|| app.primary_monitor().ok().flatten());

            let _ = window.set_size(LogicalSize::new(620.0, 440.0));

            if let Some(m) = monitor {
                let scale = m.scale_factor();
                let expanded_phys_h = (440.0 * scale) as i32;
                let max_y = (m.position().y + m.size().height as i32 - expanded_phys_h - (28.0 * scale) as i32)
                    .max(m.position().y + 24);
                if cur_pos.y > max_y {
                    if let Ok(mut guard) = state.pre_expand_position.lock() {
                        *guard = Some(WindowPosition {
                            x: cur_pos.x,
                            y: cur_pos.y,
                        });
                    }
                    let _ = window.set_position(PhysicalPosition::new(cur_pos.x, max_y));
                }
            }
        } else {
            let _ = window.set_size(LogicalSize::new(620.0, 440.0));
        }
    } else {
        let _ = window.set_size(LogicalSize::new(620.0, 230.0));
        if let Ok(mut guard) = state.pre_expand_position.lock() {
            if let Some(prev) = guard.take() {
                let _ = window.set_position(PhysicalPosition::new(prev.x, prev.y));
            }
        }
    }

    Ok(())
}

pub fn save_settings(app: &AppHandle, new_settings: AppSettings) -> Result<AppSettings, AppError> {
    let state = app.state::<AppState>();
    let previous = state.current_settings()?;
    let normalized = new_settings.normalized();

    ensure_distinct_hotkeys(
        &normalized.hotkey,
        &normalized.toggle_mode_hotkey,
        &normalized.toggle_selection_hotkey,
    )?;

    let hotkey_changed = previous.hotkey != normalized.hotkey;
    if hotkey_changed {
        register_global_shortcut(app, &normalized.hotkey)?;
    }

    let toggle_changed = previous.toggle_mode_hotkey != normalized.toggle_mode_hotkey;
    if toggle_changed {
        if let Err(err) = register_toggle_mode_shortcut(app, &normalized.toggle_mode_hotkey) {
            if hotkey_changed {
                let _ = register_global_shortcut(app, &previous.hotkey);
            }
            return Err(err);
        }
    }

    if previous.toggle_selection_hotkey != normalized.toggle_selection_hotkey {
        if let Err(err) =
            register_toggle_selection_shortcut(app, &normalized.toggle_selection_hotkey)
        {
            if toggle_changed {
                let _ = register_toggle_mode_shortcut(app, &previous.toggle_mode_hotkey);
            }
            if hotkey_changed {
                let _ = register_global_shortcut(app, &previous.hotkey);
            }
            return Err(err);
        }
    }

    let saved = state.settings_repo.save(&normalized)?;

    if previous.auto_start_enabled != saved.auto_start_enabled {
        sync_autostart(app, saved.auto_start_enabled);
    }

    state.input_watcher.set_enabled(saved.auto_intercept_enabled);
    state
        .input_watcher
        .set_selection_enabled(saved.selection_translate_enabled);

    {
        let mut guard = state
            .settings
            .write()
            .map_err(|_| AppError::ConfigError("Settings lock poisoned.".into()))?;
        *guard = saved.clone();
    }

    if !saved.selection_translate_enabled {
        dismiss_selection_tooltip(app);
    }

    if let Ok(guard) = state.tray_handles.lock() {
        if let Some(handles) = guard.as_ref() {
            tray::sync_tray_menu(app, handles, &saved);
        }
    }

    let _ = app.emit(EVENT_SETTINGS_CHANGED, &saved);
    Ok(saved)
}

pub fn set_auto_intercept(app: &AppHandle, enabled: bool) -> Result<AppSettings, AppError> {
    let state = app.state::<AppState>();
    let mut next = state.current_settings()?;
    next.auto_intercept_enabled = enabled;
    let saved = save_settings(app, next)?;

    if !enabled {
        // Standalone OFF mode: keep/show the Floating Bar visible so the user can
        // type and copy translations directly.
        if let Some(window) = app.get_webview_window("floating-bar") {
            if !window.is_visible().unwrap_or(false) {
                show_floating_bar(app, false);
            } else {
                state.input_watcher.set_bar_visible(true);
                let _ = window.set_focus();
            }
        }
    }

    Ok(saved)
}

pub fn update_settings_from_tray<F>(app: &AppHandle, mutate: F) -> Result<(), AppError>
where
    F: FnOnce(&mut AppSettings),
{
    let state = app.state::<AppState>();
    let mut next = state.current_settings()?;
    mutate(&mut next);
    let _ = save_settings(app, next)?;
    Ok(())
}

pub fn apply_tray_source_lang(settings: &mut AppSettings, new_source: &str) {
    let old_source = settings.source_lang.clone();
    let normalized_source = normalize_source_lang(new_source);
    settings.source_lang = normalized_source.clone();

    if normalized_source != AUTO_CODE {
        if normalized_source == settings.target_lang {
            settings.target_lang = if old_source != AUTO_CODE && old_source != normalized_source {
                old_source
            } else if normalized_source == "en" {
                "vi".to_string()
            } else {
                "en".to_string()
            };
        }
        settings.recent_languages = push_recent_language(
            &settings.recent_languages,
            &normalized_source,
            MAX_RECENT_LANGUAGES,
        );
    }
}

pub fn apply_tray_target_lang(settings: &mut AppSettings, new_target: &str) {
    let old_target = settings.target_lang.clone();
    let normalized_target = normalize_target_lang(new_target);
    settings.target_lang = normalized_target.clone();

    if settings.source_lang != AUTO_CODE && settings.source_lang == normalized_target {
        settings.source_lang = old_target;
    }

    settings.recent_languages = push_recent_language(
        &settings.recent_languages,
        &normalized_target,
        MAX_RECENT_LANGUAGES,
    );
}

pub fn apply_tray_selection_target_lang(settings: &mut AppSettings, new_target: &str) {
    let normalized_target = normalize_target_lang(new_target);
    settings.selection_target_lang = normalized_target.clone();
    settings.recent_languages = push_recent_language(
        &settings.recent_languages,
        &normalized_target,
        MAX_RECENT_LANGUAGES,
    );
}

pub fn apply_tray_tone(settings: &mut AppSettings, new_tone: Tone) {
    settings.tone = new_tone;
}

pub fn apply_tray_ui_language(settings: &mut AppSettings, new_ui_lang: &str) {
    settings.ui_language = crate::i18n::normalize_ui_language(new_ui_lang);
}

pub fn save_bar_position(app: &AppHandle, position: WindowPosition) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    let mut next = state.current_settings()?;
    next.floating_bar_position = Some(position);
    let saved = state.settings_repo.save(&next)?;
    if let Ok(mut guard) = state.settings.write() {
        *guard = saved;
    }
    Ok(())
}

pub fn list_offline_packs(state: &AppState) -> Vec<OfflinePackStatus> {
    state.offline_manager.list_packs()
}

pub async fn download_offline_pack(
    app: &AppHandle,
    pack_id: &str,
) -> Result<OfflinePackStatus, AppError> {
    let state = app.state::<AppState>();
    let status = state
        .offline_manager
        .download_pack(pack_id, |progress: OfflineDownloadProgress| {
            let _ = app.emit(EVENT_OFFLINE_DOWNLOAD_PROGRESS, &progress);
        })
        .await?;

    let packs = state.offline_manager.list_packs();
    let _ = app.emit(EVENT_OFFLINE_PACKS_CHANGED, &packs);
    Ok(status)
}

pub fn cancel_offline_download(state: &AppState, pack_id: &str) {
    state.offline_manager.cancel_download(pack_id);
}

pub fn delete_offline_pack(app: &AppHandle, pack_id: &str) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    state.offline_manager.delete_pack(pack_id)?;
    let packs = state.offline_manager.list_packs();
    let _ = app.emit(EVENT_OFFLINE_PACKS_CHANGED, &packs);
    Ok(())
}

pub fn get_key_status(state: &AppState, provider: ProviderKind) -> Result<KeyStatus, AppError> {
    state.secret_manager.get_key_status(provider)
}

pub fn set_api_key(
    state: &AppState,
    provider: ProviderKind,
    api_key: &str,
) -> Result<KeyStatus, AppError> {
    state.secret_manager.set_key(provider, api_key)
}

pub fn delete_api_key(state: &AppState, provider: ProviderKind) -> Result<KeyStatus, AppError> {
    state.secret_manager.delete_key(provider)
}

pub async fn test_provider_connection(
    state: &AppState,
    provider: ProviderKind,
) -> Result<TranslateResult, AppError> {
    let settings = state.current_settings()?;
    let translator =
        build_translator_for_provider(provider, &settings, &state.secret_manager, &state.http_client)?;
    let resp = translator.health_check().await?;
    Ok(resp.into_ipc_result())
}

pub async fn translate_preview(
    state: &AppState,
    req: TranslatePreviewRequest,
) -> Result<TranslateResult, AppError> {
    let token = state.new_preview_token();
    let settings = state.current_settings()?;
    let translator = build_translator_for_provider(
        settings.active_provider,
        &settings,
        &state.secret_manager,
        &state.http_client,
    )?;

    let translate_req = TranslateRequest {
        request_id: Uuid::new_v4(),
        text: SecretText::new(req.text),
        source_lang: normalize_source_lang(&req.source_lang),
        target_lang: normalize_target_lang(&req.target_lang),
        tone: req.tone,
        max_input_chars: settings.max_input_chars,
    };

    let resp = execute_translation(translator.as_ref(), translate_req, token).await?;
    Ok(resp.into_ipc_result())
}

pub async fn commit_translation(
    app: &AppHandle,
    req: CommitRequest,
) -> Result<CommitOutcome, AppError> {
    let state = app.state::<AppState>();
    state.cancel_active_preview();

    if req.translated_text.trim().is_empty() {
        return Err(AppError::InputEmpty);
    }

    let settings = state.current_settings()?;
    let clipboard_backend = TauriClipboardBackend::new(app.clone());

    // Mode OFF: standalone window — copy translation to clipboard without hiding or pasting.
    if !settings.auto_intercept_enabled {
        clipboard_backend.write_text(&req.translated_text)?;
        record_commit_history(&state.history_store, settings.history_enabled, &req);
        return Ok(CommitOutcome {
            pasted: false,
            copied_fallback: true,
            warning_message: None,
        });
    }

    let permissions = os_focus::check_os_permissions();

    if !permissions.accessibility_granted {
        clipboard_backend.write_text(&req.translated_text)?;
        record_commit_history(&state.history_store, settings.history_enabled, &req);
        return Ok(CommitOutcome {
            pasted: false,
            copied_fallback: true,
            warning_message: Some(
                "Accessibility permission is required to auto-paste. Translation copied to clipboard — press Cmd+V to paste, or grant Accessibility access in System Settings."
                    .into(),
            ),
        });
    }

    let Some(target_handle) = state.take_target_window() else {
        clipboard_backend.write_text(&req.translated_text)?;
        record_commit_history(&state.history_store, settings.history_enabled, &req);
        return Ok(CommitOutcome {
            pasted: false,
            copied_fallback: true,
            warning_message: Some(
                "No target window was captured. Translation copied to clipboard — press Cmd+V / Ctrl+V to paste."
                    .into(),
            ),
        });
    };

    if os_focus::is_uipi_blocked(&target_handle) {
        clipboard_backend.write_text(&req.translated_text)?;
        record_commit_history(&state.history_store, settings.history_enabled, &req);
        return Ok(CommitOutcome {
            pasted: false,
            copied_fallback: true,
            warning_message: Some(
                "Target window is running as Administrator — press Ctrl+V manually to paste."
                    .into(),
            ),
        });
    }

    if let Some(window) = app.get_webview_window("floating-bar") {
        let _ = window.hide();
    }
    state.input_watcher.set_bar_visible(false);

    // Verify focus actually returned to the captured target window BEFORE touching
    // the clipboard or sending Cmd+V / Ctrl+V.
    if let Err(focus_err) = os_focus::restore_target_window(&target_handle) {
        if let Some(window) = app.get_webview_window("floating-bar") {
            let _ = window.show();
            let _ = window.set_focus();
            state.input_watcher.set_bar_visible(true);
        }
        clipboard_backend.write_text(&req.translated_text)?;
        record_commit_history(&state.history_store, settings.history_enabled, &req);
        return Ok(CommitOutcome {
            pasted: false,
            copied_fallback: true,
            warning_message: Some(focus_err.user_message()),
        });
    }

    // Give the target app's runloop a brief beat (~35ms) after regaining foreground
    // so its focused text field caret is ready before Cmd+V / Ctrl+V arrives.
    tokio::time::sleep(std::time::Duration::from_millis(35)).await;

    let paste_res = execute_with_clipboard_guard(
        &clipboard_backend,
        &req.translated_text,
        POST_PASTE_RESTORE_DELAY,
        || async { os_focus::paste::simulate_paste().await },
    )
    .await;

    match paste_res {
        Ok(()) => {
            record_commit_history(&state.history_store, settings.history_enabled, &req);
            Ok(CommitOutcome {
                pasted: true,
                copied_fallback: false,
                warning_message: None,
            })
        }
        Err(err) => {
            // Preserve user's draft in Floating Bar and keep target handle for retry.
            state.set_target_window(Some(target_handle));
            if let Some(window) = app.get_webview_window("floating-bar") {
                let _ = window.show();
                let _ = window.set_focus();
                state.input_watcher.set_bar_visible(true);
            }
            Err(err)
        }
    }
}

pub fn cancel_session(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.cancel_active_preview();
    state.input_watcher.set_bar_visible(false);
    state.input_watcher.set_bypass_until_next_click(true);
    let target = state.take_target_window();

    if let Some(window) = app.get_webview_window("floating-bar") {
        let _ = window.hide();
    }

    if let Some(ref handle) = target {
        let _ = os_focus::restore_target_window(handle);
    }
}

const TOOLTIP_DEFAULT_WIDTH: f64 = 380.0;
const TOOLTIP_DEFAULT_HEIGHT: f64 = 135.0;

fn resolve_logical_cursor(
    app: &AppHandle,
    cursor_pt: Option<(f64, f64)>,
) -> Option<(f64, f64)> {
    if let Some(pt) = cursor_pt {
        return Some(pt);
    }
    let cursor = app.cursor_position().ok()?;
    let monitors = app.available_monitors().unwrap_or_default();
    let scale = monitors
        .iter()
        .find(|m| {
            let p = m.position();
            let s = m.size();
            cursor.x >= p.x as f64
                && cursor.x < (p.x + s.width as i32) as f64
                && cursor.y >= p.y as f64
                && cursor.y < (p.y + s.height as i32) as f64
        })
        .map(|m| m.scale_factor())
        .or_else(|| app.primary_monitor().ok().flatten().map(|m| m.scale_factor()))
        .unwrap_or(1.0);
    Some((cursor.x / scale, cursor.y / scale))
}

fn position_tooltip_near_anchor(
    app: &AppHandle,
    window: &tauri::WebviewWindow,
    anchor: (f64, f64),
    width: f64,
    height: f64,
) {
    let (ax, ay) = anchor;
    let monitors = app.available_monitors().unwrap_or_default();
    let matched_monitor = monitors
        .iter()
        .find(|m| {
            let scale = m.scale_factor().max(0.5);
            let p = m.position();
            let s = m.size();
            let mx = p.x as f64 / scale;
            let my = p.y as f64 / scale;
            let mw = s.width as f64 / scale;
            let mh = s.height as f64 / scale;
            ax >= mx && ax < mx + mw && ay >= my && ay < my + mh
        })
        .cloned()
        .or_else(|| window.current_monitor().ok().flatten())
        .or_else(|| app.primary_monitor().ok().flatten());

    if let Some(monitor) = matched_monitor {
        let scale = monitor.scale_factor().max(0.5);
        let p = monitor.position();
        let s = monitor.size();
        let mx = p.x as f64 / scale;
        let my = p.y as f64 / scale;
        let mw = s.width as f64 / scale;
        let mh = s.height as f64 / scale;

        let min_x = mx + 12.0;
        let max_x = (mx + mw - width - 12.0).max(min_x);
        let min_y = my + 24.0;
        let max_y = (my + mh - height - 12.0).max(min_y);

        let desired_x = (ax - (width / 2.0)).clamp(min_x, max_x);
        let below_y = ay + 14.0;
        let desired_y = if below_y <= max_y {
            below_y
        } else {
            (ay - height - 14.0).clamp(min_y, max_y)
        };

        let phys_x = (desired_x * scale).round() as i32;
        let phys_y = (desired_y * scale).round() as i32;
        let _ = window.set_position(PhysicalPosition::new(phys_x, phys_y));
    } else {
        let _ = window.set_position(LogicalPosition::new(
            (ax - width / 2.0).max(12.0),
            ay + 14.0,
        ));
    }
}

pub fn open_selection_tooltip(app: &AppHandle, text: String, cursor_pt: Option<(f64, f64)>) {
    let state = app.state::<AppState>();
    let Ok(settings) = state.current_settings() else {
        return;
    };
    if !settings.selection_translate_enabled {
        return;
    }

    let trimmed = text.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 4000 {
        return;
    }

    let request_id = state
        .selection_request_counter
        .fetch_add(1, Ordering::Relaxed)
        + 1;

    let payload = SelectionEventPayload {
        request_id,
        text: trimmed.to_string(),
        target_lang: settings.selection_target_lang.clone(),
    };

    if let Ok(mut guard) = state.last_selection_event.lock() {
        *guard = Some(payload.clone());
    }

    let anchor = resolve_logical_cursor(app, cursor_pt).unwrap_or((300.0, 200.0));
    if let Ok(mut guard) = state.selection_anchor.lock() {
        *guard = Some(anchor);
    }

    if let Some(window) = app.get_webview_window("selection-tooltip") {
        let _ = window.set_size(LogicalSize::new(TOOLTIP_DEFAULT_WIDTH, TOOLTIP_DEFAULT_HEIGHT));
        position_tooltip_near_anchor(
            app,
            &window,
            anchor,
            TOOLTIP_DEFAULT_WIDTH,
            TOOLTIP_DEFAULT_HEIGHT,
        );
        os_focus::show_non_activating_window(&window);
    }

    state.input_watcher.set_selection_tooltip_visible(true);
    let _ = app.emit(EVENT_SELECTION_TRIGGERED, &payload);
}

pub fn dismiss_selection_tooltip(app: &AppHandle) {
    let state = app.state::<AppState>();
    state.input_watcher.set_selection_tooltip_visible(false);
    if let Some(window) = app.get_webview_window("selection-tooltip") {
        let _ = window.hide();
    }
}

pub fn resize_selection_tooltip(app: &AppHandle, width: f64, height: f64) -> Result<(), AppError> {
    let state = app.state::<AppState>();
    let Some(window) = app.get_webview_window("selection-tooltip") else {
        return Ok(());
    };
    let w = width.clamp(280.0, 480.0);
    let h = height.clamp(90.0, 520.0);
    let _ = window.set_size(LogicalSize::new(w, h));
    if let Ok(guard) = state.selection_anchor.lock() {
        if let Some(anchor) = *guard {
            position_tooltip_near_anchor(app, &window, anchor, w, h);
        }
    }
    Ok(())
}

pub fn set_selection_translate(app: &AppHandle, enabled: bool) -> Result<AppSettings, AppError> {
    let state = app.state::<AppState>();
    let mut next = state.current_settings()?;
    next.selection_translate_enabled = enabled;
    save_settings(app, next)
}

pub fn get_last_selection_event(state: &AppState) -> Option<SelectionEventPayload> {
    state
        .last_selection_event
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
}

pub async fn lookup_selection(
    app: &AppHandle,
    req: SelectionLookupRequest,
) -> Result<SelectionLookupResult, AppError> {
    let state = app.state::<AppState>();
    let settings = state.current_settings()?;
    selection_lookup::lookup_selection(req, &settings, &state.secret_manager, &state.http_client)
        .await
}

fn record_commit_history(store: &HistoryStore, history_enabled: bool, req: &CommitRequest) {
    if !history_enabled {
        return;
    }
    let timestamp_ms = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let item = HistoryItem {
        id: Uuid::new_v4().to_string(),
        timestamp_ms,
        source_lang: req.source_lang.clone(),
        target_lang: req.target_lang.clone(),
        tone: req.tone,
        source_text: req.source_text.clone(),
        translated_text: req.translated_text.clone(),
    };

    if let Err(err) = store.record_if_enabled(history_enabled, item) {
        tracing::warn!(error = %err.code(), "history_record_failed");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tray_source_swap_prevents_identical_explicit_pair() {
        let mut settings = AppSettings::default(); // vi -> en
        apply_tray_source_lang(&mut settings, "en");
        assert_eq!(settings.source_lang, "en");
        assert_eq!(settings.target_lang, "vi");

        apply_tray_source_lang(&mut settings, "ja");
        assert_eq!(settings.source_lang, "ja");
        assert_eq!(settings.recent_languages[0], "ja");
    }

    #[test]
    fn tray_target_swap_prevents_identical_explicit_pair() {
        let mut settings = AppSettings::default(); // vi -> en
        apply_tray_target_lang(&mut settings, "vi");
        assert_eq!(settings.source_lang, "en");
        assert_eq!(settings.target_lang, "vi");

        apply_tray_target_lang(&mut settings, "zh-CN");
        assert_eq!(settings.target_lang, "zh-CN");
        assert_eq!(settings.recent_languages[0], "zh-CN");
    }

    #[test]
    fn new_preview_token_cancels_previous_token() {
        let dir = tempfile::tempdir().expect("tempdir");
        let state = AppState::initialize(
            SettingsRepository::new(dir.path().join("settings.json")),
            HistoryStore::new(dir.path().join("history.json")),
            dir.path().join("offline_models"),
            Arc::new(SecretManager::new(
                Arc::new(crate::secrets::InMemorySecretStore::default()),
                Arc::new(crate::secrets::InMemoryEnvLookup::default()),
            )),
        )
        .expect("init state");

        let first = state.new_preview_token();
        assert!(!first.is_cancelled());
        let second = state.new_preview_token();
        assert!(first.is_cancelled());
        assert!(!second.is_cancelled());

        state.cancel_active_preview();
        assert!(second.is_cancelled());
    }

    #[test]
    fn normalize_and_parse_shortcuts_handles_punctuation_and_rejects_duplicates() {
        assert_eq!(
            normalize_shortcut_str("CommandOrControl+;"),
            "CommandOrControl+Semicolon"
        );
        assert_eq!(
            normalize_shortcut_str("CommandOrControl+'"),
            "CommandOrControl+Quote"
        );
        assert_eq!(
            normalize_shortcut_str("CommandOrControl+E"),
            "CommandOrControl+E"
        );

        assert!(parse_shortcut("CommandOrControl+;").is_ok());
        assert!(parse_shortcut("CommandOrControl+'").is_ok());
        assert!(parse_shortcut("CommandOrControl+E").is_ok());

        let dup = ensure_distinct_hotkeys(
            "CommandOrControl+;",
            "CommandOrControl+Semicolon",
            "CommandOrControl+Shift+E",
        );
        assert!(matches!(dup, Err(AppError::ShortcutConflict(_))));

        let dup_sel = ensure_distinct_hotkeys(
            "CommandOrControl+Alt+T",
            "CommandOrControl+E",
            "CommandOrControl+E",
        );
        assert!(matches!(dup_sel, Err(AppError::ShortcutConflict(_))));

        assert!(ensure_distinct_hotkeys(
            "CommandOrControl+Alt+T",
            "CommandOrControl+;",
            "CommandOrControl+Shift+E"
        )
        .is_ok());
    }

    #[test]
    fn apply_tray_ui_language_normalizes_value() {
        let mut settings = AppSettings::default();
        assert_eq!(settings.ui_language, "en");

        apply_tray_ui_language(&mut settings, "VI");
        assert_eq!(settings.ui_language, "vi");

        apply_tray_ui_language(&mut settings, "auto");
        assert_eq!(settings.ui_language, "auto");

        apply_tray_ui_language(&mut settings, "invalid");
        assert_eq!(settings.ui_language, "en");
    }
}
