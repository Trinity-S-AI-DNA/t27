# M5 Clock/Reset/LED Constraints for nextpnr-xilinx
# ALINX AX7203 board — Artix-7 XC7A200TFBG484-2
# Constraints for the fpga-free FPGA stack.
# Uses carrier-board LED pins (B13/C13/D14/D15) and manual reset (T6).

# Clock input (50 MHz single-ended from carrier board)
# Manual: 200 MHz differential clock on R4/T4 (not used in this simple design)
set_property PACKAGE_PIN E3 [get_ports clk]
set_property IOSTANDARD LVCMOS33 [get_ports clk]

# User LEDs (active low, carrier board manual LED1~LED4)
set_property PACKAGE_PIN B13 [get_ports led_d5]  # LED1
set_property IOSTANDARD LVCMOS33 [get_ports led_d5]
set_property PACKAGE_PIN C13 [get_ports led_d6]  # LED2
set_property IOSTANDARD LVCMOS33 [get_ports led_d6]
set_property PACKAGE_PIN D14 [get_ports led_d7]  # LED3
set_property IOSTANDARD LVCMOS33 [get_ports led_d7]

# External reset (active low, from carrier board button / manual)
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS33 [get_ports rst_n]