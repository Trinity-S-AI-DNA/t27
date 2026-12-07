# S2 reference interpreter -- differential vs the t27c compiler (2026-12-06)

Spec-first reference semantics for the M5 events door
(`specs/t27b/s2_reference.t27`, module `T27bS2Reference`), checked against the
compiler on a shared case table. A divergence is a bug; none was found.

## Method

- Reference side: `ref_transition(event, guard, action, measured, bound)` and
  `ref_decide(guard, action, measured, bound)` written independently in t27;
  5 tests green under `t27b test` (5 passed, 0 failed).
- Compiler side: `t27c trace specs/t27b/trace_events_ref.t27 --facts <case>.jsonl`
  (binary built with the hash wiring, commit `f7e52663f`).
- Shared table: 10 rows pinned as parallel arrays in the spec
  (`CASE_*`, `CASE_COUNT == 10`, 6 refusals).

## Case table and verdicts

| Case | Event | Guard | Action | Measured | Bound | Reference | Compiler | Verdict |
|------|-------|-------|--------|----------|-------|-----------|----------|---------|
| 00 measured_within | load | true | true | 421 | 1000 | true | true (EXIT=0) | MATCH |
| 01 boundary_equal | load | true | true | 1000 | 1000 | true | true (EXIT=0) | MATCH |
| 02 boundary_over | load | true | true | 1001 | 1000 | false | false (EXIT=1) | MATCH |
| 03 zero_measurement | load | true | true | 0 | 1000 | false | false (EXIT=1) | MATCH |
| 04 guard_unmet | load | false | true | 421 | 1000 | false | false (EXIT=1) | MATCH |
| 05 action_unmet | load | true | false | 421 | 1000 | false | false (EXIT=1) | MATCH |
| 06 zero_bound | load | true | true | 421 | 0 | false | spec refused: "bound after `within` must be a positive integer, got '0'" (EXIT=1) | MATCH |
| 07 slow_console | console | true | true | 500 | 500 | true | true (EXIT=0) | MATCH |
| 08 tamper_same_verdict | load | true | true | 422 | 1000 | true | true (EXIT=0) | MATCH |
| 09 unknown_event | typo_event | true | true | 421 | 1000 | false | spec refused: "unknown event 'typo_event' -- allowed: load, console, network_fail, dom_mutation, dialog, navigation" (EXIT=1) | MATCH |

**Differential result: 10/10 MATCH, 0 divergences.**

A third grammar negative (not a table row): `when undeclared_guard` is refused
by typecheck -- "guard fn 'undeclared_guard' is not declared" (EXIT=1).
Negative fixtures stay out of the corpus on purpose: a permanently broken spec
would break corpus health, so rows 06/09 ran against ephemeral copies and only
their outputs are recorded here.

## Fail-closed and tamper (hash layer)

- No facts at all: EXIT=1, both transitions fail their door
  ("M5 trace: 2 of 2 transitions failed their door"), verdicts false.
- Tamper (row 08 vs row 00): the verdict stays true while one byte moves
  (`measured_ms` 421 -> 422); `trace_sha256` and `result_sha256` both move,
  `spec_sha256` stays. Oracle (`shasum -a 256`) agrees with all three fields
  of RESULT.json: spec `732dd251...`, trace `9a5cf18a...`,
  result `cef6818e...` (= SHA-256 over the 128 ASCII hex chars
  `spec_sha256 || trace_sha256`).

## Bounds

- The compiler side answers the door for declared transitions only; the
  reference mirrors exactly that domain (one line per declared transition).
- Coverage is the case table, not the whole corpus; broadening it to every
  allowlisted event x bound shape is future work for the differential lane.
- The events grammar itself (EventsBlock) is not executable by the `t27b`
  interpreter yet (`unsupported construct EventsBlock`); the S2 spec avoids
  the grammar in executable rows and pins it as data instead.
