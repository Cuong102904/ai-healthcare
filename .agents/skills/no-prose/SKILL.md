# Skill: No-Prose Rule Enforcement (Lauren Tan)

When an agent makes a mistake or a rule has to be stated a **second time**, do **NOT** add a sentence to `AGENTS.md`.

## Procedure

1. Identify the exact failure mode (e.g., wrong calorie unit, missing timezone conversion, noisy comments, unverified field assumption).
2. Convert the rule into the strongest possible mechanical check:
   - **Level 1 — Rust Type System:** Make the invalid state unrepresentable (newtype, enum, private constructor).
   - **Level 2 — Static Analysis / Gate (`Cargo.toml` clippy lint or `scripts/check-gates.sh`):** Reject violations automatically before commit.
   - **Level 3 — Automated Test (`tests/`):** Add a deterministic regression or golden test.
3. Verify the check fails on the bad pattern and passes on the fixed code.
4. Keep `AGENTS.md` strictly under 40 lines (enforced by `scripts/check-gates.sh`).
