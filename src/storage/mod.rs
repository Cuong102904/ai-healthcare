use crate::domain::types::{
    ConfidenceLevel, DailySummary, HrZonesMinutes, InBodyScan, RawRecord, ReadinessStatus,
    RestingHrSource, Sex, SleepSegment, StepTier, StrainLevel, StrainMethod, UserProfile,
};
use crate::xiaomi::auth::XiaomiSession;
use chrono::Utc;
use sqlx::postgres::PgPoolOptions;
use sqlx::{PgPool, Row};
use thiserror::Error;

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
        ] {
            sqlx::query(ddl).execute(&self.pool).await?;
        }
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
                confidence_level, readiness_reasons_json, computed_at, sleep_detail_json
            ) VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12,
                $13, $14, $15, $16, $17, $18, $19, $20, $21, $22,
                $23, $24, $25, $26, $27, $28, $29, $30, $31, $32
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
                sleep_detail_json = EXCLUDED.sleep_detail_json",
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
                    confidence_level, readiness_reasons_json, computed_at, sleep_detail_json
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
                spo2_avg: r.get("spo2_avg"),
                spo2_min: r.get("spo2_min"),
                stress_avg: r.get("stress_avg"),
                strain_score: r.get("strain_score"),
                strain_level: serde_json::from_str::<StrainLevel>(&strain_level)?,
                strain_method: serde_json::from_str::<StrainMethod>(&strain_method)?,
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
}
