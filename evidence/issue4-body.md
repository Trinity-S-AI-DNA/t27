## M3: `clock_probe_r4t4.bit` не существует

**Core task:** Build the clock probe bitstream, record SHA256, flash on explicit GO, log JTAG USER1.

### Background
The `clock_probe_r4t4.bit` bitstream was supposed to exist but was never built. This is a blocker for M3 hardware validation.

### Steps
1. **Build clock probe design** from source (Verilog/t27 specs)
2. **Run full open-source flow**: yosys → nextpnr-xilinx → fasm2frames → xc7frames2bit
3. **Record SHA256** of generated bitstream
4. **Flash to SRAM** only on explicit owner GO (requires `requires_owner_go: true`)
5. **Log JTAG USER1** output during operation

### Files
- Design source: locate clock probe RTL
- Build script: adapt existing flow scripts
- XDC: use AX7203 constraints
- ChipDB: working 60.8 MB (SHA256: 4f45ff80...)

### Acceptance criteria
- Bitstream builds and passes DRC
- SHA256 recorded in ledger
- JTAG USER1 log captured on flash
- Evidence stored in `evidence/m3-clock-probe/`

**Milestone:** M3 — FPGA implementation