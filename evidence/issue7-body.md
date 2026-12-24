## Disk/Mac: ниже порога 10 ГБ

**Core task:** Move builds to server, cleanup Mac, enforce disk monitoring.

### Current state
- Mac: 5.4 GB free (below 10 GB threshold)
- Server: 750 GB free

### Actions required
1. **Move all build artifacts to server**:
   - FPGA builds (bitstreams, chipdbs, .bba, .fasm, .frames)
   - Synthesis outputs
   - Large intermediate files

2. **Mac cleanup** (only ~/t27):
   - Remove `.bba`, `.frames`, `.fasm` after use
   - Keep only current chipdb (60.8 MB) and current bitstream
   - Delete old bitstreams (except `ddr3_test.bit`)
   - Clear `~/Library/Caches/` related to builds (owner action)

3. **Disk monitoring**:
   - Add `df -h` check before every build (pre-commit / CI)
   - Log to `evidence/disk_log.txt`: `echo "$(date '+%F %T') free=${free}GB" >> evidence/disk_log.txt`
   - Alert if < 10 GB

4. **Server workflow**:
   - Clone repo to `~/t27-main` on server
   - Run heavy builds there
   - Sync only evidence/artifacts back

### Acceptance criteria
- Mac free space > 10 GB
- All heavy builds run on server
- `evidence/disk_log.txt` updated per round
- Pre-build disk check enforced

**Milestone:** M0 — Lab foundation