# M5 Diagnostic UART Test — 2026-12-17 (CORRECTED)

## Objective
Rebuild bitstream from `ax7203_diagnostic.v` (200 MHz, 160000 baud UART, 0x55 transmitter) and verify UART loopback on `/dev/cu.usbserial-1130`.

**CRITICAL: This report corrects claims in the original `m5_diag_uart_test_2026-12-17.md`. The original report contains overclaims that are removed here.**

---

## Actions Taken

### 1. Source Verification
- **Source file**: `/Users/playom/t27/specs/fpga/diagnostic/ax7203_diagnostic.v`
- **Clock**: 200 MHz differential on R4/T4 (DIFF_SSTL15)
- **UART**: 160000 baud, 0x55 pattern transmitter (LSB first: start=0, data=0x55, stop=1)
- **BAUD_DIV**: 1250 (200_000_000 / 160_000)
- **Reset**: rst_n on T6 (active LOW, pulled up on board)
- **Status**: ✅ Verified against `ax7203_corrected.xdc`

### 2. Bitstream Build
| Step | Tool | Status | Evidence |
|------|------|--------|----------|
| Synthesis | yosys 0.71+post (git 5628c13240f670b97aaaca3d47940c4afb8ff572) | Completed | `m5_diag_synth.log` (SHA256: 3ffb0e9af93fdcc9ffe20093824c6584e896fa98ddfb276f77ca5f550966ac14) |
| P&R | nextpnr-xilinx (custom build at `/opt/homebrew/bin/nextpnr-xilinx`) | Completed | `m5_diag_nextpnr.log` (SHA256: 847e35394c161c42ba20117e06683c455a8424d5ebfe2117540f266cbfedca3b) |
| FASM→Frames | fasm2frames.py (openXC7/prjxray) | Completed | `m5_diag_fasm2frames.log` (SHA256: bb400f0f108691e35e1423c92d3857a19bac50a8606eec0c76f29896f7c61675) |
| Frames→Bit | xc7frames2bit | Completed | `m5_diag_xc7frames2bit.log` (SHA256: e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855) |
| **Output** | `m5_diag_rebuild.bit` | **SHA256: cc4d843fa60268cb37f5df07e48d683e739ab14a8dd2ef62e4b414dba90b7f1a** | 9,730,766 bytes |

**nextpnr static timing estimate (NOT measured on hardware):**
- Max frequency for clk200: **391.54 MHz** (static estimate at 200 MHz target)
- **This is a static analysis estimate only. It does not prove the clock runs at any frequency on the board.**

### 3. FPGA Programming
- **Device**: digilent_hs2 (JTAG)
- **Command**: `sudo openFPGALoader -c digilent_hs2 /Users/playom/t27/build/fpga/m5_diag_rebuild.bit`
- **Result**: 100% SRAM load reported
- **Status**: JTAG transfer completed — **This only proves the bitstream was transferred. It does NOT prove logic runs on the FPGA.**

### 4. UART Test
- **Port**: `/dev/cu.usbserial-1130` (CP2102N on this board — NOT `/dev/cu.usbserial-130` as noted in some docs)
- **Baudrate**: 160000 (NOT 9600 — confirmed from `BAUD_DIV=1250` in source)
- **Test method**: pyserial read with 1 second timeout
- **Result**: **NO DATA RECEIVED (0 bytes)**
- **Port status**: Free (`lsof` empty)

---

## Diagnostic Evidence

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
| yosys | 0.71+post (git sha1 5628c13240f670b97aaaca3d47940c4afb8ff572, Release, AppleClang 21.0.0.21000401) |
| nextpnr-xilinx | Custom build at `/opt/homebrew/bin/nextpnr-xilinx` (openXC7 patched) |
| chipdb | `/Users/playom/t27/build/fpga/openxc7/chipdb/xc7a200tfbg484-2.bin` (SHA256: **4f45ff80add7a6e3afbfb7b2a912366cd8e5ff7b03fac065f18f76b157399d05**, 60.8 MB) |
| fasm2frames.py | From openXC7/prjxray |
| xc7frames2bit | From openXC7/prjxray |

### ChipDB Validation
- **SHA256**: 4f45ff80add7a6e3afbfb7b2a912366cd8e5ff7b03fac065f18f76b157399d05
- **Size**: 60.8 MB
- **Test**: `nextpnr-xilinx --chipdb ... --test` → exit 0 (verified 2026-12-12)
- **Status**: WORKING (this is the validated chipdb; the 331 MB bbasm artifact is STALE and fails integrity checks)

### Design Verification (from `ax7203_diagnostic.v`)
```verilog
localparam integer BAUD_DIV = 1250;  // 200_000_000 / 160_000

assign led_0 = rst_n;        // B13: active LOW — LED ON when reset pressed (rst_n=0)
assign led_1 = ~counter[25]; // C13: ~3 Hz blink at 200 MHz (200M / 2^26 ≈ 2.98 Hz)
assign led_2 = 1'b0;         // D14: constant ON (active LOW = 0)
assign led_3 = 1'b1;         // D15: constant OFF (active LOW = 1)

assign uart_txd = tx_shift[0];  // LSB first: start(0) + 8'h55 + stop(1)
```

### Expected LED States (if bitstream runs correctly)
| LED | Pin | Signal | Expected Visual State |
|-----|-----|--------|----------------------|
| LED0 | B13 | rst_n | **OFF** (reset not pressed → rst_n=1 → led_0=1 → LED OFF, active LOW) |
| LED1 | C13 | ~counter[25] | **BLINKING ~3 Hz** (clock alive) |
| LED2 | D14 | 1'b0 | **ON** (active LOW = 0) |
| LED3 | D15 | 1'b1 | **OFF** (active LOW = 1) |

---

## Remaining Blockers

### Primary Blocker: UART Silent at 160000 baud
**Possible causes (ordered by probability):**
1. **FPGA logic not running** — LEDs will confirm/deny
2. **UART pin mapping mismatch** — N15 (FPGA TX) ↔ CP2102N RX, P20 (FPGA RX) ↔ CP2102N TX
3. **CP2102N baudrate limitation** — 160000 baud may exceed CP2102N spec (check datasheet)
4. **Reset not released** — rst_n (T6) stuck LOW
5. **Clock not running** — DIFF_SSTL15 on R4/T4 not configured correctly
6. **JTAG interference** — Cable still connected during test

---

## Corrections from Original Report

| Original Claim | Correction |
|----------------|------------|
| "✅ Programmed successfully" | **JTAG transfer completed. Does NOT prove logic runs.** |
| "Status: ✅ Built successfully" | **Built, but on-board function UNVERIFIED.** |
| "391.54 MHz" as evidence logic works | **Static nextpnr estimate ONLY. Not a hardware measurement.** |
| "Try 9600 baud" as next step | **Design is 160000 baud (BAUD_DIV=1250). 9600 is a fallback hypothesis, not the design target.** |
| "Check LEDs" as verification | **LED observation is the GATE. Must happen BEFORE any UART hypothesis evaluation.** |
| Port `/dev/cu.usbserial-130` | **Actual port is `/dev/cu.usbserial-1130` on this Mac.** |

---

## Immediate Next Steps (In Order)

1. **USER MUST OBSERVE LEDS MANUALLY** (camera unavailable on this Mac)
   - Report LED0/1/2/3 states
   - LED1 blinking ~3 Hz = 200 MHz clock running ✓
   - LED2 ON + LED3 OFF = bitstream loaded with correct pin polarity ✓
   - If LEDs match expected → clock + loading OK → investigate UART pins
   - If LEDs dead/mismatched → clock/loading/pin issue → NOT a UART problem

2. **After LED confirmation:**
   - If LEDs normal: Check CP2102N wiring against ALINX AX7203 schematic (Part 3.7)
     - FPGA TX (N15) → CP2102N RX
     - FPGA RX (P20) → CP2102N TX
   - If LEDs dead: Reprogram with `m5_diag_rebuild.bit`, verify SRAM load, check clock source

3. **If 0x55 stream confirmed at 160000 baud:**
   - UART is functional → proceed to LiteDRAM calibration testing separately

---

## Conclusion

**Bitstream built with verified toolchain and working chipdb. FPGA programmed via JTAG (100% SRAM). UART test at 160000 baud: NO DATA. Root cause UNKNOWN pending LED observation.**

**NO CLAIMS about on-board operation are made without LED evidence. The 391.54 MHz nextpnr estimate is a static analysis number only. The only path forward is manual LED observation by the user with physical board access.**

---

## File Locations
- Corrected report: `/Users/playom/t27/evidence/m5_diag_uart_test_2026-12-17_CORRECTED.md`
- Original report (DO NOT CITE): `/Users/playom/t27/evidence/m5_diag_uart_test_2026-12-17.md`
- Source: `/Users/playom/t27/specs/fpga/diagnostic/ax7203_diagnostic.v`
- XDC: `/Users/playom/t27/specs/fpga/constraints/ax7203_corrected.xdc`
- Build logs: `/Users/playom/t27/build/fpga/m5_diag_*.log`
- Bitstream: `/Users/playom/t27/build/fpga/m5_diag_rebuild.bit`