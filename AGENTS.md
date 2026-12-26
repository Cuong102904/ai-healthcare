# AGENTS.md

Personal daily health & readiness dashboard (Phase 1: HCGateway -> Rust Axum + SQLite -> local web UI at `http://localhost:8080`, non-clinical, rule-based only).

## Harness Pyramid (Lauren Tan / no-prose)

Enforce invariants from strongest to weakest:
1. **Types & Architecture:** Make illegal states unrepresentable (e.g., `Kilocalories`, `LocalDate`, deduplicated HR streams).
2. **Static Checks & Tests:** Run `scripts/check-gates.sh` before finishing. Turn any recurring mistake into a type, clippy lint, or test—never add prose here.
3. **Runtime Verification:** Verify `/api/sync`, `/api/dashboard`, and `/api/profile` against a running local server.
4. **Prose (Last Resort):** Keep this file minimal.

## Conventions

- **Docs (`docs/`):** Written in English.
- **Code:** Self-documenting English identifiers; avoid comments unless documenting a non-obvious physiological constant or upstream quirk.
- **Git:** No `Co-Authored-By` or AI attribution. Do not commit or push unless asked.
