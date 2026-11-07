# R4 freeze package (2026-11-07)

Refs #12951. Owner scope: "APPROVED: PREPARE_R4_FOR_FREEZE." Docs only. Nothing was sent, flushed or
reloaded to prepare this. No spec, adapter, test, CI or host change, nothing pushed.

Status: **FREEZE CANDIDATE v1, not frozen, not run.** The rules are in [`protocol.txt`](protocol.txt)
and are not repeated here. They freeze when `protocol.txt` is hashed and the hash is stamped in
`protocol_sha256.txt` before the first send, on the owner's separate execute word.

Candidate hash (sha256 of `protocol.txt` as committed with this README):
`26224f74b497506598844f0f489789733260ea01ac8b7312a8c0ad4561375ae5`. Any edit changes it.

## What the run is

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

## The 102-of-144 rule: dropped, replaced

It does not carry over. It counted 144 all-vs-all pairs from 12 against 12 independent arms; here the
data are 12 pairs per contrast, one per cycle, and the 144 pairs are not independent. R4 uses an exact
two-sided sign test per contrast with p <= 0.0167 (0.05 over 3 contrasts): 11 or 12 of 12 (10 of 12 is
not enough, p = 0.0386), plus a median of the same sign; fewer than 10 usable pairs is NOT_ENOUGH. The
144-pair count is kept as a descriptive secondary only.

## Freeze package

| field | value |
|---|---|
| frozen protocol version | R4 v1 (candidate), hash above, stamp not yet written |
| 12-cycle sequence | g, u, l, f1, b1, a, f2, b2 per cycle, c1..c12, protocol.txt section 1 |
| exact commands | protocol.txt section 6 (the runner text, hashed with the protocol; launched through `caffeinate -i zsh <(sed ...)`, no script file) |
| preflight | P1..P8, protocol.txt section 7; as-prepared baseline below |
| load threshold and recording | gate: 1-min load < 20, poll 5 s, cap 900 s, before the unload only; load recorded before every send in `pre.txt` and `gate.txt`; disk > 20 GiB |
| abort, retry, interruption | no retry, stop at once, interrupted cycle takes no part, < 10 complete cycles = INCOMPLETE and NOT_ENOUGH, no continuation in this protocol; section 8 |
| expected restore-line forms | table above, section 2 |
| primary / secondary metric | TTFT ms / total latency ms (curl time_total) |
| pair classification | COLD, HOT_TRIM, DISK, UNEXPECTED, by the observed restore line |
| no pooling | HOT_TRIM and DISK never pooled; A-like and B-like never pooled |
| statistical rule | section 4 |
| expected artifacts | section 10 |

## As-prepared baseline (read-only, 2026-11-07 about 20:54 local, UTC+7)

- `lms ps`: `qwen/qwen3-4b-thinking-2507` (ours) and `qwen/qwen3-4b-2507` (other actor) both IDLE,
  context 8192, parallel 4.
- Newest log `2026-11-07.17.log`: 12659 lines, **24 POST, 24 "Prompt cache restore"**, the same counts
  as at the E1 send. The lines added since (about 55) are `lms ps` calls and the 30 s
  `GET /api/v1/models` poll of some client; no POST, no completion. Our model was not touched.
- Host load 1/5/15: 6.43 7.58 7.43. Free disk 83 to 84 GiB.
- Not checked at preparation and checked again at preflight: the instant before the launch.

## What was and was not tested while preparing

- `zsh -n` on the runner text: rc 0 (parses, executes nothing). ASCII check: clean.
- Piecewise read-only probes of the plumbing: the load parse (one bug found and fixed: a nested
  expansion did not strip the 5-minute and 15-minute fields), the gate comparison, the free-disk parse,
  the newest-log lookup and the pre-send record line.
- **Not executed:** `send` (it would send), `lms unload` and `lms load` (they would reload). The
  runner as a whole has never run; its first run is the real one. The risk is plumbing, not analysis.

## Open items (requests, defaults stand)

- **Launch form.** The runner is not a committed script (L7, only-t27). It is launched from the hashed
  protocol text with process substitution. A runner as a t27 spec or a t27b/T27 OS step does not exist
  yet: missing capability, reported rather than worked around.
- **Analysis spec.** `specs/t27os/cost_cache_r4_2026_11_07.t27`, encoding protocol section 4, is not
  written (spec changes were outside this scope). Until it exists the counts are tallied by hand.
- **Fixed order.** a follows b1 and b2 follows a, so position and restore form cannot be separated; no
  control arm is included. A control arm is a design change and needs a new freeze.

## Not inferred

No cache saving, no TTFT comparison, no HOT_TRIM or DISK pooling, `server_cache_hit` unchanged,
MEASURED_SAVINGS = NOT_MEASURED, IDLE_CONTROL held, no P2, E2 and E4 not approved.
