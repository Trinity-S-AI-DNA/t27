# M4+S5: trace seal evidence (2026-12-04, master chain `m5/events-bound-decide`)

Commit: M4+S5 trace seal. Base: `4e5a7f8c0` (M5 S8). Nothing pushed.

## The contract (compiler.rs `M5Seal`)

- `spec_sha256`   = SHA256(spec source bytes)
- `trace_sha256`  = SHA256(TRACE.jsonl bytes as written on disk)
- `result_sha256` = SHA256(spec || ':M5:seal' || trace) -- binds the trace
  CONTENT: one flipped trace byte moves it.

Hashes computed by the t27-native sha256 (`crate::sha256`, generated), never
an external crypto crate. `run_trace` reads the trace BACK from disk before
hashing -- the artifact of record is what gets sealed. `m5_seal_verify` is
the negative door: any tampering with spec, trace or the recorded seal is an
Err naming the first mismatching field. No silent fallback.

RESULT.json now carries all three fields (spec_sha256 pre-existed on master;
trace_sha256 and result_sha256 are new in this commit).

## Tests (unit, compiler.rs `m5_seal_tests`, 7/7)

1. three distinct, 64-char lowercase-hex hashes
2. one flipped trace byte -> trace_sha256 AND result_sha256 change, spec unchanged
3. one flipped spec byte -> spec_sha256 AND result_sha256 change, trace unchanged
4. verify accepts the bytes the seal was computed from
5. NEGATIVE: ghost trace line -> Err "trace_sha256 mismatch" (fail-closed)
6. NEGATIVE: swapped spec -> Err "spec_sha256 mismatch" (fail-closed)
7. NEGATIVE: forged result field -> Err "result_sha256 mismatch" (fail-closed)

`cargo test --bin t27c m5_` = 24 passed (seal + decide + gen_trace + CLI run_trace).

## Live evidence (this directory)

- `./target/release/t27c trace kv_trace_seal_demo.t27 --facts facts.jsonl --out .`
  -> honest-fail demo: dialog verdict=false, EXIT=1; RESULT.json carries all
  three hashes; independent python hashlib cross-check: all three match.
- `pass/` -- clean run, all facts pass: EXIT=0, `all_pass: true`,
  `result_sha256 = 57a0730a…b8253`.
- `tampered_TRACE.jsonl` + python recompute: fresh `4b683819…` vs recorded
  `57a0730a…` -> MISMATCH, the door rejects (fail-closed).
- `SHA256SUMS` (8 files), `shasum -a 256 -c` all OK.

## Worktree-local file

`kv_trace_seal_demo.t27` stays worktree-LOCAL: the vf-write-gate GD_PATHS
does not list it (it is a demo input, not a product spec), and legalizing
GD_PATHS for a throwaway spec would be gate churn for nothing. Its bytes are
pinned in SHA256SUMS; `shasum -c` needs the file present, which it is in this
worktree.

## FROZEN_HASH ceremony

One sanctioned re-seal for this commit (compiler.rs changed):
live `a9a96a2d298696d9adf6b4ba8f60c13fba4644d5fcd17846eef23fe3ad0b3fd4`
(shasum + build.rs panic value agree) -> `stage0/FROZEN_HASH` updated once.
