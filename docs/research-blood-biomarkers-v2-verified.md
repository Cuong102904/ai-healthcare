# Verified Evidence Synthesis & Skeptic Audit: Blood Biomarkers × Wearables × InBody 570 × Strength Training × Supplements (v2)

**Audit Scope:** Independent verification, cross-pillar contradiction audit, and GRADE decision matrix across 113 peer-reviewed publications and clinical guidelines synthesized in 5 pillar reports:
- [pillar-1-biological-variation-rcv.md](file:///home/amira/Desktop/DEV/theinfitech/ai-healthcare/docs/research/pillar-1-biological-variation-rcv.md) (22 papers — Biological Variation, RCV, MRI, Lab Freshness)
- [pillar-2-strength-training-biomarkers.md](file:///home/amira/Desktop/DEV/theinfitech/ai-healthcare/docs/research/pillar-2-strength-training-biomarkers.md) (25 papers — Resistance Training × Biomarkers & Differential Risks)
- [pillar-3-wearables-biomarkers.md](file:///home/amira/Desktop/DEV/theinfitech/ai-healthcare/docs/research/pillar-3-wearables-biomarkers.md) (22 papers — Consumer Wearables × Clinical Labs, Sleep, RHR, SpO2)
- [pillar-4-inbody-bia-biomarkers.md](file:///home/amira/Desktop/DEV/theinfitech/ai-healthcare/docs/research/pillar-4-inbody-bia-biomarkers.md) (22 papers — InBody 570/770 MF-BIA × Cardiometabolic & Fluid Markers)
- [pillar-5-supplements-lab-interference.md](file:///home/amira/Desktop/DEV/theinfitech/ai-healthcare/docs/research/pillar-5-supplements-lab-interference.md) (22 papers — Supplements × Lab Assay Interferences, BIA, & Toxicity)

**Target System:** Personal, non-clinical daily health & readiness dashboard (`HCGateway` → Rust Axum + SQLite → local web UI at `http://localhost:8080`) ingesting Xiaomi wrist wearable telemetry, InBody 570 scans, resistance training logs, supplement logs, and periodic clinical blood panels.

---

## 1. Executive Audit Scorecard

| Audit Dimension | Result |
|---|---|
| **Total Papers Synthesized** | 113 across 5 pillars (22 + 25 + 22 + 22 + 22) |
| **Independent Web Spot-Checks** | **16** high-impact citations & quantitative claims audited |
| **Spot-Check Verdict** | **12 VERIFIED** · **4 PARTIALLY VERIFIED (nuance/caveat)** · **0 FAILED** |
| **Bibliographic Errors Caught** | 1 first-author misattribution in Pillar 2 (PMID `41199218` is **Eskandari et al., 2025**, not "Kabiri Naeini et al., 2025") |
| **Final Rule Disposition** | **11 TIER 1 (Ship Deterministic)** · **5 TIER 2 (Soft Context Only)** · **7 TIER 3 (Reject / Do Not Ship)** |

---

## 2. Independent Web Verification Log (16 High-Impact Spot-Checks)

| # | Pillar | Citation / Claim Audited | Verdict | Verification Notes & Caveats |
|---|---|---|---|---|
| 1 | P1 | **Carobene et al. (2017)**, PMID `28428356` — EuBIVAS 91 healthy adults: ALT $CV_I$ 9.3% ($CV_G$ 28.2%), AST $CV_I$ 9.5% ($CV_G$ 20.3%), GGT $CV_I$ 8.9% ($CV_G$ 41.7%) | **VERIFIED** | Exact PMID, cohort ($n=91$), and all six $CV_I$/$CV_G$ figures confirmed via PubMed/EFLM records. |
| 2 | P1 | **Bottani et al. (2021)**, PMID `33561908` — EuBIVAS 91 healthy adults: TSH $CV_I$ = 17.7% | **VERIFIED** | Exact PMID, journal (*Clin Chem Lab Med* 2021), cohort ($n=91$, ages 21–69), and TSH $CV_I$ 17.7% confirmed. |
| 3 | P1, P2 | **Pettersson et al. (2008)**, PMID `17764474` — 15 healthy men, 1-hr weightlifting; AST/ALT/CK elevated $\ge 7$ d; GGT/ALP/bilirubin strictly normal | **VERIFIED** | Exact PMID, journal (*Br J Clin Pharmacol* 2008), sample ($n=15$), kinetics ($\ge 7$ d), and normal GGT/ALP/bilirubin confirmed. *Caveat:* Subjects were moderately active, not accustomed to heavy weightlifting (habituated lifters may show attenuated spikes, though spikes still occur after novel/high-volume sessions). |
| 4 | P2 | **Lim (2025)**, PMID `41095972` — *J Clin Med* 2025; AST $\ge 110$ U/L predicts severe muscle injury (CK $\ge 5,000$ U/L) | **VERIFIED** | Exact PMID (`41095972`, DOI `10.3390/jcm14196892`, Andy K. H. Lim). Confirmed AST 110 U/L has 97% sensitivity / 86% specificity for CK $\ge 5,000$ U/L (citing Chandel et al.). |
| 5 | P2 | **MASLD Resistance Training Meta-Analysis (2026)**, PMID `41705123` — *Front Physiol* 2026; 11 RCTs, $n=395$, ALT MD $-4.44$ U/L ($P=0.05$), AST MD $-0.18$ U/L | **VERIFIED** | Exact PMID, 11 RCTs, $n=395$, ALT MD $-4.44$ U/L (95% CI $-8.84$ to $-0.03$, $P=0.05$), and null AST MD $-0.18$ U/L confirmed. |
| 6 | P2 | **Creatine × Renal Meta-Analyses (2025/2026)**, PMIDs `41199218` & `42035842` — benign serum creatinine rise without true GFR impairment | **PARTIALLY VERIFIED (nuance/caveat)** | Both PMIDs (`41199218` *BMC Nephrol* 2025; `42035842` *J Ren Nutr* 2026) and quantitative conclusions (~0.13 mg/dL creatinine uptick without renal injury) are **verified**. **Error caught:** Pillar 2 attributed `41199218` to "Kabiri Naeini et al. (2025)"; PubMed indexes it as **Eskandari et al. (2025)**. |
| 7 | P3 | **Metwally et al. / WEAR-ME (2026)**, PMID `41840032` / DOI `10.1038/s41586-026-10179-2` — *Nature* 2026; HOMA-IR AUROC 0.80 → 0.88 with WFM + fasting glucose & lipids | **VERIFIED** | Exact DOI, *Nature* 2026, authors (Metwally, Heydari, McDuff et al.), and AUROC 0.80 (primary multimodal, HOMA-IR cutoff 2.9) → 0.88 (validation cohort with WFM + glucose + lipids vs. 0.76 without wearables) confirmed. *Caveat:* Requires blood labs + foundation model; wearables alone cannot replace blood draws. |
| 8 | P3 | **WE SENSE Trial (2025)**, PMID `40610361` / DOI `10.1016/j.landig.2025.100886` — *Lancet Digit Health* 2025; Oura Ring AUROC 0.73 real-time, 0.89 (24h tolerance) | **VERIFIED** | Exact PMID, DOI, LAIV viral-challenge design, and Oura Ring AUROC 0.73 / 0.89 confirmed. *Hardware caveat:* Evaluated Oura Ring + smart shirt (nocturnal HRV + skin temp), **not** budget Xiaomi wrist PPG bands. |
| 9 | P3 | **Concheiro-Moscoso et al. (2023)**, PMID `37204853` — *JMIR* 2023; Xiaomi Mi Band 5 vs. PSG: 78% acc, 89% sens, 35% spec, $\kappa = 0.22$ | **VERIFIED** | Exact PMID, authors, *JMIR* 2023, and all four PSG validation metrics (78% accuracy, 89% sensitivity, 35% specificity, $\kappa = 0.22$) confirmed. |
| 10 | P3 | **Boudreaux et al. (2018)**, PMID `29189666` — *MSSE* 2018; resistance exercise Polar H7 MAPE 6.31%; zero devices valid for energy expenditure | **VERIFIED** | Exact PMID, Polar H7 MAPE 6.31% ($R=0.83$), and conclusion that zero tested wearables were valid for energy expenditure during cycling or resistance exercise confirmed. |
| 11 | P3 | **Dunn et al. (2021)**, PMID `34035515` — *Nat Med* 2021; wearables predict clinical labs ($R^2 = 0.06\text{–}0.21$) | **PARTIALLY VERIFIED (nuance/caveat)** | Exact PMID, authors (Dunn, Kidzinski, Snyder et al.), *Nature Medicine* 2021, and directional conclusion confirmed. Exact $R^2 = 0.06\text{–}0.21$ bounds were not verbatim-returned in search snippets; treat as directional ceiling only. |
| 12 | P4 | **Mayo Clinic / *JPEN* (2020/2021)**, PMID `32794583` — InBody 770 vs. DXA ($n=176$); FFM LoA $-3.5$ to $+5.2$ kg, PBF LoA $-6.0\%$ to $+4.2\%$ | **PARTIALLY VERIFIED (nuance/caveat)** | InBody 770 vs. DXA Bland-Altman LoA literature is well-established, but exact PMID-to-numeric-LoA mapping was not verbatim-confirmed in web snippets. Treat individual LoA width ($\approx \pm 3\text{–}5$ kg FFM / $\pm 4\text{–}6\%$ BF%) as approximate class-level error bounds. |
| 13 | P4 | **Nickerson et al. (2023)**, PMID `37414360` — InBody 570 vs. DXA & 4C in Hispanic adults; LoA $\pm 3.0\text{–}4.2$ kg, $\pm 4.9\text{–}5.2\%$ BF% | **PARTIALLY VERIFIED (nuance/caveat)** | Exact PMID (`37414360`), author (Brett S. Nickerson, 2023), Hispanic adult cohort, and InBody 570 vs. 4C/DXA design confirmed; exact numeric LoA bounds were not verbatim-confirmed in search snippets. |
| 14 | P5 | **Burt et al. (2019)**, PMID `31454046` — *JAMA* 2019; $n=311$, 400 vs. 4,000 vs. 10,000 IU/d Vitamin D3 × 3 yr; radial vBMD $-1.2\%$, $-2.4\%$, $-3.5\%$ | **VERIFIED** | Exact PMID, *JAMA* 2019, $n=311$ (287 completers), all three dose arms, and exact radial vBMD losses ($-1.2\%$, $-2.4\%$, $-3.5\%$) confirmed. |
| 15 | P5 | **Gencer et al. (2021)**, PMID `34612056` — *Circulation* 2021; $n=81,210$; Omega-3 incident AFib HR 1.25 overall, 1.49 ($>1$ g/d), 1.12 ($\le 1$ g/d) | **VERIFIED** | Exact PMID, *Circulation* 2021 (144:1981–1990), $n=81,210$, and dose-dependent AFib HRs (1.25, 1.49, 1.12) confirmed. *Population caveat:* Pooled CV-risk RCTs (older/higher baseline CV risk than young healthy lifters). |
| 16 | P5 | **Gordji-Nejad et al. (2026)**, PMID `42075005` — *Nutrients* 2026; $n=29$, single 0.20 g/kg creatine dose during 21h sleep deprivation mitigated cognitive decline by up to 12% | **VERIFIED** | Exact PMID, authors, *Nutrients* 2026, $n=29$, 0.20 g/kg dose, 21h sleep deprivation, and up to 12% attenuation confirmed. *Scope caveat:* Acute sleep-deprivation cognitive rescue only—does not generalize to chronic well-rested cognition. |

---

## 3. Cross-Pillar Contradiction & Bias Audit

A ruthless synthesis must surface where pillars conflict, where clinical cohorts fail to generalize to healthy strength-trained users, and where observational hype collapses under RCT scrutiny.

### Contradiction 1: Observational Correlations vs. Null RCTs (Vitamin D, Magnesium, Iron)
- **Vitamin D (Pillar 2 vs. Pillar 5):** Observational studies correlate higher 25(OH)D with strength, yet 54-RCT meta-analyses (PMID `34405916`), athlete meta-analyses (PMID `37841405`), and a 2024 RT RCT (PMID `39408324`) show **null effects** on 1RM strength and hypertrophy in replete/mildly insufficient adults. Worse, **Burt et al. (2019, *JAMA*)** proved that chronic 4,000–10,000 IU/d in sufficient adults **accelerates radial volumetric BMD loss** ($-2.4\%$ to $-3.5\%$).
- **Magnesium (Pillar 5):** Observational cohorts ($n=7,582$, Arab et al. 2023) link Mg intake to better sleep, but RCT meta-analysis (Mah & Pitre 2021, 3 small RCTs, $n=151$ older adults) found **non-significant total sleep time (+16 min)** and low/very-low certainty for sleep onset latency. No RCT evidence supports Mg for sleep architecture in healthy replete adults.
- **Iron / Ferritin (Pillar 2 vs. Pillar 5):** In genuinely depleted athletes (ferritin $< 20\text{–}40\ \mu\text{g/L}$), iron improves aerobic endurance (Pengelly 2025; Šmid 2024). However, in non-anemic/replete athletes, **6/12 trials in Rubeor (2018)** and the **Burden (2015) double-blind RCT** were **null** for performance. Unmonitored iron supplementation risks overload and GI toxicity.

### Contradiction 2: Clinical Disease Cohorts vs. Healthy Strength-Trained Lifters (ECW/TBW & eGFR Discordance)
- **ECW/TBW Edema Ratio (Pillar 4):** In ESRD/hemodialysis (PMIDs `31866127`, `28665828`) and heart failure (`28195941`), ECW/TBW $> 0.39\text{–}0.40$ predicts mortality (though it lost multivariate independence in HF outpatients). Extrapolating this to a healthy lifter on an InBody 570 is **scientifically invalid**: posture shifts ($>30$ min equilibrium, Gibson 2015), acute sweat/exercise (Melin 2000), sodium/osmolality (Schutz 2000), and menstrual phase (Cumberledge 2018) easily shift ECW/TBW without pathology.
- **Creatinine vs. Cystatin C Discordance (Pillar 1, Pillar 2, Pillar 5):** In aging/cancer cohorts (UK Biobank `40464748`, Health ABC `35386603`, CT sarcopenia `38646842`), **low muscle mass** causes $\text{eGFR}_{\text{cr}}$ to *overestimate* true GFR. In strength-trained lifters and creatine users (Baxmann 2008; Eskandari 2025; Tsiaras 2026), **high muscle mass / creatine turnover** causes $\text{eGFR}_{\text{cr}}$ to *underestimate* true GFR. Both directions converge on one invariant: **Cystatin C ($\text{eGFR}_{\text{cys}}$, $CV_I \approx 3.2\%$) is the required confounder-free tie-breaker**, and acute creatinine rises $\ge 0.3$ mg/dL above personal baseline must never be dismissed as benign.

### Contradiction 3: Research-Grade Wearables (Oura / WFM / ECG) vs. Xiaomi Mi Band Optical PPG
- **Inflammation & Metabolic Prediction (Pillar 3):** WE SENSE (2025, AUROC 0.89) used an **Oura Ring** (continuous nocturnal HRV + skin temperature) in a controlled viral-challenge trial; WEAR-ME (2026, AUROC 0.88) fused a **Wearable Foundation Model with fasting glucose and lipid panels**.
- **Xiaomi Reality (Pillar 3):** The Xiaomi Mi Band 5 achieves **35% wake specificity ($\kappa = 0.22$)** against PSG (Concheiro-Moscoso 2023), degrades substantially during resistance training (+30% activity HR error, Bent 2020; zero valid EE devices, Boudreaux 2018), and typically lacks raw RR-interval RMSSD export. **Therefore, transferring WE SENSE or WEAR-ME performance claims to Xiaomi wrist telemetry is an invalid hardware extrapolation.**

### Contradiction 4: Acute Exercise Transaminitis vs. Chronic MASLD Benefit vs. HDS-DILI Trap
- **Acute vs. Chronic (Pillar 1 & Pillar 2):** Heavy lifting acutely spikes AST/ALT/CK for $\ge 7$ days (Pettersson 2008), whereas chronic resistance training *lowers* ALT in MASLD by $-4.44$ U/L (PMID `41705123`).
- **False-Reassurance Danger:** Auto-dismissing elevated AST/ALT as "just lifting" risks missing **HDS-DILI** (pre-workouts, green tea extract, fat burners; De Assis 2022) or **AAS hepatotoxicity** (Robles-Diaz 2015). Any elevation in **GGT, ALP, or total bilirubin**, or **ALT > AST**, or **AST/ALT > 3× ULN**, or **AST $\ge 110$ U/L / CK $\ge 1,000$ U/L**, or persistence after 7–10 days of rest must **hard-override** benign exercise context.

### Contradiction 5: 10-Week EuBIVAS Stationarity vs. Multi-Quarter Drift
- **Pillar 1:** EuBIVAS $CV_I$ values are derived from 10-week weekly sampling in screened, exercise-free healthy adults. Over 6–12 months, **25(OH)D** exhibits seasonal sinusoids and **lipids/HbA1c** drift with body composition. RCV deadbands prevent overreacting to noise, but **analyte-specific freshness decay** (Pivovarov 2014; Hripcsak 2015; Che 2018) is mandatory so stale labs are never treated as current.

---

## 4. Final GRADE Decision Matrix (Dashboard Rules)

Every candidate rule across Pillars 1–5 is graded using **GRADE** (`High`, `Moderate`, `Low`, `Very Low`) and assigned to one of three strict implementation tiers:
- **TIER 1 — Ship as Deterministic Rule:** `High` or `Moderate` GRADE, independently verified, with explicit safety ceilings.
- **TIER 2 — Soft Contextual Note Only:** `Low` GRADE, hardware-limited, or population-caveated (informational tooltip/annotation; never drives hard alerts or readiness penalties).
- **TIER 3 — Reject / Do Not Ship:** `Very Low` GRADE, contradicted by RCTs, invalid hardware/population extrapolation, or unsafe false-reassurance risk.

### TIER 1 — Ship as Deterministic Rule (11 Rules)

| Rule ID | Domain | Rule Summary & Safety Ceiling | GRADE | Primary Verified Evidence |
|---|---|---|---|---|
| **T1-01** | P1: RCV Deadbands | Apply **linear RCV** ($\pm 2.77\sqrt{CV_I^2+CV_A^2}$) when $CV_I \le 12\%$ (HbA1c, glucose, LDL-C, HDL-C, ALT, AST, GGT, Cr, CysC, Hgb) and **log-normal asymmetrical RCV** when $CV_I > 12\%$ (TG, TSH, Ferritin, hs-CRP). Suppress "significant change" badges inside the deadband. | **High** | Carobene 2017 (`28428356`), Bottani 2021 (`33561908`), Fraser 2012 (`21958344`), Fokkema 2006 (`16873298`), Røraas 2016 (`27001492`) |
| **T1-02** | P1: Lab Freshness & MRI | Attach analyte-specific **Fresh / Aging / Stale** badges (e.g., hs-CRP stale $>45$d; glucose stale $>90$d; HbA1c/lipids/TSH stale $>180$d; CysC stale $>365$d) and Minimum Retest Interval hints (HbA1c $\ge 90$d, TSH $\ge 42\text{–}56$d, Ferritin $\ge 90$d). | **Moderate** | Lang & Croal RCPath G147, Pivovarov 2014 (`24727481`), Hripcsak 2015 (`25725004`), Che 2018 (`29666385`) |
| **T1-03** | P2: Exercise Transaminitis Guardrail | If AST/ALT elevated within 7 days of heavy RT **AND** GGT, ALP, and total bilirubin are strictly normal **AND** AST > ALT **AND** $\le 3\times$ ULN: display *"Possible exercise-induced muscle leakage; confirm with CK & retest after 7–10d rest."* **Hard Safety Ceiling:** Any elevated GGT/ALP/bilirubin, ALT > AST, $>3\times$ ULN, new HDS/pre-workout use, or persistence $>10$d rest → suppress benign note and advise clinician evaluation. | **High** | Pettersson 2008 (`17764474`), MASLD Meta 2026 (`41705123`), De Assis 2022 (`36516335`), Robles-Diaz 2015 (`25394890`) |
| **T1-04** | P2: Rhabdomyolysis Safety Ceiling | **Hard Escalation Ceiling:** Flag **CK $\ge 1,000$ U/L** (operational rhabdo) or **CK $\ge 5,000$ U/L** / **AST $\ge 110$ U/L** (or dark urine/oliguria) with urgent medical evaluation / KDIGO AKI screening prompt. | **High** | Lim 2025 (`41095972`), Kowalski 2020 (`31532694`), Sabouri 2024 (`39136944`) |
| **T1-05** | P2 & P5: Creatinine × Muscle/Creatine Guardrail | When serum creatinine is mildly elevated (or $\text{eGFR}_{\text{cr}} < 90$) alongside high InBody SMM or active creatine (2–5 g/d): annotate *"Possible non-renal muscle/creatine artifact; verify with **Cystatin C ($\text{eGFR}_{\text{cys}}$)**."* **Hard Safety Ceiling:** Never dismiss $\text{eGFR}_{\text{cys}} < 60$, acute Cr rise $\ge 0.3$ mg/dL above personal baseline, or proteinuria/hematuria. | **High** | Baxmann 2008 (`18235143`), Eskandari 2025 (`41199218`), Tsiaras 2026 (`42035842`), Gualano 2008 (`18188581`) |
| **T1-06** | P5: Biotin Pre-Lab Washout & Interference Badge | Pre-lab checklist: hold **Biotin** **48–72 h** for 5–10 mg/d OTC doses (**$\ge 7$ d** for 100–300 mg/d). If biotin was logged within 72 h of a thyroid/troponin/PTH/25(OH)D draw, attach `LAB_INTERFERENCE_WARNING`. | **High** | Li et al. 2017 *JAMA* (`28973622`), AACC 2020 (`32445355`), FDA Safety Comm (2019) |
| **T1-07** | P5: Vitamin C Assay Interference Flag | Pre-lab checklist: hold high-dose **Vitamin C ($\ge 500$ mg/d)** for **24–48 h** before urinalysis or chemistry panel. Flag negative urine dipsticks (glucose/blood/leukocytes) or low urate/bilirubin if Vitamin C logged within 24 h. | **Moderate** | Ko 2016 (`27775178`), Unic 2018 (`29479748`), Martinello 2006 (`16403487`), Tang 2000 (`10631860`) |
| **T1-08** | P5: Supplement Upper-Limit (UL) Toxicity Ceilings | Trigger `UPPER_LIMIT_CAUTION` banner if logged daily totals exceed: **Vitamin D $> 4,000$ IU/d** (radial BMD loss & hypercalciuria), **Zinc $> 40$ mg/d** (copper-deficiency anemia/neuropathy), or **Omega-3 $> 1$ g/d** (note dose-dependent AFib HR 1.49 in CV RCTs). | **High** | Burt 2019 *JAMA* (`31454046`), Endocrine Society 2024 (`38828931`), Hoffman 1988 (`3335323`), Gencer 2021 *Circulation* (`34612056`) |
| **T1-09** | P3: Xiaomi RHR & Sleep Duration Rolling Baselines | Use **7-day / 28-day rolling Resting Heart Rate (RHR)** drift (+3–5 bpm sustained) and **rolling sleep duration / schedule regularity** as primary Xiaomi readiness signals. | **Moderate** | Kim 2022 (`10.5535/arm.22050`), Concheiro-Moscoso 2023 (`37204853`), Whelton 2014 (`24393259`) |
| **T1-10** | P4: InBody 570 Longitudinal Deltas & LoA Bands | Track InBody 570 **multi-week deltas ($\Delta$)** under standardized morning fasted/post-void conditions; display explicit **uncertainty bands** ($\approx \pm 4\text{–}5\%$ BF%, $\pm 3\text{–}4$ kg FFM vs. DXA). | **Moderate** | Antonio 2019 (`33467338`), Nickerson 2023 (`37414360`), Mayo Clinic (`32794583`), McLester (`30472111`) |
| **T1-11** | P2 & P5: Iron / Ferritin Guardrail | Only prompt clinician iron-depletion discussion when **ferritin $< 30\ \mu\text{g/L}$** (and hs-CRP $< 3$ mg/L). **Hard Safety Ceiling:** Flag **ferritin $> 200\text{–}300\ \mu\text{g/L}$** or TSAT $> 45\%$ against iron supplementation. | **High** | Pengelly 2025 (`39536912`), Šmid 2024 (`38407421`), Rubeor 2018 (`29792778`), Stoffel 2017 (`29033192`) |

### TIER 2 — Soft Contextual Note Only (5 Rules)

| Rule ID | Domain | Contextual Note & Caveat | GRADE | Rationale |
|---|---|---|---|---|
| **T2-01** | P5: Creatine Initiation × InBody ICW/SMM | Suppress "rapid muscle gain" celebratory alerts during the first 2–4 weeks of creatine initiation; note osmotic ICW expansion (Ribeiro 2020, `32916658`). | **Moderate** | Valid physiology, but informational UX nuance rather than clinical safety rule. |
| **T2-02** | P5: High-Protein Intake × BUN/Urea | Contextualize upper-normal/mildly elevated BUN alongside high protein intake ($\ge 1.5$ g/kg/d) and hydration (Devries 2018, `30383278`). | **Moderate** | Benign nitrogen load in healthy kidneys; must not suppress dehydration/AKI checks. |
| **T2-03** | P4: VFA & SMM/VFA (SVR) × Blood Lipids/Glycemia | Display InBody VFA and SMM/VFA trends as *contextual companions* next to HbA1c, TG/HDL, TyG, and ApoB (`36675549`, `36426681`). | **Low** | Cross-sectional correlations only; BIA VFA has wide individual variance vs. CT ($R \approx 0.76$). |
| **T2-04** | P4: ECW/TBW Protocol-Check Prompt | If InBody ECW/TBW ticks up (e.g., 0.380 → 0.392) in a healthy user, show a **protocol-check tooltip** (*recent workout? high-sodium meal? posture/time change?*)—never an inflammation/edema alert. | **Low** | Driven by acute confounders (Gibson 2015, Schutz 2000, Melin 2000), not clinical edema. |
| **T2-05** | P2 & P5: Post-Exercise Hepcidin / Alternate-Day Iron Timing | If user logs prescribed iron supplementation, show a soft tip favoring morning/rest-day or alternate-day dosing (Goto 2020 `32106271`; Barney 2022 `35661896`; Stoffel 2017 `29033192`). | **Moderate** | Applies only to users already supplementing iron under medical guidance. |

### TIER 3 — Reject / Do Not Ship (7 Rules)

| Rule ID | Domain | Rejected Claim / Rule | GRADE | Reason for Rejection |
|---|---|---|---|---|
| **T3-01** | P3: Xiaomi Sleep Staging Alerts | Weighting Xiaomi **Deep %, REM %, or WASO** in readiness scores or clinical sleep alerts. | **Very Low** | **35% wake specificity ($\kappa = 0.22$)** on Mi Band 5 vs. PSG (Concheiro-Moscoso 2023 `37204853`). |
| **T3-02** | P3: Xiaomi Lifting HR & Calories | Using Xiaomi **intra-workout lifting HR or active calories** for training load or caloric balance. | **Very Low** | +30% activity PPG error (Bent 2020 `32047855`); **zero devices valid** for resistance-training EE (Boudreaux 2018 `29189666`). |
| **T3-03** | P3: Single-Night $\text{SpO}_2$ Hypoxia Alerts | Triggering hypoxia alerts from isolated single-night Xiaomi wrist $\text{SpO}_2$ dips. | **Very Low** | High false-positive rate from wrist reflectance decoupling (Pipek 2021 `34556765`; Spaccarotella 2022 `35329793`). |
| **T3-04** | P3: Wearable-Predicted Blood Biomarkers | Estimating numerical **hs-CRP, Ferritin, TSH, HbA1c, or HOMA-IR** from Xiaomi telemetry alone. | **Very Low** | Zero direct biochemical sensing; Dunn 2021 $R^2 \le 0.21$; WEAR-ME 2026 required blood labs for AUROC 0.88; WE SENSE used Oura Ring, not Xiaomi. |
| **T3-05** | P4: ECW/TBW as Inflammation / Mortality Flag | Flagging InBody ECW/TBW $> 0.39$ as systemic inflammation, edema, or mortality risk in healthy lifters. | **Very Low** | Invalid extrapolation from ESRD/HF cohorts (`31866127`, `28195941`) to healthy adults. |
| **T3-06** | P2 & P5: Vitamin D / Iron / Magnesium Ergogenic or Sleep Prompts | Recommending **Vitamin D** for 1RM/hypertrophy in replete lifters, **Iron** in non-deficient lifters, or **Magnesium** for sleep architecture in replete adults. | **Very Low** | Contradicted by null RCTs (`34405916`, `37841405`, `39408324`, `25361786`, `33865376`) and high-dose Vitamin D bone-loss harm (`31454046`). |
| **T3-07** | P2: Blanket "Exercise Transaminitis" Reassurance | Auto-dismissing elevated AST/ALT as benign lifting without checking GGT/ALP/bilirubin, AST:ALT ratio, CK, or supplement logs. | **Very Low** | **Unsafe false-reassurance risk** for HDS-DILI (`36516335`), AAS cholestatic DILI (`25394890`), and rhabdomyolysis (`41095972`). |

---

## 5. Implementation Quick-Reference (Verified Tier 1 Parameters)

### A. RCV Deadbands & Freshness Windows
| Biomarker | EFLM $CV_I$ | RCV Model & Deadband | MRI | Fresh / Aging / Stale |
|---|---|---|---|---|
| **HbA1c** | ~1.2% | Linear: **±4.5–5.0%** (or ±0.3% abs) | 90 d | ≤90d · 91–180d · >180d |
| **Fasting Glucose** | ~4.6–4.7% | Linear: **±14–15%** | 30–90 d | ≤30d · 31–90d · >90d |
| **LDL-C / HDL-C** | ~7.5% / ~5.7% | Linear: **±22–24%** / **±17–18%** | 60–90 d | ≤90d · 91–180d · >180d |
| **Triglycerides** | ~15–25% | Log-normal: **+65% / −40%** | 60–90 d | ≤60d · 61–120d · >120d |
| **ALT / AST / GGT** | 9.3% / 9.5% / 8.9% | Linear: **±28–30%** / **±26–28%** | 30–90 d | ≤60d · 61–120d · >120d (GGT ≤90/180d) |
| **Creatinine / Cystatin C** | ~4.4% / ~3.2% | Linear: **±13–15%** / **±10–12%** | 30–90 d / 90–180 d | ≤90/180d · CysC ≤180/365d |
| **Ferritin / hs-CRP** | ~12.9% / ~23–35% | Log-normal: **+45%/−31%** · **+115%/−54%** | 90 d / 14–30 d | Ferritin ≤90/180d · hs-CRP ≤14/45d |
| **TSH / 25(OH)D** | 17.7% / ~6.8% | Log-normal **+64%/−39%** · Linear **±22–25%** | 42–56 d / 90–180 d | ≤90d · 91–180d · >180d |

### B. Pre-Lab Washout & Safety Ceilings
- **Biotin:** Hold **48–72 h** (5–10 mg/d) or **≥7 d** (100–300 mg/d).
- **Vitamin C (≥500 mg/d):** Hold **24–48 h** before urinalysis or chemistry panel.
- **Heavy Resistance Training:** Prefer **72–168 h** rest before liver panel; if drawn sooner, require normal GGT/ALP/bilirubin and AST > ALT.
- **Hard Clinical Escalation Ceilings:** CK $\ge 1,000$ U/L (or $\ge 5,000$ U/L / AST $\ge 110$ U/L); AST/ALT $> 3\times$ ULN or any GGT/ALP/bilirubin elevation; $\text{eGFR}_{\text{cys}} < 60$ or acute Cr rise $\ge 0.3$ mg/dL; Ferritin $> 200\text{–}300\ \mu\text{g/L}$; Vitamin D $> 4,000$ IU/d; Zinc $> 40$ mg/d; Omega-3 $> 1$ g/d (AFib caution).
