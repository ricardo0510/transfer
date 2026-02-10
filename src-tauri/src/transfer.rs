use reqwest::multipart;
use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferProgress {
    pub file_name: String,
    pub bytes_sent: u64,
    pub total_bytes: u64,
    pub status: String, // "sending", "done", "error"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TransferResult {
    pub file_name: String,
    pub success: bool,
    pub message: String,
}

/// Send a file to a target device via HTTP multipart POST
pub async fn send_file(
    target_ip: &str,
    target_port: u16,
    file_path: &str,
    app_handle: &tauri::AppHandle,
) -> Result<TransferResult, String> {
    let path = Path::new(file_path);
    let file_name = path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();

    // Read file
    let file_bytes = tokio::fs::read(path)
        .await
        .map_err(|e| format!("Failed to read file: {}", e))?;

    let total_bytes = file_bytes.len() as u64;

    // Notify start
    let _ = app_handle.emit(
        "transfer-progress",
        &TransferProgress {
            file_name: file_name.clone(),
            bytes_sent: 0,
            total_bytes,
            status: "sending".to_string(),
        },
    );

    let part = multipart::Part::bytes(file_bytes)
        .file_name(file_name.clone())
        .mime_str("application/octet-stream")
        .map_err(|e| format!("MIME error: {}", e))?;

    let form = multipart::Form::new().part("file", part);

    let url = format!("http://{}:{}/api/file", target_ip, target_port);
    let client = reqwest::Client::new();

    match client
        .post(&url)
        .multipart(form)
        .timeout(std::time::Duration::from_secs(300))
        .send()
        .await
    {
        Ok(resp) => {
            if resp.status().is_success() {
                let _ = app_handle.emit(
                    "transfer-progress",
                    &TransferProgress {
                        file_name: file_name.clone(),
                        bytes_sent: total_bytes,
                        total_bytes,
                        status: "done".to_string(),
                    },
                );
                Ok(TransferResult {
                    file_name,
                    success: true,
                    message: "Transfer complete".to_string(),
                })
            } else {
                let status = resp.status().to_string();
                let _ = app_handle.emit(
                    "transfer-progress",
                    &TransferProgress {
                        file_name: file_name.clone(),
                        bytes_sent: 0,
                        total_bytes,
                        status: "error".to_string(),
                    },
                );
                Ok(TransferResult {
                    file_name,
                    success: false,
                    message: format!("Server returned: {}", status),
                })
            }
        }
        Err(e) => {
            let _ = app_handle.emit(
                "transfer-progress",
                &TransferProgress {
                    file_name: file_name.clone(),
                    bytes_sent: 0,
                    total_bytes,
                    status: "error".to_string(),
                },
            );
            Ok(TransferResult {
                file_name,
                success: false,
                message: format!("Transfer failed: {}", e),
            })
        }
    }
}
