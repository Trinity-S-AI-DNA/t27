# gen-c defects filed as issue #13630 — 2026-11-13

Both Milestone 4 slice A gen-c defects (budget gate silent pass; str+integer
pointer arithmetic) filed with minimal repros, expected-vs-actual, sanitizer
evidence and the M1.3 impact statement:

- Issue: https://github.com/Trinity-S-AI-DNA/t27/issues/13630
- References #5980 (self-host compiler defects epic).
- Evidence commit: eb40d0f751 (docs/now/2026-11-13-genc-defects-milestone4.md).
- Full report: docs/now/2026-11-13-genc-defects-milestone4.md.

## Status after filing

- C-path of the trinity index law: BLOCKED on Defect 2 fix (`meta_format`
  str+integer shape) — policy unchanged, expectations unchanged.
- Zig-path: GREEN (8/8 law tests, 3/3 determinism, freshness PASS, DoD facts).
- M1.3: released (m13-candidate-20261111), unaffected by the filing.
- After both fixes: repeat the C verification of the trinity law, update
  #13630, then independent review + visual acceptance for slice A close.
