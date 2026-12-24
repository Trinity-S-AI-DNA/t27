#!/usr/bin/env python3
"""
Simple DDR3 calibration test with debug output
"""

import sys
import os

# Add build path for modules
sys.path.insert(0, 'build/fpga/alinx_ax7203_ddr3/software')

# Check if bios ROM has calibration messages
bios_file = "build/fpga/alinx_ax7203_ddr3/software/bios/bios.elf"
if os.path.exists(bios_file):
    print("BIOS file exists:", bios_file)
    
    # Look for calibration-related strings
    import subprocess
    result = subprocess.run(['strings', bios_file], capture_output=True, text=True)
    lines = result.stdout.split('\n')
    
    calibration_lines = [line for line in lines if 'calib' in line.lower() or 'ddr' in line.lower() or 'init' in line.lower() or 'mem' in line.lower()]
    
    if calibration_lines:
        print("Calibration-related strings in BIOS:")
        for line in calibration_lines[:20]:  # First 20 lines
            print(f"  {line}")
    else:
        print("No calibration strings found in BIOS")
else:
    print("BIOS file not found")
