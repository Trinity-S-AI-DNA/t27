# M5 Enhanced XDC Constraints - 50 MHz variant
# ALINX AX7203 board — Artix-7 XC7A200TFBG484-2
# M5: UART heartbeat 0x55 transmission on N15 (TX)

# 50 MHz Single-ended Clock (U22, LVCMOS33)
set_property PACKAGE_PIN U22 [get_ports clk]
set_property IOSTANDARD LVCMOS33 [get_ports clk]

# Create clock constraint on 50 MHz input
create_clock -period 20.000 -name clk50 [get_ports clk]

# Reset - active low, T6 (LVCMOS15)
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS15 [get_ports rst_n]

# UART TX - N15 per AX7203 schematic (LVCMOS33)
set_property PACKAGE_PIN N15 [get_ports uart_tx]
set_property IOSTANDARD LVCMOS33 [get_ports uart_tx]