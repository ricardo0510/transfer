use axum::{
    extract::{DefaultBodyLimit, Multipart, State},
    http::StatusCode,
    response::Json,
    routing::{get, post},
    Router,
};
use serde_json::{json, Value};
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::CorsLayer;

use crate::clipboard::{write_to_clipboard, ClipboardEntry, ClipboardHistory};

#[derive(Clone)]
pub struct ServerState {
    pub clipboard_history: ClipboardHistory,
    pub sync_enabled: Arc<RwLock<bool>>,
    pub app_handle: tauri::AppHandle,
}

/// Start the HTTP server for receiving clipboard data and files
pub async fn start_server(port: u16, state: ServerState) -> Result<(), String> {
    let cors = CorsLayer::permissive();

    let app = Router::new()
        .route("/api/ping", get(ping))
        .route("/api/clipboard", post(receive_clipboard))
        .route("/api/file", post(receive_file))
        .layer(DefaultBodyLimit::max(1024 * 1024 * 500)) // 500MB
        .layer(cors)
        .with_state(state);

    let addr = format!("0.0.0.0:{}", port);
    log::info!("HTTP server listening on {}", addr);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| format!("Failed to bind: {}", e))?;

    axum::serve(listener, app)
        .await
        .map_err(|e| format!("Server error: {}", e))?;

    Ok(())
}

async fn ping() -> Json<Value> {
    Json(json!({ "status": "ok" }))
}

async fn receive_clipboard(
    State(state): State<ServerState>,
    Json(entry): Json<ClipboardEntry>,
) -> StatusCode {
    // Check if sync is enabled
    if !*state.sync_enabled.read().await {
        return StatusCode::SERVICE_UNAVAILABLE;
    }

    log::info!("Received clipboard from: {}", entry.from_device);

    // Write to local clipboard
    if let Err(e) = write_to_clipboard(&entry.content) {
        log::error!("Failed to write clipboard: {}", e);
        return StatusCode::INTERNAL_SERVER_ERROR;
    }

    // Add to history
    {
        let mut history = state.clipboard_history.write().await;
        history.insert(0, entry.clone());
        if history.len() > 50 {
            history.truncate(50);
        }
    }

    // Notify frontend
    let _ = state.app_handle.emit("clipboard-changed", &entry);

    StatusCode::OK
}

async fn receive_file(
    State(state): State<ServerState>,
    mut multipart: Multipart,
) -> Result<Json<Value>, StatusCode> {
    let download_dir = dirs::download_dir().unwrap_or_else(|| {
        dirs::home_dir()
            .unwrap_or_else(|| std::path::PathBuf::from("."))
            .join("Downloads")
    });

    // Ensure download dir exists
    let _ = std::fs::create_dir_all(&download_dir);

    let mut received_files = Vec::new();

    while let Some(field) = multipart.next_field().await.map_err(|e| {
        log::error!("Multipart error: {}", e);
        StatusCode::BAD_REQUEST
    })? {
        let file_name = field.file_name().unwrap_or("unnamed").to_string();

        let file_path = download_dir.join(&file_name);

        // Handle duplicate filenames
        let file_path = if file_path.exists() {
            let stem = file_path
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .to_string();
            let ext = file_path
                .extension()
                .map(|e| format!(".{}", e.to_string_lossy()))
                .unwrap_or_default();
            let mut counter = 1;
            loop {
                let new_name = format!("{} ({}){}", stem, counter, ext);
                let new_path = download_dir.join(&new_name);
                if !new_path.exists() {
                    break new_path;
                }
                counter += 1;
            }
        } else {
            file_path
        };

        let data = field.bytes().await.map_err(|e| {
            log::error!("Failed to read field bytes: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

        tokio::fs::write(&file_path, &data).await.map_err(|e| {
            log::error!("Failed to write file: {}", e);
            StatusCode::INTERNAL_SERVER_ERROR
        })?;

        let file_size = data.len();
        log::info!(
            "Received file: {} ({} bytes)",
            file_path.display(),
            file_size
        );

        received_files.push(json!({
            "name": file_path.file_name().unwrap_or_default().to_string_lossy(),
            "path": file_path.to_string_lossy(),
            "size": file_size,
        }));

        // Notify frontend
        let _ = state.app_handle.emit(
            "file-received",
            &json!({
                "name": file_path.file_name().unwrap_or_default().to_string_lossy(),
                "path": file_path.to_string_lossy(),
                "size": file_size,
            }),
        );
    }

    Ok(Json(json!({ "files": received_files })))
}
