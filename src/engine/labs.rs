use crate::domain::labs::{
    BiomarkerCode, BiomarkerGroup, LabObservation, SupplementCode, SupplementSnapshotItem,
    UnitSystem, UserSupplement,
};
use chrono::NaiveDate;
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FreshnessState {
    Fresh,
    Aging,
    Stale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RefStatus {
    Low,
    Normal,
    High,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum RcvTrend {
    IncreasedMeaningful,
    DecreasedMeaningful,
    WithinBiologicalVariation,
    NoPrior,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InsightSeverity {
    Critical,
    Warning,
    Context,
    Info,
}

#[derive(Debug, Clone, Serialize)]
pub struct LabInsightCard {
    pub id: String,
    pub severity: InsightSeverity,
    pub tier: u8,
    pub title: String,
    pub summary: String,
    pub evidence_points: Vec<String>,
    pub action: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct PreLabChecklistItem {
    pub title: String,
    pub detail: String,
    pub triggered_by: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct EffectiveBiomarkerRow {
    pub code: BiomarkerCode,
    pub name: &'static str,
    pub group: BiomarkerGroup,
    pub group_label: &'static str,
    pub si_unit: &'static str,
    pub us_unit: &'static str,
    pub latest: Option<LabObservation>,
    pub latest_us_value: Option<f64>,
    pub effective_ref_low_si: f64,
    pub effective_ref_high_si: f64,
    pub effective_ref_low_us: f64,
    pub effective_ref_high_us: f64,
    pub ref_status: Option<RefStatus>,
    pub freshness: Option<FreshnessState>,
    pub age_days: Option<i64>,
    pub rcv_trend: RcvTrend,
    pub pct_change: Option<f64>,
    pub history_count: usize,
}

#[derive(Debug, Clone, Serialize)]
pub struct DerivedMetrics {
    pub tg_hdl_ratio_si: Option<f64>,
    pub tyg_index: Option<f64>,
    pub smm_vfa_ratio: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LabEvaluationContext {
    pub today: NaiveDate,
    pub recent_heavy_strength_dates: Vec<NaiveDate>,
    pub latest_inbody_smm_kg: Option<f64>,
    pub latest_inbody_vfa_cm2: Option<f64>,
}

#[derive(Debug, Clone, Serialize)]
pub struct LabsDashboardResponse {
    pub suppress_push_coaching: bool,
    pub critical_banner: Option<String>,
    pub effective_profile: Vec<EffectiveBiomarkerRow>,
    pub insights: Vec<LabInsightCard>,
    pub pre_lab_checklist: Vec<PreLabChecklistItem>,
    pub active_supplements: Vec<UserSupplement>,
    pub derived: DerivedMetrics,
}

fn has_snapshot_supplement(
    snapshot: &[SupplementSnapshotItem],
    code: SupplementCode,
) -> Option<Option<f64>> {
    snapshot
        .iter()
        .find(|s| s.code == code)
        .map(|s| s.daily_dose)
}

fn compute_freshness(age_days: i64, fresh_days: i64, stale_days: i64) -> FreshnessState {
    if age_days <= fresh_days {
        FreshnessState::Fresh
    } else if age_days <= stale_days {
        FreshnessState::Aging
    } else {
        FreshnessState::Stale
    }
}

fn compute_rcv_trend(
    latest_si: f64,
    prior_si: f64,
    rcv_up_pct: f64,
    rcv_down_pct: f64,
) -> (RcvTrend, f64) {
    if prior_si <= 0.0 {
        return (RcvTrend::NoPrior, 0.0);
    }
    let pct = ((latest_si - prior_si) / prior_si) * 100.0;
    let trend = if pct >= rcv_up_pct {
        RcvTrend::IncreasedMeaningful
    } else if pct <= -rcv_down_pct {
        RcvTrend::DecreasedMeaningful
    } else {
        RcvTrend::WithinBiologicalVariation
    };
    (trend, (pct * 10.0).round() / 10.0)
}

pub fn evaluate_labs(
    all_observations: &[LabObservation],
    active_supplements: &[UserSupplement],
    ctx: &LabEvaluationContext,
) -> LabsDashboardResponse {
    let mut grouped: HashMap<BiomarkerCode, Vec<&LabObservation>> = HashMap::new();
    for obs in all_observations {
        grouped.entry(obs.biomarker).or_default().push(obs);
    }
    for list in grouped.values_mut() {
        list.sort_by(|a, b| {
            b.collected_at
                .cmp(&a.collected_at)
                .then_with(|| b.created_at.cmp(&a.created_at))
        });
    }

    let mut effective_profile = Vec::with_capacity(BiomarkerCode::ALL.len());
    let mut latest_map: HashMap<BiomarkerCode, (&LabObservation, FreshnessState, RefStatus)> =
        HashMap::new();
    let mut prior_map: HashMap<BiomarkerCode, &LabObservation> = HashMap::new();

    for code in BiomarkerCode::ALL {
        let spec = code.spec();
        let history = grouped.get(&code);
        let history_count = history.map_or(0, Vec::len);
        let latest = history.and_then(|v| v.first()).copied();
        let prior = history.and_then(|v| v.get(1)).copied();

        let ref_low_si = latest
            .and_then(|o| o.ref_low_si)
            .unwrap_or(spec.default_ref_low_si);
        let ref_high_si = latest
            .and_then(|o| o.ref_high_si)
            .unwrap_or(spec.default_ref_high_si);

        let (ref_status, freshness, age_days, rcv_trend, pct_change, latest_us_value) =
            if let Some(obs) = latest {
                let status = if obs.value_si < ref_low_si {
                    RefStatus::Low
                } else if obs.value_si > ref_high_si {
                    RefStatus::High
                } else {
                    RefStatus::Normal
                };
                let age = NaiveDate::parse_from_str(&obs.collected_at, "%Y-%m-%d")
                    .ok()
                    .map(|d| (ctx.today - d).num_days().max(0))
                    .unwrap_or(0);
                let fresh = compute_freshness(age, spec.fresh_days, spec.stale_days);
                let (trend, pct) = if let Some(prev) = prior {
                    let (t, p) = compute_rcv_trend(
                        obs.value_si,
                        prev.value_si,
                        spec.rcv_up_pct,
                        spec.rcv_down_pct,
                    );
                    (t, Some(p))
                } else {
                    (RcvTrend::NoPrior, None)
                };
                latest_map.insert(code, (obs, fresh, status));
                if let Some(prev) = prior {
                    prior_map.insert(code, prev);
                }
                (
                    Some(status),
                    Some(fresh),
                    Some(age),
                    trend,
                    pct,
                    Some((spec.from_si(obs.value_si, UnitSystem::Us) * 100.0).round() / 100.0),
                )
            } else {
                (None, None, None, RcvTrend::NoPrior, None, None)
            };

        effective_profile.push(EffectiveBiomarkerRow {
            code,
            name: spec.name,
            group: spec.group,
            group_label: spec.group.label(),
            si_unit: spec.si_unit,
            us_unit: spec.us_unit,
            latest: latest.cloned(),
            latest_us_value,
            effective_ref_low_si: ref_low_si,
            effective_ref_high_si: ref_high_si,
            effective_ref_low_us: (spec.from_si(ref_low_si, UnitSystem::Us) * 100.0).round()
                / 100.0,
            effective_ref_high_us: (spec.from_si(ref_high_si, UnitSystem::Us) * 100.0).round()
                / 100.0,
            ref_status,
            freshness,
            age_days,
            rcv_trend,
            pct_change,
            history_count,
        });
    }

    let mut insights: Vec<LabInsightCard> = Vec::new();
    let mut suppress_push_coaching = false;
    let mut critical_reasons: Vec<String> = Vec::new();

    if let Some((ck, fresh, _)) = latest_map.get(&BiomarkerCode::CreatineKinase)
        && *fresh != FreshnessState::Stale
        && ck.value_si >= 1000.0
    {
        suppress_push_coaching = true;
        let severe = ck.value_si >= 5000.0;
        let msg = if severe {
            format!(
                "CK is critically elevated ({:.0} U/L ≥ 5,000 U/L — rhabdomyolysis risk).",
                ck.value_si
            )
        } else {
            format!(
                "CK is markedly elevated ({:.0} U/L ≥ 1,000 U/L).",
                ck.value_si
            )
        };
        critical_reasons.push(msg.clone());
        insights.push(LabInsightCard {
            id: "critical_ck".into(),
            severity: InsightSeverity::Critical,
            tier: 1,
            title: "Markedly Elevated Creatine Kinase (CK)".into(),
            summary: msg,
            evidence_points: vec![format!("CK: {:.0} U/L on {}", ck.value_si, ck.collected_at)],
            action: "Pause high-intensity training and seek prompt medical evaluation, especially if experiencing severe muscle pain or dark urine.".into(),
        });
    }

    if let Some((hb, fresh, _)) = latest_map.get(&BiomarkerCode::Hemoglobin)
        && *fresh != FreshnessState::Stale
        && hb.value_si < 90.0
    {
        suppress_push_coaching = true;
        let msg = format!(
            "Hemoglobin is critically low ({:.1} g/L < 90 g/L).",
            hb.value_si
        );
        critical_reasons.push(msg.clone());
        insights.push(LabInsightCard {
            id: "critical_hb".into(),
            severity: InsightSeverity::Critical,
            tier: 1,
            title: "Severe Anemia Signal".into(),
            summary: msg,
            evidence_points: vec![format!(
                "Hemoglobin: {:.1} g/L on {}",
                hb.value_si, hb.collected_at
            )],
            action: "Seek prompt medical evaluation before resuming strenuous training.".into(),
        });
    }

    if let Some((gluc, fresh, _)) = latest_map.get(&BiomarkerCode::FastingGlucose)
        && *fresh != FreshnessState::Stale
        && (gluc.value_si < 3.0 || gluc.value_si > 13.9)
    {
        suppress_push_coaching = true;
        let msg = format!(
            "Fasting Glucose is in a critical range ({:.2} mmol/L).",
            gluc.value_si
        );
        critical_reasons.push(msg.clone());
        insights.push(LabInsightCard {
            id: "critical_glucose".into(),
            severity: InsightSeverity::Critical,
            tier: 1,
            title: "Critical Fasting Glucose".into(),
            summary: msg,
            evidence_points: vec![format!(
                "Fasting Glucose: {:.2} mmol/L on {}",
                gluc.value_si, gluc.collected_at
            )],
            action: "Seek prompt medical evaluation.".into(),
        });
    }

    if let Some((ua, fresh, status)) = latest_map.get(&BiomarkerCode::UricAcid)
        && *fresh != FreshnessState::Stale
        && *status == RefStatus::High
    {
        insights.push(LabInsightCard {
            id: "uric_acid_high".into(),
            severity: InsightSeverity::Warning,
            tier: 1,
            title: "Elevated Uric Acid (Hyperuricemia)".into(),
            summary: format!(
                "Uric Acid is {:.0} µmol/L (above reference). High purine intake, fructose/alcohol, dehydration, or rapid weight/training shifts can elevate uric acid.",
                ua.value_si
            ),
            evidence_points: vec![format!("Uric Acid: {:.0} µmol/L on {}", ua.value_si, ua.collected_at)],
            action: "Prioritize hydration, moderate purine/alcohol/sugary drinks, and retest after 4–8 weeks or discuss with a clinician if you have joint symptoms.".into(),
        });
    }

    if let Some((hba1c, fresh, _)) = latest_map.get(&BiomarkerCode::Hba1c)
        && *fresh != FreshnessState::Stale
        && hba1c.value_si >= 6.5
    {
        let msg = format!(
            "HbA1c is {:.1}% (≥ 6.5% clinical diabetes threshold).",
            hba1c.value_si
        );
        insights.push(LabInsightCard {
            id: "clinical_hba1c".into(),
            severity: InsightSeverity::Warning,
            tier: 1,
            title: "Elevated HbA1c (≥ 6.5%)".into(),
            summary: msg,
            evidence_points: vec![format!(
                "HbA1c: {:.1}% on {}",
                hba1c.value_si, hba1c.collected_at
            )],
            action: "Discuss glycemic evaluation and follow-up testing with a physician.".into(),
        });
    }

    let ast_entry = latest_map.get(&BiomarkerCode::Ast);
    let alt_entry = latest_map.get(&BiomarkerCode::Alt);
    let ggt_high = latest_map
        .get(&BiomarkerCode::Ggt)
        .is_some_and(|(_, _, s)| *s == RefStatus::High);
    let bili_high = latest_map
        .get(&BiomarkerCode::TotalBilirubin)
        .is_some_and(|(_, _, s)| *s == RefStatus::High);

    let ast_high =
        ast_entry.filter(|(_, f, s)| *f != FreshnessState::Stale && *s == RefStatus::High);
    let alt_high =
        alt_entry.filter(|(_, f, s)| *f != FreshnessState::Stale && *s == RefStatus::High);

    if ast_high.is_some() || alt_high.is_some() {
        let ast_val = ast_entry.map(|(o, _, _)| o.value_si).unwrap_or(0.0);
        let alt_val = alt_entry.map(|(o, _, _)| o.value_si).unwrap_or(0.0);
        let ast_uln = ast_entry
            .and_then(|(o, _, _)| o.ref_high_si)
            .unwrap_or(BiomarkerCode::Ast.spec().default_ref_high_si);
        let alt_uln = alt_entry
            .and_then(|(o, _, _)| o.ref_high_si)
            .unwrap_or(BiomarkerCode::Alt.spec().default_ref_high_si);

        let over_3x_uln = ast_val > 3.0 * ast_uln || alt_val > 3.0 * alt_uln || ast_val >= 110.0;
        let sample_date = ast_high
            .or(alt_high)
            .and_then(|(o, _, _)| NaiveDate::parse_from_str(&o.collected_at, "%Y-%m-%d").ok());

        let lifted_within_7d = sample_date.is_some_and(|d| {
            ctx.recent_heavy_strength_dates
                .iter()
                .any(|w| *w <= d && (d - *w).num_days() <= 7)
        });

        let mut pts = Vec::new();
        if let Some((o, _, _)) = ast_entry {
            pts.push(format!("AST: {:.0} U/L ({})", o.value_si, o.collected_at));
        }
        if let Some((o, _, _)) = alt_entry {
            pts.push(format!("ALT: {:.0} U/L ({})", o.value_si, o.collected_at));
        }

        if over_3x_uln || ggt_high || bili_high {
            if over_3x_uln {
                suppress_push_coaching = true;
                critical_reasons.push(format!(
                    "Liver transaminases exceed safety ceiling (AST {:.0}, ALT {:.0} U/L).",
                    ast_val, alt_val
                ));
            }
            insights.push(LabInsightCard {
                id: "liver_escalation".into(),
                severity: if over_3x_uln { InsightSeverity::Critical } else { InsightSeverity::Warning },
                tier: 1,
                title: "Elevated Liver Enzymes — Clinical Follow-Up Required".into(),
                summary: "Elevation exceeds exercise-confounder safety ceilings (>3× ULN, AST ≥110 U/L, or concurrent GGT/Bilirubin elevation). Do not attribute to gym training.".into(),
                evidence_points: pts,
                action: "Consult a physician to evaluate hepatic causes (e.g., viral hepatitis, MASLD, or supplement-induced liver injury).".into(),
            });
        } else if lifted_within_7d && alt_val <= ast_val {
            pts.push("Heavy strength session logged within 7 days prior to blood draw".into());
            insights.push(LabInsightCard {
                id: "liver_exercise_context".into(),
                severity: InsightSeverity::Context,
                tier: 1,
                title: "Mild Transaminase Elevation — Possible Exercise Confounder".into(),
                summary: "Heavy resistance training can elevate AST/ALT for 7–10 days while GGT and Bilirubin remain normal. This does not rule out liver conditions.".into(),
                evidence_points: pts,
                action: "Consider retesting AST, ALT, and GGT after 5–7 days of rest/deload to confirm normalization.".into(),
            });
        } else {
            insights.push(LabInsightCard {
                id: "liver_mild_elevated".into(),
                severity: InsightSeverity::Warning,
                tier: 1,
                title: "Elevated AST/ALT Without Recent Lifting Context".into(),
                summary: "Liver enzymes are above reference without a logged strength session in the prior 7 days (or ALT > AST).".into(),
                evidence_points: pts,
                action: "Discuss with a clinician and review alcohol, medications, and herbal/bodybuilding supplements.".into(),
            });
        }
    }

    if let Some((cr, fresh, status)) = latest_map.get(&BiomarkerCode::Creatinine)
        && *fresh != FreshnessState::Stale
        && *status == RefStatus::High
    {
        let creatine_at_draw =
            has_snapshot_supplement(&cr.supplements_snapshot, SupplementCode::Creatine).is_some();
        let jump_over_25_pct = prior_map
            .get(&BiomarkerCode::Creatinine)
            .is_some_and(|prev| {
                prev.value_si > 0.0 && ((cr.value_si - prev.value_si) / prev.value_si) > 0.25
            });

        let mut pts = vec![format!(
            "Creatinine: {:.1} µmol/L on {}",
            cr.value_si, cr.collected_at
        )];
        if creatine_at_draw {
            pts.push("Creatine was active in supplement snapshot at draw date".into());
        }
        if let Some(smm) = ctx.latest_inbody_smm_kg {
            pts.push(format!("InBody SMM: {:.1} kg", smm));
        }

        if jump_over_25_pct {
            insights.push(LabInsightCard {
                id: "creatinine_jump".into(),
                severity: InsightSeverity::Warning,
                tier: 1,
                title: "Creatinine Increased >25% Above Prior Baseline".into(),
                summary: "A sharp rise above your own baseline should not be attributed solely to muscle mass or steady creatine intake.".into(),
                evidence_points: pts,
                action: "Discuss with a physician and consider checking Cystatin C for a muscle-independent GFR assessment.".into(),
            });
        } else if creatine_at_draw || ctx.latest_inbody_smm_kg.is_some_and(|s| s >= 35.0) {
            insights.push(LabInsightCard {
                id: "creatinine_muscle_context".into(),
                severity: InsightSeverity::Context,
                tier: 1,
                title: "Elevated Creatinine — Muscle Mass / Creatine Context".into(),
                summary: "High skeletal muscle mass and active creatine supplementation at the time of draw can elevate serum creatinine without reducing true kidney filtration.".into(),
                evidence_points: pts,
                action: "Verify true kidney function with Cystatin C (muscle-independent) on your next checkup.".into(),
            });
        }
    }

    if let Some((tsh, fresh, status)) = latest_map.get(&BiomarkerCode::Tsh)
        && *fresh != FreshnessState::Stale
        && *status != RefStatus::Normal
        && has_snapshot_supplement(&tsh.supplements_snapshot, SupplementCode::BiotinBComplex)
            .is_some()
    {
        insights.push(LabInsightCard {
            id: "biotin_tsh_interference".into(),
            severity: InsightSeverity::Warning,
            tier: 1,
            title: "Potential Biotin Immunoassay Interference on TSH".into(),
            summary: "Biotin/B-Complex was active at the time of this blood draw. Biotin can cause falsely low TSH and falsely elevated Free T4/T3 on streptavidin-biotin assays.".into(),
            evidence_points: vec![
                format!("TSH: {:.2} mIU/L on {}", tsh.value_si, tsh.collected_at),
                "Biotin / B-Complex active in draw snapshot".into(),
            ],
            action: "Pause Biotin 48–72 hours before retesting thyroid labs and confirm with your physician.".into(),
        });
    }

    if let Some((fer, fresh, _)) = latest_map.get(&BiomarkerCode::Ferritin)
        && *fresh != FreshnessState::Stale
    {
        if fer.value_si < 30.0 {
            insights.push(LabInsightCard {
                id: "ferritin_low".into(),
                severity: InsightSeverity::Warning,
                tier: 1,
                title: "Low Iron Stores (Ferritin < 30 µg/L)".into(),
                summary: "Depleted ferritin can impair aerobic work capacity and recovery even if SpO2 reads 98–99%.".into(),
                evidence_points: vec![format!("Ferritin: {:.1} µg/L on {}", fer.value_si, fer.collected_at)],
                action: "Discuss iron status (CBC + TSAT) with a clinician; consider conservative training volume progression until repleted.".into(),
            });
        } else if fer.value_si > 300.0 {
            insights.push(LabInsightCard {
                id: "ferritin_high".into(),
                severity: InsightSeverity::Warning,
                tier: 1,
                title: "Elevated Ferritin (> 300 µg/L)".into(),
                summary: "Elevated ferritin can reflect iron overload or acute-phase inflammation. Avoid blind iron supplementation.".into(),
                evidence_points: vec![format!("Ferritin: {:.1} µg/L on {}", fer.value_si, fer.collected_at)],
                action: "Review hs-CRP and TSAT with a physician before taking any iron supplements.".into(),
            });
        }
    }

    for sup in active_supplements.iter().filter(|s| s.is_active) {
        if let Some(dose) = sup.daily_dose {
            match sup.code {
                SupplementCode::VitaminD if dose > 4000.0 => {
                    insights.push(LabInsightCard {
                        id: "ul_vitamin_d".into(),
                        severity: InsightSeverity::Warning,
                        tier: 1,
                        title: "Vitamin D Dose Exceeds Tolerable Upper Limit (> 4,000 IU/d)".into(),
                        summary: "RCT evidence (JAMA 2019) links chronic >4,000 IU/d in sufficient adults with greater radial bone density loss and hypercalciuria.".into(),
                        evidence_points: vec![format!("Active Vitamin D: {:.0} IU/d", dose)],
                        action: "Verify 25(OH) Vitamin D blood levels and confirm dosing with a clinician.".into(),
                    });
                }
                SupplementCode::Zinc if dose > 40.0 => {
                    insights.push(LabInsightCard {
                        id: "ul_zinc".into(),
                        severity: InsightSeverity::Warning,
                        tier: 1,
                        title: "Zinc Dose Exceeds Tolerable Upper Limit (> 40 mg/d)".into(),
                        summary: "Chronic zinc >40 mg/d induces metallothionein, blocking copper absorption and risking copper-deficiency anemia/neuropathy.".into(),
                        evidence_points: vec![format!("Active Zinc: {:.0} mg/d", dose)],
                        action: "Keep chronic zinc ≤ 40 mg/d unless clinically supervised with copper monitoring.".into(),
                    });
                }
                SupplementCode::Omega3 if dose > 1.0 => {
                    insights.push(LabInsightCard {
                        id: "ul_omega3".into(),
                        severity: InsightSeverity::Info,
                        tier: 1,
                        title: "Omega-3 Dose > 1 g/d — Atrial Fibrillation Note".into(),
                        summary: "Meta-analysis (Circulation 2021, n=81,210) noted a dose-dependent increase in incident atrial fibrillation risk above 1 g/d.".into(),
                        evidence_points: vec![format!("Active Omega-3: {:.1} g/d", dose)],
                        action: "Discuss high-dose EPA/DHA targets with a physician if you have cardiovascular risk factors.".into(),
                    });
                }
                _ => {}
            }
        }
    }

    if let Some((bun, fresh, status)) = latest_map.get(&BiomarkerCode::BunUrea)
        && *fresh != FreshnessState::Stale
        && *status == RefStatus::High
        && has_snapshot_supplement(&bun.supplements_snapshot, SupplementCode::WheyProtein).is_some()
    {
        insights.push(LabInsightCard {
            id: "bun_protein_context".into(),
            severity: InsightSeverity::Info,
            tier: 2,
            title: "Mildly Elevated Urea/BUN — High-Protein Context".into(),
            summary: "High dietary protein / whey intake increases hepatic urea synthesis without impairing true GFR in healthy kidneys.".into(),
            evidence_points: vec![
                format!("Urea/BUN: {:.1} mmol/L on {}", bun.value_si, bun.collected_at),
                "Whey / High Protein active in draw snapshot".into(),
            ],
            action: "Ensure 8–12h fasting and normal hydration before retesting.".into(),
        });
    }

    let mut pre_lab_checklist = vec![
        PreLabChecklistItem {
            title: "Fast 8–12 hours (water allowed)".into(),
            detail: "Required for accurate Fasting Glucose, Insulin, Triglycerides, and BUN."
                .into(),
            triggered_by: "Standard protocol".into(),
        },
        PreLabChecklistItem {
            title: "Avoid heavy lifting 5–7 days before liver/muscle labs".into(),
            detail: "Heavy resistance training elevates AST, ALT, and CK for up to 7–10 days."
                .into(),
            triggered_by: "Strength training".into(),
        },
    ];

    for sup in active_supplements.iter().filter(|s| s.is_active) {
        match sup.code {
            SupplementCode::BiotinBComplex => pre_lab_checklist.push(PreLabChecklistItem {
                title: "Pause Biotin / B-Complex for 48–72 hours".into(),
                detail: "Prevents falsely low TSH and falsely elevated Free T4/T3 on immunoassays."
                    .into(),
                triggered_by: sup.code.label().into(),
            }),
            SupplementCode::VitaminC => pre_lab_checklist.push(PreLabChecklistItem {
                title: "Pause high-dose Vitamin C for 24–48 hours".into(),
                detail: "Prevents assay bias on glucose, uric acid, lipids, and urine dipsticks."
                    .into(),
                triggered_by: sup.code.label().into(),
            }),
            SupplementCode::Creatine => pre_lab_checklist.push(PreLabChecklistItem {
                title: "Consider adding Cystatin C alongside Creatinine".into(),
                detail: "Creatine benignly raises serum creatinine; Cystatin C is unaffected."
                    .into(),
                triggered_by: sup.code.label().into(),
            }),
            SupplementCode::Iron => pre_lab_checklist.push(PreLabChecklistItem {
                title: "Dose Iron away from heavy workouts (or alternate days)".into(),
                detail:
                    "Post-workout hepcidin surges for 3–6 hours and reduces oral iron absorption."
                        .into(),
                triggered_by: sup.code.label().into(),
            }),
            _ => {}
        }
    }

    let tg_si = latest_map
        .get(&BiomarkerCode::Triglycerides)
        .map(|(o, _, _)| o.value_si);
    let hdl_si = latest_map
        .get(&BiomarkerCode::HdlC)
        .map(|(o, _, _)| o.value_si);
    let gluc_si = latest_map
        .get(&BiomarkerCode::FastingGlucose)
        .map(|(o, _, _)| o.value_si);

    let tg_hdl_ratio_si = match (tg_si, hdl_si) {
        (Some(tg), Some(hdl)) if hdl > 0.0 => Some(((tg / hdl) * 100.0).round() / 100.0),
        _ => None,
    };
    let tyg_index = match (tg_si, gluc_si) {
        (Some(tg), Some(gl)) => {
            let tg_mg = tg / 0.01129;
            let gl_mg = gl / 0.0555;
            if tg_mg > 0.0 && gl_mg > 0.0 {
                Some((((tg_mg * gl_mg) / 2.0).ln() * 100.0).round() / 100.0)
            } else {
                None
            }
        }
        _ => None,
    };
    let smm_vfa_ratio = match (ctx.latest_inbody_smm_kg, ctx.latest_inbody_vfa_cm2) {
        (Some(smm), Some(vfa)) if vfa > 0.0 => Some(((smm / vfa) * 100.0).round() / 100.0),
        _ => None,
    };

    let critical_banner = if critical_reasons.is_empty() {
        None
    } else {
        Some(format!(
            "Safety Notice: {} Performance coaching is paused—please seek prompt medical evaluation.",
            critical_reasons.join(" ")
        ))
    };

    LabsDashboardResponse {
        suppress_push_coaching,
        critical_banner,
        effective_profile,
        insights,
        pre_lab_checklist,
        active_supplements: active_supplements.to_vec(),
        derived: DerivedMetrics {
            tg_hdl_ratio_si,
            tyg_index,
            smm_vfa_ratio,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::labs::DrawPeriod;

    fn make_obs(
        id: &str,
        biomarker: BiomarkerCode,
        value_si: f64,
        collected_at: &str,
        supplements_snapshot: Vec<SupplementSnapshotItem>,
    ) -> LabObservation {
        LabObservation {
            id: id.into(),
            biomarker,
            value_si,
            unit_entered: UnitSystem::Si,
            ref_low_si: None,
            ref_high_si: None,
            collected_at: collected_at.into(),
            fasting: Some(true),
            draw_period: DrawPeriod::Morning,
            supplements_snapshot,
            notes: String::new(),
            created_at: format!("{collected_at}T08:00:00Z"),
        }
    }

    #[test]
    fn partial_retest_uses_latest_per_biomarker_and_rcv_deadband() {
        let obs = vec![
            make_obs("1", BiomarkerCode::LdlC, 3.4, "2026-10-01", vec![]),
            make_obs("2", BiomarkerCode::LdlC, 3.1, "2026-11-01", vec![]), // -8.8% < 23% RCV
            make_obs("3", BiomarkerCode::Hba1c, 5.2, "2026-10-01", vec![]),
        ];
        let ctx = LabEvaluationContext {
            today: NaiveDate::from_ymd_opt(2026, 11, 10).unwrap_or_default(),
            recent_heavy_strength_dates: vec![],
            latest_inbody_smm_kg: None,
            latest_inbody_vfa_cm2: None,
        };
        let res = evaluate_labs(&obs, &[], &ctx);
        let ldl = res
            .effective_profile
            .iter()
            .find(|r| r.code == BiomarkerCode::LdlC);
        assert!(ldl.is_some());
        if let Some(row) = ldl {
            assert_eq!(row.rcv_trend, RcvTrend::WithinBiologicalVariation);
            assert_eq!(row.history_count, 2);
        }
        let hba1c = res
            .effective_profile
            .iter()
            .find(|r| r.code == BiomarkerCode::Hba1c);
        assert!(hba1c.and_then(|r| r.latest.as_ref()).is_some());
    }

    #[test]
    fn old_creatinine_not_attributed_to_later_creatine_start() {
        let obs = vec![make_obs(
            "1",
            BiomarkerCode::Creatinine,
            125.0,
            "2026-10-01",
            vec![],
        )];
        let active_supps = vec![UserSupplement {
            code: SupplementCode::Creatine,
            is_active: true,
            daily_dose: Some(5.0),
            started_at: Some("2026-11-01".into()),
            updated_at: "2026-11-01T08:00:00Z".into(),
        }];
        let ctx = LabEvaluationContext {
            today: NaiveDate::from_ymd_opt(2026, 11, 15).unwrap_or_default(),
            recent_heavy_strength_dates: vec![],
            latest_inbody_smm_kg: Some(30.0),
            latest_inbody_vfa_cm2: None,
        };
        let res = evaluate_labs(&obs, &active_supps, &ctx);
        assert!(
            !res.insights
                .iter()
                .any(|i| i.id == "creatinine_muscle_context")
        );
    }

    #[test]
    fn critical_ck_suppresses_push_coaching() {
        let obs = vec![make_obs(
            "1",
            BiomarkerCode::CreatineKinase,
            1500.0,
            "2026-11-14",
            vec![],
        )];
        let ctx = LabEvaluationContext {
            today: NaiveDate::from_ymd_opt(2026, 11, 15).unwrap_or_default(),
            recent_heavy_strength_dates: vec![],
            latest_inbody_smm_kg: None,
            latest_inbody_vfa_cm2: None,
        };
        let res = evaluate_labs(&obs, &[], &ctx);
        assert!(res.suppress_push_coaching);
        assert!(res.critical_banner.is_some());
    }
}
