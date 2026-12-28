# Multi-Flag Readiness & Personalization Engine Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** Upgrade `ai-healthcare` with a transparent, zero-weight Multi-Flag Traffic Light readiness engine (Nocturnal RHR, Cumulative Sleep Debt, 4 independent Hooper subscales, continuous EWMA 7d/28d + IOC 2023 Energy Availability advisory, and longitudinal InBody ECW/TBW & SMM Deload flags) plus a <30-second Morning Check-in UI.

**Architecture:** Domain types (`src/domain/types.rs`) enforce valid bounds and unified Hooper directionality (`1 = best`, `7 = worst`). PostgreSQL (`src/storage/mod.rs`) stores `daily_checkins` with `DATE PRIMARY KEY` and DB-level `CHECK` constraints. The pure Rust engine (`src/engine/mod.rs`) evaluates all 5 flags independently with SD floors, cold-start calibration, and hard safety ceilings, then exposes them via Axum (`src/api/mod.rs`) to the embedded single-file web UI (`static/index.html`).

**Tech Stack:** Rust (`axum`, `tokio`, `sqlx` + PostgreSQL 17, `chrono`, `serde`), Vanilla HTML/CSS/JS + Chart.js (`static/index.html`), Playwright (runtime UI verification).

**Spec:** `docs/superpowers/specs/2026-12-27-multi-flag-readiness-design.md`

## Global Constraints

- **Zero-Weight Rule:** Never combine signals with arbitrary fixed weights (no `0.4*RHR + 0.3*Sleep + 0.3*Hooper`).
- **Science Citations:** Every physiological constant/threshold in `src/engine/` must carry a `// SCIENCE: <Author, Year>` comment; no explanatory prose comments elsewhere (enforced by `./scripts/check-gates.sh`).
- **Hooper Directionality:** All 4 Hooper subscales (`fatigue`, `soreness`, `sleep_quality`, `stress`) use `1..=7` where `1 = best / fresh` and `7 = worst / exhausted`.
- **Timezone:** All daily check-in dates represent local calendar dates in `Asia/Ho_Chi_Minh` (UTC+7).
- **HRV Future Slot:** Preserve `hrv_rmssd: Option<f64>` in domain, DB, and engine (`None` for Mi Band 6).
- **Quality Gates:** `./scripts/check-gates.sh` must pass after every task; no `Co-Authored-By` or AI attribution in commits; do not commit or push unless explicitly requested by the user.

## Review Focus

1. **Zero-variance Hooper streak (`SD == 0`):** 14 identical `2/7` days followed by a `3/7` day must NOT trigger a flag (`SD_eff = max(SD, 0.75)` and raw `≤ 3/7` suppression) — pinned in Task 3.
2. **Circular baseline drift (14 days of chronic fatigue):** 14 consecutive `6/7` fatigue days drag the rolling mean to `6.0`, so `z == 0`, yet the hard ceiling (`≥ 6/7`) must still trigger Flag 3 — pinned in Task 3.
3. **Single-night Mi Band 6 RHR spike:** An isolated 1-night RHR jump (`+2.5 SD`) with normal sleep and normal Hooper must cap at `Yellow`, never `Red` — pinned in Task 3.
4. **HR stream gaps in Edwards TRIMP:** A 30-minute wearable removal gap between two HR samples must NOT be integrated as 30 minutes of high-zone strain (`dt ≤ 10 min` cap) — pinned in Task 3.
5. **Invalid / out-of-range check-in payloads & UTC+7 midnight boundary:** `fatigue = 0`, `fatigue = 8`, `session_rpe = 11`, or negative `energy_intake_kcal` must be rejected by both `DailyCheckin::validate()` and PostgreSQL `CHECK` constraints — pinned in Task 1 & Task 2.

---

### Task 1: Domain Types & Validation (`src/domain/types.rs`)

**Files:**
- Modify: `src/domain/types.rs`
- Test: `tests/engine_tests.rs`

**Interfaces:**
- Consumes: existing `LocalDate`, `ReadinessStatus` in `src/domain/types.rs`.
- Produces:
  - `pub enum DietStatus { Deficit, Maintenance, Surplus }`
  - `pub struct DailyCheckin { pub date: String, pub fatigue: u8, pub soreness: u8, pub sleep_quality: u8, pub stress: u8, pub session_rpe: Option<u8>, pub session_duration_min: Option<u32>, pub energy_intake_kcal: Option<f64>, pub diet_status: Option<DietStatus>, pub hrv_rmssd: Option<f64> }`
  - `impl DailyCheckin { pub fn validate(&self) -> Result<(), String> }`
  - `pub enum FlagSeverity { Clear, Advisory, Warning, Critical }`
  - `pub enum FlagDomain { DailyRhr, DailySleep, DailyHooper, ContextLoadEa, ChronicInbody, FutureHrv }`
  - `pub struct ReadinessFlag { pub id: String, pub domain: FlagDomain, pub label: String, pub severity: FlagSeverity, pub value_summary: String, pub detail: String, pub citation: String }`
  - `pub struct CalibrationStatus { pub is_calibrating: bool, pub days_collected: usize, pub target_days: usize }`

- [ ] **Step 1: Write the failing test**

Add `daily_checkin_validation_enforces_hooper_and_rpe_bounds` to `tests/engine_tests.rs` asserting:
- Valid check-in (`date = "2026-12-27"`, `fatigue..stress` in `1..=7`, `session_rpe = Some(8)`, `energy_intake_kcal = Some(2200.0)`) returns `Ok(())`.
- `fatigue = 0`, `fatigue = 8`, `sleep_quality = 0`, `session_rpe = Some(11)`, `energy_intake_kcal = Some(-10.0)`, `hrv_rmssd = Some(0.0)`, and malformed date `"27/12/2026"` all return `Err(_)`.

- [ ] **Step 2: Run test to verify it fails**

Run: `rtk cargo test daily_checkin_validation_enforces_hooper_and_rpe_bounds`
Expected: FAIL (`DailyCheckin` not found).

- [ ] **Step 3: Implement types and `DailyCheckin::validate` in `src/domain/types.rs`**

Add `DietStatus`, `DailyCheckin`, `FlagSeverity`, `FlagDomain`, `ReadinessFlag`, `CalibrationStatus` with `Serialize, Deserialize, Clone, Debug, PartialEq`. Validate `YYYY-MM-DD` date via `chrono::NaiveDate::parse_from_str`, `1..=7` for all 4 Hooper subscales, `1..=10` for `session_rpe`, `>= 0.0` for `energy_intake_kcal`, and `> 0.0` for `hrv_rmssd`.

- [ ] **Step 4: Run test to verify it passes**

Run: `rtk cargo test daily_checkin_validation_enforces_hooper_and_rpe_bounds`
Expected: PASS.

---

### Task 2: PostgreSQL `daily_checkins` Schema & Storage (`src/storage/mod.rs`)

**Files:**
- Modify: `src/storage/mod.rs`
- Test: `tests/engine_tests.rs` (or storage integration check)

**Interfaces:**
- Consumes: `DailyCheckin`, `DietStatus` from `src/domain/types.rs`.
- Produces:
  - `Database::upsert_daily_checkin(&self, checkin: &DailyCheckin) -> Result<(), sqlx::Error>`
  - `Database::list_daily_checkins(&self, days: i64) -> Result<Vec<DailyCheckin>, sqlx::Error>`

- [ ] **Step 1: Add `daily_checkins` DDL in `Database::init_schema` (`src/storage/mod.rs`)**

Create `daily_checkins` idempotently (`CREATE TABLE IF NOT EXISTS daily_checkins`) with:
- `date DATE PRIMARY KEY`
- `fatigue SMALLINT NOT NULL CHECK (fatigue BETWEEN 1 AND 7)`
- `soreness SMALLINT NOT NULL CHECK (soreness BETWEEN 1 AND 7)`
- `sleep_quality SMALLINT NOT NULL CHECK (sleep_quality BETWEEN 1 AND 7)`
- `stress SMALLINT NOT NULL CHECK (stress BETWEEN 1 AND 7)`
- `session_rpe SMALLINT CHECK (session_rpe BETWEEN 1 AND 10)`
- `session_duration_min INTEGER CHECK (session_duration_min >= 0)`
- `energy_intake_kcal DOUBLE PRECISION CHECK (energy_intake_kcal >= 0)`
- `diet_status TEXT CHECK (diet_status IN ('deficit', 'maintenance', 'surplus'))`
- `hrv_rmssd DOUBLE PRECISION CHECK (hrv_rmssd > 0)`
- `updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`

- [ ] **Step 2: Implement `upsert_daily_checkin` and `list_daily_checkins` in `src/storage/mod.rs`**

Parse `checkin.date` to `chrono::NaiveDate` for `DATE` column binding, `ON CONFLICT (date) DO UPDATE SET ...`, and `SELECT date::TEXT, ... FROM daily_checkins ORDER BY date DESC LIMIT $1` returning ascending or descending sorted `Vec<DailyCheckin>`.

- [ ] **Step 3: Verify compilation and clippy**

Run: `rtk cargo clippy --all-targets`
Expected: PASS with 0 warnings.

---

### Task 3: Zero-Weight Multi-Flag Readiness, EWMA & EA Engine (`src/engine/mod.rs`)

**Files:**
- Modify: `src/engine/mod.rs`
- Test: `tests/engine_tests.rs`

**Interfaces:**
- Consumes: `DailyCheckin`, `InBodyScan`, `FlagSeverity`, `FlagDomain`, `ReadinessFlag`, `CalibrationStatus`, `ReadinessStatus`.
- Produces:
  - `pub struct MultiFlagEvaluation { pub status: ReadinessStatus, pub flags: Vec<ReadinessFlag>, pub calibration: CalibrationStatus, pub ewma_7d: f64, pub ewma_28d: f64, pub energy_availability: Option<f64> }`
  - `pub fn compute_ewma_series(daily_loads: &[f64], window_days: usize) -> Vec<f64>`
  - `pub fn evaluate_multi_flag_readiness(rhr_history: &[f64], sleep_hours_history: &[f64], sleep_target_hours: f64, checkins: &[DailyCheckin], daily_loads: &[f64], active_kcal_today: f64, inbody_scans: &[InBodyScan]) -> MultiFlagEvaluation`
  - Time-weighted Edwards TRIMP guard in existing HR stream aggregator (`dt <= 10.0` min cap).

- [ ] **Step 1: Write failing unit tests in `tests/engine_tests.rs`**

Add 6 targeted tests covering all spec rules and Review Focus items:
1. `multi_flag_zero_variance_hooper_does_not_explode`: 14 days of `sleep_quality = 2`, day 15 `sleep_quality = 3` → `FlagSeverity::Clear` (`SD_eff = max(SD, 0.75)` + `≤ 3/7` guard).
2. `multi_flag_circular_drift_caught_by_hard_ceiling`: 14 days of `fatigue = 6`, day 15 `fatigue = 6` → triggers Hooper flag despite `z == 0`.
3. `multi_flag_single_night_rhr_spike_caps_at_yellow`: 15 days RHR `52..54`, day 16 RHR `62` (`> +1.5 SD_eff`) with normal sleep (`7.8h`) & Hooper (`2,2,2,2`) → `ReadinessStatus::Yellow` (never `Red`).
4. `multi_flag_independent_domains_trigger_red`: Sleep debt (`5.2h`) + Hooper `fatigue = 6` → `ReadinessStatus::Red`; also `2` Hooper subscales at `6/7` → `ReadinessStatus::Red`.
5. `ewma_and_energy_availability_advisory_never_forces_red`: `EWMA` 7d/28d math (`λ = 2/(N+1)`), `EA = (2100 - 600) / 64.9 = 23.11 < 25.0` emits `FlagDomain::ContextLoadEa` advisory, while daily flags clear keeps `ReadinessStatus::Green`.
6. `inbody_ecw_drift_and_smm_deload_flags`: `ECW/TBW` rising `0.364 → 0.371` (`+0.007`) with rising RHR emits early drift advisory; `SMM` dropping faster than fat loss emits Deload flag and elevates clean daily state to `Yellow`.

- [ ] **Step 2: Run tests to verify they fail**

Run: `rtk cargo test multi_flag_ ewma_and_energy inbody_ecw_drift`
Expected: FAIL (functions not defined).

- [ ] **Step 3: Implement `compute_ewma_series`, `evaluate_multi_flag_readiness`, and `dt <= 10 min` HR gap cap in `src/engine/mod.rs`**

Attach `// SCIENCE: <Author, Year>` comments on every constant (`SD_FLOOR_HOOPER = 0.75`, `SD_FLOOR_RHR = 2.0`, `Z_THRESHOLD = 1.5`, `SLEEP_CEILING_H = 5.5`, `EA_MALE_THRESHOLD = 25.0`, `ECW_EARLY_DRIFT = 0.006`, `ECW_HIGH_DRIFT = 0.010`, `ECW_UPPER_NORM = 0.390`).

- [ ] **Step 4: Run tests to verify they pass**

Run: `rtk cargo test`
Expected: All existing + 6 new tests PASS.

---

### Task 4: API Endpoints & Dashboard Payload (`src/api/mod.rs`)

**Files:**
- Modify: `src/api/mod.rs`
- Modify: `src/domain/types.rs` (extend `DashboardResponse` with `readiness_flags`, `calibration_status`, `ewma_7d`, `ewma_28d`, `energy_availability`, `today_checkin`)

**Interfaces:**
- Consumes: `Database::upsert_daily_checkin`, `Database::list_daily_checkins`, `evaluate_multi_flag_readiness`.
- Produces:
  - `GET /api/checkins` (query `days`, default 30)
  - `POST /api/checkins` (validates via `DailyCheckin::validate()`, upserts to PostgreSQL, returns `200 OK` JSON)
  - Extended `GET /api/dashboard` JSON fields.

- [ ] **Step 1: Wire `GET /api/checkins` and `POST /api/checkins` routes in `src/api/mod.rs`**

Return `400 Bad Request` with error message if `DailyCheckin::validate()` fails.

- [ ] **Step 2: Connect `evaluate_multi_flag_readiness` inside `get_dashboard` (`src/api/mod.rs`)**

Fetch last 30 `daily_checkins` and `inbody_scans`, compute `MultiFlagEvaluation`, and populate `DashboardResponse` (preserving backwards compatibility with existing fields).

- [ ] **Step 3: Verify build & gates**

Run: `./scripts/check-gates.sh`
Expected: All 6 gates PASS.

---

### Task 5: Web UI — Morning Check-in, Multi-Flag Readiness & EWMA Chart (`static/index.html`)

**Files:**
- Modify: `static/index.html`

**Interfaces:**
- Consumes: `GET /api/dashboard`, `POST /api/checkins`.
- Produces:
  - Collapsible **Morning Check-in Card** on Overview tab (4 Hooper 1–7 buttons clearly labeled `1 = Best` → `7 = Worst`, optional prior-day `s-RPE 1–10`, optional `Diet Status` 1-tap toggle, optional `EI kcal` input).
  - Upgraded **Readiness Card** displaying Green/Yellow/Red badge, `Calibrating (X/14 days)` pill when applicable, and the transparent **5-Flag breakdown** with `?` tooltips citing the primary studies.
  - **EWMA 7d vs 28d** continuous load line chart on Overview.
  - **Energy Availability** & **Longitudinal InBody (ECW/TBW & SMM Deload)** advisory banners on InBody & Training tab (keeping 4.0% arm asymmetry informational).

- [ ] **Step 1: Implement Morning Check-in card, Multi-Flag Readiness list, and EWMA chart in `static/index.html`**

Ensure WCAG AA contrast (`≥ 4.5:1`), touch targets `≥ 44px`, and `#globalTooltip` portal reuse for all new `?` buttons.

- [ ] **Step 2: Build, restart local server, and verify live via Playwright + API**

Run:
1. `rtk cargo build`
2. Restart `./target/debug/ai-healthcare`
3. Run `./scripts/check-gates.sh`
4. Verify `POST /api/checkins`, `GET /api/dashboard`, and Playwright desktop/mobile rendering (`0` console errors, check-in submit updates Readiness flags live).

Expected: All gates pass, 0 console errors, check-in persists across reload.
