# LM Studio post-flush gap fine-dose, 2026-11-07

The dose-response ([`../2026-11-07-dose/`](../2026-11-07-dose/README.md)) found B slower after a 3, 6
and 12 s gap than with no gap, a STEP by its rule with the 3 s arm only a partial effect, and left open
where between 0 and 3 s the change starts. This folder holds the follow-up that varies the gap finely:
0, 1, 2 and 3 s between the end of the flush and the start of B, 12 reps per arm, arms ordered in 12
blocks of four by the same balanced Latin square, a host load gate before every flush, and the decision
rules written to `protocol.txt` before the first send.

The question: where between 0 and 3 s does B's time to first token (TTFT) start to rise?

This is an observational comparison of four sleeps, not proof of a cause. ROOT_CAUSE stays UNKNOWN.

The spec is `specs/t27os/cost_cache_lms_fine_2026_11_07.t27`.
- It passes 11/11 tests. Its helpers reuse the anomaly, idle, ABBA and dose specs' constants and
  functions (`ba_direction`, `ba_magnitude`, `id_order_ok`, `dz_square`).
- Negative controls: two copies each carried one wrong value. The 2 s over 0 s pair count 108 became
  109 and the copy failed 1 of 11; the B TTFT of send 4 (828 ms) became 1828 and the copy failed 2 of
  11. Both copies were deleted. The tests also carry in-file controls: the onset, bracket, rise and
  baseline rules at every outcome, the verdict boundaries, the misordered log triples, and the priming
  rep that must sit in no arm.
- Its seal is `.trinity/seals/t27os_T27osCostCacheLmsFine20261107.json`.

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
  | dose | `sleep` of 0, 1, 2 or 3 s after the flush, before B. This is the treatment |
  | B | `request.json`, the classify "cold" |
  | A | `request.json`, right after B, the classify "warm" |

- **Arms.** G0, G1, G2, G3 (the arm index is the dose in seconds), 12 reps each. r0 primes the model
  (dose 0) and is left out of every arm. Reps 1-48 are 12 blocks of four (reps 4b+1 to 4b+4), one rep
  of each arm per block. Block b uses row (b mod 4) of the Williams square `0132 / 1203 / 2310 / 3021`.
  Every arm follows every other arm 3 times inside the blocks, and the arms have the same sum of rep
  numbers (294 each).
- **Load gate.** Before the flush of every rep the 1-minute load had to be below 50. The runner polls
  every 5 s and waits up to 900 s. It waited in 4 reps: r11 5 s, r24 35 s, r41 25 s, r43 15 s, 80 s in
  all. The readings at the gate were 10.66 to 49.90 (r0 included).
- **Realized gap.** Read with the sub-second clock of the shell (`timing.txt`, `gaps_ms.txt`), the time
  from the end of the flush to the start of B, in ms (min / max / sum over the 12 reps):

  | arm | min | max | sum | flagged |
  |---|---|---|---|---|
  | G0 | 39 | 338 | 1484 | 0 |
  | G1 | 1041 | 1144 | 12958 | 0 |
  | G2 | 2044 | 2382 | 25374 | 0 |
  | G3 | 3044 | 3271 | 37121 | 0 |

  The r0 prime read 54 ms. A rep is flagged if its realized gap lies outside [dose, dose + 0.5 s); more
  than 2 flagged in an arm would make the run NOT_AS_ASKED. No rep was flagged.
- **Rules fixed before the first send** (`protocol.txt`, sha256 `8e595b0f...`, stamped 18:13:55, the
  first send at 18:14:14). Primary metric: B TTFT, r0 excluded, 12 against 12. `pairs_above` is the
  number of the 144 (hi B, lo B) pairs with the hi B slower.
  - Direction YES: `pairs_above` >= 102 and the hi median above the lo median. NO: <= 42. Otherwise
    INCONCLUSIVE. Reported for each dose over G0 (D1, D2, D3 = G1, G2, G3 over G0) and for the steps S2
    (G2 over G1) and S3 (G3 over G2).
  - ONSET: the first rule that holds among D1 YES (1 s), D2 YES (2 s), D3 YES (3 s), else NO_ONSET.
  - BRACKET: RESOLVED if the verdict one dose below the onset is NO, else UNRESOLVED.
  - RISE_AFTER_ONSET: counts only the steps above the onset dose.
  - REPLICATION: D3 (the 3 s arm against the dose run's partial effect).
  - BASELINE_REPRODUCED: the G0 median B is under 1000 ms.
  - Secondary, no verdict: medians and median differences, within-block comparison, host load, cache
    restore, generation and total latency, the flush and A as placebo steps.
  - ROOT_CAUSE stays UNKNOWN whatever the verdicts.
- **Each send.**
  `curl -s -H 'Content-Type: application/json' -o rN_STEP_reply.json -w '%{http_code} %{time_starttransfer} %{time_total}' --data-binary @FILE http://127.0.0.1:1234/api/v0/chat/completions`.
- **Before each send.** The time, the server log file and line count, and the load averages go to
  `pre.txt`. After each rep `/api/v0/models` goes to `models_after_rN.json`.
- **Server log.** `~/.lmstudio/server-logs/2026-11/2026-11-07.{12..17}.log`, local time UTC+7, run
  18:14:14-19:00:00. The lines of the window are copied to `log_lines_filtered.txt` (POST, run and
  restore per send). No token-stream text is kept.

## Validity, checked before any metric was read

| criterion | result | where |
|---|---|---|
| every chat send HTTP 200 | 147 of 147 | `curl.txt` |
| each send arrived in the server log | 147 `POST /api/v0/chat/completions` lines, 147 `Running chat completion` lines of this model, 147 `Prompt cache restore` lines | `log_lines_filtered.txt` |
| log order per send | POST, then run line, then restore line, each after the send's own pre-send position and before the next send's: 147 of 147 | `log_order_check.txt` |
| both models stayed loaded | `models_after_r0..r48.json`: both loaded each time (49 of 49) | same |
| load and log position recorded before each send | 147 rows | `pre.txt` |
| no foreign model request in the window | 0 chat lines of another model | `log_lines_filtered.txt` |
| one protocol for all reps | one loop, the same two files | `curl.txt`, `hashes_requests.txt` |

- **The log rotations.** The server log rotated five times, at sends 8, 37, 65, 94 and 123 (r2 A, r12
  B, r21 A, r31 B, r41 flush), each time while that send's tokens streamed or just after its lines.
  Each of the five has its POST, run and restore lines in the old file, after its pre-send position;
  the next send starts in the new file. So all five are **valid**. Sends per pre-send log file 12 to
  17: 9, 29, 28, 29, 29, 23.
  - The positions are recorded as `file*1000000 + line`. A send is invalid alone if its POST, run or
    restore line is missing or out of order; the run is not.
  - The spec test `every_send_is_attributable_across_five_log_rotations` checks all 147 triples, the
    five straddling sends with their positions, and misordered controls.

## Confounds, kept as such

- **The dose is also idle time.** The runner and the server both sit idle during the sleep. The run
  cannot tell the sleep from the idle time of either side, and the 0 s arm is the only arm with no
  idle.
- **Host load was gated before the flush only.** The gate never sits between the flush and B, on
  purpose, because a wait there would change the gap. The model generates about 500 tokens per send
  and the load moved during the rep. Load was not randomized and is not controlled, and it differs
  between the arms (see Host load).
- **The realized gap is sub-second** (`gaps_ms.txt`): G0 39-338 ms, G1 1041-1144, G2 2044-2382, G3
  3044-3271.
- **The Williams order cancels first-order carry-over and a linear drift, not a periodic one.**
- **The other loaded model** is managed by another actor.
- **The ABBA, dose and fine runs are not independent replications:** the same prompt, model and host,
  within hours.
- **The flush and A are placebo steps.** They have no dose in front of them in their own rep. A follows
  B directly, and the flush follows A of the previous rep directly (apart from a load wait).

## Results

TTFT and generation time come from the reply's `stats`, in ms. Curl total is `time_total` in ms,
rounded down. Load is the 1-minute average just before the send (the reading at the gate for a flush).
Log is the file and line of the send's POST. Server cache is the restore line's HIT or MISS.

| rep | step | arm | restored / computed | server cache | TTFT ms | generation ms | curl total ms | load | log |
|---|---|---|---|---|---|---|---|---|---|
| 0 | flush | prime | 1/21 | MISS | 14942 | 4644 | 19857 | 10.87 | 12:9731 |
| 0 | B | prime | 768/2 | HIT | 329 | 9841 | 10245 | 14.43 | 12:10024 |
| 0 | A | prime | 770/0 | HIT | 46 | 10229 | 10320 | 15.27 | 12:10577 |
| 1 | flush | g0 | 1/21 | MISS | 172 | 4760 | 4968 | 17.51 | 12:11175 |
| 1 | B | g0 | 768/2 | HIT | 828 | 11598 | 12459 | 17.55 | 12:11467 |
| 1 | A | g0 | 770/0 | HIT | 70 | 12184 | 12338 | 16.77 | 12:12020 |
| 2 | flush | g1 | 1/21 | MISS | 256 | 6163 | 6497 | 18.85 | 12:12618 |
| 2 | B | g1 | 768/2 | HIT | 360 | 13706 | 14136 | 24.95 | 12:12910 |
| 2 | A | g1 | 770/0 | HIT | 69 | 15238 | 15344 | 38.23 | 12:13464 |
| 3 | flush | g3 | 1/21 | MISS | 286 | 7285 | 7622 | 45.69 | 13:229 |
| 3 | B | g3 | 768/2 | HIT | 2209 | 16022 | 18332 | 45.61 | 13:523 |
| 3 | A | g3 | 770/0 | HIT | 74 | 22049 | 22196 | 43.51 | 13:1074 |
| 4 | flush | g2 | 1/21 | MISS | 592 | 15877 | 16536 | 37.85 | 13:1675 |
| 4 | B | g2 | 768/2 | HIT | 867 | 33123 | 34079 | 31.82 | 13:1969 |
| 4 | A | g2 | 770/0 | HIT | 94 | 32917 | 33176 | 22.25 | 13:2522 |
| 5 | flush | g1 | 1/21 | MISS | 594 | 12404 | 13074 | 19.14 | 13:3123 |
| 5 | B | g1 | 768/2 | HIT | 456 | 16983 | 17502 | 18.16 | 13:3415 |
| 5 | A | g1 | 770/0 | HIT | 62 | 19195 | 19305 | 19.67 | 13:3968 |
| 6 | flush | g2 | 1/21 | MISS | 372 | 8784 | 9283 | 17.53 | 13:4568 |
| 6 | B | g2 | 768/2 | HIT | 579 | 17920 | 18581 | 18.26 | 13:4861 |
| 6 | A | g2 | 770/0 | HIT | 89 | 15816 | 16031 | 19.35 | 13:5414 |
| 7 | flush | g0 | 1/21 | MISS | 273 | 7557 | 7906 | 20.96 | 13:6012 |
| 7 | B | g0 | 768/2 | HIT | 356 | 15953 | 16371 | 20.26 | 13:6304 |
| 7 | A | g0 | 770/0 | HIT | 97 | 16056 | 16275 | 18.90 | 13:6857 |
| 8 | flush | g3 | 1/21 | MISS | 265 | 7200 | 7516 | 17.31 | 13:7456 |
| 8 | B | g3 | 768/2 | HIT | 682 | 14382 | 15097 | 16.86 | 13:7750 |
| 8 | A | g3 | 770/0 | HIT | 64 | 17399 | 17537 | 19.50 | 13:8301 |
| 9 | flush | g2 | 1/21 | MISS | 298 | 9422 | 9850 | 29.28 | 13:8901 |
| 9 | B | g2 | 768/2 | HIT | 2393 | 19072 | 21688 | 50.40 | 13:9194 |
| 9 | A | g2 | 770/0 | HIT | 70 | 16785 | 16911 | 51.56 | 13:9747 |
| 10 | flush | g3 | 1/21 | MISS | 292 | 7897 | 8209 | 42.89 | 13:10347 |
| 10 | B | g3 | 768/2 | HIT | 990 | 19009 | 20566 | 37.50 | 13:10639 |
| 10 | A | g3 | 770/0 | HIT | 251 | 19433 | 19812 | 42.75 | 13:11193 |
| 11 | flush | g1 | 1/21 | MISS | 1666 | 8701 | 10508 | 46.82 | 13:11793 |
| 11 | B | g1 | 768/2 | HIT | 348 | 16604 | 16994 | 46.79 | 13:12085 |
| 11 | A | g1 | 770/0 | HIT | 64 | 15258 | 15362 | 39.40 | 13:12636 |
| 12 | flush | g0 | 1/21 | MISS | 244 | 6653 | 6918 | 32.30 | 13:13237 |
| 12 | B | g0 | 768/2 | HIT | 341 | 16204 | 16573 | 30.20 | 13:13529 |
| 12 | A | g0 | 770/0 | HIT | 59 | 15031 | 15132 | 24.65 | 14:184 |
| 13 | flush | g3 | 1/21 | MISS | 247 | 9636 | 9915 | 20.92 | 14:782 |
| 13 | B | g3 | 768/2 | HIT | 1878 | 19756 | 21715 | 27.91 | 14:1076 |
| 13 | A | g3 | 770/0 | HIT | 78 | 19308 | 19430 | 27.62 | 14:1628 |
| 14 | flush | g0 | 1/21 | MISS | 337 | 9514 | 10007 | 26.82 | 14:2228 |
| 14 | B | g0 | 768/2 | HIT | 530 | 19425 | 20059 | 27.52 | 14:2520 |
| 14 | A | g0 | 770/0 | HIT | 193 | 23558 | 23977 | 24.63 | 14:3073 |
| 15 | flush | g2 | 1/21 | MISS | 305 | 9363 | 9770 | 30.18 | 14:3674 |
| 15 | B | g2 | 768/2 | HIT | 1885 | 20820 | 22821 | 29.73 | 14:3966 |
| 15 | A | g2 | 770/0 | HIT | 95 | 21559 | 21784 | 33.00 | 14:4519 |
| 16 | flush | g1 | 1/21 | MISS | 352 | 9623 | 10092 | 38.26 | 14:5119 |
| 16 | B | g1 | 768/2 | HIT | 427 | 18811 | 19312 | 36.53 | 14:5412 |
| 16 | A | g1 | 770/0 | HIT | 97 | 21046 | 21210 | 38.10 | 14:5965 |
| 17 | flush | g0 | 1/21 | MISS | 393 | 9675 | 10117 | 35.36 | 14:6565 |
| 17 | B | g0 | 768/2 | HIT | 583 | 18795 | 19561 | 33.71 | 14:6857 |
| 17 | A | g0 | 770/0 | HIT | 77 | 20411 | 20561 | 28.96 | 14:7411 |
| 18 | flush | g1 | 1/21 | MISS | 364 | 9094 | 9501 | 24.45 | 14:8009 |
| 18 | B | g1 | 768/2 | HIT | 342 | 18976 | 19362 | 23.00 | 14:8303 |
| 18 | A | g1 | 770/0 | HIT | 76 | 20338 | 20472 | 18.33 | 14:8854 |
| 19 | flush | g3 | 1/21 | MISS | 401 | 9859 | 10287 | 16.16 | 14:9455 |
| 19 | B | g3 | 768/2 | HIT | 436 | 21147 | 21638 | 13.98 | 14:9747 |
| 19 | A | g3 | 770/0 | HIT | 110 | 23342 | 23496 | 17.25 | 14:10300 |
| 20 | flush | g2 | 1/21 | MISS | 333 | 11333 | 11699 | 17.12 | 14:10900 |
| 20 | B | g2 | 768/2 | HIT | 1141 | 24962 | 26196 | 27.51 | 14:11193 |
| 20 | A | g2 | 770/0 | HIT | 94 | 23509 | 23675 | 35.37 | 14:11746 |
| 21 | flush | g1 | 1/21 | MISS | 273 | 9400 | 9711 | 34.43 | 14:12346 |
| 21 | B | g1 | 768/2 | HIT | 312 | 19270 | 19621 | 30.29 | 14:12639 |
| 21 | A | g1 | 770/0 | HIT | 64 | 23520 | 23631 | 25.05 | 14:13192 |
| 22 | flush | g2 | 1/21 | MISS | 407 | 11049 | 11495 | 24.05 | 15:153 |
| 22 | B | g2 | 768/2 | HIT | 596 | 24808 | 25476 | 22.43 | 15:445 |
| 22 | A | g2 | 770/0 | HIT | 117 | 25127 | 25437 | 31.65 | 15:999 |
| 23 | flush | g0 | 1/21 | MISS | 472 | 12228 | 12856 | 29.47 | 15:1599 |
| 23 | B | g0 | 768/2 | HIT | 588 | 26578 | 27383 | 33.55 | 15:1891 |
| 23 | A | g0 | 770/0 | HIT | 109 | 24877 | 25184 | 56.45 | 15:2445 |
| 24 | flush | g3 | 1/21 | MISS | 2064 | 13790 | 16052 | 48.88 | 15:3047 |
| 24 | B | g3 | 768/2 | HIT | 1902 | 22327 | 24305 | 55.13 | 15:3342 |
| 24 | A | g3 | 770/0 | HIT | 137 | 23996 | 24216 | 48.11 | 15:3895 |
| 25 | flush | g2 | 1/21 | MISS | 356 | 10863 | 11310 | 46.31 | 15:4493 |
| 25 | B | g2 | 768/2 | HIT | 464 | 22566 | 23092 | 42.53 | 15:4788 |
| 25 | A | g2 | 770/0 | HIT | 102 | 22979 | 23161 | 40.18 | 15:5341 |
| 26 | flush | g3 | 1/21 | MISS | 372 | 10589 | 11030 | 40.22 | 15:5939 |
| 26 | B | g3 | 768/2 | HIT | 557 | 22073 | 22680 | 40.37 | 15:6233 |
| 26 | A | g3 | 770/0 | HIT | 112 | 21957 | 22179 | 36.65 | 15:6787 |
| 27 | flush | g1 | 1/21 | MISS | 384 | 10072 | 10511 | 26.65 | 15:7385 |
| 27 | B | g1 | 768/2 | HIT | 357 | 20014 | 20400 | 23.55 | 15:7679 |
| 27 | A | g1 | 770/0 | HIT | 63 | 21543 | 21641 | 20.00 | 15:8230 |
| 28 | flush | g0 | 1/21 | MISS | 376 | 10218 | 10639 | 16.78 | 15:8831 |
| 28 | B | g0 | 768/2 | HIT | 418 | 21007 | 21456 | 15.59 | 15:9123 |
| 28 | A | g0 | 770/0 | HIT | 60 | 19143 | 19222 | 15.89 | 15:9676 |
| 29 | flush | g3 | 1/21 | MISS | 362 | 10036 | 10429 | 15.50 | 15:10276 |
| 29 | B | g3 | 768/2 | HIT | 1506 | 19183 | 20905 | 14.61 | 15:10569 |
| 29 | A | g3 | 770/0 | HIT | 69 | 19343 | 19441 | 18.15 | 15:11122 |
| 30 | flush | g0 | 1/21 | MISS | 373 | 9534 | 9954 | 15.65 | 15:11722 |
| 30 | B | g0 | 768/2 | HIT | 546 | 19980 | 20577 | 16.09 | 15:12014 |
| 30 | A | g0 | 770/0 | HIT | 78 | 19781 | 19896 | 13.73 | 15:12568 |
| 31 | flush | g2 | 1/21 | MISS | 331 | 10305 | 10691 | 11.51 | 15:13166 |
| 31 | B | g2 | 768/2 | HIT | 2134 | 23786 | 26549 | 15.11 | 15:13460 |
| 31 | A | g2 | 770/0 | HIT | 86 | 19068 | 19245 | 25.36 | 16:110 |
| 32 | flush | g1 | 1/21 | MISS | 323 | 9407 | 9775 | 25.24 | 16:709 |
| 32 | B | g1 | 768/2 | HIT | 291 | 19644 | 20057 | 23.02 | 16:1003 |
| 32 | A | g1 | 770/0 | HIT | 107 | 20217 | 20447 | 26.81 | 16:1554 |
| 33 | flush | g0 | 1/21 | MISS | 350 | 9520 | 9937 | 26.01 | 16:2154 |
| 33 | B | g0 | 768/2 | HIT | 553 | 18890 | 19496 | 28.95 | 16:2447 |
| 33 | A | g0 | 770/0 | HIT | 61 | 20403 | 20515 | 33.95 | 16:3000 |
| 34 | flush | g1 | 1/21 | MISS | 322 | 11453 | 11904 | 35.89 | 16:3600 |
| 34 | B | g1 | 768/2 | HIT | 500 | 21308 | 21873 | 37.97 | 16:3892 |
| 34 | A | g1 | 770/0 | HIT | 72 | 19043 | 19170 | 36.25 | 16:4446 |
| 35 | flush | g3 | 1/21 | MISS | 335 | 10063 | 10452 | 31.22 | 16:5044 |
| 35 | B | g3 | 768/2 | HIT | 1805 | 20684 | 22690 | 29.80 | 16:5338 |
| 35 | A | g3 | 770/0 | HIT | 105 | 21576 | 21788 | 33.79 | 16:5891 |
| 36 | flush | g2 | 1/21 | MISS | 375 | 10438 | 10931 | 33.39 | 16:6490 |
| 36 | B | g2 | 768/2 | HIT | 390 | 21886 | 22341 | 31.75 | 16:6784 |
| 36 | A | g2 | 770/0 | HIT | 95 | 23591 | 23776 | 28.94 | 16:7337 |
| 37 | flush | g1 | 1/21 | MISS | 329 | 11171 | 11580 | 26.88 | 16:7935 |
| 37 | B | g1 | 768/2 | HIT | 403 | 22123 | 22561 | 22.92 | 16:8230 |
| 37 | A | g1 | 770/0 | HIT | 73 | 24232 | 24359 | 21.57 | 16:8783 |
| 38 | flush | g2 | 1/21 | MISS | 353 | 11661 | 12068 | 33.86 | 16:9381 |
| 38 | B | g2 | 768/2 | HIT | 537 | 25680 | 26327 | 31.71 | 16:9676 |
| 38 | A | g2 | 770/0 | HIT | 94 | 23565 | 23799 | 36.56 | 16:10229 |
| 39 | flush | g0 | 1/21 | MISS | 412 | 12631 | 13095 | 38.75 | 16:10829 |
| 39 | B | g0 | 768/2 | HIT | 968 | 21458 | 22503 | 47.07 | 16:11122 |
| 39 | A | g0 | 770/0 | HIT | 95 | 23013 | 23488 | 39.73 | 16:11675 |
| 40 | flush | g3 | 1/21 | MISS | 398 | 12601 | 13047 | 36.18 | 16:12273 |
| 40 | B | g3 | 768/2 | HIT | 1592 | 25901 | 27586 | 32.13 | 16:12567 |
| 40 | A | g3 | 770/0 | HIT | 69 | 29802 | 30019 | 45.47 | 16:13121 |
| 41 | flush | g2 | 1/21 | MISS | 1965 | 12868 | 14964 | 48.49 | 16:13723 |
| 41 | B | g2 | 768/2 | HIT | 1925 | 27149 | 29292 | 62.63 | 17:205 |
| 41 | A | g2 | 770/0 | HIT | 141 | 31358 | 31673 | 58.92 | 17:758 |
| 42 | flush | g3 | 1/21 | MISS | 526 | 12690 | 13313 | 44.49 | 17:1358 |
| 42 | B | g3 | 768/2 | HIT | 1579 | 28218 | 29890 | 38.90 | 17:1653 |
| 42 | A | g3 | 770/0 | HIT | 150 | 26147 | 26516 | 52.92 | 17:2206 |
| 43 | flush | g1 | 1/21 | MISS | 1444 | 8485 | 10184 | 49.90 | 17:2806 |
| 43 | B | g1 | 768/2 | HIT | 352 | 18287 | 18686 | 60.64 | 17:3101 |
| 43 | A | g1 | 770/0 | HIT | 95 | 19989 | 20164 | 46.61 | 17:3652 |
| 44 | flush | g0 | 1/21 | MISS | 346 | 8868 | 9249 | 36.37 | 17:4252 |
| 44 | B | g0 | 768/2 | HIT | 329 | 16750 | 17104 | 31.30 | 17:4544 |
| 44 | A | g0 | 770/0 | HIT | 65 | 16525 | 16624 | 25.90 | 17:5097 |
| 45 | flush | g3 | 1/21 | MISS | 265 | 8517 | 8805 | 23.77 | 17:5696 |
| 45 | B | g3 | 768/2 | HIT | 461 | 14927 | 15420 | 20.15 | 17:5990 |
| 45 | A | g3 | 770/0 | HIT | 52 | 16601 | 16692 | 17.56 | 17:6541 |
| 46 | flush | g0 | 1/21 | MISS | 275 | 8163 | 8464 | 14.86 | 17:7141 |
| 46 | B | g0 | 768/2 | HIT | 326 | 16972 | 17328 | 13.40 | 17:7434 |
| 46 | A | g0 | 770/0 | HIT | 63 | 20203 | 20303 | 12.80 | 17:7987 |
| 47 | flush | g2 | 1/21 | MISS | 269 | 8848 | 9146 | 15.21 | 17:8585 |
| 47 | B | g2 | 768/2 | HIT | 408 | 15161 | 15602 | 13.73 | 17:8879 |
| 47 | A | g2 | 770/0 | HIT | 68 | 15959 | 16047 | 11.72 | 17:9430 |
| 48 | flush | g1 | 1/21 | MISS | 342 | 7968 | 8344 | 10.66 | 17:10031 |
| 48 | B | g1 | 768/2 | HIT | 608 | 18462 | 19111 | 9.57 | 17:10323 |
| 48 | A | g1 | 770/0 | HIT | 84 | 19135 | 19290 | 11.41 | 17:10876 |

`run_records.csv` has one row per send (147 rows, 37 columns) with the reply id, the log file, lines and
time, the usage, the stop reason, the answer check, the request sha256, the dose, the realized gap,
the block and the load wait.

### The comparison, r0 excluded

B TTFT per arm, in rep order, ms:

| arm | reps | B TTFT | range | mean | median |
|---|---|---|---|---|---|
| G0 (0 s) | r1, r7, r12, r14, r17, r23, r28, r30, r33, r39, r44, r46 | 828, 356, 341, 530, 583, 588, 418, 546, 553, 968, 329, 326 | 326-968 | 530.5 | 538 |
| G1 (1 s) | r2, r5, r11, r16, r18, r21, r27, r32, r34, r37, r43, r48 | 360, 456, 348, 427, 342, 312, 357, 291, 500, 403, 352, 608 | 291-608 | 396.3 | 358.5 |
| G2 (2 s) | r4, r6, r9, r15, r20, r22, r25, r31, r36, r38, r41, r47 | 867, 579, 2393, 1885, 1141, 596, 464, 2134, 390, 537, 1925, 408 | 390-2393 | 1109.9 | 731.5 |
| G3 (3 s) | r3, r8, r10, r13, r19, r24, r26, r29, r35, r40, r42, r45 | 2209, 682, 990, 1878, 436, 1902, 557, 1506, 1805, 1592, 1579, 461 | 436-2209 | 1299.8 | 1542.5 |

Medians are the means of the 6th and 7th smallest of 12. Median difference to G0, no verdict: G1
-179.5 ms (G1 is below G0), G2 +193.5 ms, G3 +1004.5 ms.

| comparison | pairs with the hi B slower (of 144) | reverse | direction, by the pre-set rule |
|---|---|---|---|
| D1: G1 over G0 | 46 | 98 | INCONCLUSIVE |
| D2: G2 over G0 | 108 | 36 | **YES** |
| D3: G3 over G0 | 124 | 20 | **YES** |
| S2: G2 over G1 | 130 | 14 | **YES** |
| S3: G3 over G2 | 81 | 63 | INCONCLUSIVE |

- **Onset, by the pre-set rule: ONSET_2S.** D1 is not YES, D2 is.
- **Bracket, by the pre-set rule: UNRESOLVED.** The dose one below the onset, 1 s, is INCONCLUSIVE and
  not NO. NO needs 42 or fewer pairs and D1 has 46. The 1 s arm is below the 0 s arm (98 of 144 pairs
  the other way) but is not shown to be the same.
- **Rise after the onset, by the pre-set rule: NO.** The only step above 2 s, S3, is INCONCLUSIVE (81
  of 144).
- **Baseline reproduced:** the G0 median 538 ms is under 1000 ms.
- **Replication of the dose run, D3: YES.** The 3 s arm median is 1542.5 ms, 1004.5 ms over the 0 s
  arm. The dose run's 3 s arm was a partial effect (median 1328 ms); here it is the slowest arm.
- **The arms overlap.** B at or above 1000 ms: 0, 0, 5 and 7 of 12 in G0, G1, G2, G3. B inside the G0
  range (326-968 ms): 12, 12, 7 and 4 of 12. The 2 s arm is mixed (390-2393 ms) and the 3 s arm leans
  slow (436-2209 ms).
- **Inside the blocks** the G1, G2 and G3 B is slower than the G0 B in 4, 10 and 11 of 12 blocks; the
  G2 B is slower than the G1 B in 10 of 12 (S2) and the G3 B slower than the G2 B in 7 of 12 (S3).
  Block values, ms:

  | block (reps) | G0 | G1 | G2 | G3 |
  |---|---|---|---|---|
  | 0 (r1-r4) | 828 | 360 | 867 | 2209 |
  | 1 (r5-r8) | 356 | 456 | 579 | 682 |
  | 2 (r9-r12) | 341 | 348 | 2393 | 990 |
  | 3 (r13-r16) | 530 | 427 | 1885 | 1878 |
  | 4 (r17-r20) | 583 | 342 | 1141 | 436 |
  | 5 (r21-r24) | 588 | 312 | 596 | 1902 |
  | 6 (r25-r28) | 418 | 357 | 464 | 557 |
  | 7 (r29-r32) | 546 | 291 | 2134 | 1506 |
  | 8 (r33-r36) | 553 | 500 | 390 | 1805 |
  | 9 (r37-r40) | 968 | 403 | 537 | 1592 |
  | 10 (r41-r44) | 329 | 352 | 1925 | 1579 |
  | 11 (r45-r48) | 326 | 608 | 408 | 461 |

- **Placebo steps.** The flush and A have no dose in front of them. Pairs of 144 (D1, D2, D3, S2, S3):
  flush TTFT 80, 81, 76, 75, 61, all INCONCLUSIVE. A TTFT 72, 98, 93, 107, 71: S2 is YES by the same
  rule (107 of 144, medians 94 and 72.5 ms, a difference of 21.5 ms) and the other four are
  INCONCLUSIVE. A TTFT never exceeds 251 ms (r10, G3). Medians, G0 to G3: flush 348, 347, 354.5, 348.5
  ms; A 73.5, 72.5, 94, 91.5 ms. So B moves by hundreds of ms and A, which follows B directly, by
  tens.
- **Slow flushes.** Four flushes had a TTFT of 1000 ms or more: r11 1666, r24 2064, r41 1965 and r43
  1444 ms (the other 44 flushes 172-594 ms, r0 excluded). They are the four reps that waited at the load
  gate (5, 35, 25 and 15 s) and the four highest gate readings (46.82, 48.88, 48.49, 49.90). No dose
  precedes a flush, so a slow start also occurs without one, near the gate.
- **Host load, as a covariate.** The gate held before every flush (readings 10.66-49.90 including r0).
  44 of the 48 B started under 50; four read 50.40 to 62.63 (r9 G2 50.40, r24 G3 55.13, r41 G2 62.63,
  r43 G1 60.64). Arm means (1-minute load):

  | arm | at the gate, before the flush | before B |
  |---|---|---|
  | G0 | 25.90 | 26.27 |
  | G1 | 29.76 | 29.78 |
  | G2 | 28.73 | 31.47 |
  | G3 | 31.94 | 31.08 |

  The arms with the slower B ran on the more loaded host, and so did the fast 1 s arm. The 12 B at or
  above 1000 ms started at a mean load of 35.8 against 27.6 for the other 36, and 6 of those 12
  started under 30. The one B that started at 60.64 (r43, G1) took 352 ms. Load was not randomized
  and is not controlled, so it is not ruled out and not shown to explain the effect.
- **Post-hoc, no verdict:** leaving out the four B that started at a load of 50 or more (r9, r24, r41,
  r43) and keeping the rest: G2 over G0 is 84 of 120 pairs (70.0%, just under the 70.8% of the YES
  line, 102 of 144; G2 median 587.5 ms), G3 over G0 112 of 132 (84.8%; G3 median 1506 ms), G1
  over G0 43 of 132 (32.6%). This was computed after the verdicts and carries no verdict.
- **Total latency and generation.** B generation time and total latency also rose with the 2 s dose.
  Medians, G0 to G3: B generation 18842.5, 18893.5, 23176, 20220 ms; B total 19528.5, 19337, 24284,
  21676.5 ms. Pairs over G0 (1 s, 2 s, 3 s): generation 77, 112, 90; total 72, 116, 101 of 144. S2:
  generation 116, total 121; S3: generation 47, total 45 (the 3 s arm generated faster than the 2 s
  arm). Secondary, no verdict. The 2 s arm took longer end to end, not only to start.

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

- **Direction, by the pre-set rule:** B is slower after a 2 s and a 3 s gap than after none (108 and
  124 of 144 pairs; 10 and 11 of 12 blocks). The 1 s gap is not separated from none (46 of 144).
- **Onset, by the pre-set rule: ONSET_2S, bracket UNRESOLVED, no rise after it.** The 3 s arm is not
  separated from the 2 s arm (81 of 144), though its median is higher.
- **Baseline and replication hold:** the 0 s median is 538 ms, and the 3 s arm is 1004.5 ms over it
  (YES), as in the dose run.
- **A cache miss does not explain a slow B.** Every B had the same 768 / 2 restore. A B of 2393 ms
  and a B of 326 ms restored the same 768 tokens.
- **The effect is on B, mostly.** The flush shows no dose pattern; A shows one small step (2 s over
  1 s, 21.5 ms).

## What is not shown

- **A cause.** The A/B varied the sleep after the flush and nothing else on purpose, but the sleep is
  also idle time, the host load moved during every rep and differed between the arms, and the
  mechanism was not isolated. KV-cache state, LM Studio scheduling, host power or clock state, the idle
  time of the runner and host-load noise all stay open. ROOT_CAUSE: UNKNOWN.
- **That the step is sharp.** The 1 s arm is below the 0 s arm, the 2 s arm is mixed and the 3 s arm
  leans slow. The data fit a rise between 1 and 3 s; they do not locate a threshold, and the bracket
  is open.
- **That the sleep, not the idle time, does it.** The two cannot be separated in this design.
- **That the load did not matter.** The slow arms ran on a more loaded host, the four slowest flushes
  sat at the gate, and a leave-out of four loaded B moves the 2 s verdict to the edge. Not shown
  either way.
- **Independence from the earlier runs.** Same prompt, host and model.
- **A cache-hit rate**, a token-level prefix hash, or anything for another model, route, prompt or
  agent. Generalization: not established.

## Effect on the local LM Studio path

- **Configuration.** Nothing was changed, and nothing was loaded or unloaded.
- **Requests.** The run sent 147 requests to `/api/v0/chat/completions`, read `/api/v0/models` 50
  times (once before r0, once after each rep), and read the server log.
- **Credentials.** None was used or recorded.

## Report

```
FINE_DOSE_STATUS: COMPLETE
ARMS: 0/1/2/3 s
REPS_PER_ARM: 12
LOAD_GATE: BELOW_50   (gated before every flush; waited in 4 reps, 80 s in all; highest reading 49.90)
WAIT_POSITION: BEFORE_FLUSH   (the dose sleep sits between the flush and B; the load wait never does)
PRIMARY_METRIC: B_TTFT
  DIRECTION: D1 INCONCLUSIVE (46/144), D2 YES (108/144), D3 YES (124/144),
             S2 YES (130/144), S3 INCONCLUSIVE (81/144)
  ONSET: 2S   BRACKET: UNRESOLVED   RISE_AFTER_ONSET: NO
  BASELINE_REPRODUCED: YES (0 s median 538 ms)   REPLICATION (3 s): YES
  MAGNITUDE: medians 538 / 358.5 / 731.5 / 1542.5 ms; 3 s over 0 s +1004.5 ms, 2 s over 0 s +193.5 ms,
             1 s below 0 s by 179.5 ms
SECONDARY_METRICS: cache_restore constant (B 768/2 HIT, A 770/0 HIT, flush 1/21 MISS in all 49 reps);
                   host_load higher in the slow arms (means before B 26.27 / 29.78 / 31.47 / 31.08);
                   B total latency rose with the 2 s dose; the flush shows no dose pattern;
                   A shows one small step (2 s over 1 s, 21.5 ms)
HTTP_200_COUNT: 147
TOTAL_SENDS: 147
LOG_ROTATION_EVENTS: 5   (all sends valid)
ROOT_CAUSE: UNKNOWN
NEXT_ACTION: proposal, not run: repeat with arms at 1, 1.5, 2, 2.5 and 3 s, the host load read
             before every send as a pre-set covariate, rules written before the first send
```
