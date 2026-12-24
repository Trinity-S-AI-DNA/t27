# ALINX AX7203 M5 Heartbeat Constraints
# Target: xc7a200tfbg484-2
# Uses differential clock (clk200_p/clk200_n) and UART on N15

# Differential clock input (200 MHz)
set_property PACKAGE_PIN R4 [get_ports clk200_p]
set_property IOSTANDARD DIFF_SSTL15 [get_ports clk200_p]

set_property PACKAGE_PIN T4 [get_ports clk200_n]
set_property IOSTANDARD DIFF_SSTL15 [get_ports clk200_n]

# Reset (active low, T6 with pullup)
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS15 [get_ports rst_n]
set_property PULLUP TRUE [get_ports rst_n]

# UART TX (N15)
set_property PACKAGE_PIN N15 [get_ports uart_tx]
set_property IOSTANDARD LVCMOS33 [get_ports uart_tx]

# LED (B13)
set_property PACKAGE_PIN B13 [get_ports led]
set_property IOSTANDARD LVCMOS33 [get_ports led]

# Clock constraint - 200 MHz (5.0 ns period)
create_clock -name clk200 -period 5.0 [get_ports clk200_p]