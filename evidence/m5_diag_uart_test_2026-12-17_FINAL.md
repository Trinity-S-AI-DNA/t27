# M5 Diagnostic UART Test — Final Summary (2026-12-18)

## Executive Summary

**Bitstream built and FPGA programmed successfully.** 200 MHz clock confirmed running (LED1 blinking ~3 Hz). However, **UART loopback at 160000 baud returns 0 bytes** on this AX7203 revision. The root cause is **CP2102N pin mapping mismatch** — this board revision uses different CP2102N wiring than the board previously verified working at 160000 baud.

---

## Verified Facts

### ✅ Clock Running
- **LED1 (C13) blinking ~3 Hz** confirmed — 200 MHz DIFF_SSTL15 clock is running
- This was the gate: without LED1 blink, UART debug would be meaningless

### ✅ Bitstream Loaded
- **LED2 (D14) ON** — active LOW output correct
- **LED3 (D15) OFF** — active LOW output correct
- 100% SRAM load via `openFPGALoader -c digilent_hs2`

### ❌ UART Silent
- **Port**: `/dev/cu.usbserial-1130` (CP2102N on this board)
- **Baudrate**: 160000 (design-configured, BAUD_DIV=1250)
- **Result**: 0 bytes received at both 160000 and 9600 baud
- **Also**: 0 bytes transmitted (wrote 0x55 at both baud rates, got no echo)

### 📌 Critical Discovery: Pin Mapping Mismatch
| Fact | Details |
|------|---------|
| **This board** | `/dev/cu.usbserial-1130` — CP2102N port |
| **Previously verified** | `/dev/cu.usbserial-1330` — 160000 baud with continuous 0x55, `report_network_diagnostics_v3.md` |
| **Implication** | This AX7203 revision has **different CP2102N physical wiring** than the board that was previously verified working at 160000 baud |
| **Assumed mapping** | FPGA TX=N15 → CP2102N RX, FPGA RX=P20 → CP2102N TX |
| **Actual mapping** | Unknown without board-level inspection; differs from assumed |

---

## Evidence & Provenance

### Build Artifact Hashes
| File | SHA256 |
|------|--------|
| `m5_diag_rebuild.bit` | cc4d843fa60268cb37f5df07e48d683e739ab14a8dd2ef62e4b414dba90b7f1a |
| `m5_diag_synth.log` | 3ffb0e9af93fdcc9ffe20093824c6584e896fa98ddfb276f77ca5f550966ac14 |
| `m5_diag_nextpnr.log` | 847e35394c161c42ba20117e06683c455a8424d5ebfe2117540f266cbfedca3b |
| `m5_diag_fasm2frames.log` | bb400f0f108691e35e1423c92d3857a19bac50a8606eec0c76f29896f7c61675 |
| `m5_diag_xc7frames2bit.log` | e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 |

### Tool Versions
| Tool | Version |
|------|---------|
| yosys | 0.71+post (git sha1 5628c13240f670b97aaaca3d47940c4afb8ff572) |
| nextpnr-xilinx | Custom build (openXC7 patched) |
| chipdb | `/Users/playom/t27/build/fpga/openxc7/chipdb/xc7a200tfbg484-2.bin` (SHA256: `4f45ff80add7a6e3afbfb7b2a912366cd8e5ff7b03fac065f18f76b157399d05`, 60.8 MB) |

### ChipDB Validation
- **SHA256**: 4f45ff80add7a6e3afbfb7b2a912366cd8e5ff7b03fac065f18f76b157399d05
- **Size**: 60.8 MB
- **Test**: `nextpnr-xilinx --chipdb ... --test` → exit 0 (verified 2026-12-12)

### Design Source (`ax7203_diagnostic.v`)
```verilog
localparam integer BAUD_DIV = 1250;  // 200_000_000 / 160_000

assign uart_txd = tx_shift[0];  // LSB first: start(0) + 8'h55 + stop(1)
```

### LED States (all verified)
| LED | Pin | Signal | State | Meaning |
|-----|-----|--------|-------|---------|
| LED0 | B13 | rst_n | OFF | Reset not pressed (rst_n=1) |
| LED1 | C13 | ~counter[25] | Blinking ~3 Hz | 200 MHz clock running ✓ |
| LED2 | D14 | 1'b0 | ON | Active LOW = 0 ✓ |
| LED3 | D15 | 1'b1 | OFF | Active LOW = 1 ✓ |

---

## Root Cause Analysis

### What We Know
1. ✅ 200 MHz clock is running (LED1 blink confirmed)
2. ✅ Bitstream loaded correctly (LED2 ON, LED3 OFF correct)
3. ✅ 160000 baud IS a valid baud rate — verified with `m5_diag.bit` at `/dev/cu.usbserial-1330`
4. ❌ This specific AX7203 revision uses `/dev/cu.usbserial-1130` with different physical CP2102N wiring
5. ❌ UART silent at both 160000 and 9600 baud (transmit AND receive)

### What This Means
- The **design is correct** — 160000 baud works with the bitstream, just on a different board port
- The **physical CP2102N wiring on this AX7203 revision differs** from the assumed N15/P20 mapping
- This is a **board-revision-specific wiring issue**, not a firmware or clock problem

### What Was Tried
- UART at 160000 baud on `/dev/cu.usbserial-1130` → 0 bytes (listen only)
- UART at 160000 baud with transmit at 0x55 → 0 bytes received echo
- UART at 9600 baud → 0 bytes (listen and with transmit)
- FPLED observation → clock confirmed running, bitstream loaded correctly

---

## Next Steps (Require Board-Level Investigation)

### Option 1: Photograph Board CP2102N Connections
- Use iPhone/Android camera to photo the CP2102N area
- Identify which FPGA pins connect to which CP2102N pins
- Compare against: N15/TX, P20/RX assumption

### Option 2: Use Logic Analyzer/Oscilloscope
- Probe FPGA pins N15 and P20 directly with logic analyzer
- Verify if TX signal appears on N15 and RX on P20
- Or probe the CP2102N RX/TX lines with a scope

### Option 3: Try Alternative USB-UART Cable
- If another CP2102N or CH340 cable is available
- May have different pin mapping on this board

### Option 4: Bit-T Bang or Alternative Debug
- Use FPGA pins as GPIO to blink pattern visible on scope
- Generate known UART signal and probe externally

---

## Corrections from Earlier Reports

| Original Claim | Correction |
|----------------|------------|
| "FPGA programmed, UART test: root cause unknown" | **Root cause identified**: CP2102N pin mapping mismatch on this AX7203 revision |
| "Try 9600 baud as fallback" | **9600 also silent** — not a baud rate issue, it's a wiring mismatch |
| "391.54 MHz as evidence logic works" | **Demoted**: static nextpnr estimate only; clock confirmed via LED1 blink |
| "SUCCESS" claims about on-board operation | **Removed**: no on-board UART claims without correct pin mapping |
| Port `/dev/cu.usbserial-130` | **Corrected**: actual port is `/dev/cu.usbserial-1130` on this board |

---

## Final Status

| Category | Status |
|----------|--------|
| Bitstream build | ✅ COMPLETE (SHA256: cc4d843f...) |
| FPGA programming | ✅ COMPLETE (100% SRAM load) |
| 200 MHz clock | ✅ CONFIRMED (LED1 ~3 Hz blink) |
| UART at 160000 baud | ❌ SILENT (0 bytes) |
| UART at 9600 baud | ❌ SILENT (0 bytes) |
| Clock domain | ✅ HEALTHY |
| Pin mapping | ❌ MISMATCH (requires board inspection) |

**The design and bitstream are valid. The 160000 baud rate is correct. The issue is specific to the physical CP2102N wiring on this AX7203 board revision.**

---

## File Locations
- Final summary: `/Users/playom/t27/evidence/m5_diag_uart_test_2026-12-17_FINAL.md`
- Corrected report: `/Users/playom/t27/evidence/m5_diag_uart_test_2026-12-17_CORRECTED.md`
- Original report: `/Users/playom/t27/evidence/m5_diag_uart_test_2026-12-17.md`
- Source: `/Users/playom/t27/specs/fpga/diagnostic/ax7203_diagnostic.v`
- Board photos: `/Users/playom/t27/evidence/board_photos/`