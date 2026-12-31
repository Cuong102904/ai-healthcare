# AI-Healthcare — Personal Biometric, Strength & Readiness Dashboard

A local-first, **Rust** (`axum`, `tokio`, `reqwest`, `sqlx` + **PostgreSQL 17**) personal health and athletic readiness platform. It syncs wearable telemetry directly from **Xiaomi Cloud (Mi Fitness)**, parses **InBody 570** result sheets via OpenCV Homography + OCR, tracks resistance training across **551 3D-illustrated exercises**, and evaluates daily readiness using a transparent, peer-reviewed, **rule-based physiological engine** (zero LLM hallucination).

![Overview Dashboard](docs/screenshots/dashboard-main.png)

---

## System Architecture

```mermaid
flowchart LR
    subgraph Sources["Data Sources"]
        XC["Xiaomi Cloud (Mi Fitness)<br/>HR, Sleep, Steps, SpO2, Stress, Workouts"]
        IB["InBody 570 Result Sheet<br/>Angled Photo / PDF Scan"]
        SL["Strength Logger & Check-ins<br/>Sets, Reps, Load, RIR, Hooper, Diet"]
        SO["Manual Sleep Override & Nap<br/>Bedtime, Wake-up, Daytime Nap"]
    end

    subgraph Backend["Rust Axum Server (127.0.0.1:8080)"]
        OCR["OpenCV 4+ RANSAC Homography<br/>+ Tesseract OCR (34/34 fields)"]
        ENG["Scientific Rule-Based Engine<br/>TRIMP · Multi-Flag Readiness ·<br/>50/30/20 Sleep · 3-Layer MEV/MAV/MRV"]
        API["REST API (/api/dashboard, /api/sync,<br/>/api/strength/*, /api/inbody/*, /api/sleep/*)"]
    end

    subgraph Storage["Persistence"]
        PG[("PostgreSQL 17<br/>Dockerized · 127.0.0.1:5439")]
    end

    subgraph UI["Zero-Bundler Modular Dark UI"]
        WEB["Overview · Sleep · Strength · InBody<br/>Interactive SVG Hypnogram & Muscle Map"]
    end

    XC -->|RC4 + Signed Nonce| API
    IB --> OCR --> API
    SL --> API
    SO --> API
    API <--> ENG
    API <--> PG
    API <--> WEB
```

---

## Core Modules & Scientific Engine

### 1. Overview & Multi-Flag Readiness Engine
- **Combined Daily Strain (`0–100`):** Merges cardiovascular load (gated Banister 1991 / Edwards 1993 TRIMP using Tanaka `HRmax = 208 - 0.7 × age` and `%HRR` Karvonen zones) with resistance training **Muscular Load** into a unified strain score.
- **Independent Multi-Flag Readiness:** Evaluates 7–14 day personal baselines (`[D-14, D-1]`) across independent physiological domains:
  - **Resting HR (`NocturnalProxy`)** vs. personal baseline (Plews et al. 2013; Buchheit 2014).
  - **Exponential-Decay Sleep Debt** ($\tau = 7\text{d}$, asymmetric recovery $\eta = 0.6$; Rajdev et al. 2013; McCauley et al. 2013/2021).
  - **Hooper Wellness & ACWR/EWMA** load-spike detection.
  - **Energy Availability (EA)** and **InBody ECW/TBW & SMM** deload guardrails.
- **Obsidian Calendar Popover:** Fast date navigation with Month/Year selectors and data-availability indicators.

### 2. Strength & Resistance Training + Personalized MEV/MAV/MRV
![Strength & Muscle Map](docs/screenshots/strength-training.png)
- **551 Built-In 3D Exercises:** Unified open-source catalog with static 3D `.webp` illustrations, movement patterns, `LoadBasis` (`Total`, `PerSide`, `PerHand`, `BodyweightPlusAdded`), and inline modal preview.
- **Interactive Anatomical SVG Muscle Map:** Front/Back anatomical heatmaps across **16 canonical muscle groups** with Primary (`1.0×`) and Secondary (`0.5×`) targeting and weekly volume coloring.
- **3-Layer Personalized MEV/MAV/MRV Engine:**
  - *Layer 1:* Fractional set credit (Pelland et al. 2025/2026) weighted by continuous RIR dose-response (Robinson et al. 2024).
  - *Layer 2:* Dynamic **Weekly Recovery Modifier** adjusting volume landmarks from 7-day Sleep Debt, RHR drift, Hooper wellness, caloric status, and InBody 570 guardrails.
  - *Layer 3:* Per-muscle weekly status (`Below MEV` / `Productive MAV` / `Near MRV` / `Exceeds MRV`) with standalone or Mi Fitness-linked workout sessions.

### 3. Sleep Analytics, Manual Override & Daytime Nap
![Sleep Analytics](docs/screenshots/sleep-analytics.png)
- **Transparent 50/30/20 Sleep Score (`0–100`):** Duration (`50 pts`), Bedtime Consistency vs. 14-night usual schedule (`30 pts`), and Continuity (`20 pts`), alongside NSF stage reference bars (Deep, REM, Light, Awakenings) and Bedtime/Wake-up SD regularity.
- **Durable Manual Sleep Override & `Manual / Unmeasured` Timeline:** Handles mid-night watch battery drain without losing recorded stages — renders a dashed/hatched `Manual / Unmeasured` segment on the SVG Hypnogram for the unmeasured gap and persists across `Sync Today`.
- **Daytime Nap Logging (`0.8×` Conservative Credit):** Optional `Nap Start` / `Nap End` time window plotted on a dedicated **Daytime Nap** strip below the nocturnal hypnogram and tracked in the multi-day Sleep History chart. Credited strictly at `0.8×` toward **Sleep Debt** only — never inflates nightly Sleep Score, Regularity, or REM/Deep/Light charts.

### 4. InBody 570 Computer-Vision OCR & Body Composition
![InBody 570 Analytics](docs/screenshots/inbody-570.png)
- **Perspective-Corrected Photo Parsing (`scripts/parse_inbody570.py`):** Uses **OpenCV 4+ 8-anchor RANSAC Homography** + Tesseract OCR with high-res ROI fallback to extract **34/34 metrics** accurately even from angled phone photos.
- **Longitudinal Tracking:** Tracks Weight, SMM, PBF, BMI, ECW/TBW ratio, Visceral Fat, BMR, and Left/Right Segmental Lean symmetry, feeding directly into Readiness and Strength recovery guardrails.

### 5. Native Xiaomi Cloud Sync & Multi-Device Deduplication
- Dedicated 2-step login gate (Email/Phone 2FA), RC4-drop1024 + signed-nonce request signing, automatic `passToken` refresh, `Sync Today` / `Sync 30d`, and zero password storage.
- Deduplicates overlapping minute-level telemetry between wearable (`huami.*`) and phone (`hlth.gen_*`), prioritizing high-resolution wearable streams.

---

## Engineering & Verification

- **Mathematical & Research Documentation:**
  - Formal derivations: [docs/math-verification.md](docs/math-verification.md)
  - Personalized MEV/MAV/MRV evidence review (2024–2026): [docs/research-personalized-mrv-mav-2024-2026.md](docs/research-personalized-mrv-mav-2024-2026.md)
- **Automated Quality Gates (`./scripts/check-gates.sh`):**
  1. Secret & personal data guard
  2. No-prose harness rule (`AGENTS.md <= 40 lines`)
  3. Anti-comment gate in `src/**/*.rs` (only `// SCIENCE:` and `// INVARIANT:` allowed)
  4. `cargo fmt --all -- --check`
  5. `cargo clippy --all-targets --all-features -- -D warnings` (denies `unwrap_used`, `expect_used`, `panic`)
  6. `cargo test --all-targets` (**28 unit & integration tests**)

---

## Infrastructure & Deployment

- **Footprint:** Single Rust binary serving modular static assets (`static/css/*`, `static/js/*`, `static/exercises/*`) backed by Dockerized PostgreSQL 17 — **~64 MB total RAM at idle** (~16 MB Rust + ~49 MB Postgres) and ~0.1% idle CPU.
- **Local-First & Private Remote Access (Free):**
  - Binds to `127.0.0.1:8080` by default.
  - **Tailscale:** Private WireGuard mesh with single-account SSO (`tailscale serve` for automatic HTTPS).
  - **Cloudflare Tunnel + Access:** Custom-domain HTTPS gated to a single allowed email at the edge.
- **Always-On Cloud Option:** Managed Postgres 17 (**Neon** / **Supabase** free tier) + Dockerized Rust server (**Render** / **Koyeb** free tier).

---

## Quick Start

```bash
cp .env.example .env
docker compose up -d
./scripts/setup-hooks.sh
./scripts/check-gates.sh
cargo run
```

Open `http://localhost:8080`, sign in with your Xiaomi account (2FA), and click **Sync Today** or **Sync 30d**.

## Attribution
- Exercise catalog and 3D exercise illustrations from [yupipi93/open-exercises-3d](https://github.com/yupipi93/open-exercises-3d) (CC-BY-SA-4.0).
