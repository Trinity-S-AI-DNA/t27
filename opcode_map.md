# DOOM Integration - Opcode Map

## WASM OPCODE to HDMI Mapping

### Core Opcodes (21 total)
1. **NOP** (0x00) → No operation
2. **MOV** (0x01) → Move value to HDMI color register
3. **ADD** (0x02) → Add to current HDMI color
4. **SUB** (0x03) → Subtract from current HDMI color
5. **MUL** (0x04) → Multiply HDMI color component
6. **JMP** (0x05) → Jump to HDMI pattern
7. **CALL** (0x06) → Call HDMI subroutine
8. **RET** (0x07) → Return from HDMI call
9. **LD** (0x08) → Load from HDMI memory
10. **ST** (0x09) → Store to HDMI memory
11. **OUT** (0x0A) → Output to HDMI port
12. **IN** (0x0B) → Input from HDMI port
13. **PUSH** (0x0C) → Push to HDMI stack
14. **POP** (0x0D) → Pop from HDMI stack
15. **AND** (0x0E) → AND operation on HDMI values
16. **OR** (0x0F) → OR operation on HDMI values
17. **XOR** (0x10) → XOR operation on HDMI values
18. **NOT** (0x11) → NOT operation on HDMI value
19. **CMP** (0x12) → Compare HDMI values
20. **BNE** (0x13) → Branch if not equal
21. **HLT** (0x14) → Halt HDMI processing

### HDMI Integration
- **8-bit color output**: Red, Green, Blue components
- **640x480 resolution**: Standard VGA output
- **60Hz refresh rate**: Compatible with display timing
- **16-color palette**: Optimized for retro gaming

### Pin Mapping
- HDMI Data → NextPnr Xilinx pins via ax7203_ddr3.xdc
- Clock synchronization via DDR3 clock signals
- Control signals through dedicated pins

---
*Generated: 2026-11-30*
*Target: ALINX AX7203 xc7a200tfbg484-2*
