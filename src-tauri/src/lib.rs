mod config;
mod device_manager;
mod protocol;

use config::*;
use device_manager::{DeviceManager, DeviceStatus};
use protocol::*;
use std::sync::{Arc, Mutex};
use tauri::{Emitter, State};

pub struct AppState {
    pub manager: Arc<Mutex<DeviceManager>>,
}

#[tauri::command]
fn get_device_status(state: State<AppState>) -> DeviceStatus {
    let mut mgr = state.manager.lock().unwrap();
    mgr.refresh_status()
}

#[tauri::command]
fn get_current_profile(state: State<AppState>) -> MouseProfile {
    let mgr = state.manager.lock().unwrap();
    mgr.get_profile()
}

#[tauri::command]
fn apply_profile(profile: MouseProfile, state: State<AppState>) -> Result<String, String> {
    let mut mgr = state.manager.lock().unwrap();
    mgr.apply_profile(profile)
}

#[tauri::command]
fn factory_reset(state: State<AppState>) -> Result<String, String> {
    let mut mgr = state.manager.lock().unwrap();
    mgr.factory_reset()
}

#[tauri::command]
fn get_macros(state: State<AppState>) -> Vec<MacroDefinition> {
    let mgr = state.manager.lock().unwrap();
    mgr.get_macros()
}

#[tauri::command]
fn save_macro(macro_def: MacroDefinition, state: State<AppState>) -> Result<String, String> {
    let mgr = state.manager.lock().unwrap();
    mgr.save_macro(macro_def);
    Ok("Macro salva com sucesso".to_string())
}

#[tauri::command]
fn delete_macro(id: String, state: State<AppState>) -> Result<String, String> {
    let mgr = state.manager.lock().unwrap();
    mgr.delete_macro(&id);
    Ok("Macro removida".to_string())
}

#[tauri::command]
fn export_profile_xml(profile: MouseProfile) -> Result<String, String> {
    export_profile_to_xml(&profile)
}

#[tauri::command]
fn import_profile_xml(xml: String) -> Result<MouseProfile, String> {
    import_profile_from_xml(&xml)
}

#[tauri::command]
fn export_profile_json(profile: MouseProfile) -> Result<String, String> {
    serde_json::to_string_pretty(&profile).map_err(|e| e.to_string())
}

#[tauri::command]
fn import_profile_json(json: String) -> Result<MouseProfile, String> {
    serde_json::from_str(&json).map_err(|e| e.to_string())
}

#[tauri::command]
fn export_macro_xml(macro_def: MacroDefinition) -> Result<String, String> {
    export_macro_to_xml(&macro_def)
}

#[tauri::command]
fn import_macro_xml(xml: String) -> Result<MacroDefinition, String> {
    import_macro_from_xml(&xml)
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let initial_manager = DeviceManager::new();
    let manager_arc = Arc::new(Mutex::new(initial_manager));
    
    let bg_manager = Arc::clone(&manager_arc);

    let state = AppState {
        manager: manager_arc,
    };

    tauri::Builder::default()
        .manage(state)
        .setup(move |app| {
            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            // Spawn reactive hardware monitoring loop (every 1.5 seconds)
            let app_handle = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    if let Ok(mut mgr) = bg_manager.lock() {
                        let status = mgr.refresh_status();
                        let _ = app_handle.emit("device-status-changed", &status);
                    }
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_device_status,
            get_current_profile,
            apply_profile,
            factory_reset,
            get_macros,
            save_macro,
            delete_macro,
            export_profile_xml,
            import_profile_xml,
            export_profile_json,
            import_profile_json,
            export_macro_xml,
            import_macro_xml
        ])
        .run(tauri::generate_context!())
        .expect("erro ao executar aplicação tauri");
}
