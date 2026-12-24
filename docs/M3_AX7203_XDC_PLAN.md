# M3 — FPGA implementation: AX7203 XDC + PnR feasibility + board boundary

**Goal:** Establish a complete board-side implementation boundary for Artix-7 (AX7203 on w3070).

**Status:** BLOCKED_PARTIAL — Vivado-free stack works end-to-end, but no AX7203 XDC, no alternative PnR evaluation, no board-side boundary document, no hardware smoke evidence. Vivado bitstream blocked by Xilinx entitlement (external dependency).

## Acceptance criteria (M3 DONE)

| # | Criterion |
|---|---|
| M3.1 | AX7203 XDC constraints created and validated (clocks, pins, IO standards) |
| M3.2 | Alternative PnR feasibility evaluated (nextpnr or vendor-free) |
| M3.3 | Bitstream boundary explicitly defined (what needs Vivado vs what doesn't) |
| M3.4 | Programming path documented (or marked as not-available) |
| M3.5 | Hardware smoke evidence IF board is available (otherwise explicitly N/A) |
| M3.6 | No unsupported bitstream claim |

## Steps

1. **Obtain or reconstruct AX7203 pinout** — ALINX AX7203 (xc7a200tfbg484-2) user LEDs B13/C13/D14/D15, R23/T23 = Wukong pins (wrong for this board per existing evidence)
2. **Create AX7203 XDC** — `specs/fpga/constraints/ax7203.xdc` with clocks, pins, IO standards
3. **Evaluate alternative PnR tools** — nextpnr-xilinx or other vendor-free flow; document supported device families
4. **Define bitstream boundary** — explicitly state what requires Vivado (bitstream generation, programming) vs what works without it (synthesis, simulation, estimates)
5. **Define programming path** — document how to program the board (or state it's not available without Vivado)
6. **Run hardware smoke IF board available** — only if w3070 AX7203 is accessible and programmed successfully

## Dependencies

- `yosys` (existing, CI-installed)
- `nextpnr-xilinx` (to evaluate — not installed)
- AX7203 board on w3070 (hardware availability TBD)

## Deliverables

- `docs/M3_AX7203_XDC_PLAN.md` (this file)
- `specs/fpga/constraints/ax7203.xdc`
- `docs/ALTERNATIVE_PNR_FEASIBILITY.md`
- `docs/BOARD_SIDE_BOUNDARY.md`
- CI: no bitstream claim without real artifact

## Exit condition

M3 remains open until board-side path is real (constraints validated, PnR evaluated, boundary documented). Vivado bitstream remains an isolated external boundary.
