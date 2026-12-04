# Evidence: first ECSM as .t27 spec (kv_control MVP)

Date: 2026-12-02. Worktree: ~/t27-ecsm-wt (branch ecsm-machine-m1).
Architecture: .t27 = SSOT spec; t27b = gate-control layer; t27c = compiler.
No new file extension, no new spec language (per corrected ONE SHOT).

## Artifacts + sha256

- specs/kv_cache/kv_control.ecsm.t27
  ed5324a290a77a555f6e0ca398e6a184594a022b8806e41404a6896840639ba8
- evidence/kv_control_ecsm/kv_control.v   (t27c gen-verilog output)
  3de4c8f670a7b9394f2cae5c40e486392a4d67c20efb0000855c2820360912c6
- evidence/kv_control_ecsm/tb_kv_control.v
  db2b59093f11f601e9717fe3d572a185c3a0af1d02b85ee40e58b10a6ca4a0af

## Pipeline (all run from ~/t27-ecsm-wt, binary target/debug/t27c 0.5.2)

1. `./target/debug/t27c parse specs/kv_cache/kv_control.ecsm.t27` — AST OK.
2. `./target/debug/t27c test-report specs/kv_cache/kv_control.ecsm.t27`
   exit 0 — 7 tests / 7 pass / 0 FAIL / 100.0%; invariant proved (comptime).
   Verbatim: evidence/kv_control_ecsm/test_report.txt
3. `./target/debug/t27c gen-verilog specs/kv_cache/kv_control.ecsm.t27` — exit 0.
   Data ports present: state, context_valid, bank_valid, softmax_ok, accum_ok in;
   result out (the on_comb transition surface, T81).
4. Icarus bit-exact — exit 0.
   `iverilog -o tb.vvp tb_kv_control.v kv_control.v && vvp tb.vvp`
   BITEXACT OK: all 11 vectors pass (5 forward transitions, 5 fail-closed
   holds, 1 terminal Done). Verbatim: evidence/kv_control_ecsm/icarus.log
5. Yosys synth — exit 0. `yosys -p "read_verilog kv_control.v; synth -top unknown; stat"`
   60 cells: 21 $_AND_, 20 $_NOR_, 9 $_NAND_, 3 $_ANDNOT_, 3 $_OR_,
   2 $_ORNOT_, 2 $_MUX_. Verbatim: evidence/kv_control_ecsm/yosys.log

## The spec's machine

States: Empty=0 Appended=1 QKDone=2 SoftmaxDone=3 TokenEmitted=4 Done=5.
Events: token_ready q_ready scores_ready weights_ready next_token.
Guards: context_valid bank_valid softmax_precision_ok accumulator_ok.
Actions (t27b gate-control primitives, contract declared in-spec):
kv_append kv_read kv_window kv_precision kv_bank attention_qk
attention_softmax attention_v_accum.
`on_comb` IS the transition function; a false guard holds the state
(fail-closed). Tests cover every transition AND every refusal + negative
control (terminal Done with all guards true).

## Proven / not proven

- PROVEN: spec parses, typechecks, all tests pass, invariant comptime-proved;
  generated RTL simulates bit-exact (11/11) and synthesizes clean.
- NOT PROVEN: lowering through the `machine { ... }` ECSM syntax — the
  contextual parser for machine blocks is uncommitted work in this worktree
  (bootstrap/src/compiler.rs, +230 lines); this MVP uses the module+on_comb
  form the shipping compiler already accepts. gen-verilog emits the module
  name "unknown" (backend quirk, cosmetic). Nothing pushed, no PR, no seal —
  owner GO required.

---

# Trace plan + decide() door (2026-12-04, option B)

Spec-as-SSOT: specs/port/bootstrap/src/kv_control.machine.t27 (machine block).
Everything below is GENERATED from that spec by `t27c ecsm-gen-trace`; the
Icarus testbench (tb_kv_control_door.v) is GENERIC -- it contains no
per-machine data, only $readmemh'd artifacts. The door (`t27c ecsm-decide`)
judges facts against the spec's own bounds and terminal mark, fail-closed.

## Hashes (both cover TRACE.jsonl bytes)

- trace_sha256  3b6c2f8a2bf7654a33bb469c41e21e5978a83b8e08e86b268ad5a629b8918485
- result_sha256 d81f04f85e7a95fb7aa8dd561f71b9eae2f202b9cebf8a7caff31a8849068ce9
  (= SHA256(spec_bytes || ':ECSM:door' || TRACE.jsonl bytes), cross-checked
   independently with python hashlib -- matches)

## Unit tests (cargo test -p t27c --bin t27c ecsm_trace_tests): 6/6 green

- E1 both hashes cover trace bytes; one flipped byte -> different hash (trace
  AND result layers); one changed spec byte -> different result hash.
- E2 decided lines carry all 9 fields; bound_ms/measured_ms are bare numbers.
- E3 boundaries: 0<=bound pass, measured==bound pass (inclusive), bound 0 with
  measured 0 pass, bound+1 REJECT, u64::MAX REJECT, missing/extra facts REJECT,
  reordered facts REJECT, wrong landed state REJECT, plan drift REJECT,
  malformed plan line = infra error, non-terminal end REJECT.
- E4 the generated FSM holds states without transitions (terminal Done never
  falls into the defensive default).

## Live Icarus runs (Icarus = first consumer of the generated artifacts)

- fast (no stall): 5 transitions, DUT path 1->2->3->4->5, settle 1us each --
  facts measured_ms 0 (whole-ms rounding), door PASS, exit 0.
- slow (+STALL=1001): each transition measured 1001 ms -- door REJECT at
  position 1 (1001 > 1000), exit 2, reproduced twice byte-identically
  (DECIDED_SLOW.jsonl / DECISION_SLOW.json).
- The slow run caught a REAL generated-FSM bug: the defensive `default` arm
  re-entered Empty from the terminal state after ~1M clock edges. Fixed by
  emitting explicit hold arms for states without transitions; fixed FSM is
  what SHA256SUMS now pins.

## Anti-drift pair (byte-identical re-runs)

- gen-trace twice into scratch dirs: diff -r clean (all 7 artifacts).
- committed artifacts == scratch re-run artifacts (diff per file clean).
- Icarus re-run: facts.jsonl byte-identical; decide re-run: DECIDED.jsonl +
  DECISION.json byte-identical.
- SHA256SUMS (14 files) -- `shasum -a 256 -c SHA256SUMS`: all OK.

## Honest notes

- measured_ms 0 in the fast run is real: the clocked FSM settles in 1us;
  in whole milliseconds that rounds to 0. The door's inclusive `<=` handles
  the spec's `within 0` terminal hop.
- The 2026-12-02 gen-verilog artifacts above (kv_control.v / tb_kv_control.v)
  are the EARLIER pipeline; they do NOT implement the current machine block
  (their RTL loops TokenEmitted->Appended). Kept for history; the current
  chain is spec -> ecsm-gen-trace -> generated FSM -> this testbench.
