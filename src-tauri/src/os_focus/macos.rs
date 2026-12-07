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
    fn AXIsProcessTrustedWithOptions(options: *const std::ffi::c_void) -> bool;
    fn CGRequestListenEventAccess() -> bool;
    static kAXTrustedCheckOptionPrompt: *const std::ffi::c_void;
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFBooleanTrue: *const std::ffi::c_void;
    fn CFDictionaryCreate(
        allocator: *const std::ffi::c_void,
        keys: *const *const std::ffi::c_void,
        values: *const *const std::ffi::c_void,
        num_values: isize,
        key_callbacks: *const std::ffi::c_void,
        value_callbacks: *const std::ffi::c_void,
    ) -> *const std::ffi::c_void;
    fn CFRelease(cf: *const std::ffi::c_void);
}

/// Direct in-process check without spawning a helper process (used by `--check-ax-trust`).
pub fn raw_process_ax_trusted() -> bool {
    // SAFETY: `AXIsProcessTrusted` is a thread-safe C ABI function in ApplicationServices.
    unsafe { AXIsProcessTrusted() }
}

/// Checks Accessibility trust, bypassing HIServices' stale per-process negative cache on macOS
/// by running a lightweight `--check-ax-trust` child check when the parent process cached `false`.
/// Returns `(granted, newly_granted_needs_relaunch)`.
pub fn check_accessibility_trust_live() -> (bool, bool) {
    if raw_process_ax_trusted() {
        return (true, false);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Ok(status) = std::process::Command::new(exe)
            .arg("--check-ax-trust")
            .status()
        {
            if status.success() {
                return (true, true);
            }
        }
    }
    (false, false)
}

pub fn is_accessibility_granted() -> bool {
    check_accessibility_trust_live().0
}

/// Registers this exact binary in macOS Privacy & Security → Accessibility / Input Monitoring
/// and triggers the native OS trust prompt when not yet granted.
pub fn prompt_accessibility_once() {
    if is_accessibility_granted() {
        return;
    }
    unsafe {
        let keys = [kAXTrustedCheckOptionPrompt];
        let values = [kCFBooleanTrue];
        let dict = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            std::ptr::null(),
            std::ptr::null(),
        );
        if !dict.is_null() {
            let _ = AXIsProcessTrustedWithOptions(dict);
            CFRelease(dict);
        }
        let _ = CGRequestListenEventAccess();
    }
}

pub fn open_accessibility_settings() -> Result<(), AppError> {
    if !is_accessibility_granted() {
        // Clear any stale ad-hoc CDHash entry from an earlier build so macOS registers
        // the current `/Applications/QuickTranslate.app` binary cleanly.
        let _ = std::process::Command::new("/usr/bin/tccutil")
            .args(["reset", "Accessibility", "com.quicktranslate.desktop"])
            .status();
    }

    // Trigger macOS's native Accessibility & Input Monitoring registration prompts for this exact binary.
    unsafe {
        let keys = [kAXTrustedCheckOptionPrompt];
        let values = [kCFBooleanTrue];
        let dict = CFDictionaryCreate(
            std::ptr::null(),
            keys.as_ptr(),
            values.as_ptr(),
            1,
            std::ptr::null(),
            std::ptr::null(),
        );
        if !dict.is_null() {
            let _ = AXIsProcessTrustedWithOptions(dict);
            CFRelease(dict);
        }
        let _ = CGRequestListenEventAccess();
    }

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

/// Shows the selection tooltip window above normal/fullscreen windows WITHOUT activating
/// QuickTranslate or stealing keyboard focus from the external app.
pub fn show_non_activating_macos_window(window: &tauri::WebviewWindow) {
    let _ = window.show();
    // SAFETY: Called on the main thread for a valid Tauri `WebviewWindow`.
    unsafe {
        if let Ok(ns_win_ptr) = window.ns_window() {
            if !ns_win_ptr.is_null() {
                let ns_win = ns_win_ptr.cast::<objc2::runtime::AnyObject>();
                let level: isize = 8;
                let _: () = objc2::msg_send![ns_win, setLevel: level];
                let _: () = objc2::msg_send![ns_win, setHidesOnDeactivate: false];
                // CanJoinAllSpaces (1 << 0) | Stationary (1 << 4) | FullScreenAuxiliary (1 << 8)
                let behavior: usize = (1usize << 0) | (1usize << 4) | (1usize << 8);
                let _: () = objc2::msg_send![ns_win, setCollectionBehavior: behavior];
                let _: () = objc2::msg_send![ns_win, orderFrontRegardless];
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
