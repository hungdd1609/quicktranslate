#[cfg(target_os = "macos")]
pub mod macos;
#[cfg(target_os = "windows")]
pub mod windows;

use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use tauri::AppHandle;

pub const ACTIVATION_BUFFER_MS: u64 = 250;

/// Shared lock-free state consulted on the OS event-tap hot path.
#[derive(Debug)]
pub struct InputWatcherState {
    pub enabled: AtomicBool,
    pub selection_enabled: AtomicBool,
    pub bar_visible: AtomicBool,
    pub selection_tooltip_visible: AtomicBool,
    pub bypass_until_next_click: AtomicBool,
    pub activating_until_ms: AtomicU64,
}

impl InputWatcherState {
    pub fn new(initial_enabled: bool, initial_selection_enabled: bool) -> Arc<Self> {
        Arc::new(Self {
            enabled: AtomicBool::new(initial_enabled),
            selection_enabled: AtomicBool::new(initial_selection_enabled),
            bar_visible: AtomicBool::new(false),
            selection_tooltip_visible: AtomicBool::new(false),
            bypass_until_next_click: AtomicBool::new(false),
            activating_until_ms: AtomicU64::new(0),
        })
    }

    pub fn set_enabled(&self, enabled: bool) {
        self.enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            self.activating_until_ms.store(0, Ordering::Relaxed);
            self.bypass_until_next_click.store(false, Ordering::Relaxed);
        }
    }

    pub fn set_selection_enabled(&self, enabled: bool) {
        self.selection_enabled.store(enabled, Ordering::Relaxed);
        if !enabled {
            self.selection_tooltip_visible.store(false, Ordering::Relaxed);
        }
    }

    pub fn set_bar_visible(&self, visible: bool) {
        self.bar_visible.store(visible, Ordering::Relaxed);
        if !visible {
            self.activating_until_ms.store(0, Ordering::Relaxed);
        }
    }

    pub fn set_selection_tooltip_visible(&self, visible: bool) {
        self.selection_tooltip_visible
            .store(visible, Ordering::Relaxed);
    }

    pub fn set_bypass_until_next_click(&self, bypass: bool) {
        self.bypass_until_next_click.store(bypass, Ordering::Relaxed);
    }

    pub fn clear_bypass(&self) {
        self.bypass_until_next_click.store(false, Ordering::Relaxed);
    }

    pub fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_millis() as u64)
            .unwrap_or(0)
    }
}

/// Pure predicate checking whether a macOS virtual keycode is a non-printable navigation,
/// editing, or function key that must always pass through untouched.
pub fn is_non_printable_macos_keycode(keycode: i64) -> bool {
    matches!(
        keycode,
        36 | 76 // Return, Keypad Enter
            | 48 // Tab
            | 53 // Escape
            | 51 | 117 // Backspace, Forward Delete
            | 123..=126 // Arrow keys
            | 115 | 119 | 116 | 121 // Home, End, PageUp, PageDown
            | 96..=111 | 118 | 120 | 122 // Function keys
    )
}

/// Returns `true` for a leading space or whitespace-only character so typing a space
/// between pasted sentences passes straight into the target textbox untouched.
pub fn should_ignore_leading_char(text: &str, macos_keycode: i64) -> bool {
    macos_keycode == 49 || text.chars().all(|c| c.is_whitespace())
}

/// Starts the platform background input-watcher if supported.
pub fn start(app: AppHandle, state: Arc<InputWatcherState>) {
    #[cfg(target_os = "macos")]
    {
        macos::start(app, state);
    }
    #[cfg(target_os = "windows")]
    {
        windows::start(app, state);
    }
    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    {
        let _ = (app, state);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn non_printable_keycode_table_covers_nav_and_control_keys() {
        assert!(is_non_printable_macos_keycode(36)); // Return
        assert!(is_non_printable_macos_keycode(53)); // Escape
        assert!(is_non_printable_macos_keycode(48)); // Tab
        assert!(is_non_printable_macos_keycode(123)); // Left arrow
        assert!(is_non_printable_macos_keycode(122)); // F1
        assert!(!is_non_printable_macos_keycode(0)); // 'a'
        assert!(!is_non_printable_macos_keycode(49)); // Space
    }

    #[test]
    fn state_transitions_clear_activation_and_bypass_flags() {
        let state = InputWatcherState::new(true, true);
        state.set_bypass_until_next_click(true);
        state.activating_until_ms.store(999_999, Ordering::Relaxed);
        state.set_selection_tooltip_visible(true);

        state.set_enabled(false);
        assert!(!state.enabled.load(Ordering::Relaxed));
        assert!(!state.bypass_until_next_click.load(Ordering::Relaxed));
        assert_eq!(state.activating_until_ms.load(Ordering::Relaxed), 0);
        // Selection tooltip flag remains independent of typing mode
        assert!(state.selection_enabled.load(Ordering::Relaxed));

        state.set_selection_enabled(false);
        assert!(!state.selection_enabled.load(Ordering::Relaxed));
        assert!(!state.selection_tooltip_visible.load(Ordering::Relaxed));
    }

    #[test]
    fn leading_space_and_whitespace_are_ignored_before_sentence_start() {
        assert!(should_ignore_leading_char(" ", 49));
        assert!(should_ignore_leading_char(" ", 0));
        assert!(should_ignore_leading_char("\t", 48));
        assert!(!should_ignore_leading_char("x", 7));
        assert!(!should_ignore_leading_char("đ", 2));
        assert!(!should_ignore_leading_char("1", 18));
    }
}
