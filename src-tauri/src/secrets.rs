use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use crate::config::{KeySource, KeyStatus, ProviderKind};
use crate::error::AppError;

pub const KEYRING_SERVICE: &str = "com.quicktranslate.desktop";
pub const ENV_GEMINI_API_KEY: &str = "QUICKTRANSLATE_GEMINI_API_KEY";
pub const ENV_OPENAI_API_KEY: &str = "QUICKTRANSLATE_OPENAI_API_KEY";

/// Abstraction over OS keychain storage so unit tests can run deterministically without
/// touching the host's Keychain / Credential Manager.
pub trait SecretStore: Send + Sync {
    fn get_secret(&self, key_name: &str) -> Result<Option<String>, AppError>;
    fn set_secret(&self, key_name: &str, value: &str) -> Result<(), AppError>;
    fn delete_secret(&self, key_name: &str) -> Result<(), AppError>;
}

/// Environment variable lookup abstraction for deterministic testing.
pub trait EnvLookup: Send + Sync {
    fn get_var(&self, name: &str) -> Option<String>;
}

#[derive(Debug, Default)]
pub struct SystemEnvLookup;

impl EnvLookup for SystemEnvLookup {
    fn get_var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok()
    }
}

#[derive(Debug, Default)]
pub struct InMemoryEnvLookup {
    vars: Mutex<HashMap<String, String>>,
}

impl InMemoryEnvLookup {
    pub fn with_vars(vars: HashMap<String, String>) -> Self {
        Self {
            vars: Mutex::new(vars),
        }
    }
}

impl EnvLookup for InMemoryEnvLookup {
    fn get_var(&self, name: &str) -> Option<String> {
        self.vars
            .lock()
            .ok()
            .and_then(|guard| guard.get(name).cloned())
    }
}

/// Production OS keychain store backed by `keyring`.
#[derive(Debug, Default)]
pub struct OsKeyringStore;

impl OsKeyringStore {
    fn entry(key_name: &str) -> Result<keyring::Entry, AppError> {
        keyring::Entry::new(KEYRING_SERVICE, key_name).map_err(|e| {
            AppError::SecretStoreError(format!("Failed to initialize OS keychain entry: {e}"))
        })
    }
}

impl SecretStore for OsKeyringStore {
    fn get_secret(&self, key_name: &str) -> Result<Option<String>, AppError> {
        let entry = Self::entry(key_name)?;
        match entry.get_password() {
            Ok(secret) => {
                let trimmed = secret.trim();
                if trimmed.is_empty() {
                    Ok(None)
                } else {
                    Ok(Some(trimmed.to_string()))
                }
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(AppError::SecretStoreError(format!(
                "Failed to read secret from OS keychain: {err}"
            ))),
        }
    }

    fn set_secret(&self, key_name: &str, value: &str) -> Result<(), AppError> {
        let entry = Self::entry(key_name)?;
        entry.set_password(value).map_err(|err| {
            AppError::SecretStoreError(format!("Failed to store secret in OS keychain: {err}"))
        })
    }

    fn delete_secret(&self, key_name: &str) -> Result<(), AppError> {
        let entry = Self::entry(key_name)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(AppError::SecretStoreError(format!(
                "Failed to remove secret from OS keychain: {err}"
            ))),
        }
    }
}

/// In-memory `SecretStore` implementation for unit tests.
#[derive(Debug, Default)]
pub struct InMemorySecretStore {
    entries: Mutex<HashMap<String, String>>,
}

impl SecretStore for InMemorySecretStore {
    fn get_secret(&self, key_name: &str) -> Result<Option<String>, AppError> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| AppError::SecretStoreError("Secret store lock poisoned".into()))?;
        Ok(guard
            .get(key_name)
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()))
    }

    fn set_secret(&self, key_name: &str, value: &str) -> Result<(), AppError> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| AppError::SecretStoreError("Secret store lock poisoned".into()))?;
        guard.insert(key_name.to_string(), value.to_string());
        Ok(())
    }

    fn delete_secret(&self, key_name: &str) -> Result<(), AppError> {
        let mut guard = self
            .entries
            .lock()
            .map_err(|_| AppError::SecretStoreError("Secret store lock poisoned".into()))?;
        guard.remove(key_name);
        Ok(())
    }
}

/// Manages provider API keys using OS keychain with environment-variable fallback.
#[derive(Clone)]
pub struct SecretManager {
    store: Arc<dyn SecretStore>,
    env: Arc<dyn EnvLookup>,
}

impl SecretManager {
    pub fn new(store: Arc<dyn SecretStore>, env: Arc<dyn EnvLookup>) -> Self {
        Self { store, env }
    }

    pub fn os_default() -> Self {
        Self::new(Arc::new(OsKeyringStore), Arc::new(SystemEnvLookup))
    }

    pub fn key_name(provider: ProviderKind) -> &'static str {
        match provider {
            ProviderKind::GoogleFree => "google_free_builtin",
            ProviderKind::Offline => "offline_builtin",
            ProviderKind::Gemini => "gemini_api_key",
            ProviderKind::OpenAiCompat => "openai_compat_api_key",
        }
    }

    pub fn env_var_name(provider: ProviderKind) -> &'static str {
        match provider {
            ProviderKind::GoogleFree | ProviderKind::Offline => "",
            ProviderKind::Gemini => ENV_GEMINI_API_KEY,
            ProviderKind::OpenAiCompat => ENV_OPENAI_API_KEY,
        }
    }

    /// Resolves the raw API key for internal Rust HTTP calls only.
    ///
    /// Keychain takes precedence over the environment variable fallback.
    /// Never expose this return value over IPC or in logs.
    pub fn resolve_key(&self, provider: ProviderKind) -> Result<Option<String>, AppError> {
        if matches!(provider, ProviderKind::GoogleFree | ProviderKind::Offline) {
            return Ok(None);
        }
        if let Some(keychain_val) = self.store.get_secret(Self::key_name(provider))? {
            if !keychain_val.trim().is_empty() {
                return Ok(Some(keychain_val));
            }
        }
        if let Some(env_val) = self.env.get_var(Self::env_var_name(provider)) {
            let trimmed = env_val.trim();
            if !trimmed.is_empty() {
                return Ok(Some(trimmed.to_string()));
            }
        }
        Ok(None)
    }

    /// Returns masked key availability metadata safe to return over IPC.
    pub fn get_key_status(&self, provider: ProviderKind) -> Result<KeyStatus, AppError> {
        if matches!(provider, ProviderKind::GoogleFree | ProviderKind::Offline) {
            return Ok(KeyStatus {
                provider,
                has_key: true,
                source: KeySource::Builtin,
            });
        }
        if self
            .store
            .get_secret(Self::key_name(provider))?
            .is_some_and(|v| !v.trim().is_empty())
        {
            return Ok(KeyStatus {
                provider,
                has_key: true,
                source: KeySource::Keychain,
            });
        }

        if self
            .env
            .get_var(Self::env_var_name(provider))
            .is_some_and(|v| !v.trim().is_empty())
        {
            return Ok(KeyStatus {
                provider,
                has_key: true,
                source: KeySource::Env,
            });
        }

        Ok(KeyStatus {
            provider,
            has_key: false,
            source: KeySource::None,
        })
    }

    /// Writes (or clears if empty) an API key in the OS keychain and returns masked status.
    pub fn set_key(&self, provider: ProviderKind, api_key: &str) -> Result<KeyStatus, AppError> {
        if matches!(provider, ProviderKind::GoogleFree | ProviderKind::Offline) {
            return self.get_key_status(provider);
        }
        let trimmed = api_key.trim();
        if trimmed.is_empty() {
            self.store.delete_secret(Self::key_name(provider))?;
        } else {
            self.store.set_secret(Self::key_name(provider), trimmed)?;
        }
        self.get_key_status(provider)
    }

    /// Deletes an API key from the OS keychain and returns updated masked status.
    pub fn delete_key(&self, provider: ProviderKind) -> Result<KeyStatus, AppError> {
        if matches!(provider, ProviderKind::GoogleFree | ProviderKind::Offline) {
            return self.get_key_status(provider);
        }
        self.store.delete_secret(Self::key_name(provider))?;
        self.get_key_status(provider)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keychain_takes_precedence_over_env_var_and_falls_back_on_delete() {
        let store = Arc::new(InMemorySecretStore::default());
        let env = Arc::new(InMemoryEnvLookup::with_vars(HashMap::from([(
            ENV_GEMINI_API_KEY.to_string(),
            "env-gemini-secret".to_string(),
        )])));
        let mgr = SecretManager::new(store, env);

        // Initially falls back to env var
        let status = mgr.get_key_status(ProviderKind::Gemini).expect("status");
        assert_eq!(
            status,
            KeyStatus {
                provider: ProviderKind::Gemini,
                has_key: true,
                source: KeySource::Env,
            }
        );
        assert_eq!(
            mgr.resolve_key(ProviderKind::Gemini).expect("resolve"),
            Some("env-gemini-secret".to_string())
        );

        // Saving keychain key overrides env var
        let status_after_set = mgr
            .set_key(ProviderKind::Gemini, "  keychain-gemini-secret  ")
            .expect("set key");
        assert_eq!(
            status_after_set,
            KeyStatus {
                provider: ProviderKind::Gemini,
                has_key: true,
                source: KeySource::Keychain,
            }
        );
        assert_eq!(
            mgr.resolve_key(ProviderKind::Gemini).expect("resolve"),
            Some("keychain-gemini-secret".to_string())
        );

        // Deleting keychain key falls back to env var again
        let status_after_del = mgr.delete_key(ProviderKind::Gemini).expect("delete key");
        assert_eq!(
            status_after_del,
            KeyStatus {
                provider: ProviderKind::Gemini,
                has_key: true,
                source: KeySource::Env,
            }
        );
    }

    #[test]
    fn returns_none_status_when_neither_keychain_nor_env_has_key() {
        let store = Arc::new(InMemorySecretStore::default());
        let env = Arc::new(InMemoryEnvLookup::default());
        let mgr = SecretManager::new(store, env);

        let status = mgr
            .get_key_status(ProviderKind::OpenAiCompat)
            .expect("status");
        assert_eq!(
            status,
            KeyStatus {
                provider: ProviderKind::OpenAiCompat,
                has_key: false,
                source: KeySource::None,
            }
        );
        assert_eq!(
            mgr.resolve_key(ProviderKind::OpenAiCompat)
                .expect("resolve"),
            None
        );

        // Masked JSON contains no raw key string
        let serialized = serde_json::to_string(&status).expect("serialize status");
        assert!(serialized.contains("\"hasKey\":false"));
        assert!(serialized.contains("\"source\":\"none\""));
    }

    #[test]
    fn set_and_delete_without_env_transitions_cleanly() {
        let store = Arc::new(InMemorySecretStore::default());
        let env = Arc::new(InMemoryEnvLookup::default());
        let mgr = SecretManager::new(store, env);

        let set_status = mgr
            .set_key(ProviderKind::OpenAiCompat, "sk-test-123")
            .expect("set");
        assert!(set_status.has_key);
        assert_eq!(set_status.source, KeySource::Keychain);

        let del_status = mgr.delete_key(ProviderKind::OpenAiCompat).expect("del");
        assert!(!del_status.has_key);
        assert_eq!(del_status.source, KeySource::None);
        assert_eq!(
            mgr.resolve_key(ProviderKind::OpenAiCompat)
                .expect("resolve"),
            None
        );
    }

    #[test]
    fn google_free_always_reports_builtin_status() {
        let store = Arc::new(InMemorySecretStore::default());
        let env = Arc::new(InMemoryEnvLookup::default());
        let mgr = SecretManager::new(store, env);

        let status = mgr.get_key_status(ProviderKind::GoogleFree).expect("status");
        assert_eq!(
            status,
            KeyStatus {
                provider: ProviderKind::GoogleFree,
                has_key: true,
                source: KeySource::Builtin,
            }
        );
        assert_eq!(
            mgr.set_key(ProviderKind::GoogleFree, "ignored").expect("set"),
            status
        );
        assert_eq!(
            mgr.delete_key(ProviderKind::GoogleFree).expect("del"),
            status
        );
        assert_eq!(
            mgr.resolve_key(ProviderKind::GoogleFree).expect("resolve"),
            None
        );

        let offline_status = mgr.get_key_status(ProviderKind::Offline).expect("offline status");
        assert_eq!(
            offline_status,
            KeyStatus {
                provider: ProviderKind::Offline,
                has_key: true,
                source: KeySource::Builtin,
            }
        );
        assert_eq!(
            mgr.resolve_key(ProviderKind::Offline).expect("resolve offline"),
            None
        );
    }
}
