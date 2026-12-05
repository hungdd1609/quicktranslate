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
    std::process::Command::new("open")
        .arg("x-apple.systempreferences:com.apple.preference.security?Privacy_Accessibility")
        .spawn()
        .map_err(|e| {
            AppError::FocusOrPasteError(format!("Failed to open System Settings: {e}"))
        })?;
    Ok(())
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
        "macos_focus_restore_poll_timed_out_proceeding"
    );
    Ok(())
}
