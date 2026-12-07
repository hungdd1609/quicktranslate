#[cfg(target_os = "macos")]
pub mod macos;
pub mod paste;
#[cfg(target_os = "windows")]
pub mod windows;

use crate::config::OsPermissionStatus;
use crate::error::AppError;

/// Platform handle to the foreground application/window captured immediately
/// when the global hotkey fires (before showing the Floating Translate Bar).
#[derive(Debug, Clone)]
pub struct TargetWindowHandle {
    #[cfg(target_os = "macos")]
    pub pid: i32,
    #[cfg(target_os = "macos")]
    pub bundle_id: Option<String>,

    #[cfg(target_os = "windows")]
    pub hwnd: isize,
    #[cfg(target_os = "windows")]
    pub pid: u32,
    #[cfg(target_os = "windows")]
    pub target_elevated: bool,

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    pub _placeholder: (),
}

/// Captures the currently active foreground window/application, ignoring QuickTranslate itself.
pub fn capture_target_window() -> Option<TargetWindowHandle> {
    #[cfg(target_os = "macos")]
    {
        macos::capture_target_window()
    }
    #[cfg(target_os = "windows")]
    {
        windows::capture_target_window()
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        None
    }
}

/// Restores focus to the previously captured target window/application and verifies
/// foreground state up to `150 ms`.
pub fn restore_target_window(handle: &TargetWindowHandle) -> Result<(), AppError> {
    #[cfg(target_os = "macos")]
    {
        macos::restore_target_window(handle)
    }
    #[cfg(target_os = "windows")]
    {
        windows::restore_target_window(handle)
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = handle;
        Ok(())
    }
}

/// Returns `true` if Windows UIPI blocks synthetic paste into an elevated target window.
pub fn is_uipi_blocked(handle: &TargetWindowHandle) -> bool {
    #[cfg(target_os = "windows")]
    {
        windows::is_uipi_blocked(handle)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = handle;
        false
    }
}

/// Direct in-process Accessibility check used by `--check-ax-trust` CLI flag.
pub fn raw_process_ax_trusted() -> bool {
    #[cfg(target_os = "macos")]
    {
        macos::raw_process_ax_trusted()
    }
    #[cfg(not(target_os = "macos"))]
    {
        true
    }
}

/// Prompts macOS Accessibility / Input Monitoring registration if not yet trusted.
pub fn prompt_accessibility_once() {
    #[cfg(target_os = "macos")]
    {
        macos::prompt_accessibility_once();
    }
}

/// Queries OS accessibility/paste permissions (and triggers seamless relaunch on macOS if
/// TCC was newly granted while the current PID held a stale negative HIServices cache).
pub fn check_os_permissions_with_app(app: Option<&tauri::AppHandle>) -> OsPermissionStatus {
    #[cfg(target_os = "macos")]
    {
        let (granted, needs_relaunch) = macos::check_accessibility_trust_live();
        if granted && needs_relaunch {
            if let Some(handle) = app.cloned() {
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(350));
                    handle.restart();
                });
            }
        }
        OsPermissionStatus {
            platform: "macos".to_string(),
            accessibility_granted: granted,
            can_open_accessibility_settings: true,
        }
    }
    #[cfg(target_os = "windows")]
    {
        let _ = app;
        OsPermissionStatus {
            platform: "windows".to_string(),
            accessibility_granted: true,
            can_open_accessibility_settings: false,
        }
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = app;
        OsPermissionStatus {
            platform: "other".to_string(),
            accessibility_granted: true,
            can_open_accessibility_settings: false,
        }
    }
}

/// Queries OS accessibility/paste permissions.
pub fn check_os_permissions() -> OsPermissionStatus {
    check_os_permissions_with_app(None)
}

/// Opens OS Accessibility settings (macOS Privacy & Security -> Accessibility).
pub fn open_accessibility_settings() -> Result<(), AppError> {
    #[cfg(target_os = "macos")]
    {
        macos::open_accessibility_settings()
    }
    #[cfg(not(target_os = "macos"))]
    {
        Ok(())
    }
}

/// Applies platform-specific window configuration so the Floating Translate Bar
/// stays on top across Spaces / fullscreen apps without stealing activation unexpectedly.
pub fn configure_floating_panel(window: &tauri::WebviewWindow) {
    let _ = window.set_visible_on_all_workspaces(true);
    #[cfg(target_os = "macos")]
    {
        macos::configure_macos_floating_panel(window);
    }
}

/// Brings a QuickTranslate window to active keyboard foreground across platforms.
pub fn activate_own_window(window: &tauri::WebviewWindow) {
    let _ = window.show();
    let _ = window.unminimize();
    #[cfg(target_os = "macos")]
    {
        macos::activate_macos_window(window);
    }
    let _ = window.set_focus();
}

/// Shows a floating tooltip window WITHOUT activating QuickTranslate or stealing
/// keyboard focus from the user's current browser/editor.
pub fn show_non_activating_window(window: &tauri::WebviewWindow) {
    #[cfg(target_os = "macos")]
    {
        macos::show_non_activating_macos_window(window);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = window.show();
    }
}
