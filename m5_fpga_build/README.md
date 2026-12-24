# M5 Diagnostic Build System

This directory contains the build system for the M5 diagnostic bitstream using open-source FPGA tools.

## Files

- `build.py` — Python script to synthesize, place & route, and generate bitstream
- `Makefile` — Alternative build system (not used in GitHub Actions)

## Dependencies

- **yosys** — Verilog synthesis
- **nextpnr-xilinx** — Xilinx PnR with prjxray support
- **fasm2frames** — Convert FASM to frames
- **xc7frames2bit** — Convert frames to bitstream

## Usage

```bash
python3 build.py \
  --source ../m5_diag.v \
  --xdc ../m5_diag.xdc \
  --device xc7a200tfbg484-2 \
  --chipdb ../xc7a200tfbg484-2.bin \
  --output ../m5_diag.bit
```

## GitHub Actions Workflow

The build is automated in `.github/workflows/m5_diagnostic_build.yml`:

1. Builds chipdb from prjxray-db
2. Downloads nextpnr-xilinx
3. Synthesizes with yosys
4. Places & routes with nextpnr-xilinx
5. Generates bitstream
6. Uploads artifacts for hardware testing

## Output Artifacts

- `m5_diag.bit` — Diagnostic bitstream for ALINX AX7203
- `m5_diag.bit.sha256` — SHA256 hash for verification
- `m5_build_report.md` — Build report with details
- `verification_checklist.md` — Hardware testing guide