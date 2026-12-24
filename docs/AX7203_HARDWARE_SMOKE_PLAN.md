# AX7203 Hardware Smoke Test Plan

**Target board:** ALINX AX7203 — Artix-7 XC7A200TFBG484-2, FBG484  
**Board host:** w3070 — `pangolin.reactotron.ru:22022`, user `t27ssh` (WSL2 Linux)  
**JTAG cable:** Digilent HS2 / FT232H, serial `210512180081`  
**Package:** `docs/AX7203_HARDWARE_SMOKE_PLAN.md` + `scripts/hardware_smoke/*`  
**Status:** prepared — executable when the board becomes available (dry-run by default)

---

## Context / constraints (honest boundary)

- The AX7203 XDC (`specs/fpga/constraints/ax7203.xdc`) exists with correct AX7203 pins:
  user LEDs B13/C13/D14/D15 (active low), 50 MHz clock E3, UART R11/P11, buttons E4/D4/C4/B4,
  switches V17/W17/U18/U17. All LVCMOS33.
- The **shipped bitstream** `bitstream/ternary_mac_demo_top_200t.bit` drives Wukong pins
  R23/T23 — NOT AX7203 LEDs. It must **not** be used for AX7203 LED verification.
- No AX7203-validated `.bit` exists yet. Vivado bitstream generation is blocked by Xilinx
  entitlement (see docs/BOARD_SIDE_BOUNDARY.md, EXECUTE_NOW.md). Programming therefore
  depends on a `.bit` from Vivado or a verified nextpnr-xilinx/fasm2frames flow.
- openFPGALoader supports the Digilent HS2 / FT232H cable and can program the board
  without Vivado — but only once a `.bit` and the cable are both present.
- w3070 is reachable via SSH but is WSL2 with no USB JTAG passthrough and no
  openFPGALoader installed, so JTAG access requires the cable on the machine running
  openFPGALoader (currently evidenced on macOS busdev 0:4; cable not presently attached).

## Smoke objectives

1. **Reachability** — confirm w3070/AX7203 host is reachable over SSH.
2. **Environment readiness** — confirm openFPGALoader/yosys/ssh present locally; AX7203 XDC,
   bitstream, plan, rollback docs present; JTAG cable/FPGA detectable.
3. **Safe SRAM programming** — load an AX7203-validated bitstream into SRAM (volatile,
   no flash write) behind an explicit `--confirm` gate; never program the shipped
   Wukong-pin bitstream for LED verification.
4. **Post-configuration health** — confirm JTAG idcode (XC7A200T), device configured
   (done proxy via idcode + XADC read), XADC nominal.
5. **Rollback safety** — ability to reload a known-good SRAM image or clear the board by
   power-cycle (SRAM volatile), and to restore any repo artifact via git/manifest.

## Test sequence (ordered)

| # | Step | Script | Gate |
|---|------|--------|------|
| 1 | Preflight environment check (artifacts, local + remote toolchain, host reachability, cable detect) | `scripts/hardware_smoke/smoke_env.sh` | ENV-ARTIFACT / ENV-TOOL / ENV-HOST / ENV-REMOTE-TOOL / ENV-REMOTE-JTAG / ENV-JTAG |
| 2 | SRAM program — bitstream presence + header + wrong-pin rejection | `scripts/hardware_smoke/smoke_program.sh` | PROG-BITSTREAM / PROG-HEADER / PROG-SHIPPED / PROG-EXECUTE |
| 3 | Post-program verify — JTAG idcode, XADC/done, configured proxy | `scripts/hardware_smoke/smoke_verify.sh` | VERIFY-IDCODE / VERIFY-XADC / VERIFY-CONFIGURED |
| 4 | (on failure) Rollback — reload known-good SRAM image / power-cycle to clear | `scripts/hardware_smoke/smoke_rollback.sh` | ROLLBACK-BITSTREAM / ROLLBACK-EXECUTE |

Run all: `bash scripts/hardware_smoke/smoke_run.sh` (dry-run, no board contact).  
Live: `bash scripts/hardware_smoke/smoke_run.sh --bitstream <ax7203-validated.bit> --confirm`.

## Expected outputs (per step)

**Step 1 — smoke_env.sh**
- Artifact rows: sha256 of ax7203.xdc, shipped bitstream, plan, boundary, rollback docs.
- Local tools: openFPGALoader, yosys, python3, ssh on PATH.
- `ssh -p 22022 t27ssh@pangolin.reactotron.ru 'echo reachable'` → reachable, whoami=t27ssh.
- Remote: openFPGALoader/yosys/lsusb reported (expected NOT installed on WSL2 w3070).
- Cable detect: openFPGALoader `--detect` output showing JTAG chain / idcode; if no cable, FAIL.

**Step 2 — smoke_program.sh**
- Bitstream sha256 logged; header begins `00 09` (Xilinx length word).
- Shipped bitstream rejected unless `--allow-shipped-bitstream`.
- `openFPGALoader -c digilent_hs2 <bit>` exit 0 (SRAM loaded). Dry-run prints the command, no device contact.

**Step 3 — smoke_verify.sh**
- `openFPGALoader -c digilent_hs2 --detect` contains XC7A200T idcode (lab ref `0x3636093`).
- `--read-xadc` returns temp/voltage rails (device alive & configured).
- Configured proxy = idcode OK + XADC OK.

**Step 4 — smoke_rollback.sh**
- Known-good bitstream sha256 logged; `openFPGALoader -c digilent_hs2 <bit>` exit 0.
- SRAM volatile: power-cycle clears configuration to flash boot image.

## Pass/fail criteria (per step)

| Step | PASS | FAIL |
|------|------|------|
| 1 env | Every required artifact present; local tools on PATH; board host reachable via SSH; JTAG cable/FPGA detected on the machine running openFPGALoader | Any artifact/tool missing; host unreachable; no cable/FPGA seen |
| 2 program | Bitstream present & header-valid; not the shipped Wukong-pin bitstream (or explicitly allowed); openFPGALoader exit 0 (or dry-run skipped cleanly) | Missing/invalid bitstream; shipped bitstream used without `--allow-shipped-bitstream`; openFPGALoader non-zero |
| 3 verify | Idcode matches XC7A200T; XADC read returns rails; configured proxy OK | Idcode missing/wrong; XADC absent or fails; device not configured |
| 4 rollback | Known-good bitstream present; SRAM reload exit 0 (or power-cycle performed) | Bitstream missing; reload fails |

Overall smoke PASS = steps 1–3 all PASS (step 4 only on failure). Any FAIL = smoke FAIL.

## Scripts created

| Script | Purpose |
|--------|---------|
| `scripts/hardware_smoke/smoke_lib.sh` | Shared helpers: logging, gates, confirm/dry-run safety, cable detect, SRAM program/verify primitives |
| `scripts/hardware_smoke/smoke_env.sh` | Preflight environment check (artifacts, toolchain, host reachability, cable detect) |
| `scripts/hardware_smoke/smoke_program.sh` | Confirm-gated SRAM program with bitstream header + wrong-pin rejection |
| `scripts/hardware_smoke/smoke_verify.sh` | Read-only post-program health (idcode, XADC/done, configured proxy) |
| `scripts/hardware_smoke/smoke_rollback.sh` | Reload known-good SRAM image (volatile); power-cycle hint |
| `scripts/hardware_smoke/smoke_run.sh` | Ordered orchestrator (env → program → verify), timestamped log |

All scripts default to dry-run/check-only; none write flash (`-f` never used); all log to
`evidence/hardware_smoke/smoke_<YYYYMMDD_HHMMSS>.log`.

## Checklist file

`docs/AX7203_HARDWARE_SMOKE_CHECKLIST.md` — operator checklist mirrored from the gates above,
to be signed off per live board run.

## executable_when_board_available

true — every script is executable, dry-run validated against the local environment, and requires
no board to reach its check-only mode. Live programming additionally requires: (a) an AX7203-
validated `.bit`, (b) the JTAG cable attached to the machine running openFPGALoader, (c)
`--confirm`. None of these are currently satisfied, so live execution is intentionally gated off.

## board_accessible

w3070 host reachable via SSH ✅ (verified). AX7203/JTAG not confirmed accessible:
- w3070 is WSL2 — no USB JTAG passthrough, no openFPGALoader, no /dev ttyUSB/ttyACM/jtag nodes.
- JTAG cable last evidenced on macOS busdev 0:4; `openFPGALoader -c digilent_hs2 --detect`
  on macOS currently returns "device not found" (cable not attached).
=> Host reachable; board-side FPGA/JTAG access not yet established.

## Rollback & safety checks

- **No flash writes:** `openFPGALoader -f` is never invoked in this package; all loads target
  SRAM (volatile), matching docs/ROLLBACK_RECOVERY.md §3.
- **Confirm gate:** live programming/refusal-to-touch without `--confirm`.
- **Wrong-pin guard:** shipped bitstream (R23/T23) rejected for AX7203 LED verification.
- **Rollback paths:** reload known-good SRAM image via `smoke_rollback.sh --confirm`; or
  power-cycle the AX7203 to clear volatile SRAM and return to flash boot image.
- **Artifact restore:** any repo file via `git show <tag>:<path>`; bitstream via manifest
  sha256 (docs/ROLLBACK_RECOVERY.md §2–4).
