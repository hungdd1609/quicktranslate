use std::sync::Arc;

use tauri::AppHandle;

use crate::input_watcher::InputWatcherState;

/// Windows input watcher entry point.
///
/// Uses only existing `windows-sys` capabilities without adding extra Cargo features;
/// global hotkey activation remains available on Windows.
pub fn start(_app: AppHandle, _state: Arc<InputWatcherState>) {
    tracing::info!("windows_input_watcher_idle_using_global_hotkey");
}
