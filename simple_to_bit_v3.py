#!/usr/bin/env python3

import os
import sys

# Try to use an existing bitstream as template
try:
    print("Reading existing bitstream as template...")
    
    with open('m5_new.bit', 'rb') as f:
        bit_template = f.read()
    
    print(f"Template bitstream size: {len(bit_template)} bytes")
    
    # Create a simple bitstream with modified data
    # This is a very hacky approach but might work for testing
    
    # Find the FASM data section (this is guesswork)
    # In reality, FASM data would be converted to frame format
    
    output_filename = 'simple.bit'
    
    # Copy the first part of the bitstream
    with open(output_filename, 'wb') as f:
        # Write header (first few bytes)
        f.write(bit_template[:100])
        
        # Write some dummy FASM-derived data
        # This is just to create a valid-looking file
        for i in range(0, 1000, 4):
            frame_addr = (i + 0x00001000) & 0xFFFFFFFF
            f.write(frame_addr.to_bytes(4, byteorder='little'))
            
            # Write dummy frame data (101 words)
            frame_data = bytes([0x55, 0xAA, 0x00, 0xFF] * 25 + [0x55])
            f.write(frame_data)
        
        # Copy the rest of the template
        f.write(bit_template[100:])
    
    print(f"Generated {output_filename}")
    
except Exception as e:
    print(f"Error: {e}")
    import traceback
    traceback.print_exc()