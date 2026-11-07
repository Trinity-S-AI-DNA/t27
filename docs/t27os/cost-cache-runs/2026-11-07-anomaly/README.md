# LM Studio cache anomaly, controlled A/B, 2026-11-07

The classify run ([`../2026-11-07-classify/`](../2026-11-07-classify/README.md), section "Open
anomaly") saw something odd. The same request took 1448-1755 ms to first token when it restored 768
cached tokens and computed 2. It took 55-94 ms when it restored 770 and computed 0. This folder holds
the controlled A/B that followed.

The spec is `specs/t27os/cost_cache_lms_anomaly_2026_11_07.t27`.
- It passes 7/7 tests.
- Negative control: B's rep-2 time to first token was set from 347 to 60 ms, just below A's 61. The
  spec then fails 6/7, at the B > A assert. The value was reverted.
- Its seal is `.trinity/seals/t27os_T27osCostCacheLmsAnomaly20261107.json`.

The request-validity guard it relies on is section 7 of `specs/t27os/cost_cache_adapters.t27`:
`rv_request`, `rv_request_valid` and `rv_run_valid`.

## Protocol

- **Model.** `qwen/qwen3-4b-thinking-2507`, the model the classify run used. It stayed loaded, beside
  `qwen/qwen3-4b-2507`, which another actor manages.
- **Files.** `request.json` and `warmup.json` come from [`../2026-11-07/`](../2026-11-07/README.md),
  unchanged. Their sha256s, message hashes and settings are in `hashes_requests.txt`.
  - `request.json`: max_tokens 4096, temperature 0, seed 27.
  - `warmup.json`: max_tokens 256, temperature 0, seed 27.
- **Six repetitions, each of three sends, back to back:**

  | step | sends | what it is |
  |---|---|---|
  | flush | `warmup.json` | another prompt, 23 tokens, to displace the active cache |
  | B | `request.json`, right after the flush | the classify "cold" |
  | A | `request.json`, right after B | the classify "warm" |

  B and A are the same bytes. The only difference between them is the send before.
- **Each send.**
  `curl -s -H 'Content-Type: application/json' -o rN_STEP_reply.json -w '%{http_code} %{time_starttransfer} %{time_total}' --data-binary @FILE http://127.0.0.1:1234/api/v0/chat/completions`.
- **Before each send.**
  - The time, the server log's line count and `uptime`'s load averages go to `pre.txt`.
  - After each repetition, `/api/v0/models` goes to `models_after_rN.json`.
- **Server log.** `~/.lmstudio/server-logs/2026-11/2026-11-07.{1,2}.log`, local time UTC+7.
  - The lines of the window are copied to `log_lines_filtered.txt`.
  - The run, restore and store lines are copied to `server_log_cache_lines.txt`.
  - No token-stream text is kept.

## Attempts

- **Attempt 1, 14:21:36-14:21:37: INVALID.** The sends had no `Content-Type` header. LM Studio
  answered all 18 with HTTP 415 and nothing reached the model.
  - The record is [`attempt1-http415/`](attempt1-http415/README.md).
  - No number from it is used anywhere here.
  - The spec test `attempt_1_was_http_415_and_is_not_evidence` checks this.
- **Attempt 2, 14:23:36-14:28:25: valid.** Everything below is from this attempt.

## Validity, checked before any metric was read

| criterion | result | where |
|---|---|---|
| every chat send HTTP 200 | 18 of 18 | `curl.txt` |
| each send arrived in the server log | 18 `POST /api/v0/chat/completions` lines, 18 `Running chat completion` lines of this model, each followed by its `Prompt cache restore` line | `log_lines_filtered.txt` |
| both models stayed loaded | `models_after_r1..r6.json`: both loaded each time. 0 load or unload lines; the 4 grep hits for "load" are `lifetime=model_load` store lines | same |
| host load and log position recorded before each send | yes, 18 rows in `pre.txt`, with one defect (below) | `pre.txt` |
| no foreign model request in the window | 0 run lines of another model. 10 `GET /api/v1/models` reads from another client, model-list reads only, no chat | `log_lines_filtered.txt` |
| one protocol for all six reps | one loop, the same two files | `curl.txt`, `hashes_requests.txt` |

- **The defect.** The server log rotated from `.1.log` to `.2.log` at 14:26:20, between rep 4 and
  rep 5. `pre.txt` kept counting the old file.
  - So the six positions for reps 5-6 read 15788: the final length of `.1.log`, not a position in
    `.2.log`.
  - Those sends were found by reading `.2.log` whole and matching time and model. Each one has exactly
    one run line and one restore line there.
- **The guard.** The spec checks the per-send rule and the per-run rule with `rv_request` and
  `rv_run_valid`. One foreign chat line or one load line would have voided the run.

## Results

TTFT and generation time come from the reply's `stats`, in ms. Curl total is `time_total` in ms,
rounded down. Load is the 1-minute average just before the send.

| rep | step | restored / computed | TTFT ms | generation ms | curl total ms | load |
|---|---|---|---|---|---|---|
| 1 | flush | 1 / 21 | 12587 | 8111 | 20921 | 16.12 |
| 1 | B | 768 / 2 | 596 | 13257 | 13994 | 25.45 |
| 1 | A | 770 / 0 | 66 | 13281 | 13403 | 26.39 |
| 2 | flush | 1 / 21 | 280 | 6241 | 6569 | 32.88 |
| 2 | B | 768 / 2 | 347 | 12973 | 13359 | 33.53 |
| 2 | A | 770 / 0 | 61 | 13560 | 13674 | 31.84 |
| 3 | flush | 1 / 21 | 255 | 6492 | 6829 | 34.66 |
| 3 | B | 768 / 2 | 375 | 15104 | 15547 | 34.44 |
| 3 | A | 770 / 0 | 114 | 16682 | 16942 | 40.15 |
| 4 | flush | 1 / 21 | 317 | 8154 | 8510 | 44.38 |
| 4 | B | 768 / 2 | 413 | 19133 | 19597 | 41.99 |
| 4 | A | 770 / 0 | 72 | 22534 | 22686 | 36.53 |
| 5 | flush | 1 / 21 | 261 | 9823 | 10188 | 42.79 |
| 5 | B | 768 / 2 | 497 | 20696 | 21248 | 50.54 |
| 5 | A | 770 / 0 | 101 | 22356 | 22524 | 49.71 |
| 6 | flush | 1 / 21 | 348 | 11500 | 11902 | 49.40 |
| 6 | B | 768 / 2 | 758 | 24746 | 25601 | 64.88 |
| 6 | A | 770 / 0 | 127 | 23894 | 24155 | 68.54 |

`run_records.csv` has one row per send, with all 36 sends of both attempts. It also holds:
- the reply id, the log file and time, and the usage;
- the stop reason and the answer check;
- the request sha256.

### What the replies say

- **Usage.** Every flush reply reports 23 prompt / 255 completion tokens and stops at max_tokens.
  Every B and A reply reports 771 / 492 (485 reasoning) and stops at end of sequence.
- **Answer and trace.** All 12 task replies carry the same answer, `CC_SAVE_LATENCY` (check pass).
  Their content sha256 is `eb2782ff...`. They also share one reasoning trace, `9848d41c...`, the same
  trace the classify run produced.
  - So the restored cache did not change the decode in this run.
  - Full hashes are in `hashes_replies.txt`.
- **Cache field.** No reply reports a cache field, so the cache evidence comes from the server log
  only: MEDIUM confidence, adjacent line per send.

## What the log shows besides

- **Run line to restore line.**
  - Flush and A: same second every time.
  - B: same second in five reps. In rep 6 it was one second later (14:27:35 -> 14:27:36).
  - In the classify run the cold steps showed 1-2 s here.
- **Prompt processing progress.**
  - Flush: 0.0% then 95.5%. In rep 1 the 95.5% line is 12 s after the restore line.
  - B: 0.0% then 66.7%.
  - A: 0.0% twice.
- **Cache store.** It reported four times in the window (14:23:56, 14:25:04, 14:26:17, 14:27:34),
  the same each time:
  `VLM prompt cache disk usage: used_mib=216.0 cap_mib=1152.0 lifetime_evicted_mib=0.0 records=6 lifetime=model_load`.
  Nothing was evicted, so eviction is ruled out for this window.

## What is shown

- **The direction is reproduced.** B (768 restored, 2 computed) was slower to first token than A (770
  restored, 0 computed) in 6 of 6 reps, with the same request bytes.
  - B: 347-758 ms. A: 61-127 ms. The ranges do not overlap.
  - B minus A per rep: 530, 286, 261, 341, 396, 631 ms. The ratio is 3.3-9.0.
  - Load does not explain the order. In reps 1, 3 and 6 A ran at the higher load and was still the
    faster one.
- **The magnitude is not reproduced.** The classify run's 1448-1755 ms did not come back.
  - The B maximum here is 758 ms, under the classify minimum of 1448 ms, with the same 768 / 2
    evidence.
  - The one B send inside the classify load band (rep 5, load 50.54) took 497 ms.
- **The classify session was slower on the flush as well.** Its flush took 1423-6600 ms to first token.
  Here the flush took 255-348 ms in reps 2-6. So the extra second there was not specific to the 768
  restore.
- **Generation follows the host.** The same 492 tokens and the same trace took 12973-24746 ms while the
  load rose from 16 to 69. Total latency is therefore not a cache metric here. Time to first token is.

## What is not shown

- **The cause of either effect.** The B-A difference and the classify magnitude both remain unexplained.
  The server log gives counts, not a mechanism. This A/B varied only the send before.
- **A token-level prefix hash.** The server reports counts only; the prompt hash is the request file's
  sha256.
- **A cache-hit rate.** 12 of 18 server-log lines are HIT. That is an observation of one prompt on one
  host, not a rate.
- **Any other model, route or agent.**

## Untested readings

These were not varied in this run, so neither one is a cause.

- **The block reading.** 768 is 3 x 256. The store reports 6 records on disk. So B may restore whole
  256-token blocks from a stored record, while A reuses the cache still active from B.
  - A test: a task prompt of about 1540 tokens. This reading predicts B restores 1536 and computes 4.
- **The idle reading.** The gaps differ between the two runs (times from the one-second log).
  - The classify run left about 21-37 s idle before each flush and about 5-7 s between the flush's end
    and the cold send.
  - This run left under about 1 s for both.
  - Rep 1's flush, after about 30 min with no chat on this model, took 12587 ms for 21 computed tokens.
  - So the classify magnitude may come from idle time, for example from a stored record that has gone
    cold on disk.

## Effect on the local LM Studio path

- **Configuration.** Nothing was changed, and nothing was loaded or unloaded.
- **Requests.** The run sent 18 + 18 requests to `/api/v0/chat/completions`, read `/api/v0/models`
  6 times in attempt 1 and 7 in attempt 2, and read the server log.
- **Credentials.** None was used or recorded. A grep of this folder for key, token and authorization
  patterns matches only this sentence.

## Report

```
RUN_STATUS: COMPLETE                 (attempt 2; attempt 1 INVALID, HTTP 415, not evidence)
HTTP_STATUS_DISTRIBUTION: 200 x18    (attempt 1: 415 x18)
MODEL_REQUESTS_RECEIVED: 18          (attempt 1: 0)
CACHE_HITS: 12 of 18                 (server-log observation, not a rate; flush 6 MISS)
TTFT_COLD_RANGE_MS: 347-758          (variant B, restored 768 / computed 2)
TTFT_WARM_RANGE_MS: 61-127           (variant A, restored 770 / computed 0)
HOST_LOAD_RANGE: 16.12-68.54         (1-minute average before each send)
ANOMALY_REPRODUCED: YES              (direction 6/6, ranges disjoint; 1.4-1.8 s magnitude NOT reproduced)
ROOT_CAUSE: UNKNOWN
NEXT_ACTION: rerun this protocol with a 40 s idle before the flush in alternate reps (6 with, 6 without)
```

The same result in the ONESHOT's own fields:

```
ANOMALY_REPRODUCED: YES              (direction; magnitude bounded below 0.76 s on this protocol)
VARIANT_A_TTFT: 61-127 ms
VARIANT_B_TTFT: 347-758 ms
CACHE_TOKENS_A: 770 restored / 0 computed
CACHE_TOKENS_B: 768 restored / 2 computed
HOST_LOAD_RANGE: 16.12-68.54
ROOT_CAUSE: UNKNOWN
NEXT_ACTION: idle-gap A/B as above; the 1540-token block test stays open
```

## Follow-up

The idle-gap A/B named above was run: [`../2026-11-07-idle/`](../2026-11-07-idle/README.md). A 40 s
idle before the flush did not move B (idle arm 448-802 ms, no-idle arm 237-868 ms, overlapping), so
the 1.4-1.8 s magnitude did not come back. The flush alone was slower after the idle in 6 of 6 reps.
The cause stays UNKNOWN.
