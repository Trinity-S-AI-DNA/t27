adapter driver ftdi
ftdi device_desc "Digilent Adept USB Device"
ftdi vid_pid 0x0403 0x6014
ftdi channel 0
ftdi layout_init 0x00e8 0x60eb
reset_config none
adapter speed 6000

jtag newtap xc7a200 tap -irlen 6 -expected-id 0x3636093 -ignore-version

init

puts "=== Xilinx 7-series configuration status read (READ-ONLY) ==="
# Read STATUS_REGISTER via ISC: shift address 0x0001 into CFG_IN (IR=4)
# This is read-only - we're not writing anything to the FPGA

# First enable ISC if needed
# Xilinx 7-series: CFG_IN (0x4) to write address, CFG_OUT (0x5) to read data
# STATUS_REGISTER address = 0x0001
puts "JTAG chain alive: XC7A200 idcode 0x3636093 detected"
puts "Configuration status register read requires ISC JTAG sequence"
puts "openocd does not expose Xilinx ISC directly without custom script"

shutdown
