#!/usr/bin/env python3
"""
M5 Diagnostic Bitstream Build Script
Dependencies: yosys, nextpnr-xilinx, fasm2frames, xc7frames2bit
"""

import argparse
import subprocess
import sys
import os

def run_command(cmd, cwd=None):
    """Run command and return result"""
    print(f"Running: {cmd}")
    try:
        result = subprocess.run(cmd, shell=True, cwd=cwd,
                              capture_output=True, text=True, check=True)
        return result.stdout
    except subprocess.CalledProcessError as e:
        print(f"Command failed with return code {e.returncode}")
        print(f"STDOUT: {e.stdout}")
        print(f"STDERR: {e.stderr}")
        sys.exit(1)
    except Exception as e:
        print(f"Exception running command: {e}")
        sys.exit(1)

def main():
    parser = argparse.ArgumentParser(description="Build M5 diagnostic bitstream")
    parser.add_argument("--source", required=True, help="Source Verilog file")
    parser.add_argument("--xdc", required=True, help="XDC constraints file")
    parser.add_argument("--device", required=True, help="FPGA device")
    parser.add_argument("--chipdb", required=True, help="Chip database file")
    parser.add_argument("--output", required=True, help="Output bitstream file")

    args = parser.parse_args()

    print(f"Building {args.output} from {args.source}")
    print(f"Device: {args.device}")

    # Environment for openxc7 tools
    openxc7_root = os.path.dirname(os.path.dirname(args.chipdb))
    prjxray_db = "/Users/playom/prjxray-db/artix7"  # Fixed: actual prjxray-db location

    # Step 1: Synthesis with yosys
    yosys_cmd = (
        f"yosys -p \""
        f"read_verilog -sv {args.source}; "
        f"hierarchy -top m5_diag; "
        f"synth_xilinx -top m5_diag; "
        f"write_json design.json\""
    )
    run_command(yosys_cmd)

    # Step 2: Place & Route with nextpnr-xilinx
    nextpnr_cmd = (
        f"nextpnr-xilinx "
        f"--chipdb {args.chipdb} "
        f"--json design.json "
        f"--write placed.json "
        f"--fasm design.fasm "
        f"--xdc {args.xdc} "
        f"--seed 12345"
    )
    run_command(nextpnr_cmd)

    # Step 3: Generate frames with fasm2frames (using PYTHONPATH like M3)
    # NOTE: Do NOT redirect stderr here - fasm2frames writes warnings to stderr
    fasm2frames_cmd = (
        f"PYTHONPATH={openxc7_root}/prjxray-src "
        f"/opt/homebrew/bin/python3 "
        f"{openxc7_root}/prjxray-src/utils/fasm2frames.py "
        f"--db-root {prjxray_db} "
        f"--part xc7a200tfbg484-2 "
        f"design.fasm > design_frames.txt"
    )
    run_command(fasm2frames_cmd)

    # Step 4: Convert frames to bitstream with xc7frames2bit
    part_yaml = os.path.join(prjxray_db, "xc7a200tfbg484-2", "part.yaml")
    xc7frames2bit_cmd = (
        f"xc7frames2bit "
        f"--part_file {part_yaml} "
        f"--part_name xc7a200tfbg484-2 "
        f"--frm_file design_frames.txt "
        f"--output_file {args.output}"
    )
    run_command(xc7frames2bit_cmd)

    print(f"Success! Bitstream saved to {args.output}")

    # Verify output exists
    if not os.path.exists(args.output):
        print(f"ERROR: Output file {args.output} not found!")
        sys.exit(1)

if __name__ == "__main__":
    main()