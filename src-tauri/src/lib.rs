pub mod clipboard_guard;
pub mod commands;
pub mod config;
pub mod error;
pub mod input_watcher;
pub mod language_catalog;
pub mod orchestrator;
pub mod os_focus;
pub mod secrets;
pub mod telemetry;
pub mod translator;
pub mod tray;

use std::sync::Arc;

use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

use crate::config::{HistoryStore, SettingsRepository};
use crate::orchestrator::AppState;
use crate::secrets::SecretManager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    telemetry::init_telemetry();

    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            // Focus Settings window if user tries launching a second instance.
            let _ = orchestrator::open_settings_window(app, None);
        }))
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_store::Builder::default().build())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .setup(|app| {
            #[cfg(target_os = "macos")]
            app.set_activation_policy(tauri::ActivationPolicy::Accessory);

            let config_dir = app.path().app_config_dir()?;
            let settings_repo = SettingsRepository::new(config_dir.join("settings.json"));
            let history_store = HistoryStore::new(config_dir.join("history.json"));
            let secret_manager = Arc::new(SecretManager::os_default());

            let state = AppState::initialize(settings_repo, history_store, secret_manager)
                .map_err(|e| std::io::Error::other(e.user_message()))?;
            let initial_settings = state
                .current_settings()
                .map_err(|e| std::io::Error::other(e.user_message()))?;

            let tray_handles = tray::init_tray(app.handle(), &initial_settings)
                .map_err(|e| std::io::Error::other(e.user_message()))?;
            if let Ok(mut guard) = state.tray_handles.lock() {
                *guard = Some(tray_handles);
            }

            let watcher_state = Arc::clone(&state.input_watcher);
            app.manage(state);

            input_watcher::start(app.handle().clone(), watcher_state);

            if let Err(err) =
                orchestrator::register_global_shortcut(app.handle(), &initial_settings.hotkey)
            {
                tracing::warn!(error = %err.code(), "initial_hotkey_registration_failed");
            }

            if let Err(err) = orchestrator::register_toggle_mode_shortcut(
                app.handle(),
                &initial_settings.toggle_mode_hotkey,
            ) {
                tracing::warn!(error = %err.code(), "initial_toggle_hotkey_registration_failed");
            }

            orchestrator::sync_autostart(app.handle(), initial_settings.auto_start_enabled);

            // Keep app running in background tray when user closes Settings window.
            if let Some(settings_window) = app.get_webview_window("settings") {
                let win_clone = settings_window.clone();
                settings_window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        let _ = win_clone.hide();
                    }
                });
            }

            if let Some(bar_window) = app.get_webview_window("floating-bar") {
                os_focus::configure_floating_panel(&bar_window);
                let app_handle = app.handle().clone();
                let bar_win_clone = bar_window.clone();
                bar_window.on_window_event(move |event| match event {
                    WindowEvent::CloseRequested { api, .. } => {
                        api.prevent_close();
                        orchestrator::cancel_session(&app_handle);
                    }
                    WindowEvent::Focused(false) => {
                        let state = app_handle.state::<AppState>();
                        let auto_on = state
                            .current_settings()
                            .map(|s| s.auto_intercept_enabled)
                            .unwrap_or(true);
                        let now = crate::input_watcher::InputWatcherState::now_ms();
                        let activating_until = state
                            .input_watcher
                            .activating_until_ms
                            .load(std::sync::atomic::Ordering::Relaxed);
                        // Only auto-hide if focus moved to an external app (never hide when
                        // opening native <select> popups or Settings inside QuickTranslate).
                        if auto_on
                            && now >= activating_until
                            && os_focus::capture_target_window().is_some()
                        {
                            let _ = bar_win_clone.hide();
                            state.input_watcher.set_bar_visible(false);
                        }
                    }
                    _ => {}
                });
            }

            #[cfg(target_os = "macos")]
            if !os_focus::check_os_permissions().accessibility_granted {
                let _ = orchestrator::open_settings_window(
                    app.handle(),
                    Some("permissions".to_string()),
                );
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::set_auto_intercept,
            commands::get_key_status,
            commands::set_api_key,
            commands::delete_api_key,
            commands::test_provider_connection,
            commands::translate_preview,
            commands::commit_translation,
            commands::cancel_session,
            commands::save_bar_position,
            commands::get_history,
            commands::clear_history,
            commands::check_os_permissions,
            commands::open_accessibility_settings,
            commands::open_settings_window,
            commands::set_floating_bar_expanded,
        ])
        .run(tauri::generate_context!())
        .expect("error while running QuickTranslate");
}
