#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

echo "==> [Gate 1] Secret & personal data check"
if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  FORBIDDEN=$(git ls-files --cached --others --exclude-standard | grep -E '(^|/)(service-account\.json|.*firebase-adminsdk.*\.json|\.env|health_data\.json|.*\.db)$' || true)
  if [ -n "$FORBIDDEN" ]; then
    echo "ERROR: Forbidden secret or personal data files are tracked or unignored:"
    echo "$FORBIDDEN"
    exit 1
  fi
fi

echo "==> [Gate 2] No-prose check (AGENTS.md <= 40 lines)"
if [ -f "AGENTS.md" ]; then
  AGENTS_LINES=$(wc -l < AGENTS.md)
  if [ "$AGENTS_LINES" -gt 40 ]; then
    echo "ERROR: AGENTS.md has $AGENTS_LINES lines (limit: 40). Convert recurring rules into types, clippy lints, or tests (.agents/skills/no-prose/SKILL.md)."
    exit 1
  fi
fi

echo "==> [Gate 3] Anti-comment check (src/**/*.rs)"
if [ -d "src" ]; then
  BAD_COMMENTS=$(grep -rnE '^\s*(//|/\*)' src/ --include='*.rs' | grep -vE '^\S+:\s*//\s*(SCIENCE|INVARIANT):' || true)
  if [ -n "$BAD_COMMENTS" ]; then
    echo "ERROR: Unapproved comments found in src/. Remove explanatory comments so agents read code directly, or tag non-obvious physiological constants/invariants with '// SCIENCE:' or '// INVARIANT:':"
    echo "$BAD_COMMENTS"
    exit 1
  fi
fi

if [ -f "Cargo.toml" ]; then
  echo "==> [Gate 4] cargo fmt --check"
  cargo fmt --all -- --check

  echo "==> [Gate 5] cargo clippy"
  cargo clippy --all-targets --all-features -- -D warnings

  echo "==> [Gate 6] cargo test"
  cargo test --all-targets
else
  echo "==> [Skip] Cargo.toml not found yet; skipping Rust gates."
fi

echo "==> All gates passed."
