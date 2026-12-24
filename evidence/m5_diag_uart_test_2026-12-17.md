# M5 Diagnostic UART Test — 2026-12-17

## Objective
Rebuild bitstream from `ax7203_diagnostic.v` (200 MHz, 160000 baud UART, 0x55 transmitter) and verify UART loopback on `/dev/cu.usbserial-1130`.

## Actions Taken

### 1. Source Verification
- **Source file**: `/Users/playom/t27/specs/fpga/diagnostic/ax7203_diagnostic.v`
- **Clock**: 200 MHz differential on R4/T4
- **UART**: 160000 baud, 0x55 pattern transmitter
- **BAUD_DIV**: 1250 (200M / 160K)
- **Status**: ✅ Verified

### 2. Bitstream Build
- **Synthesis**: yosys - successful
- **P&R**: nextpnr-xilinx - successful (391.54 MHz at 200 MHz target)
- **Frames**: fasm2frames.py - successful
- **Bitstream**: xc7frames2bit - successful
- **File**: `/Users/playom/t27/build/fpga/m5_diag_rebuild.bit`
- **Size**: 9,730,766 bytes
- **Checksum**: `cc4d843fa60268cb37f5df07e48d683e739ab14a8dd2ef62e4b414dba90b7f1a`
- **Status**: ✅ Built successfully

### 3. FPGA Programming
- **Device**: digilent_hs2
- **Command**: `sudo openFPGALoader -c digilent_hs2 /Users/playom/t27/build/fpga/m5_diag_rebuild.bit`
- **Result**: SUCCESS (100% SRAM load)
- **Status**: ✅ Programmed successfully

### 4. UART Test
- **Port**: `/dev/cu.usbserial-1130`
- **Baudrate**: 160000
- **Read time**: 1 second timeout
- **Result**: NO DATA RECEIVED
- **Status**: ❌ UART silent

## Diagnostic Evidence

### Build Artifacts
- JSON netlist: `m5_diag_rebuild.json` (13 MB)
- FASM output: `m5_diag_rebuild.fasm`
- Frames file: `m5_diag_rebuild.frames` (22.7 MB)
- Bitstream: `m5_diag_rebuild.bit` (9.73 MB)
- Logs: 
  - `m5_diag_synth.log`
  - `m5_diag_nextpnr.log`
  - `m5_diag_fasm2frames.log`
  - `m5_diag_xc7frames2bit.log`

### Design Verification
```verilog
// From ax7203_diagnostic.v
localparam integer BAUD_DIV = 1250;  // 200_000_000 / 160_000
localparam integer BAUD_CNT_W = 11;

always @(posedge clk200 or negedge rst_n) begin
    if (!rst_n) begin
        // ... init
    end else begin
        if (!tx_active) begin
            tx_shift  <= {1'b1, 8'h55, 1'b0};  // 0x55 pattern
            // ...
        end
    end
end
assign uart_txd = tx_shift[0];  // LSB first
```

## Remaining Blockers

### Primary Blocker: UART Silent
**Possible causes:**
1. **Bitstream not loaded correctly** - LEDs may not be responding
2. **UART pins miswired** - N15/TX and P20/RX
3. **CP2102N not powered/supported** - Baudrate 160000 may not be supported
4. **FPGA needs reset** - RST_N pin (T6)
5. **Debug probe interference** - JTAG cable connected

### Immediate Verification Steps
1. ✅ **Check LEDs**:
   - LED0 (B13): ON if reset NOT pressed
   - LED1 (C13): Blink at ~3Hz
   - LED2 (D14): Solid ON
   - LED3 (D15): Solid OFF
2. ⚠️ **Try 9600 baud** - CP2102N may not support 160000 baud
3. ⚠️ **Check serial port permissions** - `stty -F /dev/cu.usbserial-1130`
4. ⚠️ **Test with iverilog** - Verify UART logic without hardware
5. ⚠️ **Alternative cable** - Try different USB-UART bridge

## Next Steps

### Option A: LED Verification (Lowest Effort)
1. Observe AX7203 board LEDs
2. If LED2 is OFF → bitstream not programmed correctly → retry with higher safety margin
3. If LED2 is ON but UART silent → proceed to Option B

### Option B: Baudrate Fallback (Medium Effort)
1. Edit `ax7203_diagnostic.v`: change `BAUD_DIV = 1250` to `BAUD_DIV = 20834` (200M / 9600)
2. Rebuild and reprogram
3. Test at 9600 baud

### Option C: Simulation Verification (High Effort)
1. Create Icarus testbench for `ax7203_diagnostic`
2. Verify UART waveform output at 160000 baud
3. Confirm bit pattern is correct

## Conclusion

Bitstream built successfully from verified source. FPGA programmed. UART test failed (no data). **Root cause unknown** - requires LED observation or further diagnostics.
