use arboard::Clipboard;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use tokio::sync::RwLock;

use crate::discovery::DeviceList;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ClipboardEntry {
    pub content: String,
    pub from_device: String,
    pub timestamp: u64,
}

pub type ClipboardHistory = Arc<RwLock<Vec<ClipboardEntry>>>;

pub fn create_clipboard_history() -> ClipboardHistory {
    Arc::new(RwLock::new(Vec::new()))
}

fn hash_content(content: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(content.as_bytes());
    hex::encode(hasher.finalize())
}

/// Poll the system clipboard and broadcast changes to all discovered devices
pub fn start_clipboard_monitor(
    device_list: DeviceList,
    clipboard_history: ClipboardHistory,
    sync_enabled: Arc<RwLock<bool>>,
    my_device_name: String,
    app_handle: tauri::AppHandle,
) {
    tokio::spawn(async move {
        let mut last_hash = String::new();

        loop {
            tokio::time::sleep(tokio::time::Duration::from_secs(1)).await;

            // Check if sync is paused
            if !*sync_enabled.read().await {
                continue;
            }

            // Read clipboard
            let content = {
                let mut cb = match Clipboard::new() {
                    Ok(cb) => cb,
                    Err(_) => continue,
                };
                match cb.get_text() {
                    Ok(text) => text,
                    Err(_) => continue,
                }
            };

            if content.is_empty() {
                continue;
            }

            let new_hash = hash_content(&content);
            if new_hash == last_hash {
                continue;
            }
            last_hash = new_hash;

            let entry = ClipboardEntry {
                content: content.clone(),
                from_device: my_device_name.clone(),
                timestamp: std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs(),
            };

            // Add to local history
            {
                let mut history = clipboard_history.write().await;
                history.insert(0, entry.clone());
                if history.len() > 50 {
                    history.truncate(50);
                }
            }

            // Notify frontend
            let _ = app_handle.emit("clipboard-changed", &entry);

            // Push to all discovered devices
            let devices = device_list.read().await.clone();
            let client = reqwest::Client::new();
            for (_id, device) in devices.iter() {
                let url = format!("http://{}:{}/api/clipboard", device.ip, device.port);
                let entry_clone = entry.clone();
                let client = client.clone();
                tokio::spawn(async move {
                    let _ = client
                        .post(&url)
                        .json(&entry_clone)
                        .timeout(std::time::Duration::from_secs(3))
                        .send()
                        .await;
                });
            }
        }
    });
}

/// Write content received from a remote device into local clipboard
pub fn write_to_clipboard(content: &str) -> Result<(), String> {
    let mut cb = Clipboard::new().map_err(|e| format!("Clipboard error: {}", e))?;
    cb.set_text(content)
        .map_err(|e| format!("Failed to set clipboard: {}", e))?;
    Ok(())
}
