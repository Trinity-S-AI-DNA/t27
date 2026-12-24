# M5 Clock Test with STARTUPE2 CFGMCLK Constraints for ALINX AX7203
# TARGET: xc7a200tfbg484-2
# NO external clock pins - uses internal STARTUPE2 CFGMCLK

# Reset from ax7203_ddr3.xdc - active low, need pullup
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS15 [get_ports rst_n]
set_property PULLUP TRUE [get_ports rst_n]

# LED - User LED[0] on AX7203 is B13 per AX7203 schematic
set_property PACKAGE_PIN B13 [get_ports led_0]
set_property IOSTANDARD LVCMOS33 [get_ports led_0]

# LED[1] for secondary pattern
set_property PACKAGE_PIN C13 [get_ports led_1]
set_property IOSTANDARD LVCMOS33 [get_ports led_1]

# False path constraints for reset
set_false_path -to [get_ports rst_n]

# Create clock from STARTUPE2 CFGMCLK
# This will be created by the STARTUPE2 primitive in the design
create_clock -name clk_cfgmclk -period 15.384  # ~65 MHz

# Note: No R4/T4 constraints - this design uses internal clock only
# Remove any existing differential clock constraints