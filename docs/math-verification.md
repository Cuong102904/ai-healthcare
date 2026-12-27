# Mathematical Verification & Invariants

This document provides the formal derivations, boundary proofs, monotonicity properties, and worked numerical checks for the rule-based biometric engine in `src/engine/mod.rs` and the sleep scoring model in `static/index.html`.

---

## 1. Age-Adjusted Maximum Heart Rate (Tanaka)

Formula (Tanaka et al., 2001):

$$HR_{\max}(\text{age}) = 208 - 0.7 \times \text{age}$$

- **Domain:** $\text{age} \in [10, 100] \implies HR_{\max} \in [138.0,\; 201.0]\text{ bpm}$.
- **Monotonicity:** $\frac{d}{d\,\text{age}} HR_{\max} = -0.7 < 0$ (strictly decreasing with age).
- **Worked check ($\text{age} = 23$):** $208 - 0.7(23) = 191.9\text{ bpm}$ (avoids the $+5.1\text{ bpm}$ overestimation of the legacy $220 - \text{age}$ heuristic).

---

## 2. Left-Point Time-Weighted Mean Heart Rate

Raw unweighted averaging $\frac{1}{n}\sum HR_i$ is biased whenever sampling frequency varies (e.g., 1 Hz during workouts vs. 10-minute intervals at rest). We approximate the continuous time average $\frac{1}{T}\int_0^T HR(t)\,dt$ via a capped left-point Riemann sum over deduplicated, chronologically sorted samples $\{(t_i, HR_i)\}_{i=1}^{n}$:

$$\Delta t_i = \begin{cases} \min\big(\max(t_{i+1} - t_i,\; 1\text{s}),\; 600\text{s}\big) & i < n \\ 1\text{s} & i = n \end{cases}$$

$$\overline{HR} = \frac{\sum_{i=1}^{n} HR_i \cdot \Delta t_i}{\sum_{i=1}^{n} \Delta t_i}$$

### Proofs
1. **Convex combination bound:** Since $\Delta t_i > 0$ for all $i$, weights $w_i = \frac{\Delta t_i}{\sum \Delta t_j}$ satisfy $w_i > 0$ and $\sum w_i = 1$. Therefore:
   $$\min_i HR_i \le \overline{HR} \le \max_i HR_i$$
2. **Gap-cap invariance ($\Delta t_i \le 600\text{s}$):** If the wearable is removed for $6\text{h}$ ($21{,}600\text{s}$), the final sample before removal receives at most $600\text{s}$ of weight instead of dominating the daily average.
3. **Frequency-bias counterexample:** $30\text{ min}$ workout at 1 Hz ($1{,}800$ samples @ $150\text{ bpm}$) + $10\text{ h}$ rest at 10-min intervals ($60$ samples @ $65\text{ bpm}$):
   - Unweighted mean: $\frac{1800(150) + 60(65)}{1860} = 147.3\text{ bpm}$ (invalid).
   - Time-weighted mean: $\frac{1800(150) + 36000(65)}{37800} = 69.0\text{ bpm}$ (exact integral average).

---

## 3. Daily Cardiovascular Strain ($0\text{–}100$)

### 3.1 Karvonen Heart Rate Reserve ($\%HRR$)
Given $HR_{\text{rest}}$ (resolved via provenance hierarchy: `HealthConnectRhr` $\to$ `NocturnalProxy` $\to$ `QuiescentDaytimeProxy` $\to$ `ProfileBaseline`) and guard condition $HR_{\max} > HR_{\text{rest}} + 20$:

$$x_i = \text{clamp}\!\left(\frac{HR_i - HR_{\text{rest}}}{HR_{\max} - HR_{\text{rest}}},\; 0,\; 1.2\right)$$

- **Division safety:** The guard $HR_{\max} - HR_{\text{rest}} > 20$ guarantees a strictly positive, well-conditioned denominator.

### 3.2 Gated Banister (1991) TRIMP
Only active intervals ($x_i \ge 0.30$ or $t_i \in \text{Exercise}$) accumulate cardiovascular load:

$$\text{TRIMP} = \sum_{i \in \text{active}} \frac{\Delta t_i}{60} \cdot x_i \cdot k_1 e^{k_2 x_i}, \qquad (k_1, k_2) = \begin{cases}(0.64,\, 1.92) & \text{Male} \\ (0.86,\, 1.67) & \text{Female}\end{cases}$$

- **Strict convexity proof:** Let $f(x) = x e^{k_2 x}$ for $x \ge 0, k_2 > 0$.
  $$f'(x) = (1 + k_2 x)e^{k_2 x} > 0, \qquad f''(x) = k_2(2 + k_2 x)e^{k_2 x} > 0$$
  High-intensity minutes ($x = 0.85$) contribute exponentially more load than moderate minutes ($x = 0.40$).
- **Sedentary noise rejection:** The $x_i \ge 0.30$ gate prevents $16\text{ h}$ of desk work ($x_i \approx 0.15$) from inflating daily strain.

### 3.3 Logarithmic Strain Compression (Stevens / Borg Scaling)
$$S(T) = \text{clamp}\!\left(100 \cdot \frac{\ln(1 + T/35)}{\ln(1 + 300/35)},\; 0,\; 100\right)$$

- **Boundary identities:**
  - $S(0) = 100 \cdot \frac{\ln 1}{\ln(9.571)} = 0$
  - $S(300) = 100 \cdot \frac{\ln(1 + 300/35)}{\ln(1 + 300/35)} = 100$
- **Monotonicity & diminishing marginal gain:** For $T \in [0, 300]$:
  $$S'(T) = \frac{100}{\ln(9.571)\cdot (35 + T)} > 0, \qquad S''(T) = \frac{-100}{\ln(9.571)\cdot (35 + T)^2} < 0$$
  Increasing Strain from $80 \to 90$ requires substantially more TRIMP than $20 \to 30$, matching logarithmic physiological exertion scales.

---

## 4. Multi-Device Step & Calorie Deduplication

Xiaomi Cloud may record simultaneous minute-level buckets from both a wearable (`huami.*`) and a phone (`hlth.gen_*`). For each minute key $m = \lfloor t / 60 \rfloor$:

$$v(m) = \begin{cases} \max\{v_k : k \in \text{Wearable}(m)\} & \text{if } \text{Wearable}(m) \neq \emptyset \\ \max\{v_k : k \in \text{Phone}(m)\} & \text{otherwise} \end{cases}$$

- **Idempotence & upper bound:** Re-syncing identical records or overlapping phone/band streams never double-counts steps or active kilocalories.

---

## 5. Rule-Based Sleep Score ($0\text{–}100$) & Stage Conservation

For a night with total sleep duration $D > 0$ (minutes), Deep $D_d$, Light $D_l$, REM $D_r$, Awake $D_a$, awakening count $c_a$, and bedtime relative to 18:00 local time $h_{\text{bed}}$:

$$S_{\text{sleep}} = P_{\text{dur}} + P_{\text{deep}} + P_{\text{rem}} + P_{\text{bed}} + P_{\text{cont}}$$

| Component | Weight | Optimal Window (Normal) | Status Mapping |
| :--- | :---: | :---: | :--- |
| Duration ($P_{\text{dur}}$) | 35 | $7\text{h}\text{–}9\text{h}$ ($420\text{–}540\text{m}$) | $<7\text{h}$ Low, $>9.5\text{h}$ High |
| Deep % ($P_{\text{deep}}$) | 20 | $15\%\text{–}25\%$ | $<15\%$ Low, $>25\%$ High |
| REM % ($P_{\text{rem}}$) | 20 | $20\%\text{–}25\%$ | $<20\%$ Low, $>25\%$ High |
| Bedtime ($P_{\text{bed}}$) | 15 | $22{:}00\text{–}23{:}30$ ($h_{\text{bed}} \in [4.0, 5.5]$) | $<22{:}00$ Early, $>23{:}30$ Late |
| Continuity ($P_{\text{cont}}$) | 10 | $c_a \le 1 \land D_a \le 15\text{m}$ | $c_a \ge 2 \lor D_a > 15\text{m}$ High |

### Proofs
1. **Closed-interval bound:**
   - Upper bound: $35 + 20 + 20 + 15 + 10 = 100$.
   - Lower bound ($D > 0$): $8 + 6 + 6 + 4 + 3 = 27 \ge 0$.
   - Hence $S_{\text{sleep}} \in [0, 100]$ without overflow.
2. **Stage conservation identity (real night `2026-12-26`):**
   - $D_d = 83\text{m}$, $D_l = 224\text{m}$, $D_r = 94\text{m} \implies D_d + D_l + D_r = 401\text{m} \equiv D$.
   - $\frac{83}{401} + \frac{224}{401} + \frac{94}{401} = 20.70\% + 55.86\% + 23.44\% = 100.00\%$.
3. **Worked numerical check (`2026-12-26`, bedtime `00:56` VN, $c_a = 1$, $D_a = 8\text{m}$):**
   - $P_{\text{dur}} = \text{round}(35 \times 401 / 420) = 33$ (`Low`)
   - $P_{\text{deep}} = 20$ (`Normal`, $20.70\% \in [15\%, 25\%]$)
   - $P_{\text{rem}} = 20$ (`Normal`, $23.44\% \in [20\%, 25\%]$)
   - $P_{\text{bed}} = 4$ (`Late`, $00{:}56$ is past $00{:}30$)
   - $P_{\text{cont}} = 8$ (`Normal`, $1$ awakening)
   - $S_{\text{sleep}} = 33 + 20 + 20 + 4 + 8 = 85 / 100$.
