# AX7203 Hardware Smoke Checklist

**Board:** ALINX AX7203 (XC7A200TFBG484-2) on w3070 (`pangolin.reactotron.ru:22022`, `t27ssh`)  
**Cable:** Digilent HS2 / FT232H, serial `210512180081`  
**Run id / date:** ____________________    **Operator:** ____________________  
**Log file:** `evidence/hardware_smoke/smoke_<YYYYMMDD_HHMMSS>.log`

Each item: mark PASS / FAIL / N/A. Any FAIL in required items = smoke FAIL. Stop on first critical FAIL.

## 1 — Environment (script: scripts/hardware_smoke/smoke_env.sh)

| # | Check | Expected | Result | Evidence (sha/log line) |
|---|-------|----------|--------|-------------------------|
| 1.1 | `specs/fpga/constraints/ax7203.xdc` present | file exists | ☐ | sha256: __________ |
| 1.2 | AX7203 XDC uses LEDs B13/C13/D14/D15 (not R23/T23) | pins match | ☐ | |
| 1.3 | Local openFPGALoader on PATH | found | ☐ | `command -v openFPGALoader`: __________ |
| 1.4 | Local yosys, python3, ssh on PATH | found | ☐ | |
| 1.5 | w3070 reachable via SSH (`ssh -p 22022 t27ssh@pangolin.reactotron.ru`) | reachable, whoami=t27ssh | ☐ | |
| 1.6 | JTAG cable/FPGA detected on openFPGALoader host (`--detect`) | idcode / chain seen | ☐ | output: __________ |

## 2 — Program (script: scripts/hardware_smoke/smoke_program.sh)

| # | Check | Expected | Result | Evidence |
|---|-------|----------|--------|----------|
| 2.1 | AX7203-validated bitstream path provided | file exists | ☐ | sha256: __________ |
| 2.2 | Bitstream header begins `00 09` | valid .bit | ☐ | |
| 2.3 | Shipped Wukong-pin bitstream NOT used (unless `--allow-shipped-bitstream`) | rejected/allowed consciously | ☐ | |
| 2.4 | `--confirm` passed for live programming | confirm=1 | ☐ | |
| 2.5 | `openFPGALoader -c digilent_hs2 <bit>` exit 0 | SRAM loaded | ☐ | exit code: ____ |

## 3 — Verify (script: scripts/hardware_smoke/smoke_verify.sh)

| # | Check | Expected | Result | Evidence |
|---|-------|----------|--------|----------|
| 3.1 | JTAG idcode = XC7A200T (lab ref `0x3636093`) | matches | ☐ | idcode: __________ |
| 3.2 | `openFPGALoader --read-xadc` returns rails | temp/voltage present | ☐ | |
| 3.3 | Device configured (idcode OK + XADC OK) | configured | ☐ | |

## 4 — Rollback (only if step 2/3 failed) — script: smoke_rollback.sh

| # | Check | Expected | Result | Evidence |
|---|-------|----------|--------|----------|
| 4.1 | Known-good bitstream present | file exists | ☐ | sha256: __________ |
| 4.2 | SRAM reload exit 0 OR power-cycle performed | board cleared | ☐ | |

## Sign-off

Smoke result: ☐ PASS   ☐ FAIL  
Notes: ________________________________________________________  
Operator signature / date: ____________________

---

**Safety reminders**
- No flash writes (`openFPGALoader -f`) in this package — SRAM load only (volatile).
- SRAM clears on power-cycle; board returns to flash boot image.
- The shipped `bitstream/ternary_mac_demo_top_200t.bit` drives Wukong pins R23/T23, not AX7203 LEDs (B13/C13/D14/D15).
- Restore any repo artifact: `git show <tag>:<path>`; verify against `ARTIFACT_MANIFEST.txt` sha256.
