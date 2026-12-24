#!/bin/bash
# Build diagnostic bitstream for ALINX AX7203 on fornex (VPS)
# Syncs source to VPS, builds, returns bitstream
# Uses openXC7 toolchain with preinstalled dependencies

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}" && pwd)"
BUILD_DIR="${PROJECT_ROOT}/build/fpga/m5_diagnostic"
EVIDENCE_DIR="${PROJECT_ROOT}/evidence"
REMOTE_USER="dmitrii_vasilev"
REMOTE_HOST="fornex"
REMOTE_DIR="~/t27-build-temp"
REMOTE_TOOLCHAIN="/home/dmitrii_vasilev/openxc7-toolchain"

echo "=== M5 Diagnostic Bitstream Build via fornex VPS ==="
echo "Project root: ${PROJECT_ROOT}"
echo "Build dir: ${BUILD_DIR}"
echo "Remote: ${REMOTE_USER}@${REMOTE_HOST}:${REMOTE_DIR}"
echo "VPS toolchain: ${REMOTE_TOOLCHAIN}"

# Clean local build directory
rm -rf "${BUILD_DIR}"
mkdir -p "${BUILD_DIR}"

# Copy source files to build directory
cp "${SCRIPT_DIR}/specs/fpga/diagnostic/ax7203_diagnostic.v" "${BUILD_DIR}/"
cp "${PROJECT_ROOT}/specs/fpga/constraints/ax7203_corrected.xdc" "${BUILD_DIR}/ax7203_diagnostic.xdc"

# Create build script on VPS
cat > "${BUILD_DIR}/build_vps.sh" << 'EOF'
#!/bin/bash
# Build on fornex VPS
set -euo pipefail

BUILD_DIR="/home/dmitrii_vasilev/t27-build-temp"
cd "${BUILD_DIR}"

echo "=== BUILDING on fornex VPS ==="
echo "VPS GLIBC: $(ldd --version | head -1)"

# Activate venv and try to work around GLIBC issues
source /home/dmitrii_vasilev/openxc7-toolchain/export.sh

# Try running the tools from the venv
export LD_LIBRARY_PATH="/usr/lib/x86_64-linux-gnu:/lib/x86_64-linux-gnu"
export PATH="/home/dmitrii_vasilev/openxc7-toolchain/venv/bin:${PATH}"

echo "=== Testing tools ==="
python3 --version
/home/dmitrii_vasilev/openxc7-toolchain/venv/bin/python3 --version 2>&1 || echo "venv python3 not found"

# Yosys synthesis script
cat > "synth.ys" << 'FASM_SCRIPT'
read_verilog ax7203_diagnostic.v
hierarchy -top ax7203_diagnostic
proc; opt; memory; opt
techmap; opt
dfflibmap -liberty /home/dmitrii_vasilev/openxc7-toolchain/share/yosys/xilinx/cells_sim.v
abc -liberty /home/dmitrii_vasilev/openxc7-toolchain/share/yosys/xilinx/cells_sim.v
clean
write_json ax7203_diagnostic.json
write_verilog ax7203_diagnostic_synth.v
FASM_SCRIPT

# Yosys command with fallback
echo "=== Yosys Synthesis ==="
if /home/dmitrii_vasilev/openxc7-toolchain/bin/yosys -l synth.log -p "include synth.ys"; then
    echo "Yosys SUCCESS"
else
    echo "Yosys FAILED, trying with python3..."
    python3 /home/dmitrii_vasilev/openxc7-toolchain/bin/yosys -l synth.log -p "include synth.ys" || {
        echo "Yosys FAILED completely. Check synth.log:"
        cat synth.log
        exit 1
    }
fi

# nextpnr-xilinx script
cat > "pnr.sh" << 'PNR_SCRIPT'
#!/bin/bash
set -euo pipefail

# Device parameters for Artix-7 XC7A200TFBG484-2
DEVICE="xc7a200tfbg484-2"
PACKAGE="fgb484"
SPEED="-2"

# XDC constraints file
XDC="ax7203_diagnostic.xdc"

# Run nextpnr-xilinx with DB paths
/home/dmitrii_vasilev/openxc7-toolchain/bin/nextpnr-xilinx \
    --chip-db /home/dmitrii_vasilev/openxc7-toolchain/share/nextpnr/prjxray-db/artix7/${DEVICE} \
    --xdc ${XDC} \
    --json ax7203_diagnostic.json \
    --fasm ax7203_diagnostic.fasm \
    --package ${PACKAGE} \
    --speed ${SPEED} \
    --top ax7203_diagnostic \
    --log nextpnr.log || {
    echo "nextpnr FAILED. DB path may be wrong. Trying direct..."
    /home/dmitrii_vasilev/openxc7-toolchain/bin/nextpnr-xilinx \
        --chip-db /home/dmitrii_vasilev/openxc7-toolchain/share/nextpnr/prjxray-db/artix7/xc7a200tfbg484-2 \
        --xdc ${XDC} \
        --json ax7203_diagnostic.json \
        --fasm ax7203_diagnostic.fasm \
        --package ${PACKAGE} \
        --speed ${SPEED} \
        --top ax7203_diagnostic \
        --log nextpnr.log
}

PNR_SCRIPT

chmod +x pnr.sh

# PnR
echo "=== nextpnr-xilinx Place & Route ==="
./pnr.sh || {
    echo "PnR FAILED. Check nextpnr.log:"
    tail -20 nextpnr.log
    exit 1
}

# Bitstream generation
echo "=== Bitstream Generation ==="
python3 /home/dmitrii_vasilev/openxc7-toolchain/bin/fasm2frames.py \
    --part xc7a200tfbg484-2 \
    --db-root /home/dmitrii_vasilev/openxc7-toolchain/share/nextpnr/prjxray-db/artix7/xc7a200tfbg484-2 \
    ax7203_diagnostic.fasm > ax7203_diagnostic.frames

/home/dmitrii_vasilev/openxc7-toolchain/bin/xc7frames2bit \
    --part xc7a200tfbg484-2 \
    --db-root /home/dmitrii_vasilev/openxc7-toolchain/share/nextpnr/prjxray-db/artix7/xc7a200tfbg484-2 \
    --frm ax7203_diagnostic.frames \
    --output ax7203_diagnostic.bit

# Verify bitstream
if [ -f ax7203_diagnostic.bit ]; then
    echo "Bitstream SUCCESS: ax7203_diagnostic.bit"
    ls -la ax7203_diagnostic.bit
    sha256sum ax7203_diagnostic.bit
else
    echo "Bitstream FAILED"
    exit 1
fi

echo "=== BUILD COMPLETE ==="
EOF

chmod +x "${BUILD_DIR}/build_vps.sh"

# Sync to VPS
echo "=== Syncing to fornex ==="
rsync -avz -e "ssh -o BatchMode=yes" "${BUILD_DIR}/" "${REMOTE_USER}@${REMOTE_HOST}:${REMOTE_DIR}/"

# Build on VPS
echo "=== Building on fornex ==="
ssh -o BatchMode=yes "${REMOTE_USER}@${REMOTE_HOST}" "cd ${REMOTE_DIR} && ./build_vps.sh"

# Pull back artifacts
echo "=== Pulling results ==="
mkdir -p "${BUILD_DIR}"
rsync -avz -e "ssh -o BatchMode=yes" "${REMOTE_USER}@${REMOTE_HOST}:${REMOTE_DIR}/" "${BUILD_DIR}/" || {
    echo "Rsync failed, trying critical files only..."
    scp -o BatchMode=yes "${REMOTE_USER}@${REMOTE_HOST}:${REMOTE_DIR}/ax7203_diagnostic.bit" "${BUILD_DIR}/" || {
        echo "Bitstream copy failed. Check VPS build log."
        exit 1
    }
}

# Copy evidence
cp "${BUILD_DIR}/ax7203_diagnostic.bit" "${EVIDENCE_DIR}/ax7203_diagnostic_$(date +%Y%m%d_%H%M%S)_vps.bit"
cp "${BUILD_DIR}"/*.log "${EVIDENCE_DIR}/" 2>/dev/null || true

echo "=== FINAL RESULT ==="
ls -la "${BUILD_DIR}/ax7203_diagnostic.bit"
sha256sum "${BUILD_DIR}/ax7203_diagnostic.bit"

echo "Bitstream saved to: ${EVIDENCE_DIR}/ax7203_diagnostic_$(date +%Y%m%d_%H%M%S)_vps.bit"