# Tri / Trinity FPGA Stack — Integration Map

**STATUS:** `REUSE_FIRST` — consolidation of existing components, no duplicate implementation.

**GOAL:** Map existing `tri cli` + `trinity-fpga` + `t27c` + `yosys` + `iverilog` + `B-ESTIMATE` into one reproducible Vivado-free `.t27` FPGA vertical stack.

**PRINCIPLE:** reuse before build, inventory before implementation, integration before new features, evidence before claims.

---

## 1. Component inventory

### `tri` CLI (`/Users/playra/.cargo/bin/tri`)

| Property | Value |
|---|---|
| Binary | `/Users/playra/.cargo/bin/tri` |
| Purpose | Unified CLI for trios-server + Tailscale Funnel |
| Commands | `start`, `stop`, `status`, `open`, `help` |
| FPGA subcommands | **None** — `tri fpga` is unrecognized |
| FPGA orchestration | **Not present** — tri does not drive yosys/iverilog/synthesis |
| Role in stack | **None for FPGA** — tri is networking/funnel tooling, not FPGA tooling |

### `trinity-fpga`

| Property | Value |
|---|---|
| Directory in repo | **Not found** — no `trinity-fpga/` or `tri/` at repo root |
| Host location | `/Users/playra/.trinity/` — general Trinity agent infrastructure (experience logs, seals, cdp-bridge, trinity-health.sh), **not FPGA-specific** |
| Cursor project | `/Users/playra/.cursor/projects/Users-playra-trinity/` — only `canvases/` and `mcps/` subdirs, no FPGA code found |
| Role in stack | **Not found as a component** — no trinity-fpga RTL, synthesis, or constraints discovered |

### Existing FPGA stack (in `gHashTag/t27-lamb-labs`)

| Layer | Existing artifact | Status | Source |
|---|---|---|---|
| Spec | `specs/fpga/` (83 `.t27`), `specs/ternary/` (70 `.t27`) | ✅ Available | Repository |
| Compiler | `t27c_lite.py` (668 lines) | ✅ Available | Repository, drives G2 gate |
| RTL output | `specs/fpga/*.v` (61 generated `.v` from `.t27`) | ✅ Available | `t27c gen-verilog` outputs |
| Constraints | `specs/fpga/constraints/arty_a7.xdc`, `qmtech_a100t.xdc` | ⚠️ Available (not AX7203) | Repository |
| Synthesis | yosys `synth_xilinx -family xc7` | ✅ Available | CI green, G2/G3 pass |
| Simulation | iverilog | ✅ Available | CI green |
| B-ESTIMATE reporter | `specs/fpga/bestimate_stat.t27` | ✅ Available | 5/5 tests, 0 vacuous |
| Evidence JSON | `fpga/stack/results/*.bestimate.json` (4 designs) | ✅ Available | Real ESTIMATE numbers |
| Manifest | `ARTIFACT_MANIFEST.txt` (654 files) | ✅ Available | G4: 0 mismatches |
| Regression gates | `scripts/regress_all.sh` (G1–G5) | ✅ Available | ALL PASS |
| Vivado scripts | `scripts/close_tbd_vivado.sh`, `scripts/parse_vivado_reports.py` | ⚠️ Available (require installed Vivado) | Repository |

### Existing RTL→FPGA inventory (read-only)

| Document | Content |
|---|---|
| `evidence/vertical_stack/rtl_fpga_inventory.md` | Full read-only inventory of spec→RTL→simulation→FPGA chain, 542 lines, GAP list (G1–G18), contradictions (§6), per-branch verdicts (§8) |

---

## 2. Component → stack layer mapping

| Stack layer | Existing component | Entry point | Reuse / Build |
|---|---|---|---|
| Spec (`.t27`) | `specs/fpga/`, `specs/ternary/` | `.t27` files directly | **Reuse** |
| Compiler | `t27c_lite.py` | `python3 t27c_lite.py` | **Reuse** (G2 gate) |
| RTL (Verilog) | `specs/fpga/*.v` (61 generated) | `t27c gen-verilog` via `t27c_lite.py` | **Reuse** |
| Constraints (.xdc) | `specs/fpga/constraints/arty_a7.xdc`, `qmtech_a100t.xdc` | XDC files directly | **Reuse** (not AX7203 — gap) |
| Synthesis | yosys `synth_xilinx -family xc7` | `scripts/regress_all.sh` G2/G3 | **Reuse** |
| Simulation | iverilog | `scripts/regress_all.sh` G3 | **Reuse** |
| B-ESTIMATE | `specs/fpga/bestimate_stat.t27` | `t27c gen` + `zig build-exe` | **Reuse** |
| Evidence | `fpga/stack/results/*.bestimate.json` | `ARTIFACT_MANIFEST.txt` | **Reuse** (G4) |
| Regression | `scripts/regress_all.sh` | `make regress` | **Reuse** (G1–G5) |
| Vivado boundary | `scripts/close_tbd_vivado.sh`, `scripts/parse_vivado_reports.py` | Require installed Vivado | **Isolated** (not in Vivado-free flow) |
| tri CLI orchestration | **None** — tri has no FPGA subcommands | — | **Not applicable** |
| trinity-fpga RTL/synthesis | **Not found** | — | **Not applicable** |

---

## 3. Gap analysis (explicit, no overclaim)

| Gap | Evidence | Impact |
|---|---|---|
| tri CLI has no FPGA subcommands | `tri --help` shows only start/stop/status/open/help; `tri fpga` unrecognized | tri cannot orchestrate FPGA flow |
| trinity-fpga component not found | No `trinity-fpga/` or `tri/` dir in repo; `~/.trinity/` is general agent infra, not FPGA | No pre-existing trinity-fpga RTL/synthesis to reuse |
| AX7203 XDC constraints missing | `specs/fpga/constraints/` has Arty A7 and QMtech A100T only | Board-specific constraints for w3070 AX7203 must be created (M2) |
| Place & route tool | None integrated | nextpnr feasibility not evaluated (M6) |
| Final bitstream | Blocked by Xilinx entitlement (BadRequest on downloadlink) | Vivado required for bitstream — isolated boundary |
| Build script for shipped bitstream | `scripts/fpga-build.sh` cited in evidence but absent (GAP G2) | Cannot reproduce shipped `.bit` build |

---

## 4. Reuse decisions (no duplicate implementation)

| Decision | Rationale |
|---|---|
| Do **not** create a new Makefile `fpga-all` | Existing `make regress`, `make stack-synth`, `make stack-bestimate`, `make verilog` cover the flow |
| Do **not** duplicate RTL | 61 generated `.v` files from `t27c gen-verilog` already exist |
| Do **not** duplicate evidence format | `ARTIFACT_MANIFEST.txt` + `ARTIFACT_HASHES.txt` + `*.bestimate.json` already hashed |
| Do **not** duplicate B-ESTIMATE | `specs/fpga/bestimate_stat.t27` already reduces stat → JSON |
| Do **not** create tri FPGA subcommand | tri is Tailscale tooling, wrong domain |
| Add **only** missing glue | Minimal integration script that calls existing `t27c_lite.py`, `yosys`, `iverilog`, `bestimate` reporter in sequence |

---

## 5. Unified flow (reuse composition)

The Vivado-free flow is already partially composed by existing targets:

```
make regress          → G1-G5 acceptance gates (verify_portfolio, t27c_lite, conformance, manifest, drift)
make verilog          → t27c_lite.py: .t27 spec → Verilog, bit-exact, yosys clean
make stack-synth      → yosys synth_xilinx over fpga/stack rtl in /tmp
make stack-bestimate  → t27c gen bestimate_stat.t27 → zig binary → *.bestimate.json
```

**Missing glue:** a single entrypoint that runs these in sequence with per-stage logging and hashed artifacts. This is the *only* new implementation needed — everything else is reuse.

---

## 6. Honest status

```text
EXISTING_ASSETS: t27c_lite + yosys + iverilog + B-ESTIMATE + ARTIFACT_MANIFEST + regress_all.sh
TRI_CLI: Tailscale Funnel only, no FPGA role (tri --help confirms)
TRINITY_FPGA: Not found as a component
VIVADO: External boundary only (bitstream/programming blocked by entitlement)
BITSTREAM: Not claimed without real artifact
INTEGRATION_GLUE: Missing single entrypoint (M1) — everything else exists
```

---

## 7. Next step (M1 — minimal glue only)

Create one reproducible entrypoint that reuses existing targets:

```
make fpga-all  →  make verilog → make stack-synth → make stack-bestimate
```

with per-stage logs in `/tmp`, hashed artifacts, and `make regress` still green. No new RTL, no new compiler, no new evidence format.
