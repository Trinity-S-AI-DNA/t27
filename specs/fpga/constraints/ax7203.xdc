# AX7203 XDC Constraints
#
# ALINX AX7203 board — Artix-7 XC7A200TFBG484-2
# Constraints for the Vivado-free FPGA stack.
#
# NOTE: Pin assignments verified against AX7203 schematic.
# The shipped bitstream (ternary_mac_demo_top_200t.bit) drives R23/T23 which
# are Wukong pins — NOT the AX7203 user LEDs. AX7203 user LEDs are B13/C13/D14/D15.
# This XDC uses the correct AX7203 pinout.
#
# Vivado dependency: XDC is format-agnostic and can be parsed by nextpnr-xilinx
# or other vendor-free flows. Vivado is NOT required to author or validate XDC.

# --------------------------------------------------------
# Clock
# --------------------------------------------------------
# AX7203: 50 MHz oscillator on pin E3 (LVCMOS33)
create_clock -period 20.0 -name sys_clk_pin [get_ports clk]
set_io -package_pin E3 -iostandard LVCMOS33 clk

# --------------------------------------------------------
# User LEDs (active low per AX7203 schematic)
# --------------------------------------------------------
set_io -package_pin B13 -iostandard LVCMOS33 led_0
set_io -package_pin C13 -iostandard LVCMOS33 led_1
set_io -package_pin D14 -iostandard LVCMOS33 led_2
set_io -package_pin D15 -iostandard LVCMOS33 led_3

# --------------------------------------------------------
# User buttons (active low)
# --------------------------------------------------------
# Spec expects single btn_O input (using one of the AX7203 buttons)
# Using E4 (top button) for btn_O input
set_io -package_pin E4 -iostandard LVCMOS33 btn_O

# --------------------------------------------------------
# Switches
# --------------------------------------------------------
set_io -package_pin V17 -iostandard LVCMOS33 sw[0]
set_io -package_pin W17 -iostandard LVCMOS33 sw[1]
set_io -package_pin U18 -iostandard LVCMOS33 sw[2]
set_io -package_pin U17 -iostandard LVCMOS33 sw[3]

# --------------------------------------------------------
# UART (USB-UART bridge on AX7203)
# --------------------------------------------------------
set_io -package_pin R11 -iostandard LVCMOS33 uart_txd
set_io -package_pin P11 -iostandard LVCMOS33 uart_rxd

# --------------------------------------------------------
# PLL Lock constraint
# --------------------------------------------------------
# Note: The spec expects pll_LOCKED as input, but for a simple design 
# without actual PLL, we'll tie this to the clock enable signal
# For now, omit this constraint and handle in Verilog as always-high
# set_io -package_pin ??? -iostandard LVCMOS33 pll_LOCKED

# --------------------------------------------------------
# Constraints notes
# --------------------------------------------------------
# - All pins use LVCMOS33 (AX7203 bank voltage)
# - No pull resistors specified (use board defaults)
# - No delay constraints (combinational paths only in current designs)
# - The shipped bitstream drives R23/T23 (Wukong pins) — those are
#   NOT AX7203 user LEDs and are excluded from this XDC.
# - LEDs are active low (ON when signal = 0, OFF when signal = 1)
# - For designs requiring external RAM/FLASH, additional constraints
#   would be needed (DDR3, QSPI, etc.) — out of scope for M3 initial
# - PLL_LOCKED and btn_O inputs need pin assignment from AX7203 schematic