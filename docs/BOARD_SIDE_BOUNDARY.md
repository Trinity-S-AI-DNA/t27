# Board-Side Boundary — What Can/Cannot Be Delivered Without Vivado
#
# M3 dependency: define exactly what can and cannot be delivered without Vivado.
# Honest boundary: no bitstream claims without real artifacts.
#
# Vivado dependency: external, blocked by Xilinx entitlement (BadRequest on
# downloadlink). Not our code, not something we can resolve without owner
# approval for Xilinx download rights.

# ============================================================================
# WHAT CAN BE DELIVERED WITHOUT VIVADO
# ============================================================================

## Synthesis
- yosys synth_xilinx -family xc7 for Artix-7 target designs
- netlist.json output (yosys write_json)
- stat reports (cell counts, LUT/FF/DSP/BRAM)
- Works for: counter, fir4, dot27_top, comb_ternary_dot_top, and any
  .t27 spec compiled by t27c_lite.py

## Simulation / Verification
- iverilog bit-exact simulation of RTL
- Post-synthesis simulation (generic yosys synth, no Xilinx primitives)
- Python golden model comparison
- Conformance pack (TIER A/B/B2/B3) — 29+10+50+174 vectors all pass

## Evidence / Estimates
- B-ESTIMATE JSON (label: ESTIMATE) — LUT, FF, DSP, BRAM, cells
- ARTIFACT_MANIFEST.txt with SHA-256 hashes
- ARTIFACT_HASHES.txt secondary hash index
- All evidence hashed and manifest-checked (G4 gate)

## Constraints
- AX7203 XDC (specs/fpga/constraints/ax7203.xdc) — pins, clocks, IO standards
- Arty A7 XDC (existing)
- QMtech A100T XDC (existing)

## Programming (board-side, if hardware available)
- openFPGALoader supports Digilent HS2 / FT232H cable on AX7203
- Per existing evidence: cable Digilent HS2 / FT232H, serial 210512180081,
  busdev 0:4 on macOS
- Does NOT require Vivado
- BUT: requires a .bit file to program — which needs Vivado or nextpnr+xdc

# ============================================================================
# WHAT CANNOT BE DELIVERED WITHOUT VIVADO
# ============================================================================

## Final Xilinx bitstream (.bit)
- No vendor-free tool confirmed for xc7a200tfbg484-2
- nextpnr-xilinx support for 200T unconfirmed
- prjxray tile database for 200T unconfirmed
- Without .bit: no board programming, no hardware smoke test

## Official implementation / timing reports
- Vivado report_power, report_utilization, report_timing_summary
- Fmax numbers from Vivado timing engine
- Power estimates from Vivado (currently ESTIMATED only)

## Board programming via Vivado
- Vivado Hardware Manager / HW server
- Not available without Vivado installation

# ============================================================================
# BOARD-SIDE BOUNDARY DEFINITION
# ============================================================================

## Layer 1 — Fully deliverable without Vivado ✅
- Spec → t27c → Verilog → yosys synth → stat → netlist.json
- RTL simulation (iverilog) with golden models
- B-ESTIMATE evidence JSON
- XDC constraints (AX7203, Arty A7, QMtech A100T)
- Conformance pack (all tiers pass)

## Layer 2 — Conditionally deliverable ⚠️
- nextpnr-xilinx place & route — IF xc7a200t supported (unconfirmed)
- fasm2frames + xc7frames2bit bitstream — IF prjxray has tile database (unconfirmed)
- openFPGALoader programming — IF .bit exists AND board is accessible

## Layer 3 — NOT deliverable without Vivado ❌
- Guaranteed .bit file for xc7a200tfbg484-2
- Vivado timing/power reports
- Vivado Hardware Manager programming
- MEASURED power numbers (currently ESTIMATED)

# ============================================================================
# HONEST CLAIMS
# ============================================================================

# CAN claim:
#   - "Synthesis and simulation work without Vivado"
#   - "B-ESTIMATE evidence is MEASURED from yosys stat output"
#   - "Conformance pack passes all tiers"
#   - "AX7203 XDC constraints authored"

# CANNOT claim:
#   - "Bitstream produced without Vivado" (unless nextpnr verified)
#   - "Board programmed without Vivado" (unless .bit + openFPGALoader verified)
#   - "Timing/power MEASURED without Vivado" (currently ESTIMATED)

# ============================================================================
# M3 EXIT CONDITION
# ============================================================================

# M3 remains open until:
#   - AX7203 XDC validated ✅ (authored, needs hardware validation)
#   - Alternative PnR feasibility decided (nextpnr-xilinx xc7a200t check)
#   - Board-side boundary documented ✅ (this document)
#   - Vivado dependency isolated to bitstream/programming only ✅
#
# M3 can be marked "operational for synthesis/verification" even if
# bitstream remains blocked — the boundary is honest and documented.