# AI-Healthcare

[![Status: Early Alpha](https://img.shields.io/badge/Status-Early%20Alpha-orange.svg)](#status)
[![License: MIT](https://img.shields.io/badge/License-MIT-blue.svg)](LICENSE)

**Unify your fragmented health & fitness data.** Pull **Xiaomi Cloud (Mi Band & Xiaomi Watch)** telemetry and combine it with **weight training logs**, **InBody body composition scans**, and **health checkup / lab records** into a single self-hosted dashboard for deeply personalized daily readiness, recovery, and hypertrophy tracking.

> [!WARNING]
> **Active Development & Non-Clinical Disclaimer**
> This project is in **early alpha**—features, schemas, and APIs are actively evolving and breaking changes are expected. All metrics, readiness scores, and insights are for personal informational and training use only and do **not** constitute medical advice or clinical diagnosis.

![AI-Healthcare Dashboard Overview](docs/screenshots/dashboard-main.png)

## Why AI-Healthcare?

If you track your health seriously, your data is almost certainly scattered across disconnected apps and formats:

- **Locked-in wearable telemetry:** Mi Fitness shows basic daily summaries, but does not let you log gym exercises with sets, reps, and load—or combine raw heart rate, sleep stages, and SpO2 with external data.
- **Paper and PDF silos:** InBody body composition sheets stay on paper, blood test and health checkup results sit in PDFs, and strength training lives in a separate app.
- **Generic scores:** Standard wearable apps do not know how hard you lifted yesterday, how much skeletal muscle mass you carry, or how your recovery responds to combined cardio and muscular load.

**AI-Healthcare** brings these sources together locally so your readiness, strain, and volume targets adapt to your actual physiology.

## Architecture

```mermaid
flowchart LR
    subgraph Sources["Data Sources"]
        XC["Xiaomi Cloud\n(Mi Fitness 2FA)"]
        IB["InBody 570 Photo\n(Python OCR)"]
        GYM["Strength & Gym Logs\n(551 Exercises)"]
        LAB["Blood Tests & Checkups\n(Planned)"]
    end

    subgraph Core["Local Backend"]
        AX["Rust Server\n(Axum + SQLx)"]
        PG[("PostgreSQL 17\n(Docker)")]
    end

    UI["Local Web Dashboard\n(http://localhost:8080)"]
    AI["AI / LLM Coach\n(Planned)"]

    XC --> AX
    IB --> AX
    GYM --> AX
    LAB -.-> AX
    AX <--> PG
    AX <--> UI
    PG -.-> AI
    AI -.-> UI
```

## Features

### Direct Xiaomi Cloud & Mi Fitness Sync
- Syncs **heart rate, sleep stages, SpO2, daily steps, and workouts** directly from Xiaomi Cloud with 2FA authentication (today or 30-day backfill).
- No manual CSV exports or third-party cloud bridges required.

### InBody 570 Body Composition Scanner
- Upload a photo of a printed InBody 570 result sheet—even at an angle—and automatically extract all **34 body composition metrics** (Skeletal Muscle Mass, Body Fat %, Visceral Fat, Segmental Lean Analysis, ECW/TBW water balance).

![InBody 570 Body Composition](docs/screenshots/inbody-570.png)

### Weight Training & Hypertrophy Tracking
- **551 3D Exercises & Interactive Muscle Map:** Log sets, reps, and weight with a visual SVG muscle map showing fresh, stimulated, and fatigued muscle groups.
- **Personalized MEV / MAV / MRV Landmarks:** Weekly hypertrophy volume targets adapt to your body composition, training history, and recovery capacity.

![Strength Training & Muscle Map](docs/screenshots/strength-training.png)

### Daily Readiness, Strain & Sleep Analytics
- **Combined Cardio + Muscular Strain:** Merges Xiaomi heart-rate training load (TRIMP) with gym lifting volume so strength sessions count toward daily fatigue.
- **Transparent Readiness Score:** Rule-based, science-backed daily readiness flags that explain *why* you should push hard or deload.
- **Sleep Debt & Daytime Nap Recovery:** Full sleep stage hypnograms, manual sleep-gap correction, and daytime nap credit.

![Sleep Analytics](docs/screenshots/sleep-analytics.png)

## Roadmap & Vision

AI-Healthcare is being built in phases toward a fully unified, locally owned personal health system:

- [x] **Phase 1 — Unified Core (Current):** Direct Xiaomi Cloud sync, InBody 570 photo OCR, 551-exercise strength & muscle-map logging, and rule-based readiness/strain/sleep analytics.
- [ ] **Phase 2 — Health Checkups & Lab Biomarkers:** Automated extraction from blood test and health checkup PDFs/photos with longitudinal biomarker tracking alongside wearable and body composition trends.
- [ ] **Phase 3 — AI / LLM Personal Health Coach:** Context-aware AI coaching that reasons across your combined wearable telemetry, gym volume, InBody progression, and lab biomarkers to deliver individualized training and recovery guidance.

## Getting Started

### Prerequisites

- **Rust** (edition 2024 / latest stable toolchain)
- **Docker** & **Docker Compose** (for PostgreSQL 17)
- **Python 3** (used by `scripts/parse_inbody570.py` for InBody 570 photo extraction)

### Quick Start

```bash
# 1. Configure environment variables
cp .env.example .env

# 2. Start PostgreSQL 17
docker compose up -d

# 3. Run the Rust server
cargo run
```

Open `http://localhost:8080`, sign in with your Xiaomi account (2FA), and click **Sync Today** or **Sync 30d** to pull your Mi Fitness data.

### Configuration (`.env`)

| Variable | Required | Description |
| --- | --- | --- |
| `DATABASE_URL` | Yes | PostgreSQL connection string (defaults to the `docker-compose.yml` instance on port `5439`). |
| `PORT` | No | Local HTTP server port (defaults to `8080`). |
| `XIAOMI_USER`, `XIAOMI_PASSWORD`, `XIAOMI_REGION` | No | Optional credentials for automated local sync (leave empty to use interactive web login). |
| `GMAIL_USER`, `GMAIL_APP_PASSWORD` | No | Optional IMAP credentials for automated 2FA code retrieval in local mode. |

> [!NOTE]
> All data is stored locally in your own PostgreSQL instance. No telemetry or health records are sent to third-party analytics services.

## Documentation

- [Sports Science & Mathematical Formulas](docs/math-verification.md)
- [Personalized MEV/MAV/MRV Hypertrophy Research (2024–2026)](docs/research-personalized-mrv-mav-2024-2026.md)
- [Personal Health Science Research](docs/personal-health-science-research.md)

## Attribution

- Exercise catalog and 3D illustrations from [yupipi93/open-exercises-3d](https://github.com/yupipi93/open-exercises-3d) (CC-BY-SA-4.0).
