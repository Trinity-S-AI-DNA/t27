# LM Studio cache behavior, three cold -> warm -> warm sequences, 2026-11-07

This follows the first paired run, [`../2026-11-07/`](../2026-11-07/README.md). It does three things.

- It fixes how the contract classes `Model unloaded`.
- It adds explicit cache-evidence fields.
- It runs three bounded sequences on the same model, to separate four effects: a real server cache, a
  model-load effect, a change in reasoning length, and interference from another actor.

The spec that holds this run is `specs/t27os/cost_cache_lms_behavior_2026_11_07.t27`. Its 7/7 tests
pass. As a negative control, the s1 warm1 time to first token was changed from 75 to 1500 ms; the
spec then failed 5/7. Its seal is `.trinity/seals/t27os_T27osCostCacheLmsBehavior20261107.json`.

No host wrote these records. DSH, T27 OS and the router do not call the adapters yet.

## Contract changes

- **Classification.**
  - `cc_fail_of_body(status, timed_out, body)` in `specs/t27os/cost_cache_contract.t27` reads the
    reply body as well as the status. A body that holds `Model unloaded` is `CC_FAIL_PROVIDER_STATE`,
    not `CC_FAIL_VALIDATION`.
  - `cc_fail_transient` treats that class as transient, so the request is retried once
    (`RETRY_SAME`, then `GIVE_UP`).
  - A 400 without that text is still `CC_FAIL_VALIDATION`.
  - Tests:
    - the contract's `g_a_model_unloaded_under_a_request_is_provider_state_not_validation`;
    - the first run's `attempt_1_lost_run_2_and_claims_nothing`.
- **Cache evidence**, section 6 of `specs/t27os/cost_cache_adapters.t27`:

  | field | meaning |
  |---|---|
  | `E_SERVER_HIT` | `server_cache_hit`: HIT when the server restored more prompt tokens than it computed, MISS otherwise, UNKNOWN for an empty prompt |
  | `E_SERVER_TOKENS` / `E_SERVER_UNCACHED` | `server_cache_tokens`: tokens restored and computed, as the server log states them |
  | `E_PROVIDER_REPORTED` / `E_PROVIDER_TOKENS` | `provider_cache_reported`: whether the reply carries a cache field, and its count |
  | `E_SOURCE` | `cache_evidence_source`: NONE, API or SERVER_LOG |
  | `E_CONFIDENCE` | `cache_evidence_confidence`, set by the source (next list) |

  The confidence values:
  - **HIGH:** a reply field.
  - **MEDIUM:** a restore line directly under the request's own `Running chat completion` line for
    the same model.
  - **LOW:** a log line matched by time only.
  - **NONE:** no field and no line.

  One record is one observation, never a rate.

## Protocol

- **Model and settings.** `qwen/qwen3-4b-thinking-2507` on `POST http://127.0.0.1:1234/api/v0/chat/completions`;
  temperature 0, seed 27, no stream. These are the same as the first run.
- **Requests.** The prompts and `max_tokens` were fixed across all 12 requests.

  | step | body | sha256 | prompt tokens | max_tokens |
  |---|---|---|---|---|
  | flush | `../2026-11-07/warmup.json`, an unrelated prompt meant to push the task prefix out of the cache | `19fdc022...` | 23 | 256 |
  | cold, warm1, warm2 | `../2026-11-07/request.json`, the task of the first run | `5947416f...` | 771 | 4096 |

- **Sequences.** Each sequence is flush, cold, warm1, warm2, sent one after another. Three sequences
  give 12 requests, of which 9 are measured (cold, warm1 and warm2 in each).
- **Records.**
  - **curl.** Each send used the same `curl -w '%{http_code} %{time_starttransfer} %{time_total}'` as
    the first run. The output is in `s{1,2,3}_curl.txt` and the replies are in `s{N}_{step}_reply.json`.
  - **Server log.** Before each sequence the server log's position was noted: `s1_start.txt` holds a
    time, and `s2_log_start.txt` and `s3_log_start.txt` hold line counts. The restore lines are
    copied to `server_log_cache_lines.txt`, with their log line numbers. Log times are local, UTC+7.
  - **Models.** `models_before.json` and `models_after.json` are `/api/v0/models`.
  - **Host load.** `load.txt` holds three `uptime` samples, taken around sequence 3 only.
  - **Hashes.** `hashes.txt` holds the reply ids and the content and reasoning sha256 of every reply.
- **Not done: a true cold.** A true cold needs a model unload. The LM Studio state belongs to another
  actor as well, so no unload was done.

## Records

Machine-readable: `run_records.csv`, one row per request, with the evidence fields above.

| seq | step | TTFT ms | generation ms | total ms (curl) | prompt | completion | reasoning | server restored / computed | server class |
|---|---|---|---|---|---|---|---|---|---|
| 1 | flush | 6600 | 7724 | 14672 | 23 | 255 | 255 | 1 / 21 | MISS |
| 1 | cold | 1468 | 14718 | 16360 | 771 | 492 | 485 | 768 / 2 | HIT |
| 1 | warm1 | 75 | 13006 | 13131 | 771 | 492 | 485 | 770 / 0 | HIT |
| 1 | warm2 | 56 | 12222 | 12330 | 771 | 492 | 485 | 770 / 0 | HIT |
| 2 | flush | 2912 | 9763 | 13160 | 23 | 255 | 255 | 1 / 21 | MISS |
| 2 | cold | 1755 | 16106 | 17916 | 771 | 492 | 485 | 768 / 2 | HIT |
| 2 | warm1 | 74 | 23073 | 23201 | 771 | 492 | 485 | 770 / 0 | HIT |
| 2 | warm2 | 94 | 22745 | 22912 | 771 | 492 | 485 | 770 / 0 | HIT |
| 3 | flush | 1423 | 6749 | 8253 | 23 | 255 | 255 | 1 / 21 | MISS |
| 3 | cold | 1448 | 13933 | 15433 | 771 | 492 | 485 | 768 / 2 | HIT |
| 3 | warm1 | 55 | 15699 | 15802 | 771 | 492 | 485 | 770 / 0 | HIT |
| 3 | warm2 | 80 | 16112 | 16256 | 771 | 492 | 485 | 770 / 0 | HIT |

Notes on the table:
- TTFT and generation times come from the reply's `stats`. Totals are curl's `time_total`, floored to
  a millisecond.
- All 12 replies are HTTP 200. No reply carries a cache field, so `provider_cache_reported` is 0 and
  the reply class is UNKNOWN for every request.
- The server's counts sum to one less than the reply's `prompt_tokens` (770 against 771, 22 against
  23). The first run shows the same offset.
- The 9 measured replies carry the same answer, `CC_SAVE_LATENCY` (content `eb2782ff...`), and the same
  reasoning trace (`9848d41c...`). The three flush replies stopped at `max_tokens` with an empty answer.
  Full hashes are in `hashes.txt`.

## The server log

Lines 3887-9205 of `~/.lmstudio/server-logs/2026-11/2026-11-07.1.log`, 13:48:51-13:52:59 local time:

- There are 12 `Running chat completion` lines, all for `qwen/qwen3-4b-thinking-2507`. Each is directly
  followed by its own `Prompt cache restore` line.
- That makes every server-log record MEDIUM confidence.
- No line for any other model lies in the window, and there is no load or unload line.

## The four effects

1. **A real server cache: observed.**
   - Every warm request restored 770 of 770 tokens. Its time to first token was 55-94 ms, against
     1448-1755 ms for the cold step of the same sequence. Warm beat cold on time to first token in all
     three sequences.
   - The cold step here is **not a true cold**. The flush did not push the task prefix out: the cold
     step restored 768 of 770 tokens and computed 2.
   - The only true cold measured today is the first run's: 769 computed and 2955 ms.
   - Why restoring 768 tokens costs 1.4-1.8 s while restoring 770 costs under 0.1 s is **not
     established**. The log gives no reason.
2. **A model-load (JIT) effect: not seen in the measured requests.**
   - The model was loaded before and after (`models_before.json`, `models_after.json`). The log
     holds no load or unload line in the window.
   - The flush's time to first token fell from 6600 to 2912 to 1423 ms over the three sequences.
     The server evidence was the same each time (1 restored, 21 computed), so this drift is not the
     prompt cache. Its cause (memory page-in, some other warm-up) is not established.
   - The cold steps do not show this drift: 1468, 1755 and 1448 ms.
3. **A change in reasoning length: ruled out for these 9 requests.**
   - All 9 measured replies have the same usage (771 / 492 / 485) and the same reasoning sha. So the
     drop in time to first token is not a shorter or longer reasoning trace.
   - **Observation, not a rule:** the first run's true cold produced a different trace (475 reasoning
     tokens), and its warm repeat produced a third one (373). Here all 9 requests restored a prefix,
     and all 9 produced one trace. The decode may depend on whether the prefix was computed or
     restored. Three sequences do not establish that.
4. **Interference from another actor: present on the host, not in the server.**
   - No other request reached LM Studio in the window, and both models stayed loaded.
   - The host was heavily loaded: load averages 44.11-51.76, sampled around sequence 3.
   - The same 492 tokens took 12.2-23.1 s to generate. Total latency is therefore confounded:
     - In sequence 2, cold to warm1 is 17916 -> 23201 ms on total latency (`NO_SAVING`), while time to
       first token fell 1755 -> 74 ms (`SAVED`). The spec checks this pair through `cc_claim`.
     - Time to first token stayed in 55-94 ms for every warm request under that load. It is the clean
       metric here; total latency is not.

## Open anomaly: 768 restored tokens cost 1.4-1.8 s, 770 cost under 0.1 s

- **What is seen.** The cold step restores 768 of 770 tokens and computes 2, with a time to first
  token of 1448-1755 ms. The warm step restores 770 of 770 and computes 0, at 55-94 ms. The prompt
  bytes are the same (`5947416f...`). Two computed tokens cannot cost 1.4 s.
- **Where the time goes, coarsely.** The log's resolution is one second. On the cold steps the
  `Prompt cache restore` line is 1-2 s after its `Running chat completion` line (13:49:13 -> 13:49:14,
  13:50:49 -> 13:50:51, 13:52:28 -> 13:52:29). On every warm step both lines fall in the same second.
  So the extra time comes before the restore line is written, not in the prefill after it.
- **The flush shows the opposite signature.** Its two lines fall in the same second each time, yet its
  time to first token is 1423-6600 ms for 21 computed tokens. Its time goes after the restore line.
- **Not explained by:** reasoning length (the same usage and trace), a model load (no load or unload
  line), or the prompt bytes (the same sha).
- **Candidate causes, none tested:**
  - partial cache invalidation;
  - a difference in the stored prefix;
  - server-side scheduling or background work;
  - another host process;
  - a detail of LM Studio's cache implementation.
- **Status:** direction reproduced, magnitude not, cause UNKNOWN. The controlled A/B is
  [`../2026-11-07-anomaly/`](../2026-11-07-anomaly/README.md).
  - It ran six reps of flush -> B (768 / 2) -> A (770 / 0), back to back.
  - B was slower than A in 6 of 6 reps: 347-758 ms against 61-127 ms.
  - The 1.4-1.8 s did not come back. The flush was also much faster there (255-348 ms) than here
    (1423-6600 ms).

## What is not shown

- **A cache-hit rate.** 9 of 12 server-log lines are HIT. That is an observation of three sequences,
  not a rate.
- **A true cold inside the sequences.** That would need a model unload, and no unload was done.
- **Any saving in input tokens or cost.** The reply reports no cache field, and the local tariff is 0.
- **Any other model, route or agent.** NVIDIA and paid providers were not used. Nothing here is claimed
  for all agents.
- **Any host integration.** No host writes these records.
- **Host load for sequences 1 and 2.** It was not sampled.

## Effect on the local LM Studio path

- No configuration was changed and nothing was loaded or unloaded. The run read `/api/v0/models` and
  the server log, and sent 12 requests to `/api/v0/chat/completions`.
- No credential was used or recorded. A grep of this directory for key, token and authorization
  patterns finds nothing.

## Report

```
CLASSIFICATION_FIXED: YES          (Model unloaded -> CC_FAIL_PROVIDER_STATE, transient, retried once)
PAIRS_EXECUTED: 3                  (sequences of flush, cold, warm1, warm2; 9 measured requests)
TTFT_RESULTS: s1 1468/75/56, s2 1755/74/94, s3 1448/55/80 ms   (cold/warm1/warm2)
CACHE_EVIDENCE_SOURCE: server log  (MEDIUM, adjacent line per request); API: none
MEASURED_SAVINGS: PARTIAL
SAVING_TYPE: PREFILL_LATENCY
TTFT_WARM_RANGE_MS: 55-94
TTFT_COLD_RANGE_MS: 1448-1755        (cold here restored 768 of 770: not a true cold)
INPUT_TOKEN_DELTA: 0
COST_DELTA: NOT_APPLICABLE
CACHE_HIT_RATE: NOT_APPLICABLE     (observation: 9 of 12 server-log lines HIT)
COLD_IS_TRUE_COLD: NO              (true cold = first run, 2955 ms)
TOTAL_LATENCY: CONFOUNDED          (host load 44-52; generation 12.2-23.1 s for 492 tokens)
CONFOUNDERS: HOST_LOAD, MODEL_LOAD_STATE, UNKNOWN_CACHE_EVICTION
OPEN_ANOMALY: 768 restored -> 1448-1755 ms, 770 restored -> 55-94 ms
                                   (A/B ../2026-11-07-anomaly/: direction 6/6, magnitude not, cause UNKNOWN)
GENERALIZATION: NOT_ESTABLISHED
TESTS_PASSING: 35/35               (adapters 8, contract 14, lms_behavior 7, run 6)
```

## Follow-ups to the open anomaly

- Controlled A/B: [`../2026-11-07-anomaly/`](../2026-11-07-anomaly/README.md) (direction 6/6,
  magnitude not).
- Idle-gap A/B: [`../2026-11-07-idle/`](../2026-11-07-idle/README.md) (a 40 s idle did not move B;
  the flush was slower after it in 6 of 6 reps; cause UNKNOWN).
