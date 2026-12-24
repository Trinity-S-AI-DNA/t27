# M5 Reset Test Constraints for ALINX AX7203
# TARGET: xc7a200tfbg484-2

# Reset from ax7203_ddr3.xdc - active low, need pullup
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS15 [get_ports rst_n]
set_property PULLUP TRUE [get_ports rst_n]

# LED 0 shows reset state (B13)
set_property PACKAGE_PIN B13 [get_ports led_0]
set_property IOSTANDARD LVCMOS33 [get_ports led_0]

# LED 1 shows heartbeat (C13)  
set_property PACKAGE_PIN C13 [get_ports led_1]
set_property IOSTANDARD LVCMOS33 [get_ports led_1]

# False path constraints for reset
set_false_path -to [get_ports rst_n]

# Create system clock from default (will use internal or external as available)
create_clock -name sys_clk -period 10.0  # 100 MHz default