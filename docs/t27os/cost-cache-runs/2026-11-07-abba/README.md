# LM Studio post-flush gap A/B, ABBA repeat, 2026-11-07

The first gap A/B ([`../2026-11-07-gap/`](../2026-11-07-gap/README.md)) was inconclusive on direction
and did not reproduce the 1400-1800 ms magnitude. Its arms alternated (odd reps gap, even reps no
gap) on a host loaded at 98-196. This folder holds the repeat: arms counterbalanced in blocks of four
reps (gap, no-gap, no-gap, gap), 12 reps per arm, a host load gate at the start, and the decision
rules written to `protocol.txt` before the first send.

The question: does a 6 s gap between the end of the flush and the start of B change B's time to
first token (TTFT)?

Follow-up, done: [`../2026-11-07-dose/`](../2026-11-07-dose/README.md) varies the gap (0, 3, 6, 12 s).

The spec is `specs/t27os/cost_cache_lms_abba_2026_11_07.t27`.
- It passes 13/13 tests.
- Negative control: eight asserts were given a wrong value in a copy (pairs 144 became 143, the gap
  median 3178 became 3179, the capped-pairs count 81 became 80, the rep-number sum 150 became 151, the
  first run's lowest B load 11179 became 11178, the gap arm's load sum 41341 became 41342, the hit
  count 50 became 49, the A pair count 69 became 70). The copy failed 7 of 13, in the seven tests
  that hold those values. The copy was deleted.
- Its seal is `.trinity/seals/t27os_T27osCostCacheLmsAbba20261107.json`.

The request-validity guard it relies on is section 7 of `specs/t27os/cost_cache_adapters.t27`. The
verdict helpers are the idle spec's.

## Protocol

- **Model.** `qwen/qwen3-4b-thinking-2507`. It stayed loaded, beside `qwen/qwen3-4b-2507`, which
  another actor manages.
- **Files.** `request.json` and `warmup.json` are the anomaly run's files, byte for byte (sha256s in
  `hashes_requests.txt`: `5947416f...` and `19fdc022...`). max_tokens 4096 and 256, temperature 0,
  seed 27, no stream.
- **Twenty-five repetitions, r0 to r24, each of three sends, back to back (75 sends):**

  | step | sends | what it is |
  |---|---|---|
  | flush | `warmup.json` | another prompt, 23 tokens. No idle before it |
  | gap | `sleep 6` | only in the gap arm, after the flush |
  | B | `request.json` | the classify "cold" |
  | A | `request.json`, right after B | the classify "warm" |

  - **Gap arm (12 reps):** r1, r4, r5, r8, r9, r12, r13, r16, r17, r20, r21, r24. The gap realized
    between the end of the flush and B's pre-send time was 6 s in every one (`pre.txt`, 1 s
    resolution).
  - **No-gap arm (12 reps):** r2, r3, r6, r7, r10, r11, r14, r15, r18, r19, r22, r23. Realized gap 0.
  - **r0** primes the model and is left out of both arms.
  - **ABBA blocks:** reps 4b+1 to 4b+4, b = 0..5, in the order gap, no-gap, no-gap, gap. The arms have
    the same sum of rep numbers (150 and 150).
- **Start gate.** The 1-minute load average had to be below 50 when the run started: 18.73 at 16:13:26.
  The run itself (a model generating about 500 tokens per send) raises the load, so the gate applies
  at the start only. Load before every send is recorded and analysed as a covariate. No rep was
  dropped for load.
- **Rules fixed before the first send** (`protocol.txt`). Primary metric: B TTFT, r0 excluded, 12
  against 12. `pairs_above` is the number of the 144 (gap B, no-gap B) pairs with the gap B slower.
  - Direction YES: `pairs_above` >= 102 and the gap median above the no-gap median. NO: <= 42.
    Otherwise INCONCLUSIVE.
  - Magnitude YES: direction YES, the gap median in 1400-1800 ms and the no-gap median below 1000 ms.
    NO: direction YES and either bound fails. INCONCLUSIVE: direction not YES.
  - Secondary, not deciding: within-block differences, arm mean load, the B reps under load 50, the
    flush and A as placebo steps.
  - ROOT_CAUSE stays UNKNOWN even if the effect reproduces.
- **Each send.**
  `curl -s -H 'Content-Type: application/json' -o rN_STEP_reply.json -w '%{http_code} %{time_starttransfer} %{time_total}' --data-binary @FILE http://127.0.0.1:1234/api/v0/chat/completions`.
- **Before each send.** The time, the server log file and line count, and the load averages go to
  `pre.txt`. After each repetition `/api/v0/models` goes to `models_after_rN.json`.
- **Server log.** `~/.lmstudio/server-logs/2026-11/2026-11-07.{4,5,6,7}.log`, local time UTC+7. The
  lines of the window are copied to `log_lines_filtered.txt` (225 lines) and the run, restore and
  store lines to `server_log_cache_lines.txt` (171 lines). No token-stream text is kept.

## Validity, checked before any metric was read

| criterion | result | where |
|---|---|---|
| every chat send HTTP 200 | 75 of 75 | `curl.txt` |
| each send arrived in the server log | 75 `POST /api/v0/chat/completions` lines, 75 `Running chat completion` lines of this model, 75 `Prompt cache restore` lines | `log_lines_filtered.txt` |
| log order per send | POST, then run line, then restore line, each after the send's own pre-send position and before the next send's: 75 of 75 | `log_order_check.txt` |
| both models stayed loaded | `models_after_r0..r24.json`: both loaded each time. 0 load, unload, evict or error lines | same |
| host load and log position recorded before each send | 75 rows | `pre.txt` |
| no foreign model request in the window | 0 chat lines of another model. 47 `GET /api/v1/models` reads from another client (about every 30 s, no chat); 25 `GET /api/v0/models` reads are this runner's; 0 reads found a model not loaded | `log_lines_filtered.txt` |
| one protocol for all reps | one loop, the same two files | `curl.txt`, `hashes_requests.txt` |

- **The log rotations.** The server log rotated three times, at 16:13:54, 16:21:00 and 16:31:04, each
  time during a token stream: r0 B (send 1), r9 A (send 29) and r19 B (send 58). Each of the three
  has its POST, run and restore lines in the old file, after its pre-send position; the next send
  starts in the new file. So all three are **valid**.
  - The positions are recorded as `file:line`. The rule: a send is invalid alone if its POST, run
    line or restore line is missing or out of order; the run is not.
  - The spec test `every_send_is_attributable_across_three_log_rotations` checks all 75 triples,
    the three straddling sends, and three misordered ones.
- **The cache store.** It reported 21 times in the window, the same each time: 6 records, 216.0 of
  1152.0 MiB, 0.0 MiB evicted. Eviction is ruled out for this window.

## Confounds, kept as such

- **Host load was not controlled.** The gate (18.73) held at the start only. B ran at load 14.14 to
  107.05; 6 of the 24 measured B ran at 50 or more (r19 70.54, r20 67.95, r21 77.72, r22 107.05,
  r23 92.27, r24 59.79), three in each arm.
- **The ABBA order cancels a linear drift, not a periodic one.** A periodic effect with a period of
  four reps would not cancel.
- **The gap has a 1 s resolution.** All 12 gap reps realized 6 s.
- **The gap is an idle runner and an idle server.** The run cannot tell the sleep from the idle
  time of either side. The sleep itself is outside the TTFT and generation timings.
- **The other loaded model** is managed by another actor, and another client reads
  `/api/v1/models` about every 30 s.
- **The first gap run, on the same prompt, did not show the effect.** It ran at load 98-196 with
  alternating arms. Why the two runs differ is not known.
- **The flush and A are placebo steps.** The flush comes before the gap in its own rep and A comes
  after B, so the arm label cannot have acted on them the way it can on B.

## Results

TTFT and generation time come from the reply's `stats`, in ms. Curl total is `time_total` in ms,
rounded down. Load is the 1-minute average just before the send. Log is the line of the send's POST
as `file:line`. Server cache is the restore line's HIT or MISS.

| rep | step | arm | restored / computed | server cache | TTFT ms | generation ms | curl total ms | load | log |
|---|---|---|---|---|---|---|---|---|---|
| 0 | flush | prime | 1/21 | MISS | 13719 | 5627 | 19607 | 18.73 | 4:13433 |
| 0 | B | prime | 768/2 | HIT | 342 | 11333 | 11758 | 20.22 | 4:13728 |
| 0 | A | prime | 770/0 | HIT | 45 | 10263 | 10354 | 21.95 | 5:162 |
| 1 | flush | gap6 | 1/21 | MISS | 162 | 6372 | 6562 | 20.97 | 5:762 |
| 1 | B | gap6 | 768/2 | HIT | 1554 | 10614 | 12211 | 24.36 | 5:1054 |
| 1 | A | gap6 | 770/0 | HIT | 45 | 10914 | 10994 | 22.85 | 5:1607 |
| 2 | flush | nogap | 1/21 | MISS | 191 | 4749 | 4985 | 32.10 | 5:2205 |
| 2 | B | nogap | 768/2 | HIT | 287 | 10308 | 10622 | 36.49 | 5:2498 |
| 2 | A | nogap | 770/0 | HIT | 48 | 11174 | 11280 | 32.92 | 5:3049 |
| 3 | flush | nogap | 1/21 | MISS | 192 | 5588 | 5810 | 32.68 | 5:3649 |
| 3 | B | nogap | 768/2 | HIT | 345 | 12420 | 12832 | 31.34 | 5:3941 |
| 3 | A | nogap | 770/0 | HIT | 48 | 12196 | 12268 | 33.77 | 5:4492 |
| 4 | flush | gap6 | 1/21 | MISS | 246 | 6305 | 6604 | 34.82 | 5:5092 |
| 4 | B | gap6 | 768/2 | HIT | 1661 | 9474 | 11217 | 34.71 | 5:5384 |
| 4 | A | gap6 | 770/0 | HIT | 45 | 10919 | 10994 | 32.60 | 5:5938 |
| 5 | flush | gap6 | 1/21 | MISS | 308 | 6649 | 6975 | 29.77 | 5:6536 |
| 5 | B | gap6 | 768/2 | HIT | 1624 | 14907 | 16597 | 32.56 | 5:6828 |
| 5 | A | gap6 | 770/0 | HIT | 58 | 17143 | 17235 | 35.68 | 5:7381 |
| 6 | flush | nogap | 1/21 | MISS | 337 | 16262 | 16627 | 36.92 | 5:7981 |
| 6 | B | nogap | 768/2 | HIT | 606 | 33498 | 34173 | 38.29 | 5:8274 |
| 6 | A | nogap | 770/0 | HIT | 137 | 33672 | 33905 | 31.08 | 5:8827 |
| 7 | flush | nogap | 1/21 | MISS | 605 | 12119 | 12759 | 23.29 | 5:9427 |
| 7 | B | nogap | 768/2 | HIT | 308 | 18465 | 18827 | 25.38 | 5:9722 |
| 7 | A | nogap | 770/0 | HIT | 75 | 18555 | 18701 | 31.07 | 5:10273 |
| 8 | flush | gap6 | 1/21 | MISS | 296 | 9054 | 9504 | 25.99 | 5:10873 |
| 8 | B | gap6 | 768/2 | HIT | 1380 | 16373 | 17806 | 23.07 | 5:11167 |
| 8 | A | gap6 | 770/0 | HIT | 80 | 16748 | 16885 | 26.65 | 5:11719 |
| 9 | flush | gap6 | 1/21 | MISS | 321 | 8847 | 9214 | 24.25 | 5:12319 |
| 9 | B | gap6 | 768/2 | HIT | 1408 | 15302 | 16762 | 21.83 | 5:12611 |
| 9 | A | gap6 | 770/0 | HIT | 70 | 18556 | 18672 | 18.84 | 5:13164 |
| 10 | flush | nogap | 1/21 | MISS | 330 | 8647 | 9042 | 18.75 | 6:133 |
| 10 | B | nogap | 768/2 | HIT | 384 | 18162 | 18611 | 20.00 | 6:427 |
| 10 | A | nogap | 770/0 | HIT | 83 | 18504 | 18682 | 17.53 | 6:978 |
| 11 | flush | nogap | 1/21 | MISS | 323 | 8682 | 9056 | 14.58 | 6:1578 |
| 11 | B | nogap | 768/2 | HIT | 264 | 18156 | 18447 | 14.14 | 6:1871 |
| 11 | A | nogap | 770/0 | HIT | 60 | 18402 | 18538 | 14.50 | 6:2424 |
| 12 | flush | gap6 | 1/21 | MISS | 319 | 9510 | 9898 | 13.76 | 6:3024 |
| 12 | B | gap6 | 768/2 | HIT | 1455 | 18898 | 20396 | 16.52 | 6:3316 |
| 12 | A | gap6 | 770/0 | HIT | 89 | 21450 | 21607 | 20.15 | 6:3870 |
| 13 | flush | gap6 | 1/21 | MISS | 382 | 10528 | 10944 | 21.98 | 6:4470 |
| 13 | B | gap6 | 768/2 | HIT | 1894 | 22355 | 24261 | 19.33 | 6:4762 |
| 13 | A | gap6 | 770/0 | HIT | 137 | 23946 | 24213 | 33.99 | 6:5316 |
| 14 | flush | nogap | 1/21 | MISS | 400 | 12265 | 12721 | 37.17 | 6:5914 |
| 14 | B | nogap | 768/2 | HIT | 473 | 24879 | 25409 | 36.49 | 6:6208 |
| 14 | A | nogap | 770/0 | HIT | 120 | 25499 | 25696 | 28.99 | 6:6760 |
| 15 | flush | nogap | 1/21 | MISS | 296 | 11164 | 11487 | 26.17 | 6:7360 |
| 15 | B | nogap | 768/2 | HIT | 520 | 24760 | 25348 | 24.74 | 6:7654 |
| 15 | A | nogap | 770/0 | HIT | 108 | 26679 | 26838 | 21.96 | 6:8206 |
| 16 | flush | gap6 | 1/21 | MISS | 425 | 9626 | 10085 | 19.81 | 6:8806 |
| 16 | B | gap6 | 768/2 | HIT | 1725 | 20480 | 22326 | 15.78 | 6:9100 |
| 16 | A | gap6 | 770/0 | HIT | 159 | 26692 | 27023 | 18.12 | 6:9654 |
| 17 | flush | gap6 | 1/21 | MISS | 439 | 12035 | 12708 | 23.81 | 6:10254 |
| 17 | B | gap6 | 768/2 | HIT | 1417 | 25292 | 26855 | 19.79 | 6:10546 |
| 17 | A | gap6 | 770/0 | HIT | 103 | 26502 | 26693 | 20.80 | 6:11100 |
| 18 | flush | nogap | 1/21 | MISS | 456 | 14057 | 14692 | 21.56 | 6:11700 |
| 18 | B | nogap | 768/2 | HIT | 1075 | 28626 | 29908 | 31.42 | 6:11992 |
| 18 | A | nogap | 770/0 | HIT | 128 | 30344 | 30693 | 47.96 | 6:12546 |
| 19 | flush | nogap | 1/21 | MISS | 291 | 11704 | 12164 | 54.30 | 6:13146 |
| 19 | B | nogap | 768/2 | HIT | 886 | 28276 | 29344 | 70.54 | 6:13440 |
| 19 | A | nogap | 770/0 | HIT | 82 | 25655 | 25826 | 76.58 | 7:86 |
| 20 | flush | gap6 | 1/21 | MISS | 475 | 16639 | 17168 | 75.52 | 7:686 |
| 20 | B | gap6 | 768/2 | HIT | 2175 | 27924 | 30230 | 67.95 | 7:978 |
| 20 | A | gap6 | 770/0 | HIT | 252 | 32258 | 32710 | 56.83 | 7:1532 |
| 21 | flush | gap6 | 1/21 | MISS | 503 | 16724 | 17488 | 53.82 | 7:2134 |
| 21 | B | gap6 | 768/2 | HIT | 1842 | 25358 | 27323 | 77.72 | 7:2427 |
| 21 | A | gap6 | 770/0 | HIT | 83 | 28869 | 29063 | 90.30 | 7:2980 |
| 22 | flush | nogap | 1/21 | MISS | 466 | 11801 | 12535 | 98.82 | 7:3580 |
| 22 | B | nogap | 768/2 | HIT | 581 | 24655 | 25293 | 107.05 | 7:3875 |
| 22 | A | nogap | 770/0 | HIT | 90 | 27102 | 27256 | 96.57 | 7:4426 |
| 23 | flush | nogap | 1/21 | MISS | 316 | 11454 | 11996 | 97.11 | 7:5026 |
| 23 | B | nogap | 768/2 | HIT | 704 | 23466 | 24359 | 92.27 | 7:5321 |
| 23 | A | nogap | 770/0 | HIT | 116 | 27232 | 27545 | 74.23 | 7:5872 |
| 24 | flush | gap6 | 1/21 | MISS | 413 | 11312 | 11836 | 71.54 | 7:6472 |
| 24 | B | gap6 | 768/2 | HIT | 1474 | 21967 | 23586 | 59.79 | 7:6767 |
| 24 | A | gap6 | 770/0 | HIT | 98 | 23908 | 24115 | 46.44 | 7:7320 |

`run_records.csv` has one row per send (75 rows) with the reply id, the log file, lines and time, the
usage, the stop reason, the answer check, the request sha256 and the realized gap.

### The comparison, r0 excluded

| step | gap arm, in rep order (r1, r4, r5, r8, r9, r12, r13, r16, r17, r20, r21, r24), ms | no-gap arm, in rep order (r2, r3, r6, r7, r10, r11, r14, r15, r18, r19, r22, r23), ms | arms |
|---|---|---|---|
| B | 1554, 1661, 1624, 1380, 1408, 1455, 1894, 1725, 1417, 2175, 1842, 1474 (range 1380-2175, mean 1634, median 1589) | 287, 345, 606, 308, 384, 264, 473, 520, 1075, 886, 581, 704 (range 264-1075, mean 536, median 496.5) | **no overlap**: the slowest no-gap B (1075) is faster than the fastest gap B (1380). The gap B is slower in **144 of 144** pairs |
| flush | 162, 246, 308, 296, 321, 319, 382, 425, 439, 475, 503, 413 (range 162-503, mean 357) | 191, 192, 337, 605, 330, 323, 400, 296, 456, 291, 466, 316 (range 191-605, mean 350) | overlap. Gap slower in 76 of 144 pairs |
| A | 45, 45, 58, 80, 70, 89, 137, 159, 103, 252, 83, 98 (range 45-252, mean 102) | 48, 48, 137, 75, 83, 60, 120, 108, 128, 82, 90, 116 (range 48-137, mean 91) | overlap. Gap slower in 69 of 144 pairs |

- **Direction, by the pre-set rule: YES.** 144 of 144 pairs (the rule asks for 102 or more) and the
  gap median, 1589 ms, is above the no-gap median, 496.5 ms. Medians are the means of the 6th and
  7th smallest of 12; there are no ties.
- **Magnitude, by the pre-set rule: YES.** The gap median is in 1400-1800 ms and the no-gap median
  is below 1000 ms.
- **The stricter reading of the first run is not met.** That reading wanted every gap B in
  1400-1800 ms and every no-gap B in the hundreds of ms. Here 3 of 12 gap B are above 1800 ms (1842,
  1894, 2175), 1 of 12 is below 1400 ms (1380), and 1 of 12 no-gap B is above 1000 ms (1075). Read
  that way the result is direction-only.
- **Inside every block** the two gap B sum above the two no-gap B, and the fastest gap B is slower
  than the slowest no-gap B:

  | block (reps) | gap pair, ms | no-gap pair, ms | fastest gap B | slowest no-gap B |
  |---|---|---|---|---|
  | 0 (r1-r4) | 1554 + 1661 = 3215 | 287 + 345 = 632 | 1554 | 345 |
  | 1 (r5-r8) | 1624 + 1380 = 3004 | 606 + 308 = 914 | 1380 | 606 |
  | 2 (r9-r12) | 1408 + 1455 = 2863 | 384 + 264 = 648 | 1408 | 384 |
  | 3 (r13-r16) | 1894 + 1725 = 3619 | 473 + 520 = 993 | 1725 | 520 |
  | 4 (r17-r20) | 1417 + 2175 = 3592 | 1075 + 886 = 1961 | 1417 | 1075 |
  | 5 (r21-r24) | 1842 + 1474 = 3316 | 581 + 704 = 1285 | 1474 | 704 |

- **Host load, as a covariate.**
  - The gap arm ran on the less loaded host: mean B load 34.45 against 44.01. It was slower.
  - In the B reps under load 50 (9 gap, 9 no-gap) all 81 pairs still have the gap B slower.
  - A gap B at a low load (r13, 19.33) was slower (1894 ms) than a gap B at a high load (r21, 77.72;
    1842 ms). The busiest B of the run (r22, no-gap, load 107.05) took 581 ms, below every gap B.
  - Load was not controlled, so load is not ruled out as a contributor. It does not point the same
    way as the effect.
- **Generation and total time.** The B generation time was shorter in the gap arm (mean 19079 ms
  against 22139 ms) and the curl total too (20798 against 22764 ms). The 6 s sleep is outside both.
  Total latency is not a cache metric here. TTFT is.
- **Against the first gap run.** There the gap B was slower in 28 of 36 pairs with overlapping ranges
  (medians 2507 and 1235 ms). Here the medians are 1589 and 496.5 ms, both lower, and the lowest B load
  of that run (111.79) is above the highest here (107.05).

### What the replies say

- **Usage.** Every flush reply reports 23 prompt / 255 completion tokens and stops at max_tokens.
  Every B and A reply reports 771 / 492 (485 reasoning) and stops at end of sequence.
- **Answer and trace.** All 50 task replies carry the same answer, `CC_SAVE_LATENCY` (check pass),
  content sha256 `eb2782ff...`, and the one reasoning trace `9848d41c...` the classify, anomaly, idle
  and gap runs produced. All 25 flush replies share content `01ba4719...`. So neither the gap nor the
  restored cache changed the decode. Full hashes are in `hashes_replies.txt`.
- **Cache field.** No reply reports a cache field, so the cache evidence comes from the server log
  only: MEDIUM confidence, adjacent line per send. The restore was identical in all 25 reps: flush
  1 / 21 (MISS), B 768 / 2 (HIT), A 770 / 0 (HIT). That is 50 HIT lines of 75, an observation of one
  prompt on one host, not a rate.

## What is shown

- **Direction, by the pre-set rule: YES.** The gap B was slower than the no-gap B in 144 of 144
  pairs, in the median (1589 against 496.5 ms), in every ABBA block, and in the 81 pairs under
  load 50. The two arms' ranges do not overlap (1380-2175 against 264-1075 ms).
- **Magnitude, by the pre-set rule: YES.** Gap median 1589 ms, no-gap median 496.5 ms. The strict
  reading (every B in its band) is not met.
- **A cache miss does not explain a slow B.** Every B had the same 768 / 2 restore, HIT, and nothing
  was evicted. A B of 2175 ms and a B of 264 ms restored the same 768 tokens.
- **The effect is on B only.** The flush and A, placebo steps, are not separated by the arm label
  (76 and 69 of 144 pairs).
- **B and A were the same bytes** and carried the same trace and answer in every rep.
- **The first gap run did not show it.** Two runs on the same prompt, host and model disagree; this
  one is counterbalanced and ran on a lighter host, which is a reason to trust it more, not a proof.

## What is not shown

- **A cause.** The server log gives counts, not a mechanism. The A/B varied the gap after the flush
  and nothing else on purpose, but the host load was not held. The effect is a gap-before-B effect,
  not a mechanism: KV-cache state, LM Studio scheduling, host power or clock state, the idle time of
  the runner and host-load noise all stay open. ROOT_CAUSE: UNKNOWN.
- **That a 6 s gap is needed.** Not shown for other gaps. A shorter gap, a longer one, or any
  sleep at all could do the same. The run cannot tell the sleep from the idle time.
- **That the effect holds on a busy host.** The first gap run, at load 98-196, did not show it.
- **A cache-hit rate**, a token-level prefix hash (the server reports counts only), or anything for
  another model, route or agent. Generalization: not established.

## Effect on the local LM Studio path

- **Configuration.** Nothing was changed, and nothing was loaded or unloaded.
- **Requests.** The run sent 75 requests to `/api/v0/chat/completions`, read `/api/v0/models` 26
  times (once before r0, once after each rep), and read the server log.
- **Credentials.** None was used or recorded.

## Report

```
ABBA_STATUS: COMPLETE
HTTP_200_COUNT: 75
TOTAL_SENDS: 75
MODEL_REQUESTS_IN_LOG: 75
MODEL_LOAD_STATE: both models loaded after every rep, 0 load or unload lines, 0 evicted
LOG_ROTATION_EVENTS: 3
R0_EXCLUDED: YES
GAP_ARM_TTFT: B 1554, 1661, 1624, 1380, 1408, 1455, 1894, 1725, 1417, 2175, 1842, 1474 ms
NO_GAP_ARM_TTFT: B 287, 345, 606, 308, 384, 264, 473, 520, 1075, 886, 581, 704 ms
PAIRS_SLOWER: 144/144
DIRECTION_VERDICT: YES
MAGNITUDE_VERDICT: YES   (pre-set rule: gap median 1589 ms in 1400-1800, no-gap median 496.5 ms
                          under 1000; the strict every-B-in-band reading is not met)
ROOT_CAUSE: UNKNOWN
NEXT_ACTION: run a gap dose-response (0, 3, 6, 12 s) in ABBA-style blocks, 12 reps per arm, each rep
             started only when the 1-minute load is below 50, waiting before the flush and never
             between the flush and B; rules written before the first send
```
