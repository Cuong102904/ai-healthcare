# AI-Healthcare Personal Dashboard — Phase 1 Design Spec

**Date:** 2026-12-26  
**Scope:** Phase 1 — Local desktop health & readiness dashboard (scientific rule-based engine, no LLM)  
**Validation:** Thresholds, formulas, and data constraints verified against sports-science literature and real `health_data.json` samples.  
**Stack:** Rust (`axum`, `tokio`, `reqwest`, `rusqlite`, `serde`, `chrono`) + lightweight static web UI (`HTML/CSS/JS` + `Chart.js`) served at `http://localhost:8080`.

---

## 1. Intent & Goals

Build a local, centralized health data store and desktop dashboard synced from `Mi Fitness -> Android Health Connect -> HCGateway (Tailscale HTTPS -> localhost:6644)` that answers: *Where do today's metrics stand against age-adjusted and personal norms, and is my body ready for hard training or recovery?*

### Phase 1 Goals
1. **Idempotent HCGateway Sync:** Authenticate against `http://localhost:6644/api/v2/login` and fetch decrypted records (`steps`, `heartRate`, `restingHeartRate`, `activeCaloriesBurned`, `totalCaloriesBurned`, `exerciseSession`, `sleepSession`, `oxygenSaturation`, `distance`) into local SQLite (`data/health.db`), deduplicated by Health Connect `id`.
2. **User Profile:** Store and edit age, sex, height, weight, resting HR baseline, BMR, and daily step goal.
3. **Scientific Rule-Based Engine (No AI):**
   - **Steps (Tudor-Locke & Bassett, 2004):** Separate 5-tier public-health bands (`<5,000` Sedentary, `5,000–7,499` Low Active, `7,500–9,999` Somewhat Active, `10,000–12,499` Active, `>=12,500` Highly Active) from personal `daily_step_goal` % attainment. Qualify intraday counts as in-progress and avoid penalizing low-step workouts (e.g., gym sessions).
   - **Heart Rate & 5 Zones:**
     - Estimate `HRmax = 208 - 0.7 * age` (Tanaka et al., 2001).
     - Deduplicate overlapping HR timestamps (prefer higher-resolution workout samples over background samples) and compute left-point time-weighted `hr_avg` (`cap = 600s`).
     - Compute `hr_resting` via provenance hierarchy: `health_connect_rhr` -> `nocturnal_proxy` (if `sleepSession` exists) -> `quiescent_daytime_proxy` (30-min buckets with `COALESCE(bucket_steps, 0) <= 20`).
     - Half-open zones `[lo, hi)`: `Z0` (`<50%`) and `Z1–Z5` (`[50,60)`, `[60,70)`, `[70,80)`, `[80,90)`, `>=90%`) using `%HRR` (Karvonen/ACSM) when `hr_resting` is available, falling back to `%HRmax`.
   - **Daily Strain (`0–100`):**
     - Primary: Gated deduplicated Banister (1991) TRIMP (`exerciseSession` OR `HRr >= 0.30`).
     - Fallback 1 (no `hr_resting`): Edwards (1993) TRIMP (`÷ 2.4` calibrated scale).
     - Fallback 2 (no HR): Ambulatory estimate from `active_kcal` (`inKilocalories`) + `steps`.
     - Logarithmic compression (Stevens/Borg) to `0–100`: Light (`0–30`), Moderate (`30–60`), High (`60–80`), Very High (`80–100`).
   - **7–14 Day Personal Baseline:** Window `[D-14, D-1]` excluding day `D`. Gate valid baseline days (`hr_covered_minutes >= 480` or `>= 16` step buckets). Tiers: `<3` days (Cold-start), `3–6` days (Provisional), `>=7–14` days (Active) with Winsorized SD and EWMA chronic load.
   - **Readiness / Recovery Status (4-State Decision Tree):** Evaluated from prior 3-day load (`D-3..D-1`) vs chronic load (`[D-14, D-4]`) + `hr_resting[D]` (+ optional `sleepSession`), never using today's incomplete strain or raw `hr_avg`. Returns `State 0` (Collecting Baseline), `Green` (Ready), `Yellow` (Moderate), or `Red` (Recover) with explicit numeric reasons and confidence level.
4. **Desktop Web Dashboard:** Date selector, manual Sync trigger, Readiness card with reasons & confidence, metric cards with threshold bars, 7/14-day trend charts, and Profile editor.

### Non-Goals (Deferred to Phase 2 & 3)
- Phase 2: Gym workout logging (`gym_sessions`, `gym_sets`) and offline InBody 570 OCR (`inbody_records`).
- Phase 3: LLM-based personalized recommendations.

---

## 2. Type-Level Invariants & Data Contracts

- `Kilocalories`: Deserialized strictly from `energy.inKilocalories` (prevents `inCalories` 1000x unit bug at compile time).
- `LocalDate`: Converted from UTC to `Asia/Ho_Chi_Minh` (`+07:00`) before daily bucketing.
- `raw_records.end_time`: Nullable for instantaneous Health Connect records.
- `daily_summaries`: Stores `hr_resting_source`, `hr_covered_minutes`, `strain_method`, `is_valid_baseline_day`, `baseline_days_count`, `confidence_level`, and `readiness_reasons_json`.

---

## 3. Verification Criteria

- `scripts/check-gates.sh` passes (`cargo fmt --check`, `cargo clippy -- -D warnings`, `cargo test`, secret/privacy check).
- Idempotency test: running sync + daily aggregation twice yields identical row counts and values.
- Empirical calibration tests matching verified `2026-12-26` sample expectations (`8,019` steps, `~780.20 kcal`, time-weighted `hr_avg ~94.75 bpm`, `hr_resting ~70.33 bpm`, Moderate strain `38–50`, Readiness `State 0`).
