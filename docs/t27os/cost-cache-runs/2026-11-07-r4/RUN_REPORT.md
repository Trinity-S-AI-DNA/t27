# R4 full run report (2026-11-07)

Refs #12951. Owner scope: "APPROVED: R4_FULL_RUN." (2026-11-07), after a CLEAN shakedown
([SHAKEDOWN.md](SHAKEDOWN.md)). Twelve cycles from the frozen text (sha256
`4b53bf4e6f900690af75f096cd22aff3d51a70137b1ba365862a461902437db3`, unchanged), analysed only after the 60th
send returned (protocol section 4). No spec, adapter, test, CI or host change, nothing pushed.

**Direction only, not a saving, not a cost, not a cause.** MEASURED_SAVINGS stays NOT_MEASURED until the owner
says otherwise. IDLE_CONTROL, P2, E2, E4 held.

## Run

| field | value |
|---|---|
| launch | `caffeinate -i zsh <(sed -n '/^# RUNNER_BEGIN/,/^# RUNNER_END/p' protocol.txt) 12 run`, from this folder |
| START / RUN_COMPLETE | 21:18:19 / 21:32:59 local (UTC+7), 14 min 40 s |
| cycles completed | 12 of 12 (every cycle: reload, f1, b1, a, f2, b2) |
| sends | 60, all HTTP 200, 60 replies carry `stats.time_to_first_token` |
| aborts | 0 (`abort.txt` absent) |
| unexpected restore lines | 0 |
| invalid pairs | 0 (12 valid pairs for each of K1, K2, K3) |
| log slices | each of the 60 holds exactly one POST and one restore line, no foreign request |
| gate | 1 gate wait of 5 s (cycle 4, load 19.55), 0 s otherwise; free disk 86.8 to 85.7 million KiB (about 82 GiB) |
| reloads | 12 unloads and 12 loads of `qwen/qwen3-4b-thinking-2507`, "loaded successfully" in 7.51 to 9.50 s |
| max gap between sends inside a cycle | 0.271 s (limit 0.5 s) |
| log rotation | once, inside send c7_b2 (`2026-11-07.18.log` to `.19.log`); the slice spans both files and holds one POST and one restore line |

## Restore classes (60 of 60 as expected)

f1 0/22 in 12 of 12; b1 1/769 (COLD) in 12 of 12; a 770/0 (HOT_TRIM) in 12 of 12; f2 1/21 in 12 of 12;
b2 768/2 (DISK) in 12 of 12. The 0/770 form of b1 did not occur in this run.

## Contrasts (TTFT, ms; d = X minus Y inside a cycle; exact two-sided sign test; gate p <= 0.0167)

| contrast | n_eff | sign | p | median d | min d | max d | verdict |
|---|---|---|---|---|---|---|---|
| K1 a (HOT_TRIM) vs b1 (COLD) | 12 | 12 of 12 below | 0.00049 | -5088.5 | -6059 | -2875 | FASTER (a below b1) |
| K2 b2 (DISK) vs b1 (COLD) | 12 | 12 of 12 below | 0.00049 | -4782.5 | -5779 | -2411 | FASTER (b2 below b1) |
| K3 b2 (DISK) vs a (HOT_TRIM) | 12 | 11 of 12 above | 0.0063 | +292.5 | -5 | +487 | SLOWER (b2 above a) |

Every d_c, sorted:

    K1: -6059 -5681 -5609 -5587 -5232 -5102 -5075 -4554 -3765 -2898 -2884 -2875
    K2: -5779 -5614 -5440 -5300 -4944 -4787 -4778 -4257 -3458 -2643 -2562 -2411
    K3:    -5   232   241   280   287   288   297   297   307   315   322   487

K3's one non-positive pair is cycle 9 (b2 68 ms, a 73 ms, d = -5). It is kept; no pair is dropped.

Per cycle TTFT in ms (a, b1, b2): c1 47 2931 369; c2 62 2937 294; c3 49 3814 356; c4 64 4618 361; c5 51 2949 538;
c6 6 5108 321; c7 73 5305 361; c8 94 5681 381; c9 73 5682 68; c10 105 5786 346; c11 68 6127 348; c12 57 5132 354.
The 144-pair counts (descriptive, comparability only): K1 a below b1 144 of 144; K2 b2 below b1 144 of 144;
K3 b2 above a 139 of 144 (1 tie, 4 below).

## Load (recorded before every send; a covariate)

| class | mean 1-min load before the send | values |
|---|---|---|
| b1 | 16.69 | 12.35 12.00 24.40 23.37 17.57 14.92 17.46 11.90 13.02 19.37 17.49 16.44 |
| a | 15.72 | 12.96 10.93 20.97 20.03 15.04 16.14 15.55 16.20 13.55 16.35 18.04 12.92 |
| b2 | 15.41 | 11.90 13.84 20.73 21.83 14.85 15.70 13.02 14.83 15.13 14.43 17.88 10.83 |

Range 9.94 to 24.40; 9 of 60 sends at 20 or above (no abort: the gate looks at the load before the unload only).
The class means differ by 1.28 (limit 5), so **not LOAD_UNBALANCED**. One LOAD_JUMP (descriptive): c3_b1,
15.30 to 24.40 (+9.10) between f1 and b1 of cycle 3. The host load was far above the 6 to 9 of an idle host
and rose during the run; the cause was not tested.

## Secondary, no verdict

- Completion tokens are fixed per position in all 12 cycles: b1 482, a 380, b2 492, flushes 255 (cap, 24 of 24
  stop at `maxPredictedTokensReached`); b1, a, b2 stop at `eosFound` (36 of 36). The answer carries
  `CC_SAVE_LATENCY` in 12 of 12 for each of b1, a, b2.
- Generation time, same token counts: b1 9.42 to 18.74 s, a 7.45 to 15.94 s, b2 9.74 to 20.42 s; the shakedown
  read 7.6 to 9.4 s. Generation slowed about 2x with the same tokens while the load rose; cause not tested.
- Total latency (curl `time_total`): b1 12.38 to 24.47 s, a 7.52 to 16.02 s, b2 10.15 to 20.79 s.
- b1 TTFT rises along the run (2931 ms in cycle 1, 6127 ms in cycle 11) while the load rises; a and b2 do not
  show that drift. Order in time and load cannot be separated here; not analysed.

## What this does and does not say

- It says: in this fixed order (b1, then a, then f2, then b2) on this host, the restored forms' TTFT was below
  the cold form's in 12 of 12 cycles (K1, K2), and the disk-restored B was above the hot-trim A in 11 of 12 (K3).
- Not said: no saving, no cost, no cause, no size of effect for another host or load. The order is fixed (a
  follows b1, b2 follows a), so position and restore form cannot be separated, and no control arm was run. The
  load was high and moving. HOT_TRIM and DISK were never pooled. One pair is never read.
- `server_cache_hit` unchanged, the cache stays spec-only (no host calls it), MEASURED_SAVINGS = NOT_MEASURED.

## How the numbers were made

Restore lines: the log lines between the `pre.txt` and `post.txt` positions of each send (`restore.txt`).
TTFT: `1000 * stats.time_to_first_token` of each reply (`ttft.txt`). Differences and the load flags by shell
integer arithmetic on those files (`pairs.txt`, `load1.txt`). The tally above is by hand from the sorted
lists, which anyone can re-check without a tool.

The analysis spec `specs/t27os/cost_cache_r4_2026_11_07.t27` now exists (owner word
`R4_COMPLETE: ACCEPTED_AS_MEASUREMENT`). It carries the 60 restore lines, the 36 TTFT values and the 60
load readings of `run/` as constants, the rule of protocol sections 2, 4 and 5 as functions (class,
valid pair, d, n_eff, exact two-sided sign test with the integer gate `2*tail*10000 <= 167*2^n`, median,
decision, LOAD_JUMP, LOAD_UNBALANCED) and 9 tests that assert the figures of this report, with negative
controls (10 of 12 fails the gate, a median of the wrong sign is NOT_SEPARATED, fewer than 10 pairs is
NOT_ENOUGH, a 2/768 line is UNEXPECTED). Status: `t27c parse` reads the whole file (26 constants, 37
functions, 9 tests); the embedded TTFT arrays equal `pairs.txt`, the class load sums equal 20029, 18868
and 18497 from `load1.txt`, and the expected p values, medians and gate results were recomputed by hand.
I could not run the tests (the Mac rule denies `t27c test-report`, and the lab script the hook names does
not exist). **The owner ran `t27c test-report specs/t27os/cost_cache_r4_2026_11_07.t27` (2026-11-07): 9 of 9
pass, 0 fail, 126 runtime asserts (63, 8, 16, 10, 6, 6, 7, 3, 7 per test), 0 vacuous passes.** The tally
above is therefore reproduced by the spec: K1 12 of 12 below, p 0.00049, median -5088.5 ms; K2 12 of 12
below, p 0.00049, median -4782.5 ms; K3 11 of 12 above, p 0.0063, median +292.5 ms; 144-pair counts 144,
144 and 139/1/4; load 9.94 to 24.40, 9 sends at 20 or above, one LOAD_JUMP, not LOAD_UNBALANCED. This
reproduces the numbers, not a reading of them: the verdicts stay TTFT directions in a fixed order on a
loaded host, MEASURED_SAVINGS = NOT_MEASURED, and any savings sentence needs the owner's separate word.

## State now

Both models IDLE; our model is loaded (last request b2 of cycle 12); host load 13.24 13.38 12.37.
Nothing pushed.

## Files (`run/`)

`stamp.txt`, `gate.txt`, `pre.txt`, `post.txt`, `curl.txt`, `timing.txt`, `steps.txt`, `ps.txt`, `lms.txt`,
60 `c*_reply.json`, and the derived `restore.txt`, `ttft.txt`, `pairs.txt`, `load1.txt`. `lms.txt` had the
spinner output stripped (48 lines kept); the raw file was 99868 bytes, sha256
`a9d3317d36673870dc411aaefd26602ea16d422190b892f172aa4d1690aa95d1`.
