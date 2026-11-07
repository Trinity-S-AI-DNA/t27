# Attempt 1 of the anomaly A/B: invalid run (HTTP 415)

This attempt measured nothing about the cache. It is kept as an invalid-run record. No cache, time to
first token, token, latency or root-cause figure may be taken from it.

- **What was sent.** Six repetitions of flush -> B -> A, the same as the valid rerun one folder up,
  at 14:21:36-14:21:37 local time (UTC+7).
- **What went wrong.** The chat sends had no `Content-Type: application/json` header. LM Studio
  answered every one with HTTP 415:
  `{"error":{"message":"Unsupported Media Type. POST requests must use 'application/json'", ...}}`.
- **What reached the model.** Nothing. The server log grew from line 9991 to 10273 in the window.
  Every new line belongs to one of the six `GET /api/v0/models` replies that the runner read between
  repetitions. There is no `Running chat completion` line and no `Prompt cache restore` line.
- **Model state.** Both models stayed `loaded` in all six `models_after_r*.json`.
- **Host load.** One reading, 36.69 (1 min), repeated for every send: all 18 sends finished in about
  one second.

Files: `curl.txt` (status and curl timings, all 415), `pre.txt` (time, log line count and load
before each send), `r*_reply.json` (the 415 bodies), `models_after_r*.json`.

The guard that makes this a refusal rather than a measurement is `rv_request_valid` in
`specs/t27os/cost_cache_adapters.t27` (section 7). The spec test
`attempt_1_was_http_415_and_is_not_evidence` in `specs/t27os/cost_cache_lms_anomaly_2026_11_07.t27`
checks it on these 18 sends.

```
RUN_STATUS: INVALID
REASON: HTTP 415 due to missing Content-Type header
REQUESTS_SENT: 18
MODEL_REQUESTS_RECEIVED: 0
CACHE_EVIDENCE: NONE
TTFT_EVIDENCE: NONE
CONCLUSION: NO_CACHE_CONCLUSION
```
