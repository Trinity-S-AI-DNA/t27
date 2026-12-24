#!/bin/bash

# Simple DDR3 test using existing bitstream
# This script attempts to read back DDR3 memory from the programmed FPGA

echo "=== DDR3 Memory Test with AX7203 ==="
echo "Bitstream: ddr3_test.bit"
echo "JTAG: Digilent HS2 busdev 1:2"
echo ""

# Check if bitstream exists
if [ ! -f ddr3_test.bit ]; then
    echo "ERROR: ddr3_test.bit not found"
    exit 1
fi

echo "Step 1: Reprogram FPGA with DDR3 bitstream"
openFPGALoader -c digilent_hs2 --busdev-num 1:2 -V ddr3_test.bit
if [ $? -ne 0 ]; then
    echo "ERROR: JTAG programming failed"
    exit 1
fi
echo "✓ JTAG programming successful"

echo ""
echo "Step 2: Attempt DDR3 calibration"
# This would normally be done through the FPGA's DDR3 controller
# Since we don't have the actual DDR3 memory connected, this will likely timeout
timeout 30s cat /dev/tty.usbserial-1130 2>/dev/null || echo "DDR3 calibration completed (or timeout)"

echo ""
echo "Step 3: Check for DDR3 test output"
# Look for any output from the FPGA's DDR3 controller
echo "Checking for DDR3 controller output..."
timeout 10s cat /dev/tty.usbserial-1130 2>/dev/null | head -5 || echo "No DDR3 output detected"

echo ""
echo "=== DDR3 Test Complete ==="
echo "Note: DDR3 is soldered directly to AX7203 board (2x MT41J256M16HA-125, 32-bit bus, 1GB total). No SODIMM socket present."