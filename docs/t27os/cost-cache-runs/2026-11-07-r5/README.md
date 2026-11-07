# R5 freeze package (2026-11-07)

Refs #12951. Owner scope: "да делай Оба" (do both) (2026-11-07): quiet-host repeat to address the
load confound identified in R4. No run data yet. No spec, adapter, test, CI or host change, nothing
pushed.

Status: **R5 v1 FROZEN (stamped 2026-11-07T15:41Z, sha256
`8f7cf1ddff20b6270c35a6d48f76af077603e1ffef5a1090789bfbf821a50eeb`). Shakedown and full run held:
each requires a separate owner word.**

The rules are in [`protocol.txt`](protocol.txt). The design constants and cross-R4-R5 comparison
rule are in [`specs/t27os/cost_cache_r5_design_2026_11_07.t27`](../../../../specs/t27os/cost_cache_r5_design_2026_11_07.t27).

## Why R5

R4 showed K1 FASTER (12/12, p=0.00049, median −5088.5 ms), K2 FASTER (12/12, p=0.00049,
median −4782.5 ms), K3 SLOWER (11/12, p=0.0063, median +292.5 ms). Two confounds remain open:

**Load confound** (R5 addresses this): the 1-min host load rose from 9.94 to 24.40 during R4, and b1
TTFT drifted from 2931 ms (cycle 1) to 6127 ms (cycle 11) along the same axis. If COLD TTFT rises
with load, the K1/K2 effect mixes restore form with load change. R5 isolates this by requiring load
< 5 (vs < 20 in R4) before each unload and waiting up to 1800 s (vs 900 s).

**Order confound** (R5 does not resolve this, but documents it): COLD always occupies position 1
(after a reload the cache is empty) and HOT_TRIM always occupies position 2 (the same content fills
the cache at position 1). They co-move in this physical setup and cannot be separated by reordering.
This is an inherent limitation of the cycle structure; it is stated here before any run. A "no-reload
arm" (cycles without a reload, so the previous cycle's cache state persists) would put HOT_TRIM at
position 1, but that conflates the cycle state with the previous cycle's history. That arm needs its
own protocol and a separate owner word; it is not part of R5.

## What changes from R4 to R5

| parameter | R4 | R5 |
|---|---|---|
| gate load threshold | < 20.00 | < 5.00 |
| gate wait limit | 900 s (15 min) | 1800 s (30 min) |
| gate timeout action | abort whole run | abort cycle only (run continues) |
| LOAD_HIGH flag threshold | 20.00 | 10.00 |
| LOAD_QUIET verdict | (not defined) | all 36 primary sends < 5.00 |
| abort file | absent if none | absent if none; present on any cycle abort |
| 3 consecutive aborts | — | LOAD_UNSTABLE, run stops |

Cycle structure (reload, f1, b1, a, f2, b2), contrasts (K1, K2, K3), statistical rule (sign test,
p ≤ 0.0167, Bonferroni/3), request files, endpoint, model, and artifact set are identical to R4.

## Cross-R4-R5 comparison rule (post-run, descriptive)

After R5 completes, each contrast verdict is compared with R4's:
- CONSISTENT: same direction (both FASTER, both SLOWER, both NOT_SEPARATED)
- INCONSISTENT: different directions
- UNDECIDED: either run returned NOT_ENOUGH or did not complete

CONSISTENT on K1 means the K1 FASTER direction was not driven by the load rise in R4. INCONSISTENT
means load is a live candidate explanation. This comparison is descriptive; it is not a formal test,
and the two runs (different days, different conditions) cannot be pooled.

## To freeze and run

1. Commit this folder (protocol.txt and README.md) with no changes to protocol.txt.
2. Run `shasum -a 256 protocol.txt` from this folder; save the output as `protocol_sha256.txt` and
   commit it in the same commit, or a commit immediately after. That commit is the freeze point.
3. Owner word for shakedown: "APPROVED: R5_SHAKEDOWN_CYCLE."
4. Shakedown launch (from this folder):
   `caffeinate -i zsh <(sed -n '/^# RUNNER_BEGIN/,/^# RUNNER_END/p' protocol.txt) 1 shakedown`
5. Owner word for full run after CLEAN shakedown: "APPROVED: R5_FULL_RUN."
6. Full run launch (from this folder):
   `caffeinate -i zsh <(sed -n '/^# RUNNER_BEGIN/,/^# RUNNER_END/p' protocol.txt) 12 run`

Preflight checklist (section 7 of protocol.txt) must pass before each launch. No run is ever
repeated without a new owner word and a new stamp if protocol.txt changes.

## Not inferred

No cache saving, no TTFT comparison, no pooling of classes, `server_cache_hit` unchanged,
MEASURED_SAVINGS = NOT_MEASURED, IDLE_CONTROL held, no P2, E2 and E4 not approved. This holds
whatever the R5 verdicts.

## Open items

- **Freeze.** DONE: sha256 `8f7cf1ddff20b6270c35a6d48f76af077603e1ffef5a1090789bfbf821a50eeb`, stamped 2026-11-07T15:41Z.
- **Shakedown.** Held: needs owner word after freeze.
- **Full run.** Held: needs owner word after CLEAN shakedown.
- **Analysis spec.** After the run: encode run data as constants, protocol sections 2, 4, 5 as
  functions, tests that reproduce every figure (following the R4 pattern,
  `specs/t27os/cost_cache_r4_2026_11_07.t27`). The design spec
  `specs/t27os/cost_cache_r5_design_2026_11_07.t27` is already written (5/5 design tests).
- **Order confound.** Inherent; a no-reload arm needs its own protocol and owner word.
