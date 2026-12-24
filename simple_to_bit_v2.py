#!/usr/bin/env python3

import os
import sys

# Add the build directory to Python path
sys.path.append('/Users/playom/t27/build/fpga/openxc7')

try:
    from prjxray import db
    from fasm import parse_fasm_filename
    
    print("Loading database...")
    
    # Initialize database
    db_root = '/Users/playom/t27/prjxray-db'
    part = 'xc7a200tfbg484-2'
    database = db.Database(db_root, part)
    
    print("Loading FASM file...")
    fasm_filename = 'simple.fasm'
    fasm_data = parse_fasm_filename(fasm_filename)
    
    print("Converting FASM to frames...")
    
    # Convert FASM to frames manually
    frames = {}
    
    # Process each FASM line
    for line in fasm_data:
        if line.features:
            for feature, value in line.features.items():
                # This is a simplified conversion - actual implementation would need
                # to map FASM features to frame addresses and data
                # For now, let's create a minimal frame
                
                # Use a simple hash as frame address (this is not correct)
                frame_addr = hash(feature) & 0xFFFFFFFF
                
                # Create frame data (this is also simplified)
                if isinstance(value, int):
                    frame_data = bytes([value & 0xFF])
                else:
                    frame_data = bytes([0xFF])
                
                # Store frame
                if frame_addr not in frames:
                    frames[frame_addr] = []
                frames[frame_addr].extend(frame_data)
    
    # Write bitstream
    output_filename = 'simple.bit'
    with open(output_filename, 'wb') as f:
        for frame_addr in sorted(frames.keys()):
            frame_data = frames[frame_addr]
            # Pad frame to 101 words (standard for XC7)
            padded_data = frame_data + bytes([0] * (101 - len(frame_data)))
            f.write(frame_addr.to_bytes(4, byteorder='little'))
            f.write(padded_data)
    
    print(f"Generated {output_filename} with {len(frames)} frames")
    
except Exception as e:
    print(f"Error: {e}")
    import traceback
    traceback.print_exc()