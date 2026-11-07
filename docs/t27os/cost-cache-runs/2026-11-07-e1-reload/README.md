# E1 reload record (2026-11-07)

Refs #12951. Owner scope: "APPROVED: E1 only." Reload our model once, send NO request. Records
state for a future cold baseline. It measures nothing: no TTFT, no savings, no cache effect.

Status: DONE. Requests sent by this session: 0. IDLE_CONTROL not run, no P2, no spec/adapter/test/CI/host
change, nothing pushed.

## What was done

| item | value |
|------|-------|
| model | qwen/qwen3-4b-thinking-2507, arch qwen3, quantization 4bit (MLX), 2.12 GiB |
| command | `lms load qwen/qwen3-4b-thinking-2507 -c 8192 -y` |
| attempt 1 | 2026-11-07T13:35:00Z, rc 127, my shell did not split a variable, nothing ran |
| attempt 2 (the load) | start 2026-11-07T13:35:08Z, end 13:35:16Z, rc 0, "loaded in 8.02s" |
| context | loaded_context_length 8192; parallel 4 (LM Studio default) |
| host load average (1/5/15 min) | 6.26 6.06 6.35 at the load; 6.41 6.12 6.37 after |
| disk | 85 GiB free before and after |

Scope note: the owner wrote "our currently loaded model". Before the load our model was NOT loaded
(`pre_state.txt`: only the other actor's qwen/qwen3-4b-2507 was loaded). So this was a fresh load, not an
unload followed by a load. The other model was not touched and is still loaded.

## State before and after

- Before (`pre_state.txt`, 13:33:52Z): `lms ps` = qwen/qwen3-4b-2507 IDLE only. No engine process of ours.
- After (`post_state.txt`, `post_disk_proc.txt`): `lms ps` = both models IDLE, 8192 context, parallel 4.
  GET /api/v0/models: both "loaded". One new LM Studio child process (node utility, pid 99007, started
  with the load; the log names it as the engine worker). The pre-existing processes are unchanged.
- Server log (`new_log_lines.txt`, 16 lines added to the 11922-line log, 23 restore lines before and after):
  the lms-cli load calls, two disk-budget/store lines (below), the model listings. No POST, no
  completion, no "Prompt cache restore" line. The GET /api/v1/models lines are a poll by some client,
  not an inference request.

The two lines the load added:

    [disk_budget][INFO]: VLM prompt cache disk budget: stage=provisional cap_gib=21.55
    [cache_store][INFO]: VLM prompt cache disk store: lifetime=model_load storage=temporary cleanup=model_unload_or_process_exit

## Answers, each labelled

| question | answer | label |
|----------|--------|-------|
| reload performed | yes, one load of our model (fresh, it was not loaded) | FACT |
| requests sent by this session | 0 (no POST in the log slice; my only calls were lms load, lms ps, GET /api/v0/models) | FACT |
| restore line after the reload | none | FACT |
| a disk store was set up by this load | yes, "lifetime=model_load storage=temporary" | FACT (log line) |
| hot slot after reload | empty: the in-memory slot belongs to the generation thread, nothing has generated yet | LIKELY (source read, E3) |
| disk records after reload | none from earlier loads: the store is per model load and removed at unload; nothing generated since | LIKELY (log line plus source read) |
| where the temp store lives, whether it is empty | not found by a read-only look under the temp folders | UNKNOWN |
| application layer keeps or clears records on its own | not read | UNKNOWN |
| memory of the engine process | not recorded (no separate process matched before the load; the new node process was seen once, 34 MB rss at 42 s) | UNKNOWN |

## Is a cold baseline defined

State (a): our model freshly loaded, empty in-memory slot (LIKELY), a new temporary disk store
(FACT), no records written (LIKELY), 0 requests. This is a defined starting state. It is not yet a
measured cold baseline: no request has been sent, so there is no TTFT, and "clean" rests on the source
read. The first request after this load must not be called a clean cold baseline until a restore line
reading 0 cached tokens is seen for it (E1-send, not approved).

## Not inferred

No cache saving, no TTFT, no HOT_TRIM or DISK pooling, `server_cache_hit` unchanged, no claim that
768/2 is slower or faster than 770/0.

## Files

`pre_state.txt`, `load.txt` (spinner output stripped), `post_state.txt`, `post_disk_proc.txt`,
`new_log_lines.txt`. Home paths shortened to `~`.
