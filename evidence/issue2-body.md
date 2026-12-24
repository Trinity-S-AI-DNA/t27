## Server toolchain installation and build

**Core task:** Build yosys, nextpnr-xilinx, and prjxray from source in `~/tools` on win11-3070.

### Prerequisites (one-time admin action)
- `sudo apt install build-essential cmake python3-pip libboost-all-dev libeigen3-dev python3-dev`

### Build targets
1. **yosys** — from `~/yosys/` source
   - Build in `~/yosys/build/`
   - Install to `~/tools/yosys/`

2. **nextpnr-xilinx** — from `~/prjxray/` source  
   - Build with `-DARCH=xilinx`
   - Install to `~/tools/nextpnr/`
   - Verify: `nextpnr-xilinx --chipdb <chipdb> --test` exits 0

3. **prjxray database** — xc7a200tfbg484-2
   - Already present in `~/prjxray/database/`
   - Build `bbasm` and `bbaexport`
   - Install to `~/tools/prjxray/`

### Verification
- Record SHA256 of all built binaries and chipdb
- Log in ledger: STARTED/DONE entries with timestamps
- Run `chipdb --test` on working chipdb (SHA256: 4f45ff80add7a6e3afbfb7b2a912366cd8e5ff7b03fac065f18f76b157399d05)

### Acceptance criteria
- All three tools build without errors
- `nextpnr-xilinx --test` passes on working chipdb
- SHA256 hashes recorded in ledger
- Tools usable from `~/tools/bin/`

**Milestone:** M3 — FPGA implementation