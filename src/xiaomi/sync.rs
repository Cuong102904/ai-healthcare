use crate::domain::types::{LocalDate, RawRecord};
use crate::engine::recompute_all_days;
use crate::storage::{Database, StorageError};
use crate::xiaomi::auth::{XiaomiAuthError, XiaomiSession, refresh_with_pass_token};
use crate::xiaomi::crypto::{CryptoError, decrypt_response, gen_nonce, sign_encrypted_params};
use chrono::{DateTime, Utc};
use reqwest::Client;
use serde::Serialize;
use serde_json::Value;
use std::collections::BTreeMap;
use thiserror::Error;

const CLOUD_KEYS: &[&str] = &[
    "steps",
    "calories",
    "heart_rate",
    "single_heart_rate",
    "resting_heart_rate",
    "sleep",
    "watch_night_sleep",
    "watch_daytime_sleep",
    "spo2",
    "single_spo2",
    "watch_spo2",
    "stress",
    "single_stress",
    "watch_stress",
    "weight",
    "pai",
    "vo2_max",
];

#[derive(Debug, Error)]
pub enum XiaomiSyncError {
    #[error("not logged in to Xiaomi Cloud")]
    NotLoggedIn,
    #[error("auth error: {0}")]
    Auth(#[from] XiaomiAuthError),
    #[error("crypto error: {0}")]
    Crypto(#[from] CryptoError),
    #[error("http error: {0}")]
    Http(#[from] reqwest::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
    #[error("storage error: {0}")]
    Storage(#[from] StorageError),
}

#[derive(Debug, Serialize)]
pub struct XiaomiSyncReport {
    pub records_synced: usize,
    pub days_recomputed: usize,
    pub keys_fetched: Vec<String>,
}

fn host_for_region(region: &str) -> String {
    match region.to_lowercase().as_str() {
        "cn" | "" => "https://hlth.io.mi.com".to_string(),
        other => format!("https://{other}.hlth.io.mi.com"),
    }
}

async fn signed_get(
    client: &Client,
    session: &XiaomiSession,
    path: &str,
    data_json: &str,
) -> Result<(u16, Value), XiaomiSyncError> {
    let nonce = gen_nonce();
    let mut params = BTreeMap::new();
    params.insert("data".to_string(), data_json.to_string());
    let signed = sign_encrypted_params("GET", path, &params, &nonce, &session.ssecurity)?;

    let host = host_for_region(&session.region);
    let url = format!("{host}{path}");
    let cookie = format!(
        "cUserId={}; serviceToken={}; locale=en_US",
        session.cuser_id, session.service_token
    );

    let resp = client
        .get(&url)
        .header("Cookie", cookie)
        .query(&signed)
        .send()
        .await?;
    let status = resp.status().as_u16();
    let body = resp.text().await?;
    if status != 200 {
        return Ok((status, Value::Null));
    }
    let plain = decrypt_response(&body, &nonce, &session.ssecurity)?;
    let parsed: Value = serde_json::from_str(&plain)?;
    Ok((status, parsed))
}

fn unix_secs_to_rfc3339(secs: i64) -> String {
    DateTime::<Utc>::from_timestamp(secs, 0)
        .unwrap_or_else(Utc::now)
        .to_rfc3339()
}

pub async fn sync_xiaomi_cloud(
    db: &Database,
    days: i64,
) -> Result<XiaomiSyncReport, XiaomiSyncError> {
    let mut session = db
        .get_xiaomi_session()
        .await?
        .ok_or(XiaomiSyncError::NotLoggedIn)?;

    let client = Client::new();
    let now_secs = Utc::now().timestamp();
    let start_secs = now_secs - days.clamp(1, 180) * 86_400;

    let mut all_records = Vec::new();
    let mut keys_fetched = Vec::new();

    for &key in CLOUD_KEYS {
        let mut next_key = String::new();
        let mut pages = 0;
        let mut key_count = 0;

        loop {
            pages += 1;
            if pages > 40 {
                break;
            }
            let data_payload = serde_json::json!({
                "key": key,
                "start_time": start_secs,
                "end_time": now_secs,
                "reverse": false,
                "next_key": next_key,
            })
            .to_string();

            let (mut status, mut body) = signed_get(
                &client,
                &session,
                "/app/v1/data/get_fitness_data_by_time",
                &data_payload,
            )
            .await?;

            if status == 401 || body.get("code").and_then(Value::as_i64) == Some(2) {
                session = refresh_with_pass_token(&session).await?;
                db.upsert_xiaomi_session(&session).await?;
                let retried = signed_get(
                    &client,
                    &session,
                    "/app/v1/data/get_fitness_data_by_time",
                    &data_payload,
                )
                .await?;
                status = retried.0;
                body = retried.1;
            }

            if status != 200 || body.get("code").and_then(Value::as_i64).unwrap_or(-1) != 0 {
                break;
            }

            let list = body
                .get("result")
                .and_then(|r| r.get("data_list"))
                .and_then(Value::as_array);

            if let Some(items) = list {
                for item in items {
                    let ts = item.get("time").and_then(Value::as_i64).unwrap_or(0);
                    let sid = item.get("sid").and_then(Value::as_str).unwrap_or("xiaomi");
                    let id = format!("mi:{key}:{sid}:{ts}");
                    let val = item.get("value").cloned().unwrap_or(Value::Null);
                    let payload_json = match val {
                        Value::String(s) => s,
                        other => other.to_string(),
                    };
                    all_records.push(RawRecord {
                        id,
                        record_type: format!("mi_{key}"),
                        start_time: unix_secs_to_rfc3339(ts),
                        end_time: None,
                        app_origin: format!("xiaomi_cloud:{sid}"),
                        payload_json,
                    });
                    key_count += 1;
                }
            }

            let has_more = body
                .get("result")
                .and_then(|r| r.get("has_more"))
                .and_then(Value::as_bool)
                .unwrap_or(false);
            let cursor = body
                .get("result")
                .and_then(|r| r.get("next_key"))
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_string();

            if !has_more || cursor.is_empty() || cursor == next_key {
                break;
            }
            next_key = cursor;
        }

        if key_count > 0 {
            keys_fetched.push(format!("{key}:{key_count}"));
        }
    }

    let mut sport_next_key = String::new();
    let mut sport_pages = 0;
    let mut sport_count = 0;
    loop {
        sport_pages += 1;
        if sport_pages > 20 {
            break;
        }
        let nk_val = if sport_next_key.is_empty() {
            Value::Null
        } else {
            Value::String(sport_next_key.clone())
        };
        let data_payload = serde_json::json!({
            "start_time": start_secs,
            "end_time": now_secs,
            "next_key": nk_val,
            "limit": 50,
            "reverse": true,
        })
        .to_string();

        let (mut status, mut body) = signed_get(
            &client,
            &session,
            "/app/v1/data/get_sport_records_by_time",
            &data_payload,
        )
        .await?;

        if status == 401 || body.get("code").and_then(Value::as_i64) == Some(2) {
            session = refresh_with_pass_token(&session).await?;
            db.upsert_xiaomi_session(&session).await?;
            let retried = signed_get(
                &client,
                &session,
                "/app/v1/data/get_sport_records_by_time",
                &data_payload,
            )
            .await?;
            status = retried.0;
            body = retried.1;
        }

        if status != 200 || body.get("code").and_then(Value::as_i64).unwrap_or(-1) != 0 {
            break;
        }

        let list = body
            .get("result")
            .and_then(|r| {
                r.get("sport_records")
                    .or_else(|| r.get("list"))
                    .or_else(|| r.get("data_list"))
            })
            .and_then(Value::as_array);

        if let Some(items) = list {
            for item in items {
                let ts = item
                    .get("time")
                    .or_else(|| item.get("start_time"))
                    .and_then(Value::as_i64)
                    .unwrap_or(0);
                let sid = item.get("sid").and_then(Value::as_str).unwrap_or("xiaomi");
                let key_id = item.get("key").and_then(Value::as_str).unwrap_or("sport");
                let id = format!("mi:sport:{key_id}:{sid}:{ts}");
                let end_ts = item.get("end_time").and_then(Value::as_i64);
                all_records.push(RawRecord {
                    id,
                    record_type: "mi_sport_record".to_string(),
                    start_time: unix_secs_to_rfc3339(ts),
                    end_time: end_ts.map(unix_secs_to_rfc3339),
                    app_origin: format!("xiaomi_cloud:{sid}"),
                    payload_json: item.to_string(),
                });
                sport_count += 1;
            }
        }

        let has_more = body
            .get("result")
            .and_then(|r| r.get("has_more"))
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let cursor = body
            .get("result")
            .and_then(|r| r.get("next_key"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();

        if !has_more || cursor.is_empty() || cursor == sport_next_key {
            break;
        }
        sport_next_key = cursor;
    }
    if sport_count > 0 {
        keys_fetched.push(format!("sport_record:{sport_count}"));
    }

    let records_synced = db.upsert_raw_records(&all_records).await?;
    let days_recomputed = recompute_and_store(db).await?;

    Ok(XiaomiSyncReport {
        records_synced,
        days_recomputed,
        keys_fetched,
    })
}

pub async fn recompute_and_store(db: &Database) -> Result<usize, StorageError> {
    let all_records = db.list_all_raw_records().await?;
    let profile = db.get_profile().await?;
    let mut summaries = recompute_all_days(&all_records, &profile, LocalDate::today_vietnam());
    let exercises = db.get_exercises_map().await?;
    let sessions = db.list_strength_sessions(None, None, 500).await?;
    let daily_strength = crate::engine::strength::aggregate_daily_strength_loads(
        &sessions,
        &exercises,
        profile.weight_kg,
    );
    crate::engine::apply_strength_loads_to_summaries(&mut summaries, &daily_strength);
    let sleep_overrides = db.list_sleep_overrides().await?;
    crate::engine::apply_sleep_overrides(&mut summaries, &sleep_overrides);
    for s in &summaries {
        db.upsert_daily_summary(s).await?;
    }
    Ok(summaries.len())
}
