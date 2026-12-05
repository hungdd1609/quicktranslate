use std::fmt;

use tracing_subscriber::EnvFilter;

/// Redacted wrapper for user-entered or translated text.
///
/// `Debug` and `Display` intentionally omit raw text to guarantee user content
/// can never appear in logs or panic/error traces.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct SecretText(String);

impl SecretText {
    /// Creates a new `SecretText` wrapper around sensitive user content.
    pub fn new(text: impl Into<String>) -> Self {
        Self(text.into())
    }

    /// Exposes the underlying string strictly for intentional internal processing
    /// (such as building an LLM prompt or writing to the clipboard).
    pub fn expose_secret(&self) -> &str {
        &self.0
    }

    /// Consumes the wrapper and returns the inner `String`.
    pub fn into_inner(self) -> String {
        self.0
    }

    /// Returns the Unicode scalar character count.
    pub fn char_len(&self) -> usize {
        self.0.chars().count()
    }

    /// Returns `true` if the underlying text is empty.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl From<String> for SecretText {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for SecretText {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl fmt::Debug for SecretText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[REDACTED len={} chars]", self.char_len())
    }
}

impl fmt::Display for SecretText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[REDACTED len={} chars]", self.char_len())
    }
}

/// Initializes the global `tracing` subscriber idempotently.
///
/// Safe to call multiple times (including in parallel unit tests).
pub fn init_telemetry() {
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("quicktranslate=info,quicktranslate_lib=info,warn"));

    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(true)
        .try_init();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn secret_text_debug_and_display_redact_content_and_report_char_count() {
        let secret = SecretText::new("xin chào bí mật");
        let debug_str = format!("{secret:?}");
        let display_str = format!("{secret}");

        assert!(!debug_str.contains("xin chào"));
        assert!(!debug_str.contains("bí mật"));
        assert!(!display_str.contains("xin chào"));
        assert!(!display_str.contains("bí mật"));
        assert_eq!(debug_str, "[REDACTED len=15 chars]");
        assert_eq!(display_str, "[REDACTED len=15 chars]");
        assert_eq!(secret.expose_secret(), "xin chào bí mật");
    }

    #[test]
    fn secret_text_handles_empty_and_emoji() {
        let empty = SecretText::new("");
        assert_eq!(format!("{empty:?}"), "[REDACTED len=0 chars]");
        assert!(empty.is_empty());

        let emoji = SecretText::new("Hi 👋🇻🇳");
        // 'H', 'i', ' ', '👋', '🇻', '🇳' -> 6 Unicode scalar chars
        assert_eq!(emoji.char_len(), 6);
        let formatted = format!("{emoji}");
        assert!(!formatted.contains("Hi"));
        assert_eq!(formatted, "[REDACTED len=6 chars]");
    }

    #[test]
    fn init_telemetry_is_idempotent() {
        init_telemetry();
        init_telemetry();
    }
}
