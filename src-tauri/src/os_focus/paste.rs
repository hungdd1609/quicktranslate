use crate::error::AppError;

/// Simulates ONLY `Cmd+V` (macOS) or `Ctrl+V` (Windows/other) to insert translated text
/// into the currently focused target textbox.
///
/// SECURITY / SAFETY INVARIANT: This function NEVER sends `Enter` / `Return`.
pub async fn simulate_paste() -> Result<(), AppError> {
    tokio::task::spawn_blocking(simulate_paste_blocking)
        .await
        .map_err(|e| AppError::FocusOrPasteError(format!("Paste task failed: {e}")))?
}

#[cfg(target_os = "macos")]
mod macos_paste {
    use std::ffi::c_void;

    use crate::error::AppError;

    type CGEventSourceRef = *mut c_void;
    type CGEventRef = *mut c_void;

    // `kCGEventSourceStatePrivate = -1` isolates synthetic Cmd+V from any physical keys
    // still held/bouncing on the hardware keyboard.
    const K_CG_EVENT_SOURCE_STATE_PRIVATE: i32 = -1;
    const K_CG_SESSION_EVENT_TAP: u32 = 1;
    const K_VK_ANSI_V: u16 = 0x09;
    const K_CG_EVENT_FLAG_MASK_COMMAND: u64 = 1 << 20;

    #[link(name = "ApplicationServices", kind = "framework")]
    extern "C" {
        fn CGEventSourceCreate(state_id: i32) -> CGEventSourceRef;
        fn CGEventCreateKeyboardEvent(
            source: CGEventSourceRef,
            virtual_key: u16,
            key_down: bool,
        ) -> CGEventRef;
        fn CGEventSetFlags(event: CGEventRef, flags: u64);
        fn CGEventPost(tap: u32, event: CGEventRef);
    }

    #[link(name = "CoreFoundation", kind = "framework")]
    extern "C" {
        fn CFRelease(cf: *const c_void);
    }

    /// Creates `(source, key_down, key_up)` for `Cmd+V` without touching HIToolbox / TSM
    /// (which crashes with `SIGTRAP` off the macOS main thread).
    pub fn build_cmd_v_events() -> Result<(CGEventSourceRef, CGEventRef, CGEventRef), AppError> {
        // SAFETY: CoreGraphics C API calls are thread-safe and do not touch HIToolbox.
        unsafe {
            let source = CGEventSourceCreate(K_CG_EVENT_SOURCE_STATE_PRIVATE);
            if source.is_null() {
                return Err(AppError::FocusOrPasteError(
                    "Failed to create CoreGraphics event source.".into(),
                ));
            }
            let key_down = CGEventCreateKeyboardEvent(source, K_VK_ANSI_V, true);
            let key_up = CGEventCreateKeyboardEvent(source, K_VK_ANSI_V, false);
            if key_down.is_null() || key_up.is_null() {
                if !key_down.is_null() {
                    CFRelease(key_down);
                }
                if !key_up.is_null() {
                    CFRelease(key_up);
                }
                CFRelease(source);
                return Err(AppError::FocusOrPasteError(
                    "Failed to create Cmd+V keyboard events.".into(),
                ));
            }
            CGEventSetFlags(key_down, K_CG_EVENT_FLAG_MASK_COMMAND);
            CGEventSetFlags(key_up, K_CG_EVENT_FLAG_MASK_COMMAND);
            Ok((source, key_down, key_up))
        }
    }

    pub fn post_cmd_v() -> Result<(), AppError> {
        let (source, key_down, key_up) = build_cmd_v_events()?;
        // SAFETY: `key_down`, `key_up`, and `source` are valid retained CoreGraphics objects.
        unsafe {
            CGEventPost(K_CG_SESSION_EVENT_TAP, key_down);
            std::thread::sleep(std::time::Duration::from_millis(8));
            CGEventPost(K_CG_SESSION_EVENT_TAP, key_up);
            CFRelease(key_down);
            CFRelease(key_up);
            CFRelease(source);
        }
        Ok(())
    }
}

#[cfg(target_os = "macos")]
fn simulate_paste_blocking() -> Result<(), AppError> {
    macos_paste::post_cmd_v()
}

#[cfg(not(target_os = "macos"))]
fn simulate_paste_blocking() -> Result<(), AppError> {
    use enigo::{Direction, Enigo, Key, Keyboard, Settings};

    let mut enigo = Enigo::new(&Settings::default())
        .map_err(|e| AppError::FocusOrPasteError(format!("Failed to initialize keyboard: {e}")))?;

    for key in [Key::Alt, Key::Control, Key::Shift, Key::Meta] {
        let _ = enigo.key(key, Direction::Release);
    }

    enigo
        .key(Key::Control, Direction::Press)
        .map_err(|e| AppError::FocusOrPasteError(format!("Failed to press modifier key: {e}")))?;

    let paste_key_res = enigo.key(Key::Unicode('v'), Direction::Click);
    let release_res = enigo.key(Key::Control, Direction::Release);

    paste_key_res
        .map_err(|e| AppError::FocusOrPasteError(format!("Failed to send paste key: {e}")))?;
    release_res.map_err(|e| {
        AppError::FocusOrPasteError(format!("Failed to release modifier key: {e}"))
    })?;

    Ok(())
}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use super::*;

    #[tokio::test]
    async fn cmd_v_event_construction_is_safe_on_tokio_worker_thread() {
        let res = tokio::task::spawn_blocking(|| {
            let (source, down, up) = macos_paste::build_cmd_v_events()?;
            unsafe {
                #[link(name = "CoreFoundation", kind = "framework")]
                extern "C" {
                    fn CFRelease(cf: *const std::ffi::c_void);
                }
                CFRelease(down);
                CFRelease(up);
                CFRelease(source);
            }
            Ok::<(), AppError>(())
        })
        .await
        .expect("join worker");

        assert!(res.is_ok());
    }
}
