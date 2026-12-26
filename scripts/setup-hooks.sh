#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

chmod +x scripts/check-gates.sh scripts/setup-hooks.sh .githooks/pre-commit .githooks/commit-msg
if git rev-parse --is-inside-work-tree >/dev/null 2>&1; then
  git config core.hooksPath .githooks
  echo "Git hooks installed (core.hooksPath = .githooks)."
else
  echo "Not a git repository yet. Run 'git init' then re-run scripts/setup-hooks.sh."
fi
