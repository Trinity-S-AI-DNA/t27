## M4: LiteDRAM 16-bit instead of 32-bit

**Core task:** Change LiteDRAM configuration from 32-bit to 16-bit data width.

### Changes required
1. **Set `sdram_module_nb: 4`** (instead of 8) in LiteDRAM configuration
2. **Regenerate LiteX SoC core** with new parameters
3. **Verify bit widths** in generated Verilog
4. **Update XDC constraints** for 16-bit DDR3 interface
5. **Re-run synthesis** to verify timing closure

### Files to modify
- LiteDRAM configuration (likely in `litex_boards/targets/` or similar)
- LiteX SoC generation script
- AX7203 XDC for DDR3 pin assignments

### Verification
- Check generated `ddr3` module has 16-bit DQ
- Verify address/command bus widths
- Run yosys synthesis to check for errors
- Update evidence with new SHA256 hashes

### Acceptance criteria
- LiteDRAM configured for 16-bit operation
- SoC regenerates without errors
- Synthesis passes
- Bit widths documented in evidence/

**Milestone:** M4 — Tapeout readiness