## Hardware: фото платы и маркировка

**Core task:** Capture board photos and chip markings for XDC validation.

### Requirements
1. **Board photos** (multiple angles):
   - Full board top view
   - Full board bottom view
   - Close-up of Artix-7 FPGA (XC7A200T)
   - Close-up of DDR3 chips (markings visible)
   - Close-up of HDMI/USB/Ethernet connectors
   - JTAG header pinout visible

2. **Chip markings** (readable text):
   - FPGA: XC7A200T-FBG484-2 (confirm package/speed)
   - DDR3: manufacturer, part number, speed grade, organization (x16 vs x8)
   - Any other relevant chips (PMIC, oscillators, etc.)

3. **Validation use**:
   - Cross-reference DDR3 markings with LiteDRAM config
   - Verify XDC pin assignments match physical board
   - Document any deviations from reference design

### Deliverables
- Photos in `evidence/hardware/board-photos/` (high resolution)
- Markings transcribed in `evidence/hardware/chip-markings.md`
- XDC validation report

### Acceptance criteria
- All chips identified with markings
- DDR3 organization confirmed (critical for M4 16-bit)
- XDC discrepancies documented
- Photos archived with timestamps

**Milestone:** M3 — FPGA implementation