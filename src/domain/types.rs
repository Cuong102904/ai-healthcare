use chrono::{DateTime, FixedOffset, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub const VIETNAM_OFFSET_SECONDS: i32 = 7 * 3600;

#[derive(Debug, Clone, Copy, PartialEq, PartialOrd, Serialize, Deserialize)]
pub struct Kilocalories(f64);

impl Kilocalories {
    pub fn new(value: f64) -> Self {
        Self(value.max(0.0))
    }

    pub fn value(self) -> f64 {
        self.0
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct EnergyPayload {
    // INVARIANT: Always deserialize inKilocalories; Health Connect inCalories is 1000x small calories.
    #[serde(rename = "inKilocalories")]
    pub in_kilocalories: f64,
}

impl From<EnergyPayload> for Kilocalories {
    fn from(payload: EnergyPayload) -> Self {
        Self::new(payload.in_kilocalories)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct LocalDate(NaiveDate);

impl LocalDate {
    pub fn from_utc(utc: DateTime<Utc>) -> Self {
        let offset = FixedOffset::east_opt(VIETNAM_OFFSET_SECONDS).unwrap_or_else(|| {
            DateTime::<Utc>::UNIX_EPOCH
                .fixed_offset()
                .offset()
                .to_owned()
        });
        Self(utc.with_timezone(&offset).date_naive())
    }

    pub fn parse(s: &str) -> Result<Self, chrono::ParseError> {
        Ok(Self(NaiveDate::parse_from_str(s, "%Y-%m-%d")?))
    }

    pub fn from_naive(date: NaiveDate) -> Self {
        Self(date)
    }

    pub fn as_naive(self) -> NaiveDate {
        self.0
    }

    pub fn today_vietnam() -> Self {
        Self::from_utc(Utc::now())
    }
}

impl std::fmt::Display for LocalDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0.format("%Y-%m-%d"))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Sex {
    Male,
    Female,
}

impl Sex {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Male => "male",
            Self::Female => "female",
        }
    }

    pub fn parse(s: &str) -> Self {
        match s.to_lowercase().as_str() {
            "female" => Self::Female,
            _ => Self::Male,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UserProfile {
    pub age: u8,
    pub sex: Sex,
    pub height_cm: f64,
    pub weight_kg: f64,
    pub resting_hr_baseline: Option<f64>,
    pub bmr_kcal: f64,
    pub daily_step_goal: u32,
    pub updated_at: String,
}

impl Default for UserProfile {
    fn default() -> Self {
        Self {
            age: 23,
            sex: Sex::Male,
            height_cm: 175.0,
            weight_kg: 78.4,
            resting_hr_baseline: None,
            bmr_kcal: 1771.0,
            daily_step_goal: 8000,
            updated_at: Utc::now().to_rfc3339(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RawRecord {
    pub id: String,
    pub record_type: String,
    pub start_time: String,
    pub end_time: Option<String>,
    pub app_origin: String,
    pub payload_json: String,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HrSample {
    pub timestamp: DateTime<Utc>,
    pub bpm: f64,
    pub is_high_res: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeduplicatedHrStream {
    samples: Vec<HrSample>,
}

impl DeduplicatedHrStream {
    pub fn from_samples(raw: Vec<HrSample>) -> Self {
        let mut by_ts: BTreeMap<i64, HrSample> = BTreeMap::new();
        for sample in raw {
            if !sample.bpm.is_finite() || sample.bpm <= 20.0 || sample.bpm >= 250.0 {
                continue;
            }
            let ts = sample.timestamp.timestamp();
            by_ts
                .entry(ts)
                .and_modify(|existing| {
                    if sample.is_high_res && !existing.is_high_res {
                        *existing = sample;
                    }
                })
                .or_insert(sample);
        }
        Self {
            samples: by_ts.into_values().collect(),
        }
    }

    pub fn samples(&self) -> &[HrSample] {
        &self.samples
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StepTier {
    Sedentary,
    LowActive,
    SomewhatActive,
    Active,
    HighlyActive,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RestingHrSource {
    HealthConnectRhr,
    NocturnalProxy,
    QuiescentDaytimeProxy,
    ProfileBaseline,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrainMethod {
    BanisterTrimp,
    EdwardsTrimp,
    AmbulatoryFallback,
    Unavailable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum StrainLevel {
    Light,
    Moderate,
    High,
    VeryHigh,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ReadinessStatus {
    CollectingBaseline,
    Green,
    Yellow,
    Red,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConfidenceLevel {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct HrZonesMinutes {
    pub z0_below_50: f64,
    pub z1_50_60: f64,
    pub z2_60_70: f64,
    pub z3_70_80: f64,
    pub z4_80_90: f64,
    pub z5_90_plus: f64,
    pub method: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SleepSegment {
    pub start_ts: i64,
    pub end_ts: i64,
    pub state: u8,
}

fn default_strain_level() -> StrainLevel {
    StrainLevel::Light
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DailySummary {
    pub date: String,
    pub total_steps: u32,
    pub step_tier: StepTier,
    pub step_goal_pct: f64,
    pub is_partial_day: bool,
    pub active_kcal: f64,
    pub hr_min: Option<f64>,
    pub hr_avg: Option<f64>,
    pub hr_max: Option<f64>,
    pub hr_max_estimated: f64,
    pub hr_resting: Option<f64>,
    pub hr_resting_source: RestingHrSource,
    pub hr_covered_minutes: f64,
    pub hr_zones: HrZonesMinutes,
    pub exercise_minutes: f64,
    pub sleep_minutes: f64,
    pub sleep_deep_minutes: f64,
    pub sleep_light_minutes: f64,
    pub sleep_rem_minutes: f64,
    #[serde(default)]
    pub sleep_awake_minutes: f64,
    #[serde(default)]
    pub sleep_awake_count: u32,
    #[serde(default)]
    pub sleep_breath_quality: Option<u32>,
    #[serde(default)]
    pub sleep_bedtime: Option<i64>,
    #[serde(default)]
    pub sleep_wakeup: Option<i64>,
    #[serde(default)]
    pub sleep_segments: Vec<SleepSegment>,
    #[serde(default)]
    pub sleep_regularity: Option<SleepRegularity>,
    #[serde(default)]
    pub sleep_score: Option<SleepScoreBreakdown>,
    #[serde(default)]
    pub sleep_is_override: bool,
    #[serde(default)]
    pub sleep_nap_minutes: f64,
    #[serde(default)]
    pub sleep_nap_start: Option<i64>,
    #[serde(default)]
    pub sleep_nap_end: Option<i64>,
    pub spo2_avg: Option<f64>,
    pub spo2_min: Option<f64>,
    pub stress_avg: Option<f64>,
    pub strain_score: f64,
    pub strain_level: StrainLevel,
    pub strain_method: StrainMethod,
    #[serde(default)]
    pub muscular_load: f64,
    #[serde(default)]
    pub muscular_au: f64,
    #[serde(default)]
    pub combined_strain_score: f64,
    #[serde(default = "default_strain_level")]
    pub combined_strain_level: StrainLevel,
    #[serde(default)]
    pub strength_tonnage_kg: f64,
    #[serde(default)]
    pub strength_sets: u32,
    pub is_valid_baseline_day: bool,
    pub baseline_days_count: u32,
    pub readiness_status: ReadinessStatus,
    pub confidence_level: ConfidenceLevel,
    pub readiness_reasons: Vec<String>,
    pub computed_at: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SleepRegularity {
    pub baseline_nights: u32,
    pub bedtime_delta_min: Option<f64>,
    pub wakeup_delta_min: Option<f64>,
    pub bedtime_sd_min: Option<f64>,
    pub wakeup_sd_min: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SleepScoreBreakdown {
    pub total: u32,
    pub duration_pts: u32,
    pub consistency_pts: u32,
    pub continuity_pts: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SleepOverride {
    pub date: String,
    pub bedtime_ts: i64,
    pub wakeup_ts: i64,
    #[serde(default)]
    pub awake_minutes: f64,
    #[serde(default)]
    pub nap_minutes: f64,
    #[serde(default)]
    pub nap_start_ts: Option<i64>,
    #[serde(default)]
    pub nap_end_ts: Option<i64>,
    #[serde(default)]
    pub notes: String,
}

impl SleepOverride {
    pub fn validate(&self) -> Result<(), String> {
        if NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").is_err() {
            return Err("date must be YYYY-MM-DD".to_string());
        }
        if self.wakeup_ts <= self.bedtime_ts {
            return Err("wakeup_ts must be after bedtime_ts".to_string());
        }
        let span_min = (self.wakeup_ts - self.bedtime_ts) as f64 / 60.0;
        if !(60.0..=1080.0).contains(&span_min) {
            return Err("sleep span must be between 60 and 1080 minutes".to_string());
        }
        if !self.awake_minutes.is_finite() || !(0.0..=300.0).contains(&self.awake_minutes) {
            return Err("awake_minutes must be between 0 and 300".to_string());
        }
        if !self.nap_minutes.is_finite() || !(0.0..=180.0).contains(&self.nap_minutes) {
            return Err("nap_minutes must be between 0 and 180".to_string());
        }
        match (self.nap_start_ts, self.nap_end_ts) {
            (Some(ns), Some(ne)) => {
                if ne <= ns {
                    return Err("nap_end_ts must be after nap_start_ts".to_string());
                }
                let nap_span = (ne - ns) as f64 / 60.0;
                if !(5.0..=180.0).contains(&nap_span) {
                    return Err("nap span must be between 5 and 180 minutes".to_string());
                }
            }
            (Some(_), None) | (None, Some(_)) => {
                return Err("nap_start_ts and nap_end_ts must both be set".to_string());
            }
            (None, None) => {}
        }
        if self.notes.len() > 300 {
            return Err("notes must be 300 characters or fewer".to_string());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SegmentalLean {
    pub right_arm_kg: Option<f64>,
    pub left_arm_kg: Option<f64>,
    pub trunk_kg: Option<f64>,
    pub right_leg_kg: Option<f64>,
    pub left_leg_kg: Option<f64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SegmentalFat {
    pub right_arm_kg: Option<f64>,
    pub right_arm_pct: Option<f64>,
    pub left_arm_kg: Option<f64>,
    pub left_arm_pct: Option<f64>,
    pub trunk_kg: Option<f64>,
    pub trunk_pct: Option<f64>,
    pub right_leg_kg: Option<f64>,
    pub right_leg_pct: Option<f64>,
    pub left_leg_kg: Option<f64>,
    pub left_leg_pct: Option<f64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct InBodyScan {
    pub test_date: String,
    pub weight_kg: f64,
    pub smm_kg: f64,
    pub body_fat_mass_kg: f64,
    pub pbf_pct: f64,
    pub bmi: Option<f64>,
    pub ffm_kg: Option<f64>,
    pub tbw_l: Option<f64>,
    pub icw_l: Option<f64>,
    pub ecw_l: Option<f64>,
    pub ecw_ratio: Option<f64>,
    pub bmr_kcal: f64,
    pub visceral_fat_level: Option<u32>,
    pub whr: Option<f64>,
    pub smi: Option<f64>,
    pub inbody_score: Option<u32>,
    pub target_weight_kg: Option<f64>,
    pub weight_control_kg: Option<f64>,
    pub fat_control_kg: Option<f64>,
    pub muscle_control_kg: Option<f64>,
    #[serde(default)]
    pub segmental_lean: SegmentalLean,
    #[serde(default)]
    pub segmental_fat: SegmentalFat,
}

impl InBodyScan {
    pub fn validate(&self) -> Result<(), String> {
        let valid_date = NaiveDate::parse_from_str(&self.test_date, "%Y-%m-%d").is_ok()
            || chrono::NaiveDateTime::parse_from_str(&self.test_date, "%Y-%m-%dT%H:%M").is_ok()
            || chrono::NaiveDateTime::parse_from_str(&self.test_date, "%Y-%m-%d %H:%M").is_ok();
        if !valid_date {
            return Err("test_date must be YYYY-MM-DD or YYYY-MM-DDTHH:MM".to_string());
        }
        let checks = [
            ("weight_kg", self.weight_kg, 25.0, 250.0),
            ("smm_kg", self.smm_kg, 10.0, 100.0),
            ("body_fat_mass_kg", self.body_fat_mass_kg, 1.0, 150.0),
            ("pbf_pct", self.pbf_pct, 2.0, 70.0),
            ("bmr_kcal", self.bmr_kcal, 800.0, 4500.0),
        ];
        for (name, val, min, max) in checks {
            if !val.is_finite() || val < min || val > max {
                return Err(format!("{name} must be between {min} and {max}"));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DietStatus {
    Deficit,
    Maintenance,
    Surplus,
}

impl DietStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            DietStatus::Deficit => "deficit",
            DietStatus::Maintenance => "maintenance",
            DietStatus::Surplus => "surplus",
        }
    }

    pub fn parse_opt(raw: Option<&str>) -> Option<Self> {
        match raw {
            Some("deficit") => Some(DietStatus::Deficit),
            Some("maintenance") => Some(DietStatus::Maintenance),
            Some("surplus") => Some(DietStatus::Surplus),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct DailyCheckin {
    pub date: String,
    pub fatigue: u8,
    pub soreness: u8,
    pub sleep_quality: u8,
    pub stress: u8,
    pub session_rpe: Option<u8>,
    pub session_duration_min: Option<u32>,
    pub energy_intake_kcal: Option<f64>,
    pub diet_status: Option<DietStatus>,
    pub hrv_rmssd: Option<f64>,
}

impl DailyCheckin {
    pub fn validate(&self) -> Result<(), String> {
        if NaiveDate::parse_from_str(&self.date, "%Y-%m-%d").is_err() {
            return Err("date must be YYYY-MM-DD".to_string());
        }
        for (name, val) in [
            ("fatigue", self.fatigue),
            ("soreness", self.soreness),
            ("sleep_quality", self.sleep_quality),
            ("stress", self.stress),
        ] {
            if !(1..=7).contains(&val) {
                return Err(format!("{name} must be between 1 and 7"));
            }
        }
        if let Some(rpe) = self.session_rpe
            && !(1..=10).contains(&rpe)
        {
            return Err("session_rpe must be between 1 and 10".to_string());
        }
        if let Some(ei) = self.energy_intake_kcal
            && (!ei.is_finite() || !(0.0..=15000.0).contains(&ei))
        {
            return Err("energy_intake_kcal must be between 0 and 15000".to_string());
        }
        if let Some(hrv) = self.hrv_rmssd
            && (!hrv.is_finite() || hrv <= 0.0 || hrv > 300.0)
        {
            return Err("hrv_rmssd must be > 0 and <= 300".to_string());
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum FlagSeverity {
    Clear,
    Advisory,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FlagDomain {
    DailyRhr,
    DailySleep,
    DailyHooper,
    ContextLoadEa,
    StrengthContext,
    ChronicInbody,
    FutureHrv,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ReadinessFlag {
    pub id: String,
    pub domain: FlagDomain,
    pub label: String,
    pub severity: FlagSeverity,
    pub value_summary: String,
    pub detail: String,
    pub citation: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct CalibrationStatus {
    pub is_calibrating: bool,
    pub days_collected: usize,
    pub target_days: usize,
}
