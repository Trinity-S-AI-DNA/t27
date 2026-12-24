#!/usr/bin/env bash
# scripts/fpga_open_all.sh — full open-source FPGA pipeline, no Vivado.
#
#   .t27 compile (t27c_lite.py)
#   -> yosys synth_xilinx (netlist JSON)
#   -> nextpnr PnR (routed JSON + FASM)
#   -> fasm2frames (frames)
#   -> xc7frames2bit (.bit)
#   -> evidence manifest (scripts/manifest.py) + artifact hashes
#
# Stages whose tooling is not yet installed are recorded as skipped evidence;
# the command still completes (exit 0) so CI reports the gap instead of
# hard-failing on an as-yet-unbuilt toolchain. Core stages (.t27, yosys,
# manifest) must succeed.
set -uo pipefail
cd "$(dirname "$0")/.."

STACK="${FPGA_STACK:-/tmp/fpga_open_all_$(date +%Y%m%d_%H%M%S)}"
TOP="${FPGA_TOP:-FpgaM5Simple}"
PART="${FPGA_PART:-xc7a200tfbg484-2}"
CHIPDB="${FPGA_CHIPDB:-build/fpga/openxc7/chipdb/xc7a200tfbg484-2.bin}"
DBROOT="${FPGA_DBROOT:-external/openXC7}"
NEXTPNR="${NEXTPNR:-/opt/homebrew/bin/nextpnr-xilinx}"
PRJXRAY="${PRJXRAY:-external/openXC7}"
XC7FRAMES2BIT="${XC7FRAMES2BIT:-$PRJXRAY/build/xc7frames2bit/xc7frames2bit}"
FASM2FRAMES="${FASM2FRAMES:-$PRJXRAY/utils/fasm2frames.py}"
YOSYS="${YOSYS:-yosys}"

mkdir -p "$STACK"
FAIL=0
note(){ echo "[fpga-open-all] $*"; }
evidence(){ printf '%s\n' "$2" > "$STACK/$1"; }

# ---------- Stage 1: .t27 compile -> Verilog ----------
note "[1/6] .t27 compile -> Verilog (t27c_lite.py)"
if ! python3 t27c_lite.py > "$STACK/t27c_lite.log" 2>&1; then
  note "FAIL: t27c_lite.py (see $STACK/t27c_lite.log)"; FAIL=1
fi

# ---------- Stage 2: yosys synth_xilinx -> netlist JSON ----------
note "[2/6] yosys synth_xilinx -> $STACK/$TOP.json"
if ! $YOSYS -p "read_verilog rtl/t27c_lite/${TOP}.v; synth_xilinx -family xc7 -top ${TOP}; write_json $STACK/$TOP.json; stat" > "$STACK/yosys_${TOP}.log" 2>&1; then
  note "FAIL: yosys synth_xilinx (see $STACK/yosys_${TOP}.log)"; FAIL=1
fi

# ---------- Stage 3: nextpnr PnR -> routed JSON + FASM ----------
note "[3/6] nextpnr PnR"
if [ -x "$NEXTPNR" ] && [ -f "$CHIPDB" ]; then
  if ! "$NEXTPNR" --chipdb "$CHIPDB" --json "$STACK/$TOP.json" --write "$STACK/${TOP}_routed.json" --fasm "$STACK/${TOP}.fasm" --top "$TOP" --seed 1 > "$STACK/nextpnr_${TOP}.log" 2>&1; then
    note "nextpnr PnR failed (see $STACK/nextpnr_${TOP}.log)"; FAIL=1
  fi
else
  note "SKIPPED: nextpnr-xilinx or chipdb not available"
  evidence nextpnr_SKIPPED.json '{"stage":"nextpnr","status":"skipped","reason":"nextpnr-xilinx or chipdb unavailable"}'
fi

# ---------- Stage 4: fasm -> frames ----------
note "[4/6] fasm -> frames"
if [ -s "$STACK/${TOP}.fasm" ]; then
  if ! PYTHONPATH="$PRJXRAY" python3 "$FASM2FRAMES" --db_root "$DBROOT" --part "$PART" "$STACK/${TOP}.fasm" "$STACK/${TOP}.frames" > "$STACK/fasm2frames_${TOP}.log" 2>&1; then
    note "fasm2frames failed (see $STACK/fasm2frames_${TOP}.log)"; : > "$STACK/${TOP}.frames"; FAIL=1
  fi
else
  note "SKIPPED: no FASM produced"; : > "$STACK/${TOP}.frames"
  evidence fasm2frames_SKIPPED.json '{"stage":"fasm2frames","status":"skipped","reason":"no FASM input"}'
fi

# ---------- Stage 5: frames -> bitstream ----------
note "[5/6] frames -> bitstream"
if [ -s "$STACK/${TOP}.frames" ] && [ -x "$XC7FRAMES2BIT" ]; then
  if ! "$XC7FRAMES2BIT" "$STACK/${TOP}.frames" "$STACK/${TOP}.bit" > "$STACK/xc7frames2bit_${TOP}.log" 2>&1; then
    note "xc7frames2bit failed (see $STACK/xc7frames2bit_${TOP}.log)"; FAIL=1
  fi
else
  note "SKIPPED: no frames or xc7frames2bit unavailable"
  evidence bitstream_SKIPPED.json '{"stage":"xc7frames2bit","status":"skipped","reason":"xc7frames2bit unavailable or no frames"}'
fi

# ---------- Stage 6: evidence manifest + artifact hashes ----------
note "[6/6] evidence manifest + artifact hashes"
if ! python3 scripts/manifest.py > "$STACK/manifest_run.log" 2>&1; then
  note "FAIL: scripts/manifest.py (see $STACK/manifest_run.log)"; FAIL=1
fi
{
  echo "# fpga-open-all artifact hashes (top=$TOP, part=$PART, stack=$STACK)"
  for f in "$STACK"/*; do [ -f "$f" ] && sha256sum "$f"; done
} > "$STACK/artifact_hashes.txt"

note "done (FAIL=$FAIL)"
exit "$FAIL"
