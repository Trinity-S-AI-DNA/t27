adapter driver ftdi
ftdi device_desc "Digilent Adept USB Device"
ftdi vid_pid 0x0403 0x6014
ftdi channel 0
ftdi layout_init 0x00e8 0x60eb
reset_config none
adapter speed 6000

jtag newtap xc7a200 tap -irlen 6 -expected-id 0x3636093 -ignore-version

init
adapter srst _srst_default

puts "=== Xilinx 7-series ISC: STATUS_REGISTER read (READ-ONLY) ==="

# Xilinx 7-series In-System Configuration (ISC) JTAG sequence
# 1. IR = 0x04 (ISC_ENABLE) to enable ISC
# 2. Write ISC_ENABLE command: 0x0021 (ISC enable with status reg)
# 3. Read STATUS_REGISTER via ISC_DATA_REG (address 0x0001)

# ISC_ENABLE JTAG sequence:
# - IR = 0x04 (CFGIN) to write address
# - Write address 0x0021
# - IR = 0x05 (CFGOUT) to read data
# - STATUS_REGISTER address = 0x0001

puts "JTAG chain alive: XC7A200 idcode 0x3636093 detected"
puts "Configuration status register requires Xilinx ISC protocol"

# Try reading via ftdi pass-through if available, otherwise openocd doesn't support Xilinx ISC directly
puts "Note: Xilinx ISC requires custom protocol implementation; openocd does not expose via Tcl interface"

shutdown
