# M5 Enhanced XDC Constraints - AX7203 CORRECTED PINS
# ALINX AX7203 board — Artix-7 XC7A200TFBG484-2  
# M5: UART heartbeat 0x55 transmission on R11 (TX)

# 50 MHz Clock from E3 (LVCMOS33)
create_clock -period 20.000 -name clk [get_ports clk]
set_property PACKAGE_PIN E3 [get_ports clk]
set_property IOSTANDARD LVCMOS33 [get_ports clk]

# Reset - active low button on E4 (LVCMOS33)
set_property PACKAGE_PIN E4 [get_ports btn_O]
set_property IOSTANDARD LVCMOS33 [get_ports btn_O]

# UART TX - R11 per AX7203 schematic (LVCMOS33)
set_property PACKAGE_PIN R11 [get_ports uart_tx]
set_property IOSTANDARD LVCMOS33 [get_ports uart_tx]

# LED D5 - B13 per AX7203 schematic (LVCMOS33, active low)
set_property PACKAGE_PIN B13 [get_ports led_d5]
set_property IOSTANDARD LVCMOS33 [get_ports led_d5]

# LED D6 - C13 per AX7203 schematic (LVCMOS33, active low)
set_property PACKAGE_PIN C13 [get_ports led_d6]
set_property IOSTANDARD LVCMOS33 [get_ports led_d6]