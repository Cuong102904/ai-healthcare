# AI-Healthcare

Local-first **Rust** + **PostgreSQL 17** personal biometric, strength, and readiness telemetry platform. Syncs directly from **Xiaomi Cloud (Mi Fitness)**, parses **InBody 570** result sheets via computer vision, and evaluates daily readiness with a deterministic, peer-reviewed **rule-based engine** (zero LLM).

![AI-Healthcare Overview](docs/screenshots/dashboard-main.png)

## Why This Exists

Most wearable apps lock raw metrics behind opaque proprietary scores or cloud subscriptions. **AI-Healthcare** runs privately on `127.0.0.1:8080` (~64 MB idle RAM), unifies wearable telemetry, strength training, and body composition into a single PostgreSQL database, and explains every score with transparent formulas.

## Architecture

```mermaid
flowchart TB
    subgraph L1["1. Data Sources"]
        direction LR
        XC["Xiaomi Cloud (Mi Fitness)\nHR · Sleep · Steps · SpO2 · Workouts"]
        IB["InBody 570 Sheet\nAngled Phone Photo / Scan"]
        MN["Manual Telemetry\nStrength Sets · Check-ins · Sleep Override & Nap"]
    end

    subgraph L2["2. Ingestion & Normalization"]
        direction LR
        SYNC["Xiaomi Sync Client\n2FA · RC4-drop1024 · Deduplication"]
        OCR["Computer Vision OCR\nOpenCV RANSAC Homography · Tesseract (34/34)"]
        VAL["Domain Type Invariants\nStrict Bounds · LoadBasis · LocalDate"]
    end

    subgraph L3["3. Rust Axum Core (127.0.0.1:8080)"]
        direction LR
        ENG["Scientific Rule-Based Engine (No LLM)\nCombined TRIMP + Muscular Strain · Multi-Flag Readiness\n50/30/20 Sleep & 0.8x Nap Debt · 3-Layer MEV/MAV/MRV"]
        PG[("PostgreSQL 17\nDocker · 127.0.0.1:5439")]
        ENG <-->|"sqlx"| PG
    end

    subgraph L4["4. Zero-Bundler Modular Dark UI"]
        direction LR
        UI1["Overview\nReadiness · Strain · Calendar"]
        UI2["Sleep Analytics\nHypnogram · Manual Gap · Nap"]
        UI3["Strength Training\n551 3D Exercises · SVG Muscle Map"]
        UI4["InBody 570\nSegmental Lean · ECW/TBW"]
    end

    XC --> SYNC --> ENG
    IB --> OCR --> ENG
    MN --> VAL --> ENG
    ENG --> UI1
    ENG --> UI2
    ENG --> UI3
    ENG --> UI4

    classDef source fill:#1e293b,stroke:#38bdf8,stroke-width:1.5px,color:#f8fafc
    classDef ingest fill:#1e1b4b,stroke:#818cf8,stroke-width:1.5px,color:#f8fafc
    classDef core fill:#064e3b,stroke:#10b981,stroke-width:2px,color:#ecfdf5
    classDef db fill:#451a03,stroke:#f59e0b,stroke-width:2px,color:#fef3c7
    classDef ui fill:#0f172a,stroke:#a855f7,stroke-width:1.5px,color:#f8fafc

    class XC,IB,MN source
    class SYNC,OCR,VAL ingest
    class ENG core
    class PG db
    class UI1,UI2,UI3,UI4 ui
```

## Engineering Highlights

- **Deterministic Physiological Engine:** All readiness, strain, sleep, and hypertrophy volume models (Banister/Edwards TRIMP, exponential-decay sleep debt, 50/30/20 sleep score, 3-layer personalized MEV/MAV/MRV) are pure Rust functions covered by 28 unit tests.
- **Perspective-Corrected InBody 570 OCR:** OpenCV 4+ 8-anchor RANSAC Homography + Tesseract extracts 34/34 metrics reliably from angled phone photos.
- **Lightweight Local-First Stack:** Single Rust (`axum`, `tokio`, `sqlx`) binary + zero-bundler modular frontend + Dockerized PostgreSQL 17 (~64 MB total idle RAM, ~0.1% idle CPU).
- **Strict Harness Gates (`./scripts/check-gates.sh`):** Enforces secret/PII hygiene, `cargo fmt`, `cargo clippy -D warnings` (zero `unwrap`/`expect`/`panic`), and full test suite before every merge.

## Quick Start

```bash
cp .env.example .env
docker compose up -d
./scripts/setup-hooks.sh
./scripts/check-gates.sh
cargo run
```

Open `http://localhost:8080`, sign in with your Xiaomi account (2FA), and click **Sync Today** or **Sync 30d**. For private remote access, put it behind **Tailscale** (`tailscale serve`) or **Cloudflare Tunnel + Access**.

## Documentation

- [Mathematical Proofs & Formulas](docs/math-verification.md)
- [Personalized MEV/MAV/MRV Research (2024–2026)](docs/research-personalized-mrv-mav-2024-2026.md)
- Additional screenshots: [Sleep](docs/screenshots/sleep-analytics.png) · [Strength](docs/screenshots/strength-training.png) · [InBody 570](docs/screenshots/inbody-570.png)

## Attribution

- Exercise catalog and 3D illustrations from [yupipi93/open-exercises-3d](https://github.com/yupipi93/open-exercises-3d) (CC-BY-SA-4.0).
