## Ledger: хронология обязательна в пайплайне

**Core task:** Enforce chronological ledger entries in CI pipeline.

### Requirements
1. **Pre-commit hook** validates ledger format:
   - Every commit must have corresponding ledger entry
   - Format: `STARTED <timestamp> <task>` and `DONE <timestamp> <task> <sha256>`
   - SHA256 for artifacts must match actual files

2. **CI check** in GitHub Actions:
   - Validates ledger chronology (timestamps monotonic)
   - Checks all artifacts have SHA256
   - Fails if gaps > 24h without explanation

3. **Ledger format** (per AGENTS.md §16):
   - JSON Lines: `{"event": "STARTED|DONE", "timestamp": "ISO8601", "task": "...", "artifact": "...", "sha256": "..."}`

### Files to create/modify
- `.pre-commit-config.yaml` add ledger check
- `.github/workflows/ledger-check.yml`
- Script `scripts/check_ledger.py` or t27 spec

### Acceptance criteria
- Pre-commit catches missing ledger entries
- CI fails on ledger violations
- All existing ledger entries valid
- Documented in AGENTS.md

**Milestone:** M0 — Lab foundation