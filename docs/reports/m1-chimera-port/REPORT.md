# M1 chimera engine port -- spec-first, twin-mount, differential (2026-12-07)

Port of the integer-expressible core of `bootstrap/src/chimera_engine.rs`
(210 lines) per the M1 order: spec first, then the generated twin mounted into
the binary, then a differential run. No magic numbers: the status thresholds
live in the spec (`APPROX_MAX_BP`, `CANDIDATE_MAX_BP`).

## Commits

| SHA | What | Tests |
|-----|------|-------|
| `be010794c` | register the port spec in the vf write gate (117 paths, host layer) | `t27b test specs/t27f/vf_guard.t27` 19/19 |
| `1df5f96c0` | the port spec: op table (9), pairing (6 formulas -> 15 pairs), skip guards, status doors | `t27b test` 4/4; `t27c parse` EXIT=0 |
| `c32200b2f` | twin mount: `t27c gen-rust` -> `bootstrap/gen/rust/bootstrap/src/chimera_engine_port.rs`, `#[path]` mount (sha256 precedent) | `cargo test -p t27c chimera` 6/6 |

## Differential (before vs after the mount)

- Command: `./target/release/t27c chimera` (default threshold 1.0, limit 20).
- Before (HEAD binary, pre-mount): 16 lines, md5 `397a84295270b90d915dc425894450f9`.
- After (twin-mounted binary): **byte-identical**, same md5.

The differential earned its keep during the work: the first mount scaled the
error by 10000 instead of 100 (1% = 100 bp, not 10000), the before/after run
diverged at line 3 (`0.019%` flipped APPROX -> CANDIDATE), and the scale was
fixed before anything was committed. Boundary parity of the truncating
conversion holds exactly: `floor(e * 100) < k` is equivalent to `e < k/100`
for the pinned `k` in {10, 500}.

## Honest bounds

- The float transcendentals (sin/cos/ln/exp/pow) stay native on the Rust side:
  t27 has no executable float math and the port invents no numbers. The twin
  covers the decision slice (classification, pairing, skip guards), which is
  the slice the status column and the candidate count depend on.
- A full-engine twin (all nine ops) needs float semantics in t27 first -- an
  owner-level decision, not a port detail.
- The mount point is the classification path only; the search loop, the float
  arithmetic and the report rendering are untouched (hand delta: +12 lines in
  `chimera_engine.rs`, +2 in `main.rs`, within the 40-line budget).
