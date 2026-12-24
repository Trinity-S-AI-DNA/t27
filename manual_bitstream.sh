#!/bin/bash
export XRAY_PART=xc7a200t
export XRAY_PART_YAML=/home/t27ssh/nextpnr-xilinx-build/xc7a200t.yaml
export XRAY_ROIV=roi_inv

echo "=== Generate FASM frames ==="
/home/t27ssh/nextpnr-xilinx-build/nextpnr-xilinx --fasm /tmp/m4_test/simple.fasm roi_partial.frm

echo "=== Check generated files ==="
ls -la roi_partial.frm

echo "=== Try direct bitstream merge with xc7patch ==="
/home/t27ssh/prjxray-src/build/tools/xc7patch \
    --part_name ${XRAY_PART} \
    --part_file ${XRAY_PART_YAML} \
    --bitstream_file /home/t27ssh/t27-doom/fpga/test_top.bit \
    --frm_file roi_partial.frm \
    --output_file /tmp/manual_test.bit

echo "=== Check result ==="
ls -la /tmp/manual_test.bit 2>/dev/null && echo "SUCCESS: Manual bitstream created!" || echo "FAILED: Manual bitstream creation"
