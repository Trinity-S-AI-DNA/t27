#!/bin/bash
# Build diagnostic bitstream for ALINX AX7203 using Docker toolchain
# Target: xc7a200tfbg484-2
# Uses: Dockerfile.fpga.m5 (openXC7 commit 8c7602eae)

set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
BUILD_DIR="${PROJECT_ROOT}/build/fpga/m5_diagnostic"

echo "=== M5 Diagnostic Bitstream Build ==="
echo "Project root: ${PROJECT_ROOT}"
echo "Build dir: ${BUILD_DIR}"

mkdir -p "${BUILD_DIR}"

# Copy source files to build directory
cp "${SCRIPT_DIR}/ax7203_diagnostic.v" "${BUILD_DIR}/"
cp "${PROJECT_ROOT}/specs/fpga/constraints/ax7203_corrected.xdc" "${BUILD_DIR}/ax7203_diagnostic.xdc"

# Yosys synthesis script
cat > "${BUILD_DIR}/synth.ys" << 'EOF'
read_verilog ax7203_diagnostic.v
hierarchy -top ax7203_diagnostic
proc; opt; memory; opt
techmap; opt
dfflibmap -liberty /usr/local/share/yosys/xilinx/cells_sim.v
abc -liberty /usr/local/share/yosys/xilinx/cells_sim.v
clean
write_json ax7203_diagnostic.json
write_verilog ax7203_diagnostic_synth.v
EOF

# nextpnr-xilinx place & route script
cat > "${BUILD_DIR}/pnr.sh" << 'EOF'
#!/bin/bash
set -euo pipefail

# Device parameters for Artix-7 XC7A200TFBG484-2
DEVICE="xc7a200tfbg484-2"
PACKAGE="fgb484"
SPEED="-2"

# XDC constraints file
XDC="ax7203_diagnostic.xdc"

# Run nextpnr-xilinx
nextpnr-xilinx \
    --chip-db /prjxray-db/xc7a200t/${DEVICE}/chipdb.bin \
    --xdc ${XDC} \
    --json ax7203_diagnostic.json \
    --fasm ax7203_diagnostic.fasm \
    --package ${PACKAGE} \
    --speed ${SPEED} \
    --top ax7203_diagnostic \
    --log nextpnr.log

# Check result
if [ $? -eq 0 ]; then
    echo "PnR SUCCESS"
else
    echo "PnR FAILED"
    cat nextpnr.log
    exit 1
fi
EOF

chmod +x "${BUILD_DIR}/pnr.sh"

# Bitstream generation script
cat > "${BUILD_DIR}/bitstream.sh" << 'EOF'
#!/bin/bash
set -euo pipefail

# Convert FASM to frames
python3 /usr/local/bin/fasm2frames.py \
    --part xc7a200tfbg484-2 \
    --db-root /prjxray-db/xc7a200t/xc7a200tfbg484-2 \
    ax7203_diagnostic.fasm > ax7203_diagnostic.frames

# Convert frames to bitstream
/usr/local/bin/xc7frames2bit \
    --part xc7a200tfbg484-2 \
    --db-root /prjxray-db/xc7a200t/xc7a200tfbg484-2 \
    --frm ax7203_diagnostic.frames \
    --output ax7203_diagnostic.bit

# Verify bitstream
if [ -f ax7203_diagnostic.bit ]; then
    echo "Bitstream generated: ax7203_diagnostic.bit"
    ls -la ax7203_diagnostic.bit
    sha256sum ax7203_diagnostic.bit
else
    echo "Bitstream generation FAILED"
    exit 1
fi
EOF

chmod +x "${BUILD_DIR}/bitstream.sh"

# Docker build script
cat > "${BUILD_DIR}/build_in_docker.sh" << 'EOF'
#!/bin/bash
# Build the Docker image and run the full flow inside it

set -euo pipefail

PROJECT_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
BUILD_DIR="${PROJECT_ROOT}/build/fpga/m5_diagnostic"

echo "Building Docker image..."
docker build -f "${PROJECT_ROOT}/Dockerfile.fpga.m5" -t fpga-m5-toolchain "${PROJECT_ROOT}"

echo "Running synthesis and PnR in Docker..."
docker run --rm -v "${BUILD_DIR}:/workspace" -w /workspace fpga-m5-toolchain bash -c "
    set -euo pipefail
    echo '=== Yosys Synthesis ==='
    yosys -p 'read_verilog ax7203_diagnostic.v; hierarchy -top ax7203_diagnostic; proc; opt; memory; opt; techmap; opt; dfflibmap -liberty /usr/local/share/yosys/xilinx/cells_sim.v; abc -liberty /usr/local/share/yosys/xilinx/cells_sim.v; clean; write_json ax7203_diagnostic.json; write_verilog ax7203_diagnostic_synth.v'
    
    echo '=== nextpnr-xilinx Place & Route ==='
    nextpnr-xilinx \
        --chip-db /prjxray-db/xc7a200t/xc7a200tfbg484-2/chipdb.bin \
        --xdc ax7203_diagnostic.xdc \
        --json ax7203_diagnostic.json \
        --fasm ax7203_diagnostic.fasm \
        --package fgb484 \
        --speed -2 \
        --top ax7203_diagnostic \
        --log nextpnr.log
    
    echo '=== Bitstream Generation ==='
    python3 /usr/local/bin/fasm2frames.py \
        --part xc7a200tfbg484-2 \
        --db-root /prjxray-db/xc7a200t/xc7a200tfbg484-2 \
        ax7203_diagnostic.fasm > ax7203_diagnostic.frames
    
    /usr/local/bin/xc7frames2bit \
        --part xc7a200tfbg484-2 \
        --db-root /prjxray-db/xc7a200t/xc7a200tfbg484-2 \
        --frm ax7203_diagnostic.frames \
        --output ax7203_diagnostic.bit
    
    echo '=== Result ==='
    ls -la ax7203_diagnostic.bit
    sha256sum ax7203_diagnostic.bit
"

# Copy bitstream to evidence directory
EVIDENCE_DIR="${PROJECT_ROOT}/evidence/bitstreams"
mkdir -p "${EVIDENCE_DIR}"
cp "${BUILD_DIR}/ax7203_diagnostic.bit" "${EVIDENCE_DIR}/ax7203_diagnostic_$(date +%Y%m%d_%H%M%S).bit"
echo "Bitstream copied to ${EVIDENCE_DIR}/"
EOF

chmod +x "${BUILD_DIR}/build_in_docker.sh"

echo "Build scripts created in ${BUILD_DIR}/"
echo ""
echo "To build:"
echo "  cd ${BUILD_DIR}"
echo "  ./build_in_docker.sh"
echo ""
echo "Bitstream will be saved to: ${PROJECT_ROOT}/evidence/bitstreams/"