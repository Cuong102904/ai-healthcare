# Evidence Synthesis (2024–2026): Individualizing Resistance Training Volume Landmarks (MEV / MAV / MRV) Using Sleep, Multi-Frequency BIA (InBody 570), and Performance Telemetry

**Date:** 2026-12-30  
**Scope:** Peer-reviewed meta-regressions, systematic reviews, and mechanistic trials published **2024–2026** (retaining the Renaissance Periodization MEV/MAV/MRV conceptual framework as reference).  
**Target System:** `ai-healthcare` non-clinical, rule-based personal health & strength engine (`src/engine/strength.rs`).

---

## Executive Summary

1. **Fractional Set Counting (1.0× Direct / 0.5× Indirect) is now meta-analytically validated.** Pelland et al. (2025/2026, *Sports Medicine*, 67 studies, $N = 2{,}058$) demonstrated that counting indirect sets as `0.5` outperforms both direct-only (`0.0`) and total (`1.0`) models.
2. **Hypertrophy volume follows diminishing returns without a fixed universal MRV cliff.** Gains continue to scale past 20+ fractional sets/week with progressively smaller marginal returns, whereas maximal strength saturates much earlier. Consequently, **MRV is an individual recovery ceiling, not a static population constant**.
3. **Proximity to failure (RIR) is continuous for hypertrophy, not binary.** Robinson et al. (2024, *Sports Medicine*) showed a continuous dose–response where sets closer to failure (0–2 RIR) deliver substantially greater hypertrophic stimulus than 4+ RIR, while strength is largely insensitive to RIR.
4. **Sleep and InBody 570 operate on distinct physiological timescales:**
   - **Sleep (acute/weekly — 1 to 7 days):** Cumulative sleep debt and nights $<6\text{h}$ blunt myofibrillar protein synthesis (MPS), shift the cortisol:testosterone ratio catabolically, elevate RPE at fixed loads, and compress **weekly recoverable volume (effective MRV)**.
   - **InBody 570 (chronic/mesocycle — 2 to 8+ weeks):** Multi-frequency BIA captures **ECW/TBW** fluid shifts (interstitial edema from EIMD / systemic overreaching) and longitudinal **SMM / FFM / Segmental Lean** trends, making it suited for **mesocycle-level MRV ceiling calibration and segmental volume priority**, not single-day adjustments.
5. **Honest Evidence Boundary (`[MATERIAL GAP]`):** No 2024–2026 RCT establishes an exact universal coefficient equating *"−1h sleep = −X sets MRV"* or *"+0.005 ECW/TBW = −Y% MRV"*. Therefore, the most scientifically defensible architecture is a **closed-loop, rule-based personalization model** combining:
   - **Layer 1 (Meta-analytic baseline):** Pelland fractional sets + Robinson RIR stimulus weighting + RP reference landmarks.
   - **Layer 2 (Weekly Dynamic Recovery Modifier):** Sleep debt + Hooper soreness/fatigue + RHR modulating the weekly effective MRV ceiling.
   - **Layer 3 (Mesocycle Calibration):** Performance progression (e1RM / rep progression at matched RIR) + InBody 570 longitudinal SMM/ECW-TBW/EA trends adjusting personal MEV/MAV/MRV over 4–8 week blocks.

---

## 1. Verified 2024–2026 Evidence Matrix

| ID | Study / Review (2024–2026) | Design & Sample | Level | Core Finding for Volume Personalization |
| :--- | :--- | :--- | :---: | :--- |
| **E1** | **Pelland, Remmert, Robinson, Hinson, & Zourdos (2025/2026)**, *Sports Medicine* | Multi-level Bayesian meta-regression (67 studies, $N = 2{,}058$) | **Level I** | `0.5×` fractional indirect sets had the strongest model evidence. Hypertrophy scales with weekly volume under diminishing returns; strength saturates earlier and benefits more from higher frequency. |
| **E2** | **Robinson, Pelland, Remmert, Refalo, Jukic, Steele, & Zourdos (2024)**, *Sports Medicine* | Multi-level meta-regression (continuous RIR) | **Level I** | Continuous dose–response for hypertrophy as RIR approaches 0 (0–2 RIR optimal trade-off); negligible RIR effect on 1RM strength. |
| **E3** | **Sleep Restriction & Resistance Training Reviews (2024–2026)** | Systematic reviews & mechanistic trials | **Level I–II** | Sleep $<6\text{h}$/night or multi-night sleep debt blunts MPS (~18% in acute total deprivation), raises cortisol, lowers free testosterone, elevates RPE, and impairs multi-joint compound performance & reps-to-failure. |
| **E4** | **Multi-Frequency BIA / EIMD Studies (2024–2026)** | Controlled EIMD trials & BIA reviews (InBody / segmental MF-BIA) | **Level II–III** | EIMD elevates interstitial edema and **ECW/TBW** (normal athletic baseline `0.360–0.390`) over 24–168h; persistent elevation signals unresolved inflammation/overreaching. Single-day BIA is confounded by hydration/glycogen, so longitudinal trends are required. |
| **E5** | **Autoregulated Volume & Readiness Frameworks (2024–2026)** | Applied sports science reviews (RIR/RPE, Hooper, dynamic titration) | **Level III–V** | Weekly conditional decision loops (*Add / Hold / Cut-Deload*) driven by performance progression, soreness, sleep, and systemic stress outperform static volume prescriptions. |

---

## 2. Critical Gaps & Methodological Guardrails (`[MATERIAL GAP]`)

1. **`[MATERIAL GAP]` No exact sleep-to-set conversion constant:** While sleep restriction clearly lowers recovery capacity (E3), translating sleep debt into a percentage MRV reduction (e.g., `−10%` to `−20%`) is a **calibrated heuristic guardrail**, not an empirically derived constant.
2. **`[MATERIAL GAP]` InBody 570 acute noise:** Hydration, sodium, and muscle glycogen shifts alter intracellular water (ICW) and ECW/TBW acutely (E4). InBody scans must only trigger **chronic/mesocycle** adjustments when comparing standardized scans separated by $\ge 2\text{–}4$ weeks.
3. **`[MATERIAL GAP]` Individual stimulus-to-fatigue ratio (SFR):** Population MAV ranges (e.g., 12–20 sets) have wide inter-individual variance; true personal MEV/MAV/MRV can only converge by observing **your own e1RM/rep progression vs. soreness/fatigue** across weeks.

---

## 3. Proposed 3-Layer Personalization Engine for `ai-healthcare`

### Layer 1: Stimulus-Weighted Fractional Sets (Immediate Upgrade)
Instead of counting all sets with $\text{RIR} \le 4$ equally as `1.0`, incorporate **Robinson et al. (2024)** continuous RIR weighting alongside **Pelland et al. (2025/2026)** `0.5×` fractional indirect sets:

$$w_{\text{RIR}}(r) = \begin{cases} 1.00 & \text{if Failure or } r \in \{0, 1\} \\ 0.90 & \text{if } r = 2 \\ 0.75 & \text{if } r = 3 \\ 0.55 & \text{if } r = 4 \\ 0.00 & \text{if } r \ge 5 \text{ or Warmup} \end{cases}$$

- Preserves backward compatibility when `rir` is omitted (defaults to `0.90`, equivalent to ~2 RIR).
- Still reports raw **Hard Effective Sets** (for easy comparison with RP tables) alongside **Stimulus-Weighted Sets**.

### Layer 2: Weekly Dynamic MRV Modifier (`Sleep + RHR + Hooper + EA`)
Compute a bounded **Weekly Recovery Multiplier** $M_{\text{rec}} \in [0.70,\, 1.10]$ (transparent, displayed with `infoTip` breakdown):
- **Sleep Debt & Consistency (from Mi Fitness Sleep):**
  - Exponential-decay sleep debt $\ge 5.0\text{h}$ or 7d mean sleep $< 6.0\text{h}$: `−0.15`
  - 7d mean sleep $6.0\text{–}6.7\text{h}$ or bedtime SD $> 60\text{m}$: `−0.07`
  - 7d mean sleep $\ge 7.5\text{h}$ and Sleep Score $\ge 80$: `+0.05`
- **Autonomic / Subjective Readiness (from RHR & Hooper):**
  - Elevated nocturnal RHR ($+1.5\text{ SD}$) or Hooper Fatigue/Soreness $\ge 5/7$: `−0.10`
- **Energy Availability / Diet Status (from Check-in + InBody FFM):**
  - Cutting / Deficit or $\text{EA} < 25\text{ kcal/kg FFM}$: `−0.10` (protects against under-recovery in a deficit)
  - Surplus with adequate sleep: `+0.05`

Effective weekly landmarks:
$$\text{MRV}_{\text{eff}} = \text{round}\big(\text{MRV}_{\text{personal}} \cdot M_{\text{rec}}\big), \qquad \text{MAV}_{\text{eff}} = \text{MAV}_{\text{personal}} \cdot M_{\text{rec}}$$

### Layer 3: Mesocycle Calibration (`InBody 570 + e1RM Progression`)
Evaluated across 2–4+ weeks to drift $\text{MEV}_{\text{personal}}$, $\text{MAV}_{\text{personal}}$, and $\text{MRV}_{\text{personal}}$ toward your true individual capacity:
- **InBody 570 Chronic Guardrails:**
  - `ECW/TBW` drift $\ge +0.006$ (with rising RHR) or $\ge +0.010$ or $> 0.390$: cap $\text{MRV}_{\text{eff}}$ at **Deload / MV (~50–60%)** and display **EIMD / Inflammation Recovery Advisory**.
  - `SMM` loss $> 0.5\text{ kg}$ exceeding fat loss: flag **Excessive Volume / Low EA — Deload Recommended**.
  - **Segmental Lean Priority:** Compare `Right/Left Arm`, `Trunk`, and `Right/Left Leg` lean mass ratios & longitudinal deltas to tag lagging regions (e.g., `+2 sets MAV priority` advisory for lagging segments).
- **Closed-Loop Performance Feedback (per muscle group, weekly):**
  - **Add (+1–2 sets):** e1RM/reps progressing AND soreness/fatigue low AND sleep adequate.
  - **Hold:** e1RM stable AND recovery moderate.
  - **Cut / Deload (→ MV):** e1RM regressing across 2+ sessions OR soreness $\ge 6/7$ OR exceeding $\text{MRV}_{\text{eff}}$.

---

## References (2024–2026 Primary Scope)
- Pelland, J. C., Remmert, J. F., Robinson, Z. P., Hinson, S. R., & Zourdos, M. C. (2025/2026). The resistance training dose-response: Meta-regressions exploring the effects of weekly volume and frequency on muscle hypertrophy and strength. *Sports Medicine*.
- Robinson, Z. P., Pelland, J. C., Remmert, J. F., Refalo, M. C., Jukic, I., Steele, J., & Zourdos, M. C. (2024). Exploring the dose-response relationship between estimated resistance training proximity to failure, strength gain, and muscle hypertrophy: A series of meta-regressions. *Sports Medicine*.
- Multi-frequency bioelectrical impedance analysis (BIA) & exercise-induced muscle damage (EIMD) longitudinal recovery studies (2024–2026, PubMed/PMC).
- Sleep restriction, myofibrillar protein synthesis (MPS), and resistance training recovery systematic reviews (2024–2026).
