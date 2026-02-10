mod clipboard;
mod discovery;
mod server;
mod transfer;

use clipboard::{create_clipboard_history, ClipboardHistory};
use discovery::{create_device_list, DeviceInfo, DeviceList};
use server::ServerState;
use std::sync::Arc;
use tokio::sync::RwLock;

/// Shared application state managed by Tauri
pub struct AppState {
    pub device_list: DeviceList,
    pub clipboard_history: ClipboardHistory,
    pub sync_enabled: Arc<RwLock<bool>>,
    pub my_device_id: String,
    pub my_device_name: String,
    pub server_port: u16,
}

// ─── Tauri Commands ─────────────────────────────────────────────────

#[tauri::command]
async fn get_devices(state: tauri::State<'_, AppState>) -> Result<Vec<DeviceInfo>, String> {
    let devices: Vec<DeviceInfo> = state.device_list.read().await.values().cloned().collect();
    Ok(devices)
}

#[tauri::command]
async fn get_clipboard_history(
    state: tauri::State<'_, AppState>,
) -> Result<Vec<clipboard::ClipboardEntry>, String> {
    let history = state.clipboard_history.read().await.clone();
    Ok(history)
}

#[tauri::command]
async fn set_sync_enabled(state: tauri::State<'_, AppState>, enabled: bool) -> Result<(), String> {
    *state.sync_enabled.write().await = enabled;
    Ok(())
}

#[tauri::command]
async fn get_sync_enabled(state: tauri::State<'_, AppState>) -> Result<bool, String> {
    Ok(*state.sync_enabled.read().await)
}

#[tauri::command]
async fn send_file(
    state: tauri::State<'_, AppState>,
    app_handle: tauri::AppHandle,
    target_device_id: String,
    file_path: String,
) -> Result<transfer::TransferResult, String> {
    let devices = state.device_list.read().await;
    let device = devices
        .get(&target_device_id)
        .ok_or_else(|| "Device not found".to_string())?;

    let ip = device.ip.clone();
    let port = device.port;
    drop(devices);

    transfer::send_file(&ip, port, &file_path, &app_handle).await
}

#[tauri::command]
async fn get_my_info(state: tauri::State<'_, AppState>) -> Result<serde_json::Value, String> {
    let local_ip = local_ip_address::local_ip()
        .map(|ip| ip.to_string())
        .unwrap_or_else(|_| "unknown".to_string());

    Ok(serde_json::json!({
        "id": state.my_device_id,
        "name": state.my_device_name,
        "ip": local_ip,
        "port": state.server_port,
        "os": std::env::consts::OS,
    }))
}

#[tauri::command]
async fn send_clipboard_to_device(
    state: tauri::State<'_, AppState>,
    target_device_id: String,
    content: String,
) -> Result<(), String> {
    let devices = state.device_list.read().await;
    let device = devices
        .get(&target_device_id)
        .ok_or_else(|| "Device not found".to_string())?;

    let url = format!("http://{}:{}/api/clipboard", device.ip, device.port);
    drop(devices);

    let entry = clipboard::ClipboardEntry {
        content,
        from_device: state.my_device_name.clone(),
        timestamp: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs(),
    };

    let client = reqwest::Client::new();
    client
        .post(&url)
        .json(&entry)
        .timeout(std::time::Duration::from_secs(5))
        .send()
        .await
        .map_err(|e| format!("Failed to send clipboard: {}", e))?;

    Ok(())
}

// ─── App Entry ──────────────────────────────────────────────────────

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let device_id = uuid::Uuid::new_v4().to_string();
    let device_name = hostname::get()
        .map(|h| h.to_string_lossy().to_string())
        .unwrap_or_else(|_| "Unknown".to_string());

    // Pick a port — try from env or default to 53317
    let server_port: u16 = std::env::var("TRANSFER_PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(53317);

    let device_list = create_device_list();
    let clipboard_history = create_clipboard_history();
    let sync_enabled = Arc::new(RwLock::new(true));

    let app_state = AppState {
        device_list: device_list.clone(),
        clipboard_history: clipboard_history.clone(),
        sync_enabled: sync_enabled.clone(),
        my_device_id: device_id.clone(),
        my_device_name: device_name.clone(),
        server_port,
    };

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_fs::init())
        .manage(app_state)
        .invoke_handler(tauri::generate_handler![
            get_devices,
            get_clipboard_history,
            set_sync_enabled,
            get_sync_enabled,
            send_file,
            get_my_info,
            send_clipboard_to_device,
        ])
        .setup(move |app| {
            let app_handle = app.handle().clone();

            // Spawn background services on the Tauri async runtime
            let dl = device_list.clone();
            let ch = clipboard_history.clone();
            let se = sync_enabled.clone();
            let did = device_id.clone();
            let dname = device_name.clone();
            let port = server_port;

            tauri::async_runtime::spawn(async move {
                // Get local IP
                let local_ip = local_ip_address::local_ip()
                    .map(|ip| ip.to_string())
                    .unwrap_or_else(|_| "127.0.0.1".to_string());

                // Start mDNS
                let mdns = mdns_sd::ServiceDaemon::new().expect("Failed to create mDNS daemon");

                if let Err(e) = discovery::register_service(&mdns, &did, &dname, &local_ip, port) {
                    log::error!("mDNS register failed: {}", e);
                }

                discovery::start_browsing(&mdns, dl.clone(), did.clone(), app_handle.clone());

                // Start clipboard monitor
                clipboard::start_clipboard_monitor(
                    dl.clone(),
                    ch.clone(),
                    se.clone(),
                    dname.clone(),
                    app_handle.clone(),
                );

                // Start HTTP server (this blocks)
                let server_state = ServerState {
                    clipboard_history: ch,
                    sync_enabled: se,
                    app_handle: app_handle.clone(),
                };

                if let Err(e) = server::start_server(port, server_state).await {
                    log::error!("HTTP server error: {}", e);
                }
            });

            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
