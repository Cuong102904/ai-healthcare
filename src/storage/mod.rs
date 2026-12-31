mod labs;

use crate::domain::exercise_catalog::builtin_exercises;
use crate::domain::strength::{
    Equipment, Exercise, LoadBasis, MovementPattern, MuscleGroup, SetType, StrengthSession,
    StrengthSessionInput, StrengthSet,
};
use crate::domain::types::{
    ConfidenceLevel, DailySummary, HrZonesMinutes, InBodyScan, RawRecord, ReadinessStatus,
    RestingHrSource, Sex, SleepOverride, SleepSegment, StepTier, StrainLevel, StrainMethod,
    UserProfile,
};
use crate::xiaomi::auth::XiaomiSession;
use chrono::Utc;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use std::collections::HashMap;
use thiserror::Error;

pub enum DeleteExerciseOutcome {
    Deleted,
    NotFound,
    NotCustom,
    InUse,
}

pub const DEFAULT_DATABASE_URL: &str =
    "postgres://health:health_local_dev@127.0.0.1:5439/ai_healthcare";

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Sqlx(#[from] sqlx::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
}

#[derive(Clone)]
pub struct Database {
    pool: PgPool,
}

impl Database {
    pub async fn connect(database_url: &str) -> Result<Self, StorageError> {
        let pool = PgPoolOptions::new()
            .max_connections(5)
            .connect(database_url)
            .await?;
        let db = Self { pool };
        db.init_schema().await?;
        Ok(db)
    }

    async fn init_schema(&self) -> Result<(), StorageError> {
        for ddl in [
            "CREATE TABLE IF NOT EXISTS user_profile (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                age SMALLINT NOT NULL,
                sex TEXT NOT NULL,
                height_cm DOUBLE PRECISION NOT NULL,
                weight_kg DOUBLE PRECISION NOT NULL,
                resting_hr_baseline DOUBLE PRECISION,
                bmr_kcal DOUBLE PRECISION NOT NULL,
                daily_step_goal INTEGER NOT NULL,
                updated_at TEXT NOT NULL
            )",
            "CREATE TABLE IF NOT EXISTS xiaomi_session (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                user_id TEXT NOT NULL,
                cuser_id TEXT NOT NULL,
                pass_token TEXT NOT NULL,
                ssecurity TEXT NOT NULL,
                service_token TEXT NOT NULL,
                region TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
            "CREATE TABLE IF NOT EXISTS raw_records (
                id TEXT PRIMARY KEY,
                record_type TEXT NOT NULL,
                start_time TEXT NOT NULL,
                end_time TEXT,
                app_origin TEXT NOT NULL,
                payload_json TEXT NOT NULL,
                synced_at TEXT NOT NULL
            )",
            "CREATE INDEX IF NOT EXISTS idx_raw_records_type_start
                ON raw_records(record_type, start_time)",
            "CREATE TABLE IF NOT EXISTS daily_summaries (
                date TEXT PRIMARY KEY,
                total_steps INTEGER NOT NULL,
                step_tier TEXT NOT NULL,
                step_goal_pct DOUBLE PRECISION NOT NULL,
                is_partial_day BOOLEAN NOT NULL,
                active_kcal DOUBLE PRECISION NOT NULL,
                hr_min DOUBLE PRECISION,
                hr_avg DOUBLE PRECISION,
                hr_max DOUBLE PRECISION,
                hr_max_estimated DOUBLE PRECISION NOT NULL,
                hr_resting DOUBLE PRECISION,
                hr_resting_source TEXT NOT NULL,
                hr_covered_minutes DOUBLE PRECISION NOT NULL,
                hr_zones_json TEXT NOT NULL,
                exercise_minutes DOUBLE PRECISION NOT NULL,
                sleep_minutes DOUBLE PRECISION NOT NULL DEFAULT 0.0,
                sleep_deep_minutes DOUBLE PRECISION NOT NULL DEFAULT 0.0,
                sleep_light_minutes DOUBLE PRECISION NOT NULL DEFAULT 0.0,
                sleep_rem_minutes DOUBLE PRECISION NOT NULL DEFAULT 0.0,
                spo2_avg DOUBLE PRECISION,
                spo2_min DOUBLE PRECISION,
                stress_avg DOUBLE PRECISION,
                strain_score DOUBLE PRECISION NOT NULL,
                strain_level TEXT NOT NULL,
                strain_method TEXT NOT NULL,
                is_valid_baseline_day BOOLEAN NOT NULL,
                baseline_days_count INTEGER NOT NULL,
                readiness_status TEXT NOT NULL,
                confidence_level TEXT NOT NULL,
                readiness_reasons_json TEXT NOT NULL,
                computed_at TEXT NOT NULL
            )",
            "ALTER TABLE daily_summaries ADD COLUMN IF NOT EXISTS sleep_detail_json TEXT NOT NULL DEFAULT '{}'",
            "ALTER TABLE daily_summaries ADD COLUMN IF NOT EXISTS strength_detail_json TEXT NOT NULL DEFAULT '{}'",
            "CREATE TABLE IF NOT EXISTS exercises (
                id TEXT PRIMARY KEY,
                name TEXT NOT NULL,
                equipment TEXT NOT NULL,
                movement_pattern TEXT NOT NULL,
                primary_muscles_json TEXT NOT NULL,
                secondary_muscles_json TEXT NOT NULL,
                is_bodyweight BOOLEAN NOT NULL DEFAULT FALSE,
                bw_multiplier DOUBLE PRECISION NOT NULL DEFAULT 0.0,
                muscular_load_factor DOUBLE PRECISION NOT NULL DEFAULT 1.0,
                aliases_json TEXT NOT NULL DEFAULT '[]',
                is_custom BOOLEAN NOT NULL DEFAULT FALSE,
                created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            )",
            "ALTER TABLE exercises ADD COLUMN IF NOT EXISTS load_basis TEXT NOT NULL DEFAULT 'total'",
            "ALTER TABLE exercises ADD COLUMN IF NOT EXISTS setup_cue TEXT NOT NULL DEFAULT ''",
            "ALTER TABLE exercises ADD COLUMN IF NOT EXISTS image_urls_json TEXT NOT NULL DEFAULT '[]'",
            "CREATE TABLE IF NOT EXISTS strength_sessions (
                id TEXT PRIMARY KEY,
                date DATE NOT NULL,
                title TEXT NOT NULL,
                mi_sport_record_id TEXT UNIQUE,
                duration_min INTEGER CHECK (duration_min IS NULL OR (duration_min >= 0 AND duration_min <= 600)),
                session_rpe SMALLINT CHECK (session_rpe IS NULL OR session_rpe BETWEEN 1 AND 10),
                notes TEXT NOT NULL DEFAULT '',
                created_at TIMESTAMPTZ NOT NULL DEFAULT NOW(),
                updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            )",
            "CREATE INDEX IF NOT EXISTS idx_strength_sessions_date
                ON strength_sessions(date DESC)",
            "CREATE TABLE IF NOT EXISTS strength_sets (
                id BIGSERIAL PRIMARY KEY,
                session_id TEXT NOT NULL REFERENCES strength_sessions(id) ON DELETE CASCADE,
                exercise_id TEXT NOT NULL REFERENCES exercises(id) ON DELETE RESTRICT,
                exercise_order INTEGER NOT NULL DEFAULT 0,
                set_order INTEGER NOT NULL DEFAULT 0,
                set_type TEXT NOT NULL CHECK (set_type IN ('warmup', 'working', 'drop', 'failure')),
                weight_kg DOUBLE PRECISION NOT NULL CHECK (weight_kg >= 0 AND weight_kg <= 1000),
                reps INTEGER NOT NULL CHECK (reps >= 0 AND reps <= 500),
                rir SMALLINT CHECK (rir IS NULL OR rir BETWEEN 0 AND 10),
                rest_seconds INTEGER CHECK (rest_seconds IS NULL OR rest_seconds BETWEEN 0 AND 1800),
                completed BOOLEAN NOT NULL DEFAULT TRUE,
                notes TEXT NOT NULL DEFAULT ''
            )",
            "CREATE INDEX IF NOT EXISTS idx_strength_sets_session
                ON strength_sets(session_id, exercise_order, set_order)",
            "CREATE INDEX IF NOT EXISTS idx_strength_sets_exercise
                ON strength_sets(exercise_id)",
            "CREATE TABLE IF NOT EXISTS inbody_scans (
                test_date TEXT PRIMARY KEY,
                payload_json TEXT NOT NULL,
                updated_at TEXT NOT NULL
            )",
            "CREATE TABLE IF NOT EXISTS daily_checkins (
                date DATE PRIMARY KEY,
                fatigue SMALLINT NOT NULL CHECK (fatigue BETWEEN 1 AND 7),
                soreness SMALLINT NOT NULL CHECK (soreness BETWEEN 1 AND 7),
                sleep_quality SMALLINT NOT NULL CHECK (sleep_quality BETWEEN 1 AND 7),
                stress SMALLINT NOT NULL CHECK (stress BETWEEN 1 AND 7),
                session_rpe SMALLINT CHECK (session_rpe BETWEEN 1 AND 10),
                session_duration_min INTEGER CHECK (session_duration_min >= 0),
                energy_intake_kcal DOUBLE PRECISION CHECK (energy_intake_kcal >= 0),
                diet_status TEXT CHECK (diet_status IN ('deficit', 'maintenance', 'surplus')),
                hrv_rmssd DOUBLE PRECISION CHECK (hrv_rmssd > 0),
                updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            )",
            "CREATE TABLE IF NOT EXISTS sleep_overrides (
                date DATE PRIMARY KEY,
                bedtime_ts BIGINT NOT NULL,
                wakeup_ts BIGINT NOT NULL,
                awake_minutes DOUBLE PRECISION NOT NULL DEFAULT 0.0,
                nap_minutes DOUBLE PRECISION NOT NULL DEFAULT 0.0,
                nap_start_ts BIGINT,
                nap_end_ts BIGINT,
                notes TEXT NOT NULL DEFAULT '',
                updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()
            )",
            "ALTER TABLE sleep_overrides ADD COLUMN IF NOT EXISTS nap_minutes DOUBLE PRECISION NOT NULL DEFAULT 0.0",
            "ALTER TABLE sleep_overrides ADD COLUMN IF NOT EXISTS nap_start_ts BIGINT",
            "ALTER TABLE sleep_overrides ADD COLUMN IF NOT EXISTS nap_end_ts BIGINT",
            "CREATE TABLE IF NOT EXISTS lab_observations (
                id TEXT PRIMARY KEY,
                biomarker TEXT NOT NULL,
                value_si DOUBLE PRECISION NOT NULL,
                unit_entered TEXT NOT NULL,
                ref_low_si DOUBLE PRECISION,
                ref_high_si DOUBLE PRECISION,
                collected_at TEXT NOT NULL,
                fasting BOOLEAN,
                draw_period TEXT NOT NULL DEFAULT 'unknown',
                supplements_snapshot_json TEXT NOT NULL DEFAULT '[]',
                notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL
            )",
            "CREATE INDEX IF NOT EXISTS idx_lab_observations_biomarker_date
                ON lab_observations(biomarker, collected_at DESC)",
            "CREATE TABLE IF NOT EXISTS user_supplements (
                code TEXT PRIMARY KEY,
                is_active BOOLEAN NOT NULL DEFAULT FALSE,
                daily_dose DOUBLE PRECISION,
                started_at TEXT,
                updated_at TEXT NOT NULL
            )",
        ] {
            sqlx::query(ddl).execute(&self.pool).await?;
        }
        self.seed_builtin_exercises().await?;
        Ok(())
    }

    async fn seed_builtin_exercises(&self) -> Result<(), StorageError> {
        let catalog = builtin_exercises();
        let catalog_ids: Vec<String> = catalog.iter().map(|e| e.id.clone()).collect();
        let mut tx = self.pool.begin().await?;
        for ex in catalog {
            let primary_json = serde_json::to_string(&ex.primary_muscles)?;
            let secondary_json = serde_json::to_string(&ex.secondary_muscles)?;
            let aliases_json = serde_json::to_string(&ex.aliases)?;
            let image_urls_json = serde_json::to_string(&ex.image_urls)?;
            sqlx::query(
                "INSERT INTO exercises (
                    id, name, equipment, movement_pattern, primary_muscles_json,
                    secondary_muscles_json, is_bodyweight, bw_multiplier,
                    muscular_load_factor, aliases_json, is_custom,
                    load_basis, setup_cue, image_urls_json
                ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, FALSE, $11, $12, $13)
                ON CONFLICT (id) DO UPDATE SET
                    name = EXCLUDED.name,
                    equipment = EXCLUDED.equipment,
                    movement_pattern = EXCLUDED.movement_pattern,
                    primary_muscles_json = EXCLUDED.primary_muscles_json,
                    secondary_muscles_json = EXCLUDED.secondary_muscles_json,
                    is_bodyweight = EXCLUDED.is_bodyweight,
                    bw_multiplier = EXCLUDED.bw_multiplier,
                    muscular_load_factor = EXCLUDED.muscular_load_factor,
                    aliases_json = EXCLUDED.aliases_json,
                    load_basis = EXCLUDED.load_basis,
                    setup_cue = EXCLUDED.setup_cue,
                    image_urls_json = EXCLUDED.image_urls_json
                WHERE exercises.is_custom = FALSE",
            )
            .bind(&ex.id)
            .bind(&ex.name)
            .bind(ex.equipment.as_str())
            .bind(ex.movement_pattern.as_str())
            .bind(&primary_json)
            .bind(&secondary_json)
            .bind(ex.is_bodyweight)
            .bind(ex.bw_multiplier)
            .bind(ex.muscular_load_factor)
            .bind(&aliases_json)
            .bind(ex.load_basis.as_str())
            .bind(&ex.setup_cue)
            .bind(&image_urls_json)
            .execute(&mut *tx)
            .await?;
        }
        sqlx::query(
            "DELETE FROM exercises
             WHERE is_custom = FALSE
               AND id <> ALL($1)
               AND NOT EXISTS (
                   SELECT 1 FROM strength_sets WHERE strength_sets.exercise_id = exercises.id
               )",
        )
        .bind(&catalog_ids)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn get_xiaomi_session(&self) -> Result<Option<XiaomiSession>, StorageError> {
        let row = sqlx::query(
            "SELECT user_id, cuser_id, pass_token, ssecurity, service_token, region, updated_at
             FROM xiaomi_session WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(row.map(|r| XiaomiSession {
            user_id: r.get("user_id"),
            cuser_id: r.get("cuser_id"),
            pass_token: r.get("pass_token"),
            ssecurity: r.get("ssecurity"),
            service_token: r.get("service_token"),
            region: r.get("region"),
            updated_at: r.get("updated_at"),
        }))
    }

    pub async fn upsert_xiaomi_session(&self, session: &XiaomiSession) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO xiaomi_session (id, user_id, cuser_id, pass_token, ssecurity, service_token, region, updated_at)
             VALUES (1, $1, $2, $3, $4, $5, $6, $7)
             ON CONFLICT (id) DO UPDATE SET
                user_id = EXCLUDED.user_id,
                cuser_id = EXCLUDED.cuser_id,
                pass_token = EXCLUDED.pass_token,
                ssecurity = EXCLUDED.ssecurity,
                service_token = EXCLUDED.service_token,
                region = EXCLUDED.region,
                updated_at = EXCLUDED.updated_at",
        )
        .bind(&session.user_id)
        .bind(&session.cuser_id)
        .bind(&session.pass_token)
        .bind(&session.ssecurity)
        .bind(&session.service_token)
        .bind(&session.region)
        .bind(&session.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_xiaomi_session(&self) -> Result<(), StorageError> {
        sqlx::query("DELETE FROM xiaomi_session WHERE id = 1")
            .execute(&self.pool)
            .await?;
        Ok(())
    }

    pub async fn get_profile(&self) -> Result<UserProfile, StorageError> {
        let row = sqlx::query(
            "SELECT age, sex, height_cm, weight_kg, resting_hr_baseline, bmr_kcal, daily_step_goal, updated_at
             FROM user_profile WHERE id = 1",
        )
        .fetch_optional(&self.pool)
        .await?;

        Ok(match row {
            Some(r) => {
                let age: i16 = r.get("age");
                let sex_str: String = r.get("sex");
                let goal: i32 = r.get("daily_step_goal");
                UserProfile {
                    age: u8::try_from(age).unwrap_or(23),
                    sex: Sex::parse(&sex_str),
                    height_cm: r.get("height_cm"),
                    weight_kg: r.get("weight_kg"),
                    resting_hr_baseline: r.get("resting_hr_baseline"),
                    bmr_kcal: r.get("bmr_kcal"),
                    daily_step_goal: u32::try_from(goal).unwrap_or(8000),
                    updated_at: r.get("updated_at"),
                }
            }
            None => UserProfile::default(),
        })
    }

    pub async fn upsert_profile(&self, profile: &UserProfile) -> Result<UserProfile, StorageError> {
        let updated_at = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO user_profile (id, age, sex, height_cm, weight_kg, resting_hr_baseline, bmr_kcal, daily_step_goal, updated_at)
             VALUES (1, $1, $2, $3, $4, $5, $6, $7, $8)
             ON CONFLICT (id) DO UPDATE SET
                age = EXCLUDED.age,
                sex = EXCLUDED.sex,
                height_cm = EXCLUDED.height_cm,
                weight_kg = EXCLUDED.weight_kg,
                resting_hr_baseline = EXCLUDED.resting_hr_baseline,
                bmr_kcal = EXCLUDED.bmr_kcal,
                daily_step_goal = EXCLUDED.daily_step_goal,
                updated_at = EXCLUDED.updated_at",
        )
        .bind(i16::from(profile.age))
        .bind(profile.sex.as_str())
        .bind(profile.height_cm)
        .bind(profile.weight_kg)
        .bind(profile.resting_hr_baseline)
        .bind(profile.bmr_kcal)
        .bind(i32::try_from(profile.daily_step_goal).unwrap_or(8000))
        .bind(&updated_at)
        .execute(&self.pool)
        .await?;

        let mut saved = profile.clone();
        saved.updated_at = updated_at;
        Ok(saved)
    }

    pub async fn upsert_raw_records(&self, records: &[RawRecord]) -> Result<usize, StorageError> {
        if records.is_empty() {
            return Ok(0);
        }
        let mut tx = self.pool.begin().await?;
        let now = Utc::now().to_rfc3339();
        for r in records {
            sqlx::query(
                "INSERT INTO raw_records (id, record_type, start_time, end_time, app_origin, payload_json, synced_at)
                 VALUES ($1, $2, $3, $4, $5, $6, $7)
                 ON CONFLICT (id) DO UPDATE SET
                    record_type = EXCLUDED.record_type,
                    start_time = EXCLUDED.start_time,
                    end_time = EXCLUDED.end_time,
                    app_origin = EXCLUDED.app_origin,
                    payload_json = EXCLUDED.payload_json,
                    synced_at = EXCLUDED.synced_at",
            )
            .bind(&r.id)
            .bind(&r.record_type)
            .bind(&r.start_time)
            .bind(&r.end_time)
            .bind(&r.app_origin)
            .bind(&r.payload_json)
            .bind(&now)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(records.len())
    }

    pub async fn list_all_raw_records(&self) -> Result<Vec<RawRecord>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, record_type, start_time, end_time, app_origin, payload_json
             FROM raw_records ORDER BY start_time ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| RawRecord {
                id: r.get("id"),
                record_type: r.get("record_type"),
                start_time: r.get("start_time"),
                end_time: r.get("end_time"),
                app_origin: r.get("app_origin"),
                payload_json: r.get("payload_json"),
            })
            .collect())
    }

    pub async fn upsert_daily_summary(&self, summary: &DailySummary) -> Result<(), StorageError> {
        let sleep_detail = serde_json::json!({
            "awake_minutes": summary.sleep_awake_minutes,
            "awake_count": summary.sleep_awake_count,
            "breath_quality": summary.sleep_breath_quality,
            "bedtime": summary.sleep_bedtime,
            "wakeup": summary.sleep_wakeup,
            "segments": summary.sleep_segments,
            "regularity": summary.sleep_regularity,
            "score": summary.sleep_score,
            "is_override": summary.sleep_is_override,
            "nap_minutes": summary.sleep_nap_minutes,
            "nap_start": summary.sleep_nap_start,
            "nap_end": summary.sleep_nap_end,
        });
        let strength_detail = serde_json::json!({
            "muscular_load": summary.muscular_load,
            "muscular_au": summary.muscular_au,
            "combined_strain_score": summary.combined_strain_score,
            "combined_strain_level": summary.combined_strain_level,
            "strength_tonnage_kg": summary.strength_tonnage_kg,
            "strength_sets": summary.strength_sets,
        });
        sqlx::query(
            "INSERT INTO daily_summaries (
                date, total_steps, step_tier, step_goal_pct, is_partial_day,
                active_kcal, hr_min, hr_avg, hr_max, hr_max_estimated,
                hr_resting, hr_resting_source, hr_covered_minutes, hr_zones_json,
                exercise_minutes, sleep_minutes, sleep_deep_minutes, sleep_light_minutes,
                sleep_rem_minutes, spo2_avg, spo2_min, stress_avg,
                strain_score, strain_level, strain_method,
                is_valid_baseline_day, baseline_days_count, readiness_status,
                confidence_level, readiness_reasons_json, computed_at,
                sleep_detail_json, strength_detail_json
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                $13, $14, $15, $16, $17, $18, $19, $20, $21, $22,
                $23, $24, $25, $26, $27, $28, $29, $30, $31, $32, $33
            )
            ON CONFLICT (date) DO UPDATE SET
                total_steps = EXCLUDED.total_steps,
                step_tier = EXCLUDED.step_tier,
                step_goal_pct = EXCLUDED.step_goal_pct,
                is_partial_day = EXCLUDED.is_partial_day,
                active_kcal = EXCLUDED.active_kcal,
                hr_min = EXCLUDED.hr_min,
                hr_avg = EXCLUDED.hr_avg,
                hr_max = EXCLUDED.hr_max,
                hr_max_estimated = EXCLUDED.hr_max_estimated,
                hr_resting = EXCLUDED.hr_resting,
                hr_resting_source = EXCLUDED.hr_resting_source,
                hr_covered_minutes = EXCLUDED.hr_covered_minutes,
                hr_zones_json = EXCLUDED.hr_zones_json,
                exercise_minutes = EXCLUDED.exercise_minutes,
                sleep_minutes = EXCLUDED.sleep_minutes,
                sleep_deep_minutes = EXCLUDED.sleep_deep_minutes,
                sleep_light_minutes = EXCLUDED.sleep_light_minutes,
                sleep_rem_minutes = EXCLUDED.sleep_rem_minutes,
                spo2_avg = EXCLUDED.spo2_avg,
                spo2_min = EXCLUDED.spo2_min,
                stress_avg = EXCLUDED.stress_avg,
                strain_score = EXCLUDED.strain_score,
                strain_level = EXCLUDED.strain_level,
                strain_method = EXCLUDED.strain_method,
                is_valid_baseline_day = EXCLUDED.is_valid_baseline_day,
                baseline_days_count = EXCLUDED.baseline_days_count,
                readiness_status = EXCLUDED.readiness_status,
                confidence_level = EXCLUDED.confidence_level,
                readiness_reasons_json = EXCLUDED.readiness_reasons_json,
                computed_at = EXCLUDED.computed_at,
                sleep_detail_json = EXCLUDED.sleep_detail_json,
                strength_detail_json = EXCLUDED.strength_detail_json",
        )
        .bind(&summary.date)
        .bind(i32::try_from(summary.total_steps).unwrap_or(i32::MAX))
        .bind(serde_json::to_string(&summary.step_tier)?)
        .bind(summary.step_goal_pct)
        .bind(summary.is_partial_day)
        .bind(summary.active_kcal)
        .bind(summary.hr_min)
        .bind(summary.hr_avg)
        .bind(summary.hr_max)
        .bind(summary.hr_max_estimated)
        .bind(summary.hr_resting)
        .bind(serde_json::to_string(&summary.hr_resting_source)?)
        .bind(summary.hr_covered_minutes)
        .bind(serde_json::to_string(&summary.hr_zones)?)
        .bind(summary.exercise_minutes)
        .bind(summary.sleep_minutes)
        .bind(summary.sleep_deep_minutes)
        .bind(summary.sleep_light_minutes)
        .bind(summary.sleep_rem_minutes)
        .bind(summary.spo2_avg)
        .bind(summary.spo2_min)
        .bind(summary.stress_avg)
        .bind(summary.strain_score)
        .bind(serde_json::to_string(&summary.strain_level)?)
        .bind(serde_json::to_string(&summary.strain_method)?)
        .bind(summary.is_valid_baseline_day)
        .bind(i32::try_from(summary.baseline_days_count).unwrap_or(0))
        .bind(serde_json::to_string(&summary.readiness_status)?)
        .bind(serde_json::to_string(&summary.confidence_level)?)
        .bind(serde_json::to_string(&summary.readiness_reasons)?)
        .bind(&summary.computed_at)
        .bind(sleep_detail.to_string())
        .bind(strength_detail.to_string())
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_daily_summaries(
        &self,
        limit: usize,
    ) -> Result<Vec<DailySummary>, StorageError> {
        let rows = sqlx::query(
            "SELECT date, total_steps, step_tier, step_goal_pct, is_partial_day,
                    active_kcal, hr_min, hr_avg, hr_max, hr_max_estimated,
                    hr_resting, hr_resting_source, hr_covered_minutes, hr_zones_json,
                    exercise_minutes, sleep_minutes, sleep_deep_minutes, sleep_light_minutes,
                    sleep_rem_minutes, spo2_avg, spo2_min, stress_avg,
                    strain_score, strain_level, strain_method,
                    is_valid_baseline_day, baseline_days_count, readiness_status,
                    confidence_level, readiness_reasons_json, computed_at,
                    sleep_detail_json, strength_detail_json
             FROM daily_summaries ORDER BY date DESC LIMIT $1",
        )
        .bind(limit as i64)
        .fetch_all(&self.pool)
        .await?;

        let mut summaries = Vec::with_capacity(rows.len());
        for r in rows {
            let total_steps: i32 = r.get("total_steps");
            let baseline_days: i32 = r.get("baseline_days_count");
            let step_tier: String = r.get("step_tier");
            let hr_resting_source: String = r.get("hr_resting_source");
            let hr_zones_json: String = r.get("hr_zones_json");
            let strain_level: String = r.get("strain_level");
            let strain_method: String = r.get("strain_method");
            let readiness_status: String = r.get("readiness_status");
            let confidence_level: String = r.get("confidence_level");
            let readiness_reasons_json: String = r.get("readiness_reasons_json");
            let sleep_detail_json: String = r.get("sleep_detail_json");
            let sleep_detail: serde_json::Value =
                serde_json::from_str(&sleep_detail_json).unwrap_or_default();
            let sleep_awake_minutes = sleep_detail
                .get("awake_minutes")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let sleep_awake_count = sleep_detail
                .get("awake_count")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as u32;
            let sleep_breath_quality = sleep_detail
                .get("breath_quality")
                .and_then(serde_json::Value::as_u64)
                .map(|v| v as u32);
            let sleep_bedtime = sleep_detail
                .get("bedtime")
                .and_then(serde_json::Value::as_i64);
            let sleep_wakeup = sleep_detail
                .get("wakeup")
                .and_then(serde_json::Value::as_i64);
            let sleep_segments: Vec<SleepSegment> = sleep_detail
                .get("segments")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or_default();
            let sleep_regularity: Option<crate::domain::types::SleepRegularity> = sleep_detail
                .get("regularity")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok());
            let sleep_score: Option<crate::domain::types::SleepScoreBreakdown> = sleep_detail
                .get("score")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok());
            let sleep_is_override = sleep_detail
                .get("is_override")
                .and_then(serde_json::Value::as_bool)
                .unwrap_or(false);
            let sleep_nap_minutes = sleep_detail
                .get("nap_minutes")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let sleep_nap_start = sleep_detail
                .get("nap_start")
                .and_then(serde_json::Value::as_i64);
            let sleep_nap_end = sleep_detail
                .get("nap_end")
                .and_then(serde_json::Value::as_i64);

            let strain_level_val = serde_json::from_str::<StrainLevel>(&strain_level)?;
            let strength_detail_json: String = r.get("strength_detail_json");
            let strength_detail: serde_json::Value =
                serde_json::from_str(&strength_detail_json).unwrap_or_default();
            let muscular_load = strength_detail
                .get("muscular_load")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let muscular_au = strength_detail
                .get("muscular_au")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let raw_strain_score: f64 = r.get("strain_score");
            let combined_strain_score = strength_detail
                .get("combined_strain_score")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(raw_strain_score);
            let combined_strain_level: StrainLevel = strength_detail
                .get("combined_strain_level")
                .cloned()
                .and_then(|v| serde_json::from_value(v).ok())
                .unwrap_or(strain_level_val);
            let strength_tonnage_kg = strength_detail
                .get("strength_tonnage_kg")
                .and_then(serde_json::Value::as_f64)
                .unwrap_or(0.0);
            let strength_sets = strength_detail
                .get("strength_sets")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0) as u32;

            summaries.push(DailySummary {
                date: r.get("date"),
                total_steps: u32::try_from(total_steps).unwrap_or(0),
                step_tier: serde_json::from_str::<StepTier>(&step_tier)?,
                step_goal_pct: r.get("step_goal_pct"),
                is_partial_day: r.get("is_partial_day"),
                active_kcal: r.get("active_kcal"),
                hr_min: r.get("hr_min"),
                hr_avg: r.get("hr_avg"),
                hr_max: r.get("hr_max"),
                hr_max_estimated: r.get("hr_max_estimated"),
                hr_resting: r.get("hr_resting"),
                hr_resting_source: serde_json::from_str::<RestingHrSource>(&hr_resting_source)?,
                hr_covered_minutes: r.get("hr_covered_minutes"),
                hr_zones: serde_json::from_str::<HrZonesMinutes>(&hr_zones_json)?,
                exercise_minutes: r.get("exercise_minutes"),
                sleep_minutes: r.get("sleep_minutes"),
                sleep_deep_minutes: r.get("sleep_deep_minutes"),
                sleep_light_minutes: r.get("sleep_light_minutes"),
                sleep_rem_minutes: r.get("sleep_rem_minutes"),
                sleep_awake_minutes,
                sleep_awake_count,
                sleep_breath_quality,
                sleep_bedtime,
                sleep_wakeup,
                sleep_segments,
                sleep_regularity,
                sleep_score,
                sleep_is_override,
                sleep_nap_minutes,
                sleep_nap_start,
                sleep_nap_end,
                spo2_avg: r.get("spo2_avg"),
                spo2_min: r.get("spo2_min"),
                stress_avg: r.get("stress_avg"),
                strain_score: raw_strain_score,
                strain_level: strain_level_val,
                strain_method: serde_json::from_str::<StrainMethod>(&strain_method)?,
                muscular_load,
                muscular_au,
                combined_strain_score,
                combined_strain_level,
                strength_tonnage_kg,
                strength_sets,
                is_valid_baseline_day: r.get("is_valid_baseline_day"),
                baseline_days_count: u32::try_from(baseline_days).unwrap_or(0),
                readiness_status: serde_json::from_str::<ReadinessStatus>(&readiness_status)?,
                confidence_level: serde_json::from_str::<ConfidenceLevel>(&confidence_level)?,
                readiness_reasons: serde_json::from_str::<Vec<String>>(&readiness_reasons_json)?,
                computed_at: r.get("computed_at"),
            });
        }
        Ok(summaries)
    }

    pub async fn upsert_sleep_override(&self, ov: &SleepOverride) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO sleep_overrides (date, bedtime_ts, wakeup_ts, awake_minutes, nap_minutes, nap_start_ts, nap_end_ts, notes, updated_at)
             VALUES ($1::DATE, $2, $3, $4, $5, $6, $7, $8, NOW())
             ON CONFLICT (date) DO UPDATE SET
                bedtime_ts = EXCLUDED.bedtime_ts,
                wakeup_ts = EXCLUDED.wakeup_ts,
                awake_minutes = EXCLUDED.awake_minutes,
                nap_minutes = EXCLUDED.nap_minutes,
                nap_start_ts = EXCLUDED.nap_start_ts,
                nap_end_ts = EXCLUDED.nap_end_ts,
                notes = EXCLUDED.notes,
                updated_at = NOW()",
        )
        .bind(&ov.date)
        .bind(ov.bedtime_ts)
        .bind(ov.wakeup_ts)
        .bind(ov.awake_minutes)
        .bind(ov.nap_minutes)
        .bind(ov.nap_start_ts)
        .bind(ov.nap_end_ts)
        .bind(&ov.notes)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn delete_sleep_override(&self, date: &str) -> Result<bool, StorageError> {
        let res = sqlx::query("DELETE FROM sleep_overrides WHERE date = $1::DATE")
            .bind(date)
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list_sleep_overrides(&self) -> Result<Vec<SleepOverride>, StorageError> {
        let rows = sqlx::query(
            "SELECT TO_CHAR(date, 'YYYY-MM-DD') AS date, bedtime_ts, wakeup_ts, awake_minutes, nap_minutes, nap_start_ts, nap_end_ts, notes
             FROM sleep_overrides ORDER BY date ASC",
        )
        .fetch_all(&self.pool)
        .await?;

        Ok(rows
            .into_iter()
            .map(|r| SleepOverride {
                date: r.get("date"),
                bedtime_ts: r.get("bedtime_ts"),
                wakeup_ts: r.get("wakeup_ts"),
                awake_minutes: r.get("awake_minutes"),
                nap_minutes: r.get("nap_minutes"),
                nap_start_ts: r.get("nap_start_ts"),
                nap_end_ts: r.get("nap_end_ts"),
                notes: r.get("notes"),
            })
            .collect())
    }

    pub async fn upsert_inbody_scan(&self, scan: &InBodyScan) -> Result<(), StorageError> {
        let payload = serde_json::to_string(scan)?;
        let now = Utc::now().to_rfc3339();
        sqlx::query(
            "INSERT INTO inbody_scans (test_date, payload_json, updated_at)
             VALUES ($1, $2, $3)
             ON CONFLICT (test_date) DO UPDATE SET
                payload_json = EXCLUDED.payload_json,
                updated_at = EXCLUDED.updated_at",
        )
        .bind(&scan.test_date)
        .bind(&payload)
        .bind(&now)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_inbody_scans(&self) -> Result<Vec<InBodyScan>, StorageError> {
        let rows =
            sqlx::query("SELECT payload_json FROM inbody_scans ORDER BY test_date DESC LIMIT 30")
                .fetch_all(&self.pool)
                .await?;
        let mut scans = Vec::with_capacity(rows.len());
        for r in rows {
            let raw: String = r.get("payload_json");
            scans.push(serde_json::from_str::<InBodyScan>(&raw)?);
        }
        Ok(scans)
    }

    pub async fn upsert_daily_checkin(
        &self,
        checkin: &crate::domain::types::DailyCheckin,
    ) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO daily_checkins (
                date, fatigue, soreness, sleep_quality, stress,
                session_rpe, session_duration_min, energy_intake_kcal,
                diet_status, hrv_rmssd, updated_at
            ) VALUES ($1::DATE, $2, $3, $4, $5, $6, $7, $8, $9, $10, NOW())
            ON CONFLICT (date) DO UPDATE SET
                fatigue = EXCLUDED.fatigue,
                soreness = EXCLUDED.soreness,
                sleep_quality = EXCLUDED.sleep_quality,
                stress = EXCLUDED.stress,
                session_rpe = EXCLUDED.session_rpe,
                session_duration_min = EXCLUDED.session_duration_min,
                energy_intake_kcal = EXCLUDED.energy_intake_kcal,
                diet_status = EXCLUDED.diet_status,
                hrv_rmssd = EXCLUDED.hrv_rmssd,
                updated_at = NOW()",
        )
        .bind(&checkin.date)
        .bind(i16::from(checkin.fatigue))
        .bind(i16::from(checkin.soreness))
        .bind(i16::from(checkin.sleep_quality))
        .bind(i16::from(checkin.stress))
        .bind(checkin.session_rpe.map(i16::from))
        .bind(
            checkin
                .session_duration_min
                .and_then(|v| i32::try_from(v).ok()),
        )
        .bind(checkin.energy_intake_kcal)
        .bind(checkin.diet_status.map(|d| d.as_str()))
        .bind(checkin.hrv_rmssd)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    pub async fn list_daily_checkins(
        &self,
        days: i64,
    ) -> Result<Vec<crate::domain::types::DailyCheckin>, StorageError> {
        let rows = sqlx::query(
            "SELECT date::TEXT AS date_str, fatigue, soreness, sleep_quality, stress,
                    session_rpe, session_duration_min, energy_intake_kcal,
                    diet_status, hrv_rmssd
             FROM daily_checkins
             ORDER BY date DESC
             LIMIT $1",
        )
        .bind(days.clamp(1, 365))
        .fetch_all(&self.pool)
        .await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let fatigue: i16 = r.get("fatigue");
            let soreness: i16 = r.get("soreness");
            let sleep_quality: i16 = r.get("sleep_quality");
            let stress: i16 = r.get("stress");
            let session_rpe: Option<i16> = r.get("session_rpe");
            let session_duration_min: Option<i32> = r.get("session_duration_min");
            let diet_raw: Option<String> = r.get("diet_status");
            out.push(crate::domain::types::DailyCheckin {
                date: r.get("date_str"),
                fatigue: u8::try_from(fatigue).unwrap_or(1),
                soreness: u8::try_from(soreness).unwrap_or(1),
                sleep_quality: u8::try_from(sleep_quality).unwrap_or(1),
                stress: u8::try_from(stress).unwrap_or(1),
                session_rpe: session_rpe.and_then(|v| u8::try_from(v).ok()),
                session_duration_min: session_duration_min.and_then(|v| u32::try_from(v).ok()),
                energy_intake_kcal: r.get("energy_intake_kcal"),
                diet_status: crate::domain::types::DietStatus::parse_opt(diet_raw.as_deref()),
                hrv_rmssd: r.get("hrv_rmssd"),
            });
        }
        out.reverse();
        Ok(out)
    }

    pub async fn list_workout_records(&self, limit: i64) -> Result<Vec<String>, StorageError> {
        let rows = sqlx::query(
            "SELECT payload_json
             FROM raw_records
             WHERE record_type = 'mi_sport_record'
             ORDER BY start_time DESC
             LIMIT $1",
        )
        .bind(limit.clamp(1, 200))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows.into_iter().map(|r| r.get("payload_json")).collect())
    }

    pub async fn list_workout_records_with_ids(
        &self,
        limit: i64,
    ) -> Result<Vec<(String, String)>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, payload_json
             FROM raw_records
             WHERE record_type = 'mi_sport_record'
             ORDER BY start_time DESC
             LIMIT $1",
        )
        .bind(limit.clamp(1, 200))
        .fetch_all(&self.pool)
        .await?;
        Ok(rows
            .into_iter()
            .map(|r| (r.get("id"), r.get("payload_json")))
            .collect())
    }

    pub async fn has_sport_record(&self, id: &str) -> Result<bool, StorageError> {
        let exists = sqlx::query_scalar::<_, bool>(
            "SELECT EXISTS(SELECT 1 FROM raw_records WHERE id = $1 AND record_type = 'mi_sport_record')",
        )
        .bind(id)
        .fetch_one(&self.pool)
        .await?;
        Ok(exists)
    }

    fn exercise_from_row(r: &sqlx::postgres::PgRow) -> Result<Exercise, StorageError> {
        let equip_str: String = r.get("equipment");
        let pattern_str: String = r.get("movement_pattern");
        let primary_json: String = r.get("primary_muscles_json");
        let secondary_json: String = r.get("secondary_muscles_json");
        let aliases_json: String = r.get("aliases_json");
        let load_basis_str: String = r.get("load_basis");
        let image_urls_json: String = r.get("image_urls_json");
        Ok(Exercise {
            id: r.get("id"),
            name: r.get("name"),
            equipment: Equipment::parse(&equip_str).unwrap_or(Equipment::Other),
            movement_pattern: MovementPattern::parse(&pattern_str)
                .unwrap_or(MovementPattern::Isolation),
            primary_muscles: serde_json::from_str(&primary_json)?,
            secondary_muscles: serde_json::from_str(&secondary_json)?,
            is_bodyweight: r.get("is_bodyweight"),
            bw_multiplier: r.get("bw_multiplier"),
            muscular_load_factor: r.get("muscular_load_factor"),
            aliases: serde_json::from_str(&aliases_json).unwrap_or_default(),
            is_custom: r.get("is_custom"),
            load_basis: LoadBasis::parse(&load_basis_str),
            setup_cue: r.get("setup_cue"),
            image_urls: serde_json::from_str(&image_urls_json).unwrap_or_default(),
        })
    }

    pub async fn list_exercises(
        &self,
        query: Option<&str>,
        muscle: Option<MuscleGroup>,
        equipment: Option<Equipment>,
    ) -> Result<Vec<Exercise>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, name, equipment, movement_pattern, primary_muscles_json,
                    secondary_muscles_json, is_bodyweight, bw_multiplier,
                    muscular_load_factor, aliases_json, is_custom,
                    load_basis, setup_cue, image_urls_json
             FROM exercises
             ORDER BY is_custom DESC, name ASC",
        )
        .fetch_all(&self.pool)
        .await?;
        let needle = query
            .map(|q| q.trim().to_ascii_lowercase())
            .filter(|q| !q.is_empty());
        let mut out = Vec::with_capacity(rows.len());
        for r in &rows {
            let ex = Self::exercise_from_row(r)?;
            if let Some(eq) = equipment
                && ex.equipment != eq
            {
                continue;
            }
            if let Some(m) = muscle
                && !ex.primary_muscles.contains(&m)
                && !ex.secondary_muscles.contains(&m)
            {
                continue;
            }
            if let Some(ref q) = needle {
                let name_hit = ex.name.to_ascii_lowercase().contains(q);
                let alias_hit = ex
                    .aliases
                    .iter()
                    .any(|a| a.to_ascii_lowercase().contains(q));
                let muscle_hit = ex
                    .primary_muscles
                    .iter()
                    .chain(ex.secondary_muscles.iter())
                    .any(|m| {
                        m.as_str().contains(q) || m.display_name().to_ascii_lowercase().contains(q)
                    });
                if !name_hit && !alias_hit && !muscle_hit {
                    continue;
                }
            }
            out.push(ex);
        }
        Ok(out)
    }

    pub async fn get_exercises_map(&self) -> Result<HashMap<String, Exercise>, StorageError> {
        let list = self.list_exercises(None, None, None).await?;
        Ok(list.into_iter().map(|e| (e.id.clone(), e)).collect())
    }

    pub async fn create_exercise(&self, ex: &Exercise) -> Result<Exercise, StorageError> {
        let primary_json = serde_json::to_string(&ex.primary_muscles)?;
        let secondary_json = serde_json::to_string(&ex.secondary_muscles)?;
        let aliases_json = serde_json::to_string(&ex.aliases)?;
        let image_urls_json = serde_json::to_string(&ex.image_urls)?;
        sqlx::query(
            "INSERT INTO exercises (
                id, name, equipment, movement_pattern, primary_muscles_json,
                secondary_muscles_json, is_bodyweight, bw_multiplier,
                muscular_load_factor, aliases_json, is_custom,
                load_basis, setup_cue, image_urls_json
            ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, TRUE, $11, $12, $13)",
        )
        .bind(&ex.id)
        .bind(ex.name.trim())
        .bind(ex.equipment.as_str())
        .bind(ex.movement_pattern.as_str())
        .bind(&primary_json)
        .bind(&secondary_json)
        .bind(ex.is_bodyweight)
        .bind(ex.bw_multiplier)
        .bind(ex.muscular_load_factor)
        .bind(&aliases_json)
        .bind(ex.load_basis.as_str())
        .bind(ex.setup_cue.trim())
        .bind(&image_urls_json)
        .execute(&self.pool)
        .await?;
        let mut saved = ex.clone();
        saved.name = ex.name.trim().to_string();
        saved.setup_cue = ex.setup_cue.trim().to_string();
        saved.is_custom = true;
        Ok(saved)
    }

    pub async fn delete_custom_exercise(
        &self,
        id: &str,
    ) -> Result<DeleteExerciseOutcome, StorageError> {
        let row = sqlx::query("SELECT is_custom FROM exercises WHERE id = $1")
            .bind(id)
            .fetch_optional(&self.pool)
            .await?;
        let Some(row) = row else {
            return Ok(DeleteExerciseOutcome::NotFound);
        };
        let is_custom: bool = row.get("is_custom");
        if !is_custom {
            return Ok(DeleteExerciseOutcome::NotCustom);
        }
        let in_use: bool =
            sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM strength_sets WHERE exercise_id = $1)")
                .bind(id)
                .fetch_one(&self.pool)
                .await?;
        if in_use {
            return Ok(DeleteExerciseOutcome::InUse);
        }
        sqlx::query("DELETE FROM exercises WHERE id = $1 AND is_custom = TRUE")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(DeleteExerciseOutcome::Deleted)
    }

    async fn load_sets_for_sessions(
        &self,
        session_ids: &[String],
    ) -> Result<HashMap<String, Vec<StrengthSet>>, StorageError> {
        let mut by_session: HashMap<String, Vec<StrengthSet>> = HashMap::new();
        if session_ids.is_empty() {
            return Ok(by_session);
        }
        let rows = sqlx::query(
            "SELECT id, session_id, exercise_id, exercise_order, set_order, set_type,
                    weight_kg, reps, rir, rest_seconds, completed, notes
             FROM strength_sets
             WHERE session_id = ANY($1)
             ORDER BY exercise_order ASC, set_order ASC, id ASC",
        )
        .bind(session_ids)
        .fetch_all(&self.pool)
        .await?;
        for r in rows {
            let st_str: String = r.get("set_type");
            let rir: Option<i16> = r.get("rir");
            let rest: Option<i32> = r.get("rest_seconds");
            let exercise_order: i32 = r.get("exercise_order");
            let set_order: i32 = r.get("set_order");
            let reps: i32 = r.get("reps");
            let session_id: String = r.get("session_id");
            by_session
                .entry(session_id.clone())
                .or_default()
                .push(StrengthSet {
                    id: r.get("id"),
                    session_id,
                    exercise_id: r.get("exercise_id"),
                    exercise_order: u32::try_from(exercise_order).unwrap_or(0),
                    set_order: u32::try_from(set_order).unwrap_or(0),
                    set_type: SetType::parse(&st_str).unwrap_or(SetType::Working),
                    weight_kg: r.get("weight_kg"),
                    reps: u32::try_from(reps).unwrap_or(0),
                    rir: rir.and_then(|v| u8::try_from(v).ok()),
                    rest_seconds: rest.and_then(|v| u32::try_from(v).ok()),
                    completed: r.get("completed"),
                    notes: r.get("notes"),
                });
        }
        Ok(by_session)
    }

    pub async fn list_strength_sessions(
        &self,
        from: Option<&str>,
        to: Option<&str>,
        limit: i64,
    ) -> Result<Vec<StrengthSession>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, date::TEXT AS date_str, title, mi_sport_record_id,
                    duration_min, session_rpe, notes, updated_at::TEXT AS updated_at_str
             FROM strength_sessions
             WHERE ($1::TEXT IS NULL OR date >= $1::DATE)
               AND ($2::TEXT IS NULL OR date <= $2::DATE)
             ORDER BY date DESC, updated_at DESC
             LIMIT $3",
        )
        .bind(from)
        .bind(to)
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await?;
        let ids: Vec<String> = rows.iter().map(|r| r.get("id")).collect();
        let mut sets_map = self.load_sets_for_sessions(&ids).await?;
        let mut out = Vec::with_capacity(rows.len());
        for r in rows {
            let id: String = r.get("id");
            let dur: Option<i32> = r.get("duration_min");
            let rpe: Option<i16> = r.get("session_rpe");
            out.push(StrengthSession {
                sets: sets_map.remove(&id).unwrap_or_default(),
                id,
                date: r.get("date_str"),
                title: r.get("title"),
                mi_sport_record_id: r.get("mi_sport_record_id"),
                duration_min: dur.and_then(|v| u32::try_from(v).ok()),
                session_rpe: rpe.and_then(|v| u8::try_from(v).ok()),
                notes: r.get("notes"),
                updated_at: r.get("updated_at_str"),
            });
        }
        Ok(out)
    }

    pub async fn get_strength_session(
        &self,
        id: &str,
    ) -> Result<Option<StrengthSession>, StorageError> {
        let row = sqlx::query(
            "SELECT id, date::TEXT AS date_str, title, mi_sport_record_id,
                    duration_min, session_rpe, notes, updated_at::TEXT AS updated_at_str
             FROM strength_sessions
             WHERE id = $1",
        )
        .bind(id)
        .fetch_optional(&self.pool)
        .await?;
        let Some(r) = row else {
            return Ok(None);
        };
        let ids = vec![id.to_string()];
        let mut sets_map = self.load_sets_for_sessions(&ids).await?;
        let dur: Option<i32> = r.get("duration_min");
        let rpe: Option<i16> = r.get("session_rpe");
        Ok(Some(StrengthSession {
            sets: sets_map.remove(id).unwrap_or_default(),
            id: r.get("id"),
            date: r.get("date_str"),
            title: r.get("title"),
            mi_sport_record_id: r.get("mi_sport_record_id"),
            duration_min: dur.and_then(|v| u32::try_from(v).ok()),
            session_rpe: rpe.and_then(|v| u8::try_from(v).ok()),
            notes: r.get("notes"),
            updated_at: r.get("updated_at_str"),
        }))
    }

    pub async fn create_strength_session(
        &self,
        id: &str,
        input: &StrengthSessionInput,
    ) -> Result<StrengthSession, StorageError> {
        let mut tx = self.pool.begin().await?;
        let mi_id = input
            .mi_sport_record_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        sqlx::query(
            "INSERT INTO strength_sessions (
                id, date, title, mi_sport_record_id, duration_min, session_rpe, notes, updated_at
            ) VALUES ($1, $2::DATE, $3, $4, $5, $6, $7, NOW())",
        )
        .bind(id)
        .bind(&input.date)
        .bind(input.title.trim())
        .bind(mi_id)
        .bind(input.duration_min.and_then(|v| i32::try_from(v).ok()))
        .bind(input.session_rpe.map(i16::from))
        .bind(input.notes.trim())
        .execute(&mut *tx)
        .await?;
        for set in &input.sets {
            sqlx::query(
                "INSERT INTO strength_sets (
                    session_id, exercise_id, exercise_order, set_order, set_type,
                    weight_kg, reps, rir, rest_seconds, completed, notes
                ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
            )
            .bind(id)
            .bind(set.exercise_id.trim())
            .bind(i32::try_from(set.exercise_order).unwrap_or(0))
            .bind(i32::try_from(set.set_order).unwrap_or(0))
            .bind(set.set_type.as_str())
            .bind(set.weight_kg)
            .bind(i32::try_from(set.reps).unwrap_or(0))
            .bind(set.rir.map(i16::from))
            .bind(set.rest_seconds.and_then(|v| i32::try_from(v).ok()))
            .bind(set.completed)
            .bind(set.notes.trim())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        self.get_strength_session(id)
            .await?
            .ok_or_else(|| StorageError::Sqlx(sqlx::Error::RowNotFound))
    }

    pub async fn update_strength_session(
        &self,
        id: &str,
        input: &StrengthSessionInput,
    ) -> Result<Option<StrengthSession>, StorageError> {
        let mut tx = self.pool.begin().await?;
        let mi_id = input
            .mi_sport_record_id
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty());
        let updated = sqlx::query(
            "UPDATE strength_sessions
             SET date = $2::DATE,
                 title = $3,
                 mi_sport_record_id = $4,
                 duration_min = $5,
                 session_rpe = $6,
                 notes = $7,
                 updated_at = NOW()
             WHERE id = $1",
        )
        .bind(id)
        .bind(&input.date)
        .bind(input.title.trim())
        .bind(mi_id)
        .bind(input.duration_min.and_then(|v| i32::try_from(v).ok()))
        .bind(input.session_rpe.map(i16::from))
        .bind(input.notes.trim())
        .execute(&mut *tx)
        .await?;
        if updated.rows_affected() == 0 {
            tx.rollback().await?;
            return Ok(None);
        }
        sqlx::query("DELETE FROM strength_sets WHERE session_id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await?;
        for set in &input.sets {
            sqlx::query(
                "INSERT INTO strength_sets (
                    session_id, exercise_id, exercise_order, set_order, set_type,
                    weight_kg, reps, rir, rest_seconds, completed, notes
                ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)",
            )
            .bind(id)
            .bind(set.exercise_id.trim())
            .bind(i32::try_from(set.exercise_order).unwrap_or(0))
            .bind(i32::try_from(set.set_order).unwrap_or(0))
            .bind(set.set_type.as_str())
            .bind(set.weight_kg)
            .bind(i32::try_from(set.reps).unwrap_or(0))
            .bind(set.rir.map(i16::from))
            .bind(set.rest_seconds.and_then(|v| i32::try_from(v).ok()))
            .bind(set.completed)
            .bind(set.notes.trim())
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        self.get_strength_session(id).await
    }

    pub async fn delete_strength_session(&self, id: &str) -> Result<bool, StorageError> {
        let res = sqlx::query("DELETE FROM strength_sessions WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }
}
