# LM_STUDIO_RESTORE_SEMANTICS (2026-11-07)

Refs #12951. Docs only. Two read-only inputs: (a) the 465 restore lines already on disk under
`docs/t27os/cost-cache-runs/` (six folders: abba, anomaly, dose, fine, gap, idle); (b) E3, the
LM Studio MLX engine source, read on the owner's word of 2026-11-07 (section 3). Nothing was sent
to LM Studio, no model was reloaded, no spec, test or CI file was touched, no host was written.

This note does NOT claim: a measured saving; a production-ready cache; that a restore is a time
saving; that 770/0 versus 768/2 shows more than the source and the logs show. MEASURED_SAVINGS
stays NOT_MEASURED. `server_cache_hit` keeps its meaning (section 5).

Labels used below: FACT = stated by the source or the logs; LIKELY = follows from source plus logs
but was not traced in the running process; UNKNOWN = neither shows it.

## 1. Observed fields

The server log prints, right after each `Running chat completion` line:

    [coordinator][INFO]: Prompt cache restore: cached_tokens=N uncached_tokens=N lifetime_efficiency=P%

| form  | request           | log messages | cached | uncached | prompt_tokens |
|-------|-------------------|--------------|--------|----------|---------------|
| flush | warmup.json       | 1            | 1      | 21       | 23            |
| B     | request.json      | 2            | 768    | 2        | 771           |
| A     | request.json      | 2            | 770    | 0        | 771           |

- 155 lines per form, 465 in all. Every folder holds only the cycle flush, B, A; no other value
  appears.
- B and A are the same file: `request_sha256` 5947416f...63ca11e3 on both, recorded per send.
  Same model, same `max_tokens` 4096, temperature 0, seed 27. Only the server state before the
  send differs (before B it holds the flush, before A it holds B).
- In all three forms `cached + uncached = prompt_tokens - 1`. The final prompt token is outside
  both numbers, so A's `uncached_tokens=0` does not mean no prefill: at least one token is still
  computed.
- `[cache_store] VLM prompt cache disk usage: used_mib=216.0 cap_mib=1152.0
  lifetime_evicted_mib=0.0 records=6 lifetime=model_load`: 15 lines, all identical. The store
  does not grow or evict while the cycle runs.
- The reply carries no cache field: `usage` has none, and `stats` holds tokens_per_second,
  time_to_first_token, generation_time, stop_reason only.
- The words HIT and MISS are ours (`server_cache_hit`: HIT when cached > uncached, MISS
  otherwise, UNKNOWN when both are 0). The server never prints them.
- TTFT does not follow the counts. Fine run (48 reps), ms: B min 291, median 553, max 2393; A
  min 52, median 84, max 251. ABBA run (24 reps): B min 264, median 1380, max 2175; A min 45,
  median 89, max 252. Every B in both runs logged 768/2, so the B of 264 ms and the B of 2175 ms
  have the same restore line.

## 2. Readings, status after E3

The readings were written before the source was read (this table replaces the earlier one).

| id | reading | status after E3 |
|----|---------|-----------------|
| H1 | Live-slot prefix reuse: the server keeps the last conversation and reuses the longest common prefix | SUPPORTED for A (770/0) and for the flush (1/21): the hot slot, loaded by trimming. Cannot give B (the slot holds the flush) |
| H2 | Stored-record restore, block-granular: B restores from records, 768 = 3 x 256 | SUPPORTED for B. Block size 256 is a source constant (FACT), no longer a guess |
| H3 | One mechanism for both B and A, differing only in granularity | REFUTED by the source: two sources with two granularities (hot: any length, token-exact; disk: multiples of 256) |
| H4 | The line counts tokens matched, not compute avoided; a restore may be cheap or costly | STANDS. Source: hot costs a trim, disk costs reading records back. Whether either beats a cold prefill is unmeasured; no cold run exists |
| H5 | The B slowdown is not a cache effect (thinking-model start, host load, GPU state, the 2 s gap effect) | STANDS as open |
| H6 | The B slowdown is the disk-restore cost (reading about 108 MiB of records, rebuilding the cache) | NEW, LIKELY in direction, UNKNOWN in size: it cannot explain a spread of 264 to 2175 ms at one restore line by itself |

## 3. E3: what the engine source says (read-only)

Source read: LM Studio backend `mlx-llm-mac-arm64-apple-metal-advsimd` 1.14.0, vendored Python
`mlx_engine` under `~/.lmstudio/extensions/backends/vendor/_amphibian/app-mlx-generate-mac14-arm64@42/`
(the `@39` copy has an identical `prompt_cache` directory). Under `mlx_engine/model_kit/batched_vision/`:
`model_kit.py`, `request_lifecycle.py`, and in `prompt_cache/` the files `coordinator.py`,
`cache_store.py`, `restore_planner.py`, `chunks.py`, `blob_store.py`, `types.py` (constants only).
Also the model `config.json` (Qwen3-4B-Thinking-2507-MLX-4bit: 36 layers, 8 KV heads, head_dim
128, bfloat16). Not read: `records.py`, `disk_budget.py`, `image_spans.py`, the mlx-vlm cache
classes (including the trim routine), the LM Studio application layer that calls the engine, the
compiled binaries. Which engine copy the running process uses was read from the backend directory,
not checked on the process. The log label "VLM prompt cache" comes from this module even for a
text model; that is a naming fact, not a vision path.

### 3.1 The restore code path

1. A request is prepared (`model_kit.py`, prepare step); the coordinator's `restore` runs on the
   cache I/O thread before the request is inserted for generation.
2. Hot plan: the coordinator takes the single hot entry (and empties the slot: every new request
   consumes it). The plan is the longest common prefix of the new prompt and the entry's tokens,
   capped at prompt length - 1, at any length.
3. If the hot entry covers exactly prompt - 1 and holds exactly those tokens, it is used at once.
4. Otherwise the disk plan is made: the longest chain of stored chunks whose rolling key (previous
   key, token ids, image fingerprint) matches, with chunk end <= prompt - 1. The chunk size is
   `DEFAULT_PREFIX_CHUNK_SIZE = 256`, so disk coverage is a multiple of 256.
5. Choice: disk if it is strictly longer than hot; otherwise hot. Any failure counts as a miss and
   the prompt is recomputed.
6. A hot restore trims the held cache back to the common prefix (dropping the previous reply and
   anything else beyond it); a disk restore loads each chunk's safetensors records from the
   temporary blob file, rebuilds the cache objects, assembles them and evaluates on the I/O
   thread.
7. The count is logged: hit = restored prefix length (0 if nothing), prefill = prompt - 1,
   miss = prefill - hit. `lifetime_efficiency` is 100 x running sum of hit / running sum of
   (hit + miss) since model load (`record_restore_tokens`). Generation then starts from the
   restored prefix; only tokens after it are prefilled.

### 3.2 The save side

- Disk chunks are saved during prefill, when a 256-token boundary is crossed beyond the restored
  prefix. A prompt of 771 tokens yields floor(770 / 256) = 3 chunks. When the restore already
  covers the boundary, nothing new is saved (this fits records=6 and 216.0 MiB constant).
- On finishing, the completed cache (prompt plus the generated reply) is put in the hot slot only
  if that request was the only active one and nothing was queued or restoring. Otherwise the slot
  is cleared. It is also cleared when the generation thread exits (unload).
- The blob store is one temporary file (`lifetime=model_load`, removed on unload or exit),
  least-recently-used eviction under a cap (1152 MiB here).
- The only two callers of the slot-clearing routine are the finish path with the keep flag off and
  the generation thread's exit. The prompt-cache module has no timer, TTL or idle expiry.

### 3.3 FACT / LIKELY / UNKNOWN

| item | label | statement |
|------|-------|-----------|
| line text and counts | FACT | cached = restored prefix length; uncached = (prompt - 1) - cached; the final prompt token is in neither |
| `lifetime_efficiency` | FACT | running ratio of restored to total counted tokens since model load; not per request |
| what is restored | FACT | per-layer key/value cache state for the first N prompt tokens; their prefill is skipped |
| two sources | FACT | the hot slot (live cache object, any prefix length, trimmed) and disk records (256-token chunks) |
| 768 = 3 x 256 | FACT | chunk size is a source constant; chunk ends are capped at prompt - 1 |
| second number | FACT | a remainder, not a measure of compute |
| restore is "hit" | FACT in the code's own words | the engine names restored tokens `hit_tokens`; that is its term for tokens, not a statement about time |
| restore reuses computation | FACT | restored tokens are not prefilled again; generation starts after the restored prefix |
| no idle expiry in the module | FACT | grep and callers: no timer path; slot cleared only on non-keep finish or exit |
| keep rule | FACT | slot refilled only when the finished request was the sole active one |
| flush 1/21 | LIKELY | the hot slot (A's cache) trimmed to the single first token the two prompts share; no disk chunk exists below 256 tokens |
| B 768/2 | LIKELY | the slot holds the flush (1 shared token); disk offers 768 > 1; so disk wins and 3 records are read back |
| A 770/0 | LIKELY | the slot holds B's cache (prompt + reply); common prefix 770 = cap; the entry is longer, so it is trimmed; disk offers 768, not longer; hot wins |
| record size | LIKELY | 36 layers x 8 KV heads x 128 x 256 tokens x 2 (K,V) x 2 bytes = 36.000 MiB; six records = 216.0 MiB, the logged value. Fits unquantised bf16 KV |
| form from the log | LIKELY | cached not a multiple of 256 means the hot slot; a multiple of 256 below prompt - 1 probably means disk (a hot prefix could coincide) |
| A-like becomes disk form under overlap | LIKELY | a second request in flight on the same model clears the slot, so the next restore would be disk (768/2); untested, no send was approved |
| restore time is inside TTFT | LIKELY | restore happens before the request is inserted, so it precedes the first token; not traced |
| restore is faster than a cold prefill | UNKNOWN | no cold run; hot is a trim, disk is a read of about 108 MiB plus rebuild; neither has been timed against 770 cold tokens |
| why B TTFT is 264 to 2175 ms at one line | UNKNOWN | candidates: temp-file read (page cache or not), memory pressure, the other model on the GPU, the I/O thread busy with saves; none shown |
| the other 3 of 6 records | UNKNOWN | this prompt gives 3 chunks; the other 3 came from a prompt with at least 768 tokens since model load |
| the 2 s gap step of the fine run | UNKNOWN | the engine module has no time-based path, so it is not a slot or store expiry here; the application layer was not read |
| a switch to disable or clear the cache | UNKNOWN | not looked for in the application layer |

### 3.4 The ten questions

1. What exactly is restored: the KV cache state for the first N prompt tokens (FACT).
2. KV state, stored record, or both: both. The hot slot is a live KV cache; disk chunks are stored
   records. The line does not say which one served the request (FACT).
3. The two numbers: restored prefix length, and the remainder of prompt - 1 (FACT).
4. Restore implies a cache hit: in the engine's own accounting restored tokens are "hit tokens"
   (FACT). That is not a time saving; our HIT label is a different, ratio-based label.
5. Restore implies reuse of computation: yes for the restored tokens (FACT); the net time effect
   includes the restore's own cost and is UNKNOWN.
6. Why A restores 770/0 right after B: the slot holds B's finished cache and is trimmed (LIKELY).
7. Why B restores 768/2 after the flush: the slot holds the flush, so the disk chunks serve it
   (LIKELY).
8. 768 = 3 x 256: supported, a source constant (FACT).
9. Conditions that make a restore faster or slower: hot form is a trim, no read (LIKELY fast);
   disk form scales with chunks read and bytes (about 36 MiB per chunk, 3 chunks), runs on the
   same I/O thread that writes saves, and depends on the temp file being in page cache and on
   memory and GPU load (UNKNOWN in size). A request overlapping the previous one clears the slot
   (LIKELY).
10. What a valid R4 pair measures: time from request to first token for a cold send (empty slot
    and empty store) against a restored send of the same bytes, by source form (section 4).

## 4. Proposed R4 paired protocol for MET_LATENCY (design, not frozen, not run)

R4 (contract line 29): a saving is a paired measurement, a baseline and a comparable follow-up of
the same task, model, route and max_tokens, both passing the task's own check; otherwise no claim.

Two limits of what the repo can express today, stated rather than patched:

- `MET_LATENCY` is the summed total request latency of a run (`M_LATENCY_MS`). On this task that
  is about 10 s, dominated by decode (about 9.8 s against a TTFT of 0.3 s in the sample row). A
  restore changes prefill only, so a total-latency pair mostly measures decode noise. TTFT is the
  quantity that can move, and the adapters have no TTFT metric. The protocol records both: TTFT
  (`stats.time_to_first_token`) as the primary read, total latency as the contract's metric.
- `cc_claim` is a single-pair rule (`f < b` is SAVED). With a B TTFT spread of 8 times, one pair
  proves nothing. The repeated-pair rule below lives in the frozen protocol, not in the contract.

Design (revised after E3):

- Task: request.json, model qwen/qwen3-4b-thinking-2507, same route, max_tokens 4096, temperature
  0, seed 27, no stream. Task's own check: a predicate on the reply text fixed before the first
  send. If none can be fixed, the verdict is capped at NOT_MEASURED (R4).
- Pair classes follow the two sources and are never pooled: HOT_TRIM (A-like, 770/0) and DISK
  (B-like, 768/2). The baseline is COLD: empty slot and empty store, which for identical bytes
  needs a model reload (the store is removed on unload). A different first token (E4) gives a
  miss but not the same bytes: a probe, not an R4 pair.
- One cycle per reload, giving one baseline and two follow-ups: reload, flush (to take the first-use
  cost of the load out of the cold send), COLD B (expect 0/770), A (HOT_TRIM, expect 770/0),
  flush, B (DISK, expect 768/2). 12 cycles, so 12 reloads of our model only (the other actor's
  model stays). Contrasts: COLD vs HOT_TRIM, COLD vs DISK. The two contrasts share each cycle's
  cold send, so they are dependent and reported separately.
- Gap: none (0 s) in every arm. The 2 s gap effect is an unexplained confound; the source shows no
  cache expiry behind it, which makes it a reason to keep gaps out, not a result. IDLE_CONTROL is
  held; this protocol neither adds a gap factor nor depends on its outcome.
- Load average recorded before every send; load gate below 50 before the first flush of a cycle.
- Validity: only sends that pass `rv_request` and `rv_run_valid` count (JSON header, HTTP 200, run
  line in the log); `m_metric` refuses any run with a failed request. The log line must show the
  intended form (cold: cached 0; HOT_TRIM: 770/0; DISK: 768/2) or the pair is reported as
  OFF_FORM and kept in the table.
- Rule (same house rule as the fine run): pairs_above = the number of the 144 (cold, restored)
  pairs in which cold is slower. SAVED_OBSERVED if pairs_above >= 102 and the cold median is
  above; NO_SAVING if pairs_above <= 42; INCONCLUSIVE otherwise. Primary metric TTFT;
  MET_LATENCY read beside it with the same rule. A verdict is a statement about this host, this
  model, this task. A within-cycle sign rule (12 pairs per contrast) is an alternative to settle
  at freeze time.
- Not claimed by any outcome: a cause, a production cache, savings for another route or model,
  savings under concurrent traffic (the keep rule clears the slot then).
- Freeze: the rules are hashed (sha256) and the hash is stamped before the first send; nothing is
  read before the last send returns. Run only on the owner's word.

## 5. Host integration, and whether it is justified

Not justified yet. A host would record `server_cache = HIT` as evidence. The source now shows the
label covers two different mechanisms (a trim of a live cache and a read of stored records), and no
cold run exists, so the label has no demonstrated time meaning. `server_cache_hit` is unchanged and
is not made to track TTFT.

If a cold baseline later shows a real difference, the smallest design is:

- Decisions stay in pure, tested `.t27`: `ce_from_log` already parses the restore line, and
  `rv_run_valid`, `m_begin`..`m_end`, `m_line` already build the `cc1` record. No new parser.
- One `@extern` host file only for what pure `.t27` cannot do: take the log file size before the
  request, send the request to `/api/v0/chat/completions`, read the log bytes appended since, and
  hand that text and the reply to the pure functions. The `keys_host.t27` pattern applies; the
  host spec cannot run its tests under `t27c` and is tested with `t27b`.
- A source-form field next to HIT/MISS (HOT_TRIM versus DISK, inferred from the log as in 3.3)
  becomes justified only if the cold baseline shows the two forms differ in cost. That is a
  change to the adapters and needs its own approval; it is not made here.

Until then the right state is: do not connect the cache to this host.

## 6. Probes and open items

| id | probe | status | what the source changes |
|----|-------|--------|-------------------------|
| E1 | Cold control: load the model, record state, send NO request | DONE 2026-11-07T13:35Z, load only, 0 requests ([record](cost-cache-runs/2026-11-07-e1-reload/README.md)) | Our model was not loaded, so this was a fresh load. The log shows a new temporary disk store with `lifetime=model_load`; no restore line. Hot slot empty and no records: LIKELY, not observed. No TTFT, nothing measured |
| E1-send | Send B once after a fresh load | DONE 2026-11-07T13:44Z, one request ([record](cost-cache-runs/2026-11-07-e1-reload/E1_SEND.md)) | Restore line 0/770 (0.00%), TTFT 3927 ms at host load 8.8, 36 MiB disk record after prefill. One calibration point, not a distribution; the fresh cold state is spent. 0/770 does not exclude a disk cache |
| E2 | Length probe: about 900 prompt tokens after the flush | not approved, not run | Prediction is now sharp: cached 768, uncached n - 1 - 768 (block 256). It would confirm that the running engine matches the source read, nothing more |
| E3 | Read the engine source | DONE 2026-11-07 (this note) | Replaces H2's block question with a fact |
| E4 | Cold twin (first token differs) | not approved, not run | Shows the miss path without a reload; different bytes, so a probe only |

Remaining unknowns: the cost of a disk restore against a cold prefill; why B TTFT spreads 264 to
2175 ms; the other 3 stored records; the application layer (any time-based clear, any cache
switch); that the running process uses the source read here.

Other holds: IDLE_CONTROL (rules not frozen, not run; no P2 prefetch group); host integration;
seals wait for a master-built `t27c`; Claude Code savings wait for usage fields.
