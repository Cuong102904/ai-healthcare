# AI-Healthcare — Personal Biometric & Readiness Dashboard

All-in-one **Rust** (`axum`, `tokio`, `reqwest`, `rusqlite`) personal health analytics dashboard that syncs directly from **Xiaomi Cloud (Mi Fitness)**, evaluates daily biometrics with a scientifically validated rule-based engine, and serves a WHOOP-style dark telemetry UI locally at `http://localhost:8080`.

![AI-Healthcare Dashboard](docs/screenshots/dashboard-main.png)

## Features (Phase 1)
- **Native Xiaomi Cloud Sync:** Interactive Passport login with Email/Phone 2FA support, RC4-drop1024 + signed-nonce request signing, and automatic `passToken` session refresh (passwords are never stored).
- **Scientific Rule-Based Engine (No LLM):**
  - Tanaka et al. (2001) `HRmax = 208 - 0.7 * age` and half-open `%HRR` (Karvonen/ACSM) intensity zones (`Z0–Z5`).
  - Deduplicated left-point time-weighted `hr_avg` (`cap = 600s`) and provenance-tracked `hr_resting`.
  - Banister (1991) / Edwards (1993) TRIMP compressed to `0–100` Daily Strain.
  - Tudor-Locke & Bassett (2004) 5-tier step bands + personal goal progress.
  - 7–14 day personal baseline (`[D-14, D-1]`) with valid wear-day gating and 4-state Readiness decision tree.
- **Harness & Gates:** Enforced via `scripts/check-gates.sh` (secret/privacy guard, `AGENTS.md <= 40 lines`, anti-comment rule, `cargo fmt`, `cargo clippy -D warnings`, `cargo test`) and `scripts/verify-runtime.sh`.

## Quick Start
```bash
./scripts/setup-hooks.sh
./scripts/check-gates.sh
cargo run
```
Open `http://localhost:8080`, click **Connect Xiaomi**, sign in, and click **Sync 30d**.
