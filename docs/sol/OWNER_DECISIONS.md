# SOL owner decisions

The roadmap's movement rule says a milestone closes only with an artifact, tests,
an evidence record, and an explicit owner decision. This file records those
decisions. Each entry names the milestone, the decision, its date, and the
evidence it rests on. PR, push and publication are separate signals and are not
recorded here.

| Milestone | Decision | Date | Evidence |
|---|---|---|---|
| M0 Vertical prototype | CLOSED by owner | 2026-11-19 | `docs/sol/M0_BASELINE.md`, commit 9d2ed0e1ba |
| M1 Verification | CLOSED by owner | 2026-11-19 | `docs/sol/M1_AUDIT.md`, `docs/sol/TRACEABILITY_MATRIX.md`, `docs/sol/THREAT_MODEL.md`, `docs/sol/AUDIT_PACK.md`, commit bf85632a0e |
| M2 D-1 Fix | CLOSED by owner | 2026-11-19 | `docs/sol/M2_STATUS.md`, `runs/sol/t27l_sol_m2.json`, commit 19e952caeb, issue Trinity-S-AI-DNA/t27#14115 |
| M3 Capture Resistance | CLOSED by owner | 2026-11-19 | `docs/sol/M3_STATUS.md`, `runs/sol/t27l_sol_m3.json`, commits 82a4916e12 and f30cbfbcd1, issue Trinity-S-AI-DNA/t27#14121 |
| M4 Pluralistic Governance | CLOSED by owner | 2026-11-19 | `docs/sol/M4_STATUS.md`, `runs/sol/t27l_sol_m4.json`, commit 7a7b7c8de3, issue Trinity-S-AI-DNA/t27#14123 |
| M5 Rights Impact Assessment | CLOSED by owner | 2026-11-19 | `docs/sol/M5_STATUS.md`, `runs/sol/t27l_sol_m5.json`, commit 4ac0934cdc, issue Trinity-S-AI-DNA/t27#14124 |
| M6 Evidence Hardening | CLOSED by owner | 2026-11-19 | `docs/sol/M6_STATUS.md`, `runs/sol/t27l_sol_m6.json`, commit 025638da8f, issue Trinity-S-AI-DNA/t27#14125 |

Other owner signals recorded on 2026-11-19:

- Merge Trinity-S-AI-DNA/t27#14103 (the t27c D-1 fix). Merged as ddaf9ea04d.
- SOL test runner: zig 0.17.1 on the VPS.
- Push, open and merge on green the t27c splat fix for Trinity-S-AI-DNA/t27#14110.

Closing M0 does not mean the prototype is production-ready. M12 owns that.
