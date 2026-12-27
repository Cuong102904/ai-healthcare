#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

PORT=18089
SERVER_PID=""
DATABASE_URL="${DATABASE_URL:-postgres://health:health_local_dev@127.0.0.1:5439/ai_healthcare}"

cleanup() {
  if [ -n "$SERVER_PID" ]; then
    kill "$SERVER_PID" 2>/dev/null || true
    wait "$SERVER_PID" 2>/dev/null || true
  fi
}
trap cleanup EXIT

cargo build --quiet
DATABASE_URL="$DATABASE_URL" PORT="$PORT" ./target/debug/ai-healthcare >/tmp/ai-healthcare-verify.log 2>&1 &
SERVER_PID=$!

for _ in $(seq 1 30); do
  if curl -sf "http://127.0.0.1:${PORT}/api/health" >/dev/null 2>&1; then
    break
  fi
  sleep 0.2
done

echo "==> Checking GET /api/health"
curl -sf "http://127.0.0.1:${PORT}/api/health" | grep -q '"status":"ok"'

echo "==> Checking GET /api/profile"
curl -sf "http://127.0.0.1:${PORT}/api/profile" | grep -q '"age":23'

echo "==> Checking GET /api/xiaomi/status"
curl -sf "http://127.0.0.1:${PORT}/api/xiaomi/status" | grep -q '"connected":'

echo "==> Checking GET /api/dashboard"
curl -sf "http://127.0.0.1:${PORT}/api/dashboard" | grep -q '"available_dates"'

echo "==> Checking GET /api/inbody"
curl -sf "http://127.0.0.1:${PORT}/api/inbody" | grep -q '"scans":'

echo "==> Checking GET / (HTML UI)"
curl -sf "http://127.0.0.1:${PORT}/" | grep -q 'AI-Healthcare Dashboard'

echo "==> Runtime verification passed."
