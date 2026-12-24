# AX7203 XDC Constraints — CORRECTED FROM OFFICIAL ALINX MANUAL
#
# ALINX AX7203 board — Artix-7 XC7A200TFBG484-2
# Constraints for the Vivado-free FPGA stack.
#
# VERIFIED AGAINST: ALINX AX7203 User Manual (AX7203_User_Manual.pdf)
#   PDF SHA256: 7688f88b7f8e9a17d3a8741bc01efcf9ae7abb55788b8cf78e957729c6f69309
#   Clock (200MHz diff): Part 2.2-2.3, pages 12-13 -> R4/T4
#   Reset: Part 2.8, page 22 -> T6
#   LEDs: Part 3.13, pages 54-55 -> B13/C13/D14/D15 (active LOW)
#   UART: Part 3.7, pages 45-46 -> CP2102GM, TX=N15/RX=P20
# NOT THE INCORRECT REFERENCE XDC (specs/fpga/constraints/ax7203.xdc)
#
# Vivado dependency: XDC is format-agnostic and can be parsed by nextpnr-xilinx
# or other vendor-free flows. Vivado is NOT required to author or validate XDC.

# --------------------------------------------------------
# Clock — 200 MHz Active Differential Crystal (SiT9102-200.00MHz)
# Official Manual Part 2.2, 2.3: "G1 is the 200M active differential crystal...
# The crystal output is connected to the BANK34 global clock pin MRCC (R4 and T4)"
# --------------------------------------------------------
set_property -dict {PACKAGE_PIN R4 IOSTANDARD DIFF_SSTL15} [get_ports clk200_p]
set_property -dict {PACKAGE_PIN T4 IOSTANDARD DIFF_SSTL15} [get_ports clk200_n]
create_clock -period 5.000 -name clk200 [get_ports clk200_p]

# --------------------------------------------------------
# User LEDs (active LOW per AX7203 schematic)
# Official Manual Part 3.13: "When the IO voltage connected to the
# user LED is configured low level, the user LED lights up.
# When the connected IO voltage is configured as high level, the user LED will be extinguished."
# Pin assignment table: LED1=B13, LED2=C13, LED3=D14, LED4=D15
# --------------------------------------------------------
set_property -dict {PACKAGE_PIN B13 IOSTANDARD LVCMOS33} [get_ports led_0]
set_property -dict {PACKAGE_PIN C13 IOSTANDARD LVCMOS33} [get_ports led_1]
set_property -dict {PACKAGE_PIN D14 IOSTANDARD LVCMOS33} [get_ports led_2]
set_property -dict {PACKAGE_PIN D15 IOSTANDARD LVCMOS33} [get_ports led_3]

# --------------------------------------------------------
# Reset Button (active LOW)
# Official Manual Part 2.8: "RESET_N IO_L17N_T2_34 T6"
# "When the button is pressed in the design, the signal voltage input to IO is low,
# and the reset signal is valid; when the button is not pressed, the signal input to IO is high."
# Board has pull-up resistor; FPGA IO should use PULLUP
# --------------------------------------------------------
set_property -dict {PACKAGE_PIN T6 IOSTANDARD LVCMOS33 PULLUP TRUE} [get_ports rst_n]

# --------------------------------------------------------
# UART (USB-UART bridge: Silicon Labs CP2102GM)
# Official Manual Part 3.7: "USB to Serial Port" with CP2102GM
# From schematic analysis: FPGA UART TX -> CP2102 RX (pin N15)
#                         FPGA UART RX <- CP2102 TX (pin P20)
# --------------------------------------------------------
set_property -dict {PACKAGE_PIN N15 IOSTANDARD LVCMOS33} [get_ports uart_txd]
set_property -dict {PACKAGE_PIN P20 IOSTANDARD LVCMOS33} [get_ports uart_rxd]

# --------------------------------------------------------
# User Buttons (Carrier Board) - optional
# Official Manual Part 3.12: KEY1=J21, KEY2=E13
# --------------------------------------------------------
# set_property -dict {PACKAGE_PIN J21 IOSTANDARD LVCMOS33} [get_ports btn_0]
# set_property -dict {PACKAGE_PIN E13 IOSTANDARD LVCMOS33} [get_ports btn_1]

# --------------------------------------------------------
# Switches (Core Board) - optional
# Official Manual Part 2.11: Board-to-board connector pins
# (not documented in manual, typically on carrier board)
# --------------------------------------------------------
# set_property -dict {PACKAGE_PIN V17 IOSTANDARD LVCMOS33} [get_ports sw[0]]
# set_property -dict {PACKAGE_PIN W17 IOSTANDARD LVCMOS33} [get_ports sw[1]]
# set_property -dict {PACKAGE_PIN U18 IOSTANDARD LVCMOS33} [get_ports sw[2]]
# set_property -dict {PACKAGE_PIN U17 IOSTANDARD LVCMOS33} [get_ports sw[3]]

# --------------------------------------------------------
# Bitstream Configuration
# --------------------------------------------------------
set_property BITSTREAM.GENERAL.COMPRESS TRUE [current_design]
set_property BITSTREAM.CONFIG.UNUSEDPIN PULLDOWN [current_design]

# --------------------------------------------------------
# CONSTRAINTS NOTES
# --------------------------------------------------------
# - Clock: 200 MHz differential on R4/T4 (DIFF_SSTL15), NOT 50 MHz on E3
# - Reset: T6 with PULLUP TRUE, active LOW (NOT E4)
# - LEDs: B13/C13/D14/D15 active LOW (correct in both XDCs)
# - UART: TX=N15, RX=P20 via CP2102GM (NOT R11/P11)
# - All I/O uses LVCMOS33 except clock (DIFF_SSTL15)
# - The shipped bitstream drives R23/T23 (Wukong pins) — NOT AX7203 LEDs
# - This XDC is the SOLE AUTHORITATIVE source — do not trust specs/fpga/constraints/ax7203.xdc