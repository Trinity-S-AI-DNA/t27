# LM Studio idle-gap A/B, 2026-11-07

The anomaly A/B ([`../2026-11-07-anomaly/`](../2026-11-07-anomaly/README.md)) reproduced the
direction of the classify run's odd result: B, the send right after a flush, was slower to first
token than A in 6 of 6 reps (B 347-758 ms, A 61-127 ms). It did not reproduce the magnitude of
1448-1755 ms. The two earlier runs differed in the idle time before the flush: about 21-37 s in the
classify run ([`../2026-11-07-classify/`](../2026-11-07-classify/README.md)), under about 1 s in the
anomaly run. This folder holds the A/B that varied that one thing.

The spec is `specs/t27os/cost_cache_lms_idle_2026_11_07.t27`.
- It passes 9/9 tests.
- Negative control: the idle arm's B minimum, 448 ms, was set to 449 in its assert. The spec then
  failed 8/9, in the test that B shows no idle effect. The value was reverted.
- Its seal is `.trinity/seals/t27os_T27osCostCacheLmsIdle20261107.json`.

The request-validity guard it relies on is section 7 of `specs/t27os/cost_cache_adapters.t27`.

## Protocol

- **Model.** `qwen/qwen3-4b-thinking-2507`. It stayed loaded, beside `qwen/qwen3-4b-2507`, which
  another actor manages.
- **Files.** `request.json` and `warmup.json` are the anomaly run's files, byte for byte (sha256s in
  `hashes_requests.txt`: `5947416f...` and `19fdc022...`). max_tokens 4096 and 256, temperature 0,
  seed 27, no stream.
- **Thirteen repetitions, r0 to r12, each of three sends, back to back (39 sends):**

  | step | sends | what it is |
  |---|---|---|
  | idle | none, 40 s sleep | only in odd reps (r1, r3, r5, r7, r9, r11), before the flush |
  | flush | `warmup.json` | another prompt, 23 tokens |
  | B | `request.json`, right after the flush | the classify "cold" |
  | A | `request.json`, right after B | the classify "warm" |

  - **Idle arm:** r1, r3, r5, r7, r9, r11. **No-idle arm:** r2, r4, r6, r8, r10, r12.
  - **r0** primes the model after the gap since the anomaly run. It is left out of both arms.
- **Each send.**
  `curl -s -H 'Content-Type: application/json' -o rN_STEP_reply.json -w '%{http_code} %{time_starttransfer} %{time_total}' --data-binary @FILE http://127.0.0.1:1234/api/v0/chat/completions`.
- **Before each send.** The time, the server log file and line count, and `uptime`'s load averages go
  to `pre.txt`. After each repetition `/api/v0/models` goes to `models_after_rN.json`.
- **Server log.** `~/.lmstudio/server-logs/2026-11/2026-11-07.{2,3}.log`, local time UTC+7. The lines
  of the window are copied to `log_lines_filtered.txt` (205 lines) and the run, restore and store
  lines to `server_log_cache_lines.txt`. No token-stream text is kept.

## Validity, checked before any metric was read

| criterion | result | where |
|---|---|---|
| every chat send HTTP 200 | 39 of 39 | `curl.txt` |
| each send arrived in the server log | 39 `POST /api/v0/chat/completions` lines, 39 `Running chat completion` lines of this model, 39 `Prompt cache restore` lines | `log_lines_filtered.txt` |
| log order per send | POST, then run line, then restore line, each after the send's own pre-send position and before the next send's: 39 of 39 | `log_order_check.txt` |
| both models stayed loaded | `models_after_r0..r12.json`: both loaded each time. 0 load or unload lines | same |
| host load and log position recorded before each send | 39 rows | `pre.txt` |
| no foreign model request in the window | 0 chat lines of another model. 32 `GET /api/v1/models` reads from another client, no chat; 13 `GET /api/v0/models` reads are this runner's | `log_lines_filtered.txt` |
| one protocol for all reps | one loop, the same two files | `curl.txt`, `hashes_requests.txt` |
| idle windows | 6 windows of exactly 40 s, each holding only that other client's models reads (18 lines, 9 reads, 0 chat) | `log_lines_filtered.txt` |

- **The log rotation.** The server log rotated from `.2.log` to `.3.log` once, at 15:01:59, during
  r7 B's generation (send 22). Its POST, run and restore lines are all in `.2.log`, after its
  pre-send position (line 13727); r7 A starts in `.3.log`. So r7 B is **valid**.
  - The positions are recorded as `file:line`. The rule: a rep is invalid alone if its POST, run
    line or restore line is missing or out of order; the run is not.
  - The spec test `every_send_is_attributable_and_r7_b_is_valid_across_the_rotation` checks all 39
    triples and three misordered ones.
- **The cache store.** It reported 11 times in the window, the same each time: 6 records, 216.0 of
  1152.0 MiB, 0.0 MiB evicted. Eviction is ruled out for this window.

## Results

TTFT and generation time come from the reply's `stats`, in ms. Curl total is `time_total` in ms,
rounded down. Load is the 1-minute average just before the send. Log is the line of the send's POST
as `file:line`. Server cache is the restore line's HIT or MISS.

| rep | step | arm | restored / computed | server cache | TTFT ms | generation ms | curl total ms | load | log |
|---|---|---|---|---|---|---|---|---|---|
| 0 | flush | prime | 1/21 | MISS | 12748 | 4965 | 18179 | 16.39 | 2:3311 |
| 0 | B | prime | 768/2 | HIT | 328 | 10456 | 10874 | 18.33 | 2:3606 |
| 0 | A | prime | 770/0 | HIT | 61 | 12319 | 12472 | 23.08 | 2:4157 |
| 1 | flush | idle40 | 1/21 | MISS | 1317 | 4580 | 6000 | 22.30 | 2:4759 |
| 1 | B | idle40 | 768/2 | HIT | 519 | 11882 | 12447 | 20.29 | 2:5052 |
| 1 | A | idle40 | 770/0 | HIT | 49 | 10821 | 10918 | 22.59 | 2:5603 |
| 2 | flush | noidle | 1/21 | MISS | 190 | 4948 | 5162 | 20.32 | 2:6203 |
| 2 | B | noidle | 768/2 | HIT | 237 | 10552 | 10811 | 19.42 | 2:6495 |
| 2 | A | noidle | 770/0 | HIT | 45 | 11102 | 11184 | 16.12 | 2:7046 |
| 3 | flush | idle40 | 1/21 | MISS | 1441 | 6747 | 8261 | 10.43 | 2:7648 |
| 3 | B | idle40 | 768/2 | HIT | 448 | 13508 | 14007 | 14.35 | 2:7941 |
| 3 | A | idle40 | 770/0 | HIT | 47 | 13553 | 13626 | 14.03 | 2:8494 |
| 4 | flush | noidle | 1/21 | MISS | 649 | 6656 | 7342 | 15.65 | 2:9092 |
| 4 | B | noidle | 768/2 | HIT | 445 | 14159 | 14667 | 17.50 | 2:9384 |
| 4 | A | noidle | 770/0 | HIT | 75 | 13856 | 14037 | 19.67 | 2:9937 |
| 5 | flush | idle40 | 1/21 | MISS | 2043 | 7523 | 9711 | 15.37 | 2:10539 |
| 5 | B | idle40 | 768/2 | HIT | 520 | 17014 | 17620 | 19.39 | 2:10832 |
| 5 | A | idle40 | 770/0 | HIT | 114 | 25457 | 25671 | 19.53 | 2:11385 |
| 6 | flush | noidle | 1/21 | MISS | 626 | 16259 | 16945 | 32.59 | 2:11985 |
| 6 | B | noidle | 768/2 | HIT | 804 | 31887 | 32792 | 39.89 | 2:12278 |
| 6 | A | noidle | 770/0 | HIT | 294 | 33835 | 34342 | 55.04 | 2:12831 |
| 7 | flush | idle40 | 1/21 | MISS | 2725 | 12649 | 15491 | 51.28 | 2:13435 |
| 7 | B | idle40 | 768/2 | HIT | 666 | 16881 | 17599 | 52.37 | 2:13728 |
| 7 | A | idle40 | 770/0 | HIT | 76 | 19957 | 20077 | 47.20 | 3:233 |
| 8 | flush | noidle | 1/21 | MISS | 300 | 7110 | 7428 | 46.10 | 3:833 |
| 8 | B | noidle | 768/2 | HIT | 551 | 18227 | 18818 | 43.37 | 3:1125 |
| 8 | A | noidle | 770/0 | HIT | 63 | 18974 | 19081 | 35.10 | 3:1676 |
| 9 | flush | idle40 | 1/21 | MISS | 1482 | 11698 | 13272 | 23.58 | 3:2279 |
| 9 | B | idle40 | 768/2 | HIT | 564 | 22144 | 22763 | 28.57 | 3:2574 |
| 9 | A | idle40 | 770/0 | HIT | 65 | 20108 | 20201 | 24.60 | 3:3127 |
| 10 | flush | noidle | 1/21 | MISS | 530 | 14742 | 15334 | 22.80 | 3:3725 |
| 10 | B | noidle | 768/2 | HIT | 482 | 33793 | 34353 | 22.59 | 3:4019 |
| 10 | A | noidle | 770/0 | HIT | 160 | 36835 | 37227 | 19.81 | 3:4573 |
| 11 | flush | idle40 | 1/21 | MISS | 1354 | 17613 | 19063 | 18.40 | 3:5175 |
| 11 | B | idle40 | 768/2 | HIT | 802 | 37630 | 38643 | 27.40 | 3:5470 |
| 11 | A | idle40 | 770/0 | HIT | 119 | 34671 | 35151 | 43.51 | 3:6023 |
| 12 | flush | noidle | 1/21 | MISS | 388 | 16618 | 17121 | 83.87 | 3:6625 |
| 12 | B | noidle | 768/2 | HIT | 868 | 27811 | 29164 | 103.92 | 3:6918 |
| 12 | A | noidle | 770/0 | HIT | 259 | 46684 | 47163 | 140.66 | 3:7471 |

`run_records.csv` has one row per send (39 rows) with the reply id, the log file, lines and time, the
usage, the stop reason, the answer check and the request sha256.

### The comparison, r0 excluded

| step | idle arm (r1, r3, r5, r7, r9, r11), ms | no-idle arm (r2, r4, r6, r8, r10, r12), ms | arms |
|---|---|---|---|
| flush | 1317, 1441, 2043, 2725, 1482, 1354 (mean 1727) | 190, 649, 626, 300, 530, 388 (mean 447) | **separated**: every idle flush is above every no-idle flush, and above the next rep's flush in 6 of 6 pairs |
| B | 519, 448, 520, 666, 564, 802 (mean 587, median 542) | 237, 445, 804, 551, 482, 868 (mean 565, median 517) | overlap fully; means differ by 22 ms; the odd rep is slower in 4 of 6 pairs |
| A | 49, 47, 114, 76, 65, 119 (mean 78) | 45, 75, 294, 63, 160, 259 (mean 149) | overlap; the idle arm is lower |

### What the replies say

- **Usage.** Every flush reply reports 23 prompt / 255 completion tokens and stops at max_tokens.
  Every B and A reply reports 771 / 492 (485 reasoning) and stops at end of sequence.
- **Answer and trace.** All 26 task replies carry the same answer, `CC_SAVE_LATENCY` (check pass),
  content sha256 `eb2782ff...`, and the one reasoning trace `9848d41c...` the classify and anomaly
  runs produced. All 13 flush replies share content `01ba4719...`. So neither the idle nor the
  restored cache changed the decode. Full hashes are in `hashes_replies.txt`.
- **Cache field.** No reply reports a cache field, so the cache evidence comes from the server log
  only: MEDIUM confidence, adjacent line per send. The restore was identical in all 13 reps: flush
  1 / 21 (MISS), B 768 / 2 (HIT), A 770 / 0 (HIT). That is 26 HIT lines of 39, an observation of one
  prompt on one host, not a rate.

## What is shown

- **B shows no idle effect.** The idle arm's B lies in 448-802 ms and the no-idle arm's in
  237-868 ms. The ranges overlap and the means differ by 22 ms.
  - Against the anomaly run: its B maximum was 758 ms. This run's is 868 ms (r12, load 103.92), a
    no-idle rep, and still under the classify cold minimum of 1448 ms with the same 768 / 2 restore.
  - So the 1.4-1.8 s did not come back after a 40 s idle. The direction is not reproduced here either:
    B is not separated by the arms.
- **The first send after 40 s idle is slower in 6 of 6 reps.** The flush took 1317-2725 ms after the
  idle and 190-649 ms without it. The ranges do not overlap.
  - Host load does not order it. The busiest host of all the flushes (r12, load 83.87) was a no-idle
    rep, and its flush took 388 ms.
  - The idle flush range overlaps the classify flushes (1423-6600 ms, which also came after 21-37 s
    idle). The no-idle range overlaps the anomaly flushes (255-348 ms).
  - This effect sits on the flush, not on B. Its mechanism is not known.
- **B and A were the same bytes** and carried the same trace and answer in every rep.
- **Generation follows the host.** The same 492 tokens took 10456-46684 ms while the load rose from
  16 to 141. Total latency is not a cache metric here. Time to first token is.

## What is not shown

- **A cause.** The server log gives counts, not a mechanism. This A/B varied only the idle before
  the flush. Eviction (ruled out for this window), KV-cache state, LM Studio scheduling, host load
  and file-system effects stay open for the flush effect, and for the classify magnitude.
- **An idle effect on B.** Not established, not ruled out for other gaps or other models.
- **A cache-hit rate**, a token-level prefix hash (the server reports counts only), or anything for
  another model, route or agent. Generalization: not established.

## Untested reading

This was not varied in any run, so it is not a cause.

- **The post-flush gap.** In the classify run B followed the flush after about 5-7 s. In this run and
  the anomaly run B followed the flush within about 1 s. The next A/B would hold the idle at none and
  vary the gap between the end of the flush and B.
  - **Follow-up, done:** [`../2026-11-07-gap/`](../2026-11-07-gap/README.md) varied that gap (6 s in
    6 reps, none in 6). Direction inconclusive, magnitude not reproduced, cause unknown.

## Effect on the local LM Studio path

- **Configuration.** Nothing was changed, and nothing was loaded or unloaded.
- **Requests.** The run sent 39 requests to `/api/v0/chat/completions`, read `/api/v0/models` 13
  times, and read the server log.
- **Credentials.** None was used or recorded.

## Report

```
RUN_STATUS: COMPLETE
HTTP_200_COUNT: 39
TOTAL_SENDS: 39
MODEL_REQUESTS_IN_LOG: 39
MODEL_LOAD_STATE: both models loaded after every rep, 0 load or unload lines, 0 evicted
LOG_ROTATION_EVENTS: 1
R7_B_VALIDITY: VALID
R0_EXCLUDED: YES
IDLE_REPS_TTFT: B 519, 448, 520, 666, 564, 802 ms (flush 1317, 1441, 2043, 2725, 1482, 1354)
NO_IDLE_REPS_TTFT: B 237, 445, 804, 551, 482, 868 ms (flush 190, 649, 626, 300, 530, 388)
B_TTFT_PREVIOUS_MAX_MS: 758
B_TTFT_CURRENT_RANGE_MS: 237-868
DIRECTION_REPRODUCED: NO     (B is not separated by the arms)
MAGNITUDE_REPRODUCED: NO     (no B above 868 ms; the classify cold minimum was 1448)
IDLE_EFFECT: NO              (on B; the flush alone is 6 of 6 slower after 40 s idle, mechanism unknown)
ROOT_CAUSE: UNKNOWN
GENERALIZATION: NOT_ESTABLISHED
NEXT_ACTION: A/B the gap between the end of the flush and B (about 6 s in 6 reps, none in 6), idle fixed at none
```
