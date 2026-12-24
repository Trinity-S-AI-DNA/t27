// ============================================================================
// UART Echo Test for AX7203 — IO Constraints
// =============================================================================
//
// 1. 200 MHz differential clock (R4/T4) — ALINX AX7203 manual Part 2.2-2.3
// 2. UART TX (N15) → CP2102GM → Mac serial port
// 3. UART RX (P20) ← CP2102GM ← Mac serial port
// 4. LEDs (B13, C13, D14, D15) for status indication
// 5. Reset button (T6)
//
// Phi^2 + 1/phi^2 = 3 | TRINITY
// ============================================================================

# ALINX AX7203 (xc7a200tfbg484-2): Clock input (200 MHz differential oscillator)
set_property -dict {PACKAGE_PIN R4 IOSTANDARD DIFF_SSTL15} [get_ports clk200_p]
set_property -dict {PACKAGE_PIN T4 IOSTANDARD DIFF_SSTL15} [get_ports clk200_n]
create_clock -period 5.000 -name clk200 [get_ports clk200_p]

# UART TX (FPGA → CP2102GM → Mac /dev/tty.usbserial-*)
# CP2102GM RX pin (connected to FPGA TX)
set_property -dict {PACKAGE_PIN N15 IOSTANDARD LVCMOS33} [get_ports uart_tx]

# UART RX (FPGA ← CP2102GM ← Mac /dev/tty.usbserial-*)
# CP2102GM TX pin (connected to FPGA RX)
set_property -dict {PACKAGE_PIN P20 IOSTANDARD LVCMOS33} [get_ports uart_rx]

# User LEDs (active low)
# LED1 -> B13
set_property PACKAGE_PIN B13 [get_ports led_d5]
set_property IOSTANDARD LVCMOS33 [get_ports led_d5]
# LED2 -> C13
set_property PACKAGE_PIN C13 [get_ports led_d6]
set_property IOSTANDARD LVCMOS33 [get_ports led_d6]
# LED3 -> D14
set_property PACKAGE_PIN D14 [get_ports led_d7]
set_property IOSTANDARD LVCMOS33 [get_ports led_d7]
# LED4 -> D15
set_property PACKAGE_PIN D15 [get_ports led_d8]
set_property IOSTANDARD LVCMOS33 [get_ports led_d8]

# External reset (active low, from carrier board button)
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS33 [get_ports rst_n]
set_property PULLUP TRUE [get_ports rst_n]

# Bitstream Configuration
set_property CFGBVS GND [current_design]
set_property CONFIG_VOLTAGE 1.5 [current_design]
set_property BITSTREAM.GENERAL.COMPRESS TRUE [current_design]
set_property BITSTREAM.CONFIG.UNUSEDPIN PULLDOWN [current_design]
