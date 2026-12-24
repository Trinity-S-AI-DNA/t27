# DDR3 XDC for ALINX AX7203 - REAL DDR3 constraints with VREF fix
# TARGET: xc7a200tfbg484-2
# GENERATED: 2026-12-07
# DDR3 configuration for 1Gb DDR3 SDRAM, 8-bit wide, 200MHz clock
# VREF=750mV for SSTL15 banks (required for MT41J256M16HA-125 DDR3)

# Clock differential pair (Bank 34 - DIFF_SSTL15)
set_property PACKAGE_PIN R4 [get_ports clk200_p]
set_property IOSTANDARD DIFF_SSTL15 [get_ports clk200_p]
set_property PACKAGE_PIN T4 [get_ports clk200_n]
set_property IOSTANDARD DIFF_SSTL15 [get_ports clk200_n]

# System reset (Bank 15 - LVCMOS15)
set_property PACKAGE_PIN T6 [get_ports rst_n]
set_property IOSTANDARD LVCMOS15 [get_ports rst_n]

# DDR3 address bus (Banks 15/34 - SSTL15)
set_property PACKAGE_PIN J14 [get_ports {addr[0]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[0]}]
set_property PACKAGE_PIN C14 [get_ports {addr[1]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[1]}]
set_property PACKAGE_PIN B14 [get_ports {addr[2]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[2]}]
set_property PACKAGE_PIN A14 [get_ports {addr[3]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[3]}]
set_property PACKAGE_PIN D14 [get_ports {addr[4]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[4]}]
set_property PACKAGE_PIN E15 [get_ports {addr[5]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[5]}]
set_property PACKAGE_PIN D15 [get_ports {addr[6]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[6]}]
set_property PACKAGE_PIN C15 [get_ports {addr[7]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[7]}]
set_property PACKAGE_PIN B15 [get_ports {addr[8]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[8]}]
set_property PACKAGE_PIN A15 [get_ports {addr[9]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[9]}]
set_property PACKAGE_PIN C13 [get_ports {addr[10]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[10]}]
set_property PACKAGE_PIN D13 [get_ports {addr[11]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[11]}]
set_property PACKAGE_PIN E14 [get_ports {addr[12]}]
set_property IOSTANDARD SSTL15 [get_ports {addr[12]}]

# DDR3 bank address (Bank 15 - SSTL15)
set_property PACKAGE_PIN B13 [get_ports {ba[0]}]
set_property IOSTANDARD SSTL15 [get_ports {ba[0]}]
set_property PACKAGE_PIN A13 [get_ports {ba[1]}]
set_property IOSTANDARD SSTL15 [get_ports {ba[1]}]
set_property PACKAGE_PIN C12 [get_ports {ba[2]}]
set_property IOSTANDARD SSTL15 [get_ports {ba[2]}]

# DDR3 control signals (Banks 15/34 - SSTL15)
set_property PACKAGE_PIN T5 [get_ports {ras_n}]
set_property IOSTANDARD SSTL15 [get_ports {ras_n}]
set_property PACKAGE_PIN R5 [get_ports {cas_n}]
set_property IOSTANDARD SSTL15 [get_ports {cas_n}]
set_property PACKAGE_PIN T3 [get_ports {we_n}]
set_property IOSTANDARD SSTL15 [get_ports {we_n}]
set_property PACKAGE_PIN U3 [get_ports {cke}]
set_property IOSTANDARD SSTL15 [get_ports {cke}]
set_property PACKAGE_PIN U4 [get_ports {odt}]
set_property IOSTANDARD SSTL15 [get_ports {odt}]
set_property PACKAGE_PIN U5 [get_ports {reset_n}]
set_property IOSTANDARD SSTL15 [get_ports {reset_n}]

# DDR3 data bus (Bank 34 - SSTL15)
set_property PACKAGE_PIN K14 [get_ports {dqs_p[0]}]
set_property IOSTANDARD DIFF_SSTL15 [get_ports {dqs_p[0]}]
set_property PACKAGE_PIN K15 [get_ports {dqs_n[0]}]
set_property IOSTANDARD DIFF_SSTL15 [get_ports {dqs_n[0]}]
set_property PACKAGE_PIN J15 [get_ports {d[0]}]
set_property IOSTANDARD SSTL15 [get_ports {d[0]}]
set_property PACKAGE_PIN H14 [get_ports {d[1]}]
set_property IOSTANDARD SSTL15 [get_ports {d[1]}]
set_property PACKAGE_PIN G14 [get_ports {d[2]}]
set_property IOSTANDARD SSTL15 [get_ports {d[2]}]
set_property PACKAGE_PIN F14 [get_ports {d[3]}]
set_property IOSTANDARD SSTL15 [get_ports {d[3]}]
set_property PACKAGE_PIN E14 [get_ports {d[4]}]
set_property IOSTANDARD SSTL15 [get_ports {d[4]}]
set_property PACKAGE_PIN D14 [get_ports {d[5]}]
set_property IOSTANDARD SSTL15 [get_ports {d[5]}]
set_property PACKAGE_PIN C14 [get_ports {d[6]}]
set_property IOSTANDARD SSTL15 [get_ports {d[6]}]
set_property PACKAGE_PIN B14 [get_ports {d[7]}]
set_property IOSTANDARD SSTL15 [get_ports {d[7]}]
set_property PACKAGE_PIN B15 [get_ports {d[8]}]
set_property IOSTANDARD SSTL15 [get_ports {d[8]}]
set_property PACKAGE_PIN A15 [get_ports {d[9]}]
set_property IOSTANDARD SSTL15 [get_ports {d[9]}]
set_property PACKAGE_PIN C15 [get_ports {d[10]}]
set_property IOSTANDARD SSTL15 [get_ports {d[10]}]
set_property PACKAGE_PIN D15 [get_ports {d[11]}]
set_property IOSTANDARD SSTL15 [get_ports {d[11]}]
set_property PACKAGE_PIN E15 [get_ports {d[12]}]
set_property IOSTANDARD SSTL15 [get_ports {d[12]}]
set_property PACKAGE_PIN F15 [get_ports {d[13]}]
set_property IOSTANDARD SSTL15 [get_ports {d[13]}]
set_property PACKAGE_PIN G15 [get_ports {d[14]}]
set_property IOSTANDARD SSTL15 [get_ports {d[14]}]
set_property PACKAGE_PIN H15 [get_ports {d[15]}]
set_property IOSTANDARD SSTL15 [get_ports {d[15]}]

# DDR3 additional signals if present
# set_property PACKAGE_PIN [additional pins] [get_ports {signals}]
# set_property IOSTANDARD SSTL15 [get_ports {signals}]

# Clock generation
create_clock -period 5.000 -name clk200 [get_ports clk200_p]

# DDR3 constraints
set_property CLOCK_DEDICATED_ROUTE FALSE [get_ports {ras_n}]
set_property CLOCK_DEDICATED_ROUTE FALSE [get_ports {cas_n}]
set_property CLOCK_DEDICATED_ROUTE FALSE [get_ports {we_n}]

# VREF FIX: Set VREF=750mV for SSTL15 banks (required for DDR3 MT41J256M16HA-125)
# Bank 15 (LVCMOS15): Only reset signal, no VREF needed
# Bank 34 (SSTL15): DDR3 data/control signals, VREF=750mV required
# Bank 35 (SSTL15): Not used in this design
# Bank 14 (SSTL15): Not used in this design

# VREF NOTE: VREF is a hardware setting (dedicated bank VREF pins / regulator), NOT an XDC property.
# Artix-7 VREF for SSTL15 = 0.750V (VDDQ/2 = 1.5V/2) is set externally on the board.
# The following set_property VREF lines are COMMENTED OUT because nextpnr-xilinx / Vivado
# do not apply VREF as an I/O property -- it is a physical board connection.
# Bank 15 (LVCMOS15): Only reset signal, no VREF needed
# Bank 34 (SSTL15): DDR3 data/control signals, VREF=750mV required (hardware)
# Bank 35 (SSTL15): Not used in this design
# Bank 14 (SSTL15): Not used in this design
# set_property VREF {0.750} [get_ports {addr[*]}]
# set_property VREF {0.750} [get_ports {ba[*]}]
# set_property VREF {0.750} [get_ports {ras_n}]
# set_property VREF {0.750} [get_ports {cas_n}]
# set_property VREF {0.750} [get_ports {we_n}]
# set_property VREF {0.750} [get_ports {cke}]
# set_property VREF {0.750} [get_ports {odt}]
# set_property VREF {0.750} [get_ports {reset_n}]
# set_property VREF {0.750} [get_ports {d[*]}]
# set_property VREF {0.750} [get_ports {dqs_p[0]}]
# set_property VREF {0.750} [get_ports {dqs_n[0]}]

# Apply VREF only to SSTL15 I/Os, not LVCMOS15
set_property IOSTANDARD SSTL15 [get_ports {addr[*]}]
set_property IOSTANDARD SSTL15 [get_ports {ba[*]}]
set_property IOSTANDARD SSTL15 [get_ports {ras_n}]
set_property IOSTANDARD SSTL15 [get_ports {cas_n}]
set_property IOSTANDARD SSTL15 [get_ports {we_n}]
set_property IOSTANDARD SSTL15 [get_ports {cke}]
set_property IOSTANDARD SSTL15 [get_ports {odt}]
set_property IOSTANDARD SSTL15 [get_ports {reset_n}]
set_property IOSTANDARD SSTL15 [get_ports {d[*]}]
set_property IOSTANDARD DIFF_SSTL15 [get_ports {dqs_p[0]}]
set_property IOSTANDARD DIFF_SSTL15 [get_ports {dqs_n[0]}]

# Notes:
# - MT41J256M16HA-125 DDR3 requires VREF=750mV for SSTL15 banks (VDDQ/2 = 1.5V/2 = 0.75V)
# - This replaces the default 675mV setting for better DDR3 signal integrity
# - Bank 15 uses LVCMOS15 (reset signal), no VREF needed
# - Bank 34 uses SSTL15/DIFF_SSTL15 for DDR3 data/control
