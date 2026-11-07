# R4 shakedown report (2026-11-07)

Refs #12951. Owner scope: "APPROVED: R4_SHAKEDOWN_CYCLE." ONE cycle from the stamped protocol text, not one
of the 12, not a measurement, not a savings claim. No spec, adapter, test, CI or host change, nothing pushed.

Verdict: **CLEAN** (S1 to S6 of protocol section 12 met; one note on S1, below).
The full 12-cycle run is **not** started and needs the owner's separate word.

| field | value |
|---|---|
| protocol sha256 | `4b53bf4e6f900690af75f096cd22aff3d51a70137b1ba365862a461902437db3` (stamp copied to `shakedown/stamp.txt`) |
| launch | `caffeinate -i zsh <(sed -n '/^# RUNNER_BEGIN/,/^# RUNNER_END/p' protocol.txt) 1 shakedown`, from this folder |
| START / RUN_COMPLETE | 21:11:59 / 21:12:51 local (UTC+7), 52 s |
| model | `qwen/qwen3-4b-thinking-2507` only; `qwen/qwen3-4b-2507` untouched, still IDLE |
| gate | load 6.42 6.53 6.61, wait 0 s, 88025500 KiB free (about 84 GiB) |
| reload | unload 21:11:59 (about 3 s), load started 21:12:02, loaded 21:12:10; lms says 8.02 s |
| abort | no (`abort.txt` absent) |

## Preflight P1 to P8

All passed before the launch (details in the session report): stamp matches `protocol.txt`; request and warmup
hashes `5947416f89f0d801...` and `19fdc022db96a0ef...`; runner `zsh -n` rc 0 under `caffeinate`; argument and
full-run guards behave; our model loaded and idle, no foreign request in flight; disk and load inside the gate.

## Per send (plumbing evidence only, never a contrast)

Restore line = `cached_tokens / uncached_tokens` from the one log line in the send's slice.
TTFT is `stats.time_to_first_token` (seconds in the reply). Total latency is curl `time_total`.
Load is the 1/5/15-minute average read before the send.

| send | HTTP | restore | class | TTFT s | total s | load before |
|---|---|---|---|---|---|---|
| f1 | 200 | 0 / 22 | flush, as expected | 0.382 | 5.052 | 6.54 6.55 6.61 |
| b1 | 200 | 1 / 769 | COLD | 2.944 | 12.405 | 7.13 6.67 6.65 |
| a | 200 | 770 / 0 | HOT_TRIM | 0.039 | 7.620 | 10.10 7.38 6.91 |
| f2 | 200 | 1 / 21 | flush, as expected | 0.164 | 5.013 | 9.94 7.39 6.92 |
| b2 | 200 | 768 / 2 | DISK | 0.337 | 9.550 | 10.18 7.48 6.95 |

Gaps between sends: f1 to b1 0.060 s, b1 to a 0.051 s, a to f2 0.052 s, f2 to b2 0.049 s. Generation:
b1 9.399 s / 482 tokens, a 7.555 s / 380, b2 9.194 s / 492; prompt 771 tokens each. Flush replies stopped at
the 255-token cap. The answers of b1, a and b2 contain `CC_SAVE_LATENCY`. Reply sha256 prefixes: f1
`24716ca94d7c`, b1 `e71a30affb28`, a `1528c0ea1c4b`, f2 `7022c8c5c89f`, b2 `82c3e1616a3d`.

## Checks

| check | result |
|---|---|
| S1 | `RUN_COMPLETE` is the last line of `steps.txt`, no `abort.txt`. The exit code itself was not captured; the prompt returned after RUN_COMPLETE (note) |
| S2 | gate 1 line; pre, post, curl, timing 5 lines each; 5 replies; stamp present; lms shows unload and load; ps shows both models IDLE |
| S3 | 5 of 5 HTTP 200; every reply carries `stats.time_to_first_token` |
| S4 | each slice holds exactly one POST and one restore line, no foreign client |
| S5 | b1 COLD (1/769, the LIKELY form of section 2), a HOT_TRIM, b2 DISK; flush lines as expected |
| S6 | all gaps below 0.5 s |

## Findings (reported, none failed a check)

- **b1 form.** 1/769, not the 0/770 seen once in E1_SEND. Both are COLD in section 2 (X <= 1, X + Y = 770). The
  protocol already allows both; no change.
- **Log rotation.** The server log rotated during b2 (`2026-11-07.17.log` to `2026-11-07.18.log`). The b2 slice
  is taken by line positions across the two files and holds one POST and one restore line; the post position
  sits in the new file (line 275). The runner records file name and line, so the slice is recoverable.
- **Load.** The 1-minute load rose from 6.54 to about 10 during the cycle (max step between consecutive sends
  2.97, below the 5 of LOAD_JUMP). Our own inference is a plausible cause; not tested.
- **Not compared.** b1 TTFT 2.944 s versus the E1_SEND cold point 3927 ms are different positions and loads;
  no inference.

## Not inferred

No cache saving, no TTFT comparison, no HOT_TRIM or DISK pooling. The single cycle is not counted anywhere.
`server_cache_hit` unchanged, MEASURED_SAVINGS = NOT_MEASURED. IDLE_CONTROL, P2, E2, E4 held.

## State now

Our model is loaded and idle (the last request was b2; the next cycle of a full run begins with an unload and a
load, so nothing here reaches it). Host load 8.70 7.49 6.99, 82 GiB free. Nothing pushed.

## Files (`shakedown/`)

`stamp.txt`, `gate.txt`, `pre.txt`, `post.txt`, `curl.txt`, `timing.txt`, `steps.txt`, `ps.txt`, `lms.txt`,
five `c1_*_reply.json`. `lms.txt` had the spinner output stripped; the raw file sha256 was
`7f2a65b02b09a2bf6c7f427aae8002cdcb6b4d9c8280170f1e197bad9444f36a` (8072 bytes).
