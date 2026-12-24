# Vivado Tcl script to build m5_clock_test_fixed.bit (non-project mode)
# Runs in ag27-vivado:2023.2-trim Docker container on fornex

set part "xc7a200tfbg484-2"
set top_module "m5_clock_test"

read_verilog ./m5_clock_test_fixed.v
read_xdc ./m5_clock_test_fixed.xdc

synth_design -top $top_module -part $part
opt_design
place_design
route_design
write_bitstream -force ./m5_clock_test_fixed.bit

puts "BUILD COMPLETE: ./m5_clock_test_fixed.bit"
exit
