---
name: t27-fpga
description: Use when building open-source FPGA flows (.t27 → Verilog → yosys → nextpnr → bitstream) — extract openXC7 patterns, AX7203 constraints, and bit-exact FPGA evidence from Trinity-S-AI-DNA/t27 fpga/.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [t27, fpga, verilog, yosys, nextpnr, prjxray, bitstream, ax7203, open-source]
    related_skills: [t27-compiler, t27-conformance, evidence-gates, ci-golden-chain]
---

# t27-fpga Skill

## Purpose

Build open-source FPGA bitstreams from `.t27` specs through the full Vivado-free pipeline: `.t27` → Verilog → yosys → nextpnr-xilinx → prjxray/fasm → xc7frames2bit → `.bit`. Source of truth: `Trinity-S-AI-DNA/t27` at `fpga/`.

## When to Use

- You need to synthesize a `.t27` spec to Verilog for FPGA
- You need to run yosys synthesis targeting Artix-7
- You need to run nextpnr-xilinx place-and-route on xc7a200t
- You need to generate a `.bit` file via prjxray tools (fasm2frames, xc7frames2bit)
- You need AX7203 pinout constraints (XDC)
- You need bit-exact FPGA evidence (pre-synth vs post-synth comparison)

## Source References (read-only, no modification)

| Area | Path | Commit |
|------|------|--------|
| FPGA SSOT | `fpga/HARDWARE_SSOT.md` | `0e7aae1` |
| OpenXC7 synth artifacts | `fpga/openxc7-synth/` | `0e7aae1` |
| Test top (minimal) | `fpga/openxc7-synth/test_top.v` | `0e7aae1` |
| Test top XDC | `fpga/openxc7-synth/test_top.xdc` | `0e7aae1` |
| Phi temporal design | `fpga/openxc7-synth/phi_temporal/` | `0e7aae1` |
| Verilog RTL | `fpga/verilog/` | `0e7aae1` |
| FPGA tools (bitstreams) | `fpga/tools/` | `0e7aae1` |
| FPGA diagnostics | `fpga/diagnostics/` | `0e7aae1` |
| FPGA specs | `specs/fpga/` | `0e7aae1` |
| FPGA constraints | `specs/fpga/constraints/` | `0e7aae1` |

## Open-Source FPGA Flow (Vivado-Free)

```text
.t27 spec
  → t27c gen --backend verilog  → Verilog
    → yosys synth_xilinx (Artix-7) → netlist
      → nextpnr-xilinx (xc7a200tfbg484-2 or xc7a200tfbg676-1) → FASM
        → prjxray fasm2frames → frames
          → xc7frames2bit → .bit artifact
            → openFPGALoader → board SRAM
```

### Verified Tool Versions (from HARDWARE_SSOT.md)

- yosys 0.69
- nextpnr-xilinx 0.9.7
- prjxray fasm2frames / xc7frames2bit
- openFPGALoader (Digilent HS2 / FT232H)

### Verified Part Numbers

- `xc7a200tfgg676-1` (QMTech Wukong V1, IDCODE `0x03636093`)
- `xc7a200tfbg484-2` (AX7203 target, prjxray DB has tile database)

## Bit-Exact FPGA Evidence

From `fpga/HARDWARE_SSOT.md` W796-W799 (five specifications answered from silicon):

| spec | LUT | CARRY4 | DSP48E1/SRL16E | BSCAN | verdict |
|------|-----|--------|----------------|-------|---------|
| `specs/fpga/ternary_link.t27` | 118 | 16 | 0/0 | 4 | ok=1, 3/3 |
| `specs/numeric/e8m0.t27` | 98 | 56 | 0/0 | 1 | ok=1, 3/3 |
| `specs/numeric/tnf17.t27` | 86 | 16 | 0/0 | 4 | ok=1, 3/3 |
| `specs/igla/race/phi_weights.t27` | 86 | 16 | 0/0 | 3 | ok=1, 3/3 |
| `specs/igla/race/ternary_node.t27` | 92 | 16 | 0/0 | 3 | ok=1, 3/3 |

**Zero DSP48E1 and zero SRL16E** in every design — avoids openXC7 primitive defects (T246/T250/T342).

## Bitstream Config (from HARDWARE_SSOT.md)

Canonical: `Trinity.BitstreamConfig.canonical`:
- `IDCODE=0x03636093` (xc7a200tfgg676-1)
- `OSCFSEL=0` (default internal CCLK oscillator)
- Flash SPI timing: `BitstreamConfig.flash_spi_timing_ok`

## Programming Path (No Vivado)

1. `t27c silicon <spec.t27>` — carries spec through Verilog, yosys, nextpnr on xc7a200t, FASM, xc7frames2bit to die
2. Brackets load with wrong-part bitstream that forces `Done` to 0 first
3. Reads verdict through JTAG USER register
4. `openFPGALoader -c digilent_hs2 --busdev-num 0:4 --detect` — detect chain
5. Bitstream loaded into SRAM only (flash untouched unless explicitly programmed)

## Commands

```bash
# Compile .t27 to Verilog
t27c gen --backend verilog specs/fpga/<design>.t27

# Yosys synthesis (Artix-7)
yosys -p "synth_xilinx -top <design> -edif <design>.edif" <design>.v

# nextpnr-xilinx PnR
nextpnr-xilinx --xdc <design>.xdc --device xc7a200tfbg484-2 --fasm <design>.fasm <design>.edif

# FASM → frames → .bit
fasm2frames <design>.fasm > <design>.frames
xc7frames2bit --part xc7a200tfbg484-2 --input <design>.frames --output <design>.bit

# Full open pipeline (t27-lamb-labs)
make fpga-open-all

# Program board (when available)
openFPGALoader -c digilent_hs2 --busdev-num 0:4 <design>.bit
```

## Invariants

- **L2 GENERATION**: Verilog/RTL generated from `.t27`, never hand-written (exceptions require `tools/policy/foreign-exceptions.txt`)
- **L3 PURITY**: Verilog source ASCII-only, English comments
- **No DSP48E1/SRL16E**: avoid openXC7 primitive defects

## Failure Modes

| Failure | Cause | Fix |
|---------|-------|-----|
| Timing not closed (125 MHz target) | Routing between modules | Optimize design, re-run PnR |
| Wrong-part bitstream | Part mismatch (xc7a100 vs xc7a200t) | Regenerate for correct part |
| Empty JTAG chain | Board unpowered/disconnected | Check cable, power, busdev-num |
| CRC_ERROR on flash read | Flash corruption or COR0 patch | Re-run round-trip-verify |

## Evidence Format

- `.bit` file with SHA-256 hash
- `.fasm` and `.frames` intermediate artifacts
- Utilization report (LUT, CARRY4, DSP48E1 counts)
- Evidence JSON: tool versions, part number, hash, verdict

## Acceptance Criteria

- [ ] `.t27` spec compiles to Verilog via `t27c gen --backend verilog`
- [ ] yosys synthesis succeeds targeting Artix-7
- [ ] nextpnr-xilinx PnR completes without error
- [ ] `.bit` artifact generated via xc7frames2bit
- [ ] Artifact hashed and evidence-linked
- [ ] No Vivado dependency in the path
