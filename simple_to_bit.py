#!/usr/bin/env python3

import os
import sys

# Add the build directory to Python path
sys.path.append('/Users/playom/t27/build/fpga/openxc7')

try:
    from prjxray import db
    from fasm import parse_fasm_filename
    from fasm import FasmDisassembler
    
    print("Loading database...")
    
    # Initialize database
    db_root = '/Users/playom/t27/prjxray-db'
    part = 'xc7a200tfbg484-2'
    database = db.Database(db_root, part)
    
    print("Loading FASM file...")
    fasm_filename = 'simple.fasm'
    fasm_data = parse_fasm_filename(fasm_filename)
    
    print("Converting FASM to bitstream...")
    
    # Create disassembler
    disassembler = FasmDisassembler(database)
    
    # Disassemble FASM
    frames = disassembler.fasm_to_frames(fasm_data)
    
    # Write bitstream
    output_filename = 'simple.bit'
    with open(output_filename, 'wb') as f:
        for frame_address in sorted(frames.keys()):
            frame_data = frames[frame_address]
            f.write(frame_address.to_bytes(4, byteorder='little'))
            f.write(frame_data)
    
    print(f"Successfully generated {output_filename}")
    
except Exception as e:
    print(f"Error: {e}")
    import traceback
    traceback.print_exc()