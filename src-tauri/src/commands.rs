use tauri::{AppHandle, State};

use crate::config::{
    AppSettings, CommitOutcome, CommitRequest, HistoryItem, KeyStatus, OsPermissionStatus,
    ProviderKind, SelectionEventPayload, SelectionLookupRequest, SelectionLookupResult,
    TranslatePreviewRequest, TranslateResult, WindowPosition,
};
use crate::error::AppError;
use crate::offline::OfflinePackStatus;
use crate::orchestrator::{self, AppState};
use crate::os_focus;

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, AppError> {
    state.current_settings()
}

#[tauri::command]
pub fn save_settings(app: AppHandle, settings: AppSettings) -> Result<AppSettings, AppError> {
    orchestrator::save_settings(&app, settings)
}

#[tauri::command]
pub fn set_auto_intercept(app: AppHandle, enabled: bool) -> Result<AppSettings, AppError> {
    orchestrator::set_auto_intercept(&app, enabled)
}

#[tauri::command]
pub fn get_key_status(
    state: State<'_, AppState>,
    provider: ProviderKind,
) -> Result<KeyStatus, AppError> {
    orchestrator::get_key_status(&state, provider)
}

#[tauri::command]
pub fn set_api_key(
    state: State<'_, AppState>,
    provider: ProviderKind,
    api_key: String,
) -> Result<KeyStatus, AppError> {
    orchestrator::set_api_key(&state, provider, &api_key)
}

#[tauri::command]
pub fn delete_api_key(
    state: State<'_, AppState>,
    provider: ProviderKind,
) -> Result<KeyStatus, AppError> {
    orchestrator::delete_api_key(&state, provider)
}

#[tauri::command]
pub async fn test_provider_connection(
    state: State<'_, AppState>,
    provider: ProviderKind,
) -> Result<TranslateResult, AppError> {
    orchestrator::test_provider_connection(&state, provider).await
}

#[tauri::command]
pub async fn translate_preview(
    state: State<'_, AppState>,
    req: TranslatePreviewRequest,
) -> Result<TranslateResult, AppError> {
    orchestrator::translate_preview(&state, req).await
}

#[tauri::command]
pub async fn commit_translation(
    app: AppHandle,
    req: CommitRequest,
) -> Result<CommitOutcome, AppError> {
    orchestrator::commit_translation(&app, req).await
}

#[tauri::command]
pub fn cancel_session(app: AppHandle) {
    orchestrator::cancel_session(&app);
}

#[tauri::command]
pub fn save_bar_position(app: AppHandle, position: WindowPosition) -> Result<(), AppError> {
    orchestrator::save_bar_position(&app, position)
}

#[tauri::command]
pub fn get_history(state: State<'_, AppState>) -> Result<Vec<HistoryItem>, AppError> {
    state.history_store.load()
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> Result<(), AppError> {
    state.history_store.clear()
}

#[tauri::command]
pub fn check_os_permissions(app: AppHandle) -> OsPermissionStatus {
    os_focus::check_os_permissions_with_app(Some(&app))
}

#[tauri::command]
pub fn open_accessibility_settings() -> Result<(), AppError> {
    os_focus::open_accessibility_settings()
}

#[tauri::command]
pub fn open_settings_window(app: AppHandle, tab: Option<String>) -> Result<(), AppError> {
    orchestrator::open_settings_window(&app, tab)
}

#[tauri::command]
pub fn set_floating_bar_expanded(app: AppHandle, expanded: bool) -> Result<(), AppError> {
    orchestrator::set_floating_bar_expanded(&app, expanded)
}

#[tauri::command]
pub fn list_offline_packs(state: State<'_, AppState>) -> Vec<OfflinePackStatus> {
    orchestrator::list_offline_packs(&state)
}

#[tauri::command]
pub async fn download_offline_pack(
    app: AppHandle,
    pack_id: String,
) -> Result<OfflinePackStatus, AppError> {
    orchestrator::download_offline_pack(&app, &pack_id).await
}

#[tauri::command]
pub fn cancel_offline_download(state: State<'_, AppState>, pack_id: String) {
    orchestrator::cancel_offline_download(&state, &pack_id);
}

#[tauri::command]
pub fn delete_offline_pack(app: AppHandle, pack_id: String) -> Result<(), AppError> {
    orchestrator::delete_offline_pack(&app, &pack_id)
}

#[tauri::command]
pub async fn lookup_selection(
    app: AppHandle,
    req: SelectionLookupRequest,
) -> Result<SelectionLookupResult, AppError> {
    orchestrator::lookup_selection(&app, req).await
}

#[tauri::command]
pub fn get_last_selection_event(state: State<'_, AppState>) -> Option<SelectionEventPayload> {
    orchestrator::get_last_selection_event(&state)
}

#[tauri::command]
pub fn dismiss_selection_tooltip(app: AppHandle) {
    orchestrator::dismiss_selection_tooltip(&app);
}

#[tauri::command]
pub fn set_selection_translate(app: AppHandle, enabled: bool) -> Result<AppSettings, AppError> {
    orchestrator::set_selection_translate(&app, enabled)
}

#[tauri::command]
pub fn set_selection_tooltip_size(
    app: AppHandle,
    width: f64,
    height: f64,
) -> Result<(), AppError> {
    orchestrator::resize_selection_tooltip(&app, width, height)
}
