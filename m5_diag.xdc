# M5 Diagnostic XDC - ALINX AX7203 (xc7a200tfbg484-2)
# All pins from ALINX User Manual (pages 22, 54-55)
# LEDs: active low (0=ON, 1=OFF) per manual Part 3.13
# RESET_N: active low, pullup, T6 (Bank 34) per manual Part 2.8
# 200 MHz Clock: differential R4/T4, Bank 34, DIFF_SSTL15 per manual

# 200 MHz Differential Clock (R4/T4, Bank 34, DIFF_SSTL15)
set_property -dict {PACKAGE_PIN R4 IOSTANDARD DIFF_SSTL15} [get_ports clk_p]
set_property -dict {PACKAGE_PIN T4 IOSTANDARD DIFF_SSTL15} [get_ports clk_n]
create_clock -period 5.000 -name clk200 [get_ports clk_p]

# RESET_N - T6, Bank 34, active low, with pullup
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS15 [get_ports rst_n]
set_property PULLUP TRUE [get_ports rst_n]

# User LEDs (Carrier Board) - all active low per manual
# LED1: B13, mapped to led_d5 in Verilog
set_property PACKAGE_PIN B13 [get_ports led_d5]
set_property IOSTANDARD LVCMOS33 [get_ports led_d5]
# LED2: C13, mapped to led_d6 in Verilog
set_property PACKAGE_PIN C13 [get_ports led_d6]
set_property IOSTANDARD LVCMOS33 [get_ports led_d6]
# LED3: D14, mapped to led_d7 in Verilog
set_property PACKAGE_PIN D14 [get_ports led_d7]
set_property IOSTANDARD LVCMOS33 [get_ports led_d7]
# LED4: D15, mapped to led_d? in Verilog (not in module, skip)
# set_property PACKAGE_PIN D15 [get_ports led4]
# set_property IOSTANDARD LVCMOS33 [get_ports led4]

# UART heartbeat 0x55 transmitter pin
set_property PACKAGE_PIN N15 [get_ports uart_tx]
set_property IOSTANDARD LVCMOS33 [get_ports uart_tx]

# Bitstream settings
set_property BITSTREAM.GENERAL.COMPRESS TRUE [current_design]
set_property BITSTREAM.CONFIG.UNUSEDPIN PULLDOWN [current_design]