# M5 Working Heartbeat Constraints for ALINX AX7203
# TARGET: xc7a200tfbg484-2
# Based on ax7203_ddr3.xdc pin assignments

# Differential system clock (200 MHz) from ax7203_ddr3.xdc
set_property PACKAGE_PIN R4 [get_ports clk200_p]
set_property IOSTANDARD DIFF_SSTL15 [get_ports clk200_p]
set_property PACKAGE_PIN T4 [get_ports clk200_n]
set_property IOSTANDARD DIFF_SSTL15 [get_ports clk200_n]
create_clock -period 5.000 -name clk200 [get_ports clk200_p]

# Reset from ax7203_ddr3.xdc - active low, need pullup
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS15 [get_ports rst_n]
set_property PULLUP TRUE [get_ports rst_n]

# UART TX - N15 is FPGA TXD (connects to CP2102N RX) per AX7203 HDMI test XDC
set_property PACKAGE_PIN N15 [get_ports uart_tx]
set_property IOSTANDARD LVCMOS33 [get_ports uart_tx]

# LED - User LED[0] on AX7203 is B13 per AX7203 schematic
set_property PACKAGE_PIN B13 [get_ports led]
set_property IOSTANDARD LVCMOS33 [get_ports led]

# False path constraints for reset
set_false_path -to [get_ports rst_n]