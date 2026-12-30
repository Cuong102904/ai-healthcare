# AI-Healthcare — Personal Biometric & Readiness Dashboard

All-in-one **Rust** (`axum`, `tokio`, `reqwest`, `sqlx` + **PostgreSQL 17**) personal health analytics dashboard that syncs directly from **Xiaomi Cloud (Mi Fitness)**, evaluates daily biometrics with a scientifically validated rule-based engine, and serves a WHOOP-style dark telemetry UI locally at `http://localhost:8080`.

![AI-Healthcare Dashboard](docs/screenshots/dashboard-main.png)

## Features (Phase 1)
- **Native Xiaomi Cloud Sync & 2-Step Login Gate:** Dedicated login screen with Email/Phone 2FA verification, RC4-drop1024 + signed-nonce request signing, automatic `passToken` session refresh, `Sync Today` (1d) & `Sync 30d` controls, and `Logout`. Passwords are never stored on disk.
- **PostgreSQL 17 Persistence & Multi-Device Deduplication:** Stores raw telemetry and daily summaries in Dockerized PostgreSQL 17 (`docker-compose.yml`). Deduplicates overlapping minute-level steps/calories between Xiaomi band (`huami.*`) and phone (`hlth.gen_*`), prioritizing wearable data.
- **Scientific Rule-Based Engine (No LLM):**
  - Tanaka et al. (2001) `HRmax = 208 - 0.7 * age` and half-open `%HRR` (Karvonen/ACSM) intensity zones (`Z0–Z5`).
  - Deduplicated left-point time-weighted `hr_avg` (`cap = 600s`) and provenance-tracked `hr_resting` (automatically upgraded to `NocturnalProxy` when night sleep is present).
  - Gated Banister (1991) / Edwards (1993) TRIMP compressed to `0–100` Daily Strain.
  - Tudor-Locke & Bassett (2004) 5-tier step bands + personal goal progress.
  - 7–14 day personal baseline (`[D-14, D-1]`) with valid wear-day gating and 4-state Readiness decision tree.
- **Sleep Analytics Tab (Mi Fitness Style):** Syncs `watch_night_sleep` and `watch_daytime_sleep`, computes a rule-based Sleep Score (`0–100`), renders Low/Normal/High/Late target-range comparison bars (Duration, Bedtime, Deep, REM, Light, Awakenings, Breath Quality), interactive SVG Hypnogram, and 14-day Sleep Architecture chart.
- **Mathematical Proofs & Harness Gates:** Formal derivations in [docs/math-verification.md](docs/math-verification.md). Quality enforced via `scripts/check-gates.sh` (secret/privacy guard, `AGENTS.md <= 40 lines`, anti-comment rule, `cargo fmt`, `cargo clippy -D warnings`, `cargo test`) and `scripts/verify-runtime.sh`.

## Infrastructure & Deployment
- **Runtime Stack:** Single **Rust** (`axum`, `tokio`, `sqlx`) binary serving an embedded frontend (`static/index.html`) backed by Dockerized **PostgreSQL 17** (`docker-compose.yml`, exposed on `127.0.0.1:5439`).
- **Resource Footprint:** ~64 MB total RAM at idle (~16 MB Rust server + ~49 MB PostgreSQL 17) and ~0.1% idle CPU.
- **Local-First & Private Remote Access (Recommended, Free):**
  - Binds to `127.0.0.1:8080` by default (never exposed to the public Internet).
  - **Tailscale (0 VND, zero auth code):** Private WireGuard mesh with single-Gmail SSO at the network layer; use `tailscale serve` for automatic HTTPS on phone/laptop.
  - **Cloudflare Tunnel + Cloudflare Access:** Public HTTPS on a custom domain gated at the edge to a single allowed Gmail account.
- **Always-On Cloud Option (Free Tier):**
  - **Database:** Managed PostgreSQL 17 on **Neon** or **Supabase** free tier (`DATABASE_URL`).
  - **App Server:** Dockerized Rust binary on **Render** or **Koyeb** free tier, protected by single-email Google SSO or Cloudflare Access.

## Quick Start
```bash
cp .env.example .env
docker compose up -d
./scripts/setup-hooks.sh
./scripts/check-gates.sh
cargo run
```
Open `http://localhost:8080`, sign in with your Xiaomi account (2-step 2FA), and click **Sync Today** or **Sync 30d**.

## Attribution
- Exercise catalog and 3D exercise illustrations from [yupipi93/open-exercises-3d](https://github.com/yupipi93/open-exercises-3d) (CC-BY-SA-4.0).
