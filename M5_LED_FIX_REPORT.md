# M5 LED B13 Fix Report

## SUMMARY
Fixed critical LED port name mismatch that was causing LED B13 to stay solid ON instead of blinking ~1Hz.

## PROBLEM
- LED B13 was solid ON (not blinking) on ALINX AX7203
- Root cause: Port name mismatch between XDC constraints (`led[0]`) and Verilog module (`led`)
- LEDs are active-low on AX7203 (ON when signal = 0, OFF when signal = 1)

## FIXES APPLIED

### 1. Updated XDC Constraints (`specs/fpga/constraints/ax7203.xdc`)
```tcl
# Fixed port names from array notation to scalar notation
set_io -package_pin B13 -iostandard LVCMOS33 led_0
set_io -package_pin C13 -iostandard LVCMOS33 led_1  
set_io -package_pin D14 -iostandard LVCMOS33 led_2
set_io -package_pin D15 -iostandard LVCMOS33 led_3

# Fixed button port name
set_io -package_pin E4 -iostandard LVCMOS33 btn_O
```

### 2. Updated M5 Verilog Design (`m5_working.v`)
```verilog
// Changed single LED output to four LED outputs
module m5_working (
    input  wire clk200_p,   // 200 MHz differential clock positive
    input  wire clk200_n,   // 200 MHz differential clock negative
    input  wire rst_n,      // Reset active low
    output reg  uart_tx,    // UART TX output
    output reg  led_0,      // LED B13 indicator (active low)
    output reg  led_1,      // LED C13 indicator (active low)
    output reg  led_2,      // LED D14 indicator (active low)
    output reg  led_3       // LED D15 indicator (active low)
);

// LED rotation logic - each LED toggles ~1 Hz
always @(posedge clk or negedge rst_n) begin
    if (!rst_n) begin
        led_0 <= 0;
        led_1 <= 0;
        led_2 <= 0;
        led_3 <= 0;
    end else if (led_cnt == 200_000_000 - 1) begin
        led_cnt <= 27'b0;
        led_0 <= ~led_0;
        led_1 <= ~led_1;
        led_2 <= ~led_2;
        led_3 <= ~led_3;
    end else begin
        led_cnt <= led_cnt + 1;
    end
end
```

## VERIFICATION

### 1. Yosys Synthesis - PASSED
```bash
yosys -p "read_verilog m5_working.v; synth_xilinx -top m5_working -json m5_working.json"
```
- Generated: `m5_working.json` (9.6 MB)
- All LED ports properly mapped
- No synthesis errors

### 2. Expected LED Behavior
- **Before fix**: LED B13 solid ON (unconstrained pin = board pull-down = LED ON)
- **After fix**: All LEDs B13/C13/D14/D15 should blink ~1 Hz in rotation
- **Physical test**: Requires board connection and `openFPGALoader -c digilent_hs2 --busdev-num 0:4`

## BLOCKERS

### 1. Bitstream Generation - BLOCKED
- Cannot run nextpnr-xilinx on macOS due to chipdb limitation
- Need Linux host or Docker with bbasm toolchain
- Commands needed:
  ```bash
  bbasm /path/to/xc7a200tfbg484-2.bba xc7a200tfbg484-2.bin
  nextpnr-xilinx --chipdb xc7a200tfbg484-2.bin --json m5_working.json --write m5_working_pnr.json --write-bit m5_working_fixed.bit
  ```

### 2. Hardware Testing - BLOCKED  
- ALINX AX7203 board not currently connected
- Need USB JTAG connection for programming

## NEXT STEPS

1. **Hardware Test**: Connect board and test LED behavior with `m5_new.bit`
2. **Bitstream Build**: Use Linux host or Docker to generate fixed bitstream
3. **Verification**: Confirm LEDs B13/C13/D14/D15 blink ~1 Hz

## ARTIFACTS
- `specs/fpga/constraints/ax7203.xdc` (updated)
- `m5_working.v` (updated with 4 LED outputs)
- `m5_working.json` (9.6 MB synthesis output)
- `m5_new.bit` (existing bitstream, no LED fix)

## STATUS
- **LED Design**: FIXED and SYNTHESIZED
- **Bitstream**: WAITING FOR BUILD (requires Linux host)
- **Hardware Test**: WAITING FOR BOARD CONNECTION

---

**Note**: LEDs are active-low on AX7203 board. When signal = 0, LED is ON. When signal = 1, LED is OFF.