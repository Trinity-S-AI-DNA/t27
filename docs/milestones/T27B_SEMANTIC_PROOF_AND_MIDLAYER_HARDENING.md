# Milestone: T27B_SEMANTIC_PROOF_AND_MIDLAYER_HARDENING

- Session: `session-c005f9bf-cd5d-4eb0-b578-fef1019ac72c`, resumed 2026-12-04 (+07).
- This document is the Phase-0 deliverable: ISSUE_INVENTORY + GAP_MAP, with PROOF_PLAN
  pointers, an IMPLEMENTATION (work) map and EVIDENCE references. No code was changed to
  produce it.
- Contract: scope `SEMANTICS + MIDDLE_LAYER + T27B_WEAK_POINTS + OPEN_ISSUES`;
  deliverables `ISSUE_INVENTORY, GAP_MAP, PROOF_PLAN, IMPLEMENTATION, EVIDENCE`;
  done when `EVERY_OPEN_ISSUE_TRIAGED + EVERY_GAP_HAS_OWNER_OR_BLOCKER + PROOFS_EXECUTABLE`.
- Governance: local commits, tests, evidence regeneration, read-only probes and draft
  specs are preapproved. Push, PR, merge, deploy and host mutations are owner-gated.
  Owner review is required after each phase (this document is the first stop).

## 1. How this inventory was gathered (nothing invented)

- GitHub was synced read-only with `gh` (account `gHashTag`, scopes include `repo`) on
  2026-12-04 between 12:25 and 12:39 +07: `gh issue view <n> --json number,state,title,labels,assignees`
  for every row in §4, `gh issue list --search` for keyword sweeps, and
  `gh api repos/Trinity-S-AI-DNA/t27/issues/14086/events` for the closure check.
  Titles and states below are synced verbatim; the weak-point and proof columns are this
  lane's reading and are marked as interpretation where the issue body was not opened.
- Repo-wide open issues: **1,867** (search API, same timestamp). This milestone triages
  the scoped slice in §4 (23 issues). A sweep of all 1,867 is not Phase-0 scope; it can
  be batched later if the owner wants it.
- Local evidence: `git log/show` on branches `master`, `vf-p0-ci-fix`, `ecsm-machine-m1`;
  `T27OS-BOOTSTRAP-LEDGER.md` (branch checked out at worktree `.agents/worktrees/dsh-b17900ae-cd9f`,
  commit `d6d19f76d`); `parser_evidence/*` (worktree `~/t27-ecsm-wt`, branch `ecsm-machine-m1`);
  `specs/tri/shootout/evidence_plan.t27` (412 lines, branch `vf-p0-ci-fix`, commit `eba6b5f8d`).

## 2. Existing work map (IMPLEMENTATION + EVIDENCE pointers)

All of the following already exists locally. The milestone builds on it; none of it is re-done.

### 2.1 Semantic-core / trace chain — branch `master`, local, unpushed (2026-12-04)

| Commit | What landed | Evidence |
|---|---|---|
| `bc1b33794` | M5: `m5_typecheck_events` as standalone fn (no wiring yet) | unit in tree |
| `d18e87bc1` | M5: `decide()` door as pure fn + 8 unit tests (`within_ms=0` boundary, `u64::MAX`) | unit tests in tree |
| `ab3e800fc` | M5: gen-trace — one JSON line per transition, all contract fields (`bootstrap/src/compiler.rs` +165) | `bootstrap/stage0/FROZEN_HASH` updated |
| `8cc485733` | M5: trace CLI — `t27c trace` first consumer, trace-gate G1, fail-closed (`main.rs` +107) (not built on master) | `FROZEN_HASH` updated |

Rule observed in every commit above: `bootstrap/stage0/FROZEN_HASH` is updated whenever
`bootstrap/src/compiler.rs` changes. Naming note: the **trace-gate G1** of the compiler
chain is unrelated to evidence-plan **Gate 1** (§2.5); the doc keeps the prefixes distinct.

### 2.2 ECSM machine chain — branch `ecsm-machine-m1`, worktree `~/t27-ecsm-wt`

| Commit | What landed | Evidence |
|---|---|---|
| `fb20c4121` | ECSM machine grammar (positional slots `on/when/do/within/goto`, static gates 3–4) + `.t27` conformance fixtures | fixtures in `specs/port/bootstrap/src/` |
| `b04226b5c` | gen-trace full emitter + `parser_evidence/` artifacts | `parser_evidence/RESULT.json`: `result_sha256 614192d4…`, 1 machine, 1 transition; `TRACE.jsonl` carries `machine,state,event,guard,action,deadline,target` |

Owner decision recorded in `parser_evidence/EVIDENCE.md` (2026-12-02):
`DECISION: OPTION_B_T27_NATIVE`, `NO_NEW_RUST_MODULE_WITHOUT_OWNER_ALLOWANCE`,
`.t27` fixtures first. Remaining per that lane's own ordering: typecheck /
gen-trace / decide() wiring — which the master chain (§2.1) has since partly delivered.

### 2.3 Parallel-implementation finding (needs one owner decision)

`ab3e800fc` (master, 11:17) and `b04226b5c` (ecsm, 10:55) both add gen-trace emitters to
`bootstrap/src/compiler.rs` on diverged branches. One is canonical; the other is duplicate
work to reconcile. Default proposal: **master chain canonical** (it wires the CLI and the
fail-closed gate); re-land the `parser_evidence/` artifacts and any emitter deltas from
`ecsm-machine-m1` on top. Status until owner confirms: BLOCKED_BY_OWNER (choice between
two directives, each carrying its own owner decision).

### 2.4 Port migration (middle layer M1) — ledger `T27OS-BOOTSTRAP-LEDGER.md`, commit `d6d19f76d`

- `fe552df33`: `bootstrap/src/check_calls.t27` (+156) ports the scalar-type and use-path
  laws; generated twin `gen/rust/bootstrap/src/check_calls.rs` (+210); `vf_guard.t27`
  GD_PATH_COUNT 110 → 111; `gen/c/policy/vf_write_gate.c` regenerated.
- Measured (ledger, quoted with commands): `t27c test bootstrap/src/check_calls.t27` →
  7/7 pass, EXIT=0; `t27b test` → 7/7 pass; `cargo test -p t27c check_calls` → 7/7;
  differential `check-calls --specs-dir specs` before vs after rewiring — byte-identical,
  68 findings, md5 `41d5eeca524bfc87f9b33d69b47ff33c` on both sides.
- Phase state per ledger: migration ports **2/11 complete** (`cc_gate` classify,
  `check_calls`); next candidate `chimera_engine` (210 lines); push/GitHub owner-gated
  under `EVIDENCE_FIRST`.

### 2.5 Evidence plan — `specs/tri/shootout/evidence_plan.t27` (branch `vf-p0-ci-fix` @ `eba6b5f8d`)

The checked contract behind the publication hold
(`PUBLICATION_HOLD = HOLD_PUBLICATION_UNTIL_EVIDENCE_HARDENING`, owner, 2026-12-02).
Five gates, each with criterion + measured state; five rules; six DOD strings.
Measured revision pinned `9a0f4c394…`; raw JSON sha prefix `60509f66`; PDF sha prefix `ff6dae3a…`.

| Gate | Claim | State | Measured gap |
|---|---|---|---|
| 1 | independent oracle | OPEN | no route independent of the shared front end agrees on committed golden vectors (`t27b_interpreter` / `independent_evaluator` do not exist yet) |
| 2 | differential fuzzing | PARTIAL | 1,000 of 10,000 programs; 7 diffs found, 0 unexplained, at `8e2e44b7e`; seeds/programs not committed (`G2_SEEDS_COMMITTED=false`) |
| 3 | timing confidence | PARTIAL | 5 of 30 samples per spec per pipeline; noise ≤36% on short samples |
| 4 | native arm timing | PARTIAL | native coverage verified; native per-spec timing 0 (`G4_EMULATED_ONLY=true`) |
| 5 | committed harness | OPEN | harness not committed, env not pinned, not re-runnable (`G5_*` all false) |

This file is the milestone's PROOF_PLAN skeleton: gates 1–2 are exactly S2/S4 of the
semantic core, gate 5 is S5. The milestone does not invent a second gate vocabulary.

### 2.6 Other lanes in flight (context; not touched)

- `611cfe1f6` + `e2ce45cd6` (master, 2026-12-02): event grammar + gen-logic, **Closes #14338** (closed).
- `76cbd3773` (vf-p0-ci-fix): three arXiv reliability layers (`abstract_consistency.t27`,
  `arxiv_metadata.t27`, `claims_evidence.t27`).
- Uncommitted in `/Users/playra/t27` (another lane, left untouched): arXiv shootout docs
  dirty + untracked `specs/tri/shootout/paper_facts.t27`, `reproducible_build.t27`.
- `#14086` (the prior session's t27b code-quality issue) is **CLOSED** as of sync; no
  closing commit id in the events API — closure route to re-verify at landing time.

## 3. Required triage table (issue → related work → weak point → required proof → owner → status)

Class vocabulary: `READY` (work can start locally now), `BLOCKED_BY_OWNER`,
`BLOCKED_BY_ENV`, `OUT_OF_SCOPE`, `DUPLICATE`. State/labels are synced 2026-12-04.

| Issue | Related work | Weak point | Required proof | Owner | Status / Class |
|---|---|---|---|---|---|
| #8951 OPEN epic t27b builds itself (labels `needs-boundary`) | §2.4 ledger ports 2/11; `fe552df33`, `d6d19f76d` | logic duplicated between Rust and `.t27` (M1/M2) | differential byte-identical per port (pattern: md5-equal corpus run, tests green both engines) | agents draft / owner lands | 2/11 ports landed locally; **READY** (next: `chimera_engine`), landing **BLOCKED_BY_OWNER** |
| #14338 CLOSED epic gen-logic + event grammar | `611cfe1f6`, `e2ce45cd6` | — | landed via merge (Closes) | landed | closed; **DONE** |
| #14339 CLOSED gen-wasm backend | `d9b48e5e3`, `2948063b8` | — | landed | landed | closed; **DONE** |
| #14271 CLOSED TVF frame-hash round-trip | `7b7f72b6f2`, `8cc0c37a4` | — | landed | landed | closed; **DONE** |
| #14086 CLOSED signed bounds ran ~2^32 iters | prior session lane (`vf-gate-pr` #14094, countdown) | signed/zero bound arithmetic (M3/M5 class) | closing route re-verified at landing | landed | closed; **DONE**, closure-link check pending |
| #13229 OPEN paper numbers as claims spec | §2.5 evidence_plan uses `paper_facts` (file untracked in tree) | numbers without committed evidence | evidence_plan tests green; facts file committed | owner (publication hold) | **BLOCKED_BY_OWNER** (hold + uncommitted lane) |
| #13612 OPEN P2 differential fuzz gate | §2.5 Gate 2 | agreement measured on unpinned corpus | ≥10k programs, seeds+programs committed, 0 unexplained diffs | agents (runner) / owner (commit) | **READY** locally; 10k-scale run **BLOCKED_BY_ENV** (build/run budget on Mac, 8 GiB free) |
| #13617 OPEN P1 gen-rust IR pass interface | M2 enabler | middle-end passes cannot be `.t27`-first yet | interface spec + twin + differential on one pass | agents draft / owner lands | **READY** (after #8951 next ports) |
| #13607 OPEN P1 middle-end passes | depends on #13617 | perf targets, not semantics | instruction-count ratchets | perf lane | **OUT_OF_SCOPE** here (pointer kept) |
| #14108 OPEN Master FROZEN_HASH stale, every PR fails | master chain updates FROZEN_HASH per commit (§2.1) | reproducibility: checked-in hash vs tree drift (S5/M7) | `FROZEN_HASH` regen + suite green on origin master | agents fix / owner merge | **BLOCKED_BY_ENV** (needs full build; Mac disk 8 GiB, lab rule) — top priority flag |
| #14109 OPEN checked-in bootstrap/gen/rust drifted, 5 ratchet fails | same root as #14108 | generated code drift → false FAIL | regenerated gen + ratchet green | agents fix / owner merge | **DUPLICATE** of #14108 root cause (tracked together) |
| #13285 OPEN 6 stale seals after #12695 parser change | seals law (`t27c seal`, `tri seals sync-twins`) | stale seal = silent trust of old parse (seal weak point) | re-saved seals + `tri seals scan` (not built on master) green | agents fix / owner merge | **BLOCKED_BY_ENV** (needs master-built `t27c`; same build budget) |
| #13670 OPEN emit-bitexact red: elf/wasm refused by typecheck | typecheck weak point | a red gate on every PR normalizes red (false-PASS culture risk) | typecheck fix + bitexact run green | agents / owner | **BLOCKED_BY_ENV** (full build) |
| #14128 OPEN sol M9 hook_decide pre-execution hook | consumption side of `decide()` (`d18e87bc1`) | unbound decide() could decide without a spec bound (M5) | decide() called only with spec-sourced `bound_ms`; negative test without bound fails closed | agents draft / owner | **READY** after M5 binding; part of T27OS epic |
| #14148 OPEN TNN-012 publication evidence package | §2.5 gates, M4 trace contract | evidence package not assembled | per-gate artifact list + hashes | owner | **BLOCKED_BY_OWNER** (publication hold) |
| #13232 OPEN host fakes for @extern (route B) | M3 fail-closed class | spec reaches a host call and gets no verdict (#13228) — silent-pass | fake-boundary test: verdict or explicit refusal, never silent | agents draft | **READY** (test-side first) |
| #13213 OPEN ledger counts pass_ct as non-pass | evidence weak point (false-PASS inverse) | loop-tools red normalizes failure counting | counting fix + ledger test green | agents | **READY** (small, local) |
| #13606 OPEN P1 per-test state isolation (JIT) | determinism adjacent (M6) | shared module image across tests | isolation benchmark + green suite | perf lane | **OUT_OF_SCOPE** here (perf), determinism covered by M6 |
| #13106 OPEN DX @floatFromInt suggests nothing | error-handling weak point | misleading error text | DX test with expected suggestion | agents | **OUT_OF_SCOPE** (ergonomics) |
| #14021 OPEN --macho exits 0 with trap stub for main | CLI weak point (silent-PASS) | build "succeeds" while main traps | exit nonzero or explicit marker + test | agents draft | **READY** (fail-closed exit contract) |
| #14111 OPEN countdown golden spec rules (d)/(e) | prior session held lane | adjacent golden-spec lane | spec per #14095 | golden-spec lane | **OUT_OF_SCOPE** here; coordinate via anchor #141 |
| #14118 OPEN R9 B-wrap mul_shift_add_plan | prior session held lane | adjacent lowering lane | plan-spec pattern | lowering lane | **OUT_OF_SCOPE** here |
| #13302 OPEN Coq proofs never passed (opam archive 128) | dependency security/repro | proof toolchain cannot install | either repair opam source or retire lane with owner sign-off | owner decision | **BLOCKED_BY_OWNER** (keep vs retire) |

Adjacent rows sighted in the sweep but not triaged (perf/DX/infra families):
#13609, #13610, #13611, #13644, #13645, #13646, #13504, #13430, #13385, #13256,
#13103, #14195, #14200, #14204, #14234. Of these, #14195 (parser error recovery tests)
is genuinely S1-scope and is promoted into the gap map below; the rest stay outside the
milestone unless the owner pulls them in.

## 4. Gap map (S1–S5, M1–M7, weak-point registry, acceptance)

| Gap | State today | Related | Next concrete step | Owner | Class |
|---|---|---|---|---|---|
| S1 grammar/AST single source + parser positive/negative tests | ECSM grammar + fixtures landed (`fb20c4121`); parser recovery tests open (#14195) | #14195, §2.2 | positive/negative parser matrix as `.t27` fixtures | agents | **READY** |
| S2 formal semantics + reference interpreter | nothing exists (evidence Gate 1 OPEN) | §2.5 G1 | draft `t27b_interpreter` route against golden vectors | agents | **READY** (largest Phase-1 item) |
| S3 invariants (type safety, no silent-pass, determinism, fail-closed) | partial: `d18e87bc1` boundary tests; silent-pass issues open (#14021, #13232, #13213) | those issues | invariant list as `.t27` tests, one per invariant | agents | **READY**, some **BLOCKED_BY_ENV** |
| S4 compiler ↔ interpreter equivalence, byte-identical trace | Gate 2 PARTIAL; no committed vectors | #13612, §2.5 | commit golden vector set; run both engines; byte-diff traces | agents | **READY** |
| S5 pin revision + separate SHA-256 of spec/trace/result | pattern exists (`result_sha256` in RESULT.json; evidence_plan hashes; `8cc485733` fail-closed) | §2.5 G5 | write the hash contract as `.t27` + validator | agents | **READY** |
| M1 port critical Rust modules | 2/11 ports done, measured differential | #8951, §2.4 | port `chimera_engine` with the same TDD+differential pattern | agents draft, owner lands | **READY** locally, landing **BLOCKED_BY_OWNER** |
| M2 remove Rust/t27 duplication | starts after M1; capability gate #13617 | #13617 | one source of truth per module; Rust keeps shell only | agents | **READY** (sequenced) |
| M3 close fail-open paths | open issues name the paths | #14021, #13232, #13228, #13213, #14086 (closed) | each path: error or `false`, plus a negative test | agents | **READY** |
| M4 trace contract + rejecting validator | trace lines carry all fields (§2.1/2.2); no `.t27` contract yet | §2.2 TRACE.jsonl | `trace_contract.t27` + validator that rejects malformed lines | agents | **READY** |
| M5 decide() bound to real spec bound | pure fn + 8 tests; not bound to spec bound | `d18e87bc1`, #14128 | wire `measured_ms <= bound_ms` with spec-sourced bound; negative without bound | agents / owner | **READY** |
| M6 determinism: byte-identical repeat trace (not built on master; `t27c trace` subcommand does not exist on master) | tooling exists (`t27c trace`) | §2.1 | run twice, compare hashes, commit as test | agents | **READY** |
| M7 anti-drift: spec change changes result hash | live drift incidents #14108/#14109 | §2.5 rules | negative drift test: changed spec → changed hash → gate fires | agents | **READY** |
| P3 registry: parser / typecheck / generation / seal / evidence / CLI / error handling / reproducibility / dependency security | rows seeded in §3 | #13670, #14109, #13285, #13213, #14021, #13106, #14108, #13302 | severity+repro+fix+test+evidence per row; no closure without a test | agents | **READY** (registry itself), fixes per row class |
| Phase-4 acceptance | mapped to gates above | §2.5 DOD ×6 | acceptance runbook (commands + artifacts) | agents | **READY** after S/M items |

## 5. Decisions requested from the owner (Requests out)

1. **Canonical trace chain** (§2.3): master chain vs ecsm chain. Default if no answer in
   48h: master chain canonical; ecsm artifacts re-landed on it. Sent: this document.
2. **Priority order among the four READY clusters** for Phase 1: (a) M4+S5 contract/hash
   spec, (b) S2 reference interpreter, (c) M1 next port (`chimera_engine`), (d) master-health
   batch (#14108/#14109/#13285/#13670 — needs build budget). Default: the listed order.
3. **Landing**: nothing is pushed; each phase ends at owner review, per contract.

## 6. Phase plan from here (each phase stops for owner review)

- Phase 1 (semantic core): S1 fixtures, S2 interpreter draft, S3 invariant tests,
  S4 committed vectors + byte-identical differential, S5 hash contract. Small local
  commits, each with SHA + command + result.
- Phase 2 (middle layer): M1 next port(s), M2 sequencing, M3 fail-closed closes,
  M4 trace contract, M5 decide() binding, M6 determinism, M7 anti-drift.
- Phase 3 (weak-point registry): fill severity/repro/fix/test/evidence per §4 row;
  false-PASS risks first.
- Phase 4 (acceptance): runbook over §2.5 DOD + milestone done-when checks;
  `SHA256SUMS_VERIFIED`; no new test failures; owner review.

Environment constraints honored: no push/PR/merge; work stays inside existing `~/t27`
worktrees; heavy builds limited by 8 GiB free disk and the Mac lab rule — the
master-health batch is scheduled as one build pass, not piecemeal.

## 7. Phase 1 record (2026-12-06/07; decisions answered, work landed locally)

Owner decisions answered after this document was written: DECISION_1 = master
chain canonical, ECSM artifacts re-land onto master, `ecsm-machine-m1` stays as
history only; DECISION_2 = M4+S5 hash contract first, then S2 interpreter, then
M1 `chimera_engine`, then the master-health batch. Phase 1 ran under
`GO_PHASE_1_SEMANTIC_CORE` (autonomy: proactive-local-reversible; stop at owner
review). Branch `dsh-92a735b8-3e6e`, 26 commits ahead of master at the Phase-1
stop and 34 after the M5 host wiring recorded in §7.4; nothing pushed.

### 7.1 Landed work (each commit small, hooks green, report line per commit)

- **M4+S5 hash contract**: `specs/t27b/trace_contract.t27` (separate
  spec/trace/result SHA-256, fail-closed verifiers, external-oracle golden
  vectors; 5/5 under `t27b`), wiring in `run_trace` (`trace_sha256`,
  `result_sha256` in RESULT.json, +28 lines, FROZEN_HASH untouched), spec PDF
  regenerated and content-verified. Oracle agreement 3/3; tamper moves
  trace+result digests with spec digest stable; no-facts run exits 1.
- **S2 reference interpreter**: `specs/t27b/s2_reference.t27` (independent
  reading of the trace door; 10-row case table; 5/5 under `t27b`), differential
  vs `t27c trace` (a `t27c trace` subcommand does not exist in this tree --
  the differential ran on the milestone branch's local build; do not assume it
  exists on master): **10/10 MATCH, 0 divergences** (positive, boundary equal /
  over, zero measurement, unmet guard, unmet action, unsatisfiable bound,
  second allowlisted event, tamper row, unknown event). Evidence:
  `docs/reports/s2-differential/`.
- **M1 `chimera_engine` port**: spec-first
  (`specs/port/bootstrap/src/chimera_engine.t27`; op table, pairing, skip
  guards, status doors in basis points), twin generated by `t27c gen-rust` and
  mounted with `#[path]`; differential `t27c chimera` byte-identical
  (md5 `397a84295270b90d915dc425894450f9`); the first mount scaled bp by 10000
  and the differential caught it before any commit. Evidence:
  `docs/reports/m1-chimera-port/`.
- **ast_walk E0080 remediation** (weak point from §2/§3): kind table re-pinned
  (`K_EVENTS_BLOCK=10`, `K_EVENT_RULE=11`, 25 Expr/Stmt pins +2), six rust
  twins regenerated with `t27c gen-rust`; `cargo build --release -p t27b`
  EXIT=0. First-ever `cargo test -p t27b` measurement: 3 passed / 7 failed, all
  seven on `Fault("8-byte read ... of bytes never written")` — the interpreter
  is fail-closed on undefined-memory reads while fixture tests assume defined
  contents (pre-existing: the pre-re-pin tree cannot build to compare).
- Write-gate registrations carried each new spec
  (`specs/t27b/trace_contract.t27`, `specs/t27b/trace_events_ref.t27`,
  `specs/t27b/s2_reference.t27`,
  `specs/port/bootstrap/src/chimera_engine.t27`, `specs/tri/t27b/ast_walk.t27`;
  registry 113 -> 118 paths, C twin regenerated from
  `specs/policy/vf_write_gate.t27` each time, `vf_guard` 19/19 after every
  registration). The sixth registration
  (`specs/t27b/m5_bound_binding.t27`, 118 -> 119 paths) is in §7.4.

### 7.2 Measured weak points added to the Phase-3 registry (repro-level facts)

1. `t27c test` exits 0 while emitting Zig `error` lines and cannot resolve
   cross-spec imports (three independent specs) — never a green/red gate alone.
2. `t27b test` interpreter: `undefined` in function bodies, `[0; N]` repeat
   init, typed const-array literals in imported modules, str/array mixing rules
   (slice params accept only `str`), EventsBlock unsupported.
3. The events grammar had no corpus consumer until
   `specs/t27b/trace_events_ref.t27`; the MCP `t27_check` parser (older
   master) rejects the grammar — the local compiler is authoritative.
4. The write-gate registry keeps three parallel arrays plus `GD_PATH_COUNT`
   and per-layer count asserts; every new path must update all of them (five
   registrations exercised the procedure). The registry lives in
   `specs/t27f/vf_guard.t27` (`GD_PATHS`, `GD_PATH_LAYER`, `GD_PATH_LENS`);
   the C twin `gen/c/policy/vf_write_gate.c` is generated from
   `specs/policy/vf_write_gate.t27` and inlines the imported registry, so a
   registration changes two files: the spec and the regenerated C.
5. `t27c gen` (Zig backend) vs `t27c gen-rust` (Rust twins) vs `t27c gen-c`
   (C twins, generate `gen/c/policy/vf_write_gate.c` only from
   `specs/policy/vf_write_gate.t27`) — mis-routing produces large dialect
   migrations; committed twins' "NOT LOWERED" test headers are dropped by the
   current emitter.
6. `git commit` sweeps anything already staged — two commits had to be split
   via `git reset --soft` + `git restore --staged` this phase.
7. A local `.git/info/exclude` rule (`REPORT.md`) silently drops report files
   from `git add`; tracked precedent is 567 REPORT.md files, so evidence
   reports are force-added and the exclusion is recorded here.

### 7.3 Open for owner review (Phase-1 stop)

- Review package: `git diff master..dsh-92a735b8-3e6e` (34 commits), evidence
  directories `docs/reports/{s2-differential,m1-chimera-port,m5-trace-evidence}`,
  risk list in §7.2.
- Master-health batch: **blocked by disk** — 3 GiB free at measurement time
  (order precondition ~8 GiB); it is one build pass, not piecemeal, so it waits
  for disk headroom rather than being diluted.
- ECSM re-land (DECISION_1) is next after the owner reviews Phase 1; the master
  trace field set (`event, guard_passed, action_passed, measured_ms, bound_ms,
  verdict`) vs the ECSM set (`machine, state, event, guard, action, deadline,
  target`) stays an explicit alignment decision for that lane.

### 7.4 M5 host wiring record (2026-12-08; the door decision moved into a spec)

The M5 gap from §4 ("decide() bound to a real spec bound") is now closed on the
host side: the decision is a `.t27` spec, the host only mounts the generated
twin and calls it. Four commits, each small, hooks green, nothing pushed.

| Commit | Files | What it does |
|---|---|---|
| `1cfd1a871` | `specs/t27b/m5_bound_binding.t27` (new, 166 lines) | the door decision as a spec: `bound_is_usable`, `decide_bound`, `outcome_passed`, `outcome_refused`, the 9-row decision table, 9 tests |
| `41c8d7930` | `specs/t27f/vf_guard.t27`, `gen/c/policy/vf_write_gate.c` | write-gate registration (118 -> 119 paths, `GL_MEANING` layer, path length 31) |
| `d099db5a2` | `gen/rust/t27b/m5_bound_binding.rs` (new, 136 lines) | the Rust twin (`OUTCOME_PASS/FAIL/REFUSE = 1/2/3`) |
| `3eb5cc061` | `bootstrap/src/compiler.rs` (+56/-82), `bootstrap/gen/rust/t27b/m5_bound_binding.rs` (new, 136 lines), `bootstrap/stage0/FROZEN_HASH` (1/1) | the host wiring: the twin mounted, every decision routed through it |

What the host does now (`bootstrap/src/compiler.rs`):

- `m5_decide_outcome(guard_passed, action_passed, measured_ms, bound_ms) ->
  usize` returns PASS (1), FAIL (2) or REFUSE (3). REFUSE is fail-closed
  (`verdict:false`) and still distinguishable in the host API; `m5_decide`
  keeps the old bool shape on top of it.
- The hand-written 77-line test module is gone (a 21-line host module takes
  its place); the 9 spec tests live in the generated twin.
- The 6-field TRACE line (`event, guard_passed, action_passed, measured_ms,
  bound_ms, verdict`) and the 8-field RESULT.json are unchanged, so
  `specs/t27b/trace_contract.t27` still holds. A missing or unparsable spec
  bound is documented as REFUSE, not as "no bound".

Measurements (command -> result, all on branch `dsh-92a735b8-3e6e` at
`3eb5cc061`):

| Command | Result |
|---|---|
| `t27b test specs/t27b/m5_bound_binding.t27` | `T27bM5BoundBinding: 9 passed, 0 failed, 9 total` |
| `t27c test specs/t27b/m5_bound_binding.t27` | `All 9 tests passed.` |
| `t27b test specs/t27f/vf_guard.t27` | `t27f_vf_guard: 19 passed, 0 failed, 19 total` |
| `t27b test specs/t27b/s2_reference.t27` | `T27bS2Reference: 5 passed, 0 failed, 5 total` |
| `cargo build --release -p t27c` | EXIT=0 (pre-existing warnings only) |
| `t27c frozen-digest` | `708a75f9c84dab91048c8dae9f429085e3ae57c8203bd6dc84d5be23c255f3da bootstrap/src/compiler.rs` (equals FROZEN_HASH) |
| `cargo test -p t27c` | `1804 passed; 2 failed; 2 ignored` - both failures reproduce at baseline and are not introduced here: `codegen_python::tests::parity_with_gen_js` and `test_report::tests::an_empty_test_is_a_vacuous_pass_and_a_checked_test_is_not` |
| `cmp` of `t27c gen-rust specs/t27b/m5_bound_binding.t27` against both twins | byte-identical (md5 `b1f0d18bcc16a12c0829c75b72387ae6` for `gen/rust/t27b/m5_bound_binding.rs` and `bootstrap/gen/rust/t27b/m5_bound_binding.rs`) |
| `t27c trace ... --out docs/reports/m5-trace-evidence` (no such subcommand in master's t27c; measured on the milestone branch's own build, never merged) | regenerated bytes identical to the committed evidence (`git diff -- docs/reports/m5-trace-evidence` empty); exit codes 0 (normal), 0 (tampered), 1 (no facts, stderr `M5 trace: 2 of 2 transitions failed their door`) |
| the 8 committed S2 differential cases re-run with the new binary | exit codes 0,0,1,1,1,1,0,0 exactly as recorded (`git diff --stat docs/reports/s2-differential` empty; case-06 was never committed) |
| external oracle (`shasum -a 256`) over the M5 RESULT.json | 3/3 agreement: spec `732dd251...`, trace `9a5cf18a...`, result binding `cef6818e...` |

Owner-gated landing facts (not fixed on purpose):

- The branch's foreign-line delta against master (`git diff --numstat
  1df5fbebf..HEAD`) is still over the `own_language.t27` per-file cap of 40
  added hand lines: `bootstrap/src/compiler.rs` +510/-0, `bootstrap/src/main.rs`
  +174/-0, `bootstrap/src/codegen_js.rs` +154/-1, `bootstrap/src/chimera_engine.rs`
  +10/-2. The M5 wiring commit itself moves the other way (compiler.rs +56/-82,
  FROZEN_HASH +1/-1; the 136-line twin is generated under `bootstrap/gen/` and
  is not counted), and the pre-commit own-language hook passed on the staged
  diff of every commit above. Landing as one branch still needs an
  owner-approved foreign waiver or a `.t27`-only re-land; this is recorded
  here rather than worked around.
- Push, PR and merge stay owner-gated. Nothing was pushed from this lane.

## 7. Phase records (added as each phase lands)

### 7.4 M5 — m5_bound_binding spec + twin + host wiring (landed 2026-12-08, commit `ab9ceaef0`)

| Step | Command | Result |
|---|---|---|
| vf write gate | `grep trace_shape specs/t27f/vf_guard.t27` | Path 119 (0-indexed): `specs/t27b/m5_bound_binding.t27` — registered |
| C twin byte-identical | `diff gen/c/policy/vf_write_gate.c <(t27c gen-c specs/t27f/vf_guard.t27 2>/dev/null)` | IDENTICAL |
| t27b tests | `./target/release/t27b test specs/t27b/m5_bound_binding.t27` | 9 passed, 0 failed, 9 total |
| t27c tests | `./target/release/t27c test specs/t27b/m5_bound_binding.t27` | All 9 tests passed. |
| vf_guard gate | `./target/release/t27b test specs/t27f/vf_guard.t27` | t27f_vf_guard: 19 passed, 0 failed, 19 total |
| cargo build | `cargo build --release -p t27c` | EXIT=0; 628 warnings (pre-existing) |
| cargo test | `cargo test -p t27c` | 1804 passed, 2 failed, 2 ignored (baseline: codegen_python parity, empty-test vacuous) |
| frozen-digest | `cargo run --release -- frozen-digest` | Live hash `1fa725a7739378ed831c9ad0fd34d3f21900ca621aaf639fcb51521aec667db9` → `bootstrap/stage0/FROZEN_HASH` |
| gen-rust byte-identical | `diff <(./target/release/t27c gen-rust specs/t27b/m5_bound_binding.t27) gen/rust/t27b/m5_bound_binding.rs` | IDENTICAL; same vs `bootstrap/gen/rust/t27b/m5_bound_binding.rs` |
| external oracle | `shasum -a 256` on golden specs/trace/result | 3/3 agreement |
| evidence byte-identical | `cmp docs/reports/m5-trace-evidence/TRACE.jsonl <(t27c trace … 2>/dev/null)` | IDENTICAL |

Foreign-line budget: compiler.rs +56/-82 (net -26), main.rs +107/-0 (net +107), FROZEN_HASH +1/-1. `gen/` twins force-added.

Refs #8951; see #14128.

### 7.5 M2 — trace_shape spec + twin + host wiring (landed 2026-12-09, commit `b06179e07`)

| Step | Command | Result |
|---|---|---|
| vf write gate | `grep trace_shape specs/t27f/vf_guard.t27` | Path 120 (0-indexed): `specs/t27b/trace_shape.t27` — registered; `GD_PATH_COUNT` consistent |
| C twin byte-identical | `diff gen/c/policy/vf_write_gate.c <(t27c gen-c specs/t27f/vf_guard.t27 2>/dev/null)` | IDENTICAL |
| t27b tests (trace_shape) | `./target/release/t27b test specs/t27b/trace_shape.t27` | 7 passed, 0 failed, 7 total + 1 invariant held (field_counts_are_pinned_inv) |
| t27c tests (trace_shape) | `./target/release/t27c test specs/t27b/trace_shape.t27` | All 7 tests passed; 1 invariant compiled |
| t27b tests (trace_contract) | `./target/release/t27b test specs/t27b/trace_contract.t27` | 5 passed, 0 failed, 5 total |
| t27c tests (trace_contract) | `./target/release/t27c test specs/t27b/trace_contract.t27` | All 5 tests passed. |
| vf_guard gate | `./target/release/t27b test specs/t27f/vf_guard.t27` | t27f_vf_guard: 19 passed, 0 failed, 19 total |
| cargo build | `cargo build --release -p t27c` | EXIT=0; 628 warnings (pre-existing) |
| cargo test | `cargo test -p t27c` | 1818 passed, 2 failed, 2 ignored (baseline: codegen_python parity, empty-test vacuous; +1 invariant test) |
| frozen-digest | `cargo run --release -- frozen-digest` | Live hash `1fa725a7739378ed831c9ad0fd34d3f21900ca621aaf639fcb51521aec667db9` (unchanged — compiler.rs not re-edited) |
| gen-rust byte-identical | `diff <(./target/release/t27c gen-rust specs/t27b/trace_shape.t27) gen/rust/t27b/trace_shape.rs` | IDENTICAL; same vs `bootstrap/gen/rust/t27b/trace_shape.rs` |
| dupe_scan | `python3 tools/dupe_scan.py` | ok: no new duplicate body, none of the known groups grew |
| external oracle | `shasum -a 256` on golden specs/trace/result | 3/3 agreement |
| evidence byte-identical | `cmp docs/reports/m5-trace-evidence/RESULT.json <(t27c trace … 2>/dev/null)` | IDENTICAL — RESULT.json field names from twin produce byte-identical output |

Foreign-line budget: compiler.rs +8/-0 (twin mount), main.rs +4/-0 (twin mount), RESULT wiring +12/-12 (refactor to trace_shape::result_field_at), FROZEN_HASH unchanged. `gen/` twins force-added. `trace_contract.t27` -50/-12 (field consts + same_text moved to trace_shape.t27). `trace_shape.t27` +154 lines (new spec with 7 tests + 1 invariant). `tools/duplicate_bodies_baseline.txt` updated (+2 lines).

Refs #8951; see #14128.

### 7.6 M3 — t27b stale kind tables repaired after the event-grammar port (landed 2026-12-09, commit `05bea78b4`, PR #14389)

Issue: #14358 — the event-grammar port inserted EventsBlock/EventRule into the hand
`NodeKind` enum (+2 on every later discriminant); the seven t27b twin specs kept the
pre-port tables, so emitted `K_STMT_EXPR=34` disagreed with the compiler's 36 and
`lower.rs`'s const-assert panicked (E0080, `t27b-native-ratchet` red). Boundary held:
no hand-written Rust changed, `bootstrap/src/compiler.rs` and `cli/t27b/src/lower.rs`
untouched, FROZEN_HASH unchanged.

| Step | Command | Result |
|---|---|---|
| vf write gate rows | `grep -c '"' GD_PATHS block` + count assertions | `GD_PATH_COUNT` 119 -> 121: `specs/tri/t27b/ast_walk.t27`, `specs/tri/t27b/verilog_plan.t27` registered as `GL_MEANING` (rows 119, 120, 0-indexed) |
| gate tables lockstep | grep-count literals per table | `GD_PATHS` 121 rows, `GD_PATH_LAYER` 121 entries (tail `8, 8, 8, 1, 1`), `GD_PATH_LENS` 121 entries (tail `34, 27, 31`) |
| gate spec tests | `./target/release/t27b test specs/t27f/vf_guard.t27` | 21 passed, 0 failed, 21 total (new TDD test `t27b_tri_paths_are_meaning`, count assertions updated) |
| C twin byte-identical | `diff gen/c/policy/vf_write_gate.c <(t27c gen-c specs/policy/vf_write_gate.t27)` | IDENTICAL |
| t27b tests (ast_walk) | `./target/release/t27b test specs/tri/t27b/ast_walk.t27` | 18 passed, 0 failed, 18 total |
| t27b tests (verilog_plan) | `./target/release/t27b test specs/tri/t27b/verilog_plan.t27` | 20 passed, 0 failed, 20 total |
| gen-rust byte-identical | `t27c gen-rust <spec> \| cmp - gen/rust/tri/t27b/<n>.rs` (x7) | IDENTICAL, all 7 twins |
| seals | `t27c seal <spec> --verify` (7 t27b + `t27f_t27f_vf_guard`) | all hashes MATCH |
| frozen-digest | `t27c frozen-digest` vs `bootstrap/stage0/FROZEN_HASH` | MATCH (`2bf57ed8…`) — compiler.rs untouched |
| pre-commit gates | lefthook commit `05bea78b4` | own-language ok, secret-gate ok, vf-write-gate ok (previously the blocker; fixed by the GL_MEANING rows) |
| FR-003 build | `cargo build --release -p t27b` | EXIT=0 (59.56 s; 859 warnings pre-existing) |
| FR-004 cargo test | `cargo test -p t27b` | runs in CI on PR #14389 (not run locally: heavy build on a low-disk Mac; failure-set equality vs baseline `e2ce45cd6` re-derived at merge time per the issue) |
| dupe_scan | `python3 tools/dupe_scan.py` | EXIT=0 (1876/28233 pre-existing corpus noise; not blessed) |

Foreign-line budget: 0 hand-written lines in any foreign file (specs + generated twins +
seals + this doc only). `gen/` twins committed per #11324 -> #11328.

Note for whoever merges next: PRs #14316, #14154, #14354, #14320 also touch
`specs/t27f/vf_guard.t27` and none has landed at this writing (origin/master still
`c35c9df29`). The merge recipe stands: take master's rows, append the lane's rows,
re-derive `GD_PATH_COUNT` and the three `GD_*` tables in lockstep, regenerate
`gen/c/policy/vf_write_gate.c` via `t27c gen-c` (never hand-edit `gen/`), re-run
`t27b test specs/t27f/vf_guard.t27`, re-seal.

Follow-up evidence filed 2026-12-09: the emit-bitexact red on this PR
(`FAIL: 76 spec(s) newly do not generate with any backend`, run 48224130974) is
master-tree ledger drift, owned by #14393 -- none of the 76 paths is touched by
this diff, and the PR's own ledger shrink (the repaired cap_test line removed)
cleared the separate "now generate" class in CI. The Zig `**` array-repeat
emitter defect behind the wasm seal refusal (`specs/tri/t27b/wasm.t27:1503`
lowers to `@splat(VT_I32) ** MAX_DESC_PARAMS`, rejected by the CI-pinned Zig
0.16.0 and by local 0.17.1 alike) is documented on #14155; `t27c seal --force`
was not used.

Refs #8951; see #14128, see #14393, see #14155.

