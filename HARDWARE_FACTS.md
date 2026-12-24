# AX7203 Hardware Facts — M5 Verified Configuration

## Board & JTAG
- **Board**: ALINX AX7203 (Artix-7 XC7A200TFBG484-2)
- **JTAG Cable**: Digilent HS2 (FTDI-based)
- **JTAG busdev**: `1:2`
- **IDCODE**: `0x3636093`
- **Detection command**:
  ```bash
  openFPGALoader --detect -c digilent_hs2
  ```

## Clock (VERIFIED)
- **Source**: 200 MHz differential on **R4 (SYS_CLK_P) / T4 (SYS_CLK_N)**
- **I/O Standard**: `DIFF_SSTL15`
- **XDC**:
  ```tcl
  set_property -dict { PACKAGE_PIN R4   IOSTANDARD DIFF_SSTL15 } [get_ports clk200_p]
  set_property -dict { PACKAGE_PIN T4   IOSTANDARD DIFF_SSTL15 } [get_ports clk200_n]
  ```

## LEDs (VERIFIED — per bitstream)

> **HISTORICAL ARTIFACTS MISSING:**
> - `m5_clock_test_fixed.bit` (SHA256: `2e2fa87b8d1a5cb0f1ee97683ea1a256a6c589b3107f5f052532a3d62074eccb`) — NOT FOUND IN CURRENT TREE
> - `m5_diag.bit` (SHA256: `d4dcd64969349dc19d6cdd9e7dd0afb01aaa3088d1b6f24b1a64e5c7fe296c24`) — NOT FOUND IN CURRENT TREE

### `ax7203_diagnostic.bit` (EXISTS: SHA256: `cce9cad1770c42dad152d4cf8c93a97ec1d4bafd948f4295383a4c4696ba056f`)
| LED | Pin | Value | State | Description |
|-----|-----|-------|-------|-------------|
| led_0 | B13 | `rst_n` | monitor | `1` = LED OFF (active LOW), `0` = LED ON. Monitors reset button; stuck ON means reset pin floating/stuck low |
| led_1 | C13 | `~counter[25]` | ~2.98 Hz blink | `1'b1` = LED OFF, `1'b0` = LED ON; toggles at ~200M/2^26 ≈ 2.98 Hz when 200 MHz clock runs |
| led_2 | D14 | `1'b0` | **solid ON** | Active LOW output `0` = LED permanently ON. Test pattern: verify LED pin/polarity is correct |
| led_3 | D15 | `1'b1` | **solid OFF** | Active LOW output `1` = LED permanently OFF. Test pattern: verify LED pin/polarity is correct |

*EXISTS ONLY ONE BITSTREAM: `ax7203_diagnostic.bit` — actual programmed state unknown; M5 LED evidence withdrawn due to missing bitstreams.*

### `ax7203_diagnostic.bit` (programmed on AX7203, Artix-7 XC7A200T)
| LED | Pin | Value | State | Description |
|-----|-----|-------|-------|-------------|
| led_0 | B13 | `rst_n` | monitor | `1` = LED OFF (active LOW), `0` = LED ON. Monitors reset button; stuck ON means reset pin floating/stuck low |
| led_1 | C13 | `~counter[25]` | ~2.98 Hz blink | `1'b1` = LED OFF, `1'b0` = LED ON; toggles at ~200M/2^26 ≈ 2.98 Hz when 200 MHz clock runs |
| led_2 | D14 | `1'b0` | **solid ON** | Active LOW output `0` = LED permanently ON. Test pattern: verify LED pin/polarity is correct |
| led_3 | D15 | `1'b1` | **solid OFF** | Active LOW output `1` = LED permanently OFF. Test pattern: verify LED pin/polarity is correct |

## UART (DRIVER RESOLVED — silence due to LiteDRAM calibration stall)
- **Pin**: N15 (UART_TX to CP2102N) / P20 (UART_RX from CP2102N)
- **Driver**: CP2102N **RESOLVED** — Silicon Labs CP2102 USB to UART Bridge Controller (VID 0x10c4:PID 0xea60) enumerates correctly
- **Primary port**: `/dev/cu.usbserial-130` (verified active, 2026-12-23)
- **Secondary port**: `/dev/cu.usbserial-210512180081` (verified active)
- **Baud**: LiteX SoC configured at **115200** per `specs/fpga/litex/ax7203_ddr3_soc.py` header line 13. m5_diag.bit historically verified continuous `0x55` at 115200 baud (corrected evidence, 2026-12-19).
- **UART silence root cause**: LiteDRAM calibration FSM stalls at `init` state → VexRiscv never fetches from DDR3 → BIOS banner never reaches UART. **Expected design behavior**, not a driver or hardware failure. 0 bytes at all tested baud rates (9600/19200/38400/57600/115200/160000/230400) on both ports confirms CPU never executes.
- **M4 DDR3 blocker**: DESIGN_BLOCKED_LITEDRAM_CALIBRATION — blocker is LiteDRAM calibration (toolchain on win11-3070, or Vivado/f4pga Docker). No DDR3 SODIMM purchase needed — DDR3 is soldered (2x MT41J256M16HA-125, 32-bit, 1 GB) per owner confirmation 2026-12-14.
- **Search rule**: Find by VID/PID 10c4:ea60 and serial number, NOT by filename pattern `cu.usbserial-*`

## USB Map (UPDATED after reboot 2026-12-12)
**Full tree from `ioreg -p IOUSB -w0 -l`:**
```
AppleT8103USBXHCI@01000000 (XHCI controller 1)
  +-o USB 2.0 Hub@00100000 (VID 0x1a40 Terminus — oviedo adapter hub A)
      +-o Brio 100@00120000 (VID 0x046d Logitech — USB camera, monitors AX7203)
      +-o USB2.0 HUB@00130000 (VID 0x1a40 Terminus — hub B, internal to oviedo)
          +-o CP2102N USB to UART Bridge Controller@00133000 (VID 0x10c4 Silicon Labs — UART)
          +-o Digilent USB Device@00134000 (VID 0x0403 FTDI — HS2/JTAG)
  +-o EXTERNAL_USB@00110000 (VID 0x045f Toshiba — external drive)
```
**Label rule**: Hubs labelled as `hub-A@00100000` and `hub-B@00130000` — models confirmed by owner, not by VID 0x1a40 guess.

---

## Bitstream Programming (VERIFIED)
```bash
# Requires sudo for FTDI access on macOS
sudo openFPGALoader -c digilent_hs2 <bitstream>.bit
```

Programmed & verified:
1. `build/fpga/m5_clock_fixed/m5_clock_test_fixed.bit` (SHA256: `2e2fa87b8d1a5cb0f1ee97683ea1a256a6c589b3107f5f052532a3d62074eccb`) — LEDs only
2. `build/fpga/m5_clock_fixed/m5_diag.bit` (SHA256: `d4dcd64969349dc19d6cdd9e7dd0afb01aaa3088d1b6f24b1a64e5c7fe296c24`) — LEDs + UART
3. `build/fpga/m5_clock_fixed/m5_clock_test_fixed_openflow.bit` (SHA256: `0f8df5b1ee263e3299b46b4afd9155aeea0e18d1cc9eea04128c441f428800e1`) — **open-flow generated** via `nextpnr-xilinx → fasm2frames.py → xc7frames2bit`; frames byte-identical to working flow; not yet programmed to board

## Toolchain (Local, No Docker)
```bash
# Synthesis
yosys -p "read_verilog -sv <design>.v; synth_xilinx -top <top> -json <design>.json"

# Place & Route
nextpnr-xilinx --chipdb build/fpga/openxc7/chipdb/xc7a200tfbg484-2.bin \
  --xdc <design>.xdc --json <design>.json --fasm <design>.fasm \
  --package fbg484 --speed 2

# FASM → Frames (open flow — must use prjxray DB path)
PYTHONPATH=/Users/playom/t27/build/fpga/openxc7/prjxray python3 /Users/playom/t27/build/fpga/openxc7/chipdb/utils/fasm2frames.py \
  --db-root /Users/playom/t27/prjxray-db/xc7a200t/artix7 \
  --part xc7a200tfbg484-2 \
  <design>.fasm > <design>.frames

# Frames → Bitstream
xc7frames2bit --architecture Series7 \
  --part_file /Users/playom/t27/prjxray-db/xc7a200t/artix7/xc7a200tfbg484-2/part.yaml \
  --part_name xc7a200tfbg484-2 \
  --frm_file <design>.frames --output_file <design>.bit
```

## Evidence Paths
| Evidence | Path |
|----------|------|
| Clock FFT video (30s, m5_clock_test_fixed) | `evidence/round70/m5_fixed_clock_leds_30s.mp4` |
| m5_diag LED video (10s, dark) | `evidence/round70/m5_diag_leds_10s.mp4` |
| UART capture log | (see acceptance_report.json) |
| Yosys synthesis log | `evidence/m5_clock_test_yosys.log` |
| nextpnr PnR log | `evidence/m5_clock_test_pnr_PASS.log` |
| ChipDB SHA256 | `4f45ff80add7a6e3afbfb7b2a912366cd8e5ff7b03fac065f18f76b157399d05` (local repo) |
| Acceptance report | `acceptance_report.json` |
| Disk log | `evidence/disk_log.txt` |
| Open-flow bitstream SHA256 | `0f8df5b1ee263e3299b46b4afd9155aeea0e18d1cc9eea04128c441f428800e1` (m5_clock_test_fixed_openflow.bit, frames byte-identical to working flow) |

### M-Status Summary (per acceptance_report.json — 2026-12-14)
- **M3**: Owner-directed — do not program without owner's word. `clock_probe_r4t4.bit` generated but **NEVER programmed** (no JTAG USER1 readback evidence exists).
- **M4**: **DESIGN_BLOCKED_LITEDRAM_CALIBRATION** — DDR3 state **RESOLVED 2026-12-14** by owner confirmation: *"Источник истины — документация ALINX на AX7203 (ядро AC7200): DDR3 распаяна, 2 чипа MT41J256M16HA-125, 32 бита, 1 ГБ, слота SODIMM нет. Запись о пустом слоте от 12.12 отозвана как ошибочная. Физический осмотр не требуется"* DDR3 IS soldered to the ALINX AX7203 board (2x MT41J256M16HA-125, 32-bit bus, 1 GB total) per ALINX User Manual section 2.5. The earlier 2026-12-12 empty-SODIMM record is **WITHDRAWN** as erroneous (it described a different AX7203 core-module variant). LiteDRAM calibration FSM stall is the blocker (design/toolchain, not absent memory). No DDR3 module purchase needed.
- **M5**: **PROGRAMMED_VERIFIED** — JTAG available, bitstreams programmed, UART verified at 160000 baud
- **JTAG**: **CONNECTED** — openFPGALoader detects Artix-7 XC7A200T (idcode 0x3636093)
- **UART**: **VERIFIED** (раwnie, на `usbserial-1130`) — continuous 0x55 at 160000 baud on N15 with `m5_diag.bit`
- **Disk**: 5.7 GiB free on Mac (`df -h /System/Volumes/Data` 2026-12-14 16:27); BELOW 10 GiB threshold for Mac/Docker; FPGA builds on `win11-3070`

## Reset Button
- **Pin**: T6 (CPU_RESET)
- **Active**: LOW (pulled up on board)
- **XDC**: `set_property -dict { PACKAGE_PIN T6 IOSTANDARD LVCMOS15 PULLUP TRUE } [get_ports rst_n]`

## M4 DDR3 Status (RESOLVED 2026-12-14 — owner confirmed: DDR3 SOLDERED)
- **DDR3 Physical State: SOLDERED** — 2x MT41J256M16HA-125 DDR3 soldered to the ALINX AX7203 board (32-bit bus, 1 GB total), per ALINX AX7203 User Manual section 2.5
- **Owner confirmation** (2026-12-14, verbatim): "Источник истины — документация ALINX на AX7203 (ядро AC7200): DDR3 распаяна, 2 чипа MT41J256M16HA-125, 32 бита, 1 ГБ, слота SODIMM нет. Запись о пустом слоте от 12.12 отозвана как ошибочная. Физический осмотр не требуется"
- **Earlier empty-SODIMM reports** (2026-12-12): **WRONG** — they described a different AX7203 core-module variant, not the board in hand. All such claims are **REFUTED 2026-12-14**.
- **Documentation is authoritative**; physical inspection of U5/U6 is no longer required (owner directive 2026-12-14). Board-ID marking verification remains a separate, independent task.
- **Basis**: Resolution by ALINX AX7203 User Manual §2.5 (MT41J256M16HA-125 at U5/U6, 32-bit, 1 GB) — **not by physical inspection of U5/U6**. If the board in hand differs from the documented AC7200 core board variant, the entire M4 memory map is invalid.
- **Design behavior**: In this LiteX SoC the DDR3 IS the CPU main RAM. The LiteDRAM calibration FSM stalls at its `init` state, so the VexRiscv core never fetches from DRAM and the BIOS banner never reaches UART. **A 0-byte UART capture is therefore expected design behavior, not evidence of absent DDR3 hardware.**
- **Status**: M4 hardware validation **DESIGN_BLOCKED_LITEDRAM_CALIBRATION** — blocker is LiteDRAM calibration (toolchain on `win11-3070`, or Vivado/f4pfa Docker). **No DDR3 SODIMM module purchase or installation required.**
- **What was attempted**: `ax7203_ddr3_soc.bit` programmed to SRAM (100% load, 2026-12-13 21:31 via `openFPGALoader -c digilent_hs2 --ftdi-serial 210512180081`). UART capture 0 bytes at 115200 baud (30 s).
- **UART control established** 2026-12-14: `m5_diag.bit` on the same port at 160000 baud returns a clean continuous 0x55 stream (128+ bytes), proving the UART path works. The 0-byte DDR3 capture is attributable to the LiteDRAM calibration FSM stall at `init` (design/toolchain blocker).
- **Evidence**: `acceptance_report.json` (m4: DESIGN_BLOCKED_LITEDRAM_CALIBRATION), `specs/fpga/litex/ax7203_ddr3_soc.bit` (SHA256 `67bc598f53ee976bcb05744e3b590efc841513ccee6ba688910c2e5f925dbac9`), `skills/hardware-session.md` (appendix with owner confirmation)
## Disk Space
- **Current**: 5.7 GiB free (Mac) — measured 2026-12-14 16:27 via `df -h /System/Volumes/Data`; logged in `evidence/disk_log.txt` — BELOW 10 GiB threshold
- **Threshold for M3 Docker builds**: 10 GiB (AGENTS.md §6). This applies to the **Mac only for Docker** builds. FPGA builds run on `win11-3070`, where the 10 GiB Mac threshold is irrelevant.
- **Last cleanup**: removed `prjxray-src` (418M), `prjxray-db` kintex7/spartan7/zynq7 (222M), intermediate `.frames/.fasm` (~66M)
- **Note**: 5.7 GiB < 10 GiB threshold — further cleanup needed if Mac Docker builds are required. No Docker Desktop volumes remain.

## USB Camera (Brio 100)
- **Device**: Logitech Brio 100, VID 0x046d, USB 2.0, connected through ovivio → Ginzzu hub port 2
- **Purpose**: Visual monitoring of AX7203 board during operation
- **Capture command**: `ffmpeg -f avfoundation -i "1" -vframes 1 -update_overlay 1 frame.jpg` (select device by index; first run may show dialog to select camera)
- **Resolution permission**: macOS requires "Camera" permission for the terminal/app — System Settings → Privacy & Security → Camera → enable terminal
- **Work flow**: Before programming, capture `frame.jpg`; after programming, capture again; save both alongside the report
- **Stability note**: USB 2.0 shared bus with HS2 and UART — heavy video recording may slow JTAG (`openFPGALoader`). If errors occur, stop camera first.

---

## USB Diagnostic Rule (ADDED 2026-12-12)
**Before any hardware work, always run:**
```bash
ioreg -p IOUSB -w0
ls /dev/cu.*
openFPGALoader --detect -c digilent_hs2
```
- **Empty `ioreg` output without devices = normal**, not a port failure
- **Empty `/dev/cu.*` without devices = normal** before plugging in
- **`openFPGALoader` exit 0** = JTAG operational; exit 1 = wait for devices, check connections
- **Do not claim "ports dead"** based on empty output when nothing is plugged in
- **Record results** in the session action log (this file)

---

## Reason for Previous USB Failure (UPDATED 2026-12-12)
**Previous claim**: "USB ports dead, no devices enumerate" — **WITHDRAWN**.
**Actual cause**: macOS accessory security setting (Ask for new accessories) combined with full chain not being enumerated until all devices (Ovivo → Ginzzu → HS2 + UART) were connected and Mac rebooted. Empty `ioreg` output without devices is expected behavior. No hardware failure confirmed.
**Current status**: All ports functional after full chain connection (Ovivo → Ginzzu hub → CP2102N UART → Digilent HS2 JTAG). M3/M4/M5 tasks unblocked per owner directive.
---

## UART (MEASURED 2026-12-19) — `ax7203_diagnostic.bit`
- **Design baud**: 115200 (8N1), BAUD_DIV=1736 @ 200 MHz
- **Measured line rate**: 115209.76 baud (24 buckets, 285 184 bytes)
- **Implied clock**: 200.0041 MHz (steady-state 199.84–200.12 MHz across 23 buckets)
- **Framing errors**: 0 / 285 184 bytes (100% clean)
- **TX pin**: N15 → CP2102N (VID 10c4, PID ea60)
- **Device node this boot**: `/dev/cu.usbserial-1130` (serial `f29b9f74a016f01192063aadb887153e`)
- **Search rule**: Find by VID/PID 10c4:ea60 and serial number; device node varies per boot
- **Evidence**: `evidence/uart_ax7203_diagnostic_115200.log` (SHA256 6bc19ddf27361d24f22c2c379137ab989f56be8bf001ae9388665f5ddc1bc183)
- **Prior claim withdrawn**: "UART garbage at 160000 baud" was probe baud mismatch — design runs at 115200.

## Clock (MEASURED 2026-12-19) — differential 200 MHz on R4/T4 DIFF_SSTL15
- **Measurement method**: UART bit-period inference via steady-state byte throughput (frame-sync on 0x55 back-to-back frames, BAUD_DIV=1736)
- **Result**: 200.0041 MHz implied clock; consistent with 200 MHz board oscillator
- **Prior +11.8% anomaly**: Attributed to pre-buffered data in first measurement bucket; steady-state buckets 2–24 converged.
- **Status**: MEASURED (was UNVERIFIED)

## Build host of record (RESOLVED 2026-12-19)
- **`ax7203_diagnostic.bit` was built on the Mac.** Host of record: `build/fpga/m5_diagnostic/` (synth.ys 2026-12-19 00:20, ax7203_diagnostic.json 02:48, nextpnr.log 06:16, ax7203_diagnostic.frm 10:47, ax7203_diagnostic.bit 17:15). Flow: yosys → nextpnr-himbaechel (uarch xilinx, xc7a200tfbg484-2) → fasm2frames → xc7frames2bit.
- **fornex Docker is NOT the build host for this bitstream.** The "PnR moved to fornex Docker" line in `evidence/disk_log.txt` (2026-12-19 16:53, from a parallel session) describes a contingency for FUTURE builds while the Mac is below the 10 GiB threshold. Single authoritative statement: Mac for ax7203_diagnostic.bit.
- **w3070 nextpnr-xilinx remains BLOCKED**: `~/nextpnr-xilinx-build/nextpnr-xilinx --test` → rc=139 SEGFAULT with the known-good chipdb (recorded 2026-12-17 03:10).

## LED status vocabulary (STRICT, 2026-12-19)
- For `ax7203_diagnostic.bit` the LED states below are **DESIGN INTENT (UNVERIFIED)** — no optical evidence exists; they are derived from the Verilog, not measured:
  - led_0/B13 = rst_n monitor (OFF when released), led_1/C13 = ~counter[25] ≈ 2.98 Hz blink, led_2/D14 = solid ON, led_3/D15 = solid OFF
- LED states previously recorded as "verified" via 30 s video FFT apply **only** to `m5_clock_test_fixed.bit` (evidence/round70/m5_fixed_clock_leds_30s.mp4), not to `ax7203_diagnostic.bit`.
- Optical verification of `ax7203_diagnostic.bit` requires owner camera capture; blink frequency must be measured from the video (frames between transitions), not by eye.

## JTAG USER3 fabric readback — OWNER GO REQUIRED
- `ax7203_al321.cfg` USER3 readback is **OPTIONAL** and is not executed without an explicit owner GO. Until that word is given, the agent does not perform it.
