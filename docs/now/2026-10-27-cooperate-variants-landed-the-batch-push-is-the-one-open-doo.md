# NOW -- cooperate variants landed; the batch push is the one open door (2026-10-27)

## cooperate variants landed; the batch push is the one open door

- specs/tri/cooperate/{variant_a,variant_b,variant_c,framework}.t27 and specs/tri/mutate/speedup.t27 landed on refs/golden/head (22d6926725, ppppp, 15 tests 0 vacuous, coverage 20/20 + 5/5, 5 seals).
- Imported t27 names are used UNQUALIFIED: a qualified module::fn path typechecks but BLOCKS at the Zig backend (use of undeclared identifier) -- variant_b was caught by exactly this.
- Seal an import BEFORE its consumer typechecks; a consumer builds against the import's seal. Order that worked: speedup, then a/b/c, then framework.
- cmd | tail swallows the exit code: a seal step once ran after a BLOCKED test-report because tail exited 0. Run gated commands without the pipe.
- tri coverage in a fresh worktree needs --t27c <path> -- it looks for target/release/t27c relative to cwd and a new worktree has none.
- The receipt stage of tri golden land requires the literal 'Closes #N' in a link's commit message; 'Refs #N' fails the stage (golden_land.t27 line 28).
- tri golden push refuses every batch with LAND_REFUSED: tri land fetch-branch exits 128 on the batch branch missing from origin. Deterministic across Actions queues 43/22/0; network, SSH and binary vintage all ruled out; filed #12828 with the full log chain. The batch waits in the queue until that is fixed.
