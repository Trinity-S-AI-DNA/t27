# Alternative PnR Feasibility — Vivado-free Place & Route for Artix-7
#
# M3 dependency: evaluate whether a vendor-free place-and-route path is
# viable for the target Artix-7 device (xc7a200tfbg484-2 on AX7203).
#
# Honest assessment: nextpnr-xilinx support for 7-series is partial.
# This document lists what is known, what needs verification, and the
# go/no-go criteria.
#
# Vivado dependency: none for this feasibility document itself.
# Vivado IS required for actual bitstream generation regardless of PnR tool.

# ============================================================================
# 1. Candidate tools
# ============================================================================

## nextpnr-xilinx
# Status:   Experimental / partial support for 7-series (xc7a/t devices)
# Repo:     https://github.com/YosysHQ/nextpnr
# Backend:  Uses Yosys for synthesis, own placer/router for 7-series
# Bitstream: Writes .bit via fasm2frames + xc7frames2bit (prjxray)
#
# Known limitations (as of 2024):
#   - xc7a200t (Artix-7 200T) NOT explicitly listed as supported
#   - Supported parts: xc7a35t, xc7a50t, xc7a75t, xc7a100t (and Kintex-7 variants)
#   - xc7a200t may be unsupported due to larger die / more tiles
#   - Missing: some IO standards, hard macro support (DSP48E1, RAMB36E1, etc.)
#
# Go/no-go for xc7a200t:
#   - IF nextpnr-xilinx supports xc7a200t → viable PnR path
#   - IF NOT → need alternative or accept Vivado dependency for bitstream

## prjxray
# Status:   Research tool for Xilinx 7-series bitstream format
# Repo:     https://github.com/SymbiFlow/prjxray
# Provides: fasm2frames, xc7frames2bit, tile database extraction
# Requires: Device database for specific part (xc7a200tfbg484-2)
#
# Go/no-go: Depends on whether xc7a200t tile database exists in prjxray

## VPR / openFPGA
# Status:   Not directly compatible with Xilinx 7-series bitstream format
# Requires: Custom architecture description and bitstream writer
# Go/no-go: High effort, unlikely for M3 timeframe

# ============================================================================
# 2. What needs verification (M3 action items)
# ============================================================================

## A. Confirm xc7a200t support in nextpnr-xilinx
#   - Check nextpnr-xilinx source for part definition
#   - Check prjxray tile database for xc7a200tfbg484-2
#   - If unsupported: document gap, consider smaller part (xc7a100t) or Vivado

## B. End-to-end PnR test with counter design
#   - yosys synth → nextpnr place & route → fasm2frames → xc7frames2bit → .bit
#   - Verify .bit loads on AX7203 (isc_done check)
#   - Verify functionality (counter increments on hardware)

## C. DSP48E1 / RAMB support check
#   - fir4 design uses DSP48E1 blocks
#   - nextpnr-xilinx may not support hard macros for placement
#   - If unsupported: restrict PnR path to LUT-only designs (counter, comb_ternary_dot_top)

# ============================================================================
# 3. Go/no-go decision matrix
# ============================================================================

# Condition                                  | Go / No-go
# ------------------------------------------|---------------------------------------------
# nextpnr-xilinx supports xc7a200t           | Go — full Vivado-free PnR possible
# nextpnr-xilinx does NOT support xc7a200t  | No-go for xc7a200t; consider xc7a100t or Vivado
# prjxray has xc7a200t tile database         | Go — bitstream generation possible
# prjxray missing xc7a200t tile database     | No-go — cannot generate .bit without Vivado
# nextpnr supports DSP48E1 placement         | Go — fir4 can use PnR path
# nextpnr does NOT support DSP48E1           | Partial — counter/comb_ternary_dot_top only

# ============================================================================
# 4. Honest conclusion
# ============================================================================

# As of this writing, xc7a200t (Artix-7 200T) support in nextpnr-xilinx
# is unconfirmed. The Vivado-free stack can produce:
#   - Synthesized netlist (yosys) ✅
#   - Place & route candidate (nextpnr — pending verification) ⚠️
#   - Bitstream (prjxray/nextpnr — pending verification) ⚠️
#
# Vivado remains required for:
#   - Guaranteed bitstream generation on xc7a200t
#   - Official timing/power reports
#   - Board programming (unless openFPGALoader supports the part)
#
# Board programming alternative: openFPGALoader supports Digilent HS2 / FT232H
# on AX7203 (per existing evidence: cable Digilent HS2 / FT232H, serial
# 210512180081, busdev 0:4 on macOS). This does NOT require Vivado.
