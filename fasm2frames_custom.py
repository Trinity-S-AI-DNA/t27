#!/usr/bin/env python3
"""
Custom fasm2frames replacement - converts nextpnr FASM output to frames
format for xc7frames2bit consumption.
Uses prjxray Python library.
"""
import sys
import os

def main():
    if len(sys.argv) < 5:
        print("Usage: fasm2frames_custom.py --part <part> --db-root <db_root> <fasm_file> <frames_file>")
        return 1

    part = None
    db_root = None
    fasm_file = None
    frames_file = None

    args = sys.argv[1:]
    i = 0
    while i < len(args):
        if args[i] == "--part" and i + 1 < len(args):
            part = args[i + 1]
            i += 2
        elif args[i] == "--db-root" and i + 1 < len(args):
            db_root = args[i + 1]
            i += 2
        elif fasm_file is None:
            fasm_file = args[i]
            i += 1
        elif frames_file is None:
            frames_file = args[i]
            i += 1
        else:
            i += 1

    if not all([part, db_root, fasm_file, frames_file]):
        print("Missing required arguments", file=sys.stderr)
        return 1

    print(f"part={part} db_root={db_root} fasm={fasm_file} frames={frames_file}")

    from prjxray import fasm_assembler, db

    database = db.Database(db_root=db_root, part=part)
    assembler = fasm_assembler.FasmAssembler(database)

    missing_features = []
    assembler.parse_fasm_filename(fasm_file, extra_features=[])

    frames = assembler.get_frames(sparse=False)

    with open(frames_file, 'w') as f:
        for frame_addr, frame_data in frames.items():
            f.write(f"{frame_addr:08x} {' '.join(f'{w:08x}' for w in frame_data)}\n")

    print(f"Wrote {len(frames)} frames to {frames_file}")
    return 0

if __name__ == '__main__':
    sys.exit(main())
