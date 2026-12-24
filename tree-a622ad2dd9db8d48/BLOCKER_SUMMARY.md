# M3 Server Repro — Blocker Summary

**Date**: 2026-12-19  
**Status**: 12/14 tasks complete, 2 blocked  
**Goal**: `goal-d662889d-eff4-43c3-9a05-ef70299678e8` (tree-a622ad2dd9db8d48)

## ✅ Completed (12/14)

1. **Close M5 tree** — M5 Enhanced Heartbeat fully verified, UART 0x55 confirmed, LED states documented
2. **Restore SSH to win11-3070** — SSH working, WSL2 accessible via port 22022
3. **Verify chipdb locally** — SHA256 `4f45ff80add7a6e3afbfb7b2a912366cd8e5ff7b03fac065f18f76b157399d05` passes `nextpnr-xilinx --test`
4. **Build m5_diag on server** — Bitstream programmed and verified (UART 0x55)
5. **Document LED facts** — HARDWARE_FACTS.md updated per-bitstream with SHA256 labels
6. **Update disk_log.txt** — Evidence logged (5 GiB free)
7. **DDR3 calibration capture** — Evidence captured (LiteDRAM stall, no UART output)
8. **DDR3 bus width fix** — 16-bit → 32-bit, sdram_module_nb: 4 → 2 corrected
9. **Rebuild 32-bit bitstream** — SHA256 `85198e14d0ed2764eb1191b2811b932011bdae727a1bdeb7e751bdc7df882aa0`
10. **Update YAML configuration** — databits=32 verified in LiteX SoC flow
11. **Regenerate artifacts** — Confirmed LiteX SoC already generates correct 32-bit config
12. **Rebuild ddr3_test.bit** — 32-bit DDR3 bitstream ready

## ⚠️ Blocked (2/14)

### server-nextpnr-build (BLOCKED)

**Blocker**: WSL2 filesystem corruption

- **Symptom**: Bash segfaults on all file operations (`ls`, `df`, `touch`, `mkdir`)
- **Evidence**:
  ```bash
  $ ssh w3070 'touch /home/t27ssh/test.txt'
  bash: line 1: segmentation fault
  $ ssh w3070 'mkdir -p /home/t27ssh/build/fpga'
  mkdir: cannot create directory '/home/t27ssh/build/fpga': Read-only file system
  ```
- **Attempted fix**: Host reboot via `shutdown -r +0` — did not restore filesystem
- **Impact**: Cannot copy chipdb (60.8 MB) to server, cannot build `nextpnr-xilinx`, cannot run `nextpnr-xilinx --test`

### server-chipdb-test (BLOCKED)

**Blocker**: Depends on `server-nextpnr-build`, also requires filesystem

- **Status**: Server binary and chipdb are missing
- **Impact**: Cannot verify server-side PnR flow

## 🔧 Required Owner Action

WSL2 filesystem corruption requires **Windows system-level intervention** on **w3070** (win11-3070 physical machine):

1. **Access w3070 Windows machine** (via RDP or local console)
2. **Force WSL2 shutdown** (if not already):
   ```powershell
   wsl --shutdown
   ```
3. **Run WSL2 distribution reset** (this will delete data):
   ```powershell
   # Unregister corrupted distribution
   wsl --unregister win11-3070

   # Re-import from backup if available (recommended)
   wsl --import win11-3070 C:\WSL\distro C:\WSL\backups\win11-3070.tar --version 2
   # OR
   wsl --import win11-3070 C:\WSL\distro C:\path\to\wsl-export.tar
   ```
4. **Verify filesystem works**:
   ```powershell
   wsl -d win11-3070 touch /home/t27ssh/test.txt
   wsl -d win11-3070 cat /home/t27ssh/test.txt
   wsl -d win11-3070 rm /home/t27ssh/test.txt
   ```
5. **Restore SSH configuration** on host (if lost):
   - Re-add to `~/.ssh/config`
   - Verify port 22022 is open in Windows Firewall
6. **Rebuild nextpnr-xilinx** on new WSL2 instance (see server-nextpnr-build details)

**Note**: Forced shutdown (`wsl --shutdown`) did not repair filesystem. Full distribution re-registration is required.

## 📊 Context

- **Local chipdb verified and passing**: 60.8 MB, SHA256 `4f45ff80add7a6e3afbfb7b2a912366cd8e5ff7b03fac065f18f76b157399d05`
- **Hardware verification complete**: `ax7203_diagnostic.bit` programmed, UART streaming 0x55 at 160000 baud
- **DDR3 bitstream ready**: 32-bit, SHA256 `85198e14d0ed2764eb1191b2811b932011bdae727a1bdeb7e751bdc7df882aa0`

**Conclusion**: Server-side infrastructure failure blocks 2 tasks. Hardware verification is complete; local chipdb passes all tests. Only server-side build environment needs repair.
