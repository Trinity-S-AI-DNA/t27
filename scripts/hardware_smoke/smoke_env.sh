#!/usr/bin/env bash
# smoke_env.sh — preflight environment check for the AX7203 hardware smoke test.
#
# Checks (no board contact):
#   1. Repo root / key artifacts exist (AX7203 XDC, bitstream, plan)
#   2. Local toolchain: openFPGALoader, yosys, python3, ssh
#   3. Board host reachable via SSH (w3070)
#   4. Remote toolchain on board host (openFPGALoader, yosys)
#   5. JTAG cable present on localhost (openFPGALoader --detect)
#
# Defaults to dry-run/check mode: nothing is programmed, nothing touches the
# board. Exit non-zero if any REQUIRED check fails.
set -euo pipefail
. "$(dirname "$0")/smoke_lib.sh"

cd "$REPO_ROOT" || exit 1

say "AX7203 hardware smoke — environment preflight  $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
say "repo:  $REPO_ROOT"
say "log:   $LOG_FILE"
say "mode:  $([ "$DRY_RUN" = "1" ] && echo DRY-RUN/check-only || echo LIVE/confirm-enabled)"

# ---- 1. Artifacts -----------------------------------------------------------
say "--- check 1: required artifacts ---"
for f in \
  specs/fpga/constraints/ax7203.xdc \
  docs/AX7203_HARDWARE_SMOKE_PLAN.md \
  docs/BOARD_SIDE_BOUNDARY.md \
  docs/ROLLBACK_RECOVERY.md \
  bitstream/ternary_mac_demo_top_200t.bit; do
  if [ -f "$f" ]; then
    gate "ENV-ARTIFACT" "artifact present: $f" pass "$(shasum -a 256 "$f" | cut -d' ' -f1)"
  else
    gate "ENV-ARTIFACT" "artifact present: $f" fail "MISSING"
  fi
done

# ---- 2. Local toolchain -----------------------------------------------------
say "--- check 2: local toolchain ---"
for tool in openFPGALoader yosys python3 ssh shasum; do
  if have "$tool"; then
    gate "ENV-TOOL" "local tool: $tool" pass "$(command -v "$tool")"
  else
    gate "ENV-TOOL" "local tool: $tool" fail "NOT ON PATH"
  fi
done

# openFPGALoader cable support (digilent_hs2 must be a valid cable name)
if have openFPGALoader; then
  if openFPGALoader -c digilent_hs2 --help >/dev/null 2>&1; then
    gate "ENV-CABLE" "openFPGALoader accepts -c digilent_hs2" pass
  else
    gate "ENV-CABLE" "openFPGALoader accepts -c digilent_hs2" fail "cable not supported"
  fi
fi

# ---- 3. Board host reachability --------------------------------------------
say "--- check 3: board host reachability ($BOARD_HOST:$BOARD_PORT) ---"
HOST_OK=0
if ssh -p "$BOARD_PORT" -o BatchMode=yes -o ConnectTimeout=8 -o StrictHostKeyChecking=accept-new "$BOARD_HOST" 'echo reachable' >/dev/null 2>&1; then
  gate "ENV-HOST" "board host reachable via SSH" pass "$(ssh_cmd 'whoami && uname -a')"
  HOST_OK=1
else
  gate "ENV-HOST" "board host reachable via SSH" fail "SSH failed / host unreachable"
fi

# ---- 4. Remote toolchain on board host --------------------------------------
say "--- check 4: remote toolchain on $BOARD_HOST ---"
for tool in openFPGALoader yosys python3 lsusb; do
  out="$(ssh_cmd "command -v $tool || true")"
  if [ -n "$out" ]; then
    gate "ENV-REMOTE-TOOL" "remote tool: $tool" pass "$out"
  else
    gate "ENV-REMOTE-TOOL" "remote tool: $tool" fail "NOT INSTALLED (expected on WSL2 w3070 without openFPGALoader)"
  fi
done
# Remote JTAG device nodes (WSL2 typically has none)
devnodes="$(ssh_cmd 'ls /dev 2>/dev/null | grep -iE "ttyUSB|ttyACM|jtag" || true')"
if [ -n "$devnodes" ]; then
  gate "ENV-REMOTE-JTAG" "remote JTAG/USB device nodes" pass "$devnodes"
else
  gate "ENV-REMOTE-JTAG" "remote JTAG/USB device nodes" fail "none found (WSL2 — no USB JTAG passthrough)"
fi

# ---- 5. JTAG cable on localhost --------------------------------------------
say "--- check 5: JTAG cable on localhost (openFPGALoader --detect) ---"
if have openFPGALoader; then
  detect_out="$(openFPGALoader -c digilent_hs2 --detect 2>&1 || true)"
  say "$detect_out"
  # Positive detection: an actual idcode hex (Xilinx idcodes are 0x + 7-8 hex digits).
  # "device not found" / "JTAG init failed" contain the word "device" but no idcode.
  if echo "$detect_out" | grep -qiE 'idcode[^0-9a-fA-F]*0x[0-9a-fA-F]{6,}|0x[0-9a-fA-F]{7,}|JTAG chain.*[0-9]+ device'; then
    gate "ENV-JTAG" "JTAG cable/FPGA detected on localhost" pass "$(echo "$detect_out" | grep -iE 'idcode|0x[0-9a-fA-F]{6,}' | head -1 | tr '\n' ' ')"
  else
    gate "ENV-JTAG" "JTAG cable/FPGA detected on localhost" fail "no FPGA idcode seen (cable not attached / not powered?)"
  fi
else
  gate "ENV-JTAG" "JTAG cable/FPGA detected on localhost" fail "openFPGALoader not installed"
fi

# ---- summary ----------------------------------------------------------------
say "------------------------------------------------------------"
say "PREFLIGHT SUMMARY: $PASS_COUNT pass, $FAIL_COUNT fail"
if [ "$FAIL_COUNT" -gt 0 ]; then
  say "PREFLIGHT: FAIL — board not ready for programming. Resolve FAIL items first."
  exit 1
else
  say "PREFLIGHT: PASS — environment ready. Programming still requires --confirm."
fi
exit 0
