# Skill: Pre-Code Analysis & Grounding

Run this analysis before writing or modifying production code.

## Checklist

1. **Read Code & Data, Never Assume:** Inspect actual schemas, types, and sample payloads directly. Never rely on stale prose or comments to infer behavior.
2. **Define Type Invariants First:** Before implementing logic, list the domain types that prevent illegal states (units, timezones, deduplicated streams, nullable upstream fields).
3. **Verify Failure & Fallback Paths:** Explicitly trace missing data, partial-day data, duplicate sync runs (idempotency), and upstream quirks.
4. **Plan Verification Gates:** Identify the exact unit/contract tests and runtime checks that will prove the change works before writing implementation code.
