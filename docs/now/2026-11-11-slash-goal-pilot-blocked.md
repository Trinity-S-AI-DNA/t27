# /goal pilot — M1.3-RELEASE blocked — 2026-11-11 (rounds 1-3)

Pilot goal `goal-e7fcbd49-0146-4c96-bcbd-44668896f0cf` FORNET_SLASH_GOAL_EXIT_GATE_V1.
The gate worked: no partial exit; three rounds dug out real merge-blockers.

## What the pilot found (all verified on the VPS, /root/t27-m13-src)

1. `b693c56d2b` did not commit 5 gitignored generated mounts its own code
   requires (fpga_receipt.rs from specs/fpga/synth_receipt.t27 — NOT
   board_receipt.t27 — plus loop/experience_gate.rs and 3 verified/ files).
   Fixed: commit `a4ad9e72df`.
2. The landing kept fpga.rs's `which`/`repo_root` private while the committed
   fpga_synth_spec.rs calls them (E0603 x2). Fixed: `0457707cfe`
   (plumbing commit; the lane writer's dirty files untouched).
3. STILL OPEN (blocks merge and CI): `real_tools` in cli/tri/src/fpga_synth_spec.rs
   hardcodes `/Users/playra/.local/bin/nextpnr-xilinx` and three
   `/Users/playra/openxc7-src/...` paths (lines 204-211). On any machine
   without that layout, `which("yosys")` fails before the spec is read, so
   the three negative-path tests fail (10/13 pass on the VPS; 13/13 pass on
   the owner's Mac where those paths exist). The home-path gate will also
   refuse these added lines. Fix direction: resolve tools from env
   (OPENXC7_* / YOSYS) with `which()` discovery — a design change owned by
   the lane writer.

## Blocked condition (goal held, not exited)

M1.3-RELEASE cannot reach 100%+released until:
- the lane writer replaces the hardcoded tool paths with env/which resolution
  and re-verifies 13/13 in their environment;
- the owner merges lane/synth-spec-candidate-1 (b693c56d2b + a4ad9e72df +
  0457707cfe + the tool-path fix) by owner policy and produces release
  evidence.

Holder: lane writer (tool-path fix) + owner (merge/release). No push, no
merge performed. Evidence artifacts: /root/t27-m13-src on the VPS,
/root/t27-build/m13-test*.log (runs 1-5).
