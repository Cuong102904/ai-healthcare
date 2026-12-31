use ai_healthcare::domain::types::{
    DailyCheckin, DeduplicatedHrStream, DietStatus, EnergyPayload, FlagDomain, FlagSeverity,
    HrSample, InBodyScan, Kilocalories, LocalDate, RawRecord, ReadinessStatus, RestingHrSource,
    SegmentalFat, SegmentalLean, Sex, StepTier, StrainMethod, UserProfile,
};
use ai_healthcare::engine::{
    classify_steps, compute_daily_strain, compute_ewma_series, evaluate_multi_flag_readiness,
    recompute_all_days, tanaka_hr_max, time_weighted_hr_stats,
};
use chrono::{DateTime, Duration, TimeZone, Utc};

#[test]
fn tanaka_hrmax_at_age_23() {
    let max_hr = tanaka_hr_max(23);
    assert!((max_hr - 191.9).abs() < 1e-6);
}

#[test]
fn step_tiers_match_tudor_locke_bands() {
    assert_eq!(classify_steps(4_999), StepTier::Sedentary);
    assert_eq!(classify_steps(5_000), StepTier::LowActive);
    assert_eq!(classify_steps(8_019), StepTier::SomewhatActive);
    assert_eq!(classify_steps(10_000), StepTier::Active);
    assert_eq!(classify_steps(12_500), StepTier::HighlyActive);
}

#[test]
fn energy_payload_uses_in_kilocalories_not_in_calories() {
    let raw = r#"{"inCalories": 5200.0, "inKilocalories": 5.2}"#;
    let parsed: Result<EnergyPayload, _> = serde_json::from_str(raw);
    assert!(parsed.is_ok());
    if let Ok(payload) = parsed {
        let kcal = Kilocalories::from(payload);
        assert!((kcal.value() - 5.2).abs() < 1e-6);
    }
}

#[test]
fn deduplicated_hr_prefers_high_res_and_time_weights() {
    let base: DateTime<Utc> = Utc
        .with_ymd_and_hms(2026, 12, 26, 2, 0, 0)
        .single()
        .unwrap_or_else(Utc::now);
    let mut samples = Vec::new();
    samples.push(HrSample {
        timestamp: base,
        bpm: 70.0,
        is_high_res: false,
    });
    samples.push(HrSample {
        timestamp: base + Duration::seconds(600),
        bpm: 70.0,
        is_high_res: false,
    });
    samples.push(HrSample {
        timestamp: base + Duration::seconds(600),
        bpm: 140.0,
        is_high_res: true,
    });
    for s in 1..=10 {
        samples.push(HrSample {
            timestamp: base + Duration::seconds(600 + s),
            bpm: 140.0,
            is_high_res: true,
        });
    }

    let stream = DeduplicatedHrStream::from_samples(samples);
    assert_eq!(stream.samples().len(), 12);

    let stats = time_weighted_hr_stats(&stream);
    assert!(stats.is_some());
    if let Some(st) = stats {
        assert!(st.avg < 80.0);
        assert!((st.min - 70.0).abs() < 1e-6);
        assert!((st.max - 140.0).abs() < 1e-6);
    }
}

#[test]
fn banister_trimp_and_edwards_fallback() {
    let base: DateTime<Utc> = Utc
        .with_ymd_and_hms(2026, 12, 26, 3, 0, 0)
        .single()
        .unwrap_or_else(Utc::now);
    let samples: Vec<HrSample> = (0..60)
        .map(|m| HrSample {
            timestamp: base + Duration::minutes(m),
            bpm: 145.0,
            is_high_res: true,
        })
        .collect();
    let stream = DeduplicatedHrStream::from_samples(samples);
    let intervals = vec![(base, base + Duration::minutes(60))];

    let (score_banister, _, method_b) = compute_daily_strain(
        &stream,
        &intervals,
        191.9,
        Some(68.0),
        Sex::Male,
        500.0,
        5000,
    );
    assert_eq!(method_b, StrainMethod::BanisterTrimp);
    assert!(score_banister > 20.0 && score_banister <= 100.0);

    let (score_edwards, _, method_e) =
        compute_daily_strain(&stream, &intervals, 191.9, None, Sex::Male, 500.0, 5000);
    assert_eq!(method_e, StrainMethod::EdwardsTrimp);
    assert!(score_edwards > 20.0 && score_edwards <= 100.0);
}

#[test]
fn cold_start_readiness_and_multi_device_deduplication() {
    let records = vec![
        RawRecord {
            id: "mi:steps:huami:1".to_string(),
            record_type: "mi_steps".to_string(),
            start_time: "2026-12-19T02:00:00Z".to_string(),
            end_time: None,
            app_origin: "xiaomi_cloud:huami.32093/40877603".to_string(),
            payload_json: r#"{"steps": 9707}"#.to_string(),
        },
        RawRecord {
            id: "mi:steps:phone:1".to_string(),
            record_type: "mi_steps".to_string(),
            start_time: "2026-12-19T02:00:00Z".to_string(),
            end_time: None,
            app_origin: "xiaomi_cloud:hlth.gen_177917258630686".to_string(),
            payload_json: r#"{"steps": 7392}"#.to_string(),
        },
        RawRecord {
            id: "mi:kcal:huami:1".to_string(),
            record_type: "mi_calories".to_string(),
            start_time: "2026-12-19T02:00:00Z".to_string(),
            end_time: None,
            app_origin: "xiaomi_cloud:huami.32093/40877603".to_string(),
            payload_json: r#"{"calories": 420.5}"#.to_string(),
        },
        RawRecord {
            id: "mi:kcal:phone:1".to_string(),
            record_type: "mi_calories".to_string(),
            start_time: "2026-12-19T02:00:00Z".to_string(),
            end_time: None,
            app_origin: "xiaomi_cloud:hlth.gen_177917258630686".to_string(),
            payload_json: r#"{"calories": 310.0}"#.to_string(),
        },
    ];

    let profile = UserProfile::default();
    let today = LocalDate::parse("2026-12-19").unwrap_or_else(|_| LocalDate::today_vietnam());
    let summaries = recompute_all_days(&records, &profile, today);
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].total_steps, 9707);
    assert_eq!(summaries[0].step_tier, StepTier::SomewhatActive);
    assert!((summaries[0].active_kcal - 420.5).abs() < 1e-6);
    assert_eq!(
        summaries[0].readiness_status,
        ReadinessStatus::CollectingBaseline
    );
    assert_eq!(summaries[0].hr_resting_source, RestingHrSource::Unavailable);
}

#[test]
fn xiaomi_rc4_roundtrip_and_sleep_spo2_stress_aggregation() {
    use ai_healthcare::xiaomi::crypto::{
        decrypt_response, derive_session_key, sign_encrypted_params,
    };
    use base64::Engine;
    use base64::engine::general_purpose::STANDARD as B64;
    use std::collections::BTreeMap;

    let ssecurity = B64.encode([42u8; 16]);
    let nonce = B64.encode([7u8; 12]);
    let skey = derive_session_key(&ssecurity, &nonce);
    assert!(skey.is_ok());

    let mut params = BTreeMap::new();
    params.insert("data".to_string(), r#"{"key":"steps"}"#.to_string());
    let signed = sign_encrypted_params(
        "GET",
        "/app/v1/data/get_fitness_data_by_time",
        &params,
        &nonce,
        &ssecurity,
    );
    assert!(signed.is_ok());
    if let Ok(map) = signed {
        assert!(map.contains_key("signature"));
        assert!(map.contains_key("rc4_hash__"));
        assert_eq!(map.get("_nonce").map(String::as_str), Some(nonce.as_str()));
        if let Some(enc_data) = map.get("data") {
            let dec = decrypt_response(enc_data, &nonce, &ssecurity);
            assert!(dec.is_ok());
        }
    }

    let records = vec![
        RawRecord {
            id: "mi:sleep:1".to_string(),
            record_type: "mi_sleep".to_string(),
            start_time: "2026-12-26T22:00:00Z".to_string(),
            end_time: None,
            app_origin: "xiaomi_cloud:band".to_string(),
            payload_json: r#"{"duration":450,"sleep_deep_duration":110,"sleep_light_duration":250,"sleep_rem_duration":90}"#.to_string(),
        },
        RawRecord {
            id: "mi:spo2:1".to_string(),
            record_type: "mi_spo2".to_string(),
            start_time: "2026-12-27T01:00:00Z".to_string(),
            end_time: None,
            app_origin: "xiaomi_cloud:band".to_string(),
            payload_json: r#"{"spo2":98}"#.to_string(),
        },
        RawRecord {
            id: "mi:stress:1".to_string(),
            record_type: "mi_stress".to_string(),
            start_time: "2026-12-27T01:00:00Z".to_string(),
            end_time: None,
            app_origin: "xiaomi_cloud:band".to_string(),
            payload_json: r#"{"stress":34}"#.to_string(),
        },
    ];
    let profile = UserProfile::default();
    let today = LocalDate::parse("2026-12-27").unwrap_or_else(|_| LocalDate::today_vietnam());
    let summaries = recompute_all_days(&records, &profile, today);
    assert_eq!(summaries.len(), 1);
    assert!((summaries[0].sleep_minutes - 450.0).abs() < 1e-6);
    assert!((summaries[0].sleep_deep_minutes - 110.0).abs() < 1e-6);
    assert_eq!(summaries[0].spo2_avg, Some(98.0));
    assert_eq!(summaries[0].stress_avg, Some(34.0));
}

#[test]
fn inbody_scan_validation_rejects_xss_and_invalid_bounds() {
    use ai_healthcare::domain::types::{InBodyScan, SegmentalFat, SegmentalLean};
    let mut scan = InBodyScan {
        test_date: "2026-12-05".to_string(),
        weight_kg: 78.4,
        smm_kg: 37.4,
        body_fat_mass_kg: 13.5,
        pbf_pct: 17.3,
        bmi: Some(25.6),
        ffm_kg: Some(64.9),
        tbw_l: Some(47.2),
        icw_l: Some(30.2),
        ecw_l: Some(17.0),
        ecw_ratio: Some(0.360),
        bmr_kcal: 1771.0,
        visceral_fat_level: Some(4),
        whr: Some(0.85),
        smi: Some(8.7),
        inbody_score: Some(85),
        target_weight_kg: Some(76.3),
        weight_control_kg: Some(-2.1),
        fat_control_kg: Some(-2.1),
        muscle_control_kg: Some(0.0),
        segmental_lean: SegmentalLean::default(),
        segmental_fat: SegmentalFat::default(),
    };
    assert!(scan.validate().is_ok());

    scan.test_date = "<script>alert(1)</script>".to_string();
    assert!(scan.validate().is_err());

    scan.test_date = "2026-12-05".to_string();
    scan.weight_kg = -5.0;
    assert!(scan.validate().is_err());
}

#[test]
fn daily_checkin_validation_enforces_hooper_and_rpe_bounds() {
    let mut checkin = DailyCheckin {
        date: "2026-12-27".to_string(),
        fatigue: 3,
        soreness: 4,
        sleep_quality: 2,
        stress: 3,
        session_rpe: Some(8),
        session_duration_min: Some(90),
        energy_intake_kcal: Some(2200.0),
        diet_status: Some(DietStatus::Deficit),
        hrv_rmssd: None,
    };
    assert!(checkin.validate().is_ok());

    checkin.fatigue = 0;
    assert!(checkin.validate().is_err());
    checkin.fatigue = 8;
    assert!(checkin.validate().is_err());
    checkin.fatigue = 3;

    checkin.sleep_quality = 0;
    assert!(checkin.validate().is_err());
    checkin.sleep_quality = 2;

    checkin.session_rpe = Some(11);
    assert!(checkin.validate().is_err());
    checkin.session_rpe = Some(8);

    checkin.energy_intake_kcal = Some(-10.0);
    assert!(checkin.validate().is_err());
    checkin.energy_intake_kcal = Some(2200.0);

    checkin.hrv_rmssd = Some(0.0);
    assert!(checkin.validate().is_err());
    checkin.hrv_rmssd = None;

    checkin.date = "27/12/2026".to_string();
    assert!(checkin.validate().is_err());
}

fn sample_checkin(
    day: u32,
    fatigue: u8,
    soreness: u8,
    sleep_quality: u8,
    stress: u8,
) -> DailyCheckin {
    DailyCheckin {
        date: format!("2026-12-{day:02}"),
        fatigue,
        soreness,
        sleep_quality,
        stress,
        session_rpe: None,
        session_duration_min: None,
        energy_intake_kcal: None,
        diet_status: None,
        hrv_rmssd: None,
    }
}

fn sample_inbody(
    date: &str,
    weight_kg: f64,
    smm_kg: f64,
    body_fat_mass_kg: f64,
    ecw_ratio: f64,
) -> InBodyScan {
    InBodyScan {
        test_date: date.to_string(),
        weight_kg,
        smm_kg,
        body_fat_mass_kg,
        pbf_pct: (body_fat_mass_kg / weight_kg) * 100.0,
        bmi: Some(25.4),
        ffm_kg: Some(weight_kg - body_fat_mass_kg),
        tbw_l: Some(47.4),
        icw_l: Some(30.1),
        ecw_l: Some(17.3),
        ecw_ratio: Some(ecw_ratio),
        bmr_kcal: 1773.0,
        visceral_fat_level: Some(5),
        whr: Some(0.86),
        smi: Some(8.7),
        inbody_score: Some(86),
        target_weight_kg: Some(76.4),
        weight_control_kg: Some(-1.5),
        fat_control_kg: Some(-1.5),
        muscle_control_kg: Some(0.0),
        segmental_lean: SegmentalLean::default(),
        segmental_fat: SegmentalFat::default(),
    }
}

#[test]
fn multi_flag_zero_variance_hooper_does_not_explode() {
    let rhr = vec![54.0; 15];
    let sleep = vec![7.8; 15];
    let mut checkins: Vec<DailyCheckin> = (1..=14).map(|d| sample_checkin(d, 2, 2, 2, 2)).collect();
    checkins.push(sample_checkin(15, 2, 2, 3, 2));
    let eval = evaluate_multi_flag_readiness(&rhr, &sleep, 7.5, &checkins, &[40.0; 15], 500.0, &[]);
    assert_eq!(eval.status, ReadinessStatus::Green);
    let sev = eval
        .flags
        .iter()
        .find(|f| f.domain == FlagDomain::DailyHooper)
        .map(|f| f.severity);
    assert_eq!(sev, Some(FlagSeverity::Clear));
}

#[test]
fn multi_flag_circular_drift_caught_by_hard_ceiling() {
    let rhr = vec![54.0; 15];
    let sleep = vec![7.8; 15];
    let checkins: Vec<DailyCheckin> = (1..=15).map(|d| sample_checkin(d, 6, 2, 2, 2)).collect();
    let eval = evaluate_multi_flag_readiness(&rhr, &sleep, 7.5, &checkins, &[40.0; 15], 500.0, &[]);
    let sev = eval
        .flags
        .iter()
        .find(|f| f.domain == FlagDomain::DailyHooper)
        .map(|f| f.severity);
    assert_eq!(sev, Some(FlagSeverity::Warning));
    assert_eq!(eval.status, ReadinessStatus::Yellow);
}

#[test]
fn multi_flag_single_night_rhr_spike_caps_at_yellow() {
    let mut rhr = vec![53.0; 15];
    rhr.push(62.0);
    let sleep = vec![7.8; 16];
    let checkins: Vec<DailyCheckin> = (1..=16).map(|d| sample_checkin(d, 2, 2, 2, 2)).collect();
    let eval = evaluate_multi_flag_readiness(&rhr, &sleep, 7.5, &checkins, &[40.0; 16], 500.0, &[]);
    assert_eq!(eval.status, ReadinessStatus::Yellow);
    let sev = eval
        .flags
        .iter()
        .find(|f| f.domain == FlagDomain::DailyRhr)
        .map(|f| f.severity);
    assert_eq!(sev, Some(FlagSeverity::Warning));
}

#[test]
fn multi_flag_independent_domains_trigger_red() {
    let rhr = vec![54.0; 15];
    let mut sleep = vec![7.8; 14];
    sleep.push(5.2);
    let mut checkins: Vec<DailyCheckin> = (1..=14).map(|d| sample_checkin(d, 2, 2, 2, 2)).collect();
    checkins.push(sample_checkin(15, 6, 2, 2, 2));
    let eval = evaluate_multi_flag_readiness(&rhr, &sleep, 7.5, &checkins, &[40.0; 15], 500.0, &[]);
    assert_eq!(eval.status, ReadinessStatus::Red);

    let sleep_ok = vec![7.8; 15];
    let mut extreme_hooper: Vec<DailyCheckin> =
        (1..=14).map(|d| sample_checkin(d, 2, 2, 2, 2)).collect();
    extreme_hooper.push(sample_checkin(15, 6, 6, 2, 2));
    let eval2 = evaluate_multi_flag_readiness(
        &rhr,
        &sleep_ok,
        7.5,
        &extreme_hooper,
        &[40.0; 15],
        500.0,
        &[],
    );
    assert_eq!(eval2.status, ReadinessStatus::Red);
}

#[test]
fn ewma_and_energy_availability_advisory_never_forces_red() {
    let series = compute_ewma_series(&[100.0, 200.0], 7);
    assert!((series[0] - 100.0).abs() < 1e-6);
    assert!((series[1] - 125.0).abs() < 1e-6);

    let rhr = vec![54.0; 15];
    let sleep = vec![7.8; 15];
    let mut checkins: Vec<DailyCheckin> = (1..=15).map(|d| sample_checkin(d, 2, 2, 2, 2)).collect();
    if let Some(last) = checkins.last_mut() {
        last.energy_intake_kcal = Some(2100.0);
    }
    let scans = vec![sample_inbody("2026-11-22", 77.9, 37.3, 13.0, 0.364)];
    let eval =
        evaluate_multi_flag_readiness(&rhr, &sleep, 7.5, &checkins, &[50.0; 15], 600.0, &scans);
    assert_eq!(eval.status, ReadinessStatus::Green);
    assert!(
        eval.energy_availability
            .is_some_and(|ea| (ea - (1500.0 / 64.9)).abs() < 0.05)
    );
    let sev = eval
        .flags
        .iter()
        .find(|f| f.domain == FlagDomain::ContextLoadEa)
        .map(|f| f.severity);
    assert_eq!(sev, Some(FlagSeverity::Advisory));
}

#[test]
fn inbody_ecw_drift_and_smm_deload_flags() {
    let mut rhr = vec![53.0; 14];
    rhr.push(57.0);
    let sleep = vec![7.8; 15];
    let checkins: Vec<DailyCheckin> = (1..=15).map(|d| sample_checkin(d, 2, 2, 2, 2)).collect();
    let scans = vec![
        sample_inbody("2026-12-20", 76.5, 36.2, 12.8, 0.371),
        sample_inbody("2026-11-22", 77.9, 37.3, 13.0, 0.364),
    ];
    let eval =
        evaluate_multi_flag_readiness(&rhr, &sleep, 7.5, &checkins, &[50.0; 15], 500.0, &scans);
    let sev = eval
        .flags
        .iter()
        .find(|f| f.domain == FlagDomain::ChronicInbody)
        .map(|f| f.severity);
    assert_eq!(sev, Some(FlagSeverity::Warning));
    assert_eq!(eval.status, ReadinessStatus::Yellow);
}

#[test]
fn exponential_decay_sleep_debt_reduces_with_recovery_sleep() {
    let rhr = vec![54.0; 15];
    let checkins: Vec<DailyCheckin> = (1..=15).map(|d| sample_checkin(d, 2, 2, 2, 2)).collect();

    let restricted = vec![6.0; 6];
    let eval_debt =
        evaluate_multi_flag_readiness(&rhr, &restricted, 7.5, &checkins, &[40.0; 15], 500.0, &[]);
    let sev_debt = eval_debt
        .flags
        .iter()
        .find(|f| f.domain == FlagDomain::DailySleep)
        .map(|f| f.severity);
    assert_eq!(sev_debt, Some(FlagSeverity::Warning));

    let mut recovered = restricted;
    recovered.extend([9.0, 9.0, 9.0]);
    let eval_recovered =
        evaluate_multi_flag_readiness(&rhr, &recovered, 7.5, &checkins, &[40.0; 15], 500.0, &[]);
    let sev_recovered = eval_recovered
        .flags
        .iter()
        .find(|f| f.domain == FlagDomain::DailySleep)
        .map(|f| f.severity);
    assert_eq!(sev_recovered, Some(FlagSeverity::Clear));
    assert_eq!(eval_recovered.status, ReadinessStatus::Green);
}

#[test]
fn sleep_score_50_30_20_optimal_and_penalties() {
    let optimal_opt = ai_healthcare::engine::compute_sleep_score(480.0, Some(10.0), 1, 10.0);
    assert!(optimal_opt.is_some());
    let optimal = optimal_opt.unwrap_or_default();
    assert_eq!(optimal.duration_pts, 50);
    assert_eq!(optimal.consistency_pts, 30);
    assert_eq!(optimal.continuity_pts, 20);
    assert_eq!(optimal.total, 100);

    let late_opt = ai_healthcare::engine::compute_sleep_score(360.0, Some(67.5), 3, 35.0);
    assert!(late_opt.is_some());
    let late_and_broken = late_opt.unwrap_or_default();
    assert_eq!(late_and_broken.duration_pts, 38);
    assert_eq!(late_and_broken.consistency_pts, 15);
    assert_eq!(late_and_broken.continuity_pts, 7);
    assert_eq!(late_and_broken.total, 60);
}

#[test]
fn sleep_score_ignores_short_nap_under_3h() {
    assert!(ai_healthcare::engine::compute_sleep_score(120.0, Some(0.0), 0, 0.0).is_none());
}

#[test]
fn sleep_regularity_handles_midnight_wraparound_and_sd() {
    use ai_healthcare::domain::types::{
        ConfidenceLevel, DailySummary, HrZonesMinutes, LocalDate, ReadinessStatus, RestingHrSource,
        StepTier, StrainLevel, StrainMethod,
    };
    use std::collections::BTreeMap;

    let make_day = |date_str: &str, bedtime_vn: i64, wakeup_vn: i64| DailySummary {
        date: date_str.to_string(),
        total_steps: 0,
        step_tier: StepTier::Sedentary,
        step_goal_pct: 0.0,
        is_partial_day: false,
        active_kcal: 0.0,
        hr_min: None,
        hr_avg: None,
        hr_max: None,
        hr_max_estimated: 190.0,
        hr_resting: None,
        hr_resting_source: RestingHrSource::Unavailable,
        hr_covered_minutes: 0.0,
        hr_zones: HrZonesMinutes::default(),
        exercise_minutes: 0.0,
        sleep_minutes: 450.0,
        sleep_deep_minutes: 90.0,
        sleep_light_minutes: 260.0,
        sleep_rem_minutes: 100.0,
        sleep_awake_minutes: 10.0,
        sleep_awake_count: 1,
        sleep_breath_quality: None,
        sleep_bedtime: Some(bedtime_vn),
        sleep_wakeup: Some(wakeup_vn),
        sleep_segments: vec![],
        sleep_regularity: None,
        sleep_score: None,
        sleep_is_override: false,
        sleep_nap_minutes: 0.0,
        sleep_nap_start: None,
        sleep_nap_end: None,
        spo2_avg: None,
        spo2_min: None,
        stress_avg: None,
        strain_score: 0.0,
        strain_level: StrainLevel::Light,
        strain_method: StrainMethod::Unavailable,
        muscular_load: 0.0,
        muscular_au: 0.0,
        combined_strain_score: 0.0,
        combined_strain_level: StrainLevel::Light,
        strength_tonnage_kg: 0.0,
        strength_sets: 0,
        is_valid_baseline_day: true,
        baseline_days_count: 0,
        readiness_status: ReadinessStatus::Green,
        confidence_level: ConfidenceLevel::High,
        readiness_reasons: vec![],
        computed_at: String::new(),
    };

    let base_day_utc = 1_766_707_200_i64;
    let vn_offset = 7 * 3600;
    let ts_vn = |day_idx: i64, hour: i64, min: i64| {
        base_day_utc + day_idx * 86400 + hour * 3600 + min * 60 - vn_offset
    };

    let mut prior = BTreeMap::new();
    if let (Ok(d1), Ok(d2), Ok(d3)) = (
        LocalDate::parse("2026-12-26"),
        LocalDate::parse("2026-12-27"),
        LocalDate::parse("2026-12-28"),
    ) {
        prior.insert(d1, make_day("2026-12-26", ts_vn(0, 23, 30), ts_vn(1, 7, 0)));
        prior.insert(d2, make_day("2026-12-27", ts_vn(1, 23, 30), ts_vn(2, 7, 0)));

        let reg_opt = ai_healthcare::engine::compute_sleep_regularity(
            d3,
            &prior,
            450.0,
            Some(ts_vn(3, 0, 15)),
            Some(ts_vn(3, 7, 30)),
        );
        assert!(reg_opt.is_some());
        let reg = reg_opt.unwrap_or_default();

        assert_eq!(reg.baseline_nights, 2);
        assert_eq!(reg.bedtime_delta_min, Some(45.0));
        assert_eq!(reg.wakeup_delta_min, Some(30.0));
        let bt_sd = reg.bedtime_sd_min.unwrap_or(0.0);
        let wu_sd = reg.wakeup_sd_min.unwrap_or(0.0);
        assert!(bt_sd > 20.0 && bt_sd < 30.0);
        assert!(wu_sd > 15.0 && wu_sd < 20.0);
    } else {
        unreachable!("static ISO dates must parse");
    }
}

#[test]
fn builtin_exercise_catalog_is_valid_and_covers_all_muscles() {
    use ai_healthcare::domain::exercise_catalog::builtin_exercises;
    use ai_healthcare::domain::strength::MuscleGroup;
    use std::collections::HashSet;

    let catalog = builtin_exercises();
    assert!(
        (500..=600).contains(&catalog.len()),
        "expected ~500-600 exercises, got {}",
        catalog.len()
    );
    let mut ids = HashSet::new();
    let mut covered_primary = HashSet::new();
    for ex in &catalog {
        assert!(
            ex.validate().is_ok(),
            "invalid exercise {}: {:?}",
            ex.id,
            ex.validate()
        );
        assert!(ids.insert(&ex.id), "duplicate id {}", ex.id);
        for &m in &ex.primary_muscles {
            covered_primary.insert(m);
        }
    }
    for m in MuscleGroup::ALL {
        assert!(
            covered_primary.contains(&m),
            "missing primary coverage for {:?}",
            m
        );
    }
}

#[test]
fn strength_e1rm_bodyweight_load_and_high_rep_guard() {
    use ai_healthcare::domain::exercise_catalog::builtin_exercises;
    use ai_healthcare::domain::strength::{SetType, StrengthSet};
    use ai_healthcare::engine::strength::{effective_load_kg, estimate_e1rm_kg};

    let catalog = builtin_exercises();
    let pullup = catalog.iter().find(|e| e.id == "pull_up");
    assert!(pullup.is_some());
    let weighted_pullup = StrengthSet {
        id: 1,
        session_id: "s1".to_string(),
        exercise_id: "pull_up".to_string(),
        exercise_order: 0,
        set_order: 0,
        set_type: SetType::Working,
        weight_kg: 10.0,
        reps: 8,
        rir: Some(2),
        rest_seconds: Some(120),
        completed: true,
        notes: String::new(),
    };
    let eff = effective_load_kg(&weighted_pullup, pullup, 80.0);
    assert!(eff > 80.0 && eff < 90.0);

    let e1rm = estimate_e1rm_kg(100.0, 5, Some(2), SetType::Working);
    assert!(e1rm.is_some_and(|v| (v - 100.0 * (1.0 + 7.0 / 30.0)).abs() < 1e-6));

    let fail_1rm = estimate_e1rm_kg(100.0, 1, Some(3), SetType::Failure);
    assert!(fail_1rm.is_some_and(|v| (v - 100.0).abs() < 1e-6));

    assert!(estimate_e1rm_kg(100.0, 5, Some(0), SetType::Warmup).is_none());
    assert!(estimate_e1rm_kg(60.0, 15, Some(1), SetType::Working).is_none());
}

#[test]
fn load_basis_per_side_and_per_hand_tonnage() {
    use ai_healthcare::domain::exercise_catalog::builtin_exercises;
    use ai_healthcare::domain::strength::{LoadBasis, SetType, StrengthSession, StrengthSet};
    use ai_healthcare::engine::strength::compute_session_metrics;
    use std::collections::HashMap;

    let exercises: HashMap<_, _> = builtin_exercises()
        .into_iter()
        .map(|e| (e.id.clone(), e))
        .collect();

    let iso = exercises.get("iso_lateral_low_row");
    assert!(iso.is_some_and(|e| e.load_basis == LoadBasis::PerSide));

    let cable = exercises.get("seated_cable_row");
    assert!(cable.is_some_and(|e| e.load_basis == LoadBasis::Total));

    let db_bench = exercises.get("dumbbell_bench_press");
    assert!(db_bench.is_some_and(|e| e.load_basis == LoadBasis::PerHand));

    let mk_session = |ex_id: &str, weight_kg: f64, reps: u32| StrengthSession {
        id: "s1".to_string(),
        date: "2026-12-28".to_string(),
        title: "Test".to_string(),
        mi_sport_record_id: None,
        duration_min: Some(45),
        session_rpe: Some(8),
        notes: String::new(),
        sets: vec![StrengthSet {
            id: 1,
            session_id: "s1".to_string(),
            exercise_id: ex_id.to_string(),
            exercise_order: 0,
            set_order: 0,
            set_type: SetType::Working,
            weight_kg,
            reps,
            rir: Some(2),
            rest_seconds: Some(90),
            completed: true,
            notes: String::new(),
        }],
        updated_at: "2026-12-28T12:00:00Z".to_string(),
    };

    let m_iso = compute_session_metrics(
        &mk_session("iso_lateral_low_row", 30.0, 10),
        &exercises,
        78.0,
    );
    let m_cable =
        compute_session_metrics(&mk_session("seated_cable_row", 60.0, 10), &exercises, 78.0);
    assert!((m_iso.tonnage_kg - 600.0).abs() < 1e-6);
    assert!((m_cable.tonnage_kg - 600.0).abs() < 1e-6);

    let m_db = compute_session_metrics(
        &mk_session("dumbbell_bench_press", 20.0, 8),
        &exercises,
        78.0,
    );
    assert!((m_db.tonnage_kg - 320.0).abs() < 1e-6);
}

#[test]
fn combine_cardio_and_muscular_strain_is_identity_and_monotonic() {
    use ai_healthcare::engine::strength::{
        combine_cardio_and_muscular_strain, trimp_to_strain_score,
    };

    let (id_score, _) = combine_cardio_and_muscular_strain(54.3, 0.0);
    assert!((id_score - 54.3).abs() < 1e-6);

    let (pure_m, _) = combine_cardio_and_muscular_strain(0.0, 120.0);
    assert!((pure_m - trimp_to_strain_score(120.0)).abs() < 1e-6);

    let mut prev_cardio = -1.0;
    for c in [0.0, 10.0, 25.0, 50.0, 75.0, 95.0] {
        let (s, _) = combine_cardio_and_muscular_strain(c, 120.0);
        assert!(s > prev_cardio, "not monotonic in cardio at {c}");
        prev_cardio = s;
    }

    let mut prev_m = -1.0;
    for m in [0.0, 20.0, 60.0, 120.0, 200.0] {
        let (s, _) = combine_cardio_and_muscular_strain(40.0, m);
        assert!(s > prev_m, "not monotonic in muscular AU at {m}");
        prev_m = s;
    }
}

#[test]
fn weekly_muscle_volumes_fractional_credit_and_advisory_flag() {
    use ai_healthcare::domain::exercise_catalog::builtin_exercises;
    use ai_healthcare::domain::strength::{
        MuscleGroup, SetType, StrengthSession, StrengthSet, VolumeZone,
    };
    use ai_healthcare::engine::append_strength_context_flag;
    use ai_healthcare::engine::strength::compute_weekly_muscle_volumes;
    use std::collections::HashMap;

    let exercises: HashMap<_, _> = builtin_exercises()
        .into_iter()
        .map(|e| (e.id.clone(), e))
        .collect();
    let bench = StrengthSet {
        id: 1,
        session_id: "s1".to_string(),
        exercise_id: "barbell_bench_press".to_string(),
        exercise_order: 0,
        set_order: 0,
        set_type: SetType::Working,
        weight_kg: 80.0,
        reps: 8,
        rir: Some(2),
        rest_seconds: Some(150),
        completed: true,
        notes: String::new(),
    };
    let warmup = StrengthSet {
        id: 2,
        set_type: SetType::Warmup,
        ..bench.clone()
    };
    let too_easy = StrengthSet {
        id: 3,
        rir: Some(6),
        ..bench.clone()
    };
    let mut sets = vec![warmup, too_easy];
    for i in 0..10 {
        sets.push(StrengthSet {
            id: 10 + i,
            set_order: i as u32,
            ..bench.clone()
        });
    }
    let session = StrengthSession {
        id: "s1".to_string(),
        date: "2026-12-28".to_string(),
        title: "Push".to_string(),
        mi_sport_record_id: None,
        duration_min: Some(60),
        session_rpe: Some(8),
        notes: String::new(),
        sets,
        updated_at: "2026-12-28T12:00:00Z".to_string(),
    };
    let vols = compute_weekly_muscle_volumes(&[session], &exercises, 78.4);
    let chest = vols.iter().find(|v| v.muscle == MuscleGroup::Chest);
    let triceps = vols.iter().find(|v| v.muscle == MuscleGroup::Triceps);
    assert!(chest.is_some_and(|c| (c.direct_sets - 10.0).abs() < 1e-6
        && (c.effective_sets - 10.0).abs() < 1e-6
        && c.zone == VolumeZone::MevToMav));
    assert!(triceps.is_some_and(|t| (t.indirect_sets - 5.0).abs() < 1e-6
        && (t.effective_sets - 5.0).abs() < 1e-6
        && t.zone == VolumeZone::BelowMev));

    let rhr = vec![54.0; 15];
    let sleep = vec![7.8; 15];
    let checkins: Vec<DailyCheckin> = (1..=15).map(|d| sample_checkin(d, 2, 2, 2, 2)).collect();
    let mut eval =
        evaluate_multi_flag_readiness(&rhr, &sleep, 7.5, &checkins, &[40.0; 15], 500.0, &[]);
    append_strength_context_flag(&mut eval, 64.0, 6400.0, 10, &["Chest".to_string()]);
    assert_eq!(eval.status, ReadinessStatus::Green);
    assert!(
        eval.flags.iter().any(
            |f| f.domain == FlagDomain::StrengthContext && f.severity == FlagSeverity::Advisory
        )
    );
}

#[test]
fn rir_stimulus_weight_matches_dose_response_curve() {
    use ai_healthcare::domain::strength::SetType;
    use ai_healthcare::engine::strength::rir_stimulus_weight;

    assert!((rir_stimulus_weight(Some(0), SetType::Warmup) - 0.0).abs() < 1e-6);
    assert!((rir_stimulus_weight(Some(3), SetType::Failure) - 1.0).abs() < 1e-6);
    assert!((rir_stimulus_weight(Some(0), SetType::Working) - 1.0).abs() < 1e-6);
    assert!((rir_stimulus_weight(Some(1), SetType::Working) - 1.0).abs() < 1e-6);
    assert!((rir_stimulus_weight(Some(2), SetType::Working) - 0.90).abs() < 1e-6);
    assert!((rir_stimulus_weight(Some(3), SetType::Working) - 0.75).abs() < 1e-6);
    assert!((rir_stimulus_weight(Some(4), SetType::Working) - 0.55).abs() < 1e-6);
    assert!((rir_stimulus_weight(Some(5), SetType::Working) - 0.0).abs() < 1e-6);
    assert!((rir_stimulus_weight(None, SetType::Working) - 0.90).abs() < 1e-6);
}

fn mock_daily_summary(
    date: &str,
    sleep_minutes: f64,
    sleep_score: Option<u32>,
    hr_resting: Option<f64>,
) -> ai_healthcare::domain::types::DailySummary {
    use ai_healthcare::domain::types::{
        ConfidenceLevel, DailySummary, HrZonesMinutes, SleepScoreBreakdown, StrainLevel,
    };
    DailySummary {
        date: date.to_string(),
        total_steps: 8000,
        step_tier: StepTier::SomewhatActive,
        step_goal_pct: 100.0,
        is_partial_day: false,
        active_kcal: 450.0,
        hr_min: Some(50.0),
        hr_avg: Some(72.0),
        hr_max: Some(150.0),
        hr_max_estimated: 191.9,
        hr_resting,
        hr_resting_source: RestingHrSource::NocturnalProxy,
        hr_covered_minutes: 1200.0,
        hr_zones: HrZonesMinutes::default(),
        exercise_minutes: 45.0,
        sleep_minutes,
        sleep_deep_minutes: sleep_minutes * 0.2,
        sleep_light_minutes: sleep_minutes * 0.6,
        sleep_rem_minutes: sleep_minutes * 0.2,
        sleep_awake_minutes: 15.0,
        sleep_awake_count: 1,
        sleep_breath_quality: Some(90),
        sleep_bedtime: None,
        sleep_wakeup: None,
        sleep_segments: Vec::new(),
        sleep_regularity: None,
        sleep_score: sleep_score.map(|total| SleepScoreBreakdown {
            total,
            duration_pts: 40,
            consistency_pts: 25,
            continuity_pts: 20,
        }),
        sleep_is_override: false,
        sleep_nap_minutes: 0.0,
        sleep_nap_start: None,
        sleep_nap_end: None,
        spo2_avg: Some(98.0),
        spo2_min: Some(95.0),
        stress_avg: Some(30.0),
        strain_score: 40.0,
        strain_level: StrainLevel::Moderate,
        strain_method: StrainMethod::BanisterTrimp,
        muscular_load: 0.0,
        muscular_au: 0.0,
        combined_strain_score: 40.0,
        combined_strain_level: StrainLevel::Moderate,
        strength_tonnage_kg: 0.0,
        strength_sets: 0,
        is_valid_baseline_day: true,
        baseline_days_count: 14,
        readiness_status: ReadinessStatus::Green,
        confidence_level: ConfidenceLevel::High,
        readiness_reasons: Vec::new(),
        computed_at: "2026-12-28T00:00:00Z".to_string(),
    }
}

#[test]
fn personalized_recovery_modifier_handles_sleep_debt_surplus_and_inbody_guardrails() {
    use ai_healthcare::domain::exercise_catalog::builtin_exercises;
    use ai_healthcare::domain::strength::{
        MuscleGroup, SetType, StrengthSession, StrengthSet, VolumeZone,
    };
    use ai_healthcare::engine::strength::{
        RecoveryContext, VolumeAction, apply_personalized_landmarks, compute_weekly_muscle_volumes,
        compute_weekly_recovery_modifier,
    };
    use std::collections::HashMap;

    let short_sleep: Vec<_> = (0..7)
        .map(|i| {
            mock_daily_summary(
                &format!("2026-12-{:02}", 28 - i),
                330.0,
                Some(62),
                Some(56.0),
            )
        })
        .collect();
    let mod_debt = compute_weekly_recovery_modifier(&RecoveryContext {
        summaries: &short_sleep,
        checkins: &[],
        inbody_scans: &[],
    });
    assert!((mod_debt.multiplier - 0.85).abs() < 1e-6);
    assert!(!mod_debt.inbody_deload_cap);
    assert!(
        mod_debt
            .factors
            .iter()
            .any(|f| f.label.contains("Sleep Debt"))
    );

    let optimal_sleep: Vec<_> = (0..7)
        .map(|i| {
            mock_daily_summary(
                &format!("2026-12-{:02}", 28 - i),
                480.0,
                Some(88),
                Some(54.0),
            )
        })
        .collect();
    let surplus_checkin = vec![DailyCheckin {
        date: "2026-12-28".to_string(),
        fatigue: 2,
        soreness: 2,
        sleep_quality: 2,
        stress: 2,
        session_rpe: Some(7),
        session_duration_min: Some(60),
        energy_intake_kcal: Some(3200.0),
        diet_status: Some(DietStatus::Surplus),
        hrv_rmssd: None,
    }];
    let mod_surplus = compute_weekly_recovery_modifier(&RecoveryContext {
        summaries: &optimal_sleep,
        checkins: &surplus_checkin,
        inbody_scans: &[],
    });
    assert!((mod_surplus.multiplier - 1.10).abs() < 1e-6);
    assert!(!mod_surplus.inbody_deload_cap);

    let latest_scan = InBodyScan {
        test_date: "2026-12-28".to_string(),
        weight_kg: 78.0,
        smm_kg: 36.5,
        body_fat_mass_kg: 13.5,
        pbf_pct: 17.3,
        bmi: Some(25.5),
        ffm_kg: Some(64.5),
        tbw_l: Some(47.0),
        icw_l: Some(28.5),
        ecw_l: Some(18.5),
        ecw_ratio: Some(0.394),
        bmr_kcal: 1760.0,
        visceral_fat_level: Some(5),
        whr: Some(0.84),
        smi: Some(8.1),
        inbody_score: Some(82),
        target_weight_kg: None,
        weight_control_kg: None,
        fat_control_kg: None,
        muscle_control_kg: None,
        segmental_lean: SegmentalLean {
            right_arm_kg: Some(3.8),
            left_arm_kg: Some(3.4),
            trunk_kg: Some(28.0),
            right_leg_kg: Some(10.0),
            left_leg_kg: Some(9.9),
        },
        segmental_fat: SegmentalFat::default(),
    };
    let prev_scan = InBodyScan {
        test_date: "2026-12-01".to_string(),
        smm_kg: 37.4,
        ecw_ratio: Some(0.380),
        ..latest_scan.clone()
    };
    let mod_inbody = compute_weekly_recovery_modifier(&RecoveryContext {
        summaries: &optimal_sleep,
        checkins: &[],
        inbody_scans: &[latest_scan, prev_scan],
    });
    assert!(mod_inbody.inbody_deload_cap);
    assert!((mod_inbody.multiplier - 0.60).abs() < 1e-6);
    assert!(
        mod_inbody
            .segmental_note
            .as_deref()
            .is_some_and(|n| n.contains("Left Arm"))
    );

    let exercises: HashMap<_, _> = builtin_exercises()
        .into_iter()
        .map(|e| (e.id.clone(), e))
        .collect();
    let bench = StrengthSet {
        id: 1,
        session_id: "s1".to_string(),
        exercise_id: "barbell_bench_press".to_string(),
        exercise_order: 0,
        set_order: 0,
        set_type: SetType::Working,
        weight_kg: 80.0,
        reps: 8,
        rir: Some(2),
        rest_seconds: Some(150),
        completed: true,
        notes: String::new(),
    };
    let sets: Vec<_> = (0..18)
        .map(|i| StrengthSet {
            id: i + 1,
            set_order: i as u32,
            ..bench.clone()
        })
        .collect();
    let session = StrengthSession {
        id: "s1".to_string(),
        date: "2026-12-28".to_string(),
        title: "Push".to_string(),
        mi_sport_record_id: None,
        duration_min: Some(60),
        session_rpe: Some(8),
        notes: String::new(),
        sets,
        updated_at: "2026-12-28T12:00:00Z".to_string(),
    };
    let mut vols = compute_weekly_muscle_volumes(&[session], &exercises, 78.4);
    apply_personalized_landmarks(&mut vols, &mod_debt);
    let chest = vols.iter().find(|v| v.muscle == MuscleGroup::Chest);
    assert!(chest.is_some_and(|c| {
        c.mrv < c.base_mrv
            && (c.stimulus_weighted_sets - 16.2).abs() < 1e-6
            && c.zone == VolumeZone::HighApproachingMrv
            && c.action == VolumeAction::Hold
    }));

    apply_personalized_landmarks(&mut vols, &mod_inbody);
    let chest_deload = vols.iter().find(|v| v.muscle == MuscleGroup::Chest);
    assert!(
        chest_deload
            .is_some_and(|c| c.action == VolumeAction::Deload && c.zone == VolumeZone::AboveMrv)
    );
}

#[test]
fn sleep_override_recomputes_duration_and_score() {
    use ai_healthcare::domain::types::SleepOverride;
    use ai_healthcare::engine::apply_sleep_overrides;

    let records = vec![RawRecord {
        id: "mi:sleep:short".to_string(),
        record_type: "mi_sleep".to_string(),
        start_time: "2026-12-26T22:00:00Z".to_string(),
        end_time: None,
        app_origin: "xiaomi_cloud:band".to_string(),
        payload_json: r#"{"duration":240,"sleep_deep_duration":60,"sleep_light_duration":130,"sleep_rem_duration":50}"#.to_string(),
    }];
    let profile = UserProfile::default();
    let today = LocalDate::parse("2026-12-27").unwrap_or_else(|_| LocalDate::today_vietnam());
    let mut summaries = recompute_all_days(&records, &profile, today);
    assert_eq!(summaries.len(), 1);
    assert!((summaries[0].sleep_minutes - 240.0).abs() < 1e-6);
    assert!(!summaries[0].sleep_is_override);
    let before_score = summaries[0]
        .sleep_score
        .as_ref()
        .map(|s| s.total)
        .unwrap_or(0);

    // 2026-12-26 23:30 VN (UTC+7) = 2026-12-26 16:30 UTC
    // 2026-12-27 07:30 VN (UTC+7) = 2026-12-27 00:30 UTC (480 min)
    let bedtime_ts = Utc
        .with_ymd_and_hms(2026, 12, 26, 16, 30, 0)
        .single()
        .map(|dt| dt.timestamp())
        .unwrap_or(0);
    let wakeup_ts = Utc
        .with_ymd_and_hms(2026, 12, 27, 0, 30, 0)
        .single()
        .map(|dt| dt.timestamp())
        .unwrap_or(0);
    let ov = SleepOverride {
        date: summaries[0].date.clone(),
        bedtime_ts,
        wakeup_ts,
        awake_minutes: 0.0,
        nap_minutes: 30.0,
        nap_start_ts: None,
        nap_end_ts: None,
        notes: "Watch battery died".to_string(),
    };
    assert!(ov.validate().is_ok());

    apply_sleep_overrides(&mut summaries, &[ov]);
    assert!((summaries[0].sleep_minutes - 480.0).abs() < 1e-6);
    assert!((summaries[0].sleep_nap_minutes - 30.0).abs() < 1e-6);
    assert!(summaries[0].sleep_is_override);
    let after_score = summaries[0]
        .sleep_score
        .as_ref()
        .map(|s| s.total)
        .unwrap_or(0);
    assert!(after_score > before_score);
}

#[test]
fn manual_nap_does_not_inflate_nocturnal_sleep_score() {
    use ai_healthcare::domain::types::SleepOverride;
    use ai_healthcare::engine::{NAP_DEBT_CREDIT_FACTOR, apply_sleep_overrides};

    let records = vec![RawRecord {
        id: "mi:sleep:nap_test".to_string(),
        record_type: "mi_sleep".to_string(),
        start_time: "2026-12-26T22:00:00Z".to_string(),
        end_time: None,
        app_origin: "xiaomi_cloud:band".to_string(),
        payload_json: r#"{"duration":360,"sleep_deep_duration":80,"sleep_light_duration":200,"sleep_rem_duration":80}"#.to_string(),
    }];
    let profile = UserProfile::default();
    let today = LocalDate::parse("2026-12-27").unwrap_or_else(|_| LocalDate::today_vietnam());
    let mut s_no_nap = recompute_all_days(&records, &profile, today);
    let mut s_with_nap = s_no_nap.clone();

    let bedtime_ts = Utc
        .with_ymd_and_hms(2026, 12, 26, 16, 30, 0)
        .single()
        .map(|dt| dt.timestamp())
        .unwrap_or(0);
    let wakeup_ts = bedtime_ts + 360 * 60;

    let date = s_no_nap[0].date.clone();
    apply_sleep_overrides(
        &mut s_no_nap,
        &[SleepOverride {
            date: date.clone(),
            bedtime_ts,
            wakeup_ts,
            awake_minutes: 0.0,
            nap_minutes: 0.0,
            nap_start_ts: None,
            nap_end_ts: None,
            notes: String::new(),
        }],
    );
    apply_sleep_overrides(
        &mut s_with_nap,
        &[SleepOverride {
            date,
            bedtime_ts,
            wakeup_ts,
            awake_minutes: 0.0,
            nap_minutes: 45.0,
            nap_start_ts: Some(wakeup_ts + 6 * 3600),
            nap_end_ts: Some(wakeup_ts + 6 * 3600 + 45 * 60),
            notes: String::new(),
        }],
    );

    assert!((s_no_nap[0].sleep_minutes - s_with_nap[0].sleep_minutes).abs() < 1e-6);
    assert_eq!(
        s_no_nap[0].sleep_score.as_ref().map(|s| s.total),
        s_with_nap[0].sleep_score.as_ref().map(|s| s.total)
    );
    let effective_with_nap =
        s_with_nap[0].sleep_minutes + NAP_DEBT_CREDIT_FACTOR * s_with_nap[0].sleep_nap_minutes;
    assert!((effective_with_nap - 396.0).abs() < 1e-6);
}
