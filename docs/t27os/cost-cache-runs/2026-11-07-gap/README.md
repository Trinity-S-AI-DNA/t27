# LM Studio post-flush gap A/B, 2026-11-07

The idle A/B ([`../2026-11-07-idle/`](../2026-11-07-idle/README.md)) found no idle effect on B, the
send right after a flush, and left one reading untested. In the classify run
([`../2026-11-07-classify/`](../2026-11-07-classify/README.md)) B followed the flush after about
5-7 s and took 1448-1755 ms. In the anomaly run
([`../2026-11-07-anomaly/`](../2026-11-07-anomaly/README.md)) and the idle run B followed the flush
within about 1 s and took 237-868 ms. This folder holds the A/B that varied that one thing: the gap
between the end of the flush and the start of B.

The spec is `specs/t27os/cost_cache_lms_gap_2026_11_07.t27`.
- It passes 11/11 tests.
- Negative control: three asserts were given a wrong value in a copy (pairs 28 became 29, the lowest
  B load 11179 became 11180, the hit count 26 became 27). The copy failed 3 of 11, in the three tests
  that hold those values. The copy was deleted.
- Its seal is `.trinity/seals/t27os_T27osCostCacheLmsGap20261107.json`.

The request-validity guard it relies on is section 7 of `specs/t27os/cost_cache_adapters.t27`. The
arm and verdict helpers are the idle spec's.

## Protocol

- **Model.** `qwen/qwen3-4b-thinking-2507`. It stayed loaded, beside `qwen/qwen3-4b-2507`, which
  another actor manages.
- **Files.** `request.json` and `warmup.json` are the anomaly run's files, byte for byte (sha256s in
  `hashes_requests.txt`: `5947416f...` and `19fdc022...`). max_tokens 4096 and 256, temperature 0,
  seed 27, no stream.
- **Thirteen repetitions, r0 to r12, each of three sends, back to back (39 sends):**

  | step | sends | what it is |
  |---|---|---|
  | flush | `warmup.json` | another prompt, 23 tokens. No idle before it |
  | gap | `sleep 6` | only in odd reps (r1, r3, r5, r7, r9, r11), after the flush |
  | B | `request.json` | the classify "cold" |
  | A | `request.json`, right after B | the classify "warm" |

  - **Gap arm:** r1, r3, r5, r7, r9, r11. The gap realized between the end of the flush and B's
    pre-send time was 6, 6, 6, 7, 6, 7 s (`pre.txt`, 1 s resolution).
  - **No-gap arm:** r2, r4, r6, r8, r10, r12. Realized gap 0.
  - **r0** primes the model and is left out of both arms.
- **Each send.**
  `curl -s -H 'Content-Type: application/json' -o rN_STEP_reply.json -w '%{http_code} %{time_starttransfer} %{time_total}' --data-binary @FILE http://127.0.0.1:1234/api/v0/chat/completions`.
- **Before each send.** The time, the server log file and line count, and `uptime`'s load averages go
  to `pre.txt`. After each repetition `/api/v0/models` goes to `models_after_rN.json`.
- **Server log.** `~/.lmstudio/server-logs/2026-11/2026-11-07.{3,4}.log`, local time UTC+7. The lines
  of the window are copied to `log_lines_filtered.txt` (117 lines) and the run, restore and store
  lines to `server_log_cache_lines.txt` (95 lines). No token-stream text is kept.

## Validity, checked before any metric was read

| criterion | result | where |
|---|---|---|
| every chat send HTTP 200 | 39 of 39 | `curl.txt` |
| each send arrived in the server log | 39 `POST /api/v0/chat/completions` lines, 39 `Running chat completion` lines of this model, 39 `Prompt cache restore` lines | `log_lines_filtered.txt` |
| log order per send | POST, then run line, then restore line, each after the send's own pre-send position and before the next send's: 39 of 39 | `log_order_check.txt` |
| both models stayed loaded | `models_after_r0..r12.json`: both loaded each time. 0 load or unload lines | same |
| host load and log position recorded before each send | 39 rows | `pre.txt` |
| no foreign model request in the window | 0 chat lines of another model. 51 `GET /api/v1/models` reads from another client, no chat; 13 `GET /api/v0/models` reads are this runner's; 0 reads found a model not loaded | `log_lines_filtered.txt` |
| one protocol for all reps | one loop, the same two files | `curl.txt`, `hashes_requests.txt` |

- **The log rotation.** The server log rotated from `.3.log` to `.4.log` once, at 15:35:36, during
  r3 A's token stream (send 11). Its POST, run and restore lines are all in `.3.log`, after its
  pre-send position (line 13455); r4's flush starts in `.4.log` at line 199. So r3 A is **valid**.
  - The positions are recorded as `file:line`. The rule: a send is invalid alone if its POST, run
    line or restore line is missing or out of order; the run is not.
  - The spec test `every_send_is_attributable_and_r3_a_is_valid_across_the_rotation` checks all 39
    triples and three misordered ones.
- **The cache store.** It reported 17 times in the window, the same each time: 6 records, 216.0 of
  1152.0 MiB, 0.0 MiB evicted. Eviction is ruled out for this window.

## Confounds, kept as such

- **The arms alternate** (odd reps gap, even reps no gap). The gap arm is mixed with any drift over
  the 21 minutes. The run was not counterbalanced.
- **Host load was heavy and moved**, from 98 to 196 at the sends of r1-r12. Every B load here
  (111.79-193.32) is above the highest B load of the idle run (103.92). Load was not controlled.
- **A read-only scan of the server log ran on the host at about 15:35-15:37.** By the pre-send times
  in `pre.txt` that is the end of r3 and r4 (flush, B, A); the note made during the run named r2 and
  r3. Its cost was not measured. It reads a file and sends nothing to the model, but it is a
  perturbation of an already loaded host.
- **The gap has a 1 s resolution.** Two gap reps realized 7 s, four realized 6 s.
- **The flush is a placebo step.** It comes before the gap in its own rep, so the gap label cannot
  have acted on it there. A flush that differs between arms would point at the arm layout.
- **The other loaded model** is managed by another actor.

## Results

TTFT and generation time come from the reply's `stats`, in ms. Curl total is `time_total` in ms,
rounded down. Load is the 1-minute average just before the send. Log is the line of the send's POST
as `file:line`. Server cache is the restore line's HIT or MISS.

| rep | step | arm | restored / computed | server cache | TTFT ms | generation ms | curl total ms | load | log |
|---|---|---|---|---|---|---|---|---|---|
| 0 | flush | prime | 1/21 | MISS | 17393 | 8873 | 26691 | 65.38 | 3:8255 |
| 0 | B | prime | 768/2 | HIT | 634 | 20178 | 21156 | 72.98 | 3:8552 |
| 0 | A | prime | 770/0 | HIT | 115 | 26865 | 27292 | 76.39 | 3:9105 |
| 1 | flush | gap6 | 1/21 | MISS | 2096 | 11354 | 13890 | 98.10 | 3:9707 |
| 1 | B | gap6 | 768/2 | HIT | 2111 | 19549 | 21762 | 120.23 | 3:10002 |
| 1 | A | gap6 | 770/0 | HIT | 235 | 31914 | 32442 | 116.08 | 3:10555 |
| 2 | flush | nogap | 1/21 | MISS | 510 | 20831 | 21475 | 156.16 | 3:11155 |
| 2 | B | nogap | 768/2 | HIT | 1118 | 37600 | 38917 | 164.05 | 3:11450 |
| 2 | A | nogap | 770/0 | HIT | 138 | 45256 | 45744 | 185.67 | 3:12003 |
| 3 | flush | gap6 | 1/21 | MISS | 725 | 24951 | 26045 | 196.24 | 3:12604 |
| 3 | B | gap6 | 768/2 | HIT | 2806 | 51201 | 54413 | 193.32 | 3:12900 |
| 3 | A | gap6 | 770/0 | HIT | 302 | 50998 | 51616 | 140.92 | 3:13456 |
| 4 | flush | nogap | 1/21 | MISS | 464 | 21377 | 22047 | 173.99 | 4:200 |
| 4 | B | nogap | 768/2 | HIT | 1352 | 32916 | 34639 | 181.76 | 4:493 |
| 4 | A | nogap | 770/0 | HIT | 295 | 38494 | 39290 | 171.13 | 4:1048 |
| 5 | flush | gap6 | 1/21 | MISS | 676 | 16381 | 17197 | 147.84 | 4:1650 |
| 5 | B | gap6 | 768/2 | HIT | 2538 | 32502 | 35299 | 138.63 | 4:1947 |
| 5 | A | gap6 | 770/0 | HIT | 225 | 32133 | 32705 | 141.04 | 4:2502 |
| 6 | flush | nogap | 1/21 | MISS | 510 | 17212 | 17915 | 134.25 | 4:3105 |
| 6 | B | nogap | 768/2 | HIT | 2285 | 31125 | 33631 | 145.06 | 4:3399 |
| 6 | A | nogap | 770/0 | HIT | 160 | 34905 | 35497 | 159.52 | 4:3956 |
| 7 | flush | gap6 | 1/21 | MISS | 1194 | 33003 | 34506 | 152.33 | 4:4557 |
| 7 | B | gap6 | 768/2 | HIT | 3493 | 35691 | 39478 | 122.37 | 4:4853 |
| 7 | A | gap6 | 770/0 | HIT | 182 | 30291 | 30745 | 139.93 | 4:5407 |
| 8 | flush | nogap | 1/21 | MISS | 545 | 14671 | 15301 | 129.79 | 4:6007 |
| 8 | B | nogap | 768/2 | HIT | 801 | 29734 | 30805 | 126.87 | 4:6300 |
| 8 | A | nogap | 770/0 | HIT | 162 | 38708 | 39132 | 129.52 | 4:6853 |
| 9 | flush | gap6 | 1/21 | MISS | 252 | 17807 | 18418 | 141.06 | 4:7455 |
| 9 | B | gap6 | 768/2 | HIT | 2476 | 33271 | 36152 | 136.10 | 4:7748 |
| 9 | A | gap6 | 770/0 | HIT | 140 | 44757 | 45106 | 142.62 | 4:8303 |
| 10 | flush | nogap | 1/21 | MISS | 845 | 20586 | 21618 | 125.90 | 4:8904 |
| 10 | B | nogap | 768/2 | HIT | 638 | 33100 | 33960 | 111.79 | 4:9198 |
| 10 | A | nogap | 770/0 | HIT | 561 | 31064 | 32024 | 117.27 | 4:9752 |
| 11 | flush | gap6 | 1/21 | MISS | 326 | 16014 | 16582 | 132.54 | 4:10352 |
| 11 | B | gap6 | 768/2 | HIT | 1903 | 38381 | 40767 | 131.35 | 4:10647 |
| 11 | A | gap6 | 770/0 | HIT | 310 | 36066 | 36674 | 162.91 | 4:11200 |
| 12 | flush | nogap | 1/21 | MISS | 467 | 16529 | 17398 | 184.10 | 4:11801 |
| 12 | B | nogap | 768/2 | HIT | 3814 | 29754 | 34921 | 184.65 | 4:12093 |
| 12 | A | nogap | 770/0 | HIT | 181 | 28241 | 28672 | 153.19 | 4:12646 |

`run_records.csv` has one row per send (39 rows) with the reply id, the log file, lines and time, the
usage, the stop reason, the answer check, the request sha256 and the realized gap.

### The comparison, r0 excluded

| step | gap arm (r1, r3, r5, r7, r9, r11), ms | no-gap arm (r2, r4, r6, r8, r10, r12), ms | arms |
|---|---|---|---|
| B | 2111, 2806, 2538, 3493, 2476, 1903 (range 1903-3493, mean 2554, median 2507) | 1118, 1352, 2285, 801, 638, 3814 (range 638-3814, mean 1668, median 1235) | **overlap**: no-gap r6 (2285) and r12 (3814) are as slow as the gap arm. The gap arm is slower in 28 of 36 pairs |
| flush | 2096, 725, 676, 1194, 252, 326 (mean 878) | 510, 464, 510, 545, 845, 467 (mean 556) | overlap (252-2096 against 464-845) |
| A | 235, 302, 225, 182, 140, 310 (mean 232) | 138, 295, 160, 162, 561, 181 (mean 249) | overlap |

- **The pre-set rule** (every gap B above every no-gap B) is not met: the gap arm's minimum, 1903
  ms, is below the no-gap arm's maximum, 3814 ms. The spec's `id_verdict` returns NONE for B.
- **Central tendency and pairs point one way.** The gap arm is slower in the median, the mean and 28
  of 36 pairs. No significance test was set beforehand, so none is claimed. With 6 reps per arm, an
  alternating layout and a drifting host, this is a lean, not an effect.

### What the replies say

- **Usage.** Every flush reply reports 23 prompt / 255 completion tokens and stops at max_tokens.
  Every B and A reply reports 771 / 492 (485 reasoning) and stops at end of sequence.
- **Answer and trace.** All 26 task replies carry the same answer, `CC_SAVE_LATENCY` (check pass),
  content sha256 `eb2782ff...`, and the one reasoning trace `9848d41c...` the classify, anomaly and
  idle runs produced. All 13 flush replies share content `01ba4719...`. So neither the gap nor the
  restored cache changed the decode. Full hashes are in `hashes_replies.txt`.
- **Cache field.** No reply reports a cache field, so the cache evidence comes from the server log
  only: MEDIUM confidence, adjacent line per send. The restore was identical in all 13 reps: flush
  1 / 21 (MISS), B 768 / 2 (HIT), A 770 / 0 (HIT). That is 26 HIT lines of 39, an observation of one
  prompt on one host, not a rate.

## What is shown

- **Direction is not established.** The gap arm's B was slower in the median (2507 against 1235 ms),
  the mean (2554 against 1668) and 28 of 36 pairs, but the ranges overlap (1903-3493 against
  638-3814) and the slowest B of all is a no-gap one (r12, 3814 ms, load 184.65).
- **Magnitude is not reproduced.** No B of the 12 measured reps fell in 1400-1800 ms. The gap arm
  lies wholly above that band (minimum 1903), and the no-gap arm does not stay in the hundreds of
  ms: 4 of 6 are above the idle run's maximum (868 ms).
- **A cache miss does not explain a slow B.** Every B had the same 768 / 2 restore, HIT, and nothing
  was evicted. A B of 3814 ms and a B of 638 ms restored the same 768 tokens.
- **Host load does not explain the direction.**
  - The gap arm ran on the less loaded host (mean B load 140.33 against 152.36) and was slower.
  - Inside the no-gap arm the busiest host (r12) had the slowest B and the least busy (r10) the
    fastest, but r6 (load 145.06, 2285 ms) was slower than r4 (181.76, 1352 ms) and r2 (164.05,
    1118 ms). In the gap arm the slowest B (r7, 3493 ms) came at load 122.37, below r3's 193.32
    (2806 ms).
  - The classify B was slow at a load of 44-52, so load alone is no single explanation.
- **B and A were the same bytes** and carried the same trace and answer in every rep.
- **Generation follows the host.** The same 492 tokens took about 20-40 s while the load ran at
  98-196. Total latency is not a cache metric here. Time to first token is.

## What is not shown

- **A cause.** The server log gives counts, not a mechanism. This A/B varied only the gap after the
  flush, and B was slow in both arms. Even a reproduced magnitude would have shown a gap-before-B
  effect, not its mechanism: cache eviction timing (ruled out for this window), KV-cache state, LM
  Studio scheduling and host-load noise stay open.
- **A gap effect on B.** Not established, not ruled out for other gaps, other loads or other models.
- **Why B was slow in both arms.** B ran 638-3814 ms here against 237-868 ms in the idle run, with
  the same files, the same restore and a busier host. What changed between the runs is not known.
- **A cache-hit rate**, a token-level prefix hash (the server reports counts only), or anything for
  another model, route or agent. Generalization: not established.

## Effect on the local LM Studio path

- **Configuration.** Nothing was changed, and nothing was loaded or unloaded.
- **Requests.** The run sent 39 requests to `/api/v0/chat/completions`, read `/api/v0/models` 13
  times, and read the server log.
- **Credentials.** None was used or recorded.

## Report

```
GAP_A_B_STATUS: COMPLETE
HTTP_200_COUNT: 39
TOTAL_SENDS: 39
MODEL_REQUESTS_IN_LOG: 39
MODEL_LOAD_STATE: both models loaded after every rep, 0 load or unload lines, 0 evicted
LOG_ROTATION_EVENTS: 1
R3_A_VALIDITY: VALID
R0_EXCLUDED: YES
GAP_REPS_TTFT: B 2111, 2806, 2538, 3493, 2476, 1903 ms (flush 2096, 725, 676, 1194, 252, 326)
NO_GAP_REPS_TTFT: B 1118, 1352, 2285, 801, 638, 3814 ms (flush 510, 464, 510, 545, 845, 467)
B_TTFT_PREVIOUS_RANGE_MS: 1400-1800
B_TTFT_CURRENT_RANGE_MS: gap 1903-3493, no-gap 638-3814
DIRECTION_REPRODUCED: INCONCLUSIVE   (gap arm slower in median, mean and 28 of 36 pairs; ranges overlap)
MAGNITUDE_REPRODUCED: NO             (no B in 1400-1800 ms; the no-gap arm is not in the hundreds of ms)
ROOT_CAUSE: UNKNOWN
GENERALIZATION: NOT_ESTABLISHED
NEXT_ACTION: repeat the gap A/B counterbalanced (ABBA arm order), at least 12 reps per arm, started
             only when the 1-minute load average is below about 50
```

Follow-up, done: the counterbalanced ABBA repeat is in [`../2026-11-07-abba/`](../2026-11-07-abba/README.md) (direction YES, 144 of 144 pairs; root cause still unknown).
