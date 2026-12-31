mod inbody;
mod labs;
mod strength;
mod xiaomi;

pub use inbody::InBodyOcrRequest;
pub use xiaomi::{Verify2faRequest, XiaomiLoginRequest, XiaomiStatusResponse};

use crate::domain::strength::VolumeZone;
use crate::domain::types::{DailySummary, SleepOverride, UserProfile};
use crate::storage::Database;
use crate::xiaomi::auth::PendingTwoFactor;
use crate::xiaomi::sync::recompute_and_store;
use axum::extract::{DefaultBodyLimit, Path, Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse, Response};
use axum::routing::{delete, get, post};
use axum::{Json, Router};
use chrono::NaiveDate;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub pending_2fa: Arc<Mutex<Option<PendingTwoFactor>>>,
    pub ocr_semaphore: Arc<tokio::sync::Semaphore>,
}

#[derive(Debug, Deserialize)]
pub struct DashboardQuery {
    pub date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct SyncQuery {
    pub days: Option<i64>,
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

pub(super) fn gen_hex_id(prefix: &str, bytes_len: usize) -> String {
    let mut buf = vec![0u8; bytes_len];
    rand::thread_rng().fill_bytes(&mut buf);
    let hex: String = buf.iter().map(|b| format!("{b:02x}")).collect();
    format!("{prefix}_{hex}")
}

pub fn build_router(state: AppState) -> Router {
    Router::new()
        .route("/", get(serve_index))
        .route("/static/css/{file}", get(serve_css))
        .route("/static/js/{file}", get(serve_js))
        .route("/static/exercises/{file}", get(serve_exercise_image))
        .route("/api/health", get(health_check))
        .route("/api/profile", get(get_profile).put(update_profile))
        .route("/api/xiaomi/status", get(xiaomi::xiaomi_status))
        .route("/api/xiaomi/login", post(xiaomi::xiaomi_login))
        .route("/api/xiaomi/verify-2fa", post(xiaomi::xiaomi_verify_2fa))
        .route("/api/xiaomi/logout", post(xiaomi::xiaomi_logout))
        .route("/api/sync", post(xiaomi::trigger_sync))
        .route("/api/dashboard", get(get_dashboard))
        .route(
            "/api/sleep/overrides",
            get(list_sleep_overrides).post(save_sleep_override),
        )
        .route("/api/sleep/overrides/{date}", delete(delete_sleep_override))
        .route("/api/checkins", get(list_checkins).post(save_checkin))
        .route("/api/workouts", get(list_workouts))
        .route(
            "/api/strength/exercises",
            get(strength::list_strength_exercises).post(strength::create_strength_exercise),
        )
        .route(
            "/api/strength/exercises/{id}",
            delete(strength::delete_strength_exercise),
        )
        .route(
            "/api/strength/sessions",
            get(strength::list_strength_sessions_api).post(strength::create_strength_session_api),
        )
        .route(
            "/api/strength/sessions/{id}",
            get(strength::get_strength_session_api)
                .put(strength::update_strength_session_api)
                .delete(strength::delete_strength_session_api),
        )
        .route(
            "/api/strength/analytics",
            get(strength::get_strength_analytics),
        )
        .route(
            "/api/inbody",
            get(inbody::list_inbody).post(inbody::save_inbody),
        )
        .route(
            "/api/inbody/ocr",
            post(inbody::ocr_inbody).layer(DefaultBodyLimit::max(15 * 1024 * 1024)),
        )
        .route("/api/labs", get(labs::get_labs_dashboard))
        .route(
            "/api/labs/observations",
            get(labs::list_lab_observations_api).post(labs::create_lab_observations_api),
        )
        .route(
            "/api/labs/observations/{id}",
            delete(labs::delete_lab_observation_api),
        )
        .route(
            "/api/supplements",
            get(labs::list_supplements_api).put(labs::upsert_supplement_api),
        )
        .with_state(state)
}

async fn serve_index() -> Html<&'static str> {
    Html(include_str!("../../static/index.html"))
}

async fn serve_static_asset(
    subdir: &str,
    file: &str,
    stem: &str,
    allow_hyphen: bool,
    content_type: &'static str,
    cache_control: &'static str,
) -> Response {
    let valid_name = !stem.is_empty()
        && file.len() <= 80
        && stem.chars().all(|c| {
            c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_' || (allow_hyphen && c == '-')
        });
    if !valid_name {
        return StatusCode::BAD_REQUEST.into_response();
    }
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("static")
        .join(subdir)
        .join(file);
    match tokio::fs::read(&path).await {
        Ok(bytes) => (
            StatusCode::OK,
            [
                (axum::http::header::CONTENT_TYPE, content_type),
                (axum::http::header::CACHE_CONTROL, cache_control),
            ],
            bytes,
        )
            .into_response(),
        Err(_) => StatusCode::NOT_FOUND.into_response(),
    }
}

async fn serve_css(Path(file): Path<String>) -> Response {
    let Some(stem) = file.strip_suffix(".css") else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    serve_static_asset(
        "css",
        &file,
        stem,
        true,
        "text/css; charset=utf-8",
        "no-cache",
    )
    .await
}

async fn serve_js(Path(file): Path<String>) -> Response {
    let Some(stem) = file.strip_suffix(".js") else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    serve_static_asset(
        "js",
        &file,
        stem,
        true,
        "application/javascript; charset=utf-8",
        "no-cache",
    )
    .await
}

async fn serve_exercise_image(Path(file): Path<String>) -> Response {
    let (stem, content_type) = if let Some(s) = file.strip_suffix(".webp") {
        (s, "image/webp")
    } else if let Some(s) = file.strip_suffix(".jpg") {
        (s, "image/jpeg")
    } else if let Some(s) = file.strip_suffix(".png") {
        (s, "image/png")
    } else {
        return StatusCode::BAD_REQUEST.into_response();
    };
    serve_static_asset(
        "exercises",
        &file,
        stem,
        false,
        content_type,
        "public, max-age=86400",
    )
    .await
}

async fn health_check() -> Json<serde_json::Value> {
    Json(serde_json::json!({ "status": "ok" }))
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
    let all_daily_loads: Vec<f64> = chronological
        .iter()
        .map(|s| {
            if s.combined_strain_score > 0.0 {
                s.combined_strain_score
            } else {
                s.strain_score
            }
        })
        .collect();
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
        .map(|s| {
            (s.sleep_minutes + crate::engine::NAP_DEBT_CREDIT_FACTOR * s.sleep_nap_minutes) / 60.0
        })
        .collect();
    let daily_loads: Vec<f64> = upto_selected
        .iter()
        .map(|s| {
            if s.combined_strain_score > 0.0 {
                s.combined_strain_score
            } else {
                s.strain_score
            }
        })
        .collect();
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

    let mut eval = crate::engine::evaluate_multi_flag_readiness(
        &rhr_history,
        &sleep_hours_history,
        7.5,
        &checkins_upto,
        &daily_loads,
        eee_for_ea,
        &scans_upto,
    );
    let mrv_exceeded_muscles: Vec<String> =
        match selected_date.and_then(|d| NaiveDate::parse_from_str(d, "%Y-%m-%d").ok()) {
            Some(anchor) => {
                let (ws, we) = crate::engine::strength::iso_week_bounds(anchor);
                let ws_str = ws.format("%Y-%m-%d").to_string();
                let we_str = we.format("%Y-%m-%d").to_string();
                let week_sessions = state
                    .db
                    .list_strength_sessions(Some(&ws_str), Some(&we_str), 100)
                    .await
                    .unwrap_or_default();
                if week_sessions.is_empty() {
                    Vec::new()
                } else {
                    let exercises = state.db.get_exercises_map().await.unwrap_or_default();
                    crate::engine::strength::compute_weekly_muscle_volumes(
                        &week_sessions,
                        &exercises,
                        profile.weight_kg,
                    )
                    .into_iter()
                    .filter(|m| m.zone == VolumeZone::AboveMrv)
                    .map(|m| m.label)
                    .collect()
                }
            }
            None => Vec::new(),
        };
    if let Some(sel) = selected.as_ref() {
        crate::engine::append_strength_context_flag(
            &mut eval,
            sel.muscular_load,
            sel.strength_tonnage_kg,
            sel.strength_sets,
            &mrv_exceeded_muscles,
        );
    }
    let multi_flag = Some(eval);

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

async fn list_sleep_overrides(State(state): State<AppState>) -> impl IntoResponse {
    match state.db.list_sleep_overrides().await {
        Ok(overrides) => (
            StatusCode::OK,
            Json(serde_json::json!({ "overrides": overrides })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn save_sleep_override(
    State(state): State<AppState>,
    Json(ov): Json<SleepOverride>,
) -> impl IntoResponse {
    if let Err(msg) = ov.validate() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": msg })),
        )
            .into_response();
    }
    if let Err(e) = state.db.upsert_sleep_override(&ov).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response();
    }
    if let Err(e) = recompute_and_store(&state.db).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response();
    }
    (StatusCode::OK, Json(serde_json::json!({ "saved": ov }))).into_response()
}

async fn delete_sleep_override(
    State(state): State<AppState>,
    Path(date): Path<String>,
) -> impl IntoResponse {
    if NaiveDate::parse_from_str(&date, "%Y-%m-%d").is_err() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "date must be YYYY-MM-DD" })),
        )
            .into_response();
    }
    if let Err(e) = state.db.delete_sleep_override(&date).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response();
    }
    if let Err(e) = recompute_and_store(&state.db).await {
        return (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response();
    }
    (
        StatusCode::OK,
        Json(serde_json::json!({ "deleted": true, "date": date })),
    )
        .into_response()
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
    let raw_list = match state.db.list_workout_records_with_ids(100).await {
        Ok(v) => v,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };
    let profile = state.db.get_profile().await.unwrap_or_default();
    let exercises = state.db.get_exercises_map().await.unwrap_or_default();
    let strength_sessions = state
        .db
        .list_strength_sessions(None, None, 300)
        .await
        .unwrap_or_default();
    let mut linked_by_sport_id: HashMap<String, serde_json::Value> = HashMap::new();
    for ss in &strength_sessions {
        if let Some(ref sport_id) = ss.mi_sport_record_id {
            let metrics =
                crate::engine::strength::compute_session_metrics(ss, &exercises, profile.weight_kg);
            linked_by_sport_id.insert(
                sport_id.clone(),
                serde_json::json!({
                    "id": ss.id,
                    "title": ss.title,
                    "date": ss.date,
                    "working_sets": metrics.working_sets,
                    "tonnage_kg": (metrics.tonnage_kg * 10.0).round() / 10.0,
                    "muscular_load": (metrics.muscular_load * 10.0).round() / 10.0,
                }),
            );
        }
    }

    let mut workouts = Vec::with_capacity(raw_list.len());
    for (record_id, raw) in raw_list {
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

        let linked_strength = linked_by_sport_id.get(&record_id).cloned();
        workouts.push(serde_json::json!({
            "id": record_id,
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
            },
            "linked_strength": linked_strength,
        }));
    }

    (
        StatusCode::OK,
        Json(serde_json::json!({ "workouts": workouts })),
    )
        .into_response()
}
