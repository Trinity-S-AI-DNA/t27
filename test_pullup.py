# Test what nextpnr-xilinx expects for PULLUP
# Vivado: set_property PULLUP TRUE [get_ports {signal}]
# nextpnr: likely same or set_property PULLUP [get_ports {signal}] but needs value

# Looking at prjxray/nextpnr source, the XDC parser expects:
# set_property <property> <value> [get_ports {signal}]
# So PULLUP needs a value (TRUE/FALSE)
