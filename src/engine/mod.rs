use crate::domain::types::{
    ConfidenceLevel, DailySummary, DeduplicatedHrStream, EnergyPayload, HrSample, HrZonesMinutes,
    Kilocalories, LocalDate, RawRecord, ReadinessStatus, RestingHrSource, Sex, SleepSegment,
    StepTier, StrainLevel, StrainMethod, UserProfile,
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
            spo2_avg,
            spo2_min,
            stress_avg,
            strain_score,
            strain_level,
            strain_method,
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
