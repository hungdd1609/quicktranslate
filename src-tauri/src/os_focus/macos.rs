use std::thread;
use std::time::{Duration, Instant};

use objc2_app_kit::{NSApplicationActivationOptions, NSRunningApplication, NSWorkspace};

use crate::error::AppError;
use crate::os_focus::TargetWindowHandle;

const FOCUS_RESTORE_TIMEOUT: Duration = Duration::from_millis(150);
const FOCUS_POLL_INTERVAL: Duration = Duration::from_millis(15);

#[link(name = "ApplicationServices", kind = "framework")]
extern "C" {
    fn AXIsProcessTrusted() -> bool;
}

pub fn is_accessibility_granted() -> bool {
    // SAFETY: `AXIsProcessTrusted` is a thread-safe C ABI function in ApplicationServices.
    unsafe { AXIsProcessTrusted() }
}

pub fn open_accessibility_settings() -> Result<(), AppError> {
    std::process::Command::new("/usr/bin/open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .spawn()
        .map_err(|e| {
            AppError::FocusOrPasteError(format!("Failed to open System Settings: {e}"))
        })?;
    Ok(())
}

/// Configures the Floating Translate Bar `NSWindow` to join all Spaces and appear
/// over macOS fullscreen applications (`NSWindowCollectionBehaviorCanJoinAllSpaces | FullScreenAuxiliary`).
pub fn configure_macos_floating_panel(window: &tauri::WebviewWindow) {
    if let Ok(ns_win_ptr) = window.ns_window() {
        if !ns_win_ptr.is_null() {
            // SAFETY: `ns_win_ptr` is a valid AppKit `NSWindow*` managed by Tauri on the main thread.
            unsafe {
                let ns_win = ns_win_ptr.cast::<objc2::runtime::AnyObject>();
                let behavior: usize = (1usize << 0) | (1usize << 8);
                let _: () = objc2::msg_send![ns_win, setCollectionBehavior: behavior];
            }
        }
    }
}

/// Explicitly activates the QuickTranslate accessory process and makes `window` key & frontmost
/// so keyboard input immediately enters the Floating Bar even under `ActivationPolicy::Accessory`.
pub fn activate_macos_window(window: &tauri::WebviewWindow) {
    // SAFETY: Called on the main thread for a valid Tauri `WebviewWindow`.
    unsafe {
        let current = NSRunningApplication::currentApplication();
        #[allow(deprecated)]
        let _ = current.activateWithOptions(
            NSApplicationActivationOptions::NSApplicationActivateIgnoringOtherApps,
        );
        if let Ok(ns_win_ptr) = window.ns_window() {
            if !ns_win_ptr.is_null() {
                let ns_win = ns_win_ptr.cast::<objc2::runtime::AnyObject>();
                let null_sender: *const objc2::runtime::AnyObject = std::ptr::null();
                let _: () = objc2::msg_send![ns_win, makeKeyAndOrderFront: null_sender];
            }
        }
    }
}

pub fn capture_target_window() -> Option<TargetWindowHandle> {
    // SAFETY: Calling AppKit `NSWorkspace.sharedWorkspace.frontmostApplication` on macOS.
    unsafe {
        let workspace = NSWorkspace::sharedWorkspace();
        let frontmost = workspace.frontmostApplication()?;
        let pid = frontmost.processIdentifier();
        let own_pid = std::process::id() as i32;
        if pid <= 0 || pid == own_pid {
            return None;
        }
        let bundle_id = frontmost.bundleIdentifier().map(|s| s.to_string());
        Some(TargetWindowHandle { pid, bundle_id })
    }
}

pub fn restore_target_window(handle: &TargetWindowHandle) -> Result<(), AppError> {
    // SAFETY: Uses `NSRunningApplication::runningApplicationWithProcessIdentifier` and
    // `activateWithOptions` for a previously captured valid PID.
    unsafe {
        let Some(app) = NSRunningApplication::runningApplicationWithProcessIdentifier(handle.pid)
        else {
            return Err(AppError::FocusOrPasteError(
                "Target application is no longer running.".into(),
            ));
        };

        #[allow(deprecated)]
        let activated =
            app.activateWithOptions(NSApplicationActivationOptions::NSApplicationActivateIgnoringOtherApps);
        if !activated {
            tracing::warn!(pid = handle.pid, "macos_activate_returned_false");
        }

        let deadline = Instant::now() + FOCUS_RESTORE_TIMEOUT;
        let workspace = NSWorkspace::sharedWorkspace();
        while Instant::now() < deadline {
            if let Some(frontmost) = workspace.frontmostApplication() {
                if frontmost.processIdentifier() == handle.pid {
                    return Ok(());
                }
            }
            thread::sleep(FOCUS_POLL_INTERVAL);
        }
    }

    tracing::warn!(
        pid = handle.pid,
        "macos_focus_restore_poll_timed_out"
    );
    Err(AppError::FocusOrPasteError(
        "Could not verify that the target window regained focus. Translation copied to clipboard — press Cmd+V to paste."
            .into(),
    ))
}
