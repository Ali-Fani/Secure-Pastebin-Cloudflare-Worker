pub mod backup;
pub mod bitwarden;
pub mod crypto;
pub mod models;
pub mod providers;
pub mod service;
pub mod store;

mod commands {
    use super::*;
    use models::{ConfigPatch, HistoryEntry, UiConfig};
    use store::AppStore;
    use tauri::State;

    #[tauri::command]
    pub fn load_config(state: State<'_, AppStore>) -> Result<UiConfig, String> {
        state.ui_config().map_err(|error| error.to_string())
    }

    #[tauri::command]
    pub fn save_config(state: State<'_, AppStore>, patch: ConfigPatch) -> Result<UiConfig, String> {
        state.save_patch(patch).map_err(|error| error.to_string())
    }

    #[tauri::command]
    pub fn get_status(state: State<'_, AppStore>) -> Result<models::AppStatus, String> {
        backup::status(&state).map_err(|error| error.to_string())
    }

    #[tauri::command]
    pub async fn run_backup(state: State<'_, AppStore>) -> Result<HistoryEntry, String> {
        backup::run_backup(&state)
            .await
            .map_err(|error| error.to_string())
    }

    #[tauri::command]
    pub fn health(state: State<'_, AppStore>) -> Result<serde_json::Value, String> {
        store::redacted_health(&state).map_err(|error| error.to_string())
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let store = store::AppStore::load().expect("VaultNest data directory must be available");
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(store)
        .invoke_handler(tauri::generate_handler![
            commands::load_config,
            commands::save_config,
            commands::get_status,
            commands::run_backup,
            commands::health
        ])
        .run(tauri::generate_context!())
        .expect("error while running VaultNest");
}
