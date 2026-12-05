use enigo::{Direction, Enigo, Key, Keyboard, Settings};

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

fn simulate_paste_blocking() -> Result<(), AppError> {
    let mut enigo = Enigo::new(&Settings::default())
        .map_err(|e| AppError::FocusOrPasteError(format!("Failed to initialize keyboard: {e}")))?;

    // Release any lingering modifier keys from the global hotkey or user chord
    // before sending the paste shortcut.
    for key in [Key::Alt, Key::Control, Key::Shift, Key::Meta] {
        let _ = enigo.key(key, Direction::Release);
    }

    #[cfg(target_os = "macos")]
    let modifier = Key::Meta;
    #[cfg(not(target_os = "macos"))]
    let modifier = Key::Control;

    enigo
        .key(modifier, Direction::Press)
        .map_err(|e| AppError::FocusOrPasteError(format!("Failed to press modifier key: {e}")))?;

    let paste_key_res = enigo.key(Key::Unicode('v'), Direction::Click);
    let release_res = enigo.key(modifier, Direction::Release);

    paste_key_res
        .map_err(|e| AppError::FocusOrPasteError(format!("Failed to send paste key: {e}")))?;
    release_res.map_err(|e| {
        AppError::FocusOrPasteError(format!("Failed to release modifier key: {e}"))
    })?;

    Ok(())
}
