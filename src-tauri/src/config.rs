use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::AppError;

pub const MAX_HISTORY_ITEMS: usize = 20;
pub const DEFAULT_MAX_INPUT_CHARS: usize = 5000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SourceLanguage {
    Auto,
    Vi,
    En,
    Pt,
    Tet,
}

impl SourceLanguage {
    pub fn as_target(self) -> Option<TargetLanguage> {
        match self {
            Self::Auto => None,
            Self::Vi => Some(TargetLanguage::Vi),
            Self::En => Some(TargetLanguage::En),
            Self::Pt => Some(TargetLanguage::Pt),
            Self::Tet => Some(TargetLanguage::Tet),
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::Auto => "Auto Detect",
            Self::Vi => "Tiếng Việt (VI)",
            Self::En => "English (EN)",
            Self::Pt => "Português (PT)",
            Self::Tet => "Tetun (TET)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TargetLanguage {
    En,
    Vi,
    Pt,
    Tet,
}

impl TargetLanguage {
    pub fn as_source(self) -> SourceLanguage {
        match self {
            Self::En => SourceLanguage::En,
            Self::Vi => SourceLanguage::Vi,
            Self::Pt => SourceLanguage::Pt,
            Self::Tet => SourceLanguage::Tet,
        }
    }

    pub fn display_label(self) -> &'static str {
        match self {
            Self::En => "English (EN)",
            Self::Vi => "Tiếng Việt (VI)",
            Self::Pt => "Português (PT)",
            Self::Tet => "Tetun (TET)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Tone {
    Neutral,
    Formal,
    Casual,
}

impl Tone {
    pub fn display_label(self) -> &'static str {
        match self {
            Self::Neutral => "Neutral",
            Self::Formal => "Formal",
            Self::Casual => "Casual",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ProviderKind {
    GoogleFree,
    Gemini,
    OpenAiCompat,
}

impl ProviderKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::GoogleFree => "Google Translate (Free)",
            Self::Gemini => "Gemini",
            Self::OpenAiCompat => "OpenAI-Compatible",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GeminiConfig {
    pub model: String,
}

impl Default for GeminiConfig {
    fn default() -> Self {
        Self {
            model: "gemini-2.5-flash".to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OpenAiCompatConfig {
    pub base_url: String,
    pub model: String,
}

impl Default for OpenAiCompatConfig {
    fn default() -> Self {
        Self {
            base_url: "https://api.openai.com/v1".to_string(),
            model: "gpt-4o-mini".to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WindowPosition {
    pub x: i32,
    pub y: i32,
}

fn default_true() -> bool {
    true
}

fn default_toggle_mode_hotkey() -> String {
    "CommandOrControl+;".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub schema_version: u32,
    pub hotkey: String,
    #[serde(default = "default_toggle_mode_hotkey")]
    pub toggle_mode_hotkey: String,
    #[serde(default = "default_true")]
    pub auto_intercept_enabled: bool,
    pub source_lang: SourceLanguage,
    pub target_lang: TargetLanguage,
    pub tone: Tone,
    pub live_preview_enabled: bool,
    pub live_preview_debounce_ms: u64,
    pub max_input_chars: usize,
    pub active_provider: ProviderKind,
    pub gemini: GeminiConfig,
    pub openai_compat: OpenAiCompatConfig,
    pub floating_bar_position: Option<WindowPosition>,
    pub history_enabled: bool,
    pub auto_start_enabled: bool,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            schema_version: 2,
            hotkey: "CommandOrControl+Alt+T".to_string(),
            toggle_mode_hotkey: default_toggle_mode_hotkey(),
            auto_intercept_enabled: true,
            source_lang: SourceLanguage::Vi,
            target_lang: TargetLanguage::En,
            tone: Tone::Neutral,
            live_preview_enabled: true,
            live_preview_debounce_ms: 350,
            max_input_chars: DEFAULT_MAX_INPUT_CHARS,
            active_provider: ProviderKind::GoogleFree,
            gemini: GeminiConfig::default(),
            openai_compat: OpenAiCompatConfig::default(),
            floating_bar_position: None,
            history_enabled: false,
            auto_start_enabled: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionOpenedPayload {
    pub settings: AppSettings,
    pub initial_text: String,
}

impl AppSettings {
    /// Normalizes numeric bounds and whitespace without altering user intent.
    pub fn normalized(mut self) -> Self {
        if self.schema_version < 2 {
            self.schema_version = 2;
        }
        if self.hotkey.trim().is_empty() {
            self.hotkey = AppSettings::default().hotkey;
        } else {
            self.hotkey = self.hotkey.trim().to_string();
        }
        if self.toggle_mode_hotkey.trim().is_empty() {
            self.toggle_mode_hotkey = default_toggle_mode_hotkey();
        } else {
            self.toggle_mode_hotkey = self.toggle_mode_hotkey.trim().to_string();
        }
        if self.live_preview_debounce_ms < 100 {
            self.live_preview_debounce_ms = 100;
        }
        if self.max_input_chars == 0 {
            self.max_input_chars = DEFAULT_MAX_INPUT_CHARS;
        }
        if self.gemini.model.trim().is_empty() {
            self.gemini.model = GeminiConfig::default().model;
        } else {
            self.gemini.model = self.gemini.model.trim().to_string();
        }
        if self.openai_compat.base_url.trim().is_empty() {
            self.openai_compat.base_url = OpenAiCompatConfig::default().base_url;
        } else {
            self.openai_compat.base_url = self.openai_compat.base_url.trim().to_string();
        }
        if self.openai_compat.model.trim().is_empty() {
            self.openai_compat.model = OpenAiCompatConfig::default().model;
        } else {
            self.openai_compat.model = self.openai_compat.model.trim().to_string();
        }
        self
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum KeySource {
    Keychain,
    Env,
    Builtin,
    None,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyStatus {
    pub provider: ProviderKind,
    pub has_key: bool,
    pub source: KeySource,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslatePreviewRequest {
    pub text: String,
    pub source_lang: SourceLanguage,
    pub target_lang: TargetLanguage,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TranslateResult {
    pub translated_text: String,
    pub provider: ProviderKind,
    pub model: String,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitRequest {
    pub source_text: String,
    pub translated_text: String,
    pub source_lang: SourceLanguage,
    pub target_lang: TargetLanguage,
    pub tone: Tone,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommitOutcome {
    pub pasted: bool,
    pub copied_fallback: bool,
    pub warning_message: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: String,
    pub timestamp_ms: u64,
    pub source_lang: SourceLanguage,
    pub target_lang: TargetLanguage,
    pub tone: Tone,
    pub source_text: String,
    pub translated_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OsPermissionStatus {
    pub platform: String,
    pub accessibility_granted: bool,
    pub can_open_accessibility_settings: bool,
}

/// JSON-backed repository for non-sensitive `AppSettings`.
#[derive(Debug, Clone)]
pub struct SettingsRepository {
    path: PathBuf,
}

impl SettingsRepository {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads settings from disk, returning defaults if the file does not exist yet.
    pub fn load(&self) -> Result<AppSettings, AppError> {
        if !self.path.exists() {
            return Ok(AppSettings::default());
        }
        let raw = fs::read_to_string(&self.path)
            .map_err(|e| AppError::ConfigError(format!("Failed to read settings file: {e}")))?;
        if raw.trim().is_empty() {
            return Ok(AppSettings::default());
        }
        let parsed: AppSettings = serde_json::from_str(&raw)
            .map_err(|e| AppError::ConfigError(format!("Settings file is malformed JSON: {e}")))?;
        Ok(parsed.normalized())
    }

    /// Atomically persists settings to disk.
    pub fn save(&self, settings: &AppSettings) -> Result<AppSettings, AppError> {
        let normalized = settings.clone().normalized();
        let json = serde_json::to_string_pretty(&normalized)
            .map_err(|e| AppError::ConfigError(format!("Failed to serialize settings: {e}")))?;
        atomic_write_file(&self.path, json.as_bytes())
            .map_err(|e| AppError::ConfigError(format!("Failed to write settings file: {e}")))?;
        Ok(normalized)
    }
}

/// Opt-in local translation history store capped at `MAX_HISTORY_ITEMS` (20) FIFO entries.
#[derive(Debug, Clone)]
pub struct HistoryStore {
    path: PathBuf,
}

impl HistoryStore {
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Loads persisted history items (newest first). Returns empty if no history file exists.
    pub fn load(&self) -> Result<Vec<HistoryItem>, AppError> {
        if !self.path.exists() {
            return Ok(Vec::new());
        }
        let raw = fs::read_to_string(&self.path)
            .map_err(|e| AppError::ConfigError(format!("Failed to read history file: {e}")))?;
        if raw.trim().is_empty() {
            return Ok(Vec::new());
        }
        let mut items: Vec<HistoryItem> = serde_json::from_str(&raw)
            .map_err(|e| AppError::ConfigError(format!("History file is malformed JSON: {e}")))?;
        items.truncate(MAX_HISTORY_ITEMS);
        Ok(items)
    }

    /// Records a committed translation ONLY when `history_enabled` is `true`.
    ///
    /// Returns `Ok(false)` without touching disk when `history_enabled` is `false`.
    pub fn record_if_enabled(
        &self,
        history_enabled: bool,
        item: HistoryItem,
    ) -> Result<bool, AppError> {
        if !history_enabled {
            return Ok(false);
        }

        let mut items = self.load()?;
        items.insert(0, item);
        items.truncate(MAX_HISTORY_ITEMS);

        let json = serde_json::to_string_pretty(&items)
            .map_err(|e| AppError::ConfigError(format!("Failed to serialize history: {e}")))?;
        atomic_write_file(&self.path, json.as_bytes())
            .map_err(|e| AppError::ConfigError(format!("Failed to write history file: {e}")))?;
        Ok(true)
    }

    /// Deletes all persisted history entries on disk.
    pub fn clear(&self) -> Result<(), AppError> {
        if self.path.exists() {
            fs::remove_file(&self.path).map_err(|e| {
                AppError::ConfigError(format!("Failed to remove history file: {e}"))
            })?;
        }
        Ok(())
    }
}

fn atomic_write_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let tmp_name = format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("store"),
        Uuid::new_v4()
    );
    let tmp_path = path.with_file_name(tmp_name);

    #[cfg(unix)]
    {
        use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .mode(0o600)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
        fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o600))?;
    }

    #[cfg(not(unix))]
    {
        let mut file = OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&tmp_path)?;
        file.write_all(bytes)?;
        file.sync_all()?;
    }

    #[cfg(target_os = "windows")]
    if path.exists() {
        let _ = fs::remove_file(path);
    }

    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(err);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn settings_load_returns_defaults_when_missing() {
        let dir = tempdir().expect("tempdir");
        let repo = SettingsRepository::new(dir.path().join("settings.json"));
        let loaded = repo.load().expect("load default settings");

        assert_eq!(loaded, AppSettings::default());
        assert_eq!(loaded.schema_version, 2);
        assert!(loaded.auto_intercept_enabled);
        assert_eq!(loaded.active_provider, ProviderKind::GoogleFree);
        assert!(!loaded.history_enabled);
        assert_eq!(loaded.source_lang, SourceLanguage::Vi);
        assert_eq!(loaded.target_lang, TargetLanguage::En);
        assert_eq!(loaded.tone, Tone::Neutral);
        assert!(loaded.live_preview_enabled);
        assert_eq!(loaded.live_preview_debounce_ms, 350);
        assert_eq!(loaded.max_input_chars, 5000);
        assert_eq!(loaded.hotkey, "CommandOrControl+Alt+T");
        assert_eq!(loaded.toggle_mode_hotkey, "CommandOrControl+;");
        assert_eq!(loaded.gemini.model, "gemini-2.5-flash");
    }

    #[test]
    fn settings_roundtrip_persists_with_camel_case_json() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("settings.json");
        let repo = SettingsRepository::new(path.clone());

        let updated = AppSettings {
            hotkey: "CommandOrControl+Shift+Space".to_string(),
            toggle_mode_hotkey: "CommandOrControl+'".to_string(),
            auto_intercept_enabled: false,
            source_lang: SourceLanguage::Auto,
            target_lang: TargetLanguage::Tet,
            tone: Tone::Formal,
            live_preview_enabled: false,
            live_preview_debounce_ms: 750,
            max_input_chars: 4000,
            active_provider: ProviderKind::OpenAiCompat,
            gemini: GeminiConfig {
                model: "gemini-2.5-flash".to_string(),
            },
            openai_compat: OpenAiCompatConfig {
                base_url: "http://127.0.0.1:11434/v1".to_string(),
                model: "llama3.2".to_string(),
            },
            floating_bar_position: Some(WindowPosition { x: 120, y: 420 }),
            history_enabled: true,
            auto_start_enabled: true,
            schema_version: 2,
        };

        let saved = repo.save(&updated).expect("save settings");
        assert_eq!(saved, updated);

        let raw = fs::read_to_string(&path).expect("read json");
        assert!(raw.contains("\"autoInterceptEnabled\""));
        assert!(raw.contains("\"sourceLang\""));
        assert!(raw.contains("\"targetLang\""));
        assert!(raw.contains("\"openaiCompat\""));
        assert!(raw.contains("\"floatingBarPosition\""));
        assert!(raw.contains("\"historyEnabled\""));

        let reloaded = repo.load().expect("reload settings");
        assert_eq!(reloaded, updated);
    }

    fn make_history_item(idx: usize) -> HistoryItem {
        HistoryItem {
            id: format!("id-{idx}"),
            timestamp_ms: 1_700_000_000_000 + idx as u64,
            source_lang: SourceLanguage::Vi,
            target_lang: TargetLanguage::En,
            tone: Tone::Neutral,
            source_text: format!("source-{idx}"),
            translated_text: format!("translated-{idx}"),
        }
    }

    #[test]
    fn history_refuses_to_write_when_disabled() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("history.json");
        let store = HistoryStore::new(path.clone());

        let wrote = store
            .record_if_enabled(false, make_history_item(1))
            .expect("record disabled");
        assert!(!wrote);
        assert!(!path.exists());
        assert!(store.load().expect("load").is_empty());
    }

    #[test]
    fn history_enforces_20_item_fifo_ring_buffer_newest_first_and_clears() {
        let dir = tempdir().expect("tempdir");
        let path = dir.path().join("history.json");
        let store = HistoryStore::new(path.clone());

        for idx in 1..=25 {
            let wrote = store
                .record_if_enabled(true, make_history_item(idx))
                .expect("record enabled");
            assert!(wrote);
        }

        let items = store.load().expect("load history");
        assert_eq!(items.len(), 20);
        assert_eq!(items[0].id, "id-25");
        assert_eq!(items[19].id, "id-6");

        // Toggling history OFF stops writing immediately while preserving existing until cleared
        let wrote_after_off = store
            .record_if_enabled(false, make_history_item(26))
            .expect("disabled write");
        assert!(!wrote_after_off);
        assert_eq!(store.load().expect("still 20").len(), 20);

        store.clear().expect("clear history");
        assert!(!path.exists());
        assert!(store.load().expect("empty after clear").is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn settings_and_history_files_use_0600_permissions_on_unix() {
        use std::os::unix::fs::PermissionsExt;

        let dir = tempdir().expect("tempdir");
        let settings_path = dir.path().join("settings.json");
        let history_path = dir.path().join("history.json");

        let repo = SettingsRepository::new(settings_path.clone());
        repo.save(&AppSettings::default()).expect("save settings");
        let settings_mode = fs::metadata(&settings_path)
            .expect("settings metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(settings_mode, 0o600);

        let store = HistoryStore::new(history_path.clone());
        store
            .record_if_enabled(true, make_history_item(1))
            .expect("save history");
        let history_mode = fs::metadata(&history_path)
            .expect("history metadata")
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(history_mode, 0o600);
    }
}
