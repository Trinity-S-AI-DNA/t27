## Issue 2 — Corpus manifest pinned to b339f8ae91 (main vs master analysis)

### Context
- The IGLA blocker corpus (50 randomly sampled specs from commit `b339f8ae91`) shows 52% runnable on both `main`-built and `master`-built `t27b`.
- 28% crash with `unsupported construct` on both compilers — this is a property of the specs themselves, not the compiler.
- 9 specs produce DEBUG-only output (no `N passed, M failed, Z total` line) — 2 of them actually fail (1/12 tests pass).
- The pool count is inconsistent across reports (3182 vs 3582 vs 3183 vs 2625 with `test` block). The correct pool must be pinned.

### Task
Create a corpus manifest pinned to commit `b339f8ae91` that lists all `.t27` specs with a `test` block, and run both `main`-built and `master`-built `t27b` against them to compare pass/fail/crash rates per line.

### Boundary
- Corpus = selection script + manifest, pinned to commit `b339f8ae91` (not "write 1k specs").
- Separate analysis for `main` vs `master`.
- Classify results by the final line `N passed, M failed, Z total`, not by DEBUG noise.
- Pool must be the specs with a `test` block (approx 2625), to be confirmed by counting.

### Success Criteria
- A manifest file listing every spec with a `test` block at `b339f8ae91`, with the total count stated.
- Pass/fail/crash rates computed separately for `main`-built and `master-built` `t27b` on that corpus.
- Nine DEBUG-only specs reclassified by their final stats line (pass/fail), not by DEBUG output.
- A conclusion on whether the ≥1000 runnable-specs claim holds with a confidence interval.
