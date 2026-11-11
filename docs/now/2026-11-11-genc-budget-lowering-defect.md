# gen-c lowering defect: budget gate silently passes violations — 2026-11-11

Owner HOLD decision applied; diagnosis complete. MINIMAL REPRO FOUND.

## Repro (master's own law @ 99067e5d92, no M1.3 code involved)

Compile the gen-c output of `specs/policy/own_language.t27` and call:

    reason('A', "bootstrap/src/service.rs", 0, 23)   // returns 0, should be R_FOREIGN_EXT (nonzero)
    counts_against_budget("bootstrap/src/service.rs", 0, 23)  // returns false, should be true
    check_budget("41\t41\tbootstrap/src/service.rs\n", 31, out, 512)
        // returns 0 and writes NO message; should return >= 1 with the cap message

The zig projection of the SAME law returns 1 for the same check_budget call
(master's own test `a_modified_foreign_file_is_still_held_by_the_budget`
passes under `t27c test`), so the two projections disagree on master's law
itself — the defect is PRE-EXISTING on master, not introduced by M1.3.

## Classification

gen-c correctness defect in the `reason` -> `classify`/`in_list`/`ext_dot`
call tree for standalone path slices. Verified data points:
- `ext_dot(s, 0, 23)` returns 0 in C (lowering matches the spec text; the
  divergence appears in evaluation of the call tree, exact mis-lowered node
  not yet localized — next step is bisecting reason()'s branches).
- Same inputs through the zig projection classify correctly.
- Consequence: the C budget gate (historically the lefthook foreign-budget
  hook, now the CI twin's C path) can return 0 on violating diffs — silent
  gate failure. This plausibly explains why #13063 removed the local hook.

## Relation to M1.3

The M1.3 host-boundary amendment is NOT the cause; its own tests exercise the
preamble path and pass. But the merged gate inherits the defect: cap rows are
not counted, so the merged law's check_budget also under-reports (observed
return 0/2 depending on path position vs the zig projection's correct 1-3).

## Fix direction (proposal, no test changes)

Bisect reason()'s C lowering: dump gen-c output for
`reason('A', "bootstrap/src/service.rs", 0, 23)` step by step (classify,
in_list, ext_dot, base_start, FOREIGN_EXTENSIONS) and find the first node
whose C result differs from the zig result. Candidate class: byte-index
while-loops over `s[from..to]` slices lowered with a wrong loop bound or a
missing base-offset in gen-c (same family as the s0/s loop mapping seen in
the two-loop check_budget graft).

## Artifacts

- Diagnostic worktree: `.claude/worktrees/zig-lowering-diag`
  (reduced law: 2 tests, 623 lines, divergence reproduced).
- C for master law: /tmp/master_orig.c (gen-c of 99067e5d92 spec);
  merged law: /tmp/v_h.t27 and the m13-release worktree.
- Runs: reason=0, counts=0, ext_dot=0 (standalone probe); check_budget
  n=0 no-message (string-literal main); check_budget n=0 WITH cap message
  (stdin main) — behavior varies with UB-suspect input paths; UBSan/ASan
  clean, so it is deterministic mis-lowering, not memory UB.
