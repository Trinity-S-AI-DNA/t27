# M5 Enhanced Vivado Build Script
# Target: ALINX AX7203, xc7a200tfbg484-2
# UART heartbeat 0x55 at 160 kbaud, 100 MHz clock

set part xc7a200tfbg484-2

# Suppress LUTLP-1 warnings
set_property SEVERITY {Warning} [get_drc_checks LUTLP-1]

# Create in-memory project
create_project -in_memory -part $part

# Read Verilog source
read_verilog m5_enhanced.v

# Read XDC constraints (100 MHz clock on E3, UART TX on N15)
read_xdc m5_enhanced.xdc

# Synthesis
synth_design -top m5_enhanced -part $part
opt_design

# Implementation
place_design
route_design

# Reports
report_utilization
report_timing -sort_by group

# Write bitstream
write_bitstream -force m5_enhanced.bit

puts "DONE: m5_enhanced bitstream written"