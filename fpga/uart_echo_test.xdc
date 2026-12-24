## UART Echo Test — AX7203 pin constraints (xc7a200tfbg484-2)
## Clock: 200 MHz diff (R4/T4 SiT9102)
set_property PACKAGE_PIN R4 [get_ports clk200_p]
set_property PACKAGE_PIN T4 [get_ports clk200_n]
set_property IOSTANDARD DIFF_SSTL15 [get_ports clk200_p]
set_property IOSTANDARD DIFF_SSTL15 [get_ports clk200_n]
## Reset: active-low (T6)
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS33 [get_ports rst_n]
## UART
set_property PACKAGE_PIN N15 [get_ports uart_tx]
set_property IOSTANDARD LVCMOS33 [get_ports uart_tx]
set_property PACKAGE_PIN P20 [get_ports uart_rx]
set_property IOSTANDARD LVCMOS33 [get_ports uart_rx]
## LEDs
set_property PACKAGE_PIN B13 [get_ports led_d5]
set_property IOSTANDARD LVCMOS33 [get_ports led_d5]
set_property PACKAGE_PIN C13 [get_ports led_d6]
set_property IOSTANDARD LVCMOS33 [get_ports led_d6]
set_property PACKAGE_PIN D14 [get_ports led_d7]
set_property IOSTANDARD LVCMOS33 [get_ports led_d7]
set_property PACKAGE_PIN D15 [get_ports led_d8]
set_property IOSTANDARD LVCMOS33 [get_ports led_d8]
