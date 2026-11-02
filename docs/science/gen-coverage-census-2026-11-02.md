# Gen-coverage census — 2026-11-02

A **git-based census** of the v0.4 corpus plan: which tracked `.t27` specs have a
tracked generated artifact, and which do not. No builds were run; "covered"
means the artifact is visible to git at HEAD, not that it re-verifies today
(that is what `tools/check_specs_generate.py` and the seal gate assert).

## Method

- Spec universe: `git ls-files 'specs/**/*.t27'` (and `specs/*.t27`) at HEAD.
- "Gen artifact tracked" = a tracked file under `gen/` **or** `bootstrap/gen/`
  whose stem equals the spec stem and whose extension is one of
  `c / rs / zig / v / json`. `gen/` is gitignored; files under it are only
  tracked when force-added (`git add -f`), which the census honors because it
  reads `git ls-files`, not the filesystem. `bootstrap/gen/` is tracked as a
  plain directory (50 files) and is where `#[path = "../gen/..."]` from
  `bootstrap/src` resolves.
- "Companion artifact" = a tracked sibling `.zig` / `.rs` / `.v` next to the
  spec (mostly `specs/fpga/*.v`, 76 files).
- P0 check: every `#[path = ".../gen/..."]` reference in every tracked `.rs`
  file was resolved against the importing file's directory and checked against
  `git ls-files`.

## Headline numbers

| | count |
|---|---|
| tracked `.t27` specs | **2934** |
| with a tracked gen artifact (gen/ or bootstrap/gen/) | 193 |
| with a tracked companion artifact (sibling .zig/.rs/.v) | 76 |
| **total covered** | **269 (9.2%)** |
| **without any tracked gen artifact** | **2665 (90.8%)** |

Per top-level backend dir (covered/total, dirs with >=20 specs):

```
specs/port        12/905    specs/automation   0/66
specs/tri         87/352    specs/numeric       1/64
specs/fpga        62/118    specs/compiler     12/60
specs/tools        7/110    specs/igla         18/58
specs/t27os        1/100    specs/queen         4/58
specs/t27f         2/98     specs/trinity       0/55
specs/crons        0/85     specs/widgets       0/51
specs/ml           0/71     specs/verified     22/42
specs/ternary      0/70     specs/claw         10/41
```

## P0 gaps (repo-law check)

135 `#[path]` gen references across tracked `.rs` files (131 distinct paths).
**All 131 are tracked. P0 force-add gaps: 0.** The only apparent miss
(`cli/tri/src/modreach.rs`, `../gen/x.rs`) is a test string, not a real
reference. `bootstrap/gen/` (50 files) plus `gen/` (118 files) satisfy every
hand-crate import; master is not currently at risk from this class.

## Expansion candidates (30, prioritized)

**(a) Small/leaf specs likely to generate cleanly** — smallest uncovered, <=300 bytes each:

1. specs/port/fpga/verilog/gft_dot4_comm_jtag.t27
2. specs/port/trinity/fpga/openxc7-synth/led_off_test.t27
3. specs/port/trinity/fpga/openxc7-synth/d_full_path.t27
4. specs/port/fpga/verilog/dsp_probe_live.t27
5. specs/port/trinity/fpga/openxc7-synth/d_static_one.t27
6. specs/port/trios/tools/page_gate/src/main.t27
7. specs/port/trinity/fpga/openxc7-synth/led_simple_test.t27
8. specs/port/trios/crates/trios-coq-witness/src/lib.t27
9. specs/basics/19_use_other_modules.t27
10. specs/compiler/emitter_regressions/cross_const_def.t27
11. specs/demos/simple_test.t27

**(b) Already imported by hand crates** — the spec side of tracked imports, so
the generated artifact must be committed force-added the moment it regenerates
(no current gap, listed to keep it that way):

12. specs/igla/coder/hslm_bwd_ptx.t27  (bootstrap/src/main.rs -> gen/rust/igla/coder/hslm_bwd_ptx.rs)
13. specs/verified/signed_receipt.t27
14. specs/verified/gen_file_check.t27
15. specs/compiler/compile_output.t27
16. specs/isa/t27a.t27
17. specs/host/bitmask.t27  (bootstrap/src/host/mod.rs)
18. specs/host/csr_map.t27
19. specs/tri/crypto/sha256.t27  (bootstrap/build.rs, bootstrap/src/main.rs)
20. specs/tri/crypto/ed25519.t27
21. specs/tri/fmt_source.t27

**(c) igla/coder specs** (18 of 18 coder specs lack gen artifacts):

22. specs/igla/coder/ptx_emit.t27
23. specs/igla/coder/rewrite_plan.t27
24. specs/igla/coder/dataset.t27
25. specs/igla/coder/gpu_reservation.t27
26. specs/igla/coder/pipeline.t27
27. specs/igla/coder/p4_budget.t27

**(d) verified/ stragglers** (20 uncovered despite the dir being 52% covered):

28. specs/verified/evidence_chain.t27
29. specs/verified/device_evidence.t27
30. specs/verified/frontier.t27

## v0.4 expansion recommendation

Target candidates (a)+(b)+(c)+(d) first: 30 specs is +1.0 pt of coverage for
near-zero risk; a first corpus wave that clears the small-leaf list plus all of
`specs/igla/coder/` (43 igla specs uncovered in total) plus the 268 `specs/tri`
gaps would move gen coverage from **9.2% to roughly 25-30%** in one
mechanical-multiplier pass, before touching the 893-spec `specs/port` tail.
Every newly generated file that a hand crate imports must land with
`git add -f` per repo law.
