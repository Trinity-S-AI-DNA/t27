
# Create Project

create_project -force -name ax7203_ddr3_soc -part xc7a200tfbg484-2
set_msg_config -id {Common 17-55} -new_severity {Warning}

# Add project commands


# Add Sources

read_verilog {/home/t27ssh/venv/lib/python3.11/site-packages/pythondata_cpu_vexriscv/verilog/VexRiscv.v}
read_verilog {/home/t27ssh/ax7203_build/build/gateware/ax7203_ddr3_soc.v}

# Add EDIFs


# Add IPs


# Add constraints

read_xdc ax7203_ddr3_soc.xdc
set_property PROCESSING_ORDER EARLY [get_files ax7203_ddr3_soc.xdc]

# Add pre-synthesis commands


# Synthesis

synth_design -directive default -top ax7203_ddr3_soc -part xc7a200tfbg484-2

# Synthesis report

report_timing_summary -file ax7203_ddr3_soc_timing_synth.rpt
report_utilization -hierarchical -file ax7203_ddr3_soc_utilization_hierarchical_synth.rpt
report_utilization -file ax7203_ddr3_soc_utilization_synth.rpt
write_checkpoint -force ax7203_ddr3_soc_synth.dcp

# Add pre-optimize commands


# Optimize design

opt_design -directive default

# Add pre-placement commands


# Placement

place_design -directive default

# Placement report

report_utilization -hierarchical -file ax7203_ddr3_soc_utilization_hierarchical_place.rpt
report_utilization -file ax7203_ddr3_soc_utilization_place.rpt
report_io -file ax7203_ddr3_soc_io.rpt
report_control_sets -verbose -file ax7203_ddr3_soc_control_sets.rpt
report_clock_utilization -file ax7203_ddr3_soc_clock_utilization.rpt
write_checkpoint -force ax7203_ddr3_soc_place.dcp

# Add pre-routing commands


# Routing

route_design -directive default
phys_opt_design -directive default
write_checkpoint -force ax7203_ddr3_soc_route.dcp

# Routing report

report_timing_summary -no_header -no_detailed_paths
report_route_status -file ax7203_ddr3_soc_route_status.rpt
report_drc -file ax7203_ddr3_soc_drc.rpt
report_timing_summary -datasheet -max_paths 10 -file ax7203_ddr3_soc_timing.rpt
report_power -file ax7203_ddr3_soc_power.rpt

# Bitstream generation

write_bitstream -force ax7203_ddr3_soc.bit 

# End

quit