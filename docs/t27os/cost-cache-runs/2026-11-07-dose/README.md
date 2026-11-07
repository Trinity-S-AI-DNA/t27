# LM Studio post-flush gap dose-response, 2026-11-07

The ABBA repeat ([`../2026-11-07-abba/`](../2026-11-07-abba/README.md)) found B slower after a 6 s gap
than with no gap, in 144 of 144 pairs. This folder holds the follow-up that varies the gap: 0, 3, 6
and 12 s between the end of the flush and the start of B, 12 reps per arm, arms ordered in 12 blocks
of four by a balanced Latin square, a host load gate before every flush, and the decision rules
written to `protocol.txt` before the first send.

The question: does B's time to first token (TTFT) change with the length of the gap, and what shape
does the change take?

Follow-up, done: [`../2026-11-07-fine/`](../2026-11-07-fine/README.md) varies the gap finely (0, 1, 2, 3 s).

The spec is `specs/t27os/cost_cache_lms_dose_2026_11_07.t27`.
- It passes 10/10 tests. Its helpers reuse the anomaly, idle and ABBA specs' constants and verdict
  functions (`ba_direction`, `ba_magnitude`, `id_order_ok`).
- Negative control: one assert was given a wrong value in a copy (the 0 s arm's B TTFT sum 5501 became
  5502). The copy failed 1 of 10, in the test that holds the value. The copy was deleted. The tests
  also carry in-file controls: five shape-rule cases, five verdict-boundary cases, the misordered log
  triples, and a non-dose step that must not be separated.
- Its seal is `.trinity/seals/t27os_T27osCostCacheLmsDose20261107.json`.

## Protocol

- **Model.** `qwen/qwen3-4b-thinking-2507`. It stayed loaded, beside `qwen/qwen3-4b-2507`, which
  another actor manages.
- **Files.** `request.json` and `warmup.json` are the earlier runs' files, byte for byte (sha256s in
  `hashes_requests.txt`: `5947416f...` and `19fdc022...`). max_tokens 4096 and 256, temperature 0,
  seed 27, no stream.
- **Forty-nine repetitions, r0 to r48, each of three sends (147 sends), back to back.** Each rep:
  load wait (if needed), flush, sleep (the dose), B, A.

  | step | what it is |
  |---|---|
  | load wait | before the flush only, until the 1-minute load is below 50. Never between the flush and B |
  | flush | `warmup.json`, another prompt, 23 tokens |
  | dose | `sleep` of 0, 3, 6 or 12 s after the flush, before B. This is the treatment |
  | B | `request.json`, the classify "cold" |
  | A | `request.json`, right after B, the classify "warm" |

- **Arms.** g0, g3, g6, g12 (the dose in seconds), 12 reps each. r0 primes the model (dose 0) and is
  left out of every arm. Reps 1-48 are 12 blocks of four (reps 4b+1 to 4b+4), one rep of each arm per
  block. Block b uses row (b mod 4) of the Williams square `0132 / 1203 / 2310 / 3021` (arm index
  0 = g0, 1 = g3, 2 = g6, 3 = g12). Every arm follows every other arm 3 times inside the blocks, and
  the arms have the same sum of rep numbers (294 each).
- **Load gate.** Before the flush of every rep the 1-minute load had to be below 50. The runner polls
  every 5 s and waits up to 900 s. The wait was 0 s in all 49 reps. The readings at the gate were
  9.09 to 45.77.
- **Rules fixed before the first send** (`protocol.txt`). Primary metric: B TTFT, r0 excluded, 12
  against 12. `pairs_above` is the number of the 144 (X B, Y B) pairs with the X B slower.
  - Direction YES: `pairs_above` >= 102 and the X median above the Y median. NO: <= 42. Otherwise
    INCONCLUSIVE. Reported for each dose over g0 (D3, D6, D12) and for the steps S2 (g6 over g3) and S3
    (g12 over g6).
  - Shape, the first rule that holds: NONE (none of D3, D6, D12 is YES); GRADED (S2 and S3 YES); STEP
    (D3 YES and neither S2 nor S3 YES); LATE_STEP (D3 not YES, S2 YES, S3 not YES); OTHER.
  - Magnitude, on the 6 s arm only: YES if D6 is YES, the g6 median is in 1400-1800 ms and the g0
    median is below 1000 ms; NO if D6 is YES and a bound fails; INCONCLUSIVE otherwise.
  - Secondary, no verdict: medians and median differences to g0, within-block comparison, host load,
    cache restore, generation and total latency, the flush and A as placebo steps.
  - ROOT_CAUSE stays UNKNOWN whatever the verdicts.
- **Each send.**
  `curl -s -H 'Content-Type: application/json' -o rN_STEP_reply.json -w '%{http_code} %{time_starttransfer} %{time_total}' --data-binary @FILE http://127.0.0.1:1234/api/v0/chat/completions`.
- **Before each send.** The time, the server log file and line count, and the load averages go to
  `pre.txt`. After each rep `/api/v0/models` goes to `models_after_rN.json`.
- **Server log.** `~/.lmstudio/server-logs/2026-11/2026-11-07.{7..12}.log`, local time UTC+7, run
  17:06:35-17:50:18. The lines of the window are copied to `log_lines_filtered.txt` (441 lines: POST,
  run and restore per send). No token-stream text is kept.

## Validity, checked before any metric was read

| criterion | result | where |
|---|---|---|
| every chat send HTTP 200 | 147 of 147 | `curl.txt` |
| each send arrived in the server log | 147 `POST /api/v0/chat/completions` lines, 147 `Running chat completion` lines of this model, 147 `Prompt cache restore` lines | `log_lines_filtered.txt` |
| log order per send | POST, then run line, then restore line, each after the send's own pre-send position and before the next send's: 147 of 147 | `log_order_check.txt` |
| both models stayed loaded | `models_after_r0..r48.json`: both loaded each time. 0 load, unload or evict lines | same |
| load and log position recorded before each send | 147 rows | `pre.txt` |
| no foreign model request in the window | 0 chat lines of another model | `log_lines_filtered.txt` |
| one protocol for all reps | one loop, the same two files | `curl.txt`, `hashes_requests.txt` |

- **The log rotations.** The server log rotated five times, at sends 12, 41, 70, 98 and 127 (r4 flush,
  r13 A, r23 B, r32 A, r42 B), each time while that send's tokens streamed or just after its lines.
  Each of the five has its POST, run and restore lines in the old file, after its pre-send position;
  the next send starts in the new file. So all five are **valid**. Sends per pre-send log file 7 to
  12: 13, 29, 29, 28, 29, 19.
  - The positions are recorded as `file*1000000 + line`. A send is invalid alone if its POST, run or
    restore line is missing or out of order; the run is not.
  - The spec test `every_send_is_attributable_across_five_log_rotations` checks all 147 triples, the
    five straddling sends with their positions, and three misordered controls.

## Confounds, kept as such

- **The dose is also idle time.** The runner and the server both sit idle during the sleep. The run
  cannot tell the sleep from the idle time of either side, and the 0 s arm is the only arm with no
  idle.
- **Host load was gated at the start of each rep only.** The model generates about 500 tokens per
  send and the load moved during the rep. Load was not randomized and is not controlled.
- **The realized gap has a 1 s resolution** (`pre.txt`). g0 read 0 s in 11 reps and 1 s in one (r12);
  g3 read 3 s in 11 and 4 s in one (r48); g6 and g12 read as asked in all 12.
- **The Williams order cancels first-order carry-over and a linear drift, not a periodic one.**
- **The other loaded model** is managed by another actor.
- **The ABBA repeat is not an independent replication of this run:** the same prompt and host an
  hour earlier.
- **The flush and A are placebo steps.** They have no dose in front of them in their own rep.

## Results

TTFT and generation time come from the reply's `stats`, in ms. Curl total is `time_total` in ms,
rounded down. Load is the 1-minute average just before the send (the reading at the gate for a flush).
Log is the file and line of the send's POST. Server cache is the restore line's HIT or MISS.

| rep | step | arm | restored / computed | server cache | TTFT ms | generation ms | curl total ms | load | log |
|---|---|---|---|---|---|---|---|---|---|
| 0 | flush | prime | 1/21 | MISS | 12890 | 5047 | 18232 | 9.09 | 7:8148 |
| 0 | B | prime | 768/2 | HIT | 319 | 10290 | 10662 | 10.34 | 7:8443 |
| 0 | A | prime | 770/0 | HIT | 74 | 9823 | 9938 | 11.96 | 7:8994 |
| 1 | flush | g0 | 1/21 | MISS | 171 | 6246 | 6439 | 12.03 | 7:9594 |
| 1 | B | g0 | 768/2 | HIT | 342 | 10754 | 11176 | 14.11 | 7:9886 |
| 1 | A | g0 | 770/0 | HIT | 49 | 10561 | 10641 | 19.40 | 7:10437 |
| 2 | flush | g3 | 1/21 | MISS | 184 | 4886 | 5101 | 19.87 | 7:11035 |
| 2 | B | g3 | 768/2 | HIT | 415 | 10540 | 10994 | 18.35 | 7:11329 |
| 2 | A | g3 | 770/0 | HIT | 84 | 10243 | 10481 | 19.32 | 7:11881 |
| 3 | flush | g12 | 1/21 | MISS | 199 | 4560 | 4796 | 19.68 | 7:12479 |
| 3 | B | g12 | 768/2 | HIT | 1505 | 12316 | 13927 | 16.78 | 7:12773 |
| 3 | A | g12 | 770/0 | HIT | 81 | 12842 | 12977 | 17.86 | 7:13326 |
| 4 | flush | g6 | 1/21 | MISS | 247 | 6717 | 6986 | 17.31 | 7:13924 |
| 4 | B | g6 | 768/2 | HIT | 2140 | 10827 | 13036 | 15.71 | 8:149 |
| 4 | A | g6 | 770/0 | HIT | 50 | 14783 | 14858 | 15.86 | 8:702 |
| 5 | flush | g3 | 1/21 | MISS | 215 | 5649 | 5880 | 19.25 | 8:1300 |
| 5 | B | g3 | 768/2 | HIT | 435 | 12401 | 12863 | 18.07 | 8:1594 |
| 5 | A | g3 | 770/0 | HIT | 54 | 13026 | 13117 | 17.97 | 8:2145 |
| 6 | flush | g6 | 1/21 | MISS | 308 | 8045 | 8427 | 17.39 | 8:2744 |
| 6 | B | g6 | 768/2 | HIT | 1828 | 33988 | 35907 | 18.60 | 8:3038 |
| 6 | A | g6 | 770/0 | HIT | 117 | 34991 | 35152 | 15.59 | 8:3591 |
| 7 | flush | g0 | 1/21 | MISS | 612 | 15488 | 16131 | 12.06 | 8:4192 |
| 7 | B | g0 | 768/2 | HIT | 350 | 16214 | 16581 | 11.43 | 8:4486 |
| 7 | A | g0 | 770/0 | HIT | 121 | 16720 | 16926 | 11.85 | 8:5037 |
| 8 | flush | g12 | 1/21 | MISS | 325 | 8645 | 9039 | 10.84 | 8:5637 |
| 8 | B | g12 | 768/2 | HIT | 2489 | 18305 | 21303 | 10.01 | 8:5932 |
| 8 | A | g12 | 770/0 | HIT | 104 | 17702 | 17906 | 14.82 | 8:6483 |
| 9 | flush | g6 | 1/21 | MISS | 329 | 8562 | 8983 | 19.09 | 8:7083 |
| 9 | B | g6 | 768/2 | HIT | 1660 | 13928 | 15635 | 20.76 | 8:7378 |
| 9 | A | g6 | 770/0 | HIT | 62 | 16561 | 16648 | 16.31 | 8:7929 |
| 10 | flush | g12 | 1/21 | MISS | 275 | 8710 | 9014 | 13.86 | 8:8529 |
| 10 | B | g12 | 768/2 | HIT | 1350 | 9288 | 10692 | 13.92 | 8:8821 |
| 10 | A | g12 | 770/0 | HIT | 47 | 15778 | 15848 | 14.25 | 8:9375 |
| 11 | flush | g3 | 1/21 | MISS | 381 | 8415 | 8826 | 13.14 | 8:9973 |
| 11 | B | g3 | 768/2 | HIT | 1895 | 14164 | 16145 | 12.08 | 8:10267 |
| 11 | A | g3 | 770/0 | HIT | 54 | 18673 | 18777 | 10.10 | 8:10818 |
| 12 | flush | g0 | 1/21 | MISS | 336 | 9963 | 10354 | 15.69 | 8:11418 |
| 12 | B | g0 | 768/2 | HIT | 622 | 20680 | 21357 | 26.80 | 8:11711 |
| 12 | A | g0 | 770/0 | HIT | 73 | 19690 | 19796 | 31.43 | 8:12264 |
| 13 | flush | g12 | 1/21 | MISS | 288 | 9102 | 9422 | 30.28 | 8:12862 |
| 13 | B | g12 | 768/2 | HIT | 1503 | 17355 | 18929 | 31.00 | 8:13156 |
| 13 | A | g12 | 770/0 | HIT | 62 | 20250 | 20375 | 26.75 | 8:13710 |
| 14 | flush | g0 | 1/21 | MISS | 257 | 9183 | 9457 | 23.43 | 9:459 |
| 14 | B | g0 | 768/2 | HIT | 432 | 20404 | 20872 | 20.65 | 9:751 |
| 14 | A | g0 | 770/0 | HIT | 60 | 18203 | 18300 | 16.63 | 9:1304 |
| 15 | flush | g6 | 1/21 | MISS | 281 | 9531 | 9836 | 15.05 | 9:1903 |
| 15 | B | g6 | 768/2 | HIT | 1458 | 20304 | 21873 | 13.54 | 9:2197 |
| 15 | A | g6 | 770/0 | HIT | 88 | 22367 | 22541 | 15.93 | 9:2748 |
| 16 | flush | g3 | 1/21 | MISS | 392 | 10543 | 10998 | 13.00 | 9:3348 |
| 16 | B | g3 | 768/2 | HIT | 1865 | 24552 | 26475 | 12.31 | 9:3643 |
| 16 | A | g3 | 770/0 | HIT | 165 | 23776 | 24066 | 41.60 | 9:4196 |
| 17 | flush | g0 | 1/21 | MISS | 372 | 10200 | 10660 | 38.57 | 9:4794 |
| 17 | B | g0 | 768/2 | HIT | 349 | 20168 | 20569 | 36.35 | 9:5089 |
| 17 | A | g0 | 770/0 | HIT | 92 | 20765 | 20898 | 29.95 | 9:5640 |
| 18 | flush | g3 | 1/21 | MISS | 263 | 7929 | 8214 | 28.79 | 9:6240 |
| 18 | B | g3 | 768/2 | HIT | 1510 | 16661 | 18214 | 26.63 | 9:6532 |
| 18 | A | g3 | 770/0 | HIT | 100 | 23383 | 23544 | 26.24 | 9:7086 |
| 19 | flush | g12 | 1/21 | MISS | 396 | 10509 | 10993 | 40.49 | 9:7686 |
| 19 | B | g12 | 768/2 | HIT | 1522 | 14530 | 16100 | 35.17 | 9:7980 |
| 19 | A | g12 | 770/0 | HIT | 80 | 21344 | 21473 | 34.57 | 9:8532 |
| 20 | flush | g6 | 1/21 | MISS | 349 | 9484 | 9878 | 43.79 | 9:9132 |
| 20 | B | g6 | 768/2 | HIT | 1417 | 14896 | 16371 | 38.84 | 9:9424 |
| 20 | A | g6 | 770/0 | HIT | 54 | 17705 | 17797 | 44.12 | 9:9977 |
| 21 | flush | g3 | 1/21 | MISS | 310 | 9943 | 10308 | 33.57 | 9:10576 |
| 21 | B | g3 | 768/2 | HIT | 1671 | 16163 | 17954 | 32.39 | 9:10870 |
| 21 | A | g3 | 770/0 | HIT | 154 | 18047 | 18262 | 30.40 | 9:11423 |
| 22 | flush | g6 | 1/21 | MISS | 269 | 7999 | 8287 | 22.66 | 9:12021 |
| 22 | B | g6 | 768/2 | HIT | 1651 | 17192 | 18912 | 20.46 | 9:12316 |
| 22 | A | g6 | 770/0 | HIT | 96 | 20435 | 20771 | 22.09 | 9:12867 |
| 23 | flush | g0 | 1/21 | MISS | 354 | 9486 | 9933 | 20.48 | 9:13467 |
| 23 | B | g0 | 768/2 | HIT | 370 | 20448 | 20944 | 18.80 | 9:13759 |
| 23 | A | g0 | 770/0 | HIT | 134 | 21308 | 21537 | 15.29 | 10:418 |
| 24 | flush | g12 | 1/21 | MISS | 396 | 10340 | 10887 | 15.43 | 10:1018 |
| 24 | B | g12 | 768/2 | HIT | 1583 | 18549 | 20324 | 13.58 | 10:1310 |
| 24 | A | g12 | 770/0 | HIT | 62 | 16595 | 16679 | 11.66 | 10:1864 |
| 25 | flush | g6 | 1/21 | MISS | 280 | 9302 | 9600 | 9.81 | 10:2464 |
| 25 | B | g6 | 768/2 | HIT | 1498 | 15576 | 17126 | 9.45 | 10:2756 |
| 25 | A | g6 | 770/0 | HIT | 125 | 20982 | 21229 | 8.68 | 10:3309 |
| 26 | flush | g12 | 1/21 | MISS | 289 | 10121 | 10470 | 12.81 | 10:3910 |
| 26 | B | g12 | 768/2 | HIT | 1736 | 17647 | 19452 | 13.25 | 10:4202 |
| 26 | A | g12 | 770/0 | HIT | 88 | 19210 | 19371 | 14.17 | 10:4755 |
| 27 | flush | g3 | 1/21 | MISS | 303 | 9515 | 9844 | 12.55 | 10:5356 |
| 27 | B | g3 | 768/2 | HIT | 1146 | 18939 | 20121 | 11.89 | 10:5648 |
| 27 | A | g3 | 770/0 | HIT | 55 | 19442 | 19517 | 16.00 | 10:6201 |
| 28 | flush | g0 | 1/21 | MISS | 503 | 9915 | 10438 | 16.41 | 10:6799 |
| 28 | B | g0 | 768/2 | HIT | 470 | 21417 | 21940 | 15.38 | 10:7094 |
| 28 | A | g0 | 770/0 | HIT | 109 | 22128 | 22543 | 13.98 | 10:7645 |
| 29 | flush | g12 | 1/21 | MISS | 423 | 10937 | 11492 | 14.26 | 10:8245 |
| 29 | B | g12 | 768/2 | HIT | 1568 | 21246 | 22938 | 21.48 | 10:8539 |
| 29 | A | g12 | 770/0 | HIT | 103 | 22269 | 22424 | 27.58 | 10:9093 |
| 30 | flush | g0 | 1/21 | MISS | 314 | 9947 | 10280 | 23.96 | 10:9691 |
| 30 | B | g0 | 768/2 | HIT | 654 | 20875 | 21587 | 24.87 | 10:9985 |
| 30 | A | g0 | 770/0 | HIT | 99 | 23451 | 23597 | 20.29 | 10:10536 |
| 31 | flush | g6 | 1/21 | MISS | 431 | 11109 | 11651 | 19.01 | 10:11137 |
| 31 | B | g6 | 768/2 | HIT | 1297 | 22221 | 23585 | 22.32 | 10:11431 |
| 31 | A | g6 | 770/0 | HIT | 131 | 24086 | 24325 | 27.95 | 10:11984 |
| 32 | flush | g3 | 1/21 | MISS | 498 | 11509 | 12271 | 25.11 | 10:12583 |
| 32 | B | g3 | 768/2 | HIT | 2634 | 24539 | 27409 | 24.18 | 10:12877 |
| 32 | A | g3 | 770/0 | HIT | 168 | 23087 | 23402 | 30.95 | 10:13430 |
| 33 | flush | g0 | 1/21 | MISS | 300 | 9755 | 10088 | 34.40 | 11:317 |
| 33 | B | g0 | 768/2 | HIT | 401 | 23537 | 23978 | 30.27 | 11:609 |
| 33 | A | g0 | 770/0 | HIT | 76 | 20559 | 20673 | 26.29 | 11:1162 |
| 34 | flush | g3 | 1/21 | MISS | 302 | 9549 | 9874 | 25.23 | 11:1760 |
| 34 | B | g3 | 768/2 | HIT | 809 | 19731 | 20645 | 22.60 | 11:2055 |
| 34 | A | g3 | 770/0 | HIT | 307 | 22213 | 22672 | 23.52 | 11:2608 |
| 35 | flush | g12 | 1/21 | MISS | 348 | 11473 | 11921 | 21.10 | 11:3206 |
| 35 | B | g12 | 768/2 | HIT | 1943 | 21515 | 23628 | 30.42 | 11:3500 |
| 35 | A | g12 | 770/0 | HIT | 98 | 22304 | 22531 | 45.71 | 11:4054 |
| 36 | flush | g6 | 1/21 | MISS | 385 | 9887 | 10382 | 44.15 | 11:4654 |
| 36 | B | g6 | 768/2 | HIT | 1712 | 18712 | 20626 | 38.47 | 11:4946 |
| 36 | A | g6 | 770/0 | HIT | 109 | 21271 | 21485 | 40.05 | 11:5500 |
| 37 | flush | g3 | 1/21 | MISS | 330 | 7899 | 8254 | 33.77 | 11:6100 |
| 37 | B | g3 | 768/2 | HIT | 467 | 17700 | 18197 | 32.31 | 11:6392 |
| 37 | A | g3 | 770/0 | HIT | 69 | 16864 | 16977 | 32.43 | 11:6945 |
| 38 | flush | g6 | 1/21 | MISS | 292 | 7997 | 8318 | 27.41 | 11:7544 |
| 38 | B | g6 | 768/2 | HIT | 1475 | 17283 | 18899 | 24.90 | 11:7838 |
| 38 | A | g6 | 770/0 | HIT | 55 | 16102 | 16246 | 23.28 | 11:8389 |
| 39 | flush | g0 | 1/21 | MISS | 269 | 6120 | 6406 | 20.11 | 11:8989 |
| 39 | B | g0 | 768/2 | HIT | 300 | 14676 | 15010 | 18.91 | 11:9282 |
| 39 | A | g0 | 770/0 | HIT | 60 | 18409 | 18509 | 17.02 | 11:9833 |
| 40 | flush | g12 | 1/21 | MISS | 341 | 9108 | 9520 | 16.35 | 11:10433 |
| 40 | B | g12 | 768/2 | HIT | 1501 | 15814 | 17425 | 13.97 | 11:10727 |
| 40 | A | g12 | 770/0 | HIT | 76 | 19187 | 19322 | 14.05 | 11:11279 |
| 41 | flush | g6 | 1/21 | MISS | 343 | 9800 | 10186 | 18.79 | 11:11879 |
| 41 | B | g6 | 768/2 | HIT | 1522 | 17209 | 18771 | 17.35 | 11:12173 |
| 41 | A | g6 | 770/0 | HIT | 80 | 19155 | 19277 | 22.86 | 11:12724 |
| 42 | flush | g12 | 1/21 | MISS | 310 | 9696 | 10032 | 22.09 | 11:13325 |
| 42 | B | g12 | 768/2 | HIT | 1372 | 13973 | 15402 | 28.58 | 11:13619 |
| 42 | A | g12 | 770/0 | HIT | 52 | 15593 | 15674 | 28.35 | 12:270 |
| 43 | flush | g3 | 1/21 | MISS | 272 | 7950 | 8243 | 32.36 | 12:870 |
| 43 | B | g3 | 768/2 | HIT | 1113 | 17203 | 18355 | 37.69 | 12:1163 |
| 43 | A | g3 | 770/0 | HIT | 67 | 18083 | 18196 | 39.07 | 12:1716 |
| 44 | flush | g0 | 1/21 | MISS | 360 | 9197 | 9605 | 45.77 | 12:2314 |
| 44 | B | g0 | 768/2 | HIT | 599 | 19821 | 20541 | 40.33 | 12:2608 |
| 44 | A | g0 | 770/0 | HIT | 118 | 21279 | 21464 | 33.39 | 12:3160 |
| 45 | flush | g12 | 1/21 | MISS | 388 | 10123 | 10587 | 25.55 | 12:3760 |
| 45 | B | g12 | 768/2 | HIT | 1562 | 13489 | 15160 | 24.52 | 12:4054 |
| 45 | A | g12 | 770/0 | HIT | 77 | 18285 | 18407 | 26.04 | 12:4606 |
| 46 | flush | g0 | 1/21 | MISS | 340 | 9533 | 9927 | 32.03 | 12:5206 |
| 46 | B | g0 | 768/2 | HIT | 612 | 20926 | 21632 | 36.85 | 12:5498 |
| 46 | A | g0 | 770/0 | HIT | 102 | 20907 | 21064 | 35.72 | 12:6051 |
| 47 | flush | g6 | 1/21 | MISS | 315 | 9478 | 9818 | 29.22 | 12:6652 |
| 47 | B | g6 | 768/2 | HIT | 1730 | 16366 | 18153 | 24.17 | 12:6944 |
| 47 | A | g6 | 770/0 | HIT | 92 | 19902 | 20031 | 21.49 | 12:7497 |
| 48 | flush | g3 | 1/21 | MISS | 375 | 9030 | 9466 | 22.98 | 12:8095 |
| 48 | B | g3 | 768/2 | HIT | 1661 | 17320 | 19209 | 23.35 | 12:8390 |
| 48 | A | g3 | 770/0 | HIT | 112 | 19104 | 19311 | 25.56 | 12:8941 |

`run_records.csv` has one row per send (147 rows, 37 columns) with the reply id, the log file, lines and
time, the usage, the stop reason, the answer check, the request sha256, the dose, the realized gap,
the block and the load wait.

### The comparison, r0 excluded

B TTFT per arm, in rep order, ms:

| arm | reps | B TTFT | range | mean | median |
|---|---|---|---|---|---|
| g0 (0 s) | r1, r7, r12, r14, r17, r23, r28, r30, r33, r39, r44, r46 | 342, 350, 622, 432, 349, 370, 470, 654, 401, 300, 599, 612 | 300-654 | 458 | 416.5 |
| g3 (3 s) | r2, r5, r11, r16, r18, r21, r27, r32, r34, r37, r43, r48 | 415, 435, 1895, 1865, 1510, 1671, 1146, 2634, 809, 467, 1113, 1661 | 415-2634 | 1302 | 1328 |
| g6 (6 s) | r4, r6, r9, r15, r20, r22, r25, r31, r36, r38, r41, r47 | 2140, 1828, 1660, 1458, 1417, 1651, 1498, 1297, 1712, 1475, 1522, 1730 | 1297-2140 | 1616 | 1586.5 |
| g12 (12 s) | r3, r8, r10, r13, r19, r24, r26, r29, r35, r40, r42, r45 | 1505, 2489, 1350, 1503, 1522, 1583, 1736, 1568, 1943, 1501, 1372, 1562 | 1350-2489 | 1636 | 1542 |

Medians are the means of the 6th and 7th smallest of 12. Median difference to g0, no verdict: g3
+911.5 ms, g6 +1170 ms, g12 +1125.5 ms.

| comparison | pairs with the first B slower (of 144) | reverse | direction, by the pre-set rule |
|---|---|---|---|
| D3: g3 over g0 | 128 | 16 | **YES** |
| D6: g6 over g0 | 144 | 0 | **YES** |
| D12: g12 over g0 | 144 | 0 | **YES** |
| S2: g6 over g3 | 89 | 55 | INCONCLUSIVE |
| S3: g12 over g6 | 73 | 70 (1 tie) | INCONCLUSIVE |

- **Direction, by the pre-set rule:** D3, D6 and D12 are YES; S2 and S3 are INCONCLUSIVE.
- **Shape, by the pre-set rule: STEP** (D3 is YES and neither step is). Read the label as the rule's:
  the g3 arm is a partial effect. 3 of its 12 B (415, 435, 467 ms) lie inside the g0 range (300-654),
  three (809, 1113, 1146) lie between the g0 range and the g6 and g12 range, and 6 (1510-2634) lie
  in or above the g6 and g12 range. The g6 and g12 arms do not overlap g0 at all (lowest 1297 and 1350 ms against a highest of 654 ms), and
  they do not separate from each other.
- **Magnitude, by the pre-set rule, on the 6 s arm: YES.** D6 is YES, the g6 median 1586.5 ms is in
  1400-1800 ms and the g0 median 416.5 ms is under 1000 ms. This replicates the ABBA rule outcome
  (1589 and 496.5 ms) on a second set of 12 reps.
- **The stricter reading is not met.** Not every g6 B is in 1400-1800 ms: 3 of 12 are outside, 2
  above 1800 (1828, 2140) and 1 below 1400 (1297).
- **Inside every block** the g3, g6 and g12 B is slower than the g0 B (12 of 12 blocks for each dose;
  0 of 12 the other way). Block values, ms:

  | block (reps) | g0 | g3 | g6 | g12 |
  |---|---|---|---|---|
  | 0 (r1-r4) | 342 | 415 | 2140 | 1505 |
  | 1 (r5-r8) | 350 | 435 | 1828 | 2489 |
  | 2 (r9-r12) | 622 | 1895 | 1660 | 1350 |
  | 3 (r13-r16) | 432 | 1865 | 1458 | 1503 |
  | 4 (r17-r20) | 349 | 1510 | 1417 | 1522 |
  | 5 (r21-r24) | 370 | 1671 | 1651 | 1583 |
  | 6 (r25-r28) | 470 | 1146 | 1498 | 1736 |
  | 7 (r29-r32) | 654 | 2634 | 1297 | 1568 |
  | 8 (r33-r36) | 401 | 809 | 1712 | 1943 |
  | 9 (r37-r40) | 300 | 467 | 1475 | 1501 |
  | 10 (r41-r44) | 599 | 1113 | 1522 | 1372 |
  | 11 (r45-r48) | 612 | 1661 | 1730 | 1562 |

- **Placebo steps.** The flush and A have no dose in front of them, and no pair count reaches a
  verdict: flush D3/D6/D12 64/60/73, S2/S3 74/84; A D3/D6/D12 78/66/53, S2/S3 59/53 (of 144 each, all
  INCONCLUSIVE). The dose acts on B only.
- **Host load, as a covariate.** The gate held before every flush (readings 9.09-45.77 including r0)
  and every B ran under 50 (highest 40.33). No send was at or above 50. Arm means (1-minute load):

  | arm | before the flush | before B |
  |---|---|---|
  | g0 | 24.58 | 24.56 |
  | g3 | 23.30 | 22.65 |
  | g6 | 23.64 | 22.05 |
  | g12 | 20.23 | 21.06 |

  The longer-dose arms ran on a lower load before B: the opposite of what a load explanation of a
  slower B needs. Load was not randomized and is not controlled, so it is not ruled out. The
  decrease of load with the dose is itself unexplained (the host sat idle longer in those arms).
- **Total latency.** B total latency does not rise with the dose (medians 20908, 18284.5, 18835 and
  18177 ms for g0, g3, g6, g12), because B generation time is shorter in the dose arms (medians
  20426, 17261.5, 17200.5 and 16584.5 ms). Pairs over g0: generation 46, 49, 39; total 50, 58, 48 of
  144, all INCONCLUSIVE. Secondary, no verdict. TTFT is the metric here.

### What the replies say

- **Usage.** Every flush reply reports 23 prompt / 255 completion tokens and stops at max_tokens.
  Every B and A reply reports 771 / 492 (485 reasoning) and stops at end of sequence.
- **Answer and trace.** All 98 task replies carry the same answer and the one reasoning trace the
  earlier runs produced. Neither the dose nor the restored cache changed the decode. Full hashes are
  in `hashes_replies.txt`.
- **Cache field.** No reply reports a cache field, so the cache evidence comes from the server log
  only: MEDIUM confidence, adjacent line per send. The restore was identical in all 49 reps: flush
  1 / 21 (MISS), B 768 / 2 (HIT), A 770 / 0 (HIT). That is 98 HIT lines of 147, an observation of one
  prompt on one host, not a rate.

## What is shown

- **Direction, by the pre-set rule:** B is slower after a 3 s, 6 s and 12 s gap than after none (128,
  144 and 144 of 144 pairs; in every block; ranges of the 6 s and 12 s arms clear the 0 s arm).
- **Shape, by the pre-set rule: STEP.** There is no further rise after 3 s that the rule can see
  (S2 89 and S3 73 of 144 are inconclusive). The 3 s arm is a partial effect.
- **Magnitude, by the pre-set rule, on the 6 s arm: YES.** Medians 1586.5 and 416.5 ms. The strict
  reading (every B in its band) is not met.
- **A cache miss does not explain a slow B.** Every B had the same 768 / 2 restore. A B of 2634 ms
  and a B of 300 ms restored the same 768 tokens.
- **The effect is on B only.** The flush and A, with no dose in front of them, are not separated by
  the arm label.
- **The ABBA result held once more on this host and prompt,** in a design that varies the gap, with
  the load gated before every flush.

## What is not shown

- **A cause.** The A/B varied the sleep after the flush and nothing else on purpose, but the sleep
  is also idle time, the host load moved during every rep and the mechanism was not isolated.
  KV-cache state, LM Studio scheduling, host power or clock state, the idle time of the runner and
  host-load noise all stay open. ROOT_CAUSE: UNKNOWN.
- **Where between 0 and 3 s the change starts,** or whether it starts at a fixed gap at all. The 0 s
  arm realized 0-1 s and the 3 s arm is partial.
- **That the sleep, not the idle time, does it.** The two cannot be separated in this design.
- **That the steps above 3 s are flat.** S2 and S3 are INCONCLUSIVE, not NO: the run does not show
  that 6 s and 12 s are the same, only that it cannot tell them apart.
- **Independence from the ABBA run.** Same prompt, host and model.
- **A cache-hit rate**, a token-level prefix hash, or anything for another model, route, prompt or
  agent. Generalization: not established.

## Effect on the local LM Studio path

- **Configuration.** Nothing was changed, and nothing was loaded or unloaded.
- **Requests.** The run sent 147 requests to `/api/v0/chat/completions`, read `/api/v0/models` 50
  times (once before r0, once after each rep), and read the server log.
- **Credentials.** None was used or recorded.

## Report

```
DOSE_RESPONSE_STATUS: COMPLETE
ARMS: 0/3/6/12
REPS_PER_ARM: 12
LOAD_GATE: BELOW_50   (gated before every flush; waited 0 s in all 49 reps; highest reading 45.77)
WAIT_POSITION: BEFORE_FLUSH   (the dose sleep sits between the flush and B; the load wait never does)
PRIMARY_METRIC: B_TTFT
SECONDARY_METRICS: cache_restore, host_load, total_latency
HTTP_200_COUNT: 147
TOTAL_SENDS: 147
LOG_ROTATION_EVENTS: 5   (all sends valid)
DIRECTION: D3 YES (128/144), D6 YES (144/144), D12 YES (144/144), S2 INCONCLUSIVE (89/144),
           S3 INCONCLUSIVE (73/144)
SHAPE: STEP   (3 s is a partial effect: 3 of 12 B inside the 0 s range)
MEDIANS_B_TTFT: 416.5 / 1328 / 1586.5 / 1542 ms
MAGNITUDE_6S: YES   (pre-set rule: median 1586.5 ms in 1400-1800, 0 s median 416.5 ms under 1000;
                     the strict every-B-in-band reading is not met, 3 of 12 outside)
CACHE_RESTORE: constant (B 768/2 HIT, A 770/0 HIT, flush 1/21 MISS in all 49 reps)
HOST_LOAD: gated below 50 before every flush, every B under 50; longer-dose arms had the lower load
TOTAL_LATENCY: does not rise with the dose (B generation is shorter in the dose arms)
ROOT_CAUSE: UNKNOWN
NEXT_ACTION: run a fine-dose A/B at 0, 1, 2 and 3 s (12 reps per arm, Williams blocks, load wait
             before the flush only, rules written before the first send) to find where the step starts
```
