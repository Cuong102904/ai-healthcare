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

## 5. Transparent Sleep Score ($0\text{–}100$) & Sleep Regularity

For a main sleep session with total duration $D \ge 180\text{ min}$ (3h), awakening count $c_a$, awake minutes $D_a$, and rolling 13-night prior bedtime baseline $\bar{b}_{13}$ (using continuous minutes-from-noon in UTC+7 to handle midnight wrap-around):

$$\Delta b = b_{\text{today}} - \bar{b}_{13}, \qquad S_{\text{sleep}} = P_{\text{dur}} + P_{\text{cons}} + P_{\text{cont}}$$

| Component | Weight | Rule |
| :--- | :---: | :--- |
| Duration ($P_{\text{dur}}$) | 50 | $50$ for $D \in [420, 540]\text{m}$ (7–9h); linear ramp $0 \to 50$ on $[180, 420]\text{m}$; $-5\text{ pts/h}$ above 9h (floor $35$). |
| Bedtime Consistency ($P_{\text{cons}}$) | 30 | $30$ if $|\Delta b| \le 15\text{m}$; linear decay $30 \to 0$ on $(15, 120]\text{m}$; neutral $24$ when no prior baseline exists. |
| Continuity ($P_{\text{cont}}$) | 20 | $\text{clamp}(20 - 4 \cdot \max(0, c_a - 1) - 0.25 \cdot \max(0, D_a - 15), 0, 20)$. |

### Regularity Spread (Sample SD)
Over up to 14 nights (prior 13 + today, requiring $N \ge 3$), bedtime and wake-up sample standard deviations are computed as:

$$\text{SD} = \sqrt{\frac{1}{N-1}\sum_{i=1}^{N}(X_i - \bar{X})^2}$$

with $\text{SD} \le 30\text{m}$ classified as very regular, $30\text{–}60\text{m}$ moderate, and $>60\text{m}$ irregular.

### Proofs
1. **Closed-interval bound:** $P_{\text{dur}} \in [0, 50]$, $P_{\text{cons}} \in [0, 30]$, $P_{\text{cont}} \in [0, 20] \implies S_{\text{sleep}} \in [0, 100]$.
2. **Midnight wrap-around continuity:** Mapping local minutes $m < 720 \mapsto m + 1440$ maps `23:30` to $1410$ and `00:15` to $1455$, yielding $\Delta b = +45\text{m}$ rather than $-1395\text{m}$.
