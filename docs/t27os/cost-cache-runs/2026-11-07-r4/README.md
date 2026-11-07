# R4 freeze package (2026-11-07)

Refs #12951. Owner scope: "APPROVED: R4_SHAKEDOWN_CYCLE." (2026-11-07): freeze, preflight, ONE shakedown
cycle that is not part of the analysis, then a report; the full 12-cycle run needs a separate word.
Docs only. No spec, adapter, test, CI or host change, nothing pushed.

Status: **R4 v2 FROZEN (stamped), shakedown CLEAN (21:11:59 to 21:12:51 local), full run COMPLETE (21:18:19 to
21:32:59 local, "APPROVED: R4_FULL_RUN."): 12 of 12 cycles, 0 aborts, 0 unexpected restore lines. Contrasts
K1 FASTER, K2 FASTER, K3 SLOWER (TTFT direction only). MEASURED_SAVINGS = NOT_MEASURED.**
Run record: [`RUN_REPORT.md`](RUN_REPORT.md), files in [`run/`](run/).
Shakedown record: [`SHAKEDOWN.md`](SHAKEDOWN.md), files in [`shakedown/`](shakedown/). The rules are in
[`protocol.txt`](protocol.txt) and are not repeated here. The stamp is
[`protocol_sha256.txt`](protocol_sha256.txt): line 1 is `shasum -a 256 protocol.txt`, line 2 the stamp time.

| field | value |
|---|---|
| protocol sha256 (v2) | `4b53bf4e6f900690af75f096cd22aff3d51a70137b1ba365862a461902437db3` |
| stamped | 2026-11-07T14:04:45Z (21:04:45 local, UTC+7) |
| v1 candidate (superseded, never run) | `26224f74b497506598844f0f489789733260ea01ac8b7312a8c0ad4561375ae5`, commit `e020721f31` |

Any edit to `protocol.txt` changes the hash and needs a new stamp (and a new owner word if it is after the
first send of a counted run).

## What changed from v1 to v2 (all in `protocol.txt`)

- Section 12 (new): the shakedown cycle. One cycle (g, u, l, f1, b1, a, f2, b2), **never counted** in the 12,
  checks S1 to S6 for CLEAN, NEEDS_FIX rule (stop, diagnose, fix, re-freeze, failed folder renamed and kept).
- Section 6: the runner takes two arguments, `1 shakedown` or `12 run`, anything else aborts before
  anything is touched; folder `shakedown/` or `run/`; the full run refuses unless `shakedown/steps.txt` holds
  RUN_COMPLETE and `shakedown/stamp.txt` carries the current hash; launched from the folder that holds the
  protocol (short command); `for ((...))` loop; stamp copied into the run folder.
- Section 4: the sign-test threshold is a **conservative gate**, not proof of absence (owner note 1).
- Section 5: a sharp load change inside a cycle is a recorded confound (LOAD_JUMP, descriptive), not an
  abort and not an exclusion (owner note 2).
- Section 2: a b1 line such as 2/768 is UNEXPECTED_RESTORE, the pair is invalid for the COLD contrasts, the
  cycle continues (owner note 3).
- Sections 7, 8, 10: preflight P1, P5, P7, P8, the "no continuation" rule and the artifact list follow the
  two modes. The runner has never run as a whole: that is the reason for the shakedown (owner note 4).

## What the run is (unchanged)

12 cycles. Each cycle: reload our model (unload, load: fresh hot slot, fresh temporary disk store),
flush 1, **cold B**, **A**, flush 2, **B (disk)**. 60 sends, 12 reloads of `qwen/qwen3-4b-thinking-2507`
only. TTFT is the primary metric (`stats.time_to_first_token`, seconds in the reply, converted to ms);
total latency is secondary. Load (1/5/15 min) is recorded before every send.

| position | request | expected restore line | class |
|---|---|---|---|
| f1 | flush | 0/22 (LIKELY) | note only |
| b1 | B | 0/770 or 1/769 | COLD |
| a | A | 770/0 | HOT_TRIM |
| f2 | flush | 1/21 | note only |
| b2 | B | 768/2 | DISK |

Contrasts, paired inside the cycle, never pooled across classes: K1 a vs b1, K2 b2 vs b1, K3 b2 vs a.
The 102-of-144 rule is dropped: exact two-sided sign test per contrast, p <= 0.0167, 11 or 12 of 12 with a
median of the same sign; fewer than 10 usable pairs is NOT_ENOUGH.

## Launch forms (from this folder; the runner is hashed text, no script file)

    caffeinate -i zsh <(sed -n '/^# RUNNER_BEGIN/,/^# RUNNER_END/p' protocol.txt) 1 shakedown
    caffeinate -i zsh <(sed -n '/^# RUNNER_BEGIN/,/^# RUNNER_END/p' protocol.txt) 12 run

The first ran once (shakedown, CLEAN). The second ran once (full run, complete); it is not to be repeated
without a new owner word, and the `run/` folder is never overwritten.

## Tested before the stamp (nothing sent, flushed or reloaded)

- `caffeinate -i zsh -n` on the runner text with the launch arguments: rc 0 (the process substitution
  survives caffeinate). ASCII check: clean.
- The argument guard in isolation: `1 shakedown` and `12 run` pass; `3 run`, `12 shakedown`, `1 run`, `12`
  are refused. The full-run guard in isolation: with no `shakedown/` folder it stays closed.
- Not executed: `send`, `lms unload`, `lms load`. The runner as a whole has never run.

## Not inferred

No cache saving, no TTFT comparison, no HOT_TRIM or DISK pooling, `server_cache_hit` unchanged,
MEASURED_SAVINGS = NOT_MEASURED, IDLE_CONTROL held, no P2, E2 and E4 not approved.

## Open items (requests, defaults stand)

- **Launch form.** No runner as a t27 spec or a t27b/T27 OS step exists yet (L7, only-t27): missing
  capability, reported rather than worked around.
- **Analysis spec.** `specs/t27os/cost_cache_r4_2026_11_07.t27` (owner word `R4_COMPLETE:
  ACCEPTED_AS_MEASUREMENT`) is written: protocol sections 2, 4 and 5 as functions, the run data as
  constants, 9 tests that recompute every figure of `RUN_REPORT.md`. It parses whole (26 constants, 37
  functions, 9 tests) and its data were compared with `run/`. **Owner run of `t27c test-report` on it
  (2026-11-07): 9 of 9 pass, 126 runtime asserts, 0 vacuous.** The hand tally of `RUN_REPORT.md` is now
  reproduced by the spec (K1 FASTER, K2 FASTER, K3 SLOWER, TTFT direction only). MEASURED_SAVINGS stays
  NOT_MEASURED: a TTFT direction in a fixed order is not a saving, and a savings statement needs the owner's
  separate word.
- **Fixed order.** a follows b1 and b2 follows a, so position and restore form cannot be separated; no
  control arm is included. The full run did not change this.
- **Load.** The host load rose during the full run (1-min 9.94 to 24.40 before sends); b1 TTFT drifts up with
  it. A repeat under a quiet host, or a control arm, would need the owner's word.
- **Analysis and any savings statement.** Held: a separate analysis and an owner word are needed before any
  sentence about a saving; until then MEASURED_SAVINGS = NOT_MEASURED.
