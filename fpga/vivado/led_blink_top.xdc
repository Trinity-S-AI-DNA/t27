################################################################################
# IO constraints - LED blink test
################################################################################

# Clock - single-ended on clk200_p
set_property LOC R4 [get_ports {clk200_p}]
set_property IOSTANDARD LVCMOS33 [get_ports {clk200_p}]

# LEDs (active LOW)
set_property LOC B13 [get_ports {led_b13}]
set_property IOSTANDARD LVCMOS33 [get_ports {led_b13}]

set_property LOC C13 [get_ports {led_c13}]
set_property IOSTANDARD LVCMOS33 [get_ports {led_c13}]

set_property LOC D14 [get_ports {led_d14}]
set_property IOSTANDARD LVCMOS33 [get_ports {led_d14}]

set_property LOC D15 [get_ports {led_d15}]
set_property IOSTANDARD LVCMOS33 [get_ports {led_d15}]
