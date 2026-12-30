use crate::domain::types::InBodyScan;
use crate::xiaomi::sync::recompute_and_store;
use axum::Json;
use axum::extract::State;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use base64::Engine;
use rand::RngCore;
use serde::Deserialize;
use std::path::PathBuf;
use std::time::Duration;
use tokio::io::AsyncWriteExt;

use super::AppState;

#[derive(Debug, Deserialize)]
pub struct InBodyOcrRequest {
    pub image_base64: String,
}

struct TempFileGuard(PathBuf);

impl Drop for TempFileGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

fn detect_image_ext(bytes: &[u8]) -> Option<&'static str> {
    if bytes.len() >= 3 && bytes[0] == 0xFF && bytes[1] == 0xD8 && bytes[2] == 0xFF {
        Some("jpg")
    } else if bytes.len() >= 8 && &bytes[0..8] == b"\x89PNG\r\n\x1a\n" {
        Some("png")
    } else if bytes.len() >= 12 && &bytes[0..4] == b"RIFF" && &bytes[8..12] == b"WEBP" {
        Some("webp")
    } else {
        None
    }
}

pub(super) async fn list_inbody(State(state): State<AppState>) -> impl IntoResponse {
    match state.db.list_inbody_scans().await {
        Ok(scans) => (StatusCode::OK, Json(serde_json::json!({ "scans": scans }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

pub(super) async fn save_inbody(
    State(state): State<AppState>,
    Json(scan): Json<InBodyScan>,
) -> impl IntoResponse {
    if let Err(msg) = scan.validate() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": msg })),
        )
            .into_response();
    }

    if let Err(e) = state.db.upsert_inbody_scan(&scan).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response();
    }

    let is_latest = state
        .db
        .list_inbody_scans()
        .await
        .ok()
        .and_then(|scans| scans.first().map(|s| s.test_date == scan.test_date))
        .unwrap_or(true);

    if is_latest && let Ok(mut profile) = state.db.get_profile().await {
        profile.weight_kg = scan.weight_kg;
        profile.bmr_kcal = scan.bmr_kcal;
        if state.db.upsert_profile(&profile).await.is_ok() {
            let _ = recompute_and_store(&state.db).await;
        }
    }

    (StatusCode::OK, Json(serde_json::json!({ "saved": scan }))).into_response()
}

pub(super) async fn ocr_inbody(
    State(state): State<AppState>,
    Json(req): Json<InBodyOcrRequest>,
) -> impl IntoResponse {
    let Ok(_permit) = state.ocr_semaphore.try_acquire() else {
        return (
            StatusCode::TOO_MANY_REQUESTS,
            Json(serde_json::json!({ "error": "OCR is already running, please wait" })),
        )
            .into_response();
    };

    let raw_b64 = req
        .image_base64
        .split_once(',')
        .map_or(req.image_base64.as_str(), |(_, rhs)| rhs);

    let bytes = match base64::engine::general_purpose::STANDARD.decode(raw_b64.trim()) {
        Ok(b) => b,
        Err(e) => {
            return (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": format!("invalid base64 image: {e}") })),
            )
                .into_response();
        }
    };

    let Some(ext) = detect_image_ext(&bytes) else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "unsupported image format (expected JPEG, PNG, or WEBP)" })),
        )
            .into_response();
    };

    let mut rand_bytes = [0u8; 16];
    rand::thread_rng().fill_bytes(&mut rand_bytes);
    let rand_hex: String = rand_bytes.iter().map(|b| format!("{b:02x}")).collect();
    let tmp_path = std::env::temp_dir().join(format!("inbody_ocr_{rand_hex}.{ext}"));

    let mut file = match tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&tmp_path)
        .await
    {
        Ok(f) => f,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": format!("failed to create temp file: {e}") })),
            )
                .into_response();
        }
    };
    let _guard = TempFileGuard(tmp_path.clone());
    if let Err(e) = file.write_all(&bytes).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": format!("failed to write temp image: {e}") })),
        )
            .into_response();
    }
    drop(file);

    let script_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("scripts")
        .join("parse_inbody570.py");

    let cmd_future = tokio::process::Command::new("uv")
        .args(["run", "--with", "rapidocr-onnxruntime", "python3"])
        .arg(&script_path)
        .arg(&tmp_path)
        .output();

    let output = match tokio::time::timeout(Duration::from_secs(60), cmd_future).await {
        Ok(res) => res,
        Err(_) => {
            return (
                StatusCode::GATEWAY_TIMEOUT,
                Json(serde_json::json!({ "error": "OCR timed out after 60s" })),
            )
                .into_response();
        }
    };

    match output {
        Ok(out) if out.status.success() => {
            let stdout = String::from_utf8_lossy(&out.stdout);
            match serde_json::from_str::<serde_json::Value>(&stdout) {
                Ok(parsed) => (StatusCode::OK, Json(parsed)).into_response(),
                Err(e) => {
                    tracing::warn!("invalid ocr json: {e}");
                    (
                        StatusCode::INTERNAL_SERVER_ERROR,
                        Json(serde_json::json!({ "error": "OCR returned invalid JSON" })),
                    )
                        .into_response()
                }
            }
        }
        Ok(out) => {
            tracing::warn!(
                "inbody ocr stderr: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                Json(serde_json::json!({ "error": "OCR failed to parse InBody 570 image" })),
            )
                .into_response()
        }
        Err(e) => {
            tracing::warn!("failed to spawn ocr: {e}");
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": "OCR runner unavailable" })),
            )
                .into_response()
        }
    }
}
