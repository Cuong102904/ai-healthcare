use crate::domain::labs::{
    BiomarkerCode, DrawPeriod, LabObservation, SupplementCode, SupplementSnapshotItem, UnitSystem,
    UserSupplement,
};
use crate::storage::{Database, StorageError};
use sqlx::Row;

impl Database {
    pub async fn list_lab_observations(&self) -> Result<Vec<LabObservation>, StorageError> {
        let rows = sqlx::query(
            "SELECT id, biomarker, value_si, unit_entered, ref_low_si, ref_high_si,
                    collected_at, fasting, draw_period, supplements_snapshot_json, notes, created_at
             FROM lab_observations
             ORDER BY collected_at DESC, created_at DESC",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut out = Vec::with_capacity(rows.len());
        for row in rows {
            let code_str: String = row.try_get("biomarker")?;
            let Some(biomarker) = BiomarkerCode::from_code(&code_str) else {
                continue;
            };
            let unit_str: String = row.try_get("unit_entered")?;
            let unit_entered = if unit_str == "us" {
                UnitSystem::Us
            } else {
                UnitSystem::Si
            };
            let period_str: String = row.try_get("draw_period")?;
            let snap_json: String = row.try_get("supplements_snapshot_json")?;
            let supplements_snapshot: Vec<SupplementSnapshotItem> =
                serde_json::from_str(&snap_json).unwrap_or_default();

            out.push(LabObservation {
                id: row.try_get("id")?,
                biomarker,
                value_si: row.try_get("value_si")?,
                unit_entered,
                ref_low_si: row.try_get("ref_low_si")?,
                ref_high_si: row.try_get("ref_high_si")?,
                collected_at: row.try_get("collected_at")?,
                fasting: row.try_get("fasting")?,
                draw_period: DrawPeriod::from_str_or_unknown(&period_str),
                supplements_snapshot,
                notes: row.try_get("notes")?,
                created_at: row.try_get("created_at")?,
            });
        }
        Ok(out)
    }

    pub async fn insert_lab_observations(
        &self,
        observations: &[LabObservation],
    ) -> Result<(), StorageError> {
        let mut tx = self.pool.begin().await?;
        for obs in observations {
            let unit_str = match obs.unit_entered {
                UnitSystem::Si => "si",
                UnitSystem::Us => "us",
            };
            let snap_json = serde_json::to_string(&obs.supplements_snapshot)?;
            sqlx::query(
                "INSERT INTO lab_observations (
                    id, biomarker, value_si, unit_entered, ref_low_si, ref_high_si,
                    collected_at, fasting, draw_period, supplements_snapshot_json, notes, created_at
                ) VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)",
            )
            .bind(&obs.id)
            .bind(obs.biomarker.as_str())
            .bind(obs.value_si)
            .bind(unit_str)
            .bind(obs.ref_low_si)
            .bind(obs.ref_high_si)
            .bind(&obs.collected_at)
            .bind(obs.fasting)
            .bind(obs.draw_period.as_str())
            .bind(&snap_json)
            .bind(&obs.notes)
            .bind(&obs.created_at)
            .execute(&mut *tx)
            .await?;
        }
        tx.commit().await?;
        Ok(())
    }

    pub async fn delete_lab_observation(&self, id: &str) -> Result<bool, StorageError> {
        let res = sqlx::query("DELETE FROM lab_observations WHERE id = $1")
            .bind(id)
            .execute(&self.pool)
            .await?;
        Ok(res.rows_affected() > 0)
    }

    pub async fn list_user_supplements(&self) -> Result<Vec<UserSupplement>, StorageError> {
        let rows = sqlx::query(
            "SELECT code, is_active, daily_dose, started_at, updated_at
             FROM user_supplements",
        )
        .fetch_all(&self.pool)
        .await?;

        let mut map = std::collections::HashMap::new();
        for row in rows {
            let code_str: String = row.try_get("code")?;
            if let Some(code) = SupplementCode::from_code(&code_str) {
                map.insert(
                    code,
                    UserSupplement {
                        code,
                        is_active: row.try_get("is_active")?,
                        daily_dose: row.try_get("daily_dose")?,
                        started_at: row.try_get("started_at")?,
                        updated_at: row.try_get("updated_at")?,
                    },
                );
            }
        }

        let mut out = Vec::with_capacity(SupplementCode::ALL.len());
        for code in SupplementCode::ALL {
            if let Some(existing) = map.remove(&code) {
                out.push(existing);
            } else {
                out.push(UserSupplement {
                    code,
                    is_active: false,
                    daily_dose: None,
                    started_at: None,
                    updated_at: String::new(),
                });
            }
        }
        Ok(out)
    }

    pub async fn upsert_user_supplement(&self, sup: &UserSupplement) -> Result<(), StorageError> {
        sqlx::query(
            "INSERT INTO user_supplements (code, is_active, daily_dose, started_at, updated_at)
             VALUES ($1, $2, $3, $4, $5)
             ON CONFLICT (code) DO UPDATE SET
                is_active = EXCLUDED.is_active,
                daily_dose = EXCLUDED.daily_dose,
                started_at = EXCLUDED.started_at,
                updated_at = EXCLUDED.updated_at",
        )
        .bind(sup.code.as_str())
        .bind(sup.is_active)
        .bind(sup.daily_dose)
        .bind(&sup.started_at)
        .bind(&sup.updated_at)
        .execute(&self.pool)
        .await?;
        Ok(())
    }
}
