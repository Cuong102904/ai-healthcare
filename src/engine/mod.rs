pub mod labs;
pub mod strength;

use crate::domain::types::{
    ConfidenceLevel, DailySummary, DeduplicatedHrStream, EnergyPayload, HrSample, HrZonesMinutes,
    Kilocalories, LocalDate, RawRecord, ReadinessStatus, RestingHrSource, Sex, SleepOverride,
    SleepRegularity, SleepScoreBreakdown, SleepSegment, StepTier, StrainLevel, StrainMethod,
    UserProfile,
};
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use std::collections::{BTreeMap, HashMap};

// SCIENCE: Left-point time-weighting cap (600s) prevents sparse background gaps from dominating daily mean HR.
const HR_INTERVAL_CAP_SECS: f64 = 600.0;
const MIN_VALID_HR_MINUTES: f64 = 480.0;
const MIN_VALID_STEP_BUCKETS: usize = 16;

#[derive(Debug, Deserialize)]
struct StepsPayload {
    count: u32,
}

#[derive(Debug, Deserialize)]
struct CaloriesPayload {
    energy: EnergyPayload,
}

#[derive(Debug, Deserialize)]
struct HeartRateSamplePayload {
    #[serde(rename = "beatsPerMinute")]
    beats_per_minute: f64,
    time: String,
}

#[derive(Debug, Deserialize)]
struct HeartRatePayload {
    samples: Vec<HeartRateSamplePayload>,
}

#[derive(Debug, Deserialize)]
struct RestingHrPayload {
    #[serde(rename = "beatsPerMinute")]
    beats_per_minute: f64,
}

pub fn tanaka_hr_max(age: u8) -> f64 {
    // SCIENCE: Tanaka et al. (2001) meta-analysis: HRmax = 208 - 0.7 * age.
    208.0 - 0.7 * f64::from(age)
}

pub fn classify_steps(total_steps: u32) -> StepTier {
    // SCIENCE: Tudor-Locke & Bassett (2004) adult step-defined activity bands.
    match total_steps {
        0..=4_999 => StepTier::Sedentary,
        5_000..=7_499 => StepTier::LowActive,
        7_500..=9_999 => StepTier::SomewhatActive,
        10_000..=12_499 => StepTier::Active,
        _ => StepTier::HighlyActive,
    }
}

pub struct HrTimeStats {
    pub min: f64,
    pub avg: f64,
    pub max: f64,
    pub covered_minutes: f64,
}

pub fn time_weighted_hr_stats(stream: &DeduplicatedHrStream) -> Option<HrTimeStats> {
    let samples = stream.samples();
    if samples.is_empty() {
        return None;
    }

    let mut min_bpm = f64::INFINITY;
    let mut max_bpm = f64::NEG_INFINITY;
    let mut weighted_sum = 0.0;
    let mut total_secs = 0.0;

    for i in 0..samples.len() {
        let bpm = samples[i].bpm;
        if bpm < min_bpm {
            min_bpm = bpm;
        }
        if bpm > max_bpm {
            max_bpm = bpm;
        }
        let dt = if i + 1 < samples.len() {
            let diff = (samples[i + 1].timestamp - samples[i].timestamp).num_seconds() as f64;
            diff.clamp(1.0, HR_INTERVAL_CAP_SECS)
        } else {
            1.0
        };
        weighted_sum += bpm * dt;
        total_secs += dt;
    }

    let avg = if total_secs > 0.0 {
        weighted_sum / total_secs
    } else {
        samples[0].bpm
    };

    Some(HrTimeStats {
        min: min_bpm,
        avg,
        max: max_bpm,
        covered_minutes: total_secs / 60.0,
    })
}

pub fn compute_hr_zones(
    stream: &DeduplicatedHrStream,
    hr_max: f64,
    hr_resting: Option<f64>,
) -> HrZonesMinutes {
    let samples = stream.samples();
    let use_hrr = hr_resting.is_some_and(|r| hr_max > r + 20.0);
    let mut zones = HrZonesMinutes {
        method: if use_hrr {
            "percent_hrr_karvonen".to_string()
        } else {
            "percent_hrmax".to_string()
        },
        ..HrZonesMinutes::default()
    };

    if samples.is_empty() {
        return zones;
    }

    for i in 0..samples.len() {
        let bpm = samples[i].bpm;
        let dt_min = if i + 1 < samples.len() {
            let diff = (samples[i + 1].timestamp - samples[i].timestamp).num_seconds() as f64;
            diff.clamp(1.0, HR_INTERVAL_CAP_SECS) / 60.0
        } else {
            1.0 / 60.0
        };

        let ratio = match hr_resting {
            Some(rhr) if use_hrr => (bpm - rhr) / (hr_max - rhr),
            _ => bpm / hr_max,
        };

        if ratio < 0.50 {
            zones.z0_below_50 += dt_min;
        } else if ratio < 0.60 {
            zones.z1_50_60 += dt_min;
        } else if ratio < 0.70 {
            zones.z2_60_70 += dt_min;
        } else if ratio < 0.80 {
            zones.z3_70_80 += dt_min;
        } else if ratio < 0.90 {
            zones.z4_80_90 += dt_min;
        } else {
            zones.z5_90_plus += dt_min;
        }
    }

    zones
}

fn in_any_interval(ts: DateTime<Utc>, intervals: &[(DateTime<Utc>, DateTime<Utc>)]) -> bool {
    intervals.iter().any(|(s, e)| ts >= *s && ts <= *e)
}

pub fn compute_daily_strain(
    stream: &DeduplicatedHrStream,
    exercise_intervals: &[(DateTime<Utc>, DateTime<Utc>)],
    hr_max: f64,
    hr_resting: Option<f64>,
    sex: Sex,
    active_kcal: f64,
    total_steps: u32,
) -> (f64, StrainLevel, StrainMethod) {
    let samples = stream.samples();
    let (raw_trimp, method) = if !samples.is_empty() {
        if let Some(rhr) = hr_resting.filter(|&r| hr_max > r + 20.0) {
            // SCIENCE: Banister (1991) TRIMP sex-specific exponential weighting constants.
            let (k1, k2) = match sex {
                Sex::Male => (0.64, 1.92),
                Sex::Female => (0.86, 1.67),
            };
            let mut trimp = 0.0;
            for i in 0..samples.len() {
                let hrr = ((samples[i].bpm - rhr) / (hr_max - rhr)).clamp(0.0, 1.2);
                let active =
                    hrr >= 0.30 || in_any_interval(samples[i].timestamp, exercise_intervals);
                if !active {
                    continue;
                }
                let dt_min = if i + 1 < samples.len() {
                    let diff =
                        (samples[i + 1].timestamp - samples[i].timestamp).num_seconds() as f64;
                    diff.clamp(1.0, HR_INTERVAL_CAP_SECS) / 60.0
                } else {
                    1.0 / 60.0
                };
                trimp += dt_min * hrr * k1 * (k2 * hrr).exp();
            }
            (trimp, StrainMethod::BanisterTrimp)
        } else {
            let zones = compute_hr_zones(stream, hr_max, None);
            // SCIENCE: Edwards (1993) zone-weighted TRIMP scaled by 1/2.4 to match Banister TRIMP range.
            let edwards = (zones.z1_50_60 * 1.0
                + zones.z2_60_70 * 2.0
                + zones.z3_70_80 * 3.0
                + zones.z4_80_90 * 4.0
                + zones.z5_90_plus * 5.0)
                / 2.4;
            (edwards, StrainMethod::EdwardsTrimp)
        }
    } else if active_kcal > 0.0 || total_steps > 0 {
        let proxy = (active_kcal / 12.0) + (f64::from(total_steps) / 1000.0) * 2.0;
        (proxy, StrainMethod::AmbulatoryFallback)
    } else {
        (0.0, StrainMethod::Unavailable)
    };

    // SCIENCE: Logarithmic compression (Stevens/Borg) maps unbounded TRIMP to a 0-100 daily strain scale.
    let score = if raw_trimp <= 0.0 {
        0.0
    } else {
        (100.0 * (1.0_f64 + raw_trimp / 35.0).ln() / (1.0_f64 + 300.0 / 35.0).ln())
            .clamp(0.0, 100.0)
    };

    let level = if score < 30.0 {
        StrainLevel::Light
    } else if score < 60.0 {
        StrainLevel::Moderate
    } else if score < 80.0 {
        StrainLevel::High
    } else {
        StrainLevel::VeryHigh
    };

    (score, level, method)
}

fn parse_utc(s: &str) -> Option<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|dt| dt.with_timezone(&Utc))
}

fn thirty_min_bucket_key(ts: DateTime<Utc>) -> i64 {
    ts.timestamp() / 1800
}

fn compute_hr_resting(
    hc_rhr_values: &[f64],
    stream: &DeduplicatedHrStream,
    sleep_intervals: &[(DateTime<Utc>, DateTime<Utc>)],
    step_buckets: &HashMap<i64, u32>,
    profile_baseline: Option<f64>,
) -> (Option<f64>, RestingHrSource) {
    if !hc_rhr_values.is_empty() {
        let avg = hc_rhr_values.iter().sum::<f64>() / hc_rhr_values.len() as f64;
        return (Some(avg), RestingHrSource::HealthConnectRhr);
    }

    if !sleep_intervals.is_empty() {
        let nocturnal: Vec<f64> = stream
            .samples()
            .iter()
            .filter(|s| in_any_interval(s.timestamp, sleep_intervals))
            .map(|s| s.bpm)
            .collect();
        if !nocturnal.is_empty() {
            let avg = nocturnal.iter().sum::<f64>() / nocturnal.len() as f64;
            return (Some(avg), RestingHrSource::NocturnalProxy);
        }
    }

    let mut bucket_hr: HashMap<i64, Vec<f64>> = HashMap::new();
    for s in stream.samples() {
        let b = thirty_min_bucket_key(s.timestamp);
        if step_buckets.get(&b).copied().unwrap_or(0) <= 20 {
            bucket_hr.entry(b).or_default().push(s.bpm);
        }
    }
    let quiescent_means: Vec<f64> = bucket_hr
        .values()
        .filter(|vals| !vals.is_empty())
        .map(|vals| vals.iter().sum::<f64>() / vals.len() as f64)
        .collect();
    if let Some(&lowest_bucket_mean) = quiescent_means.iter().min_by(|a, b| a.total_cmp(b)) {
        return (
            Some(lowest_bucket_mean),
            RestingHrSource::QuiescentDaytimeProxy,
        );
    }

    if let Some(base) = profile_baseline {
        return (Some(base), RestingHrSource::ProfileBaseline);
    }

    (None, RestingHrSource::Unavailable)
}

fn mean_and_sd(values: &[f64]) -> (f64, f64) {
    if values.is_empty() {
        return (0.0, 0.0);
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    if values.len() < 2 {
        return (mean, 0.0);
    }
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (values.len() - 1) as f64;
    (mean, var.sqrt())
}

struct DayBucket {
    total_steps: u32,
    step_bucket_count: usize,
    step_buckets: HashMap<i64, u32>,
    mi_steps_by_min: HashMap<i64, (u32, bool)>,
    mi_kcal_by_min: HashMap<i64, (f64, bool)>,
    active_kcal: f64,
    hr_samples: Vec<HrSample>,
    hc_rhr_values: Vec<f64>,
    exercise_intervals: Vec<(DateTime<Utc>, DateTime<Utc>)>,
    exercise_minutes: f64,
    sleep_intervals: Vec<(DateTime<Utc>, DateTime<Utc>)>,
    sleep_minutes: f64,
    sleep_deep_minutes: f64,
    sleep_light_minutes: f64,
    sleep_rem_minutes: f64,
    sleep_awake_minutes: f64,
    sleep_awake_count: u32,
    sleep_breath_quality: Option<u32>,
    sleep_bedtime: Option<i64>,
    sleep_wakeup: Option<i64>,
    sleep_segments: Vec<SleepSegment>,
    spo2_values: Vec<f64>,
    stress_values: Vec<f64>,
}

impl Default for DayBucket {
    fn default() -> Self {
        Self {
            total_steps: 0,
            step_bucket_count: 0,
            step_buckets: HashMap::new(),
            mi_steps_by_min: HashMap::new(),
            mi_kcal_by_min: HashMap::new(),
            active_kcal: 0.0,
            hr_samples: Vec::new(),
            hc_rhr_values: Vec::new(),
            exercise_intervals: Vec::new(),
            exercise_minutes: 0.0,
            sleep_intervals: Vec::new(),
            sleep_minutes: 0.0,
            sleep_deep_minutes: 0.0,
            sleep_light_minutes: 0.0,
            sleep_rem_minutes: 0.0,
            sleep_awake_minutes: 0.0,
            sleep_awake_count: 0,
            sleep_breath_quality: None,
            sleep_bedtime: None,
            sleep_wakeup: None,
            sleep_segments: Vec::new(),
            spo2_values: Vec::new(),
            stress_values: Vec::new(),
        }
    }
}

pub fn recompute_all_days(
    records: &[RawRecord],
    profile: &UserProfile,
    today_vn: LocalDate,
) -> Vec<DailySummary> {
    let mut days: BTreeMap<LocalDate, DayBucket> = BTreeMap::new();

    for rec in records {
        let Some(start_utc) = parse_utc(&rec.start_time) else {
            continue;
        };
        let end_utc = rec.end_time.as_deref().and_then(parse_utc);
        let date = LocalDate::from_utc(start_utc);
        let bucket = days.entry(date).or_default();

        match rec.record_type.as_str() {
            "steps" => {
                if let Ok(p) = serde_json::from_str::<StepsPayload>(&rec.payload_json) {
                    bucket.total_steps = bucket.total_steps.saturating_add(p.count);
                    bucket.step_bucket_count += 1;
                    let key = thirty_min_bucket_key(start_utc);
                    *bucket.step_buckets.entry(key).or_insert(0) += p.count;
                }
            }
            "activeCaloriesBurned" => {
                if let Ok(p) = serde_json::from_str::<CaloriesPayload>(&rec.payload_json) {
                    let kcal = Kilocalories::from(p.energy);
                    bucket.active_kcal += kcal.value();
                }
            }
            "heartRate" => {
                if let Ok(p) = serde_json::from_str::<HeartRatePayload>(&rec.payload_json) {
                    let is_high_res = p.samples.len() > 20;
                    for s in p.samples {
                        if let Some(ts) = parse_utc(&s.time) {
                            let sample_date = LocalDate::from_utc(ts);
                            days.entry(sample_date)
                                .or_default()
                                .hr_samples
                                .push(HrSample {
                                    timestamp: ts,
                                    bpm: s.beats_per_minute,
                                    is_high_res,
                                });
                        }
                    }
                }
            }
            "restingHeartRate" => {
                if let Ok(p) = serde_json::from_str::<RestingHrPayload>(&rec.payload_json) {
                    bucket.hc_rhr_values.push(p.beats_per_minute);
                }
            }
            "exerciseSession" => {
                if let Some(end) = end_utc.filter(|&e| e > start_utc) {
                    bucket.exercise_intervals.push((start_utc, end));
                    bucket.exercise_minutes += (end - start_utc).num_seconds() as f64 / 60.0;
                }
            }
            "sleepSession" => {
                if let Some(end) = end_utc.filter(|&e| e > start_utc) {
                    bucket.sleep_intervals.push((start_utc, end));
                    bucket.sleep_minutes += (end - start_utc).num_seconds() as f64 / 60.0;
                }
            }
            "mi_steps" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&rec.payload_json)
                    && let Some(steps) = v.get("steps").and_then(serde_json::Value::as_u64)
                {
                    let c = u32::try_from(steps).unwrap_or(u32::MAX);
                    let is_wearable = !rec.app_origin.contains("hlth.gen_");
                    let min_key = start_utc.timestamp() / 60;
                    bucket
                        .mi_steps_by_min
                        .entry(min_key)
                        .and_modify(|(existing_steps, existing_wearable)| {
                            if is_wearable && !*existing_wearable {
                                *existing_steps = c;
                                *existing_wearable = true;
                            } else if is_wearable == *existing_wearable && c > *existing_steps {
                                *existing_steps = c;
                            }
                        })
                        .or_insert((c, is_wearable));
                }
            }
            "mi_calories" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&rec.payload_json)
                    && let Some(cal) = v.get("calories").and_then(serde_json::Value::as_f64)
                {
                    let kcal = Kilocalories::new(cal).value();
                    let is_wearable = !rec.app_origin.contains("hlth.gen_");
                    let min_key = start_utc.timestamp() / 60;
                    bucket
                        .mi_kcal_by_min
                        .entry(min_key)
                        .and_modify(|(existing_kcal, existing_wearable)| {
                            if is_wearable && !*existing_wearable {
                                *existing_kcal = kcal;
                                *existing_wearable = true;
                            } else if is_wearable == *existing_wearable && kcal > *existing_kcal {
                                *existing_kcal = kcal;
                            }
                        })
                        .or_insert((kcal, is_wearable));
                }
            }
            "mi_heart_rate" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&rec.payload_json)
                    && let Some(bpm) = v.get("bpm").and_then(serde_json::Value::as_f64)
                {
                    bucket.hr_samples.push(HrSample {
                        timestamp: start_utc,
                        bpm,
                        is_high_res: false,
                    });
                }
            }
            "mi_sleep" | "mi_watch_night_sleep" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&rec.payload_json) {
                    let dur = v
                        .get("duration")
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(0.0);
                    let deep = v
                        .get("sleep_deep_duration")
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(0.0);
                    let light = v
                        .get("sleep_light_duration")
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(0.0);
                    let rem = v
                        .get("sleep_rem_duration")
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(0.0);
                    let awake = v
                        .get("sleep_awake_duration")
                        .and_then(serde_json::Value::as_f64)
                        .unwrap_or(0.0);
                    let awake_cnt = v
                        .get("awake_count")
                        .and_then(serde_json::Value::as_u64)
                        .unwrap_or(0) as u32;
                    if dur > 0.0 {
                        bucket.sleep_minutes += dur;
                        bucket.sleep_deep_minutes += deep;
                        bucket.sleep_light_minutes += light;
                        bucket.sleep_rem_minutes += rem;
                        bucket.sleep_awake_minutes += awake;
                        bucket.sleep_awake_count =
                            bucket.sleep_awake_count.saturating_add(awake_cnt);
                    }
                    if let Some(bq) = v.get("breath_quality").and_then(serde_json::Value::as_u64)
                        && bq > 0
                    {
                        bucket.sleep_breath_quality = Some(bq as u32);
                    }
                    let bedtime = v
                        .get("bedtime")
                        .and_then(serde_json::Value::as_i64)
                        .unwrap_or(0);
                    let wakeup = v
                        .get("wake_up_time")
                        .and_then(serde_json::Value::as_i64)
                        .unwrap_or(0);
                    if bedtime > 0 && wakeup > bedtime {
                        bucket.sleep_bedtime = Some(bedtime);
                        bucket.sleep_wakeup = Some(wakeup);
                        if let (Some(s_dt), Some(e_dt)) = (
                            DateTime::<Utc>::from_timestamp(bedtime, 0),
                            DateTime::<Utc>::from_timestamp(wakeup, 0),
                        ) {
                            bucket.sleep_intervals.push((s_dt, e_dt));
                        }
                    }
                    if let Some(items) = v.get("items").and_then(serde_json::Value::as_array) {
                        for seg in items {
                            if let (Some(s), Some(e), Some(st)) = (
                                seg.get("start_time").and_then(serde_json::Value::as_i64),
                                seg.get("end_time").and_then(serde_json::Value::as_i64),
                                seg.get("state").and_then(serde_json::Value::as_u64),
                            ) && e > s
                            {
                                bucket.sleep_segments.push(SleepSegment {
                                    start_ts: s,
                                    end_ts: e,
                                    state: st as u8,
                                });
                            }
                        }
                        bucket.sleep_segments.sort_by_key(|s| s.start_ts);
                    }
                }
            }
            "mi_spo2" | "mi_single_spo2" | "mi_watch_spo2" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&rec.payload_json)
                    && let Some(spo2) = v
                        .get("spo2")
                        .or_else(|| v.get("avg_spo2"))
                        .or_else(|| v.get("value"))
                        .and_then(serde_json::Value::as_f64)
                    && (70.0..=100.0).contains(&spo2)
                {
                    bucket.spo2_values.push(spo2);
                }
            }
            "mi_stress" | "mi_single_stress" | "mi_watch_stress" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&rec.payload_json)
                    && let Some(stress) = v
                        .get("stress")
                        .or_else(|| v.get("avg_stress"))
                        .or_else(|| v.get("value"))
                        .and_then(serde_json::Value::as_f64)
                    && (1.0..=100.0).contains(&stress)
                {
                    bucket.stress_values.push(stress);
                }
            }
            "mi_sport_record" => {
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&rec.payload_json) {
                    let dur_secs = v
                        .get("duration")
                        .and_then(serde_json::Value::as_f64)
                        .or_else(|| {
                            v.get("value")
                                .and_then(serde_json::Value::as_str)
                                .and_then(|s| serde_json::from_str::<serde_json::Value>(s).ok())
                                .and_then(|inner| {
                                    inner.get("duration").and_then(serde_json::Value::as_f64)
                                })
                        })
                        .unwrap_or(0.0);
                    if dur_secs > 0.0 {
                        let mins = dur_secs / 60.0;
                        bucket.exercise_minutes += mins;
                        if let Some(end_dt) = DateTime::<Utc>::from_timestamp(
                            start_utc.timestamp() + dur_secs as i64,
                            0,
                        ) {
                            bucket.exercise_intervals.push((start_utc, end_dt));
                        }
                    }
                }
            }
            _ => {}
        }
    }

    let hr_max_est = tanaka_hr_max(profile.age);
    let mut results: Vec<DailySummary> = Vec::with_capacity(days.len());
    let mut prior_summaries: BTreeMap<LocalDate, DailySummary> = BTreeMap::new();

    for (date, mut bucket) in days {
        for (min_key, (steps, _)) in &bucket.mi_steps_by_min {
            bucket.total_steps = bucket.total_steps.saturating_add(*steps);
            bucket.step_bucket_count += 1;
            let b30 = min_key / 30;
            *bucket.step_buckets.entry(b30).or_insert(0) += *steps;
        }
        for (kcal, _) in bucket.mi_kcal_by_min.values() {
            bucket.active_kcal += *kcal;
        }

        let stream = DeduplicatedHrStream::from_samples(bucket.hr_samples);
        let hr_stats = time_weighted_hr_stats(&stream);
        let (hr_resting, hr_resting_source) = compute_hr_resting(
            &bucket.hc_rhr_values,
            &stream,
            &bucket.sleep_intervals,
            &bucket.step_buckets,
            profile.resting_hr_baseline,
        );
        let hr_zones = compute_hr_zones(&stream, hr_max_est, hr_resting);
        let (strain_score, strain_level, strain_method) = compute_daily_strain(
            &stream,
            &bucket.exercise_intervals,
            hr_max_est,
            hr_resting,
            profile.sex,
            bucket.active_kcal,
            bucket.total_steps,
        );

        let hr_covered_minutes = hr_stats.as_ref().map_or(0.0, |s| s.covered_minutes);
        let is_valid_baseline_day = hr_covered_minutes >= MIN_VALID_HR_MINUTES
            || bucket.step_bucket_count >= MIN_VALID_STEP_BUCKETS;

        let window_start = LocalDate::from_naive(date.as_naive() - Duration::days(14));
        let window_end = LocalDate::from_naive(date.as_naive() - Duration::days(1));
        let valid_prior: Vec<&DailySummary> = prior_summaries
            .range(window_start..=window_end)
            .map(|(_, s)| s)
            .filter(|s| s.is_valid_baseline_day)
            .collect();
        let baseline_days_count = valid_prior.len() as u32;

        let (readiness_status, confidence_level, readiness_reasons) = evaluate_readiness(
            date,
            &prior_summaries,
            &valid_prior,
            hr_resting,
            bucket.sleep_minutes,
        );

        let step_goal_pct = if profile.daily_step_goal > 0 {
            (f64::from(bucket.total_steps) / f64::from(profile.daily_step_goal)) * 100.0
        } else {
            0.0
        };

        let spo2_avg = if bucket.spo2_values.is_empty() {
            None
        } else {
            Some(bucket.spo2_values.iter().sum::<f64>() / bucket.spo2_values.len() as f64)
        };
        let spo2_min = bucket
            .spo2_values
            .iter()
            .copied()
            .min_by(|a, b| a.total_cmp(b));
        let stress_avg = if bucket.stress_values.is_empty() {
            None
        } else {
            Some(bucket.stress_values.iter().sum::<f64>() / bucket.stress_values.len() as f64)
        };

        let sleep_regularity = compute_sleep_regularity(
            date,
            &prior_summaries,
            bucket.sleep_minutes,
            bucket.sleep_bedtime,
            bucket.sleep_wakeup,
        );
        let sleep_score = compute_sleep_score(
            bucket.sleep_minutes,
            sleep_regularity.as_ref().and_then(|r| r.bedtime_delta_min),
            bucket.sleep_awake_count,
            bucket.sleep_awake_minutes,
        );

        let summary = DailySummary {
            date: date.to_string(),
            total_steps: bucket.total_steps,
            step_tier: classify_steps(bucket.total_steps),
            step_goal_pct,
            is_partial_day: date == today_vn,
            active_kcal: bucket.active_kcal,
            hr_min: hr_stats.as_ref().map(|s| s.min),
            hr_avg: hr_stats.as_ref().map(|s| s.avg),
            hr_max: hr_stats.as_ref().map(|s| s.max),
            hr_max_estimated: hr_max_est,
            hr_resting,
            hr_resting_source,
            hr_covered_minutes,
            hr_zones,
            exercise_minutes: bucket.exercise_minutes,
            sleep_minutes: bucket.sleep_minutes,
            sleep_deep_minutes: bucket.sleep_deep_minutes,
            sleep_light_minutes: bucket.sleep_light_minutes,
            sleep_rem_minutes: bucket.sleep_rem_minutes,
            sleep_awake_minutes: bucket.sleep_awake_minutes,
            sleep_awake_count: bucket.sleep_awake_count,
            sleep_breath_quality: bucket.sleep_breath_quality,
            sleep_bedtime: bucket.sleep_bedtime,
            sleep_wakeup: bucket.sleep_wakeup,
            sleep_segments: bucket.sleep_segments,
            sleep_regularity,
            sleep_score,
            sleep_is_override: false,
            sleep_nap_minutes: 0.0,
            sleep_nap_start: None,
            sleep_nap_end: None,
            spo2_avg,
            spo2_min,
            stress_avg,
            strain_score,
            strain_level,
            strain_method,
            muscular_load: 0.0,
            muscular_au: 0.0,
            combined_strain_score: strain_score,
            combined_strain_level: strain_level,
            strength_tonnage_kg: 0.0,
            strength_sets: 0,
            is_valid_baseline_day,
            baseline_days_count,
            readiness_status,
            confidence_level,
            readiness_reasons,
            computed_at: Utc::now().to_rfc3339(),
        };

        prior_summaries.insert(date, summary.clone());
        results.push(summary);
    }

    results
}

fn bedtime_clock_min_vn(ts: i64) -> f64 {
    let mins = ((ts + 7 * 3600).rem_euclid(86400)) as f64 / 60.0;
    if mins < 720.0 { mins + 1440.0 } else { mins }
}

fn wakeup_clock_min_vn(ts: i64) -> f64 {
    let mins = ((ts + 7 * 3600).rem_euclid(86400)) as f64 / 60.0;
    if mins > 1080.0 { mins - 1440.0 } else { mins }
}

fn sample_std_dev(values: &[f64]) -> Option<f64> {
    if values.len() < 3 {
        return None;
    }
    let mean = values.iter().sum::<f64>() / values.len() as f64;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (values.len() - 1) as f64;
    Some(var.sqrt())
}

pub fn compute_sleep_regularity(
    date: LocalDate,
    prior_summaries: &BTreeMap<LocalDate, DailySummary>,
    sleep_minutes: f64,
    sleep_bedtime: Option<i64>,
    sleep_wakeup: Option<i64>,
) -> Option<SleepRegularity> {
    if sleep_minutes < 180.0 || (sleep_bedtime.is_none() && sleep_wakeup.is_none()) {
        return None;
    }

    let window_start = LocalDate::from_naive(date.as_naive() - Duration::days(13));
    let mut prior_bedtimes = Vec::new();
    let mut prior_wakeups = Vec::new();

    for (d, s) in prior_summaries.range(window_start..date) {
        if *d >= date || s.sleep_minutes < 180.0 {
            continue;
        }
        if let Some(bt) = s.sleep_bedtime {
            prior_bedtimes.push(bedtime_clock_min_vn(bt));
        }
        if let Some(wu) = s.sleep_wakeup {
            prior_wakeups.push(wakeup_clock_min_vn(wu));
        }
    }

    let bedtime_delta_min = sleep_bedtime.and_then(|bt| {
        if prior_bedtimes.is_empty() {
            None
        } else {
            let mean = prior_bedtimes.iter().sum::<f64>() / prior_bedtimes.len() as f64;
            Some((bedtime_clock_min_vn(bt) - mean).round())
        }
    });

    let wakeup_delta_min = sleep_wakeup.and_then(|wu| {
        if prior_wakeups.is_empty() {
            None
        } else {
            let mean = prior_wakeups.iter().sum::<f64>() / prior_wakeups.len() as f64;
            Some((wakeup_clock_min_vn(wu) - mean).round())
        }
    });

    let mut all_bedtimes = prior_bedtimes.clone();
    if let Some(bt) = sleep_bedtime {
        all_bedtimes.push(bedtime_clock_min_vn(bt));
    }
    let mut all_wakeups = prior_wakeups.clone();
    if let Some(wu) = sleep_wakeup {
        all_wakeups.push(wakeup_clock_min_vn(wu));
    }

    Some(SleepRegularity {
        baseline_nights: prior_bedtimes.len().max(prior_wakeups.len()) as u32,
        bedtime_delta_min,
        wakeup_delta_min,
        bedtime_sd_min: sample_std_dev(&all_bedtimes).map(|v| (v * 10.0).round() / 10.0),
        wakeup_sd_min: sample_std_dev(&all_wakeups).map(|v| (v * 10.0).round() / 10.0),
    })
}

pub fn compute_sleep_score(
    sleep_minutes: f64,
    bedtime_delta_min: Option<f64>,
    awake_count: u32,
    awake_minutes: f64,
) -> Option<SleepScoreBreakdown> {
    if sleep_minutes < 180.0 {
        return None;
    }

    let duration_pts = if sleep_minutes <= 420.0 {
        (50.0 * ((sleep_minutes - 180.0) / 240.0).clamp(0.0, 1.0)).round() as u32
    } else if sleep_minutes <= 540.0 {
        50
    } else {
        let extra_hours = (sleep_minutes - 540.0) / 60.0;
        (50.0 - 5.0 * extra_hours).clamp(35.0, 50.0).round() as u32
    };

    let consistency_pts = match bedtime_delta_min {
        Some(delta) => {
            let abs_delta = delta.abs();
            if abs_delta <= 15.0 {
                30
            } else {
                (30.0 * (1.0 - (abs_delta - 15.0) / 105.0).clamp(0.0, 1.0)).round() as u32
            }
        }
        None => 24,
    };

    let interrupt_penalty =
        4.0 * awake_count.saturating_sub(1) as f64 + (awake_minutes - 15.0).max(0.0) * 0.25;
    let continuity_pts = (20.0 - interrupt_penalty).clamp(0.0, 20.0).round() as u32;

    Some(SleepScoreBreakdown {
        total: (duration_pts + consistency_pts + continuity_pts).min(100),
        duration_pts,
        consistency_pts,
        continuity_pts,
    })
}

// SCIENCE: Conservative 0.8x sleep-debt credit for self-reported naps to offset sleep-onset overestimation bias.
pub const NAP_DEBT_CREDIT_FACTOR: f64 = 0.8;

pub fn apply_sleep_overrides(summaries: &mut [DailySummary], overrides: &[SleepOverride]) {
    if overrides.is_empty() {
        return;
    }
    let by_date: HashMap<&str, &SleepOverride> =
        overrides.iter().map(|ov| (ov.date.as_str(), ov)).collect();

    let mut changed = false;
    for s in summaries.iter_mut() {
        if let Some(ov) = by_date.get(s.date.as_str()) {
            s.sleep_bedtime = Some(ov.bedtime_ts);
            s.sleep_wakeup = Some(ov.wakeup_ts);
            s.sleep_awake_minutes = ov.awake_minutes;
            s.sleep_minutes =
                (((ov.wakeup_ts - ov.bedtime_ts) as f64 / 60.0) - ov.awake_minutes).max(0.0);
            s.sleep_is_override = true;
            if let (Some(ns), Some(ne)) = (ov.nap_start_ts, ov.nap_end_ts) {
                s.sleep_nap_start = Some(ns);
                s.sleep_nap_end = Some(ne);
                s.sleep_nap_minutes = ((ne - ns) as f64 / 60.0).max(0.0);
            } else {
                s.sleep_nap_start = None;
                s.sleep_nap_end = None;
                s.sleep_nap_minutes = ov.nap_minutes;
            }
            changed = true;
        }
    }

    if !changed {
        return;
    }

    let mut prior_summaries: BTreeMap<LocalDate, DailySummary> = BTreeMap::new();
    for s in summaries.iter_mut() {
        if let Ok(date) = LocalDate::parse(&s.date) {
            let regularity = compute_sleep_regularity(
                date,
                &prior_summaries,
                s.sleep_minutes,
                s.sleep_bedtime,
                s.sleep_wakeup,
            );
            let score = compute_sleep_score(
                s.sleep_minutes,
                regularity.as_ref().and_then(|r| r.bedtime_delta_min),
                s.sleep_awake_count,
                s.sleep_awake_minutes,
            );
            s.sleep_regularity = regularity;
            s.sleep_score = score;
            prior_summaries.insert(date, s.clone());
        }
    }
}

fn evaluate_readiness(
    date: LocalDate,
    prior_summaries: &BTreeMap<LocalDate, DailySummary>,
    valid_prior: &[&DailySummary],
    today_rhr: Option<f64>,
    today_sleep_minutes: f64,
) -> (ReadinessStatus, ConfidenceLevel, Vec<String>) {
    let mut reasons = Vec::new();
    let valid_count = valid_prior.len();

    if valid_count < 3 {
        reasons.push(format!(
            "Collecting personal baseline ({valid_count}/7 valid prior days)."
        ));
        if today_sleep_minutes <= 0.0 {
            reasons.push(
                "Sleep and HRV data unavailable; showing age-based thresholds only.".to_string(),
            );
        }
        return (
            ReadinessStatus::CollectingBaseline,
            ConfidenceLevel::Low,
            reasons,
        );
    }

    let acute_start = LocalDate::from_naive(date.as_naive() - Duration::days(3));
    let acute_end = LocalDate::from_naive(date.as_naive() - Duration::days(1));
    let acute_strains: Vec<f64> = prior_summaries
        .range(acute_start..=acute_end)
        .map(|(_, s)| s.strain_score)
        .collect();
    let chronic_strains: Vec<f64> = valid_prior.iter().map(|s| s.strain_score).collect();

    let (acute_mean, _) = mean_and_sd(&acute_strains);
    let (chronic_mean, chronic_sd) = mean_and_sd(&chronic_strains);

    let prior_rhrs: Vec<f64> = valid_prior.iter().filter_map(|s| s.hr_resting).collect();
    let (rhr_mean, rhr_sd) = mean_and_sd(&prior_rhrs);

    let mut fatigue_flags = 0u8;

    if !acute_strains.is_empty() && chronic_mean > 0.0 {
        let overload_threshold = chronic_mean + chronic_sd.max(10.0);
        if acute_mean > overload_threshold {
            fatigue_flags += 1;
            reasons.push(format!(
                "Prior 3-day strain ({acute_mean:.1}) exceeds personal baseline ({chronic_mean:.1} +/- {chronic_sd:.1})."
            ));
        } else {
            reasons.push(format!(
                "Prior 3-day strain ({acute_mean:.1}) is within personal baseline ({chronic_mean:.1})."
            ));
        }
    }

    if let Some(rhr) = today_rhr
        && prior_rhrs.len() >= 3
    {
        let rhr_delta = rhr - rhr_mean;
        let rhr_trigger = rhr_sd.max(3.0);
        if rhr_delta > rhr_trigger {
            fatigue_flags += 1;
            reasons.push(format!(
                "Resting HR ({rhr:.1} bpm) is elevated +{rhr_delta:.1} bpm above baseline ({rhr_mean:.1} bpm)."
            ));
        } else {
            reasons.push(format!(
                "Resting HR ({rhr:.1} bpm) is stable vs baseline ({rhr_mean:.1} bpm)."
            ));
        }
    }

    if today_sleep_minutes > 0.0 && today_sleep_minutes < 360.0 {
        fatigue_flags += 1;
        reasons.push(format!(
            "Short sleep duration ({:.1}h < 6.0h).",
            today_sleep_minutes / 60.0
        ));
    }

    let confidence = if valid_count >= 7 && today_sleep_minutes > 0.0 {
        ConfidenceLevel::High
    } else if valid_count >= 3 {
        reasons.push("Reduced confidence: HRV and/or sleepSession not available.".to_string());
        ConfidenceLevel::Medium
    } else {
        ConfidenceLevel::Low
    };

    let status = match fatigue_flags {
        0 => ReadinessStatus::Green,
        1 => ReadinessStatus::Yellow,
        _ => ReadinessStatus::Red,
    };

    (status, confidence, reasons)
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct MultiFlagEvaluation {
    pub status: ReadinessStatus,
    pub flags: Vec<crate::domain::types::ReadinessFlag>,
    pub calibration: crate::domain::types::CalibrationStatus,
    pub ewma_7d: f64,
    pub ewma_28d: f64,
    pub energy_availability: Option<f64>,
}

pub fn compute_ewma_series(daily_loads: &[f64], window_days: usize) -> Vec<f64> {
    if daily_loads.is_empty() {
        return Vec::new();
    }
    // SCIENCE: Williams et al. (2017) BJSM — EWMA decay constant lambda = 2 / (N + 1)
    let lambda = 2.0 / (window_days.max(1) as f64 + 1.0);
    let mut out = Vec::with_capacity(daily_loads.len());
    let mut prev = daily_loads[0];
    out.push(prev);
    for &load in &daily_loads[1..] {
        let next = load * lambda + (1.0 - lambda) * prev;
        out.push(next);
        prev = next;
    }
    out
}

pub fn evaluate_multi_flag_readiness(
    rhr_history: &[f64],
    sleep_hours_history: &[f64],
    sleep_target_hours: f64,
    checkins: &[crate::domain::types::DailyCheckin],
    daily_loads: &[f64],
    active_kcal_today: f64,
    inbody_scans: &[crate::domain::types::InBodyScan],
) -> MultiFlagEvaluation {
    use crate::domain::types::{CalibrationStatus, FlagDomain, FlagSeverity, ReadinessFlag};

    // SCIENCE: Buchheit (2014) & Plews et al. (2013) — 14-day minimum rolling baseline, SD floors prevent discrete Z-score explosion
    const BASELINE_TARGET_DAYS: usize = 14;
    const Z_THRESHOLD: f64 = 1.5;
    const SD_FLOOR_RHR: f64 = 2.0;
    const SD_FLOOR_HOOPER: f64 = 0.75;
    // SCIENCE: Van Dongen et al. (2003) Sleep — cumulative sleep restriction ceiling
    const SLEEP_HARD_CEILING_H: f64 = 5.5;
    const SLEEP_DEBT_7D_WARNING_H: f64 = 5.0;
    // SCIENCE: Mountjoy et al. (2023) IOC REDs Consensus — male low energy availability reference (<25 kcal/kg FFM/day)
    const EA_MALE_THRESHOLD: f64 = 25.0;
    // SCIENCE: Multi-frequency BIA EIMD studies (2024, PMC11229765) — ECW/TBW drift thresholds
    const ECW_EARLY_DRIFT: f64 = 0.006;
    const ECW_HIGH_DRIFT: f64 = 0.010;
    const ECW_UPPER_NORM: f64 = 0.390;

    let mut flags = Vec::new();
    let days_collected = checkins.len().max(rhr_history.len());
    let calibration = CalibrationStatus {
        is_calibrating: days_collected < BASELINE_TARGET_DAYS,
        days_collected,
        target_days: BASELINE_TARGET_DAYS,
    };

    let mut rhr_active = false;
    let mut rhr_elevated_for_inbody = false;
    if let Some(&today_rhr) = rhr_history.last() {
        let prior = &rhr_history[..rhr_history.len().saturating_sub(1)];
        let (mean, sd) = mean_and_sd(prior);
        let sd_eff = sd.max(SD_FLOOR_RHR);
        let z = if prior.len() >= 3 {
            (today_rhr - mean) / sd_eff
        } else {
            0.0
        };
        if prior.len() >= 7 && z > Z_THRESHOLD {
            rhr_active = true;
            rhr_elevated_for_inbody = true;
            flags.push(ReadinessFlag {
                id: "daily_rhr".to_string(),
                domain: FlagDomain::DailyRhr,
                label: "Nocturnal RHR".to_string(),
                severity: FlagSeverity::Warning,
                value_summary: format!("{today_rhr:.1} bpm (+{:.1} SD)", z),
                detail: format!("Elevated above personal baseline ({mean:.1} bpm). Single-night PPG spike capped at Yellow."),
                citation: "Plews et al. (2013); Buchheit (2014)".to_string(),
            });
        } else {
            if prior.len() >= 3 && today_rhr - mean >= 3.0 {
                rhr_elevated_for_inbody = true;
            }
            flags.push(ReadinessFlag {
                id: "daily_rhr".to_string(),
                domain: FlagDomain::DailyRhr,
                label: "Nocturnal RHR".to_string(),
                severity: FlagSeverity::Clear,
                value_summary: format!("{today_rhr:.1} bpm"),
                detail: if prior.len() < 7 {
                    format!("Calibrating baseline ({}/14 days).", prior.len())
                } else {
                    format!("Within personal baseline ({mean:.1} bpm).")
                },
                citation: "Plews et al. (2013); Buchheit (2014)".to_string(),
            });
        }
    }

    let mut sleep_active = false;
    if let Some(&today_sleep) = sleep_hours_history.last() {
        // SCIENCE: Exponential-decay sleep debt (tau=7d, asymmetric recovery eta=0.6; Rajdev et al. 2013; McCauley et al. 2013/2021)
        const SLEEP_DEBT_TAU_DAYS: f64 = 7.0;
        const SLEEP_DEBT_RECOVERY_ETA: f64 = 0.6;
        let decay = (-1.0_f64 / SLEEP_DEBT_TAU_DAYS).exp();
        let recent_14 = &sleep_hours_history[sleep_hours_history.len().saturating_sub(14)..];
        let mut debt_ewma = 0.0_f64;
        for &h in recent_14 {
            let delta = if h < sleep_target_hours {
                sleep_target_hours - h
            } else {
                -SLEEP_DEBT_RECOVERY_ETA * (h - sleep_target_hours)
            };
            debt_ewma = (debt_ewma * decay + delta).max(0.0);
        }
        if today_sleep < SLEEP_HARD_CEILING_H || debt_ewma >= SLEEP_DEBT_7D_WARNING_H {
            sleep_active = true;
            flags.push(ReadinessFlag {
                id: "daily_sleep".to_string(),
                domain: FlagDomain::DailySleep,
                label: "Cumulative Sleep Debt".to_string(),
                severity: FlagSeverity::Warning,
                value_summary: format!("{today_sleep:.1}h (decay debt {debt_ewma:.1}h)"),
                detail: format!(
                    "Below {SLEEP_HARD_CEILING_H:.1}h ceiling or exponential-decay debt >= {SLEEP_DEBT_7D_WARNING_H:.1}h."
                ),
                citation: "Rajdev et al. (2013); McCauley et al. (2021); Walsh et al. (2021) BJSM"
                    .to_string(),
            });
        } else {
            flags.push(ReadinessFlag {
                id: "daily_sleep".to_string(),
                domain: FlagDomain::DailySleep,
                label: "Cumulative Sleep Debt".to_string(),
                severity: FlagSeverity::Clear,
                value_summary: format!("{today_sleep:.1}h (decay debt {debt_ewma:.1}h)"),
                detail: format!(
                    "Sleep duration and decay-weighted debt within target ({sleep_target_hours:.1}h/night)."
                ),
                citation: "Rajdev et al. (2013); McCauley et al. (2021); Walsh et al. (2021) BJSM"
                    .to_string(),
            });
        }
    }

    let mut hooper_active = false;
    let mut hooper_extreme_count = 0usize;
    if let Some(today) = checkins.last() {
        let prior = &checkins[..checkins.len().saturating_sub(1)];
        let subscales: [(&str, u8, Vec<f64>); 4] = [
            (
                "Fatigue",
                today.fatigue,
                prior.iter().map(|c| f64::from(c.fatigue)).collect(),
            ),
            (
                "Soreness",
                today.soreness,
                prior.iter().map(|c| f64::from(c.soreness)).collect(),
            ),
            (
                "Sleep Quality",
                today.sleep_quality,
                prior.iter().map(|c| f64::from(c.sleep_quality)).collect(),
            ),
            (
                "Stress",
                today.stress,
                prior.iter().map(|c| f64::from(c.stress)).collect(),
            ),
        ];
        let mut breached = Vec::new();
        for (name, val, hist) in subscales {
            let hard_breach = val >= 6;
            if hard_breach {
                hooper_extreme_count += 1;
            }
            let z_breach = if hist.len() >= 7 && val >= 4 {
                let (m, s) = mean_and_sd(&hist);
                (f64::from(val) - m) / s.max(SD_FLOOR_HOOPER) > Z_THRESHOLD
            } else {
                false
            };
            if hard_breach || z_breach {
                breached.push(format!("{name} {val}/7"));
            }
        }
        if !breached.is_empty() {
            hooper_active = true;
            flags.push(ReadinessFlag {
                id: "daily_hooper".to_string(),
                domain: FlagDomain::DailyHooper,
                label: "Hooper Subscales".to_string(),
                severity: if hooper_extreme_count >= 2 {
                    FlagSeverity::Critical
                } else {
                    FlagSeverity::Warning
                },
                value_summary: breached.join(", "),
                detail: "Independent subscale breach (1=best, 7=worst) against personal baseline or >=6/7 ceiling.".to_string(),
                citation: "Saw, Main & Gastin (2016) BJSM".to_string(),
            });
        } else {
            flags.push(ReadinessFlag {
                id: "daily_hooper".to_string(),
                domain: FlagDomain::DailyHooper,
                label: "Hooper Subscales".to_string(),
                severity: FlagSeverity::Clear,
                value_summary: format!(
                    "F:{} S:{} Q:{} St:{}",
                    today.fatigue, today.soreness, today.sleep_quality, today.stress
                ),
                detail: "All 4 independent Hooper subscales within personal baseline.".to_string(),
                citation: "Saw, Main & Gastin (2016) BJSM".to_string(),
            });
        }
    }

    let ewma_7d = compute_ewma_series(daily_loads, 7)
        .last()
        .copied()
        .unwrap_or(0.0);
    let ewma_28d = compute_ewma_series(daily_loads, 28)
        .last()
        .copied()
        .unwrap_or(0.0);

    let ffm_kg = inbody_scans
        .first()
        .and_then(|s| s.ffm_kg.or(Some(s.weight_kg - s.body_fat_mass_kg)))
        .filter(|&v| v > 20.0);
    let energy_availability = checkins
        .last()
        .and_then(|c| c.energy_intake_kcal)
        .zip(ffm_kg)
        .map(|(ei, ffm)| (ei - active_kcal_today) / ffm);

    if let Some(ea) = energy_availability {
        let low_ea = ea < EA_MALE_THRESHOLD;
        flags.push(ReadinessFlag {
            id: "context_ea".to_string(),
            domain: FlagDomain::ContextLoadEa,
            label: "Energy Availability (EA)".to_string(),
            severity: if low_ea {
                FlagSeverity::Advisory
            } else {
                FlagSeverity::Clear
            },
            value_summary: format!("{ea:.1} kcal/kg FFM"),
            detail: if low_ea {
                format!("Below {EA_MALE_THRESHOLD:.0} kcal/kg FFM/day advisory threshold (IOC 2023 REDs). Advisory only.")
            } else {
                format!("Adequate energy availability (EWMA 7d: {ewma_7d:.1} / 28d: {ewma_28d:.1}).")
            },
            citation: "Mountjoy et al. (2023) IOC REDs; Williams et al. (2017)".to_string(),
        });
    }

    let mut chronic_inbody_active = false;
    if inbody_scans.len() >= 2 {
        let latest = &inbody_scans[0];
        let prev = &inbody_scans[1];
        let mut issues = Vec::new();
        if let (Some(ecw_now), Some(ecw_prev)) = (latest.ecw_ratio, prev.ecw_ratio) {
            let delta = ecw_now - ecw_prev;
            if ecw_now > ECW_UPPER_NORM || delta >= ECW_HIGH_DRIFT {
                issues.push(format!("ECW/TBW high drift ({ecw_now:.3}, +{delta:.3})"));
            } else if delta >= ECW_EARLY_DRIFT && rhr_elevated_for_inbody {
                issues.push(format!(
                    "ECW/TBW early drift ({ecw_now:.3}, +{delta:.3}) + rising RHR"
                ));
            }
        }
        let smm_loss = prev.smm_kg - latest.smm_kg;
        let fat_loss = prev.body_fat_mass_kg - latest.body_fat_mass_kg;
        if smm_loss > 0.5 && smm_loss > fat_loss.max(0.0) {
            issues.push(format!(
                "SMM loss ({smm_loss:.1} kg) exceeds fat loss ({fat_loss:.1} kg) — Deload advised"
            ));
        }
        if !issues.is_empty() {
            chronic_inbody_active = true;
            flags.push(ReadinessFlag {
                id: "chronic_inbody".to_string(),
                domain: FlagDomain::ChronicInbody,
                label: "InBody Longitudinal".to_string(),
                severity: FlagSeverity::Warning,
                value_summary: issues.join("; "),
                detail: "Longitudinal BIA check for EIMD fluid retention and muscle preservation."
                    .to_string(),
                citation: "Multi-frequency BIA EIMD (2024, PMC11229765)".to_string(),
            });
        } else {
            flags.push(ReadinessFlag {
                id: "chronic_inbody".to_string(),
                domain: FlagDomain::ChronicInbody,
                label: "InBody Longitudinal".to_string(),
                severity: FlagSeverity::Clear,
                value_summary: format!(
                    "SMM {:.1} kg, ECW {:.3}",
                    latest.smm_kg,
                    latest.ecw_ratio.unwrap_or(0.0)
                ),
                detail: "Longitudinal ECW/TBW and SMM trends are stable.".to_string(),
                citation: "Multi-frequency BIA EIMD (2024, PMC11229765)".to_string(),
            });
        }
    }

    let daily_domain_count =
        usize::from(rhr_active) + usize::from(sleep_active) + usize::from(hooper_active);
    let status = if daily_domain_count >= 2 || hooper_extreme_count >= 2 {
        ReadinessStatus::Red
    } else if daily_domain_count == 1 || chronic_inbody_active {
        ReadinessStatus::Yellow
    } else {
        ReadinessStatus::Green
    };

    MultiFlagEvaluation {
        status,
        flags,
        calibration,
        ewma_7d,
        ewma_28d,
        energy_availability,
    }
}

pub fn apply_strength_loads_to_summaries(
    summaries: &mut [DailySummary],
    daily_strength: &BTreeMap<String, strength::DailyStrengthLoad>,
) {
    for summary in summaries.iter_mut() {
        if let Some(load) = daily_strength.get(&summary.date) {
            summary.muscular_load = load.muscular_load;
            summary.muscular_au = load.muscular_au;
            summary.strength_tonnage_kg = load.tonnage_kg;
            summary.strength_sets = load.working_sets;
            let (combined, level) = strength::combine_cardio_and_muscular_strain(
                summary.strain_score,
                load.muscular_au,
            );
            summary.combined_strain_score = combined;
            summary.combined_strain_level = level;
        } else {
            summary.muscular_load = 0.0;
            summary.muscular_au = 0.0;
            summary.strength_tonnage_kg = 0.0;
            summary.strength_sets = 0;
            summary.combined_strain_score = summary.strain_score;
            summary.combined_strain_level = summary.strain_level;
        }
    }
}

pub fn append_strength_context_flag(
    eval: &mut MultiFlagEvaluation,
    muscular_load_today: f64,
    strength_tonnage_today: f64,
    strength_sets_today: u32,
    mrv_exceeded_muscles: &[String],
) {
    use crate::domain::types::{FlagDomain, FlagSeverity, ReadinessFlag};
    if strength_sets_today == 0 && mrv_exceeded_muscles.is_empty() {
        return;
    }
    let has_mrv_breach = !mrv_exceeded_muscles.is_empty();
    let severity = if has_mrv_breach {
        FlagSeverity::Advisory
    } else {
        FlagSeverity::Clear
    };
    let value_summary = if has_mrv_breach {
        format!("MRV+: {}", mrv_exceeded_muscles.join(", "))
    } else {
        format!(
            "Load {:.0} · {} sets · {:.0} kg",
            muscular_load_today, strength_sets_today, strength_tonnage_today
        )
    };
    let detail = if has_mrv_breach {
        format!(
            "Weekly effective sets exceeded RP MRV landmarks for {}. Consider extra recovery or a deload.",
            mrv_exceeded_muscles.join(", ")
        )
    } else {
        "Muscular load captured from logged resistance sets (proximity to failure, systemic factor, relative volume). Integrated into combined strain alongside HR TRIMP.".to_string()
    };
    eval.flags.push(ReadinessFlag {
        id: "context_strength".to_string(),
        domain: FlagDomain::StrengthContext,
        label: "Strength & Muscular Load".to_string(),
        severity,
        value_summary,
        detail,
        citation: "WHOOP Muscular Load concept; RP Volume Landmarks (Israetel)".to_string(),
    });
}
