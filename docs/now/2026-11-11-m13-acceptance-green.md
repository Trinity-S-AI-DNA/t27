# M1.3 acceptance GREEN on a second machine — 2026-11-11 (pilot round 4)

Goal `goal-e7fcbd49-…` M1.3-RELEASE: all acceptance criteria now PASS.

- Tool-path fix committed: `741c2c67d5` — `real_tools` resolves each tool
  OPENXC7_* env var -> PATH -> bare name; zero `/Users/playra` literals left
  in cli/tri/src/fpga_synth_spec.rs; the foreign-budget hook itself printed
  "host-boundary exception applied (recorded; not a budget bypass)" — the
  M1.3 amendment mechanism works as landed.
- Local (writer env): synth_spec_tests 5/5.
- VPS (/root/t27-m13-src, NO home layout, after fixes a4ad9e72df +
  0457707cfe + 741c2c67d5 and a `.git` marker for repo_root resolution):
  **cargo test --release -p tri synth_spec -> 13 passed, 0 failed.**
- Two VPS-only environment traps documented: bundle/tar trees need a `.git`
  marker for repo_root(), and target/release/t27c must exist (real_tools
  requires the built bootstrap).

## Epic M1.3 status: 100% code-complete; release gate = owner

Remaining for M1.3-RELEASE: owner merges lane/synth-spec-candidate-1
(b693c56d2b + a4ad9e72df + 0457707cfe + 741c2c67d5) by owner policy and
produces release evidence. Nothing pushed; the goal stays blocked on exactly
that owner decision.
