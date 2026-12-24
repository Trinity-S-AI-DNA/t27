# Timing constraints for AX7203 DDR3 LiteX SoC
set_max_delay -from [get_clocks sys_clk] -to [get_pins -filter {REF_PIN_NAME == D} -of [get_cells -filter {REF_NAME == FDCE}]] 0.5
set_max_delay -from [get_pins -filter {REF_PIN_NAME == C} -of [get_cells -filter {REF_NAME == FDCE}]] -to [get_pins -filter {REF_PIN_NAME == D} -of [get_cells -filter {REF_NAME == FDCE}]] 0.5
set_false_path -from [get_clocks -include_generated_clocks -of [get_nets sys_clk]] -to [get_clocks -include_generated_clocks -of [get_nets main_crg_clkin]]
