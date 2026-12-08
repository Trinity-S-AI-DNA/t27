# E8: ECSM branch review package (owner reads this + the diff)

Branch: `ecsm-machine-m1` (worktree `~/t27-ecsm-wt`), base `1df5fbebf` (origin/master merge-base).
Chain: `9bcc73954 → fb20c4121 → b04226b5c → c8602a93b` (4 commits, nothing pushed).

## Owner commands

```bash
cd ~/t27-ecsm-wt
git log --oneline 1df5fbebf..HEAD                 # the chain
git diff 1df5fbebf..HEAD                          # full diff (2653 lines)
cd evidence/kv_control_ecsm && shasum -a 256 -c SHA256SUMS   # evidence receipts (needs the worktree-local .v/.vh files present)
```

Worktree-local (untracked by Only-t27 law, receipts in SHA256SUMS):
`ecsm_consts.vh ecsm_dut.vh kv_control.v kv_control_fsm.v tb_kv_control.v tb_kv_control_door.v`
plus option-A leftovers `bootstrap/src/ecsm_machine.rs`, `bootstrap/tests/ecsm_machine_parser.rs` (inert, compiled and green in the full regression).

## Commit report lines (Phase-1 format)

```
9bcc73954 | gen-logic ES-module judge subcommand | suite green at the time | parser_evidence/ | - | fb20c4121
fb20c4121 | machine grammar as nested hook + .t27 conformance fixtures (option B) | 12/12 fixtures, vf-guard legalized 108->109 MEANING | specs/port/bootstrap/src/ecsm_machine_conformance.t27 | - | b04226b5c
b04226b5c | gen-trace: trace emitter with real SHA256 (sha2 crate, 64-hex) | 13/13 ecsm tests; regression 1796/2 (2 pre-existing master reds) | parser_evidence/{TRACE.jsonl,RESULT.json} | ratchet abort 1c gf16 (pre-existing, both trees) | c8602a93b
c8602a93b | trace plan + decide() door: full E1-E6 chain | 6/6 ecsm_trace_tests, 17/17 ecsm, regression 1800/2 (same 2 pre-existing) | evidence/kv_control_ecsm/* (14-file SHA256SUMS, shasum -c OK; live PASS exit 0; slow STALL=1001 REJECT exit 2 twice byte-identical; gen/Icarus/decide re-runs byte-identical) | .v/.vh kept worktree-local per Only-t27 | OWNER REVIEW
```

## What E1-E8 proved

- E1 trace_sha256 = SHA256(TRACE.jsonl bytes); result_sha256 = SHA256(spec || ':ECSM:door' || TRACE.jsonl). Byte-flip in trace OR spec changes the hashes — unit test + independent python hashlib check.
- E2 decided lines carry 9 fields; bound_ms/measured_ms bare JSON numbers (u64), verdict string.
- E3 door derives the verdict from the SPEC (terminal mark + inclusive <= on bounds); boundaries: 0 pass, ==bound pass, bound 0 with measured 0 pass, bound+1 REJECT, u64::MAX REJECT; drift/malformed plan/count mismatch/reorder/wrong state/non-terminal end all fail-closed. No silent fallback.
- E4 slow run (+STALL=1001): measured 1001 ms > 1000 → REJECT at position 1, EXIT=2, reproduced twice, byte-identical.
- E5 Icarus is the first consumer: generic testbench (zero per-machine data — everything via $readmemh of generated artifacts), live fast run: DUT path 1→2→3→4→5, PASS exit 0.
- E6 SHA256SUMS 14 files, shasum -c all OK; anti-drift pair: gen-trace ×2, Icarus ×2, decide ×2 — all byte-identical.
- E7 single sanctioned FROZEN_HASH ceremony; live==seal at commit time: `43a48a38…`.
- E8 this package.

The slow run caught a REAL generated-FSM bug: the defensive `default` arm re-entered Empty from the terminal Done state after ~1M clock edges. Fixed with explicit hold arms; the fixed FSM is what SHA256SUMS pins. That is the door doing its job — evidence over claims.

## Risk table

| # | Risk | Mitigation / status |
|---|------|---------------------|
| 1 | vf_guard legalized 109→111 (two spec paths added, MEANING layer) — policy surface grew | Follows the sanctioned 108→109 precedent; diff is 8 lines in vf_write_gate.c; owner sees it in the diff |
| 2 | Testbench `tb_kv_control_door.v` is hand-written foreign debt | Kept worktree-local (Only-t27); master landing needs `owner-approved-foreign` or a gen-able spec; SHA256SUMS pins its bytes |
| 3 | Generated .v/.vh artifacts not committed | `gen/` is gitignored by policy; SHA256SUMS + EVIDENCE.md are the committed receipts; artifacts reproducible via `t27c ecsm-gen-trace` |
| 4 | Old 12-02 artifacts (kv_control.v, tb_kv_control.v) implement the OLD machine | Marked as history in EVIDENCE.md; current chain is spec → gen-trace → generated FSM → new testbench |
| 5 | 2 regression reds | Pre-existing on master (`parity_with_gen_js`, `vacuous_pass`) — identical before/after the branch |
| 6 | `suite --ratchet` aborts at phase 1c gf16 | Pre-existing in BOTH trees (spec moved to repo root, suite config stale); documented, out of ECSM scope |
| 7 | Option-A leftovers untracked | Inert, compiled and green in the full regression; owner decides keep/delete at review |
| 8 | measured_ms 0 in the fast run | Honest: clocked FSM settles in 1us, whole-ms rounding gives 0; door is inclusive <=, spec's `within 0` terminal hop passes only at 0 |
| 9 | PR #14341 open, branch not pushed | PUSH/PR/MERGE owner-gated; nothing left the machine |

## Honest limitation

The trace plan/door cover the machine-control surface (states, events, guards, actions, bounds, terminal). Expression semantics inside `do` actions is out of scope here — that is Phase 1 S2 (reference interpreter) on the master chain, per owner's ORDER.
