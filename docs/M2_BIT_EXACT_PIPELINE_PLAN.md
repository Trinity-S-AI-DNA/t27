# M2 — Bit-exact hardware pipeline plan

**Goal:** Prove bit-exactness through the full Vivado-free pipeline (spec → t27c → Verilog → yosys → post-synthesis simulation → comparison → evidence).

**Status:** PARTIAL — synthesis + simulation work for 4 designs, but no full bit-exact pipeline for canonical design set.

## Acceptance criteria (M2 DONE)

| # | Criterion |
|---|---|
| M2.1 | Every canonical design passes pre-synthesis vs post-synthesis bit-exact comparison |
| M2.2 | Synthesis artifacts are hashed (SHA-256 in manifest) |
| M2.3 | Simulation evidence (logs, VCD where applicable) present per design |
| M2.4 | No ESTIMATE presented as MEASURED |
| M2.5 | CI remains green |

## Canonical design set

| Design | Source | Pre-synth sim | Post-synth sim | Bit-exact compare | Evidence |
|---|---|---|---|---|---|
| counter | `fpga/stack/rtl/counter.v` | — | — | — | — |
| fir4 | `fpga/stack/rtl/fir4.v` | — | — | — | — |
| dot27_top | `rtl/t27c_lite/dot27_top.v` | — | — | — | — |
| comb_ternary_dot_top | `rtl/t27c_lite/comb_ternary_dot_top.v` | — | — | — | — |

## Steps

1. **Select canonical design set** — the 4 designs above (all with committed `.stat` evidence)
2. **Generate RTL from `.t27`** — `t27c_lite.py` (already done for dot27_top, comb_ternary_dot_top)
3. **Run yosys synthesis** — `synth_xilinx -family xc7 -flatten`, capture `.stat` + `.netlist.json`
4. **Run post-synthesis simulation** — iverilog on synthesized netlist with same testbench vectors
5. **Compare pre-synth vs post-synth behavior** — bit-exact match required
6. **Produce per-design evidence** — hashed artifacts, logs, comparison results
7. **Integrate into CI** — bit-exact check becomes part of regression gates

## Dependencies

- `yosys` (existing, CI-installed)
- `iverilog` (existing, CI-installed)
- `specs/fpga/bestimate_stat.t27` (existing, for estimates)
- `ARTIFACT_MANIFEST.txt` (existing, for hashing)

## Deliverables

- `docs/M2_BIT_EXACT_PIPELINE_PLAN.md` (this file)
- `fpga/stack/evidence/bit_exact/` — per-design comparison results + hashes
- Updated `ARTIFACT_MANIFEST.txt` with new evidence hashes
- CI: bit-exact check added to regression gates

## Exit condition

M2 can be closed only after full pipeline evidence exists for every canonical design and CI is green.
