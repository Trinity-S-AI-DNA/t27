read_verilog m5_enhanced.v
opt -fast
synth_xilinx -top m5_enhanced -family xc7 -json m5_enhanced.json
