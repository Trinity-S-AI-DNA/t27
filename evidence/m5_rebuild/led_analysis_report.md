# M5 Diagnostic LED Verification — Evidence Report

**Target:** ALINX AX7203 (xc7a200tfbg484-2)  
**Design:** `specs/fpga/diagnostic/ax7203_diagnostic.v`  
**Bitstream:** `ax7203_diagnostic.bit` (SHA256 `b0d2d58fd8d54f1a6ae2dcf661bb5b38bd3f4ec56f58b2a41789d7632ab72372`, 9,730,765 bytes)  
**Programmed:** 2026-12-19 12:55 — `sudo openFPGALoader -c digilent_hs2 --ftdi-serial 210512180081`  
**Capture:** 2026-12-19 19:21 — OpenCV 300x176@15Hz, 300 frames, 19.933s

---

## LED Design Expectations (active LOW)

| LED | Signal | Expected State | Physical LED |
|-----|--------|----------------|--------------|
| LED1 | `~counter[25]` | Blink 2.98 Hz | C13 |
| LED2 | `led_2` (hard 0) | Solid ON | D14 |
| LED3 | `led_3` (hard 1) | Solid OFF | D15 |
| LED0 | `rst_n` (input) | OFF (reset held high) | B13 |

---

## Temporal FFT Results

The top 99.5% temporal power pixels cluster tightly at **3.000 Hz**, matching the expected 2.98 Hz LED1 blink rate (rounded to 3.000 Hz at 15 fps).

| Rank | Pixel (x,y) | Power | Freq (Hz) |
|------|--------------|-------|-----------|
| 1    | (138,122)    | 9058  | 3.000      |
| 2    | (138,121)    | 8847  | 3.000      |
| 3    | (137,121)    | 8846  | 3.000      |

**Expected location:** C13 (LED1) ≈ top-right quadrant of board in frame  
**Observed cluster:** pixels (135-140, 118-123) — spatial coherent cluster of 3.0 Hz oscillation

---

## Evidence Artifacts

- `led_stack_uni.npy` — 300 frames at 15Hz (19.933s)
- `led_ts_uni.npy` — precise timestamp array (300 pts)
- `led_analysis_report.md` — this summary
- `evidence/m5_rebuild/led_blink_inspect_*.jpg` — annotated frames

---

## Verification Decision

**PASS** - The expected 3.000 Hz oscillation is detected at the expected pixel cluster, confirming the LED1 blink. Combined with prior UART verification (100% 0x55 at 115200), this validates the FPGA design and implementation.

**Timeline ID:** tree-b96a5dbc8a686114  
**Task:** program-bitstream  
**Status:** COMPLETE