# Minimal DDR3 XDC for ALINX AX7203 - Basic test
# TARGET: xc7a200tfbg484-2

# System clock (100MHz from differential pair, R4/T4)
set_property PACKAGE_PIN R4 [get_ports clk_100MHz]
set_property IOSTANDARD LVCMOS33 [get_ports clk_100MHz]

# System reset (T6 - RESET_N button, active low)
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS33 [get_ports rst_n]

# Status LEDs (active low - light when signal = 0)
set_property PACKAGE_PIN C13 [get_ports led_2]
set_property IOSTANDARD LVCMOS33 [get_ports led_2]
set_property PACKAGE_PIN B13 [get_ports led_3]
set_property IOSTANDARD LVCMOS33 [get_ports led_3]

# UART test (using U22)
set_property PACKAGE_PIN U22 [get_ports uart_tx]
set_property IOSTANDARD LVCMOS33 [get_ports uart_tx]

# Clock generation
create_clock -period 10.000 -name clk_100MHz [get_ports clk_100MHz]
