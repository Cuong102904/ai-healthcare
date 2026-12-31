# AI-Healthcare

**Go beyond Mi Fitness.** Pull your **Xiaomi Cloud (Mi Band & Xiaomi Watch)** health data and unify it with **InBody body composition scans**, **health checkup / lab records**, and **weight training logs** for deeply personalized daily readiness, recovery, and hypertrophy tracking.

![AI-Healthcare Dashboard Overview](docs/screenshots/dashboard-main.png)

## Why Go Beyond Mi Fitness?

If you wear a **Xiaomi Band** or **Xiaomi Watch**, you have probably hit the same walls:

- **Locked-in Xiaomi Cloud data:** Mi Fitness shows basic daily summaries, but exporting or analyzing raw heart rate, sleep stages, SpO2, and workout telemetry is frustrating.
- **Disconnected health metrics:** Your watch tracks sleep and cardio, your **InBody** printout stays on paper, your **health checkup / blood test results** sit in PDFs, and your **strength training** lives in another app.
- **Generic, one-size-fits-all scores:** Standard wearable apps do not know how hard you lifted yesterday, how much skeletal muscle mass you carry, or how your recovery actually responds to training load.

**AI-Healthcare** connects these pieces into one personalized health and performance hub—giving Xiaomi wearable users **WHOOP / Garmin-level readiness, strain, sleep, and strength insights** tailored to their own body.

## What You Can Track & Personalize

### 1. Direct Xiaomi Cloud & Mi Fitness Data Sync
- Pull your **Mi Fitness / Xiaomi Cloud** telemetry directly with Xiaomi 2FA login—no manual CSV dumps or broken third-party bridges.
- Automatically syncs **heart rate, sleep stages, SpO2, daily steps, and workouts** across your history (today or 30-day backfill).

### 2. InBody Scan & Health Checkup Integration
- **InBody 570 Photo Scanner:** Snap a photo of your printed InBody result sheet—even at an angle—and automatically extract all **34 body composition metrics** (Skeletal Muscle Mass, Body Fat %, Visceral Fat, Segmental Lean Analysis, ECW/TBW water balance).
- **Unified Health Context:** Designed to bring clinical checkup biomarkers and body composition trends alongside your daily wearable data, so your training and recovery targets reflect your real physiology.

![InBody 570 Body Composition](docs/screenshots/inbody-570.png)

### 3. Weight Training & Hypertrophy Tracking
- **551 3D Exercises & Interactive Muscle Map:** Log sets, reps, and load with a visual SVG muscle map showing which muscle groups are fresh, stimulated, or fatigued.
- **Personalized MEV / MAV / MRV Volume Landmarks:** Weekly hypertrophy volume targets adapt to your body composition, training history, and recovery capacity instead of using generic templates.

![Strength Training & Muscle Map](docs/screenshots/strength-training.png)

### 4. Daily Readiness, Strain & Sleep Analytics
- **Combined Cardio + Muscular Strain:** Merges Xiaomi heart-rate training load (TRIMP) with your gym lifting volume so strength days actually count toward your fatigue.
- **Multi-Flag Readiness Score:** Transparent, science-backed daily readiness that explains *why* you should push hard or deload today.
- **Sleep Debt & Daytime Nap Recovery:** Full sleep stage hypnograms, manual sleep-gap correction, and daytime nap credit.

![Sleep Analytics](docs/screenshots/sleep-analytics.png)

## Quick Start

```bash
cp .env.example .env
docker compose up -d
cargo run
```

Open `http://localhost:8080`, sign in with your Xiaomi account (2FA), and click **Sync Today** or **Sync 30d** to pull your Mi Fitness data.

## Privacy, Security & Disclaimer

- **You own your health data:** Your Xiaomi credentials, synced biometrics, InBody scans, and health checkup records stay on your own device—nothing is sent to third-party servers or external AI APIs.
- **HTTPS / TLS for remote access:** The dashboard listens on `localhost:8080` by default. Never expose port `8080` directly to the public internet. To access it securely from your phone with automatic HTTPS/TLS certificates and authentication, put it behind **Tailscale (`tailscale serve`)** or **Cloudflare Tunnel + Access**.
- **Non-clinical disclaimer:** This project is for personal fitness and wellness tracking only. It is not a certified medical device and should not replace professional medical advice or diagnosis.

## Documentation

- [Sports Science & Mathematical Formulas](docs/math-verification.md)
- [Personalized MEV/MAV/MRV Hypertrophy Research (2024–2026)](docs/research-personalized-mrv-mav-2024-2026.md)

## Attribution

- Exercise catalog and 3D illustrations from [yupipi93/open-exercises-3d](https://github.com/yupipi93/open-exercises-3d) (CC-BY-SA-4.0).
