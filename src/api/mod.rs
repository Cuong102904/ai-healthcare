use crate::domain::types::{DailySummary, InBodyScan, UserProfile};
use crate::storage::Database;
use crate::xiaomi::auth::{
    LoginOutcome, PendingTwoFactor, XiaomiAuthError, finish_2fa, login_with_password,
};
use crate::xiaomi::sync::{XiaomiSyncReport, recompute_and_store, sync_xiaomi_cloud};
use axum::extract::{DefaultBodyLimit, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post};
use axum::{Json, Router};
use base64::Engine;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::AsyncWriteExt;

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub pending_2fa: Arc<Mutex<Option<PendingTwoFactor>>>,
    pub ocr_semaphore: Arc<tokio::sync::Semaphore>,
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

#[derive(Debug, Deserialize)]
pub struct DashboardQuery {
    pub date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SyncQuery {
    pub days: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct XiaomiLoginRequest {
    pub username: String,
    pub password: String,
    pub region: Option<String>,
    pub captcha_code: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct Verify2faRequest {
    pub code: String,
}

#[derive(Debug, Serialize)]
pub struct XiaomiStatusResponse {
    pub connected: bool,
    pub imap_configured: bool,
    pub user_id: Option<String>,
    pub region: Option<String>,
    pub updated_at: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct InBodyOcrRequest {
    pub image_base64: String,
}

#[derive(Debug, Serialize)]
pub struct DashboardResponse {
    pub profile: UserProfile,
    pub selected: Option<DailySummary>,
    pub trend: Vec<DailySummary>,
    pub available_dates: Vec<String>,
    pub multi_flag: Option<crate::engine::MultiFlagEvaluation>,
    pub today_checkin: Option<crate::domain::types::DailyCheckin>,
    pub workout_kcal_today: f64,
    pub ewma_7d_series: Vec<f64>,
    pub ewma_28d_series: Vec<f64>,
}

#[derive(Debug, Deserialize)]
struct CheckinsQuery {
    days: Option<i64>,
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/api/health", get(health_check))
        .route("/api/profile", get(get_profile).put(update_profile))
        .route("/api/xiaomi/status", get(xiaomi_status))
        .route("/api/xiaomi/login", post(xiaomi_login))
        .route("/api/xiaomi/verify-2fa", post(xiaomi_verify_2fa))
        .route("/api/xiaomi/logout", post(xiaomi_logout))
        .route("/api/sync", post(trigger_sync))
        .route("/api/dashboard", get(get_dashboard))
        .route("/api/checkins", get(list_checkins).post(save_checkin))
        .route("/api/workouts", get(list_workouts))
        .route("/api/inbody", get(list_inbody).post(save_inbody))
        .route(
            "/api/inbody/ocr",
            post(ocr_inbody).layer(DefaultBodyLimit::max(15 * 1024 * 1024)),
        )
        .with_state(state)
}

async fn serve_index() -> Html<&'static str> {
    Html(include_str!("../../static/index.html"))
}

async fn health_check() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
}

async fn xiaomi_status(State(state): State<AppState>) -> impl IntoResponse {
    let imap_configured = std::env::var("GMAIL_USER").is_ok_and(|v| !v.trim().is_empty())
        && std::env::var("GMAIL_APP_PASSWORD").is_ok_and(|v| !v.trim().is_empty());

    match state.db.get_xiaomi_session().await {
        Ok(Some(s)) => (
            StatusCode::OK,
            Json(XiaomiStatusResponse {
                connected: true,
                imap_configured,
                user_id: Some(s.user_id),
                region: Some(s.region),
                updated_at: Some(s.updated_at),
            }),
        )
            .into_response(),
        Ok(None) => (
            StatusCode::OK,
            Json(XiaomiStatusResponse {
                connected: false,
                imap_configured,
                user_id: None,
                region: None,
                updated_at: None,
            }),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn xiaomi_login(
    State(state): State<AppState>,
    Json(req): Json<XiaomiLoginRequest>,
) -> impl IntoResponse {
    let region = req.region.as_deref().unwrap_or("sg");
    match login_with_password(
        &req.username,
        &req.password,
        region,
        req.captcha_code.as_deref(),
    )
    .await
    {
        Ok(LoginOutcome::Authenticated(session)) => {
            match state.db.upsert_xiaomi_session(&session).await {
                Ok(()) => (
                    StatusCode::OK,
                    Json(serde_json::json!({
                        "connected": true,
                        "user_id": session.user_id,
                        "region": session.region,
                    })),
                )
                    .into_response(),
                Err(e) => (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    Json(serde_json::json!({ "error": e.to_string() })),
                )
                    .into_response(),
            }
        }
        Ok(LoginOutcome::TwoFactorPending(pending)) => {
            let method = pending.method.clone();
            let hint = pending.hint.clone();
            if let Ok(mut guard) = state.pending_2fa.lock() {
                *guard = Some(pending);
            }
            (
                StatusCode::ACCEPTED,
                Json(serde_json::json!({
                    "two_factor_required": true,
                    "method": method,
                    "hint": hint,
                })),
            )
                .into_response()
        }
        Err(XiaomiAuthError::CaptchaRequired { captcha_url }) => (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({
                "error": "captcha_required",
                "captcha_url": captcha_url,
            })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::UNAUTHORIZED,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn xiaomi_verify_2fa(
    State(state): State<AppState>,
    Json(req): Json<Verify2faRequest>,
) -> impl IntoResponse {
    let pending = state.pending_2fa.lock().ok().and_then(|mut g| g.take());
    let Some(pending) = pending else {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "No active 2FA session. Please click Sign In again." })),
        )
            .into_response();
    };

    match finish_2fa(&pending, &req.code).await {
        Ok(session) => match state.db.upsert_xiaomi_session(&session).await {
            Ok(()) => (
                StatusCode::OK,
                Json(serde_json::json!({
                    "connected": true,
                    "user_id": session.user_id,
                    "region": session.region,
                })),
            )
                .into_response(),
            Err(e) => (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response(),
        },
        Err(e) => {
            if let Ok(mut g) = state.pending_2fa.lock() {
                *g = Some(pending);
            }
            (
                StatusCode::UNAUTHORIZED,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response()
        }
    }
}

async fn xiaomi_logout(State(state): State<AppState>) -> impl IntoResponse {
    match state.db.delete_xiaomi_session().await {
        Ok(()) => (
            StatusCode::OK,
            Json(serde_json::json!({ "connected": false })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn get_profile(State(state): State<AppState>) -> impl IntoResponse {
    match state.db.get_profile().await {
        Ok(profile) => (StatusCode::OK, Json(profile)).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn update_profile(
    State(state): State<AppState>,
    Json(payload): Json<UserProfile>,
) -> impl IntoResponse {
    match state.db.upsert_profile(&payload).await {
        Ok(saved) => {
            let _ = recompute_and_store(&state.db).await;
            (StatusCode::OK, Json(saved)).into_response()
        }
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn trigger_sync(
    State(state): State<AppState>,
    Query(query): Query<SyncQuery>,
) -> impl IntoResponse {
    let days = query.days.unwrap_or(30);
    match sync_xiaomi_cloud(&state.db, days).await {
        Ok(report) => (StatusCode::OK, Json::<XiaomiSyncReport>(report)).into_response(),
        Err(e) => (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn get_dashboard(
    State(state): State<AppState>,
    Query(query): Query<DashboardQuery>,
) -> impl IntoResponse {
    let profile = match state.db.get_profile().await {
        Ok(p) => p,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };

    let summaries = match state.db.list_daily_summaries(30).await {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };

    let available_dates: Vec<String> = summaries.iter().map(|s| s.date.clone()).collect();
    let selected = match query.date {
        Some(ref d) => summaries.iter().find(|s| &s.date == d).cloned(),
        None => summaries.first().cloned(),
    };

    let mut chronological = summaries.clone();
    chronological.reverse();
    let all_daily_loads: Vec<f64> = chronological.iter().map(|s| s.strain_score).collect();
    let ewma_7d_all = crate::engine::compute_ewma_series(&all_daily_loads, 7);
    let ewma_28d_all = crate::engine::compute_ewma_series(&all_daily_loads, 28);
    let active_kcal_today = selected.as_ref().map_or(0.0, |s| s.active_kcal);
    let selected_date_str = selected.as_ref().map(|s| s.date.as_str()).unwrap_or("");
    let workout_kcal_today: f64 = state
        .db
        .list_workout_records(60)
        .await
        .unwrap_or_default()
        .into_iter()
        .filter_map(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .filter_map(|item| {
            let inner: serde_json::Value = item
                .get("value")
                .and_then(|v| v.as_str())
                .and_then(|s| serde_json::from_str(s).ok())?;
            let ts = inner
                .get("start_time")
                .or_else(|| item.get("time"))
                .and_then(|v| v.as_i64())?;
            let dt = chrono::DateTime::from_timestamp(ts + 7 * 3600, 0)?;
            let d_str = dt.format("%Y-%m-%d").to_string();
            if d_str == selected_date_str {
                inner.get("calories").and_then(|v| v.as_f64())
            } else {
                None
            }
        })
        .sum();
    let eee_for_ea = if workout_kcal_today > 0.0 {
        workout_kcal_today
    } else {
        active_kcal_today
    };

    let checkins = state.db.list_daily_checkins(30).await.unwrap_or_default();
    let inbody_scans = state.db.list_inbody_scans().await.unwrap_or_default();
    let selected_date = selected.as_ref().map(|s| s.date.as_str());
    let today_checkin = selected_date
        .and_then(|d| checkins.iter().find(|c| c.date == d).cloned())
        .or_else(|| checkins.last().cloned());

    let upto_selected: Vec<&DailySummary> = match selected_date {
        Some(d) => chronological
            .iter()
            .filter(|s| s.date.as_str() <= d)
            .collect(),
        None => chronological.iter().collect(),
    };
    let rhr_history: Vec<f64> = upto_selected.iter().filter_map(|s| s.hr_resting).collect();
    let sleep_hours_history: Vec<f64> = upto_selected
        .iter()
        .filter(|s| s.sleep_minutes > 0.0)
        .map(|s| s.sleep_minutes / 60.0)
        .collect();
    let daily_loads: Vec<f64> = upto_selected.iter().map(|s| s.strain_score).collect();
    let checkins_upto: Vec<_> = match selected_date {
        Some(d) => checkins
            .iter()
            .filter(|c| c.date.as_str() <= d)
            .cloned()
            .collect(),
        None => checkins.clone(),
    };
    let scans_upto: Vec<_> = match selected_date {
        Some(d) => inbody_scans
            .iter()
            .filter(|s| s.test_date.as_str() <= d)
            .cloned()
            .collect(),
        None => inbody_scans.clone(),
    };

    let multi_flag = Some(crate::engine::evaluate_multi_flag_readiness(
        &rhr_history,
        &sleep_hours_history,
        7.5,
        &checkins_upto,
        &daily_loads,
        eee_for_ea,
        &scans_upto,
    ));

    let mut trend: Vec<DailySummary> = summaries.into_iter().take(14).collect();
    trend.reverse();
    let keep = trend.len();
    let ewma_7d_series = ewma_7d_all[ewma_7d_all.len().saturating_sub(keep)..].to_vec();
    let ewma_28d_series = ewma_28d_all[ewma_28d_all.len().saturating_sub(keep)..].to_vec();

    (
        StatusCode::OK,
        Json(DashboardResponse {
            profile,
            selected,
            trend,
            available_dates,
            multi_flag,
            today_checkin,
            workout_kcal_today,
            ewma_7d_series,
            ewma_28d_series,
        }),
    )
        .into_response()
}

async fn list_checkins(
    State(state): State<AppState>,
    Query(query): Query<CheckinsQuery>,
) -> impl IntoResponse {
    let days = query.days.unwrap_or(30).clamp(1, 365);
    match state.db.list_daily_checkins(days).await {
        Ok(checkins) => (
            StatusCode::OK,
            Json(serde_json::json!({ "checkins": checkins })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn save_checkin(
    State(state): State<AppState>,
    Json(checkin): Json<crate::domain::types::DailyCheckin>,
) -> impl IntoResponse {
    if let Err(msg) = checkin.validate() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": msg })),
        )
            .into_response();
    }
    match state.db.upsert_daily_checkin(&checkin).await {
        Ok(()) => (
            StatusCode::OK,
            Json(serde_json::json!({ "saved": true, "checkin": checkin })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn list_workouts(State(state): State<AppState>) -> impl IntoResponse {
    let raw_list = match state.db.list_workout_records(100).await {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };

    let mut workouts = Vec::with_capacity(raw_list.len());
    for raw in raw_list {
        let Ok(item) = serde_json::from_str::<serde_json::Value>(&raw) else {
            continue;
        };
        let category = item
            .get("key")
            .or_else(|| item.get("category"))
            .and_then(|v| v.as_str())
            .unwrap_or("workout")
            .to_string();
        let inner: serde_json::Value = item
            .get("value")
            .and_then(|v| v.as_str())
            .and_then(|s| serde_json::from_str(s).ok())
            .unwrap_or(serde_json::Value::Null);
        let start_ts = inner
            .get("start_time")
            .or_else(|| item.get("time"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let duration_sec = inner.get("duration").and_then(|v| v.as_i64()).unwrap_or(0);
        let avg_hr = inner.get("avg_hrm").and_then(|v| v.as_f64());
        let max_hr = inner.get("max_hrm").and_then(|v| v.as_f64());
        let min_hr = inner.get("min_hrm").and_then(|v| v.as_f64());
        let calories = inner
            .get("calories")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let steps = inner.get("steps").and_then(|v| v.as_i64()).unwrap_or(0);
        let distance_m = inner
            .get("distance")
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let z_relax = inner
            .get("hrm_sooth_relax_duration")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let z_warmup = inner
            .get("hrm_warm_up_duration")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let z_fatburn = inner
            .get("hrm_fat_burning_duration")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let z_aerobic = inner
            .get("hrm_aerobic_duration")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let z_anaerobic = inner
            .get("hrm_anaerobic_duration")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        let z_extreme = inner
            .get("hrm_extreme_duration")
            .and_then(|v| v.as_i64())
            .unwrap_or(0);

        workouts.push(serde_json::json!({
            "category": category,
            "start_time": start_ts,
            "duration_min": (duration_sec as f64 / 60.0),
            "avg_hr": avg_hr,
            "max_hr": max_hr,
            "min_hr": min_hr,
            "calories": calories,
            "steps": steps,
            "distance_m": distance_m,
            "hr_zones_sec": {
                "relax": z_relax,
                "warmup": z_warmup,
                "fat_burn": z_fatburn,
                "aerobic": z_aerobic,
                "anaerobic": z_anaerobic,
                "extreme": z_extreme,
            }
        }));
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({ "workouts": workouts })),
    )
        .into_response()
}

async fn list_inbody(State(state): State<AppState>) -> impl IntoResponse {
    match state.db.list_inbody_scans().await {
        Ok(scans) => (StatusCode::OK, Json(serde_json::json!({ "scans": scans }))).into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn save_inbody(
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

async fn ocr_inbody(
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
