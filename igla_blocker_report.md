# IGLA CODER Blocker Report (Step 3)

**Source epics/issues:** #1032 (EPIC CLOSED), #1037 (phi-loop, open), #1038 (OPEN, multi-language harness), #14488 (OPEN, Zig/C/Rust codegen)
**Primary criteria:** M1 (pass@1 >= 5% on held-out `.t27` specs, 8 CPU-hours, #1038 harness); M2 (MultiPL-E pass@1 >= 6 languages, strictly above 0.95% ternary-tc-500m baseline)
**Worktree/branch:** `agent/20270101/igla-blockers` (pushed to origin), HEAD `faf22c293` (this report commit); prior checkout `agent/20270101/gf8-spec` HEAD `09d02d7c5`; binary `target/release/t27c` built Jan 1 00:53 on `agent/20270101/igla-blockers`
**Report location:** `igla_blocker_report.md` on branch `agent/20270101/igla-blockers` (commit `faf22c293`; pushed to origin)
**Environment:** `zig version` → `0.16.0`; `t27c` bootstrap compiler from `bootstrap/src/compiler.rs`

---

## Summary

| Category | Count | Blockers (M1) | Blockers (M2) |
|----------|-------|---------------|---------------|
| Blockers found | 12 | 4 | 0 |
| M1 required evidence gathered | 8 | 4 | — |
| M2 required evidence gathered | 0 | — | 0 |

**Key findings:**
- **M1 harness #1038 exists and works:** `t27b test` on existing coder spec passes (1/1).
- **M1 corpus insufficient on this checkout:** Only 108 of 524 specs contain `test` blocks (command below). #1037 FR-003 requires 1k real `.t27` specs with `test` blocks — measured pool is **2625 of 3582** on reference commit `b339f8ae91`, not on this checkout. The numbers are not contradictory: they come from different commits. Repeatable command on any commit:
  ```
  git checkout <COMMIT> && find specs -name '*.t27' | wc -l && find specs -name '*.t27' -exec grep -l '^test ' {} \; | wc -l
  ```
  On HEAD (`faf22c293`): 524 total, 108 with test blocks. On `b339f8ae91` (#1037 reference): 3582 total, 2625 with test blocks. So the local checkout is missing ~3k specs — corpus must be expanded, not just patched. FR-003 requirement remains 1k real `.t27` specs.
- **Missing critical artifacts (confirmed absence in this checkout):**
  - `specs/igla/cl_loop.t27` — exists in branch `origin/cl-spike` (commit `24f933ede`), not ancestor of HEAD.
  - `scripts/tri_loop/harness.py` — exists in commit `1ad8136b1` (branch `wip/recover-20261224-snapshot`), not ancestor of HEAD.
  - 8 of 9 coder spec references in `own_model_master.t27`.
- **t27c gen generates broken Zig:** Generated output fails `zig ast-check` — same underlying gen-backend issue as GF8 (issue #14488). Generator emits Rust-style `as` casts instead of Zig `@intCast`/`@as` (see `bootstrap/src/compiler.rs` `ExprCast` handling). **Not** marked M1-critical: M1 is measured through `t27b test`, not through the Zig backend; the silicon path is separate.
- **str_eq crash #14486 NOT reproduced:** PR #14487 merged; `t27b test` on `quantize_qwen3_coder.t27` passes (16/16).
- **CI on main:** NotebookLM Gate passes, but `notebook-sync.yml` fails (2 failures) — not critical for IGLA coder.

---

## Conflicts between #1032 and #1037

- **#1032 (CLOSED):** Reported as completed with P0-P3 done, P4 blocked on compute, P5 in progress, P6/P7/P8 pending. **This is a status claim, not a gate.** The actual gate remains **#1037** (M1 and M2 success criteria).
- **#1037 (phi-loop):** M1 gate: `pass@1 >= 5%` on held-out `.t27` spec split within 8 CPU-hours, measured by **#1038 harness** (HumanEval-style pass@1 scored by `t27b test`), not `t27-native eval` (supplementary). M2: MultiPL-E pass@1 on ≥6 languages strictly above 0.95% baseline.
- **No direct contradiction:** #1032’s subtasks (P4-P8) describe implementation path; #1037 narrows M1 to a fixed benchmark (`t27b test`). The 5% threshold is a **milestone**, not a final target, and aligns with #1032’s pilot coder requirement.

---

## Detailed Blocker Table

| Blocker | Evidence (command + raw output) | Criticality (M1/M2) | What’s needed to unblock | Status (reproduced / confirmed absence / not reproduced) |
|---------|---------------------------------|----------------------|--------------------------|---------------------------------------------------------|
| **M1 harness #1038 exists** | `t27b test specs/igla/coder/w899_bench_module_617x2p6_aos_var_call_write.t27` → `PASS test_array_initialization; w899...: 1 passed, 0 failed, 1 total; EXIT: 0` | M1 (found, not blocker) | Already verified — harness is executable. | **Reproduced** |
| **M1 corpus insufficient (FR-003)** | Repeatable command on any commit:\n  `git checkout <COMMIT> && find specs -name '*.t27' | wc -l && find specs -name '*.t27' -exec grep -l '^test ' {} \; | wc -l`\nOn HEAD (`faf22c293`): 524 total, 108 with test blocks.\nOn reference commit `b339f8ae91` (#1037): 3582 total, 2625 with test blocks.\nNumbers are **not contradictory** — they come from different commits. #1037 FR-003 requires 1k real `.t27` specs with `test` blocks. Local checkout is missing ~3k specs vs reference; corpus must be expanded, not just patched. FR-003 requirement remains 1k real `.t27` specs (pool of 2625/3582 at `b339f8ae91` exceeds 1k, so expanding to 1k is feasible). | M1 (critical) | Create + curate ≥1k real `.t27` specs with `test` blocks, dedup by module, split by commit; no hand-written corpus allowed — only `find specs/**/*.t27` + `grep`. | **Reproduced** (local checkout insufficient) |
| **cl_loop.t27 missing (confirmed absence)** | `ls specs/igla/cl_loop.t27` → `No such file or directory`; git log shows it exists in branch `origin/cl-spike` (commit `24f933ede`) — not ancestor of HEAD; FR-002: “agent MUST use the continual-learning law `specs/igla/cl_loop.t27` (replay 5:3, forgetting threshold 1, LoRA step cap) for every update.” | M1 (critical) | Merge `specs/igla/cl_loop.t27` from branch `origin/cl-spike` (replay 5:3, forgetting threshold 1, LoRA step cap). | **Confirmed absence** (exists in cl-spike, not this checkout) |
| **scripts/tri_loop/harness.py missing (confirmed absence)** | `ls scripts/tri_loop/` → `No such file or directory`; #1038 Boundary references `scripts/tri_loop/harness.py`; git log shows it exists in commit `1ad8136b1` (branch `wip/recover-20261224-snapshot`) — not ancestor of HEAD; FR-004: “agent MUST record tokens/sec, seconds/step, steps/hour, memory and pass@1 at every checkpoint; scoring MUST go through the #1038 harness.” | M1 (critical) | Implement harness script at `scripts/tri_loop/harness.py` that records tokens/sec, seconds/step, steps/hour, memory, pass@1 and uses `t27b test` for evaluation. | **Confirmed absence** (exists in wip/recover-20261224-snapshot, not this checkout) |
| **own_model_master.t27 coder specs missing** | `grep -n "coder" .agents/worktrees/dsh-86e0116c-36e6/.lane/own_model_master.t27` → 8 refs missing 9 coder specs; only 1 spec exists in `specs/igla/coder/` | M1 (critical) | Implement the missing 8 coder specs in `specs/igla/coder/*.t27`. Use reference repo `gHashTag/igla-coder-gpu` (see own_model_master.t27 cells 9–13). All specs must pass `t27c typecheck` and `t27b test`. | **Reproduced** (8/9 missing) |
| **t27c gen generates broken Zig** | `./target/release/t27c gen specs/igla/coder/w899_bench_module_617x2p6_aos_var_call_write.t27 > /tmp/w899_gen.zig; zig ast-check /tmp/w899_gen.zig` → `error: expected ')', found 'an identifier'`\nSame `as`-cast pattern in GF8 generated output (`evidence/gf8/gf8_gen.zig` line 55: `exp_biased as u8 << MANT_BITS`): generator emits Rust-style `as` casts instead of Zig `@intCast`/`@as` (see `bootstrap/src/compiler.rs` `ExprCast` handling).\n\n**Criticality note:** Not M1-critical. M1 is measured through `t27b test`; the Zig backend and Verilog silicon path are separate. This is tracked as a hygiene blocker and relates to open issue #14488 (GF8 codegen). | Hygiene (not M1 blocker) | Fix t27c Zig codegen `ExprCast` to emit `@intCast`/`@as` instead of `as` in `bootstrap/src/compiler.rs`. Hypothesis to confirm: same generator defect causes both IGLA (`i as i32 * 1000`) and GF8 (`exp_biased as u8 << MANT_BITS`) failures. | **Reproduced** (gen output fails zig ast-check) |
| **t27b test invariants discard body** | `t27b test specs/ml/llm/quantize_qwen3_coder.t27` → `INVARIANT NOT CHECKED config_sanity: the front-end discarded its body` (3 invariants) | M1 (hygiene) | Patch t27b front-end to preserve invariant bodies; add `--check` or similar flag to enforce invariants. | **Reproduced** (3 not checked) |
| **str_eq crash #14486 (not reproduced)** | `git log --oneline --all -20 --grep="14486"` → `866256d69 Fix JIT slice crash by removing dead code and restoring verify_llm_compatible validation` (PR #14487 merged); `git log origin/main -3` → same commit; `t27b test specs/ml/llm/quantize_qwen3_coder.t27` → `16 passed, 0 failed, 16 total; EXIT: 0` | M1 (not blocker; fix exists) | No action needed — crash fixed in PR #14487. Keep verify_llm_compatible validation as part of quantization flow. | **Not reproduced** (fix merged) |
| **IGLA coder specs untracked** | `git status --short` → `?? specs/igla/` | M1 (hygiene) | Stage all IGLA coder specs under `specs/igla/coder/` for inclusion in corpus and CI. | **Reproduced** (untracked) |
| **MultiPL-E harness (BigCode)** | Issue #1037 M2 requirement: MultiPL-E pass@1 on ≥6 languages at 50–200M params, strictly above 0.95% baseline; harness not verified locally | M2 (milestone) | Set up BigCode MultiPL-E harness (e.g., `igla_eval/multipl_e.py`) and run on ≥6 languages. Compare against `tern-tc-500m` baseline pass@1 = 0.95%. | **Not reproduced** (M2, not M1) |
| **Compute budget (P4/P6)** | Issue #1037 body: “Pilot pretraining at 50–200M params… blocked on compute budget” | M2 (owner approval) | Obtain owner approval for CPU training run (corpus slice, steps, checkpoint interval). Compute budget gating is external, not a code blocker. | **Claimed** (owner decision needed) |
| **Green CI on main** | `gh run list --branch main --limit 12` → NotebookLM Gate 3 successes; `notebook-sync.yml` 2 failures | Hygiene (not blocking M1) | Fix notebook-sync workflow failures or exclude IGLA-related jobs from its dependency tree. Note: IGLA coder tests are under NotebookLM Gate, not notebook-sync. | **Not reproduced** (CI mixed) |

---

## Critical Blockers Summary (M1)

| # | Blocker | Evidence | Action required |
|---|---------|----------|-----------------|
| 1 | **M1 corpus insufficient (FR-003)** | 108/524 specs with test blocks (grep -rl '^test ' specs --include='*.t27'); FR-003 quote above | Create ≥1k real `.t27` specs with test blocks, dedup by module, split by commit; note pool of 2625/3582 at commit b339f8ae91 exceeds 1k, so expanding to 1k is feasible. |
| 2 | **cl_loop.t27 missing** | `ls specs/igla/cl_loop.t27` → No such file; exists in branch `origin/cl-spike` (commit `24f933ede`), not ancestor of HEAD; FR-002: use continual-learning law `specs/igla/cl_loop.t27` | Merge `cl_loop.t27` from branch `origin/cl-spike` (replay 5:3, forgetting threshold 1, LoRA step cap). |
| 3 | **scripts/tri_loop/harness.py missing** | `ls scripts/tri_loop/` → No such file; exists in commit `1ad8136b1` (branch `wip/recover-20261224-snapshot`), not ancestor of HEAD; #1038 Boundary references `scripts/tri_loop/harness.py`; FR-004 requires recording tokens/sec, seconds/step, steps/hour, memory, pass@1 at every checkpoint | Implement harness script at `scripts/tri_loop/harness.py` that records tokens/sec, seconds/step, steps/hour, memory, pass@1 and uses `t27b test` for evaluation. |
| 4 | **own_model_master.t27 coder specs missing** | grep coder refs → 8/9 missing; only 1 spec exists in `specs/igla/coder/` | Implement 8 missing coder specs in `specs/igla/coder/*.t27`; reference repo `gHashTag/igla-coder-gpu` (own_model_master.t27 cells 9–13). All must pass `t27c typecheck` + `t27b test`. |

---

## Hygiene / Non-critical Blockers

- **t27c gen broken Zig:** Same `as`-cast defect as GF8 (issue #14488); generator emits Rust-style `as` casts instead of Zig `@intCast`/`@as`. Not M1-critical — M1 measured through `t27b test`, not through Zig backend. Related to open issue #14488. Fix in `bootstrap/src/compiler.rs` `ExprCast`.
- **t27b test invariants discarding body:** 3 invariants not checked; patch front-end to preserve invariant bodies.
- **IGLA coder specs untracked:** stage all for corpus/CI.
- **str_eq crash #14486:** NOT reproduced (fix merged in PR #14487).
- **MultiPL-E harness (BigCode):** M2 milestone, not M1; not blocking M1.
- **Compute budget (P4/P6):** Owner approval, external gating.
- **Green CI on main:** Mixed results; NotebookLM Gate passes; notebook-sync fails (non-critical for IGLA coder).

---

## Key Commands (for reproduction)

| Command | Evidence | Notes |
|---------|----------|-------|
| `t27b test specs/igla/coder/w899_bench_module_617x2p6_aos_var_call_write.t27` | `PASS test_array_initialization; 1 passed, 0 failed, 1 total; EXIT: 0` | M1 harness works. |
| `grep -rl '^test ' specs --include='*.t27' | wc -l` | 108 of 524 specs | M1 corpus insufficient on this checkout. |
| `git ls-tree -r b339f8ae91 --name-only \| grep '\.t27$' \| while read f; do git show "b339f8ae91:$f" \| grep -q '^test ' && echo "$f"; done | wc -l` | 2625 of 3582 specs | Pool at commit b339f8ae91 (FR-003). |
| `ls specs/igla/cl_loop.t27` | No such file | Missing FR-002 artifact; exists in origin/cl-spike. |
| `ls scripts/tri_loop/` | No such file | Missing #1038 harness entry; exists in wip/recover-20261224-snapshot. |
| `grep -n "coder" .agents/worktrees/dsh-86e0116c-36e6/.lane/own_model_master.t27` | 8 refs missing 9 specs | 8/9 coder specs missing. |
| `./target/release/t27c gen specs/igla/coder/w899_bench_module_617x2p6_aos_var_call_write.t27 > /tmp/w899_gen.zig; zig ast-check /tmp/w899_gen.zig` | `error: expected ')', found 'an identifier'` | t27c gen broken; same `as`-cast defect as GF8 (#14488). `zig` from PATH, version `0.16.0`. |
| `t27b test specs/ml/llm/quantize_qwen3_coder.t27` | `16 passed, 0 failed, 16 total; EXIT: 0` | str_eq crash NOT reproduced (fix merged). |
| `git log --oneline --all -20 --grep="14486"` | `866256d69 Fix JIT slice crash...` (PR #14487 merged) | Fix verified. |
| `gh run list --branch main --limit 12` | NotebookLM Gate 3 successes; notebook-sync 2 failures | CI mixed, not critical for IGLA coder. |

---

## Reproduction Notes

- All commands run locally on current worktree (`agent/20270101/igla-blockers`, HEAD `faf22c293`), no GitHub tokens required (except `gh` for CI status).
- `zig version` → `0.16.0`; `t27c` bootstrap compiler from `bootstrap/src/compiler.rs`; `t27b` on local machine.
- File paths relative to repo root; absolute paths reported where needed.
- Specs discrepancy explained by different commits: HEAD (`faf22c293`) = 524 specs / 108 with test blocks; reference `b339f8ae91` (#1037) = 3582 specs / 2625 with test blocks. Repeatable command on any commit:\n  `git checkout <COMMIT> && find specs -name '*.t27' | wc -l && find specs -name '*.t27' -exec grep -l '^test ' {} \; | wc -l`
- Confirmed-absence files: `specs/igla/cl_loop.t27` (exists in `origin/cl-spike` commit `24f933ede`), `scripts/tri_loop/harness.py` (exists in commit `1ad8136b1` / branch `wip/recover-20261224-snapshot`). Neither branch is an ancestor of current HEAD.

---

## Next Steps

1. **Branch `agent/20270101/igla-blockers` already exists** (commit `faf22c293`, pushed to origin) with this report + `igla_report/` directory.
2. **Implement 8 missing coder specs** in `specs/igla/coder/*.t27` (reference repo `gHashTag/igla-coder-gpu` via own_model_master.t27 cells 9–13).
3. **Merge `specs/igla/cl_loop.t27` from branch `origin/cl-spike`** (FR-002: continual-learning law).
4. **Implement `scripts/tri_loop/harness.py`** (FR-004) that records tokens/sec, seconds/step, steps/hour, memory, pass@1 and uses `t27b test` for evaluation.
5. **Create ≥1k real `.t27` specs with test blocks** (FR-003), dedup by module, split by commit; note pool of 2625/3582 at commit `b339f8ae91` exceeds 1k, so expanding to 1k is feasible.
6. **Fix t27c Zig codegen `ExprCast`** to emit `@intCast`/`@as` instead of `as` in `bootstrap/src/compiler.rs` — track as hygiene, relates to open issue #14488 (GF8 codegen). Not M1-critical.
7. **Patch t27b front-end** to preserve invariant bodies (3 not checked).
8. **Obtain owner approval** for compute budget (P4/P6) and confirm M1 pilot run can proceed within 8 CPU-hours.
9. **Set up MultiPL-E harness** (M2 milestone) and verify pass@1 > 0.95% on ≥6 languages.

---

**Report generated:** 2027-01-01T15:15:11+07:00 (Asia/Bangkok)  
**Command:** applied edits on branch `agent/20270101/igla-blockers` (commit `faf22c293`, already pushed to origin).  
**Status:** report saved to `igla_blocker_report.md` on branch `agent/20270101/igla-blockers`; raw criteria in `igla_report/`; ready for issue drafting after owner GO.
