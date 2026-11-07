# Paired cost/cache run, LM Studio, 2026-11-07

The first paired run of the cost and cache contract (`specs/t27os/cost_cache_contract.t27`, rule R4).
One bounded task, sent twice on the local LM Studio route. The records are built through the adapters'
run record (`specs/t27os/cost_cache_adapters.t27`). The spec that holds this run is
`specs/t27os/cost_cache_run_2026_11_07.t27`: 6/6 tests pass, and a negative control (one expected
output count changed from 380 to 381) fails 5/6. That control ran on the first version of the spec;
the classify follow-up (below) changed one test and kept 6/6. Its seal is
`.trinity/seals/t27os_T27osCostCacheRun20261107.json`.

The follow-up, three cold -> warm -> warm sequences on the same model, is
[`../2026-11-07-classify/`](../2026-11-07-classify/README.md).

No host wrote these records. DSH, T27 OS and the router do not call the adapters yet. The test file
builds the records from the numbers below.

## Task

- **Tool call.** One read-only call, `read specs/t27os/cost_cache_contract.t27:105-118,512-546`
  (`tool_result.txt`, 49 lines, 2240 bytes). At run time the source file's sha256 was `3ede8e06...`,
  the same as the contract seal's `spec_hash` then. The classify follow-up changed the contract, so
  that sha is no longer the file's, and a rerun of the reuse check would now MISS.
- **Request.** A fixed system prompt, plus one user message: `msg_head.txt` + `tool_result.txt` +
  `msg_tail.txt`, which together make `user_msg.txt`. The request body is `request.json`, sha256
  `5947416f...`, written by plutil.
- **Question.** Which constant does `cc_route_expected_saving` return for `CC_ROUTE_LMSTUDIO`? The one
  correct answer is `CC_SAVE_LATENCY`. The check is `run_answer_ok`: leading blanks are dropped, then
  the rest must be exactly that name.
- **Model and settings.** `qwen/qwen3-4b-thinking-2507` (MLX, 4 bit, loaded context 8192),
  temperature 0, seed 27, max_tokens 4096, no stream.
- **Endpoint.** `POST http://127.0.0.1:1234/api/v0/chat/completions`.

## Protocol

1. **Warm-up.** One unrelated request (`warmup.json`) loads the model, so that load time is not part
   of either run.
2. **Run 1, cold.** Send `request.json`. The host reads the file (tool MISS).
3. **Run 2, warm.** Send the same `request.json` again, 13 s later. The host first checks the source
   file's sha256, then reuses the stored read (tool REUSE). The request bytes are identical.

Each send is
`curl -s -H 'Content-Type: application/json' -o runN_reply.json -w '%{http_code} %{time_starttransfer} %{time_total}' --data-binary @request.json <endpoint>`.
Without the header LM Studio answers HTTP 415 and runs nothing; the anomaly follow-up lost one
attempt that way (`../2026-11-07-anomaly/attempt1-http415/`).
The `-w` output is kept in `runN_curl.txt`. The cache figures come from the LM Studio server log
(`~/.lmstudio/server-logs/2026-11/2026-11-07.1.log`). Its `Prompt cache restore` lines are copied to
`server_log_cache_lines.txt`. The log's times are local time, UTC+7.

## Attempts

- **Attempt 1, 13:26 local time: lost run 2.** Another actor unloaded the model explicitly; the server
  log shows `ExplicitModelUnloadError`. Run 2 then ended with HTTP 400 `{"error":"Model unloaded."}`
  after 2223 ms, without generating a token. Its files are `a1_*`.
  - The log line at 13:26:54 (cached 770, uncached 0) is matched to that request by its time. This
    match is an inference.
  - The attempt makes no claim; the spec test `attempt_1_lost_run_2_and_claims_nothing` checks that.
- **Attempt 2, 13:28 local time: both runs executed.** The comparison below uses this attempt only.

## Records

Machine-readable: `run_records.csv`, one row per request, with all four requests. The ledger lines the
adapters produce for attempt 2 (`m_line`, format `cc1`) are asserted in the spec test
`the_two_records_give_these_ledger_lines`. They are not copied here.

The model id holds a `/`, which the ledger refuses as an id, so the ledger uses the alias
`qwen3-4b-thinking-2507`.

| field | run 1 (cold) | run 2 (warm) |
|---|---|---|
| reply id | chatcmpl-9pw82c8uyxw1pmii25nf9q | chatcmpl-eqkhkojnn2cp800m9q7c7k |
| HTTP status | 200 | 200 |
| prompt_tokens (reply) | 771 | 771 |
| completion_tokens (reply) | 482 | 380 |
| reasoning_tokens (reply) | 475 | 373 |
| cached / cache-read / cache-creation tokens (reply) | not reported | not reported |
| prompt tokens restored from cache (server log) | 1 | 770 |
| prompt tokens computed (server log) | 769 | 0 |
| cache class, from the reply (`cc_evidence_class`) | UNKNOWN | UNKNOWN |
| cache, from the server log | MISS | HIT |
| time to first token (`stats`) | 2955 ms | 40 ms |
| generation time (`stats`) | 9754 ms | 7762 ms |
| host total latency (curl) | 12759 ms | 7828 ms |
| tool calls / reused | 1 / 0 | 1 / 1 |
| context items sent / reused | 1 / 0 | 1 / 0 |
| cost | 0 micro-USD (known tariff 0, local) | 0 micro-USD |
| answer | `CC_SAVE_LATENCY` (check pass) | `CC_SAVE_LATENCY` (check pass) |
| content sha256 | eb2782ff... | eb2782ff... |
| reasoning sha256 | 4fde7ce2... | 040cc704... |

Full hashes are in `hashes.txt`.

## Comparison

| metric | delta | claim (contract) |
|---|---|---|
| input tokens, as the reply reports them | 0 (771 -> 771) | NO_SAVING (`MET_TOTAL_INPUT`) |
| processed input tokens, as the reply reports them | needs a cache-read field the reply does not have | NOT_MEASURED (`MET_INPUT`) |
| prompt tokens computed, server log | -769 (769 -> 0) | SAVED (server log, not the reply) |
| time to first token | -2915 ms (2955 -> 40) | SAVED |
| host total latency | -4931 ms (12759 -> 7828) | SAVED, but confounded |
| cost | 0 (0 -> 0) | NO_SAVING |
| tool-result reuse | 1 read avoided | 1 reuse |
| cache hit rate | from the replies: unknown (0 of 2 classified); from the server log: 1 of 2 requests | |

- **Why total latency is confounded.** The restored KV cache changed the decode. Run 2 generated 102
  fewer tokens: about 2 s at about 49 tokens/s.
  - The two cold runs (attempt 1 run 1 and attempt 2 run 1) are byte-identical in both answer and
    reasoning trace.
  - The warm run's reasoning trace differs, but its answer is the same.
  - So the 4931 ms mixes the prefill saving with a shorter generation. Only time to first token
    isolates the cache.
- **Semantic equivalence.** Yes for the answer: the same bytes, and the task check passed both times.
  No for the reasoning trace.
- **The tool-result saving.** The reuse saved one file read on the host. It saved no tokens: the
  request bytes are identical either way, so the same 771 prompt tokens were sent.

## What is measured, and what is not

- **Measured, once.** On this route, a repeat of an identical prompt is served from LM Studio's KV
  cache (770 of 770 tokens restored). Time to first token drops from 2955 ms to 40 ms.
  - This is one pair, so one observation, not a rate.
  - Cold time to first token varied between the attempts: 4184 ms in attempt 1, 2955 ms in attempt 2.
- **Not measured: input-token or cost savings.** The reply reports no cache field, and the local
  tariff is 0.
- **Not measured: any host integration.** The records are built in tests; no host writes a ledger.
- **Not measured: any other route.** NVIDIA, paid providers and others were not used.
- **Finding, fixed the same day.** `cc_fail_of(400, false)` classed the unload reply as
  `CC_FAIL_VALIDATION`, but the request was valid: the model was unloaded under it. The contract now
  reads the body too. `cc_fail_of_body` classes `Model unloaded` as `CC_FAIL_PROVIDER_STATE`, a
  transient fault that is retried once. The run spec's test `attempt_1_lost_run_2_and_claims_nothing`
  pins this.

## Effect on the local LM Studio path

- No configuration was changed. The run used `/api/v0/chat/completions` and read
  `/api/v0/models` and the server log.
- The warm-up loaded `qwen/qwen3-4b-thinking-2507` just in time. At the end it was still loaded,
  beside `qwen/qwen3-4b-2507`, which another actor manages.
- No credential was used or recorded. A grep of this directory for key, token and authorization
  patterns finds nothing.

## Report

```
RUN_1_STATUS: EXECUTED
RUN_2_STATUS: EXECUTED            (attempt 2; attempt 1 run 2 FAILED, HTTP 400 Model unloaded.)
TOOL_RESULT_REUSE: 1
MEASURED_SAVINGS: PARTIAL
SAVING_TYPE: PREFILL_LATENCY
TTFT_DELTA_MS: -2915              (2955 -> 40)
INPUT_TOKEN_DELTA: 0              (reply prompt_tokens 771 -> 771; server log uncached 769 -> 0)
COST_DELTA: NOT_APPLICABLE        (local route, known tariff 0)
CACHE_HIT_RATE: NOT_APPLICABLE    (replies report no cache field; the server log is an observation)
SAMPLE_SIZE: 1_PAIR
GENERALIZATION: NOT_ESTABLISHED
EVIDENCE: docs/t27os/cost-cache-runs/2026-11-07/, specs/t27os/cost_cache_run_2026_11_07.t27
HOST_INTEGRATION: NO
```

Total latency fell by 4931 ms, but that is not a clean cache effect: it mixes the prefill saving with
102 fewer generated tokens. Time to first token is the only clean metric. Nothing here is claimed for
another model, route or agent.
