# Server Toolchain Status - 2026-12-16

## Summary
- **Server:** win11-3070 / WSL2 Debian 12 (bookworm)
- **User:** t27ssh (NOT admin, sudo only for apt install)
- **Disk:** 1007G total, 743G free (23% used)
- **cmake, build-essential, python3-pip:** ✅ INSTALLED

## Source Code Status

### yosys
- **Location:** `~/yosys/`
- **Status:** Source cloned, CMake configured in `~/yosys/build/` (empty build dir)
- **Action needed:** Install dev packages → `cd ~/yosys/build && make -j$(nproc) && make install DESTDIR=~/tools`

### prjxray
- **Location:** `~/prjxray/`
- **Status:** Source cloned, CMake configured in `~/prjxray/build/` and `~/prjxray/build_xc7frames2bit/` (both empty)
- **Database:** Raw database present at `~/prjxray/database/artix7/xc7a200tfbg484-2/` (part.json, package_pins.csv, part.yaml)
- **Missing:** Compiled `.bin` chipdb (needs bbaexport.py + bbasm)
- **Action needed:** Install dev packages → build tools → generate chipdb

### nextpnr-xilinx
- **Location:** ❌ NOT CLONED
- **Repo:** https://github.com/openXC7/nextpnr-xilinx
- **Build config:** `-DARCH=xilinx -DPRJXRAY_DB=~/prjxray/database -DCMAKE_INSTALL_PREFIX=~/tools`
- **Action needed:** Clone → configure → build → install

## Dev Packages Status

| Package | Status | Needed For |
|---------|--------|------------|
| python3-dev | ❌ MISSING | yosys, nextpnr, prjxray Python bindings |
| libboost-all-dev | ❌ MISSING | nextpnr-xilinx |
| libeigen3-dev | ❌ MISSING | nextpnr-xilinx |
| qtbase5-dev | ❌ MISSING | nextpnr-xilinx GUI |
| bison | ❌ MISSING | yosys parser |
| flex | ❌ MISSING | yosys lexer |
| libreadline-dev | ❌ MISSING | yosys shell |
| libffi-dev | ❌ MISSING | yosys FFI |
| tcl-dev | ❌ MISSING | yosys TCL |
| zlib1g-dev | ❌ MISSING | yosys compression |
| pkg-config | ❌ MISSING | Build config |
| python3-venv | ❌ MISSING | Python virtual envs |
| python3-yaml | ❌ MISSING | prjxray, nextpnr config |

**All 13 packages available in Debian Bookworm main repo.**

## Admin Install Command (Single Command)

```bash
sudo apt install -y \
  python3-dev libboost-all-dev libeigen3-dev \
  bison flex libreadline-dev libffi-dev tcl-dev zlib1g-dev pkg-config \
  python3-venv python3-yaml \
  qtbase5-dev
```

## Build Plan (After Admin Install)

### 1. Build yosys
```bash
cd ~/yosys/build
make -j$(nproc)
make install DESTDIR=~/tools
export PATH=~/tools/usr/local/bin:$PATH
```

### 2. Build prjxray tools
```bash
cd ~/prjxray
cmake -B build -DCMAKE_INSTALL_PREFIX=~/tools
cmake --build build -j$(nproc)
cmake --install build

# Also build xc7frames2bit specifically
cmake -B build_xc7frames2bit -DCMAKE_INSTALL_PREFIX=~/tools
cmake --build build_xc7frames2bit -j$(nproc)
cmake --install build_xc7frames2bit
```

### 3. Generate chipdb (.bin)
```bash
cd ~/prjxray
# Use bbaexport.py to generate .bba from raw database
python3 utils/bbaexport.py --db-root database/artix7 --part xc7a200tfbg484-2 --out chipdb.bba

# Use bbasm to compile .bba to .bin
~/tools/bin/bbasm chipdb.bba chipdb.bin

# Verify
~/tools/bin/chipdb --test chipdb.bin
```

### 4. Build nextpnr-xilinx
```bash
git clone https://github.com/openXC7/nextpnr-xilinx ~/nextpnr-xilinx
cd ~/nextpnr-xilinx
cmake -B build \
  -DARCH=xilinx \
  -DPRJXRAY_DB=~/prjxray/database \
  -DCMAKE_INSTALL_PREFIX=~/tools
cmake --build build -j$(nproc)
cmake --install build
```

### 5. Test chipdb with nextpnr-xilinx
```bash
~/tools/bin/nextpnr-xilinx --chipdb ~/prjxray/chipdb.bin --test
# Expected: exit 0
```

## Verification Commands

```bash
# Verify all packages installed
dpkg -l | grep -E "python3-dev|libboost-all-dev|libeigen3-dev|bison|flex|libreadline-dev|libffi-dev|tcl-dev|zlib1g-dev|pkg-config|python3-venv|python3-yaml|qtbase5-dev" | grep ^ii

# Verify yosys
~/tools/usr/local/bin/yosys -V

# Verify prjxray tools
~/tools/bin/bbasm --version
~/tools/bin/fasm2frames --version
~/tools/bin/xc7frames2bit --version

# Verify nextpnr-xilinx
~/tools/bin/nextpnr-xilinx --version

# Test chipdb
~/tools/bin/nextpnr-xilinx --chipdb ~/prjxray/chipdb.bin --test
```

## Current Blocker
**Admin package install** - all 13 packages need to be installed via sudo apt. User is not admin.

## Parallel Work (Not Blocked)
- M4 LiteDRAM 16-bit (issue #26) - can start on Mac immediately
- AGENTS.md conflict resolution - local work
- PR #23 split planning - local work
- Disk cleanup on Mac (issue #30)