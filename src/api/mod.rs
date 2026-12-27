use crate::domain::types::{DailySummary, UserProfile};
use crate::storage::Database;
use crate::xiaomi::auth::{
    LoginOutcome, PendingTwoFactor, XiaomiAuthError, finish_2fa, login_with_password,
};
use crate::xiaomi::sync::{XiaomiSyncReport, recompute_and_store, sync_xiaomi_cloud};
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::{Html, IntoResponse};
use axum::routing::{get, post};
use axum::{Json, Router};
use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

#[derive(Clone)]
pub struct AppState {
    pub db: Arc<Database>,
    pub pending_2fa: Arc<Mutex<Option<PendingTwoFactor>>>,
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

#[derive(Debug, Serialize)]
pub struct DashboardResponse {
    pub profile: UserProfile,
    pub selected: Option<DailySummary>,
    pub trend: Vec<DailySummary>,
    pub available_dates: Vec<String>,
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

    let mut trend: Vec<DailySummary> = summaries.into_iter().take(14).collect();
    trend.reverse();

    (
        StatusCode::OK,
        Json(DashboardResponse {
            profile,
            selected,
            trend,
            available_dates,
        }),
    )
        .into_response()
}
