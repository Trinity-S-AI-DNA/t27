#!/usr/bin/env python3
import sys
import os

sys.path.insert(0, '/opt/homebrew/lib/python3.15/site-packages')

from prjxray import db
from prjxray.fasm_assembler import FasmAssembler
from prjxray import bitstream

# Load database
print("Loading database...")
database = db.Database('/Users/playom/t27/prjxray-db/artix7/xc7a200tfbg484-2', 'xc7a200tfbg484-2')
print(f"Part: {database.get_part_name()}")

# Create assembler
assembler = FasmAssembler(database)

# Parse FASM
print("Parsing FASM...")
missing_features = []
assembler.parse_fasm_filename('/Users/playom/t27/m5_test.fasm', missing_features=[])

if missing_features:
    print("Missing features:")
    for f in missing_features:
        print(f"  {f}")
    sys.exit(1)

# Get frames
print("Generating frames...")
frames = assembler.get_frames(sparse=False)

# Write frames to file
print("Writing frames...")
with open('/Users/playom/t27/m5_test.frames', 'w') as f:
    for frame_addr in sorted(frames.keys()):
        frame_words = frames[frame_addr]
        for word_addr, word_val in enumerate(frame_words):
            if word_val != 0:
                f.write(f"{frame_addr:08x}_{word_addr:03d}: {word_val:032x}\n")

print(f"Generated {len(frames)} frames")
print("Frames written to /Users/playom/t27/m5_test.frames")

# Now use xc7frames2bit
import subprocess
print("Running xc7frames2bit...")
result = subprocess.run([
    'xc7frames2bit',
    '--part', 'xc7a200tfbg484-2',
    '--db-root', '/Users/playom/t27/prjxray-db/artix7/xc7a200tfbg484-2',
    '--frames', '/Users/playom/t27/m5_test.frames',
    '--output', '/Users/playom/t27/m5_test.bit'
], capture_output=True, text=True)

print(f"Exit code: {result.returncode}")
if result.stdout:
    print(f"stdout: {result.stdout}")
if result.stderr:
    print(f"stderr: {result.stderr}")

if result.returncode == 0:
    import hashlib
    with open('/Users/playom/t27/m5_test.bit', 'rb') as f:
        data = f.read()
    sha256 = hashlib.sha256(data).hexdigest()
    print(f"Bitstream generated: m5_test.bit")
    print(f"SHA256: {sha256}")
    print(f"Size: {len(data)} bytes")
else:
    print("Bitstream generation FAILED")