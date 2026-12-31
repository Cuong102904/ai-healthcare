use crate::api::{AppState, gen_hex_id};
use crate::domain::labs::{
    BiomarkerCode, DrawPeriod, LabObservation, SupplementCode, SupplementSnapshotItem, UnitSystem,
    UserSupplement, validate_observation_input,
};
use crate::engine::labs::{LabEvaluationContext, LabsDashboardResponse, evaluate_labs};
use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::response::{IntoResponse, Response};
use chrono::{Local, NaiveDate, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize)]
pub struct LabEntryInput {
    pub biomarker: BiomarkerCode,
    pub value: f64,
    pub ref_low: Option<f64>,
    pub ref_high: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateLabObservationsRequest {
    pub collected_at: String,
    pub unit_system: Option<UnitSystem>,
    pub fasting: Option<bool>,
    pub draw_period: Option<DrawPeriod>,
    pub supplements_snapshot: Option<Vec<SupplementSnapshotItem>>,
    pub notes: Option<String>,
    pub entries: Vec<LabEntryInput>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertSupplementRequest {
    pub code: SupplementCode,
    pub is_active: bool,
    pub daily_dose: Option<f64>,
    pub started_at: Option<String>,
}

#[derive(Debug, Serialize)]
struct ApiErrorBody {
    error: String,
}

fn err_response(status: StatusCode, msg: impl Into<String>) -> Response {
    (status, Json(ApiErrorBody { error: msg.into() })).into_response()
}

pub async fn get_labs_dashboard(State(state): State<AppState>) -> Response {
    let observations = match state.db.list_lab_observations().await {
        Ok(v) => v,
        Err(e) => return err_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let active_supplements = match state.db.list_user_supplements().await {
        Ok(v) => v,
        Err(e) => return err_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    };
    let strength_sessions = state
        .db
        .list_strength_sessions(None, None, 60)
        .await
        .unwrap_or_default();
    let recent_heavy_strength_dates: Vec<NaiveDate> = strength_sessions
        .iter()
        .filter_map(|s| NaiveDate::parse_from_str(&s.date, "%Y-%m-%d").ok())
        .collect();

    let inbody_scans = state.db.list_inbody_scans().await.unwrap_or_default();
    let latest_inbody = inbody_scans.first();
    let latest_inbody_smm_kg = latest_inbody.map(|s| s.smm_kg);
    let latest_inbody_vfa_cm2 = latest_inbody
        .and_then(|s| s.visceral_fat_level)
        .map(|lvl| f64::from(lvl) * 10.0);

    let ctx = LabEvaluationContext {
        today: Local::now().date_naive(),
        recent_heavy_strength_dates,
        latest_inbody_smm_kg,
        latest_inbody_vfa_cm2,
    };

    let response: LabsDashboardResponse = evaluate_labs(&observations, &active_supplements, &ctx);
    (StatusCode::OK, Json(response)).into_response()
}

pub async fn list_lab_observations_api(State(state): State<AppState>) -> Response {
    match state.db.list_lab_observations().await {
        Ok(obs) => (StatusCode::OK, Json(obs)).into_response(),
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

pub async fn create_lab_observations_api(
    State(state): State<AppState>,
    Json(req): Json<CreateLabObservationsRequest>,
) -> Response {
    if req.entries.is_empty() {
        return err_response(
            StatusCode::BAD_REQUEST,
            "At least one biomarker value is required",
        );
    }

    let unit_system = req.unit_system.unwrap_or(UnitSystem::Si);
    let draw_period = req.draw_period.unwrap_or(DrawPeriod::Unknown);
    let notes = req.notes.unwrap_or_default().trim().to_string();

    let supplements_snapshot = match req.supplements_snapshot {
        Some(snap) => snap,
        None => state
            .db
            .list_user_supplements()
            .await
            .unwrap_or_default()
            .into_iter()
            .filter(|s| s.is_active)
            .map(|s| SupplementSnapshotItem {
                code: s.code,
                daily_dose: s.daily_dose,
            })
            .collect(),
    };

    let now_iso = Utc::now().to_rfc3339();
    let mut to_insert = Vec::with_capacity(req.entries.len());

    for entry in req.entries {
        let spec = entry.biomarker.spec();
        let value_si = spec.to_si(entry.value, unit_system);
        let ref_low_si = entry.ref_low.map(|v| spec.to_si(v, unit_system));
        let ref_high_si = entry.ref_high.map(|v| spec.to_si(v, unit_system));

        if let Err(e) = validate_observation_input(
            entry.biomarker,
            value_si,
            ref_low_si,
            ref_high_si,
            &req.collected_at,
        ) {
            return err_response(StatusCode::BAD_REQUEST, e.to_string());
        }

        to_insert.push(LabObservation {
            id: gen_hex_id("lab", 8),
            biomarker: entry.biomarker,
            value_si,
            unit_entered: unit_system,
            ref_low_si,
            ref_high_si,
            collected_at: req.collected_at.clone(),
            fasting: req.fasting,
            draw_period,
            supplements_snapshot: supplements_snapshot.clone(),
            notes: notes.clone(),
            created_at: now_iso.clone(),
        });
    }

    match state.db.insert_lab_observations(&to_insert).await {
        Ok(()) => (StatusCode::CREATED, Json(to_insert)).into_response(),
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

pub async fn delete_lab_observation_api(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Response {
    match state.db.delete_lab_observation(&id).await {
        Ok(true) => StatusCode::NO_CONTENT.into_response(),
        Ok(false) => err_response(StatusCode::NOT_FOUND, "Lab observation not found"),
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

pub async fn list_supplements_api(State(state): State<AppState>) -> Response {
    match state.db.list_user_supplements().await {
        Ok(list) => (StatusCode::OK, Json(list)).into_response(),
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}

pub async fn upsert_supplement_api(
    State(state): State<AppState>,
    Json(req): Json<UpsertSupplementRequest>,
) -> Response {
    if let Some(d) = req.daily_dose
        && (!d.is_finite() || d < 0.0 || d > 100_000.0)
    {
        return err_response(StatusCode::BAD_REQUEST, "Invalid daily_dose");
    }
    let started_at = if req.is_active {
        req.started_at
            .filter(|s| !s.trim().is_empty())
            .or_else(|| Some(Local::now().date_naive().format("%Y-%m-%d").to_string()))
    } else {
        None
    };

    let sup = UserSupplement {
        code: req.code,
        is_active: req.is_active,
        daily_dose: req.daily_dose,
        started_at,
        updated_at: Utc::now().to_rfc3339(),
    };

    match state.db.upsert_user_supplement(&sup).await {
        Ok(()) => (StatusCode::OK, Json(sup)).into_response(),
        Err(e) => err_response(StatusCode::INTERNAL_SERVER_ERROR, e.to_string()),
    }
}
