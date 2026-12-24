#!/usr/bin/env bash
# smoke_lib.sh — shared helpers for the AX7203 hardware smoke test package.
# Source from other scripts: . "$(dirname "$0")/smoke_lib.sh"
#
# Conventions (match repo): set -euo pipefail, timestamped logs under
# evidence/hardware_smoke/, explicit PASS/FAIL gates, dry-run default.
#
# Safety law (matches docs/ROLLBACK_RECOVERY.md):
#   - SRAM load only (volatile). NEVER write flash (`-f`) in this package.
#   - Programming requires an explicit --confirm flag.
#   - The shipped bitstream (ternary_mac_demo_top_200t.bit) drives Wukong
#     pins R23/T23, NOT AX7203 LEDs (B13/C13/D14/D15). It is rejected for
#     AX7203 LED verification unless --allow-shipped-bitstream is passed.
set -u

# ---------------------------------------------------------------------------
# Configuration (overridable via environment)
# ---------------------------------------------------------------------------
SMOKE_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
REPO_ROOT="$(cd "$SMOKE_ROOT/.." && pwd)"
LOG_DIR="${SMOKE_LOG_DIR:-$REPO_ROOT/evidence/hardware_smoke}"
LOG_FILE="${SMOKE_LOG_FILE:-$LOG_DIR/smoke_$(date +%Y%m%d_%H%M%S).log}"

BOARD_HOST="${SMOKE_BOARD_HOST:-t27ssh@pangolin.reactotron.ru}"
BOARD_PORT="${SMOKE_BOARD_PORT:-22022}"

# AX7203 = XC7A200T-2, FBG484. JTAG idcode reference from
# docs/ROLLBACK_RECOVERY.md (confirm exact digits from openFPGALoader --detect).
EXPECTED_IDCODE="${SMOKE_EXPECTED_IDCODE:-0x3636093}"

# AX7203 user LEDs (active low) per specs/fpga/constraints/ax7203.xdc
LED_PINS="${SMOKE_LED_PINS:-B13 C13 D14 D15}"

# Shipped bitstream drives Wukong pins R23/T23 — wrong for AX7203 LEDs.
SHIPPED_BITSTREAM="${SMOKE_SHIPPED_BITSTREAM:-$REPO_ROOT/bitstream/ternary_mac_demo_top_200t.bit}"

DRY_RUN="${SMOKE_DRY_RUN:-1}"
CONFIRM_PROGRAM="${SMOKE_CONFIRM_PROGRAM:-0}"
ALLOW_SHIPPED="${SMOKE_ALLOW_SHIPPED_BITSTREAM:-0}"

# ---------------------------------------------------------------------------
# Logging
# ---------------------------------------------------------------------------
mkdir -p "$LOG_DIR"
say() { printf '%s\n' "$*" | tee -a "$LOG_FILE"; }
say_n() { printf '%s' "$*" | tee -a "$LOG_FILE"; }

log_step() { say "----------------------------------------------------------------------"; say "[STEP] $*"; say "----------------------------------------------------------------------"; }

# ---------------------------------------------------------------------------
# Gates
# ---------------------------------------------------------------------------
SMOKE_FAIL=0
SMOKE_STEP=0
PASS_COUNT=0
FAIL_COUNT=0

gate() { # gate <id> <desc> <result: pass|fail> <detail>
  local id="$1" desc="$2" result="$3"; shift 3
  local detail="$*"
  SMOKE_STEP=$((SMOKE_STEP+1))
  if [ "$result" = "pass" ]; then
    PASS_COUNT=$((PASS_COUNT+1))
    say "=== $id: PASS — $desc${detail:+: $detail}"
  else
    FAIL_COUNT=$((FAIL_COUNT+1))
    SMOKE_FAIL=1
    say "=== $id: FAIL — $desc${detail:+: $detail}"
  fi
}

# ---------------------------------------------------------------------------
# Helpers
# ---------------------------------------------------------------------------
have() { command -v "$1" >/dev/null 2>&1; }

ssh_cmd() { # ssh_cmd <command> — run on board host (quiet failure ok)
  ssh -p "$BOARD_PORT" -o BatchMode=yes -o ConnectTimeout=8 -o StrictHostKeyChecking=accept-new "$BOARD_HOST" "$1" 2>/dev/null || true
}

is_shipped_bitstream() { # returns 0 if the given path is the shipped (Wukong-pin) bitstream
  [ -f "$1" ] || return 1
  local given resolved_shipped
  given="$(cd "$(dirname "$1")" && pwd)/$(basename "$1")"
  resolved_shipped="$(cd "$(dirname "$SHIPPED_BITSTREAM")" && pwd)/$(basename "$SHIPPED_BITSTREAM")"
  [ "$given" = "$resolved_shipped" ]
}

# Detect the JTAG cable/FPGA using openFPGALoader. Returns 0 if a device is seen.
jtag_detect() {
  local cable_arg="${1:-digilent_hs2}"
  if [ "$DRY_RUN" = "1" ]; then
    say "[dry-run] would run: openFPGALoader -c $cable_arg --detect"
    return 0
  fi
  openFPGALoader -c "$cable_arg" --detect >/dev/null 2>&1
}

# Program bitstream into SRAM (volatile, no flash write).
jtag_program() { # jtag_program <bitstream> [<cable>]
  local bit="$1" cable="${2:-digilent_hs2}"
  if [ "$DRY_RUN" = "1" ]; then
    say "[dry-run] would run: openFPGALoader -c $cable $bit"
    return 0
  fi
  openFPGALoader -c "$cable" "$bit" >/dev/null 2>&1
}

# Read XADC / done status after programming.
jtag_read_xadc() { # jtag_read_xadc [<cable>]
  local cable="${1:-digilent_hs2}"
  if [ "$DRY_RUN" = "1" ]; then
    say "[dry-run] would run: openFPGALoader -c $cable --read-xadc"
    return 0
  fi
  openFPGALoader -c "$cable" --read-xadc 2>/dev/null || true
}

# Require explicit confirmation before any board-touching action.
require_confirm() {
  if [ "$CONFIRM_PROGRAM" != "1" ]; then
    say "REFUSING to touch hardware: pass --confirm (or set SMOKE_CONFIRM_PROGRAM=1) to enable."
    return 1
  fi
  return 0
}

echo "SMOKE_LIB loaded: LOG_FILE=$LOG_FILE DRY_RUN=$DRY_RUN" >> "$LOG_FILE"
