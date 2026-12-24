# M5 Clock/Reset/LED Constraints for nextpnr-xilinx — CORRECTED
# ALINX AX7203 board — Artix-7 XC7A200TFBG484-2
# Uses 200MHz differential LVDS clock on R4/T4 (AX7203 manual Part 2.2-2.3)

# Clock input (200 MHz differential LVDS from SiT9102-200.00MHz crystal)
set_property -dict {PACKAGE_PIN R4 IOSTANDARD LVDS_25} [get_ports clk200_diff_p]
set_property -dict {PACKAGE_PIN T4 IOSTANDARD LVDS_25} [get_ports clk200_diff_n]
create_clock -period 5.000 -name clk200 [get_ports clk200_diff_p]

# User LEDs (active low, carrier board manual LED1~LED4)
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

# External reset (active low, from carrier board button / manual)
# With pullup since board has pull-up resistor
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS33 [get_ports rst_n]
set_property PULLUP TRUE [get_ports rst_n]

# Bitstream Configuration
set_property CFGBVS GND [current_design]
set_property CONFIG_VOLTAGE 1.5 [current_design]
set_property BITSTREAM.GENERAL.COMPRESS TRUE [current_design]
set_property BITSTREAM.CONFIG.UNUSEDPIN PULLDOWN [current_design]