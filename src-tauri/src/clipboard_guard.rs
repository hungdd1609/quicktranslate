use std::time::Duration;

use tauri::AppHandle;
use tauri_plugin_clipboard_manager::ClipboardExt;

use crate::error::AppError;

pub const POST_PASTE_RESTORE_DELAY: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RgbaImageSnapshot {
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ClipboardSnapshot {
    Text(String),
    Image(RgbaImageSnapshot),
    EmptyOrUnsupported,
}

pub trait ClipboardBackend: Send + Sync {
    fn read_text(&self) -> Result<Option<String>, AppError>;
    fn write_text(&self, text: &str) -> Result<(), AppError>;
    fn read_image(&self) -> Result<Option<RgbaImageSnapshot>, AppError>;
    fn write_image(&self, image: &RgbaImageSnapshot) -> Result<(), AppError>;
}

/// Production clipboard backend wrapping `tauri-plugin-clipboard-manager`.
#[derive(Clone)]
pub struct TauriClipboardBackend {
    app: AppHandle,
}

impl TauriClipboardBackend {
    pub fn new(app: AppHandle) -> Self {
        Self { app }
    }
}

impl ClipboardBackend for TauriClipboardBackend {
    fn read_text(&self) -> Result<Option<String>, AppError> {
        match self.app.clipboard().read_text() {
            Ok(text) => Ok(Some(text)),
            Err(_) => Ok(None),
        }
    }

    fn write_text(&self, text: &str) -> Result<(), AppError> {
        self.app
            .clipboard()
            .write_text(text)
            .map_err(|e| AppError::FocusOrPasteError(format!("Failed to write to clipboard: {e}")))
    }

    fn read_image(&self) -> Result<Option<RgbaImageSnapshot>, AppError> {
        match self.app.clipboard().read_image() {
            Ok(img) => Ok(Some(RgbaImageSnapshot {
                rgba: img.rgba().to_vec(),
                width: img.width(),
                height: img.height(),
            })),
            Err(_) => Ok(None),
        }
    }

    fn write_image(&self, image: &RgbaImageSnapshot) -> Result<(), AppError> {
        let tauri_img = tauri::image::Image::new(&image.rgba, image.width, image.height);
        self.app
            .clipboard()
            .write_image(&tauri_img)
            .map_err(|e| {
                AppError::FocusOrPasteError(format!("Failed to restore clipboard image: {e}"))
            })
    }
}

/// Captures existing plain text or RGBA image from the OS clipboard.
pub fn snapshot_clipboard(backend: &dyn ClipboardBackend) -> ClipboardSnapshot {
    if let Ok(Some(text)) = backend.read_text() {
        if !text.is_empty() {
            return ClipboardSnapshot::Text(text);
        }
        if let Ok(Some(img)) = backend.read_image() {
            return ClipboardSnapshot::Image(img);
        }
        return ClipboardSnapshot::Text(text);
    }

    if let Ok(Some(img)) = backend.read_image() {
        return ClipboardSnapshot::Image(img);
    }

    ClipboardSnapshot::EmptyOrUnsupported
}

/// Restores a previously captured clipboard snapshot.
pub fn restore_clipboard_snapshot(
    backend: &dyn ClipboardBackend,
    snapshot: ClipboardSnapshot,
) -> Result<(), AppError> {
    match snapshot {
        ClipboardSnapshot::Text(orig) => backend.write_text(&orig),
        ClipboardSnapshot::Image(img) => backend.write_image(&img),
        ClipboardSnapshot::EmptyOrUnsupported => Ok(()),
    }
}

/// Snapshots clipboard, writes `text_to_paste`, executes `paste_fn`, waits
/// `post_paste_delay` for async targets to consume the paste, and ALWAYS restores
/// the original clipboard snapshot — even when `paste_fn` returns `Err`.
pub async fn execute_with_clipboard_guard<F, Fut>(
    backend: &dyn ClipboardBackend,
    text_to_paste: &str,
    post_paste_delay: Duration,
    paste_fn: F,
) -> Result<(), AppError>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<(), AppError>>,
{
    let snapshot = snapshot_clipboard(backend);
    backend.write_text(text_to_paste)?;

    let paste_result = paste_fn().await;

    if paste_result.is_ok() && !post_paste_delay.is_zero() {
        tokio::time::sleep(post_paste_delay).await;
    }

    if let Err(restore_err) = restore_clipboard_snapshot(backend, snapshot) {
        tracing::warn!(error = %restore_err.code(), "clipboard_restore_failed");
        if paste_result.is_ok() {
            return Err(restore_err);
        }
    }

    paste_result
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use super::*;

    #[derive(Debug)]
    struct MockClipboard {
        state: Mutex<ClipboardSnapshot>,
        writes: Mutex<Vec<String>>,
    }

    impl MockClipboard {
        fn with_snapshot(snapshot: ClipboardSnapshot) -> Self {
            Self {
                state: Mutex::new(snapshot),
                writes: Mutex::new(Vec::new()),
            }
        }

        fn current(&self) -> ClipboardSnapshot {
            self.state.lock().expect("lock").clone()
        }
    }

    impl ClipboardBackend for MockClipboard {
        fn read_text(&self) -> Result<Option<String>, AppError> {
            match &*self.state.lock().expect("lock") {
                ClipboardSnapshot::Text(s) => Ok(Some(s.clone())),
                _ => Ok(None),
            }
        }

        fn write_text(&self, text: &str) -> Result<(), AppError> {
            self.writes.lock().expect("lock").push(text.to_string());
            *self.state.lock().expect("lock") = ClipboardSnapshot::Text(text.to_string());
            Ok(())
        }

        fn read_image(&self) -> Result<Option<RgbaImageSnapshot>, AppError> {
            match &*self.state.lock().expect("lock") {
                ClipboardSnapshot::Image(img) => Ok(Some(img.clone())),
                _ => Ok(None),
            }
        }

        fn write_image(&self, image: &RgbaImageSnapshot) -> Result<(), AppError> {
            *self.state.lock().expect("lock") = ClipboardSnapshot::Image(image.clone());
            Ok(())
        }
    }

    #[tokio::test]
    async fn restores_original_text_after_successful_paste() {
        let mock = MockClipboard::with_snapshot(ClipboardSnapshot::Text("original-clip".into()));
        let mut observed_during_paste = None;

        execute_with_clipboard_guard(
            &mock,
            "translated-clip",
            Duration::from_millis(5),
            || async {
                observed_during_paste = mock.read_text()?;
                Ok(())
            },
        )
        .await
        .expect("guard succeeds");

        assert_eq!(observed_during_paste.as_deref(), Some("translated-clip"));
        assert_eq!(
            mock.current(),
            ClipboardSnapshot::Text("original-clip".into())
        );
    }

    #[tokio::test]
    async fn restores_original_rgba_image_after_successful_paste() {
        let img = RgbaImageSnapshot {
            rgba: vec![255, 0, 128, 255, 0, 255, 0, 255],
            width: 2,
            height: 1,
        };
        let mock = MockClipboard::with_snapshot(ClipboardSnapshot::Image(img.clone()));

        execute_with_clipboard_guard(
            &mock,
            "translated-clip",
            Duration::from_millis(2),
            || async {
                assert_eq!(mock.read_text()?.as_deref(), Some("translated-clip"));
                Ok(())
            },
        )
        .await
        .expect("guard succeeds");

        assert_eq!(mock.current(), ClipboardSnapshot::Image(img));
    }

    #[tokio::test]
    async fn restores_original_clipboard_even_when_paste_fails() {
        let mock = MockClipboard::with_snapshot(ClipboardSnapshot::Text("important-data".into()));

        let err = execute_with_clipboard_guard(
            &mock,
            "translated-clip",
            Duration::from_millis(5),
            || async { Err(AppError::FocusOrPasteError("Target window closed".into())) },
        )
        .await
        .expect_err("paste error should propagate");

        assert!(matches!(err, AppError::FocusOrPasteError(_)));
        assert_eq!(
            mock.current(),
            ClipboardSnapshot::Text("important-data".into())
        );
    }
}
