pub mod clipboard_guard;
pub mod commands;
pub mod config;
pub mod error;
pub mod i18n;
pub mod input_watcher;
pub mod language_catalog;
pub mod offline;
pub mod orchestrator;
pub mod os_focus;
pub mod secrets;
pub mod selection_lookup;
pub mod telemetry;
pub mod translator;
pub mod tray;

use std::sync::Arc;

use tauri::{Manager, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

use crate::config::{HistoryStore, SettingsRepository};
use crate::orchestrator::AppState;
use crate::secrets::SecretManager;

fn qtmodel_asset_path(uri: &tauri::http::Uri) -> String {
    let path = uri.path();
    if let Some(host) = uri.host() {
        if !host.is_empty() && host != "localhost" && host != "qtmodel.localhost" {
            return format!("/{host}{path}");
        }
    }
    path.to_string()
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    telemetry::init_telemetry();

    tauri::Builder::default()
        .register_uri_scheme_protocol("qtmodel", |ctx, request| {
            if request.method() == tauri::http::Method::OPTIONS {
                return tauri::http::Response::builder()
                    .status(tauri::http::StatusCode::NO_CONTENT)
                    .header("Access-Control-Allow-Origin", "*")
                    .header("Access-Control-Allow-Methods", "GET, HEAD, OPTIONS")
                    .header("Access-Control-Allow-Headers", "*")
                    .body(Vec::new())
                    .unwrap_or_default();
            }

            let state = ctx.app_handle().state::<AppState>();
            let rel_path = qtmodel_asset_path(request.uri());
            match state.offline_manager.resolve_model_asset(&rel_path) {
                Some((bytes, content_type)) => tauri::http::Response::builder()
                    .status(tauri::http::StatusCode::OK)
                    .header("Content-Type", content_type)
                    .header("Access-Control-Allow-Origin", "*")
                    .header("Cache-Control", "public, max-age=3600")
                    .body(bytes)
                    .unwrap_or_default(),
                None => tauri::http::Response::builder()
                    .status(tauri::http::StatusCode::NOT_FOUND)
                    .header("Access-Control-Allow-Origin", "*")
                    .body(Vec::new())
                    .unwrap_or_default(),
            }
        })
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
            let data_dir = app.path().app_data_dir()?;
            let settings_repo = SettingsRepository::new(config_dir.join("settings.json"));
            let history_store = HistoryStore::new(config_dir.join("history.json"));
            let models_dir = data_dir.join("offline_models");
            let secret_manager = Arc::new(SecretManager::os_default());

            let state =
                AppState::initialize(settings_repo, history_store, models_dir, secret_manager)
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

            if let Err(err) = orchestrator::register_toggle_selection_shortcut(
                app.handle(),
                &initial_settings.toggle_selection_hotkey,
            ) {
                tracing::warn!(
                    error = %err.code(),
                    "initial_toggle_selection_hotkey_registration_failed"
                );
            }

            orchestrator::sync_autostart(app.handle(), initial_settings.auto_start_enabled);

            if (initial_settings.selection_translate_enabled
                || initial_settings.auto_intercept_enabled)
                && !os_focus::check_os_permissions().accessibility_granted
            {
                os_focus::prompt_accessibility_once();
                let app_for_perm = app.handle().clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(650));
                    let app_main = app_for_perm.clone();
                    let _ = app_for_perm.run_on_main_thread(move || {
                        let _ = orchestrator::open_settings_window(
                            &app_main,
                            Some("permissions".to_string()),
                        );
                    });
                });
            }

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

            if let Some(tooltip_window) = app.get_webview_window("selection-tooltip") {
                let app_handle = app.handle().clone();
                tooltip_window.on_window_event(move |event| {
                    if let WindowEvent::CloseRequested { api, .. } = event {
                        api.prevent_close();
                        orchestrator::dismiss_selection_tooltip(&app_handle);
                    }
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
            commands::list_offline_packs,
            commands::download_offline_pack,
            commands::cancel_offline_download,
            commands::delete_offline_pack,
            commands::lookup_selection,
            commands::get_last_selection_event,
            commands::dismiss_selection_tooltip,
            commands::set_selection_translate,
            commands::set_selection_tooltip_size,
        ])
        .run(tauri::generate_context!())
        .expect("error while running QuickTranslate");
}
