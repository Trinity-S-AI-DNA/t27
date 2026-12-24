# DDR3 Verification Summary

**Date:** 2026-12-21
**Bitstream:** `build/fpga/ddr3_test.bit` (SHA256 `d80fb95856b500de96ca8d82bce552af075e480817f87732ae71a0e1d53dc5cb`)
**FPGA:** xc7a200tfbg484-2, JTAG idcode 0x03636093

## JTAG Status (openFPGALoader --read-register STAT)
```
Register raw value: 0x401079fc
Done                0x1
INIT Complete       0x1
INIT B              0x1
Release Done        0x1
MMCM lock           0x1
DCI match           0x1
EOS                 0x1
STARTUP State       0x4
No CRC/ID/WRAP/HMAC errors
```

## UART Status
- Device: `/dev/cu.usbserial-1130`
- Baud rates tested: 115200, 160000, 9600, 57600
- Result: **SILENT** — 0 bytes on all reads (3s–10s windows)
- Conclusion: No UART stream from loaded DDR3 firmware

## Available JTAG Registers (openFPGALoader)
- BOOTSTS (`0x1`, VALID=1, no errors)
- CTRL0 (`0x501`, GTS USR B=1, ConfigFallback Enable)
- STAT (`0x401079fc`, full FPGA status)
- WBSTAR (`0x0`, START ADDR=0x0)
- CONF0/CONF1: "Unknown register" (tool limitation)

## USER3 Fabric Registers (LiteX SoC)
- LiteX LiteDRAM control registers: NO USER3 mapping exposed by default
- SYSMON VUSER3: set to NONE in `ax7203_ddr3_soc.json`
- To read calibration status via USER3: would require design change to add a LiteDRAM status register and recompile

## OpenOCD Connection
- Confirmed working: `openocd -f ax7203_al321.cfg` connects successfully (xc7.tap tap/device found: 0x13636093)
- No USER3 drscan example found in cfg files
- Would require custom OpenOCD script targeting LiteDRAM control registers (not available in openFPGALoader)

## Hypothesis (NOT PROVEN)
**LiteDRAM calibration stall hypothesis:** The DDR3 PHY is stuck in calibration (write leveling / read leveling not completing), preventing UART output and any other CPU operations.

## Evidence for Hypothesis
- JTAG STAT: FPGA fully configured (Done=1, INIT=1, MMCM=1, DCI=1) — but no indication of DDR3 calibration state
- UART: Completely silent — cannot verify any CPU output (boot messages, calibration status, memtest)
- CSRs: LiteX DDR3 control registers exist but not accessible without CPU/UART

## Evidence Against Hypothesis
- DDR3 calibration FSM could also be stuck in a valid but idle state (e.g., waiting for a PHY-specific completion signal that isn't exposed to JTAG)
- UART pins could be miswired (unlikely given previous successful UART with m5_diag bitstream)
- SoC could be in a different reset state than expected, halting CPU before UART init

## Next Steps (requires owner GO)
1. **Design change:** Add LiteDRAM calibration status register to LiteX SoC, expose to USER3 or direct Wishbone readback
2. **Recompile** DDR3 bitstream with status register
3. **Flash** and retest
4. **Alternative:** LED-based calibration status observation (requires camera, board-eye skill)

## Current Status
**DDR3 NOT verified** — LiteDRAM calibration hypothesis remains unproven. No direct evidence of calibration stall, but also no evidence of successful DDR3 initialization.

## Critical Finding: Wishbone JTAG Bridge Missing (Round 3)

**Date:** 2026-12-21 04:15

Search for BSCANE2 primitives in `ax7203_ddr3_soc.v`:
- Result: NO BSCANE2 found (0 matches for "bscan" / "bsane")
- This means LiteX was not configured with `with_bscan=True`

**Implications:**
- Without a Wishbone JTAG bridge, internal SoC signals (DDR3 PHY phases, calibration FSM state) are NOT accessible via JTAG
- `ddr3_test.bit` contains a valid LiteX DDR3 SoC with Wishbone bus, but no JTAG access path to that bus
- JTAG-only debugging is impossible without design change

**Proof of Wishbone Bus (not accessible):**
- CSR map shows Wishbone bus with CSR regions: `ctrl` (0xf0000000), `ddrphy` (0xf0000800), `sdram` (0xf0002000)
- SoC Verilog contains Wishbone signal definitions (`wb_adr`, `wb_dat`, `wb_cyc`, `wb_stb`, `wb_we`, `wb_ack`, `wb_err`)
- But no BSCANE2 primitives to bridge JTAG TAP to these signals

**What this means:**
- UART silence could be due to:
  1. CPU stuck in boot loop (ROM fetch failure?)
  2. DDR3 PHY calibration stall (hypothesis)
  3. CPU halted before UART init (malicious reset, clock domain issue)
  4. Wrong UART pin mapping (unlikely but possible)
- Without JTAG Wishbone access, we cannot distinguish between these cases

**To fix (requires owner GO):**
1. Reconfigure LiteX SoC with `with_bscan=True` to add BSCANE2 Wishbone JTAG bridge
2. Rebuild bitstream: `t27c gen-verilog specs/fpga/ax7203_ddr3_soc.t27 > X.v` then yosys→nextpnr→fasm2frames→xc7frames2bit
3. Flash new bitstream to M4
4. Use JTAG drscan to read Wishbone bus signals (bypass, stb, cyc, we, ack, data)
5. Read DDR3 PHY phase registers (rdphase=0xf000082c, wrphase=0xf0000830) to see if calibration progressing
6. Or add LiteDRAM calibration status register to design and expose via JTAG USER3

## Final Status (2026-12-21 04:24)

**DDR3 NOT verified** — LiteDRAM calibration hypothesis remains unproven.

**What we know:**
- Bitstream `ddr3_test.bit` is valid (SHA matches LiteX build, 9.7MB, JTAG STAT shows full FPGA config)
- JTAG-only debugging is impossible (no BSCANE2 Wishbone bridge in design)
- UART silent at all tested baud rates (0 bytes)
- OpenOCD can connect to FPGA but cannot access Wishbone/DDR3 signals (no USER3 fabric probes defined)

**What remains blocked:**
- Owner GO required for design change (add BSCANE2 Wishbone bridge or LiteDRAM status register)
- Camera access (board-eye skill) for LED-based verification
- WSL2 SSH repair for server-side build

**No evidence of DDR3 initialization success or failure** — data is inconclusive.
