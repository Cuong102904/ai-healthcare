use crate::xiaomi::auth::{LoginOutcome, XiaomiAuthError, finish_2fa, login_with_password};
use crate::xiaomi::sync::{XiaomiSyncReport, sync_xiaomi_cloud};
use axum::Json;
use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde::{Deserialize, Serialize};

use super::{AppState, SyncQuery};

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

pub(super) async fn xiaomi_status(State(state): State<AppState>) -> impl IntoResponse {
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

pub(super) async fn xiaomi_login(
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

pub(super) async fn xiaomi_verify_2fa(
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

pub(super) async fn xiaomi_logout(State(state): State<AppState>) -> impl IntoResponse {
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

pub(super) async fn trigger_sync(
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
