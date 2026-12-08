use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::AppError;
use crate::i18n::normalize_ui_language;
use crate::language_catalog::{
    default_recent_languages, normalize_recent_languages, normalize_source_lang,
    normalize_target_lang, AUTO_CODE,
};

pub const CURRENT_SCHEMA_VERSION: u32 = 6;
pub const MAX_HISTORY_ITEMS: usize = 20;
pub const DEFAULT_MAX_INPUT_CHARS: usize = 5000;

pub type SourceLanguage = String;
pub type TargetLanguage = String;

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
    Offline,
}

impl ProviderKind {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::GoogleFree => "Google Translate (Free)",
            Self::Gemini => "Gemini",
            Self::OpenAiCompat => "OpenAI-Compatible",
            Self::Offline => "Offline Neural Model (100% Local)",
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

fn default_toggle_selection_hotkey() -> String {
    "CommandOrControl+Shift+E".to_string()
}

fn default_selection_target_lang() -> String {
    "vi".to_string()
}

fn default_ui_language() -> String {
    "en".to_string()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AppSettings {
    pub schema_version: u32,
    #[serde(default = "default_ui_language")]
    pub ui_language: String,
    pub hotkey: String,
    #[serde(default = "default_toggle_mode_hotkey")]
    pub toggle_mode_hotkey: String,
    #[serde(default = "default_toggle_selection_hotkey")]
    pub toggle_selection_hotkey: String,
    #[serde(default = "default_true")]
    pub auto_intercept_enabled: bool,
    #[serde(default = "default_true")]
    pub selection_translate_enabled: bool,
    #[serde(default = "default_selection_target_lang")]
    pub selection_target_lang: String,
    #[serde(default = "default_true")]
    pub offline_fallback_enabled: bool,
    pub source_lang: SourceLanguage,
    pub target_lang: TargetLanguage,
    #[serde(default = "default_recent_languages")]
    pub recent_languages: Vec<String>,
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
            schema_version: CURRENT_SCHEMA_VERSION,
            ui_language: default_ui_language(),
            hotkey: "CommandOrControl+Alt+T".to_string(),
            toggle_mode_hotkey: default_toggle_mode_hotkey(),
            toggle_selection_hotkey: default_toggle_selection_hotkey(),
            auto_intercept_enabled: true,
            selection_translate_enabled: true,
            selection_target_lang: default_selection_target_lang(),
            offline_fallback_enabled: true,
            source_lang: "vi".to_string(),
            target_lang: "en".to_string(),
            recent_languages: default_recent_languages(),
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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryPosEntry {
    pub part_of_speech: String,
    pub meanings: Vec<String>,
    pub usage_note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DictionaryExample {
    pub source: String,
    pub translation: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionLookupRequest {
    pub text: String,
    pub target_lang: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionLookupResult {
    pub mode: String,
    pub source_text: String,
    pub detected_source_lang: String,
    pub target_lang: String,
    pub primary_translation: String,
    pub phonetic: Option<String>,
    pub audio_url: Option<String>,
    pub entries: Vec<DictionaryPosEntry>,
    pub examples: Vec<DictionaryExample>,
    pub provider: ProviderKind,
    pub latency_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SelectionEventPayload {
    pub text: String,
    pub target_lang: String,
    pub request_id: u64,
}

impl AppSettings {
    /// Alias for `normalized()` used by validation callers.
    pub fn validated(self) -> Self {
        self.normalized()
    }

    /// Normalizes numeric bounds and whitespace without altering user intent.
    pub fn normalized(mut self) -> Self {
        if self.schema_version < CURRENT_SCHEMA_VERSION {
            self.schema_version = CURRENT_SCHEMA_VERSION;
        }
        self.ui_language = normalize_ui_language(&self.ui_language);
        let trimmed_sel = self.selection_target_lang.trim();
        self.selection_target_lang =
            if trimmed_sel.is_empty() || trimmed_sel.eq_ignore_ascii_case("auto") {
                default_selection_target_lang()
            } else {
                let norm = normalize_target_lang(trimmed_sel);
                if norm == "en" && !trimmed_sel.eq_ignore_ascii_case("en") {
                    default_selection_target_lang()
                } else {
                    norm
                }
            };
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
        if self.toggle_selection_hotkey.trim().is_empty() {
            self.toggle_selection_hotkey = default_toggle_selection_hotkey();
        } else {
            self.toggle_selection_hotkey = self.toggle_selection_hotkey.trim().to_string();
        }
        self.source_lang = normalize_source_lang(&self.source_lang);
        self.target_lang = normalize_target_lang(&self.target_lang);
        if self.source_lang != AUTO_CODE && self.source_lang == self.target_lang {
            self.target_lang = if self.source_lang == "en" {
                "vi".to_string()
            } else {
                "en".to_string()
            };
        }
        self.recent_languages = normalize_recent_languages(
            &self.recent_languages,
            &self.source_lang,
            &self.target_lang,
        );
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
        for item in &mut items {
            item.source_lang = normalize_source_lang(&item.source_lang);
            item.target_lang = normalize_target_lang(&item.target_lang);
        }
        items.truncate(MAX_HISTORY_ITEMS);
        Ok(items)
    }

    /// Records a committed translation ONLY when `history_enabled` is `true`.
    ///
    /// Returns `Ok(false)` without touching disk when `history_enabled` is `false`.
    pub fn record_if_enabled(
        &self,
        history_enabled: bool,
        mut item: HistoryItem,
    ) -> Result<bool, AppError> {
        if !history_enabled {
            return Ok(false);
        }

        item.source_lang = normalize_source_lang(&item.source_lang);
        item.target_lang = normalize_target_lang(&item.target_lang);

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
        assert_eq!(loaded.schema_version, 6);
        assert_eq!(loaded.ui_language, "en");
        assert!(loaded.auto_intercept_enabled);
        assert!(loaded.selection_translate_enabled);
        assert_eq!(loaded.selection_target_lang, "vi");
        assert!(loaded.offline_fallback_enabled);
        assert_eq!(loaded.active_provider, ProviderKind::GoogleFree);
        assert!(!loaded.history_enabled);
        assert_eq!(loaded.source_lang, "vi");
        assert_eq!(loaded.target_lang, "en");
        assert_eq!(loaded.recent_languages, default_recent_languages());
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
            ui_language: "vi".to_string(),
            hotkey: "CommandOrControl+Shift+Space".to_string(),
            toggle_mode_hotkey: "CommandOrControl+'".to_string(),
            toggle_selection_hotkey: "CommandOrControl+Shift+E".to_string(),
            auto_intercept_enabled: false,
            selection_translate_enabled: false,
            selection_target_lang: "ja".to_string(),
            offline_fallback_enabled: false,
            source_lang: "auto".to_string(),
            target_lang: "tet".to_string(),
            recent_languages: vec![
                "tet".to_string(),
                "ja".to_string(),
                "vi".to_string(),
                "en".to_string(),
                "pt".to_string(),
                "zh-CN".to_string(),
            ],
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
            schema_version: 6,
        };

        let saved = repo.save(&updated).expect("save settings");
        assert_eq!(saved, updated);

        let raw = fs::read_to_string(&path).expect("read json");
        assert!(raw.contains("\"uiLanguage\""));
        assert!(raw.contains("\"toggleSelectionHotkey\""));
        assert!(raw.contains("\"autoInterceptEnabled\""));
        assert!(raw.contains("\"selectionTranslateEnabled\""));
        assert!(raw.contains("\"selectionTargetLang\""));
        assert!(raw.contains("\"offlineFallbackEnabled\""));
        assert!(raw.contains("\"sourceLang\""));
        assert!(raw.contains("\"targetLang\""));
        assert!(raw.contains("\"recentLanguages\""));
        assert!(raw.contains("\"openaiCompat\""));
        assert!(raw.contains("\"floatingBarPosition\""));
        assert!(raw.contains("\"historyEnabled\""));

        let reloaded = repo.load().expect("reload settings");
        assert_eq!(reloaded, updated);
    }

    #[test]
    fn legacy_settings_and_history_json_migrate_cleanly() {
        let dir = tempdir().expect("tempdir");
        let settings_path = dir.path().join("settings.json");
        let history_path = dir.path().join("history.json");

        fs::write(
            &settings_path,
            r#"{
              "schemaVersion": 1,
              "hotkey": "CommandOrControl+Alt+T",
              "sourceLang": "Vi",
              "targetLang": "Tet",
              "tone": "Neutral",
              "livePreviewEnabled": true,
              "livePreviewDebounceMs": 500,
              "maxInputChars": 5000,
              "activeProvider": "Gemini",
              "gemini": { "model": "gemini-2.5-flash" },
              "openaiCompat": { "baseUrl": "https://api.openai.com/v1", "model": "gpt-4o-mini" },
              "floatingBarPosition": null,
              "historyEnabled": false,
              "autoStartEnabled": false
            }"#,
        )
        .expect("write legacy settings");

        let repo = SettingsRepository::new(settings_path);
        let migrated = repo.load().expect("load legacy settings");
        assert_eq!(migrated.schema_version, 6);
        assert_eq!(migrated.ui_language, "en");
        assert_eq!(migrated.source_lang, "vi");
        assert_eq!(migrated.target_lang, "tet");
        assert!(migrated.auto_intercept_enabled);
        assert!(migrated.selection_translate_enabled);
        assert_eq!(migrated.selection_target_lang, "vi");
        assert!(migrated.offline_fallback_enabled);
        assert_eq!(migrated.recent_languages[0], "tet");
        assert!(migrated.recent_languages.contains(&"vi".to_string()));
        assert_eq!(migrated.recent_languages.len(), 10);

        fs::write(
            &history_path,
            r#"[
              {
                "id": "legacy-1",
                "timestampMs": 1700000000000,
                "sourceLang": "Auto",
                "targetLang": "Tet",
                "tone": "Formal",
                "sourceText": "Xin chào",
                "translatedText": "Bondia"
              }
            ]"#,
        )
        .expect("write legacy history");

        let store = HistoryStore::new(history_path);
        let items = store.load().expect("load legacy history");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].source_lang, "auto");
        assert_eq!(items[0].target_lang, "tet");
    }

    #[test]
    fn v4_settings_json_migrates_to_v5_and_normalizes_selection_target() {
        let dir = tempdir().expect("tempdir");
        let settings_path = dir.path().join("settings.json");

        fs::write(
            &settings_path,
            r#"{
              "schemaVersion": 4,
              "hotkey": "CommandOrControl+Alt+T",
              "toggleModeHotkey": "CommandOrControl+;",
              "autoInterceptEnabled": true,
              "offlineFallbackEnabled": true,
              "sourceLang": "vi",
              "targetLang": "en",
              "recentLanguages": ["vi", "en"],
              "tone": "Neutral",
              "livePreviewEnabled": true,
              "livePreviewDebounceMs": 350,
              "maxInputChars": 5000,
              "activeProvider": "GoogleFree",
              "gemini": { "model": "gemini-2.5-flash" },
              "openaiCompat": { "baseUrl": "https://api.openai.com/v1", "model": "gpt-4o-mini" },
              "floatingBarPosition": null,
              "historyEnabled": false,
              "autoStartEnabled": false
            }"#,
        )
        .expect("write v4 settings");

        let repo = SettingsRepository::new(settings_path);
        let migrated = repo.load().expect("load v4 settings");
        assert_eq!(migrated.schema_version, 6);
        assert_eq!(migrated.ui_language, "en");
        assert!(migrated.selection_translate_enabled);
        assert_eq!(migrated.selection_target_lang, "vi");

        // Auto / invalid selectionTargetLang falls back to "vi"
        let mut invalid = migrated.clone();
        invalid.selection_target_lang = "auto".to_string();
        assert_eq!(invalid.validated().selection_target_lang, "vi");

        let mut bad = migrated;
        bad.selection_target_lang = "xx-bad".to_string();
        assert_eq!(bad.validated().selection_target_lang, "vi");
    }

    #[test]
    fn v5_settings_json_migrates_to_v6_and_normalizes_ui_language() {
        let dir = tempdir().expect("tempdir");
        let settings_path = dir.path().join("settings.json");

        fs::write(
            &settings_path,
            r#"{
              "schemaVersion": 5,
              "hotkey": "CommandOrControl+Alt+T",
              "toggleModeHotkey": "CommandOrControl+;",
              "autoInterceptEnabled": true,
              "selectionTranslateEnabled": true,
              "selectionTargetLang": "vi",
              "offlineFallbackEnabled": true,
              "sourceLang": "vi",
              "targetLang": "en",
              "recentLanguages": ["vi", "en"],
              "tone": "Neutral",
              "livePreviewEnabled": true,
              "livePreviewDebounceMs": 350,
              "maxInputChars": 5000,
              "activeProvider": "GoogleFree",
              "gemini": { "model": "gemini-2.5-flash" },
              "openaiCompat": { "baseUrl": "https://api.openai.com/v1", "model": "gpt-4o-mini" },
              "floatingBarPosition": null,
              "historyEnabled": false,
              "autoStartEnabled": false
            }"#,
        )
        .expect("write v5 settings");

        let repo = SettingsRepository::new(settings_path);
        let migrated = repo.load().expect("load v5 settings");
        assert_eq!(migrated.schema_version, 6);
        assert_eq!(migrated.ui_language, "en");

        let mut upper = migrated.clone();
        upper.ui_language = "VI".to_string();
        assert_eq!(upper.validated().ui_language, "vi");

        let mut auto_pref = migrated.clone();
        auto_pref.ui_language = "AUTO".to_string();
        assert_eq!(auto_pref.validated().ui_language, "auto");

        let mut unknown = migrated;
        unknown.ui_language = "unknown".to_string();
        assert_eq!(unknown.validated().ui_language, "en");
    }

    fn make_history_item(idx: usize) -> HistoryItem {
        HistoryItem {
            id: format!("id-{idx}"),
            timestamp_ms: 1_700_000_000_000 + idx as u64,
            source_lang: "vi".to_string(),
            target_lang: "en".to_string(),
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
