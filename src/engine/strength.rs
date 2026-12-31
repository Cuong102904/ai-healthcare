use crate::domain::strength::{
    Exercise, LoadBasis, MuscleGroup, SetType, StrengthSession, StrengthSet, VolumeZone,
};
use crate::domain::types::{DailyCheckin, DailySummary, DietStatus, InBodyScan, StrainLevel};
use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};

pub const STRAIN_SCALE_K: f64 = 35.0;
pub const STRAIN_REF_TRIMP: f64 = 300.0;
pub const MUSCULAR_OVERLAP_DISCOUNT: f64 = 0.75;

pub fn trimp_to_strain_score(raw_au: f64) -> f64 {
    if !raw_au.is_finite() || raw_au <= 0.0 {
        return 0.0;
    }
    // SCIENCE: Same Stevens/Borg logarithmic compression curve as engine::compute_daily_strain.
    (100.0 * (1.0_f64 + raw_au / STRAIN_SCALE_K).ln()
        / (1.0_f64 + STRAIN_REF_TRIMP / STRAIN_SCALE_K).ln())
    .clamp(0.0, 100.0)
}

pub fn strain_score_to_trimp_au(score: f64) -> f64 {
    if !score.is_finite() || score <= 0.0 {
        return 0.0;
    }
    let clamped = score.clamp(0.0, 100.0);
    let ref_ln = (1.0_f64 + STRAIN_REF_TRIMP / STRAIN_SCALE_K).ln();
    STRAIN_SCALE_K * (((clamped / 100.0) * ref_ln).exp() - 1.0)
}

pub fn classify_strain_level(score: f64) -> StrainLevel {
    if score < 30.0 {
        StrainLevel::Light
    } else if score < 60.0 {
        StrainLevel::Moderate
    } else if score < 80.0 {
        StrainLevel::High
    } else {
        StrainLevel::VeryHigh
    }
}

pub fn effective_load_kg(
    set: &StrengthSet,
    exercise: Option<&Exercise>,
    user_weight_kg: f64,
) -> f64 {
    let external = set.weight_kg.max(0.0);
    match exercise {
        Some(ex) if ex.load_basis == LoadBasis::BodyweightAdded || ex.is_bodyweight => {
            external + user_weight_kg.max(0.0) * ex.bw_multiplier
        }
        Some(ex) if matches!(ex.load_basis, LoadBasis::PerHand | LoadBasis::PerSide) => {
            external * ex.load_basis.tonnage_multiplier()
        }
        _ => external,
    }
}

pub fn estimate_e1rm_kg(
    effective_load: f64,
    reps: u32,
    rir: Option<u8>,
    set_type: SetType,
) -> Option<f64> {
    if !effective_load.is_finite()
        || effective_load <= 0.0
        || reps == 0
        || set_type == SetType::Warmup
        || reps > 12
    {
        return None;
    }
    let eff_rir = if set_type == SetType::Failure {
        0.0
    } else {
        f64::from(rir.unwrap_or(0).min(5))
    };
    if reps == 1 && eff_rir == 0.0 {
        return Some(effective_load);
    }
    // SCIENCE: Epley 1RM formula adjusted by Helms/Zourdos repetitions-in-reserve (RIR capped at 5).
    Some(effective_load * (1.0 + (f64::from(reps) + eff_rir) / 30.0))
}

pub fn set_muscular_au(set: &StrengthSet, exercise: Option<&Exercise>, user_weight_kg: f64) -> f64 {
    if !set.completed || !set.set_type.counts_as_effective() || set.reps == 0 {
        return 0.0;
    }
    // SCIENCE: Proximity-to-failure effort weighting paired with systemic lift complexity and relative volume load.
    let effort = match set.set_type {
        SetType::Failure => 1.0,
        SetType::Warmup => return 0.0,
        SetType::Working | SetType::Drop => match set.rir {
            Some(r) => (1.0 - 0.12 * f64::from(r.min(5))).clamp(0.40, 1.0),
            None => 0.78,
        },
    };
    let systemic = exercise.map_or(0.85, |e| e.muscular_load_factor);
    let eff_load = effective_load_kg(set, exercise, user_weight_kg);
    let rel_load = (eff_load * f64::from(set.reps) / user_weight_kg.max(40.0)).min(15.0);
    effort * systemic * 10.0 + rel_load * 0.35
}

pub fn combine_cardio_and_muscular_strain(
    cardio_strain: f64,
    muscular_au: f64,
) -> (f64, StrainLevel) {
    let clamped_cardio = cardio_strain.clamp(0.0, 100.0);
    if !muscular_au.is_finite() || muscular_au <= 0.0 {
        return (clamped_cardio, classify_strain_level(clamped_cardio));
    }
    let cardio_au = strain_score_to_trimp_au(clamped_cardio);
    // SCIENCE: Deduct 25% of overlapping cardiovascular/muscular AU via min(cardio, muscular) so combined strain equals full muscular_au at zero cardio HR, applies MUSCULAR_OVERLAP_DISCOUNT when cardio >= muscular, and stays strictly monotonic everywhere.
    let overlap_penalty = (1.0 - MUSCULAR_OVERLAP_DISCOUNT) * cardio_au.min(muscular_au);
    let combined_au = cardio_au + muscular_au - overlap_penalty;
    let combined_score = trimp_to_strain_score(combined_au);
    (combined_score, classify_strain_level(combined_score))
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SessionMetrics {
    pub working_sets: u32,
    pub total_reps: u32,
    pub tonnage_kg: f64,
    pub muscular_au: f64,
    pub muscular_load: f64,
    pub avg_rir: Option<f64>,
}

pub fn compute_session_metrics(
    session: &StrengthSession,
    exercises: &HashMap<String, Exercise>,
    user_weight_kg: f64,
) -> SessionMetrics {
    let mut working_sets: u32 = 0;
    let mut total_reps: u32 = 0;
    let mut tonnage_kg = 0.0;
    let mut muscular_au = 0.0;
    let mut rir_sum = 0.0;
    let mut rir_count: u32 = 0;

    for set in &session.sets {
        if !set.completed || !set.set_type.counts_as_effective() {
            continue;
        }
        let ex = exercises.get(&set.exercise_id);
        let eff_load = effective_load_kg(set, ex, user_weight_kg);
        working_sets = working_sets.saturating_add(1);
        total_reps = total_reps.saturating_add(set.reps);
        tonnage_kg += eff_load * f64::from(set.reps);
        muscular_au += set_muscular_au(set, ex, user_weight_kg);
        let recorded_rir = if set.set_type == SetType::Failure {
            Some(0.0)
        } else {
            set.rir.map(f64::from)
        };
        if let Some(r) = recorded_rir {
            rir_sum += r;
            rir_count = rir_count.saturating_add(1);
        }
    }

    let avg_rir = if rir_count > 0 {
        Some(rir_sum / f64::from(rir_count))
    } else {
        None
    };

    SessionMetrics {
        working_sets,
        total_reps,
        tonnage_kg,
        muscular_au,
        muscular_load: trimp_to_strain_score(muscular_au),
        avg_rir,
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DailyStrengthLoad {
    pub tonnage_kg: f64,
    pub working_sets: u32,
    pub muscular_au: f64,
    pub muscular_load: f64,
}

pub fn aggregate_daily_strength_loads(
    sessions: &[StrengthSession],
    exercises: &HashMap<String, Exercise>,
    user_weight_kg: f64,
) -> BTreeMap<String, DailyStrengthLoad> {
    let mut by_date: BTreeMap<String, DailyStrengthLoad> = BTreeMap::new();
    for session in sessions {
        let metrics = compute_session_metrics(session, exercises, user_weight_kg);
        let entry = by_date.entry(session.date.clone()).or_default();
        entry.tonnage_kg += metrics.tonnage_kg;
        entry.working_sets = entry.working_sets.saturating_add(metrics.working_sets);
        entry.muscular_au += metrics.muscular_au;
    }
    for load in by_date.values_mut() {
        load.muscular_load = trimp_to_strain_score(load.muscular_au);
    }
    by_date
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VolumeAction {
    StartMev,
    Add,
    Hold,
    Deload,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RecoveryFactor {
    pub label: String,
    pub delta: f64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeeklyRecoveryModifier {
    pub multiplier: f64,
    pub inbody_deload_cap: bool,
    pub factors: Vec<RecoveryFactor>,
    pub segmental_note: Option<String>,
}

pub struct RecoveryContext<'a> {
    pub summaries: &'a [DailySummary],
    pub checkins: &'a [DailyCheckin],
    pub inbody_scans: &'a [InBodyScan],
}

pub fn rir_stimulus_weight(rir: Option<u8>, set_type: SetType) -> f64 {
    // SCIENCE: Robinson et al. (2024) RIR-hypertrophy dose-response curve; 0-1 RIR yields full stimulus while >=5 RIR contributes negligible hypertrophy.
    match set_type {
        SetType::Warmup => 0.0,
        SetType::Failure => 1.0,
        SetType::Working | SetType::Drop => match rir {
            Some(0 | 1) => 1.0,
            Some(2) => 0.90,
            Some(3) => 0.75,
            Some(4) => 0.55,
            Some(_) => 0.0,
            None => 0.90,
        },
    }
}

fn round_half(val: f64) -> f64 {
    (val * 2.0).round() / 2.0
}

pub fn compute_weekly_recovery_modifier(ctx: &RecoveryContext<'_>) -> WeeklyRecoveryModifier {
    let mut mult = 1.0_f64;
    let mut factors: Vec<RecoveryFactor> = Vec::new();
    let mut inbody_deload_cap = false;

    let recent_sleep: Vec<&DailySummary> = ctx
        .summaries
        .iter()
        .filter(|s| s.sleep_minutes > 0.0)
        .take(7)
        .collect();

    let avg_sleep_h = if recent_sleep.is_empty() {
        0.0
    } else {
        recent_sleep
            .iter()
            .map(|s| s.sleep_minutes / 60.0)
            .sum::<f64>()
            / recent_sleep.len() as f64
    };

    if !recent_sleep.is_empty() {
        let mut score_sum = 0.0;
        let mut score_cnt = 0usize;
        for s in &recent_sleep {
            if let Some(ref sc) = s.sleep_score {
                score_sum += f64::from(sc.total);
                score_cnt += 1;
            }
        }
        let avg_score = if score_cnt > 0 {
            score_sum / score_cnt as f64
        } else {
            0.0
        };
        let bedtime_sd = recent_sleep
            .first()
            .and_then(|s| s.sleep_regularity.as_ref())
            .and_then(|r| r.bedtime_sd_min)
            .unwrap_or(0.0);

        // SCIENCE: 7-day exponential-decay sleep debt (tau=7d, eta=0.6 recovery efficiency) against 7.5h athletic sleep target.
        let decay = (-1.0_f64 / 7.0).exp();
        let mut debt = 0.0_f64;
        for s in recent_sleep.iter().rev() {
            let h = (s.sleep_minutes + crate::engine::NAP_DEBT_CREDIT_FACTOR * s.sleep_nap_minutes)
                / 60.0;
            if h < 7.5 {
                debt = debt * decay + (7.5 - h);
            } else {
                debt = (debt * decay - 0.6 * (h - 7.5)).max(0.0);
            }
        }

        if debt >= 5.0 || avg_sleep_h < 6.0 {
            mult -= 0.15;
            factors.push(RecoveryFactor {
                label: "Sleep Debt / Short Sleep".to_string(),
                delta: -0.15,
                detail: format!("Avg {avg_sleep_h:.1}h sleep, 7d debt {debt:.1}h"),
            });
        } else if avg_sleep_h < 6.7 || bedtime_sd > 60.0 {
            mult -= 0.07;
            factors.push(RecoveryFactor {
                label: "Suboptimal Sleep / Irregularity".to_string(),
                delta: -0.07,
                detail: format!("Avg {avg_sleep_h:.1}h sleep, bedtime SD {bedtime_sd:.0}m"),
            });
        } else if avg_sleep_h >= 7.5 && avg_score >= 80.0 {
            mult += 0.05;
            factors.push(RecoveryFactor {
                label: "Optimal Sleep Recovery".to_string(),
                delta: 0.05,
                detail: format!("Avg {avg_sleep_h:.1}h sleep, score {avg_score:.0}"),
            });
        }
    }

    let rhr_values: Vec<f64> = ctx.summaries.iter().filter_map(|s| s.hr_resting).collect();
    let rhr_elevated = if rhr_values.len() >= 4 {
        let latest_rhr = rhr_values[0];
        let prior = &rhr_values[1..];
        let baseline = prior.iter().sum::<f64>() / prior.len() as f64;
        latest_rhr - baseline >= 3.0
    } else {
        false
    };

    let latest_checkin = ctx.checkins.first();
    let hooper_elevated = latest_checkin.is_some_and(|c| c.fatigue >= 5 || c.soreness >= 5);
    if rhr_elevated || hooper_elevated {
        mult -= 0.10;
        let detail = match (rhr_elevated, hooper_elevated) {
            (true, true) => {
                "RHR >= +3 bpm above baseline and Hooper fatigue/soreness >= 5".to_string()
            }
            (true, false) => "RHR >= +3 bpm above prior baseline".to_string(),
            (false, true) => "Hooper fatigue or soreness >= 5/7".to_string(),
            (false, false) => String::new(),
        };
        factors.push(RecoveryFactor {
            label: "Elevated Fatigue / RHR".to_string(),
            delta: -0.10,
            detail,
        });
    }

    let ffm_kg = ctx
        .inbody_scans
        .first()
        .and_then(|s| s.ffm_kg.or(Some(s.weight_kg - s.body_fat_mass_kg)))
        .filter(|&v| v.is_finite() && v > 20.0);
    let latest_active_kcal = ctx
        .summaries
        .first()
        .map_or(0.0, |s| s.active_kcal.max(0.0));
    let ea = latest_checkin
        .and_then(|c| c.energy_intake_kcal)
        .zip(ffm_kg)
        .map(|(ei, ffm)| (ei - latest_active_kcal) / ffm);
    let diet_status = latest_checkin.and_then(|c| c.diet_status);

    if diet_status == Some(DietStatus::Deficit) || ea.is_some_and(|v| v < 25.0) {
        mult -= 0.10;
        let detail = if let Some(v) = ea.filter(|&v| v < 25.0) {
            format!("Low energy availability ({v:.1} kcal/kg FFM)")
        } else {
            "Caloric deficit logged in check-in".to_string()
        };
        factors.push(RecoveryFactor {
            label: "Caloric Deficit / Low EA".to_string(),
            delta: -0.10,
            detail,
        });
    } else if diet_status == Some(DietStatus::Surplus) && avg_sleep_h >= 7.0 {
        mult += 0.05;
        factors.push(RecoveryFactor {
            label: "Caloric Surplus".to_string(),
            delta: 0.05,
            detail: format!("Caloric surplus with {avg_sleep_h:.1}h avg sleep"),
        });
    }

    if ctx.inbody_scans.len() >= 2 {
        let latest = &ctx.inbody_scans[0];
        let prev = &ctx.inbody_scans[1];

        if let Some(cur_ecw) = latest.ecw_ratio {
            let ecw_delta = prev.ecw_ratio.map_or(0.0, |p| cur_ecw - p);
            if cur_ecw > 0.390 || ecw_delta >= 0.010 || (ecw_delta >= 0.006 && rhr_elevated) {
                inbody_deload_cap = true;
                factors.push(RecoveryFactor {
                    label: "InBody ECW/TBW Drift (EIMD)".to_string(),
                    delta: -0.20,
                    detail: format!("ECW/TBW {cur_ecw:.3} (delta {ecw_delta:+.3})"),
                });
            }
        }

        let smm_loss = prev.smm_kg - latest.smm_kg;
        let fat_loss = (prev.body_fat_mass_kg - latest.body_fat_mass_kg).max(0.0);
        if smm_loss > 0.5 && smm_loss > fat_loss {
            inbody_deload_cap = true;
            factors.push(RecoveryFactor {
                label: "InBody SMM Loss > Fat Loss".to_string(),
                delta: -0.20,
                detail: format!("SMM -{smm_loss:.2} kg vs fat -{fat_loss:.2} kg"),
            });
        }
    }

    let segmental_note = ctx.inbody_scans.first().and_then(|scan| {
        let sl = &scan.segmental_lean;
        let mut best: Option<(f64, String)> = None;
        if let (Some(l), Some(r)) = (sl.left_arm_kg, sl.right_arm_kg)
            && l > 0.0
            && r > 0.0
        {
            let diff_pct = (l - r).abs() / l.max(r) * 100.0;
            if diff_pct >= 6.0 {
                let (weak, strong) = if l < r {
                    ("Left Arm", "Right Arm")
                } else {
                    ("Right Arm", "Left Arm")
                };
                best = Some((
                    diff_pct,
                    format!(
                        "InBody Segmental: {weak} trails {strong} by {diff_pct:.1}% — consider +1–2 unilateral sets."
                    ),
                ));
            }
        }
        if let (Some(l), Some(r)) = (sl.left_leg_kg, sl.right_leg_kg)
            && l > 0.0
            && r > 0.0
        {
            let diff_pct = (l - r).abs() / l.max(r) * 100.0;
            if diff_pct >= 6.0 && best.as_ref().is_none_or(|(b, _)| diff_pct > *b) {
                let (weak, strong) = if l < r {
                    ("Left Leg", "Right Leg")
                } else {
                    ("Right Leg", "Left Leg")
                };
                best = Some((
                    diff_pct,
                    format!(
                        "InBody Segmental: {weak} trails {strong} by {diff_pct:.1}% — consider +1–2 unilateral sets."
                    ),
                ));
            }
        }
        best.map(|(_, msg)| msg)
    });

    let multiplier = if inbody_deload_cap {
        0.60
    } else {
        mult.clamp(0.70, 1.10)
    };

    WeeklyRecoveryModifier {
        multiplier,
        inbody_deload_cap,
        factors,
        segmental_note,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MuscleVolumeSummary {
    pub muscle: MuscleGroup,
    pub label: String,
    pub direct_sets: f64,
    pub indirect_sets: f64,
    pub effective_sets: f64,
    pub stimulus_weighted_sets: f64,
    pub tonnage_kg: f64,
    pub mev: f64,
    pub mav_low: f64,
    pub mav_high: f64,
    pub mrv: f64,
    pub base_mrv: f64,
    pub zone: VolumeZone,
    pub heatmap_intensity: f64,
    pub action: VolumeAction,
    pub action_reason: String,
}

fn determine_volume_action(
    effective_sets: f64,
    mev: f64,
    mav_low: f64,
    mrv: f64,
    inbody_deload_cap: bool,
) -> (VolumeAction, String) {
    if inbody_deload_cap {
        (
            VolumeAction::Deload,
            "InBody chronic guardrail active — deload to 0.60× MRV".to_string(),
        )
    } else if effective_sets > mrv {
        (
            VolumeAction::Deload,
            format!("Above personalized MRV ({effective_sets:.1} > {mrv:.1} sets)"),
        )
    } else if effective_sets == 0.0 && mev > 0.0 {
        (
            VolumeAction::StartMev,
            format!("Untrained this week — start at MEV ({mev:.0} sets)"),
        )
    } else if effective_sets < mav_low {
        (
            VolumeAction::Add,
            format!(
                "Below MAV ({effective_sets:.1} < {mav_low:.1} sets) — add 1–2 sets if recovering well"
            ),
        )
    } else {
        (
            VolumeAction::Hold,
            format!(
                "Inside MAV–MRV ({effective_sets:.1} / {mrv:.1} sets) — hold volume and progress load"
            ),
        )
    }
}

pub fn apply_personalized_landmarks(
    volumes: &mut [MuscleVolumeSummary],
    modifier: &WeeklyRecoveryModifier,
) {
    for v in volumes.iter_mut() {
        let scaled_mrv = round_half(v.base_mrv * modifier.multiplier).max(v.mev);
        let scaled_mav_low = round_half(v.mav_low * modifier.multiplier).clamp(v.mev, scaled_mrv);
        let scaled_mav_high =
            round_half(v.mav_high * modifier.multiplier).clamp(scaled_mav_low, scaled_mrv);
        v.mav_low = scaled_mav_low;
        v.mav_high = scaled_mav_high;
        v.mrv = scaled_mrv;
        v.zone = classify_volume_zone(v.effective_sets, v.mev, v.mav_low, v.mav_high, v.mrv);
        v.heatmap_intensity = if v.effective_sets <= 0.0 {
            0.0
        } else {
            (v.effective_sets / v.mrv.max(1.0)).clamp(0.08, 1.0)
        };
        let (action, reason) = determine_volume_action(
            v.effective_sets,
            v.mev,
            v.mav_low,
            v.mrv,
            modifier.inbody_deload_cap,
        );
        v.action = action;
        v.action_reason = reason;
    }
}

fn classify_volume_zone(
    effective_sets: f64,
    mev: f64,
    mav_low: f64,
    mav_high: f64,
    mrv: f64,
) -> VolumeZone {
    if effective_sets <= 0.0 {
        VolumeZone::Untrained
    } else if effective_sets < mev {
        VolumeZone::BelowMev
    } else if effective_sets < mav_low {
        VolumeZone::MevToMav
    } else if effective_sets <= mav_high {
        VolumeZone::OptimalMav
    } else if effective_sets <= mrv {
        VolumeZone::HighApproachingMrv
    } else {
        VolumeZone::AboveMrv
    }
}

pub fn compute_weekly_muscle_volumes(
    sessions: &[StrengthSession],
    exercises: &HashMap<String, Exercise>,
    user_weight_kg: f64,
) -> Vec<MuscleVolumeSummary> {
    let mut direct: HashMap<MuscleGroup, f64> = HashMap::new();
    let mut indirect: HashMap<MuscleGroup, f64> = HashMap::new();
    let mut stim_weighted: HashMap<MuscleGroup, f64> = HashMap::new();
    let mut tonnage: HashMap<MuscleGroup, f64> = HashMap::new();

    for session in sessions {
        for set in &session.sets {
            let counts_as_hard_set = set.completed
                && set.set_type.counts_as_effective()
                && set.reps > 0
                && (set.set_type == SetType::Failure || set.rir.is_none_or(|r| r <= 4));
            if !counts_as_hard_set {
                continue;
            }
            let Some(ex) = exercises.get(&set.exercise_id) else {
                continue;
            };
            let sw = rir_stimulus_weight(set.rir, set.set_type);
            let mut primary_seen: HashSet<MuscleGroup> = HashSet::new();
            let mut unique_primary: Vec<MuscleGroup> = Vec::with_capacity(ex.primary_muscles.len());
            for &m in &ex.primary_muscles {
                if primary_seen.insert(m) {
                    unique_primary.push(m);
                }
            }
            let eff_load = effective_load_kg(set, Some(ex), user_weight_kg);
            let set_tonnage = eff_load * f64::from(set.reps);
            let split_tonnage = if unique_primary.is_empty() {
                0.0
            } else {
                set_tonnage / unique_primary.len() as f64
            };
            for m in unique_primary {
                *direct.entry(m).or_insert(0.0) += 1.0;
                *stim_weighted.entry(m).or_insert(0.0) += sw;
                *tonnage.entry(m).or_insert(0.0) += split_tonnage;
            }
            // SCIENCE: Secondary movers receive 0.5 fractional effective set credit per hard compound set.
            let mut secondary_seen: HashSet<MuscleGroup> = HashSet::new();
            for &m in &ex.secondary_muscles {
                if primary_seen.contains(&m) || !secondary_seen.insert(m) {
                    continue;
                }
                *indirect.entry(m).or_insert(0.0) += 0.5;
                *stim_weighted.entry(m).or_insert(0.0) += 0.5 * sw;
            }
        }
    }

    MuscleGroup::ALL
        .into_iter()
        .map(|muscle| {
            let direct_sets = direct.get(&muscle).copied().unwrap_or(0.0);
            let indirect_sets = indirect.get(&muscle).copied().unwrap_or(0.0);
            let effective_sets = direct_sets + indirect_sets;
            let stimulus_weighted_sets = stim_weighted.get(&muscle).copied().unwrap_or(0.0);
            let tonnage_kg = tonnage.get(&muscle).copied().unwrap_or(0.0);
            let lm = muscle.landmarks();
            let zone =
                classify_volume_zone(effective_sets, lm.mev, lm.mav_low, lm.mav_high, lm.mrv);
            let heatmap_intensity = if effective_sets <= 0.0 {
                0.0
            } else {
                (effective_sets / lm.mrv.max(1.0)).clamp(0.08, 1.0)
            };
            let (action, action_reason) =
                determine_volume_action(effective_sets, lm.mev, lm.mav_low, lm.mrv, false);
            MuscleVolumeSummary {
                muscle,
                label: muscle.display_name().to_string(),
                direct_sets,
                indirect_sets,
                effective_sets,
                stimulus_weighted_sets,
                tonnage_kg,
                mev: lm.mev,
                mav_low: lm.mav_low,
                mav_high: lm.mav_high,
                mrv: lm.mrv,
                base_mrv: lm.mrv,
                zone,
                heatmap_intensity,
                action,
                action_reason,
            }
        })
        .collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExerciseHistoryPoint {
    pub date: String,
    pub best_e1rm_kg: Option<f64>,
    pub best_weight_kg: f64,
    pub tonnage_kg: f64,
    pub sets: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExerciseProgress {
    pub exercise_id: String,
    pub exercise_name: String,
    pub primary_muscles: Vec<MuscleGroup>,
    pub latest_e1rm_kg: Option<f64>,
    pub best_e1rm_kg: Option<f64>,
    pub best_weight_kg: f64,
    pub history: Vec<ExerciseHistoryPoint>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PreviousSetHint {
    pub set_order: u32,
    pub set_type: SetType,
    pub weight_kg: f64,
    pub reps: u32,
    pub rir: Option<u8>,
}

pub fn compute_exercise_progress(
    sessions: &[StrengthSession],
    exercises: &HashMap<String, Exercise>,
    user_weight_kg: f64,
) -> Vec<ExerciseProgress> {
    let mut grouped: HashMap<String, BTreeMap<String, ExerciseHistoryPoint>> = HashMap::new();

    for session in sessions {
        for set in &session.sets {
            if !set.completed || !set.set_type.counts_as_effective() || set.reps == 0 {
                continue;
            }
            let ex = exercises.get(&set.exercise_id);
            let eff_load = effective_load_kg(set, ex, user_weight_kg);
            let e1rm = estimate_e1rm_kg(eff_load, set.reps, set.rir, set.set_type);
            let point = grouped
                .entry(set.exercise_id.clone())
                .or_default()
                .entry(session.date.clone())
                .or_insert_with(|| ExerciseHistoryPoint {
                    date: session.date.clone(),
                    best_e1rm_kg: None,
                    best_weight_kg: 0.0,
                    tonnage_kg: 0.0,
                    sets: 0,
                });
            if let Some(val) = e1rm {
                point.best_e1rm_kg = Some(point.best_e1rm_kg.map_or(val, |cur| cur.max(val)));
            }
            if eff_load > point.best_weight_kg {
                point.best_weight_kg = eff_load;
            }
            point.tonnage_kg += eff_load * f64::from(set.reps);
            point.sets = point.sets.saturating_add(1);
        }
    }

    let mut progress: Vec<ExerciseProgress> = grouped
        .into_iter()
        .map(|(exercise_id, dates)| {
            let history: Vec<ExerciseHistoryPoint> = dates.into_values().collect();
            let latest_e1rm_kg = history.iter().rev().find_map(|p| p.best_e1rm_kg);
            let best_e1rm_kg = history
                .iter()
                .filter_map(|p| p.best_e1rm_kg)
                .max_by(|a, b| a.total_cmp(b));
            let best_weight_kg = history
                .iter()
                .map(|p| p.best_weight_kg)
                .fold(0.0_f64, f64::max);
            let (exercise_name, primary_muscles) = match exercises.get(&exercise_id) {
                Some(ex) => (ex.name.clone(), ex.primary_muscles.clone()),
                None => (exercise_id.clone(), Vec::new()),
            };
            ExerciseProgress {
                exercise_id,
                exercise_name,
                primary_muscles,
                latest_e1rm_kg,
                best_e1rm_kg,
                best_weight_kg,
                history,
            }
        })
        .collect();

    progress.sort_by(|a, b| {
        let a_last = a.history.last().map_or("", |p| p.date.as_str());
        let b_last = b.history.last().map_or("", |p| p.date.as_str());
        b_last
            .cmp(a_last)
            .then_with(|| a.exercise_name.cmp(&b.exercise_name))
    });

    progress
}

pub fn compute_previous_sets_by_exercise(
    sessions: &[StrengthSession],
) -> BTreeMap<String, Vec<PreviousSetHint>> {
    type LatestEntry<'a> = ((&'a str, &'a str, &'a str), Vec<PreviousSetHint>);
    let mut latest: BTreeMap<String, LatestEntry<'_>> = BTreeMap::new();

    for session in sessions {
        let key = (
            session.date.as_str(),
            session.updated_at.as_str(),
            session.id.as_str(),
        );
        let mut by_ex: HashMap<&str, Vec<&StrengthSet>> = HashMap::new();
        for set in &session.sets {
            if set.completed {
                by_ex.entry(set.exercise_id.as_str()).or_default().push(set);
            }
        }
        for (ex_id, mut sets) in by_ex {
            let should_replace = latest
                .get(ex_id)
                .is_none_or(|(prev_key, _)| key > *prev_key);
            if should_replace {
                sets.sort_by_key(|s| (s.exercise_order, s.set_order, s.id));
                let hints = sets
                    .into_iter()
                    .map(|s| PreviousSetHint {
                        set_order: s.set_order,
                        set_type: s.set_type,
                        weight_kg: s.weight_kg,
                        reps: s.reps,
                        rir: s.rir,
                    })
                    .collect();
                latest.insert(ex_id.to_string(), (key, hints));
            }
        }
    }

    latest.into_iter().map(|(k, (_, v))| (k, v)).collect()
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeeklyTrendPoint {
    pub week_start: String,
    pub sessions: u32,
    pub working_sets: u32,
    pub tonnage_kg: f64,
    pub muscular_load: f64,
}

pub fn iso_week_bounds(date: NaiveDate) -> (NaiveDate, NaiveDate) {
    let days_from_monday = i64::from(date.weekday().num_days_from_monday());
    let start = date - Duration::days(days_from_monday);
    let end = start + Duration::days(6);
    (start, end)
}

pub fn compute_weekly_trend(
    sessions: &[StrengthSession],
    exercises: &HashMap<String, Exercise>,
    user_weight_kg: f64,
    anchor_week_start: NaiveDate,
    weeks: usize,
) -> Vec<WeeklyTrendPoint> {
    if weeks == 0 {
        return Vec::new();
    }
    let anchor = iso_week_bounds(anchor_week_start).0;
    let mut week_starts: BTreeMap<NaiveDate, (u32, u32, f64, BTreeMap<String, f64>)> =
        BTreeMap::new();
    for i in (0..weeks).rev() {
        let start = anchor - Duration::days((i as i64) * 7);
        week_starts.insert(start, (0, 0, 0.0, BTreeMap::new()));
    }

    for session in sessions {
        let Ok(date) = NaiveDate::parse_from_str(&session.date, "%Y-%m-%d") else {
            continue;
        };
        let ws = iso_week_bounds(date).0;
        let Some((sess_count, working_sets, tonnage_kg, daily_au)) = week_starts.get_mut(&ws)
        else {
            continue;
        };
        let metrics = compute_session_metrics(session, exercises, user_weight_kg);
        *sess_count = sess_count.saturating_add(1);
        *working_sets = working_sets.saturating_add(metrics.working_sets);
        *tonnage_kg += metrics.tonnage_kg;
        *daily_au.entry(session.date.clone()).or_insert(0.0) += metrics.muscular_au;
    }

    week_starts
        .into_iter()
        .map(|(ws, (sessions, working_sets, tonnage_kg, daily_au))| {
            // SCIENCE: Weekly muscular load sums each day's compressed 0-100 daily muscular strain score so multi-session days avoid double-counting while weekly load scales additively.
            let muscular_load = daily_au
                .into_values()
                .map(trimp_to_strain_score)
                .sum::<f64>();
            WeeklyTrendPoint {
                week_start: ws.format("%Y-%m-%d").to_string(),
                sessions,
                working_sets,
                tonnage_kg,
                muscular_load,
            }
        })
        .collect()
}
