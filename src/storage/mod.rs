use crate::domain::types::{
    ConfidenceLevel, DailySummary, HrZonesMinutes, RawRecord, ReadinessStatus, RestingHrSource,
    Sex, StepTier, StrainLevel, StrainMethod, UserProfile,
};
use crate::xiaomi::auth::XiaomiSession;
use chrono::Utc;
use rusqlite::{Connection, OptionalExtension, params};
use std::path::Path;
use std::sync::Mutex;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("serialization error: {0}")]
    Serde(#[from] serde_json::Error),
    #[error("lock poisoned")]
    LockPoisoned,
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

pub struct Database {
    conn: Mutex<Connection>,
}

impl Database {
    pub fn open(path: &Path) -> Result<Self, StorageError> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let conn = Connection::open(path)?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self, StorageError> {
        let conn = Connection::open_in_memory()?;
        let db = Self {
            conn: Mutex::new(conn),
        };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute_batch(
            "CREATE TABLE IF NOT EXISTS user_profile (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                age INTEGER NOT NULL,
                sex TEXT NOT NULL,
                height_cm REAL NOT NULL,
                weight_kg REAL NOT NULL,
                resting_hr_baseline REAL,
                bmr_kcal REAL NOT NULL,
                daily_step_goal INTEGER NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS xiaomi_session (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                user_id TEXT NOT NULL,
                cuser_id TEXT NOT NULL,
                pass_token TEXT NOT NULL,
                ssecurity TEXT NOT NULL,
                service_token TEXT NOT NULL,
                region TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );

            CREATE TABLE IF NOT EXISTS raw_records (
                id TEXT PRIMARY KEY,
                record_type TEXT NOT NULL,
                start_time TEXT NOT NULL,
                end_time TEXT,
                app_origin TEXT NOT NULL,
                payload_json TEXT NOT NULL,
                synced_at TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_raw_records_type_start
                ON raw_records(record_type, start_time);

            CREATE TABLE IF NOT EXISTS daily_summaries (
                date TEXT PRIMARY KEY,
                total_steps INTEGER NOT NULL,
                step_tier TEXT NOT NULL,
                step_goal_pct REAL NOT NULL,
                is_partial_day INTEGER NOT NULL,
                active_kcal REAL NOT NULL,
                hr_min REAL,
                hr_avg REAL,
                hr_max REAL,
                hr_max_estimated REAL NOT NULL,
                hr_resting REAL,
                hr_resting_source TEXT NOT NULL,
                hr_covered_minutes REAL NOT NULL,
                hr_zones_json TEXT NOT NULL,
                exercise_minutes REAL NOT NULL,
                sleep_minutes REAL NOT NULL DEFAULT 0.0,
                sleep_deep_minutes REAL NOT NULL DEFAULT 0.0,
                sleep_light_minutes REAL NOT NULL DEFAULT 0.0,
                sleep_rem_minutes REAL NOT NULL DEFAULT 0.0,
                spo2_avg REAL,
                spo2_min REAL,
                stress_avg REAL,
                strain_score REAL NOT NULL,
                strain_level TEXT NOT NULL,
                strain_method TEXT NOT NULL,
                is_valid_baseline_day INTEGER NOT NULL,
                baseline_days_count INTEGER NOT NULL,
                readiness_status TEXT NOT NULL,
                confidence_level TEXT NOT NULL,
                readiness_reasons_json TEXT NOT NULL,
                computed_at TEXT NOT NULL
            );",
        )?;

        for alter in [
            "ALTER TABLE daily_summaries ADD COLUMN sleep_minutes REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE daily_summaries ADD COLUMN sleep_deep_minutes REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE daily_summaries ADD COLUMN sleep_light_minutes REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE daily_summaries ADD COLUMN sleep_rem_minutes REAL NOT NULL DEFAULT 0.0",
            "ALTER TABLE daily_summaries ADD COLUMN spo2_avg REAL",
            "ALTER TABLE daily_summaries ADD COLUMN spo2_min REAL",
            "ALTER TABLE daily_summaries ADD COLUMN stress_avg REAL",
        ] {
            let _ = conn.execute(alter, []);
        }
        Ok(())
    }

    pub fn get_xiaomi_session(&self) -> Result<Option<XiaomiSession>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT user_id, cuser_id, pass_token, ssecurity, service_token, region, updated_at
                 FROM xiaomi_session WHERE id = 1",
                [],
                |r| {
                    Ok(XiaomiSession {
                        user_id: r.get(0)?,
                        cuser_id: r.get(1)?,
                        pass_token: r.get(2)?,
                        ssecurity: r.get(3)?,
                        service_token: r.get(4)?,
                        region: r.get(5)?,
                        updated_at: r.get(6)?,
                    })
                },
            )
            .optional()?;
        Ok(row)
    }

    pub fn upsert_xiaomi_session(&self, session: &XiaomiSession) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO xiaomi_session (id, user_id, cuser_id, pass_token, ssecurity, service_token, region, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET
                user_id = excluded.user_id,
                cuser_id = excluded.cuser_id,
                pass_token = excluded.pass_token,
                ssecurity = excluded.ssecurity,
                service_token = excluded.service_token,
                region = excluded.region,
                updated_at = excluded.updated_at",
            params![
                session.user_id,
                session.cuser_id,
                session.pass_token,
                session.ssecurity,
                session.service_token,
                session.region,
                session.updated_at,
            ],
        )?;
        Ok(())
    }

    pub fn delete_xiaomi_session(&self) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute("DELETE FROM xiaomi_session WHERE id = 1", [])?;
        Ok(())
    }

    pub fn get_profile(&self) -> Result<UserProfile, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let row = conn
            .query_row(
                "SELECT age, sex, height_cm, weight_kg, resting_hr_baseline, bmr_kcal, daily_step_goal, updated_at
                 FROM user_profile WHERE id = 1",
                [],
                |r| {
                    Ok(UserProfile {
                        age: r.get(0)?,
                        sex: Sex::parse(&r.get::<_, String>(1)?),
                        height_cm: r.get(2)?,
                        weight_kg: r.get(3)?,
                        resting_hr_baseline: r.get(4)?,
                        bmr_kcal: r.get(5)?,
                        daily_step_goal: r.get(6)?,
                        updated_at: r.get(7)?,
                    })
                },
            )
            .optional()?;

        Ok(row.unwrap_or_default())
    }

    pub fn upsert_profile(&self, profile: &UserProfile) -> Result<UserProfile, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let updated_at = Utc::now().to_rfc3339();
        conn.execute(
            "INSERT INTO user_profile (id, age, sex, height_cm, weight_kg, resting_hr_baseline, bmr_kcal, daily_step_goal, updated_at)
             VALUES (1, ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT(id) DO UPDATE SET
                age = excluded.age,
                sex = excluded.sex,
                height_cm = excluded.height_cm,
                weight_kg = excluded.weight_kg,
                resting_hr_baseline = excluded.resting_hr_baseline,
                bmr_kcal = excluded.bmr_kcal,
                daily_step_goal = excluded.daily_step_goal,
                updated_at = excluded.updated_at",
            params![
                profile.age,
                profile.sex.as_str(),
                profile.height_cm,
                profile.weight_kg,
                profile.resting_hr_baseline,
                profile.bmr_kcal,
                profile.daily_step_goal,
                updated_at,
            ],
        )?;
        let mut saved = profile.clone();
        saved.updated_at = updated_at;
        Ok(saved)
    }

    pub fn upsert_raw_records(&self, records: &[RawRecord]) -> Result<usize, StorageError> {
        let mut conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let tx = conn.transaction()?;
        let now = Utc::now().to_rfc3339();
        {
            let mut stmt = tx.prepare(
                "INSERT INTO raw_records (id, record_type, start_time, end_time, app_origin, payload_json, synced_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET
                    record_type = excluded.record_type,
                    start_time = excluded.start_time,
                    end_time = excluded.end_time,
                    app_origin = excluded.app_origin,
                    payload_json = excluded.payload_json,
                    synced_at = excluded.synced_at",
            )?;
            for r in records {
                stmt.execute(params![
                    r.id,
                    r.record_type,
                    r.start_time,
                    r.end_time,
                    r.app_origin,
                    r.payload_json,
                    now,
                ])?;
            }
        }
        tx.commit()?;
        Ok(records.len())
    }

    pub fn list_all_raw_records(&self) -> Result<Vec<RawRecord>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT id, record_type, start_time, end_time, app_origin, payload_json
             FROM raw_records ORDER BY start_time ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            Ok(RawRecord {
                id: r.get(0)?,
                record_type: r.get(1)?,
                start_time: r.get(2)?,
                end_time: r.get(3)?,
                app_origin: r.get(4)?,
                payload_json: r.get(5)?,
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub fn count_raw_records(&self) -> Result<usize, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let count: i64 = conn.query_row("SELECT COUNT(*) FROM raw_records", [], |r| r.get(0))?;
        Ok(usize::try_from(count).unwrap_or(0))
    }

    pub fn upsert_daily_summary(&self, summary: &DailySummary) -> Result<(), StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        conn.execute(
            "INSERT INTO daily_summaries (
                date, total_steps, step_tier, step_goal_pct, is_partial_day,
                active_kcal, hr_min, hr_avg, hr_max, hr_max_estimated,
                hr_resting, hr_resting_source, hr_covered_minutes, hr_zones_json,
                exercise_minutes, sleep_minutes, sleep_deep_minutes, sleep_light_minutes,
                sleep_rem_minutes, spo2_avg, spo2_min, stress_avg,
                strain_score, strain_level, strain_method,
                is_valid_baseline_day, baseline_days_count, readiness_status,
                confidence_level, readiness_reasons_json, computed_at
            ) VALUES (
                ?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12,
                ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20, ?21, ?22,
                ?23, ?24, ?25, ?26, ?27, ?28, ?29, ?30, ?31
            )
            ON CONFLICT(date) DO UPDATE SET
                total_steps = excluded.total_steps,
                step_tier = excluded.step_tier,
                step_goal_pct = excluded.step_goal_pct,
                is_partial_day = excluded.is_partial_day,
                active_kcal = excluded.active_kcal,
                hr_min = excluded.hr_min,
                hr_avg = excluded.hr_avg,
                hr_max = excluded.hr_max,
                hr_max_estimated = excluded.hr_max_estimated,
                hr_resting = excluded.hr_resting,
                hr_resting_source = excluded.hr_resting_source,
                hr_covered_minutes = excluded.hr_covered_minutes,
                hr_zones_json = excluded.hr_zones_json,
                exercise_minutes = excluded.exercise_minutes,
                sleep_minutes = excluded.sleep_minutes,
                sleep_deep_minutes = excluded.sleep_deep_minutes,
                sleep_light_minutes = excluded.sleep_light_minutes,
                sleep_rem_minutes = excluded.sleep_rem_minutes,
                spo2_avg = excluded.spo2_avg,
                spo2_min = excluded.spo2_min,
                stress_avg = excluded.stress_avg,
                strain_score = excluded.strain_score,
                strain_level = excluded.strain_level,
                strain_method = excluded.strain_method,
                is_valid_baseline_day = excluded.is_valid_baseline_day,
                baseline_days_count = excluded.baseline_days_count,
                readiness_status = excluded.readiness_status,
                confidence_level = excluded.confidence_level,
                readiness_reasons_json = excluded.readiness_reasons_json,
                computed_at = excluded.computed_at",
            params![
                summary.date,
                summary.total_steps,
                serde_json::to_string(&summary.step_tier)?,
                summary.step_goal_pct,
                i32::from(summary.is_partial_day),
                summary.active_kcal,
                summary.hr_min,
                summary.hr_avg,
                summary.hr_max,
                summary.hr_max_estimated,
                summary.hr_resting,
                serde_json::to_string(&summary.hr_resting_source)?,
                summary.hr_covered_minutes,
                serde_json::to_string(&summary.hr_zones)?,
                summary.exercise_minutes,
                summary.sleep_minutes,
                summary.sleep_deep_minutes,
                summary.sleep_light_minutes,
                summary.sleep_rem_minutes,
                summary.spo2_avg,
                summary.spo2_min,
                summary.stress_avg,
                summary.strain_score,
                serde_json::to_string(&summary.strain_level)?,
                serde_json::to_string(&summary.strain_method)?,
                i32::from(summary.is_valid_baseline_day),
                summary.baseline_days_count,
                serde_json::to_string(&summary.readiness_status)?,
                serde_json::to_string(&summary.confidence_level)?,
                serde_json::to_string(&summary.readiness_reasons)?,
                summary.computed_at,
            ],
        )?;
        Ok(())
    }

    pub fn list_daily_summaries(&self, limit: usize) -> Result<Vec<DailySummary>, StorageError> {
        let conn = self.conn.lock().map_err(|_| StorageError::LockPoisoned)?;
        let mut stmt = conn.prepare(
            "SELECT date, total_steps, step_tier, step_goal_pct, is_partial_day,
                    active_kcal, hr_min, hr_avg, hr_max, hr_max_estimated,
                    hr_resting, hr_resting_source, hr_covered_minutes, hr_zones_json,
                    exercise_minutes, sleep_minutes, sleep_deep_minutes, sleep_light_minutes,
                    sleep_rem_minutes, spo2_avg, spo2_min, stress_avg,
                    strain_score, strain_level, strain_method,
                    is_valid_baseline_day, baseline_days_count, readiness_status,
                    confidence_level, readiness_reasons_json, computed_at
             FROM daily_summaries ORDER BY date DESC LIMIT ?1",
        )?;
        let rows = stmt.query_map(params![limit as i64], |r| {
            Ok((
                r.get::<_, String>(0)?,
                r.get::<_, u32>(1)?,
                r.get::<_, String>(2)?,
                r.get::<_, f64>(3)?,
                r.get::<_, i32>(4)?,
                r.get::<_, f64>(5)?,
                r.get::<_, Option<f64>>(6)?,
                r.get::<_, Option<f64>>(7)?,
                r.get::<_, Option<f64>>(8)?,
                r.get::<_, f64>(9)?,
                r.get::<_, Option<f64>>(10)?,
                r.get::<_, String>(11)?,
                r.get::<_, f64>(12)?,
                r.get::<_, String>(13)?,
                r.get::<_, f64>(14)?,
                r.get::<_, f64>(15)?,
                r.get::<_, f64>(16)?,
                r.get::<_, f64>(17)?,
                r.get::<_, f64>(18)?,
                r.get::<_, Option<f64>>(19)?,
                r.get::<_, Option<f64>>(20)?,
                r.get::<_, Option<f64>>(21)?,
                r.get::<_, f64>(22)?,
                r.get::<_, String>(23)?,
                r.get::<_, String>(24)?,
                r.get::<_, i32>(25)?,
                r.get::<_, u32>(26)?,
                r.get::<_, String>(27)?,
                r.get::<_, String>(28)?,
                r.get::<_, String>(29)?,
                r.get::<_, String>(30)?,
            ))
        })?;

        let mut summaries = Vec::new();
        for row in rows {
            let r = row?;
            summaries.push(DailySummary {
                date: r.0,
                total_steps: r.1,
                step_tier: serde_json::from_str::<StepTier>(&r.2)?,
                step_goal_pct: r.3,
                is_partial_day: r.4 != 0,
                active_kcal: r.5,
                hr_min: r.6,
                hr_avg: r.7,
                hr_max: r.8,
                hr_max_estimated: r.9,
                hr_resting: r.10,
                hr_resting_source: serde_json::from_str::<RestingHrSource>(&r.11)?,
                hr_covered_minutes: r.12,
                hr_zones: serde_json::from_str::<HrZonesMinutes>(&r.13)?,
                exercise_minutes: r.14,
                sleep_minutes: r.15,
                sleep_deep_minutes: r.16,
                sleep_light_minutes: r.17,
                sleep_rem_minutes: r.18,
                spo2_avg: r.19,
                spo2_min: r.20,
                stress_avg: r.21,
                strain_score: r.22,
                strain_level: serde_json::from_str::<StrainLevel>(&r.23)?,
                strain_method: serde_json::from_str::<StrainMethod>(&r.24)?,
                is_valid_baseline_day: r.25 != 0,
                baseline_days_count: r.26,
                readiness_status: serde_json::from_str::<ReadinessStatus>(&r.27)?,
                confidence_level: serde_json::from_str::<ConfidenceLevel>(&r.28)?,
                readiness_reasons: serde_json::from_str::<Vec<String>>(&r.29)?,
                computed_at: r.30,
            });
        }
        Ok(summaries)
    }
}
