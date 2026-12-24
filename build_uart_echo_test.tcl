# Vivado Tcl script to build uart_echo_test.bit (non-project mode)
# Runs in ag27-vivado:2023.2-trim Docker container on fornex

set part "xc7a200tfbg484-2"
set top_module "uart_echo_test"

read_verilog ./uart_echo_test.v
read_xdc ./uart_echo_test.xdc

synth_design -top $top_module -part $part
opt_design
place_design
route_design
write_bitstream -force ./uart_echo_test.bit

puts "BUILD COMPLETE: ./uart_echo_test.bit"
exit
