use serde::ser::SerializeStruct;
use serde::Serialize;
use thiserror::Error;

/// Unified application error mapped cleanly across Tauri IPC.
///
/// Serializes to `{ "code": "...", "message": "..." }` matching `IpcErrorPayload`
/// in `src/lib/types.ts` without ever leaking secrets or user text.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("Please enter some text to translate.")]
    InputEmpty,

    #[error("Input is too long ({len} / {max} characters). Please shorten your text.")]
    InputTooLong { len: usize, max: usize },

    #[error("No API key configured for {provider}. Open Settings to add your key.")]
    MissingApiKey { provider: String },

    #[error("{0}")]
    AuthFailed(String),

    #[error("Provider rate limit reached. Wait a moment and press Enter.")]
    RateLimited,

    #[error("Translation timed out (8s). Press Enter to retry.")]
    Timeout,

    #[error("Translation cancelled.")]
    Cancelled,

    #[error("{0}")]
    InvalidEndpoint(String),

    #[error("{0}")]
    NetworkUnavailable(String),

    #[error("{0}")]
    ProviderError(String),

    #[error("{0}")]
    ShortcutConflict(String),

    #[error("{0}")]
    ConfigError(String),

    #[error("{0}")]
    SecretStoreError(String),

    #[error("{0}")]
    FocusOrPasteError(String),

    #[error("Offline neural translation runs in the frontend runtime.")]
    OfflineFrontendRequired,
}

impl AppError {
    /// Returns a stable machine-readable error code for the frontend.
    pub fn code(&self) -> &'static str {
        match self {
            Self::InputEmpty => "INPUT_EMPTY",
            Self::InputTooLong { .. } => "INPUT_TOO_LONG",
            Self::MissingApiKey { .. } => "MISSING_API_KEY",
            Self::AuthFailed(_) => "AUTH_FAILED",
            Self::RateLimited => "RATE_LIMITED",
            Self::Timeout => "TIMEOUT",
            Self::Cancelled => "CANCELLED",
            Self::InvalidEndpoint(_) => "INVALID_ENDPOINT",
            Self::NetworkUnavailable(_) => "NETWORK_UNAVAILABLE",
            Self::ProviderError(_) => "PROVIDER_ERROR",
            Self::ShortcutConflict(_) => "SHORTCUT_CONFLICT",
            Self::ConfigError(_) => "CONFIG_ERROR",
            Self::SecretStoreError(_) => "SECRET_STORE_ERROR",
            Self::FocusOrPasteError(_) => "FOCUS_OR_PASTE_ERROR",
            Self::OfflineFrontendRequired => "OFFLINE_FRONTEND_REQUIRED",
        }
    }

    /// Returns a plain-language user-safe message.
    pub fn user_message(&self) -> String {
        self.to_string()
    }
}

impl Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        let mut state = serializer.serialize_struct("IpcErrorPayload", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.user_message())?;
        state.end()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn app_error_serializes_to_code_and_message_payload() {
        let err = AppError::InputTooLong {
            len: 5120,
            max: 5000,
        };
        let json = serde_json::to_value(&err).expect("serialize AppError");
        assert_eq!(json["code"], "INPUT_TOO_LONG");
        assert!(json["message"]
            .as_str()
            .expect("message string")
            .contains("5120 / 5000"));
    }

    #[test]
    fn all_error_variants_have_expected_codes() {
        let cases = [
            (AppError::InputEmpty, "INPUT_EMPTY"),
            (
                AppError::MissingApiKey {
                    provider: "Gemini".into(),
                },
                "MISSING_API_KEY",
            ),
            (AppError::AuthFailed("Invalid key".into()), "AUTH_FAILED"),
            (AppError::RateLimited, "RATE_LIMITED"),
            (AppError::Timeout, "TIMEOUT"),
            (AppError::Cancelled, "CANCELLED"),
            (
                AppError::InvalidEndpoint("HTTPS required".into()),
                "INVALID_ENDPOINT",
            ),
            (
                AppError::NetworkUnavailable("Offline".into()),
                "NETWORK_UNAVAILABLE",
            ),
            (AppError::ProviderError("Bad response".into()), "PROVIDER_ERROR"),
            (
                AppError::ShortcutConflict("Taken".into()),
                "SHORTCUT_CONFLICT",
            ),
            (AppError::ConfigError("Invalid JSON".into()), "CONFIG_ERROR"),
            (
                AppError::SecretStoreError("Keychain locked".into()),
                "SECRET_STORE_ERROR",
            ),
            (
                AppError::FocusOrPasteError("Focus lost".into()),
                "FOCUS_OR_PASTE_ERROR",
            ),
            (
                AppError::OfflineFrontendRequired,
                "OFFLINE_FRONTEND_REQUIRED",
            ),
        ];

        for (err, expected_code) in cases {
            let value = serde_json::to_value(&err).expect("serialize");
            assert_eq!(value["code"], expected_code);
            assert!(!value["message"].as_str().unwrap_or_default().is_empty());
        }
    }
}
