# T27OS Ladder Integration — Updated Status Report

**Generated:** 2026-12-16 00:35 UTC+7  
**Server:** `win11-3070` (WSL2, Debian 12) at `ssh -p 22022 t27ssh@pangolin.reactotron.ru`

---

## ✅ COMPLETED THIS SESSION

1. **9 GitHub issues created** in Trinity-S-AI-DNA/t27-lamb-labs:
   - #24: Sync: единый источник истины и ветки агентов (M0)
   - #25: Infra: сервер win11-3070 — установка инструментов (M3)
   - #26: M4: LiteDRAM 16 бит вместо 32 (M4)
   - #27: M3: clock_probe_r4t4.bit не существует (M3)
   - #28: Ledger: хронология обязательна в пайплайне (M0)
   - #29: Hardware: фото платы и маркировка (M3)
   - #30: Disk/Mac: ниже порога 10 ГБ (M0)
   - #31: Ladder: openrouter и ollama отказывают (M0)
   - #32: UI Kit: 1280 px не рендерится (M0)

2. **PR #23** open with T27F UI Kit specs (139 files, 87k lines)

3. **Server verification** complete:
   - build-essential: ✅ installed
   - cmake: ✅ installed (3.25.1)
   - python3-pip: ✅ installed (whl)
   - **Missing (need admin):** python3-dev, libboost-all-dev, libeigen3-dev
   - yosys source: ✅ present at `~/yosys/` (CMake configured, not built)
   - prjxray source: ✅ present at `~/prjxray/` (CMake configured, not built)
   - nextpnr: ❌ not installed (part of prjxray build)

---

## 🔒 CURRENT BLOCKERS (Priority Order)

| # | Blocker | Action Required | Owner |
|---|---------|----------------|-------|
| 1 | **Dev packages missing** | `sudo apt install python3-dev libboost-all-dev libeigen3-dev` | Server admin |
| 2 | **Toolchain build** | Build yosys/nextpnr-xilinx/prjxray in `~/tools` | Agent (after #1) |
| 3 | **Server worktrees** | Clone fresh repo, create agent worktrees | Agent (after #2) |
| 4 | **AGENTS.md conflict** | Manual merge of agent rules from PR branch | Owner/Agent |

---

## 📋 SERVER TOOLCHAIN STATUS (Measured)

```bash
# Verified on server:
which yosys nextpnr-xilinx          # → NOT FOUND
dpkg -l | grep build-essential       # → 12.9 ✅
dpkg -l | grep cmake                 # → 3.25.1 ✅
dpkg -l | grep python3-dev           # → NOT INSTALLED
dpkg -l | grep libboost-all-dev      # → NOT INSTALLED
dpkg -l | grep libeigen3-dev         # → NOT INSTALLED

# Source directories:
~/yosys/     → CMakeCache.txt exists, build/ configured, no binaries
~/prjxray/   → CMakeCache.txt exists, build/ empty, no binaries
```

---

## 🎯 NEXT ACTIONS

### For Server Admin (one command):
```bash
sudo apt install python3-dev libboost-all-dev libeigen3-dev
```

### For Agent (after admin):
1. **Build yosys:**
   ```bash
   cd ~/yosys/build && make -j$(nproc) && make install DESTDIR=~/tools
   ```

2. **Build prjxray (includes nextpnr-xilinx and bbasm):**
   ```bash
   cd ~/prjxray
   cmake -B build -DARCH=xilinx -DCMAKE_INSTALL_PREFIX=~/tools
   cmake --build build -j$(nproc)
   cmake --install build
   ```

3. **Verify chipdb:**
   ```bash
   ~/tools/bin/nextpnr-xilinx --chipdb ~/prjxray/database/xc7a200tfbg484-2.bin --test
   # Must exit 0
   ```

4. **Record SHA256 in ledger** for all built binaries and chipdb

5. **Create server worktrees:**
   ```bash
   git clone git@github.com:Trinity-S-AI-DNA/t27-lamb-labs.git ~/t27-main
   cd ~/t27-main
   git worktree add ~/agents/agent-sync -b agent/sync
   git worktree add ~/agents/agent-infra -b agent/infra
   # ... etc for each issue
   ```

---

## 📊 KEY METRICS (Honest)

| Component | Status | Evidence |
|-----------|--------|----------|
| Issues created | ✅ 9/9 | GitHub #24-32 |
| PR #23 (UI Kit) | ✅ Open | 139 files, 87k lines |
| Server access | ✅ Working | SSH tunnel OK |
| Admin packages | ✅ build-essential, cmake | dpkg verified |
| Dev packages | ❌ Missing 3 | python3-dev, boost, eigen |
| Toolchain build | ❌ Not started | Source present, CMake done |
| Server worktrees | ❌ Not started | Repo not cloned |
| M4 LiteDRAM 16-bit | ❌ Not started | Issue #26 created |
| M3 clock probe | ❌ Not started | Issue #27 created |

---

## 🔗 REFERENCES

- **PR #23:** https://github.com/Trinity-S-AI-DNA/t27-lamb-labs/pull/23
- **Issues #24-32:** https://github.com/Trinity-S-AI-DNA/t27-lamb-labs/issues
- **Working chipdb:** `~/prjxray/database/xc7a200tfbg484-2.bin` (SHA256: 4f45ff80...)
- **Server:** `ssh -p 22022 t27ssh@pangolin.reactotron.ru`
- **Ledger:** `/Users/playom/t27/ledger/chronology.jsonl`

---

**STATUS:** ISSUES CREATED → WAITING FOR ADMIN DEV PACKAGES  
**BLOCKER 1:** `sudo apt install python3-dev libboost-all-dev libeigen3-dev`  
**NEXT:** Admin installs → Agent builds toolchain → Worktrees → M3/M4 work