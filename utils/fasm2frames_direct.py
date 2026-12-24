#!/usr/bin/env python3
"""
Direct FASM-to-frames converter using prjxray Python package.
Bypasses the broken wrapper recursion chain between:
  /opt/homebrew/bin/fasm2frames -> /Users/playom/t27/utils/fasm2frames.py ->
  /Users/playom/t27/build/fpga/openxc7/chipdb/utils/fasm2frames.py ->
  (back to utils.fasm2frames) => infinite recursion => BlockingIOError

Usage:
  python3 fasm2frames_direct.py --db-root <db_root> --part <part> <fasm_file> <frames_file>

Output format (xc7frames2bit compatible):
  <frame_address_hex> <word0_hex>,<word1_hex>,...,<word100_hex>
"""

import sys
import os
import argparse

sys.path.insert(0, "/opt/homebrew/lib/python3.15/site-packages")

# Suppress Antlr4 RuntimeWarning before importing fasm
os.environ["PYTHONWARNINGS"] = "ignore::RuntimeWarning"

import fasm  # noqa: E402
from prjxray import db  # noqa: E402
from prjxray.fasm_assembler import FasmAssembler  # noqa: E402


def main():
    parser = argparse.ArgumentParser(description="Direct FASM to frames converter")
    parser.add_argument("--db-root", required=True, help="prjxray database root directory")
    parser.add_argument("--part", required=True, help="Xilinx part name")
    parser.add_argument("fasm_file", help="Input FASM file")
    parser.add_argument("frames_file", help="Output frames file")
    args = parser.parse_args()

    # Initialize prjxray database
    database = db.Database(args.db_root, args.part)
    _ = database.grid()  # force load tilegrid/tileconn/node_wires

    # Create FasmAssembler
    assembler = FasmAssembler(database)

    missing_features = []

    # Parse FASM file and add lines to assembler
    for line in fasm.parse_fasm_filename(args.fasm_file):
        assembler.add_fasm_line(line, missing_features)

    if missing_features:
        print(f"Warning: {len(missing_features)} missing features:", file=sys.stderr)
        for mf in missing_features[:10]:
            print(f"  {mf}", file=sys.stderr)

    # Get frames (sparse mode - only frames that have bits set)
    frames = assembler.get_frames(sparse=True)

    # Write output in xc7frames2bit format
    # Format: <frame_address> <word0>,<word1>,...,<word100>
    with open(args.frames_file, "w") as f:
        for frame_addr in sorted(frames.keys()):
            words = frames[frame_addr]
            # words is a list of 101 32-bit integers
            word_str = ",".join(f"{w:08x}" for w in words)
            f.write(f"{frame_addr:08x} {word_str}\n")

    print(f"Wrote {len(frames)} frames to {args.frames_file}")


if __name__ == "__main__":
    main()
