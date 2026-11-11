# M1.3 merge state (round 5) — cherry-pick staged, one compiler defect open

Owner order M13_MERGE_AND_RELEASE_V14: merge authorized. Execution state in
`.claude/worktrees/m13-release` (branch `m13-release` off origin/master
`99067e5d92`), cherry-pick of `b693c56d2b` IN PROGRESS, all conflicts
resolved except committing:

- `tools/policy/foreign-exceptions.txt` — master + the 4 `host-boundary:`
  markers with the owner's quoted 2026-11-10 approval. Staged.
- `lefthook.yml` — master's version (the #13063 doctrine removed the local
  foreign-budget hook; the landing's local-hook delta has no counterpart).
  Staged.
- `.github/workflows/own-language.yml`, `cli/tri/src/fpga_synth_spec.rs`
  (1064 lines), `cli/tri/src/main.rs` — cherry-picked clean. Staged.
- `specs/policy/own_language.t27` — amendment grafted onto master's evolved
  law (HOST_BOUNDARY consts + boundary_row_is + preamble-aware check_budget
  + boundary-exempt cap branch + 5 amendment tests). Staged. C execution
  VERIFIED end-to-end via the compiled gen/c gate: boundary row exempt with
  "host-boundary exception applied" recorded; over-cap row denied; totals
  and shrink correct.
- `gen/c/policy/own_language.c` + `.trinity/seals/policy_PolicyOwnLanguage.json`
  — regenerated from the merged spec (seal saved with tests-fail recorded,
  see below). Staged (gen with -f).

## OPEN: compiler lowering defect (#5980 class)

`t27c test` (zig projection) of the merged law fails master's own
`a_modified_foreign_file_is_still_held_by_the_budget`: the grafted
boundary-exempt branch makes check_budget return 2 (cap + spurious shrink)
where the C projection of the SAME law returns 1 (cap only) — verified by
compiling and running gen/c/policy/own_language.c directly. Isolated probe
(check_budget alone) behaves correctly (=1), so the deviation is in the
zig lowering of the nested exempt/else shape inside the counts-branch.
Lane-side mitigations (flat boundary flag, no and-chains) did NOT clear it.
Until fixed, `t27c suite` shows this one red while hooks/CI (C path) are
correct.

## Next session continues

1. Review/land the resolution; decide: file the lowering defect and land on
   the C-path evidence, or hold for the compiler fix.
2. Commit the cherry-pick, then VPS acceptance re-run on the merged tree.
3. Release evidence (tag/receipt), epic close.
