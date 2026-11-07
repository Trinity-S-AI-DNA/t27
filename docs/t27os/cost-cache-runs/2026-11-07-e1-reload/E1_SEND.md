# E1_SEND report (2026-11-07)

Refs #12951. Owner scope: "APPROVED: E1_SEND_ONLY." One B request, right after the fresh load recorded in
[README.md](README.md). Calibration point, one request. No A, no flush, no repeat, no IDLE_CONTROL, no P2,
no spec/adapter/test/CI/host change, nothing pushed.

## Result

Classification: **CLEAN_COLD_BASELINE** by the owner's criterion (the restore line shows 0 cached tokens).
It is one calibration point, not a distribution, and 0/770 does not prove that no disk cache exists.

| field | value |
|-------|-------|
| sent_at | 2026-11-07T13:44:27Z (20:44:27 local), 8 min 11 s after the load ended (13:35:16Z) |
| requests sent | 1, HTTP 200 |
| request_sha256 | 5947416f89f0d8016fc5ae6ff378ca8be521164ffe06d8634f01fd4663ca11e3 (request.json of the 2026-11-07 run, byte for byte) |
| reply sha256 | 1eed08e4ca4550238f9aa6d809f65af9611b355f43d3d2d3bff2a7862804b17f |
| model | qwen/qwen3-4b-thinking-2507, qwen3, 4bit, MLX runtime 1.14.0, context 8192, parallel 4 |
| settings | temperature 0, seed 27, max_tokens 4096, no stream |
| restore_line | `Prompt cache restore: cached_tokens=0 uncached_tokens=770 lifetime_efficiency=0.00%` |
| cached_tokens / uncached_tokens | 0 / 770 |
| prompt_tokens / completion_tokens | 771 / 492 (485 reasoning) |
| ttft_ms | 3927 (`stats.time_to_first_token`) |
| generation_time | 9.533 s, 51.6 tokens/s, stop_reason eosFound |
| total_latency_ms | 13601 (curl time_total; non-streaming, so first byte equals total) |
| answer | `CC_SAVE_LATENCY`, correct for the task |
| host load at send (1/5/15 min) | 8.80 7.58 7.14 (it was 6.26 6.06 6.35 at the load) |
| disk | 84 GiB free |

## Pre-send checks

Recorded in `pre_send.txt` at 13:44:22Z: both models IDLE, so nothing in flight; server log 12036 lines, 23 restore
lines (unchanged since the load), 0 POST since the load record; request sha256 matches the earlier runs.

## Server log, what the request added

Excerpt in `send_log_excerpt.txt` (482 per-token "Accumulated" lines dropped, nothing else). Cache lines:

    20:44:28 Prompt cache restore: cached_tokens=0 uncached_tokens=770 lifetime_efficiency=0.00%
    20:44:31 VLM prompt cache disk usage: used_mib=36.0 cap_mib=22067.9 lifetime_evicted_mib=0.0 records=1 lifetime=model_load
    20:44:41 VLM prompt cache disk budget: stage=final target_tokens=8,192 desired_gib=1.12 cap_gib=1.12 limiter=max_kv_size

Prompt processing started at 20:44:28 and reached 99.9% at 20:44:31 (about 3 s), which matches the TTFT.
The restore counter reads 23 -> 24 restore lines in the log; its lifetime_efficiency is 0.00%, the first
request of this model load.

## What this says

- The fresh load was cold in the engine's own terms: nothing was restored for this request (FACT, log line).
  So no hot trim and no disk record from the earlier life of this load or of the previous load was reused.
- After the cold prefill the log shows one disk record of 36 MiB (`records=1`) at the end of prefill. That is
  one 256-token chunk; no further `cache_store` line appeared before the request ended, so the record count
  after the whole request is not observed here (UNKNOWN).
- The "Reasoned for 75659.98 seconds" log line is an engine quirk, not a duration; it is not used.

## Limits and not inferred

One cold TTFT (3927 ms) is a calibration point at host load 8.8, a higher load than at the load step; it is
not a distribution and it carries the load confound known from the fine-dose run. Not inferred: no cache
saving, no comparison with A or with a disk-restored B, no pooling of HOT_TRIM and DISK forms, no claim that
0/770 excludes a disk cache, no claim about R4. `server_cache_hit` is unchanged.

## State now

The model is still loaded, and the hot slot now holds this request's completed cache (LIKELY, source read E3);
the temporary disk store holds at least one 36 MiB record. The fresh cold state is spent: a second B would be
a hot-trim or disk case, not cold. Any further cold point needs another reload, a separate owner word.

## Files

`pre_send.txt`, `send_curl.txt`, `send_reply.json`, `send_log_excerpt.txt`. Home paths shortened to `~`.
