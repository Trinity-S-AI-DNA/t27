################################################################################
# IO constraints - minimal UART+LED test
################################################################################

# Clock
set_property LOC R4 [get_ports {clk200_p}]
set_property IOSTANDARD LVDS_25 [get_ports {clk200_p}]

set_property LOC T4 [get_ports {clk200_n}]
set_property IOSTANDARD LVDS_25 [get_ports {clk200_n}]

# UART
set_property LOC N15 [get_ports {uart_tx_pin}]
set_property IOSTANDARD LVCMOS33 [get_ports {uart_tx_pin}]

set_property LOC P20 [get_ports {uart_rx_pin}]
set_property IOSTANDARD LVCMOS33 [get_ports {uart_rx_pin}]

# LEDs (active LOW)
set_property LOC B13 [get_ports {led_b13}]
set_property IOSTANDARD LVCMOS33 [get_ports {led_b13}]

set_property LOC C13 [get_ports {led_c13}]
set_property IOSTANDARD LVCMOS33 [get_ports {led_c13}]

set_property LOC D14 [get_ports {led_d14}]
set_property IOSTANDARD LVCMOS33 [get_ports {led_d14}]

set_property LOC D15 [get_ports {led_d15}]
set_property IOSTANDARD LVCMOS33 [get_ports {led_d15}]
