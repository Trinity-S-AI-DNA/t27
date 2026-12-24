# ALINX AX7203 (xc7a200tfbg484-2) - Correct R4/T4 200 MHz differential clock
# Pins from HARDWARE_REFERENCE.md (trinity-fpga)
# LEDs: active LOW per manual

# 200 MHz Differential Clock (R4/T4, Bank 34, DIFF_SSTL15)
set_property -dict {PACKAGE_PIN R4 IOSTANDARD DIFF_SSTL15} [get_ports clk200_p]
set_property -dict {PACKAGE_PIN T4 IOSTANDARD DIFF_SSTL15} [get_ports clk200_n]
create_clock -period 5.000 -name clk200 [get_ports clk200_p]

# User LEDs (Carrier Board) - all active LOW
# LED1: B13
set_property PACKAGE_PIN B13 [get_ports led_d5]
set_property IOSTANDARD LVCMOS18 [get_ports led_d5]
# LED2: C13
set_property PACKAGE_PIN C13 [get_ports led_d6]
set_property IOSTANDARD LVCMOS18 [get_ports led_d6]
# LED3: D14
set_property PACKAGE_PIN D14 [get_ports led_d7]
set_property IOSTANDARD LVCMOS18 [get_ports led_d7]
# LED4: D15
set_property PACKAGE_PIN D15 [get_ports led_d8]
set_property IOSTANDARD LVCMOS18 [get_ports led_d8]

# Bitstream settings
set_property BITSTREAM.GENERAL.COMPRESS TRUE [current_design]
set_property BITSTREAM.CONFIG.UNUSEDPIN PULLDOWN [current_design]