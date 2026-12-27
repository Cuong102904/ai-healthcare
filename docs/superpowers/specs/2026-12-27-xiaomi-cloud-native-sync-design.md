# AI-Healthcare — Native Xiaomi Cloud Sync & All-in-One Rust Dashboard Design

**Date:** 2026-12-27  
**Scope:** Replace HCGateway / Health Connect bridge with native Rust Xiaomi Cloud authentication & data sync, retaining the verified scientific threshold engine and WHOOP-style desktop dashboard.

---

## 1. Intent & Architecture

Eliminate external bridges (`HCGateway`, MongoDB, Firebase, Tailscale, Python `mihealth-api`) so `AI-healthcare` runs as a **single self-contained Rust binary** (`http://localhost:8080`) backed by one SQLite file (`data/health.db`):

```text
[Xiaomi Cloud (Mi Fitness)]
        |  (Passport Auth + RC4/Signed-Nonce HTTPS)
        v
[Rust Backend (Axum) :8080 + SQLite]
   |-- src/xiaomi/auth.rs      (login, CAPTCHA/2FA, passToken auto-refresh)
   |-- src/xiaomi/crypto.rs    (RC4 + signed_nonce request signing)
   |-- src/xiaomi/sync.rs      (backfill + incremental sync for all available keys)
   |-- src/engine/mod.rs       (verified scientific engine + Sleep/SpO2/Stress)
   |-- static/index.html       (WHOOP Biometric Telemetry UI + Xiaomi Login Modal)
```

---

## 2. Scope (Goals & Non-Goals)

### Goals
1. **Remove Legacy Bridges:** Delete `HCGateway/`, `mihealth-api/`, `export_health_data.py`, and remove HCGateway client code from `src/sync/`.
2. **Native Xiaomi Passport Auth (`src/xiaomi/auth.rs`):**
   - Interactive login via Dashboard UI (`POST /api/xiaomi/login`) supporting Xiaomi ID/email/phone + password (`MD5(password).upper()`), CAPTCHA challenge, and SMS/email 2FA verification.
   - Never persist passwords; store only `user_id`, `cuser_id`, `pass_token`, `ssecurity`, `service_token`, and `region` in SQLite (`xiaomi_session` table).
   - Automatic `pass_token` refresh on HTTP `401`.
3. **Full Mi Fitness Data Ingestion (`src/xiaomi/sync.rs`):**
   - Pull all available cloud keys (`steps`, `calories`, `heart_rate`, `sleep`, `spo2`, `stress`, `sport_record`, `weight`, `pai`, `vo2_max`, `daily_fitness`) into `raw_records` with idempotent upserts (`ON CONFLICT(id)`).
   - Support both **Backfill** (e.g., 30–90 days historical pull) and **Incremental Sync** (recent 72h window).
   - Convert all timestamps to `Asia/Ho_Chi_Minh` (`+07:00`) via `LocalDate`.
4. **Scientific Engine & WHOOP UI Updates:**
   - Extend `DailySummary` with `sleep_minutes`, `sleep_deep_minutes`, `sleep_light_minutes`, `sleep_rem_minutes`, `spo2_avg`, `spo2_min`, and `stress_avg`.
   - Feed actual `sleep_minutes` and nocturnal resting HR into the verified 4-state Readiness engine.
   - Add **Connect Xiaomi** modal, **Sync / Backfill** buttons, and **Sleep / SpO2 / Stress** cards to the existing WHOOP Biometric Telemetry UI.

### Non-Goals
- No LLM/AI recommendations yet (Phase 3).
- No gym workout logging or InBody 570 OCR yet (Phase 2).
- No write/upload/device-control calls to Xiaomi Cloud (strictly read-only).

---

## 3. Verification & Harness

- All 6 gates in `scripts/check-gates.sh` pass (`Secret`, `AGENTS.md <= 40 lines`, `Anti-comment`, `cargo fmt`, `cargo clippy -D warnings`, `cargo test`).
- Unit tests cover Xiaomi RC4/signed-nonce crypto vectors, idempotent sync upserts, and Sleep/SpO2/Stress aggregation.
- `scripts/verify-runtime.sh` verifies live HTTP 200 for `/api/health`, `/api/profile`, `/api/xiaomi/status`, `/api/dashboard`, and `/`.
- Independent `acceptance-reviewer` sign-off (`PASS`) before completion.
