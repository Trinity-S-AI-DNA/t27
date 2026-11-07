# LM_STUDIO_RESTORE_SEMANTICS (2026-11-07)

Refs #12951. Docs only. Read-only analysis of the 465 restore lines already on disk under
`docs/t27os/cost-cache-runs/` (six folders: abba, anomaly, dose, fine, gap, idle). Nothing was
sent to LM Studio for this note. No LM Studio documentation or source was read: every statement
comes from our own logs and records. No spec, test or CI file was touched, and no host was written.

This note does NOT claim: a measured saving; a production-ready cache; that a restore is a cache
hit; that 770/0 versus 768/2 shows a cause. MEASURED_SAVINGS stays NOT_MEASURED.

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
  Same model, same `max_tokens` 4096, temperature 0, seed 27. Content, system text, tools and
  history are identical; only the server state before the send differs (before B it holds the
  flush, before A it holds B).
- In all three forms `cached + uncached = prompt_tokens - 1` (1+21 = 22 = 23-1; 768+2 = 770 =
  771-1). So `uncached` is a remainder, not an independent measure, and the final prompt token is
  outside both numbers. A's `uncached_tokens=0` does not mean no prefill: at least that one token
  is still computed.
- `lifetime_efficiency` moves by about 0.01 pp per line: up after B and A, down after the flush
  (98.09, 98.10, 98.11, 98.10, 98.11, ...). That fits a running ratio of cached to cached+uncached
  since model load. The ratio is not verified; it is not a per-request value.
- `[cache_store] VLM prompt cache disk usage: used_mib=216.0 cap_mib=1152.0
  lifetime_evicted_mib=0.0 records=6 lifetime=model_load`: 15 lines, all identical. The store does
  not grow or evict while the cycle runs. The word VLM is unexplained (the model is a text model).
- The reply carries no cache field: `usage` has none, and `stats` holds tokens_per_second,
  time_to_first_token, generation_time, stop_reason only. The restore line is the only cache signal.
- The words HIT and MISS are ours (`server_cache_hit`: HIT when cached > uncached, MISS
  otherwise, UNKNOWN when both are 0). The server never prints them.
- TTFT does not follow the counts. Fine run (48 reps), ms: B min 291, median 553, max 2393; A
  min 52, median 84, max 251. ABBA run (24 reps): B min 264, median 1380, max 2175; A min 45,
  median 89, max 252. Every B in both runs logged 768/2, so the B of 264 ms and the B of 2175 ms
  have the same restore line.

## 2. Readings, with evidence for and against

| id | reading | for | against / untested |
|----|---------|-----|--------------------|
| H1 | Live-slot prefix reuse: the server keeps the last conversation and reuses the longest common prefix | A: the slot holds B, the prompts are equal, 770 = all but the last token. Flush: 1 shared token with the prior request | B: the slot holds the flush, so H1 predicts 1, not 768. H1 alone cannot be the whole story |
| H2 | Stored-record restore, block-granular: B restores from a record in the cache store, in blocks (768 = 3 x 256) | B reaches 768 though the slot holds the flush; records=6 exists; 768 is not all-but-last (770) | The block size is not known: 768 is also a multiple of 128, 64, 32. Whether B reads a record is inferred, not seen. Constant records=6 and 216 MiB over 15 lines does not say which record was read |
| H3 | Both B and A come from one mechanism (stored records), A differing only in granularity of the last block | none specific | A is token-exact (770) while B is not (768); one mechanism with one granularity would give both the same cut. Needs H2 plus an extra rule for A |
| H4 | The line counts tokens matched in the key, not compute avoided: a restore may be cheap (state in memory) or costly (state loaded from the store) | TTFT gap of 3 to 10 times for a 2-token difference in remainder; prefilling 3 tokens (B) against 1 (A) cannot cost hundreds of ms | No cold run was ever recorded, so the cost of a restore cannot be separated from the cost of a miss |
| H5 | The B slowdown is not a cache effect at all (thinking-model start, host load, GPU state, the 2 s gap effect of the fine run) | B-A TTFT disjoint in 6 of 6 anomaly reps; the magnitude of 1448 to 1755 ms was not reproduced; load is a live confound | The effect is tied to the restore form by construction (every B is 768/2), so the form cannot be separated from the position in the cycle |

Reading by question (the seven items asked):

1. Meaning of "Prompt cache restore": the server's statement that it supplied state for `cached`
   prompt tokens before computing the rest. That is a reuse of stored state; the line does not say
   from where (slot or store) or at what cost. Unknown beyond that.
2. Why A is 770/0 and B is 768/2: not content (byte-identical requests), not message count (both
   2). The state before the send differs. H1 explains A, not B; H2 explains B, not A. Together
   (A from the live slot, B from a block-cut record) they fit all 465 lines, but the cut is a
   guess until E2 below.
3. The second number: the remainder `prompt_tokens - 1 - cached`, derived, final token excluded.
   It is not "tokens computed" (computed = uncached + 1 at least).
4. Restore implies a cache hit, KV-state reuse, or neither: it implies KV-state reuse for the
   counted prefix (the server's own word is restore). It does not imply a hit in the sense of work
   saved: nothing recorded shows the cost of the same send without the restore. Hit = UNKNOWN.
5. Is `server_cache_hit` valid: as a label for "most of the prompt was restored" yes. As a hit
   (time or compute saved) not established. As a predictor of speed no: one class HIT covers two
   forms (770/0 and 768/2) whose TTFT differs 3 to 10 times, and one form whose TTFT varies 8
   times. It also folds H1 and H2 into one word. No change is made to the adapters here.

## 3. What would tell the readings apart

| id | probe | prediction by reading | cost / owner |
|----|-------|-----------------------|--------------|
| E1 | Cold control: unload and load the model (store lifetime is model_load), then send B once | If the log shows 0/770, the 768 of every B came from state that survives the flush (H2, H4 testable); it also gives the missing cold TTFT. If it shows a restore anyway, the store is not cleared by load and H2's lifetime is wrong | Reload of our model only; the other actor's qwen3-4b-2507 stays. Owner or host action |
| E2 | Length probe: a new request file of about 900 prompt tokens (system text padded), sent after the flush | Block 256: cached 768, uncached n-1-768. Block 128, 64 or 32: cached 896, uncached n-1-896. Token-exact: n-1 (this contradicts the observed 768 for B) | Needs the owner word; the file is a new data file, a probe not a savings task |
| E3 | Reading the engine's own source for the line text and the block size | Settles H2's block size and what `lifetime_efficiency` is | Read-only; no send |
| E4 | Cold twin (see 4): a request whose first token differs, sent in place of the reload | cached <= 1 in the log shows the miss path without a reload; TTFT of that is the cold baseline | Different bytes: a probe of the effect size, not a claim under R4 |

E1 and E4 supply the missing control. E2 and E3 settle the block question. None of them is run.

## 4. Proposed R4 paired protocol for MET_LATENCY (design, not frozen, not run)

R4 (contract line 29): a saving is a paired measurement, a baseline and a comparable follow-up of
the same task, model, route and max_tokens, both passing the task's own check; otherwise no claim.

Two limits of what the repo can express today, stated rather than patched:

- `MET_LATENCY` is the summed total request latency of a run (`M_LATENCY_MS`). On this task that
  is about 10 s, dominated by decode (generation about 9.8 s against a TTFT of 0.3 s in the
  sample row). A restore changes prefill only, so a total-latency pair mostly measures decode
  noise. TTFT is the quantity that can move, and the adapters have no TTFT metric. The protocol
  therefore records both: TTFT as the primary read, total latency as the contract's metric.
- `cc_claim` is a single-pair rule (`f < b` is SAVED). With a B TTFT spread of 8 times, one pair
  proves nothing. The repeated-pair rule below lives in the frozen protocol, not in the contract.

Design:

- Task: request.json (B file), model qwen/qwen3-4b-thinking-2507, same route, max_tokens 4096,
  temperature 0, seed 27, no stream. Task's own check: a predicate on the reply text fixed before
  the first send. If none can be fixed, the verdict is capped at NOT_MEASURED (R4).
- Pairs: baseline = cold (E1 reload, the only comparable-bytes baseline; E4 twin only as a probe),
  follow-up = restored. Two follow-up classes, never pooled: B-like (restore after the flush,
  768/2) and A-like (restore right after the same request, 770/0). Contrasts: COLD vs B-like,
  COLD vs A-like.
- Gap: none (0 s) in every arm. The 2 s gap effect is a live unexplained confound and IDLE_CONTROL
  is held; this protocol neither adds a gap factor nor depends on its outcome.
- Size: 12 pairs per contrast, send order balanced across blocks (the order table is fixed in the
  frozen protocol), load average recorded before every send, load gate below 50 before the flush.
- Validity: only sends that pass `rv_request` and `rv_run_valid` count (JSON header, HTTP 200, run
  line in the log); `m_metric` refuses any run with a failed request. The log line must show the
  intended form (cold: cached <= 1; B-like: 768/2; A-like: 770/0) or the pair is reported as
  OFF_FORM and kept in the table.
- Rule (same house rule as the fine run): pairs_above = number of the 144 (cold, restored) pairs
  in which cold is slower. SAVED_OBSERVED if pairs_above >= 102 and the cold median is above;
  NO_SAVING if pairs_above <= 42; INCONCLUSIVE otherwise. Primary metric TTFT; MET_LATENCY read
  beside it with the same rule. A verdict is a statement about this host, this model, this task.
- Not claimed by any outcome: a cause, a production cache, savings for another route or model.
- Freeze: the rules are hashed (sha256) and the hash is stamped before the first send; nothing is
  read before the last send returns. Run only on the owner's word.

## 5. Minimum host integration design, and whether it is justified

Not justified yet. A host would record `server_cache = HIT` as evidence, and section 2 shows the
word has no demonstrated meaning on this server: no cold run exists and the label covers two forms
that differ 3 to 10 times in TTFT. Building a host first would put an unvalidated label into the
cost record.

If E1 and E4 later show a real cold/restore difference, the smallest design is:

- Decisions stay in pure, tested `.t27`: `ce_from_log` already parses the restore line, and
  `rv_run_valid`, `m_begin`..`m_end`, `m_line` already build the `cc1` record. No new parser.
- One `@extern` host file is needed, and only for what pure `.t27` cannot do: take the log file
  size before the request, send the request to `/api/v0/chat/completions`, read the log bytes
  appended since, and hand that text and the reply to the pure functions. The `keys_host.t27`
  pattern (decisions in a tested spec, host does I/O only) applies; the host spec cannot run its
  tests under `t27c` and is tested with `t27b`.
- The host adds a form field next to HIT/MISS (770/0 versus 768/2) only if E2 or E3 confirm the
  two paths are different mechanisms. That is a change to the adapters and needs its own
  approval; it is not made here.

Until then the right state is: do not connect the cache to this host.

## 6. Open items

- E1, E2, E4: owner word needed (E1 reloads our model). Default: not run.
- E3: read-only, no send, may start without the owner word. Default: not started.
- IDLE_CONTROL: rules not frozen, not run. No P2 prefetch group.
- Seals: wait for a master-built `t27c`. Claude Code savings: wait for usage fields.
