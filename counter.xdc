# Counter for AX7203 - using nextpnr-xilinx compatible format
set_property -dict {PACKAGE_PIN E3 IOSTANDARD LVCMOS33} [get_ports clk]
set_property -dict {PACKAGE_PIN E4 IOSTANDARD LVCMOS33} [get_ports rstn]
set_property -dict {PACKAGE_PIN V17 IOSTANDARD LVCMOS33} [get_ports en]
set_property -dict {PACKAGE_PIN B13 IOSTANDARD LVCMOS33} [get_ports led[0]]
set_property -dict {PACKAGE_PIN C13 IOSTANDARD LVCMOS33} [get_ports led[1]]
set_property -dict {PACKAGE_PIN D14 IOSTANDARD LVCMOS33} [get_ports led[2]]
set_property -dict {PACKAGE_PIN D15 IOSTANDARD LVCMOS33} [get_ports led[3]]
create_clock -period 20.0 -name sys_clk_pin [get_ports clk]
