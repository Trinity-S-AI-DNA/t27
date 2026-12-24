# Owner Action Required — M3 DDR3 Verification

**Goal:** Verify DDR3 functionality via LiteDRAM calibration status (JTAG USER3) and perform server-side build.

## Blockers (both require owner decisions)

### Blocker 1: DDR3 Calibration Verification
**Current State:**
- Bitstream `ddr3_test.bit` (SHA `d80fb95856b500de96ca8d82bce552af075e480817f87732ae71a0e1d53dc5cb`) loaded to M4 SRAM
- JTAG STAT shows full FPGA config (Done=1, INIT=1, MMCM=1, DCI=1, GTS_USR_B=1)
- UART silent at 115200/160000/9600/57600 (0 bytes)
- LiteX SoC has NO BSCANE2 Wishbone JTAG bridge → cannot read DDR3 PHY/calculation state
- Created `specs/fpga/ddr3_jtag_status.t27` — typechecks OK, generates Verilog

**Options (choose ONE):**

**Path A — Design Change (BSCANE2 bridge):**
1. Reconfigure LiteX SoC with `with_bscan=True` to add BSCANE2 Wishbone bridge
2. Integrate `ddr3_jtag_status.t27` companion module to expose calibration status via JTAG USER3
3. Rebuild DDR3 bitstream via manual flow:
   ```
   t27c gen-verilog specs/fpga/litex/fpga/alinx_ax7203_ddr3.t27 > X.v
   yosys -p 'read_verilog X.v; synth_xilinx -flatten -abc9 -arch xc7 -top main_basesoc' X.v
   nextpnr-xilinx --json X.json --xdc ax7203_ddr3_soc.xdc --fasm X.fasm --chipdb /Users/playom/t27/build/fpga/openxc7/chipdb/xc7a200tfbg484.bin --timing-allow-fail
   fasm2frames --part xc7a200tfbg484-2 --db-root /Users/playom/t27/prjxray-db/artix7 X.fasm > X.frames
   xc7frames2bit --part_file /Users/playom/t27/prjxray-db/artix7/xc7a200tfbg484-2/part.yaml --part_name xc7a200tfbg484-2 --frm_file X.frames --output_file X.bit
   ```
4. Flash to M4 via `openFPGALoader -c digilent_hs2 --ftdi-serial 210512180081 X.bit`
5. Use OpenOCD drscan on USER3 to read calibration status

**Path B — Camera/LED Observation:**
1. Provide camera access (board-eye skill)
2. Observe LED patterns during DDR3 calibration (if supported by design)
3. Capture and analyze LED behavior

### Blocker 2: Server Build (WSL2)
**Current State:**
- SSH to `pangolin.reactotron.ru:22022` times out during banner exchange
- WSL2 Debian 12 on w3070 appears down

**Required Action:**
Owner must run:
```bash
wsl --shutdown
# Wait 30s, then reboot w3070
ssh -p 22022 t27ssh@pangolin.reactotron.ru
```
Then perform server-side nextpnr-xilinx build.

## Existing Evidence

- `evidence/ddr3_verification_summary.md` — complete JTAG/UART/CSR analysis
- `specs/fpga/ddr3_jtag_status.t27` — calibration status register spec (typechecks OK, Verilog generates)
- Timeline tasks: 3 blocked tasks documented

## Recommended Order

1. **First:** Fix WSL2 SSH (Blocker 2) — fastest path to server build
2. **Then:** DDR3 verification (Blocker 1) — need to choose Path A or B
