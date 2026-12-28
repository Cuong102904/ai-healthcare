# Phase 1 Design Spec: Zero-Weight Multi-Flag Readiness & Personalization Engine

**Date:** 2026-12-27  
**Status:** Draft for Approval  
**Scope:** Personal daily readiness, load, energy availability, and longitudinal body-composition monitoring (non-clinical, rule-based, zero arbitrary weights).

---

## 1. Intent & Why

Current `ai-healthcare` ingests Xiaomi Mi Band 6 data (HR, sleep, steps, calories, SpO2, stress) and InBody 570 scans (`FFM`, `BMR`, `SMM`, `PBF`, `ECW/TBW`, segmental lean/fat), but its readiness evaluation lacks:
1. Personalized rolling-baseline statistics (Z-score / Smallest Worthwhile Change — SWC) for nocturnal RHR and subjective wellness.
2. Daily subjective monitoring (Hooper Index subscales + Session-RPE) proven more sensitive than single objective markers when HRV is unavailable.
3. Continuous load modeling (Edwards TRIMP + EWMA 7/28) and Energy Availability (IOC 2023 REDs) tied to InBody `FFM`.
4. Cross-tier longitudinal flags (InBody `ECW/TBW` inflation & `SMM` loss during fat-loss phases).

This design upgrades `ai-healthcare` to a **transparent, zero-weight Multi-Flag Traffic Light System** grounded in peer-reviewed sports science, with a clean plug-in slot for future nocturnal HRV (`hrv_rmssd: Option<f64>`).

---

## 2. Goals, Non-Goals & Anti-Goals

### Goals
- **Zero-Weight Transparency:** Never combine heterogeneous signals using invented fixed weights (e.g., `0.4 * RHR + 0.3 * Sleep + 0.3 * Hooper`). Every flag is evaluated independently against either an individual rolling baseline (14–30 days) or a published peer-reviewed threshold.
- **Morning Actionability:** Deliver a clear **Green / Yellow / Red** readiness status every morning on the Overview tab, listing every triggered flag and its physiological reason.
- **Subscale-Level Hooper Check-in:** Capture a <30-second morning check-in (4 independent Hooper subscales + optional prior-day s-RPE and Energy Intake `EI`) and evaluate each subscale independently (Saw et al., 2016).
- **Continuous Load & Energy Context:** Prioritize Edwards TRIMP for 1-minute HR streams, track EWMA 7-day / 28-day as continuous curves (no rigid ACWR cutoffs), detect HR–RPE decoupling, and estimate Energy Availability (`EA = (EI - EEE) / FFM`).
- **Longitudinal InBody Flags:** Detect `ECW/TBW` upward drift (EIMD / fluid retention) and disproportionate `SMM` loss during fat-loss phases (Deload trigger).
- **HRV-Ready Architecture:** Reserve `hrv_rmssd: Option<f64>` in the domain and engine so a future HRV-capable wearable plugs in as Flag 6 without refactoring.

### Non-Goals (Phase 2)
- **N-of-1 Ridge Regression** (Model B): Deferred until ≥30–60 days of daily check-in + performance data are accumulated in PostgreSQL.
- **Clinical Blood Biomarker Module** (Ferritin + hs-CRP, CK/AST/ALT, Vitamin D, HbA1c): Deferred to Phase 2.
- **Clinical Diagnosis:** This system is strictly non-clinical and lifestyle/training-focused.

### Anti-Goals (Failure Conditions)
- Fabricating a 0–100 composite score using arbitrary weights.
- Triggering a **Red** alert from a single noisy Mi Band 6 RHR reading or SpO2 reading.
- Collapsing the 4 Hooper subscales into a single summed score (which reduces sensitivity per Saw et al., 2016).
- Flagging normal racquet-sport arm asymmetry (e.g., 4.0% right/left lean mass difference) as an injury risk.

---

## 3. Architecture: The 5 Independent Flags + Consensus Rule

### 3.1 Cold-Start, SD Floor & Anti-Drift Rules
- Individual statistical baselines require **minimum 7 days** for rolling averages and **14–30 days** for stable Standard Deviation (`SD`) and Smallest Worthwhile Change (`SWC = 0.5 × SD`, Buchheit 2014; Plews et al. 2013).
- When `< 14` valid samples exist for a signal, the engine marks that signal as `Calibrating (X/14 days)` and falls back to conservative absolute bounds without triggering false Red alerts.
- **SD Floor (prevents Z-score explosion on discrete scales):** Enforce `SD_eff = max(SD, 0.75)` for 1–7 Hooper subscales and `SD_eff = max(SD, 2.0 bpm)` for Nocturnal RHR. Additionally, a Hooper subscale never triggers a flag if its raw value is `≤ 3/7`.
- **Anti-Circular-Drift (Absolute Safety Ceiling):** To prevent multi-week accumulated fatigue from dragging the 30-day rolling baseline upward and masking fatigue, hard safety ceilings (`Hooper subscale ≥ 6/7` or `TST < 5.5h`) always trigger their flag regardless of Z-score.

### 3.2 Flag Definitions

| # | Flag | Data Source | Evaluation Logic | Scientific Basis |
| :--- | :--- | :--- | :--- | :--- |
| **1** | **Nocturnal RHR** *(Daily)* | Mi Band 6 (`10th percentile` of nocturnal sleep HR, not whole-night mean) | 7-day rolling mean (and last night) vs. 14–30d baseline (`SWC` / `+1.5 SD_eff`). Single-night RHR spike alone cannot trigger Red (max Yellow) due to Mi Band 6 PPG variance. | Plews et al. (2013), Buchheit (2014), Fuller et al. (2020) |
| **2** | **Cumulative Sleep Debt** *(Daily)* | Mi Band 6 (`TST`) | Rolling 7–14 day cumulative sleep deficit vs. personal target (default `7.5h`, configurable in profile), plus hard ceiling `TST < 5.5h`. Independent of subjective sleepiness. | Van Dongen et al. (2003), NSF |
| **3** | **Hooper Subscales (4 independent)** *(Daily)* | Morning Check-in (`1–7` unified directionality: `1 = best`, `7 = worst` for Fatigue, Soreness/DOMS, Perceived Sleep, Life/Work Stress) | Each of the 4 items is tracked independently against its own 14–30d baseline (`z > +1.5 SD_eff` and raw `≥ 4/7`, or hard ceiling `≥ 6/7`). | Saw, Main & Gastin (2016) *BJSM* |
| **4** | **Load & Energy Availability** *(Context / Advisory)* | Mi Band 6 HR (time-weighted Edwards TRIMP, only integrating intervals with `dt ≤ 10 min`, plus `HR coverage %`) + `s-RPE` + InBody `FFM` + optional `EI` | (a) Continuous **EWMA 7d / 28d** (`λ = 2/(N+1)`) trend + HR–RPE decoupling note; (b) If `EI` logged: `EA = (EI - EEE) / FFM < 25 kcal/kg FFM/day` displays an **Advisory** banner (never triggers Red alone due to ±20–30% EI/EEE error). | Williams et al. (2017) *BJSM*, Impellizzeri et al. (2020/2021), IOC REDs Consensus (Mountjoy et al., 2023) |
| **5** | **Longitudinal InBody** *(Chronic / Advisory)* | InBody 570 scans (≥2 standardized scans) | (a) `ECW/TBW` early drift **`≥ +0.006`** from personal baseline alongside rising RHR → fluid retention / EIMD advisory; **`≥ +0.010`** or **`> 0.390`** → high drift warning; (b) `SMM` loss exceeding fat-loss proportion + elevated Hooper fatigue → **Deload** advisory. Segmental arm asymmetry `< 10%` is informational only. | Multi-frequency BIA EIMD studies (2024, PMC11229765), Parkinson et al. (2021) |
| *(6)* | *(Future HRV Slot)* | `hrv_rmssd: Option<f64>` | Reserved interface (`None` for Mi Band 6); when populated, evaluates 7-day rolling `ln(RMSSD)` vs. 30-day SWC. | Plews et al. (2013), Buchheit (2014) |

### 3.3 Traffic Light Consensus Rule (Zero-Weight, Strict Separation)
Daily Readiness (Flags 1–3) and Chronic/Context Advisories (Flags 4–5) are evaluated cleanly without contradiction:
- **Green (Ready to Train Hard):** `0` active daily flags (Flags 1–3 clear) AND no active Chronic Deload advisory (Flag 5).
- **Yellow (Moderate / Adjust Load):**
  - Exactly `1` daily flag group active (e.g., isolated single-night RHR spike, OR Sleep Debt alone, OR `1` Hooper subscale elevated), **OR**
  - All daily flags clear (`0`), but a Chronic Deload / High ECW Drift advisory (Flag 5) is active.
- **Red (Recover / Light Only):**
  - `≥ 2` **independent daily domains** active simultaneously (e.g., `[RHR or Sleep Debt]` + `≥ 1 Hooper subscale`), **OR**
  - `≥ 2` Hooper subscales simultaneously hit the extreme ceiling (`≥ 6/7`).
- Flag 4 (`EA` / `EWMA`) renders as a dedicated **Context Advisory Banner** and never independently forces Red.

---

## 4. Data Model, API & UI Scope

### 4.1 PostgreSQL Storage (`src/storage/mod.rs`)
Add table `daily_checkins` with DB-level `CHECK` constraints and explicit Hooper directionality (`1 = best`, `7 = worst`):
- `date DATE PRIMARY KEY` (client local date in `Asia/Ho_Chi_Minh`, UTC+7)
- `fatigue SMALLINT NOT NULL CHECK (fatigue BETWEEN 1 AND 7)` (`1 = fresh`, `7 = exhausted`)
- `soreness SMALLINT NOT NULL CHECK (soreness BETWEEN 1 AND 7)` (`1 = no soreness`, `7 = severe DOMS`)
- `sleep_quality SMALLINT NOT NULL CHECK (sleep_quality BETWEEN 1 AND 7)` (`1 = very restful`, `7 = very poor`)
- `stress SMALLINT NOT NULL CHECK (stress BETWEEN 1 AND 7)` (`1 = very low`, `7 = very high`)
- `session_rpe SMALLINT CHECK (session_rpe BETWEEN 1 AND 10)` (optional prior-day workout RPE)
- `session_duration_min INTEGER CHECK (session_duration_min >= 0)` (optional, for `s-RPE = RPE × duration`)
- `energy_intake_kcal DOUBLE PRECISION CHECK (energy_intake_kcal >= 0)` (optional, for IOC `EA` calculation)
- `diet_status TEXT CHECK (diet_status IN ('deficit', 'maintenance', 'surplus'))` (optional 1-tap fallback)
- `hrv_rmssd DOUBLE PRECISION CHECK (hrv_rmssd > 0)` (nullable future slot)
- `updated_at TIMESTAMPTZ NOT NULL DEFAULT NOW()`

### 4.2 API Endpoints (`src/api/mod.rs`)
- `GET /api/checkins?days=30` — returns recent daily check-ins.
- `POST /api/checkins` — validates bounds (`1..=7`, `1..=10`, non-negative kcal) and upserts today's check-in, immediately reflected in `/api/dashboard`.
- Extend `/api/dashboard` response with `readiness_flags: Vec<ReadinessFlag>`, `calibration_status`, `ewma_7d`, `ewma_28d`, `energy_availability_kcal_per_kg_ffm`, and `inbody_longitudinal_flags`.

### 4.3 Engine & Quality Gates (`src/engine/mod.rs`, `tests/engine_tests.rs`)
- Every physiological constant/threshold carries a `// SCIENCE: <Author, Year>` comment.
- Unit tests verify:
  - Cold-start calibration (`< 14` days) never triggers false Red.
  - Single-night RHR spike alone produces Yellow, not Red.
  - Individual Hooper subscale breach (`1` of `4` items) triggers Flag 3 even when the other 3 items are `1/7`.
  - `EWMA` 7d/28d math (`λ = 2/(N+1)`).
  - `EA = (EI - EEE) / FFM` triggers below `25.0 kcal/kg FFM/day` for `FFM = 64.9 kg`.
  - Longitudinal `ECW/TBW` drift and `SMM` loss deload flag.

### 4.4 Web UI (`static/index.html`)
- **Overview Tab:**
  - Compact **Morning Check-in Card** (4 Hooper 1–7 selectors + optional s-RPE / Diet Status / EI) that collapses to a summary badge once submitted for today.
  - Upgraded **Readiness Card** displaying the **Green / Yellow / Red** badge plus the exact list of **5 transparent flags** (each showing value, baseline status / calibrating badge, and `?` tooltip with science citation).
  - **EWMA 7d vs 28d** continuous load chart alongside Edwards TRIMP.
- **InBody & Training Tab:**
  - Display longitudinal `ECW/TBW` & `SMM` Deload status and estimated **Energy Availability (kcal/kg FFM)** when `EI` is provided.
  - Keep segmental asymmetry informational (no false injury alert at 4.0%).

---

## 5. Decisions Left to the Builder
- Exact CSS/layout styling of the collapsible Morning Check-in card (matching existing dark theme & WCAG AA contrast ≥ 4.5:1).
- Exact SQL migration helper inside `Database::init_schema` (idempotent `CREATE TABLE IF NOT EXISTS`).
- Chart.js styling for the EWMA 7d/28d dual-line overlay.
