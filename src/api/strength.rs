use crate::domain::strength::{
    Equipment, Exercise, LoadBasis, MovementPattern, MuscleGroup, StrengthSessionInput,
};
use crate::storage::{Database, DeleteExerciseOutcome};
use crate::xiaomi::sync::recompute_and_store;
use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::response::IntoResponse;
use chrono::{Datelike, NaiveDate};
use serde::Deserialize;

use super::{AppState, gen_hex_id};

#[derive(Debug, Deserialize)]
pub(super) struct ExerciseFilterQuery {
    q: Option<String>,
    muscle: Option<String>,
    equipment: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(super) struct CreateExerciseRequest {
    name: String,
    equipment: Equipment,
    movement_pattern: MovementPattern,
    primary_muscles: Vec<MuscleGroup>,
    #[serde(default)]
    secondary_muscles: Vec<MuscleGroup>,
    #[serde(default)]
    is_bodyweight: bool,
    #[serde(default)]
    bw_multiplier: f64,
    #[serde(default = "default_load_factor")]
    muscular_load_factor: f64,
    #[serde(default)]
    aliases: Vec<String>,
    #[serde(default)]
    load_basis: Option<LoadBasis>,
    #[serde(default)]
    setup_cue: Option<String>,
}

fn default_load_factor() -> f64 {
    0.85
}

#[derive(Debug, Deserialize)]
pub(super) struct StrengthSessionsQuery {
    from: Option<String>,
    to: Option<String>,
    limit: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub(super) struct StrengthAnalyticsQuery {
    week: Option<String>,
}

fn slugify_ascii(raw: &str) -> String {
    let mut out = String::new();
    let mut last_underscore = false;
    for ch in raw.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_underscore = false;
        } else if !last_underscore && !out.is_empty() {
            out.push('_');
            last_underscore = true;
        }
        if out.len() >= 36 {
            break;
        }
    }
    let trimmed = out.trim_matches('_');
    if trimmed.is_empty() {
        "exercise".to_string()
    } else {
        trimmed.to_string()
    }
}

pub(super) async fn list_strength_exercises(
    State(state): State<AppState>,
    Query(query): Query<ExerciseFilterQuery>,
) -> impl IntoResponse {
    let muscle = match query.muscle.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(raw) => match MuscleGroup::parse(raw) {
            Some(m) => Some(m),
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({ "error": format!("unknown muscle: {raw}") })),
                )
                    .into_response();
            }
        },
        None => None,
    };
    let equipment = match query.equipment.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(raw) => match Equipment::parse(raw) {
            Some(eq) => Some(eq),
            None => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({ "error": format!("unknown equipment: {raw}") })),
                )
                    .into_response();
            }
        },
        None => None,
    };
    match state
        .db
        .list_exercises(query.q.as_deref(), muscle, equipment)
        .await
    {
        Ok(exercises) => (
            StatusCode::OK,
            Json(serde_json::json!({ "exercises": exercises })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

pub(super) async fn create_strength_exercise(
    State(state): State<AppState>,
    Json(req): Json<CreateExerciseRequest>,
) -> impl IntoResponse {
    let slug = slugify_ascii(&req.name);
    let id = gen_hex_id(&format!("custom_{slug}"), 3);
    let bw_multiplier = if req.is_bodyweight {
        if req.bw_multiplier > 0.0 {
            req.bw_multiplier
        } else {
            0.80
        }
    } else {
        0.0
    };
    let default_basis = if req.is_bodyweight {
        LoadBasis::BodyweightAdded
    } else if matches!(req.equipment, Equipment::Dumbbell | Equipment::Kettlebell) {
        LoadBasis::PerHand
    } else {
        LoadBasis::Total
    };
    let load_basis = req.load_basis.unwrap_or(default_basis);
    let setup_cue = req
        .setup_cue
        .unwrap_or_default()
        .trim()
        .chars()
        .take(240)
        .collect();
    let exercise = Exercise {
        id,
        name: req.name.trim().to_string(),
        equipment: req.equipment,
        movement_pattern: req.movement_pattern,
        primary_muscles: req.primary_muscles,
        secondary_muscles: req.secondary_muscles,
        is_bodyweight: req.is_bodyweight,
        bw_multiplier,
        muscular_load_factor: req.muscular_load_factor,
        aliases: req
            .aliases
            .into_iter()
            .map(|a| a.trim().to_ascii_lowercase())
            .filter(|a| !a.is_empty())
            .collect(),
        is_custom: true,
        load_basis,
        setup_cue,
        image_urls: Vec::new(),
    };
    if let Err(msg) = exercise.validate() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": msg })),
        )
            .into_response();
    }
    match state.db.create_exercise(&exercise).await {
        Ok(saved) => (
            StatusCode::CREATED,
            Json(serde_json::json!({ "exercise": saved })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

pub(super) async fn delete_strength_exercise(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match state.db.delete_custom_exercise(&id).await {
        Ok(DeleteExerciseOutcome::Deleted) => (
            StatusCode::OK,
            Json(serde_json::json!({ "deleted": true, "id": id })),
        )
            .into_response(),
        Ok(DeleteExerciseOutcome::NotFound) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "exercise not found" })),
        )
            .into_response(),
        Ok(DeleteExerciseOutcome::NotCustom) => (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "cannot delete built-in exercise" })),
        )
            .into_response(),
        Ok(DeleteExerciseOutcome::InUse) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "exercise is referenced by logged sets" })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

async fn validate_session_references(
    db: &Database,
    input: &StrengthSessionInput,
) -> Result<(), (StatusCode, String)> {
    if let Some(ref raw_id) = input.mi_sport_record_id {
        let trimmed = raw_id.trim();
        if !trimmed.is_empty() {
            let exists = db
                .has_sport_record(trimmed)
                .await
                .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
            if !exists {
                return Err((
                    StatusCode::BAD_REQUEST,
                    format!("linked Mi Fitness workout not found: {trimmed}"),
                ));
            }
        }
    }
    if !input.sets.is_empty() {
        let exercises = db
            .get_exercises_map()
            .await
            .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?;
        for (idx, set) in input.sets.iter().enumerate() {
            if !exercises.contains_key(set.exercise_id.trim()) {
                return Err((
                    StatusCode::BAD_REQUEST,
                    format!("set {idx}: unknown exercise_id '{}'", set.exercise_id),
                ));
            }
        }
    }
    Ok(())
}

fn is_unique_violation(err: &crate::storage::StorageError) -> bool {
    matches!(
        err,
        crate::storage::StorageError::Sqlx(sqlx::Error::Database(db_err))
            if db_err.code().as_deref() == Some("23505")
    )
}

pub(super) async fn list_strength_sessions_api(
    State(state): State<AppState>,
    Query(query): Query<StrengthSessionsQuery>,
) -> impl IntoResponse {
    if let Some(ref d) = query.from
        && NaiveDate::parse_from_str(d, "%Y-%m-%d").is_err()
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "from must be YYYY-MM-DD" })),
        )
            .into_response();
    }
    if let Some(ref d) = query.to
        && NaiveDate::parse_from_str(d, "%Y-%m-%d").is_err()
    {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "to must be YYYY-MM-DD" })),
        )
            .into_response();
    }
    let limit = query.limit.unwrap_or(50).clamp(1, 500);
    let profile = state.db.get_profile().await.unwrap_or_default();
    let exercises = match state.db.get_exercises_map().await {
        Ok(m) => m,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };
    let sessions = match state
        .db
        .list_strength_sessions(query.from.as_deref(), query.to.as_deref(), limit)
        .await
    {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };
    let items: Vec<serde_json::Value> = sessions
        .into_iter()
        .map(|session| {
            let metrics = crate::engine::strength::compute_session_metrics(
                &session,
                &exercises,
                profile.weight_kg,
            );
            serde_json::json!({
                "session": session,
                "metrics": metrics,
            })
        })
        .collect();
    (
        StatusCode::OK,
        Json(serde_json::json!({ "sessions": items })),
    )
        .into_response()
}

pub(super) async fn get_strength_session_api(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    let profile = state.db.get_profile().await.unwrap_or_default();
    let exercises = state.db.get_exercises_map().await.unwrap_or_default();
    match state.db.get_strength_session(&id).await {
        Ok(Some(session)) => {
            let metrics = crate::engine::strength::compute_session_metrics(
                &session,
                &exercises,
                profile.weight_kg,
            );
            (
                StatusCode::OK,
                Json(serde_json::json!({ "session": session, "metrics": metrics })),
            )
                .into_response()
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "session not found" })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

pub(super) async fn create_strength_session_api(
    State(state): State<AppState>,
    Json(input): Json<StrengthSessionInput>,
) -> impl IntoResponse {
    if let Err(msg) = input.validate() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": msg })),
        )
            .into_response();
    }
    if let Err((code, msg)) = validate_session_references(&state.db, &input).await {
        return (code, Json(serde_json::json!({ "error": msg }))).into_response();
    }
    let id = gen_hex_id("str", 6);
    match state.db.create_strength_session(&id, &input).await {
        Ok(session) => {
            let _ = recompute_and_store(&state.db).await;
            let profile = state.db.get_profile().await.unwrap_or_default();
            let exercises = state.db.get_exercises_map().await.unwrap_or_default();
            let metrics = crate::engine::strength::compute_session_metrics(
                &session,
                &exercises,
                profile.weight_kg,
            );
            (
                StatusCode::CREATED,
                Json(serde_json::json!({ "session": session, "metrics": metrics })),
            )
                .into_response()
        }
        Err(ref e) if is_unique_violation(e) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "this Mi Fitness workout is already linked to a strength session" })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

pub(super) async fn update_strength_session_api(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(input): Json<StrengthSessionInput>,
) -> impl IntoResponse {
    if let Err(msg) = input.validate() {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": msg })),
        )
            .into_response();
    }
    if let Err((code, msg)) = validate_session_references(&state.db, &input).await {
        return (code, Json(serde_json::json!({ "error": msg }))).into_response();
    }
    match state.db.update_strength_session(&id, &input).await {
        Ok(Some(session)) => {
            let _ = recompute_and_store(&state.db).await;
            let profile = state.db.get_profile().await.unwrap_or_default();
            let exercises = state.db.get_exercises_map().await.unwrap_or_default();
            let metrics = crate::engine::strength::compute_session_metrics(
                &session,
                &exercises,
                profile.weight_kg,
            );
            (
                StatusCode::OK,
                Json(serde_json::json!({ "session": session, "metrics": metrics })),
            )
                .into_response()
        }
        Ok(None) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "session not found" })),
        )
            .into_response(),
        Err(ref e) if is_unique_violation(e) => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({ "error": "this Mi Fitness workout is already linked to another strength session" })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

pub(super) async fn delete_strength_session_api(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> impl IntoResponse {
    match state.db.delete_strength_session(&id).await {
        Ok(true) => {
            let _ = recompute_and_store(&state.db).await;
            (
                StatusCode::OK,
                Json(serde_json::json!({ "deleted": true, "id": id })),
            )
                .into_response()
        }
        Ok(false) => (
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": "session not found" })),
        )
            .into_response(),
        Err(e) => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": e.to_string() })),
        )
            .into_response(),
    }
}

pub(super) async fn get_strength_analytics(
    State(state): State<AppState>,
    Query(query): Query<StrengthAnalyticsQuery>,
) -> impl IntoResponse {
    let anchor = match query.week.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(raw) => match NaiveDate::parse_from_str(raw, "%Y-%m-%d") {
            Ok(d) => d,
            Err(_) => {
                return (
                    StatusCode::BAD_REQUEST,
                    Json(serde_json::json!({ "error": "week must be YYYY-MM-DD" })),
                )
                    .into_response();
            }
        },
        None => crate::domain::types::LocalDate::today_vietnam().as_naive(),
    };
    let (week_start, week_end) = crate::engine::strength::iso_week_bounds(anchor);
    let week_start_str = week_start.format("%Y-%m-%d").to_string();
    let week_end_str = week_end.format("%Y-%m-%d").to_string();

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
    let exercises = match state.db.get_exercises_map().await {
        Ok(m) => m,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };
    let all_sessions = match state.db.list_strength_sessions(None, None, 500).await {
        Ok(s) => s,
        Err(e) => {
            return (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({ "error": e.to_string() })),
            )
                .into_response();
        }
    };

    let week_sessions: Vec<_> = all_sessions
        .iter()
        .filter(|s| {
            s.date.as_str() >= week_start_str.as_str() && s.date.as_str() <= week_end_str.as_str()
        })
        .cloned()
        .collect();

    let mut muscle_volumes = crate::engine::strength::compute_weekly_muscle_volumes(
        &week_sessions,
        &exercises,
        profile.weight_kg,
    );
    let summaries = state.db.list_daily_summaries(14).await.unwrap_or_default();
    let checkins = state.db.list_daily_checkins(14).await.unwrap_or_default();
    let inbody_scans = state.db.list_inbody_scans().await.unwrap_or_default();
    let recovery_modifier = crate::engine::strength::compute_weekly_recovery_modifier(
        &crate::engine::strength::RecoveryContext {
            summaries: &summaries,
            checkins: &checkins,
            inbody_scans: &inbody_scans,
        },
    );
    crate::engine::strength::apply_personalized_landmarks(&mut muscle_volumes, &recovery_modifier);
    let daily_week = crate::engine::strength::aggregate_daily_strength_loads(
        &week_sessions,
        &exercises,
        profile.weight_kg,
    );
    let weekly_working_sets: u32 = daily_week.values().map(|d| d.working_sets).sum();
    let weekly_tonnage_kg: f64 = daily_week.values().map(|d| d.tonnage_kg).sum();
    let weekly_muscular_load: f64 = daily_week.values().map(|d| d.muscular_load).sum();
    let total_effective_sets: f64 = muscle_volumes.iter().map(|m| m.direct_sets).sum();

    let mut rir_sum = 0.0;
    let mut rir_cnt = 0u32;
    for s in &week_sessions {
        let m = crate::engine::strength::compute_session_metrics(s, &exercises, profile.weight_kg);
        if let Some(avg) = m.avg_rir {
            rir_sum += avg * f64::from(m.working_sets.max(1));
            rir_cnt = rir_cnt.saturating_add(m.working_sets.max(1));
        }
    }
    let avg_rir = if rir_cnt > 0 {
        Some(rir_sum / f64::from(rir_cnt))
    } else {
        None
    };

    let exercise_progress = crate::engine::strength::compute_exercise_progress(
        &all_sessions,
        &exercises,
        profile.weight_kg,
    );
    let previous_by_exercise =
        crate::engine::strength::compute_previous_sets_by_exercise(&all_sessions);
    let weekly_trend = crate::engine::strength::compute_weekly_trend(
        &all_sessions,
        &exercises,
        profile.weight_kg,
        week_start,
        8,
    );
    let week_label = if week_start.month() == week_end.month() {
        format!(
            "{} {}–{}, {}",
            week_start.format("%b"),
            week_start.day(),
            week_end.day(),
            week_end.year()
        )
    } else {
        format!(
            "{} – {}, {}",
            week_start.format("%b %-d"),
            week_end.format("%b %-d"),
            week_end.year()
        )
    };

    (
        StatusCode::OK,
        Json(serde_json::json!({
            "week_start": week_start_str,
            "week_end": week_end_str,
            "week_label": week_label,
            "weekly_totals": {
                "sessions": week_sessions.len(),
                "working_sets": weekly_working_sets,
                "direct_sets": total_effective_sets,
                "tonnage_kg": weekly_tonnage_kg,
                "muscular_load": weekly_muscular_load,
                "avg_rir": avg_rir,
            },
            "muscle_volumes": muscle_volumes,
            "recovery_modifier": recovery_modifier,
            "exercise_progress": exercise_progress,
            "previous_by_exercise": previous_by_exercise,
            "weekly_trend": weekly_trend,
        })),
    )
        .into_response()
}
