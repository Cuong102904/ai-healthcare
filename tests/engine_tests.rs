use ai_healthcare::domain::types::{
    DeduplicatedHrStream, EnergyPayload, HrSample, Kilocalories, LocalDate, RawRecord,
    ReadinessStatus, RestingHrSource, Sex, StepTier, StrainMethod, UserProfile,
};
use ai_healthcare::engine::{
    classify_steps, compute_daily_strain, recompute_all_days, tanaka_hr_max, time_weighted_hr_stats,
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
