#!/usr/bin/env python3
import sys
import os

sys.path.insert(0, '/opt/homebrew/lib/python3.15/site-packages')

from prjxray import db
from prjxray.fasm_assembler import FasmAssembler

# Load database - use the complete prjxray-db
db_root = '/Users/playom/prjxray-db/artix7'
part_name = 'xc7a200tfbg484-2'

print(f"Loading database from {db_root}...")
database = db.Database(db_root, part_name)
print(f"Part: {database.part}")

# Create assembler
assembler = FasmAssembler(database)

# Parse FASM - accept command line args or default
if len(sys.argv) >= 3:
    fasm_file = sys.argv[1]
    frames_file = sys.argv[2]
else:
    fasm_file = '/Users/playom/t27/m5_test.fasm'
    frames_file = '/Users/playom/t27/m5_test.frames'
print(f"Parsing FASM from {fasm_file}...")
try:
    assembler.parse_fasm_filename(fasm_file)
except Exception as e:
    print(f"Error parsing FASM: {e}")
    sys.exit(1)

# Get frames
print("Generating frames...")
frames = assembler.get_frames(sparse=False)

# Write frames to file in format expected by xc7frames2bit
# Format: <frame_address> <word1>,...,<word101>
print(f"Writing frames to {frames_file}...")
with open(frames_file, 'w') as f:
    for frame_addr in sorted(frames.keys()):
        frame_words = frames[frame_addr]
        words_str = ','.join(f'{w:08x}' for w in frame_words)
        f.write(f'{frame_addr:08x} {words_str}\n')

print(f"Generated {len(frames)} frames")
print(f"Frames written to {frames_file}")

# Count non-zero frames
non_zero = sum(1 for addr, words in frames.items() if any(w != 0 for w in words))
print(f"Non-zero frames: {non_zero}")