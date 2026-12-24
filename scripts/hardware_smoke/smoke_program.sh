#!/usr/bin/env bash
# smoke_program.sh — program the AX7203 into SRAM (volatile, no flash write).
#
# Safety (see docs/ROLLBACK_RECOVERY.md):
#   - SRAM load only. `openFPGALoader -f` (flash) is NEVER used here.
#   - Requires --confirm (or SMOKE_CONFIRM_PROGRAM=1) before touching hardware.
#   - Default: dry-run — validates everything, programs nothing.
#   - Bitstream gate: the shipped bitstream drives Wukong pins R23/T23, not
#     AX7203 LEDs (B13/C13/D14/D15). It is rejected for AX7203 verification
#     unless --allow-shipped-bitstream is passed (large warning, still confirm).
#
# Usage:
#   bash scripts/hardware_smoke/smoke_program.sh <bitstream> [--confirm] [--allow-shipped-bitstream]
#   bash scripts/hardware_smoke/smoke_program.sh              # dry-run check only
set -euo pipefail
. "$(dirname "$0")/smoke_lib.sh"

cd "$REPO_ROOT" || exit 1

BITSTREAM=""
for arg in "$@"; do
  case "$arg" in
    --confirm)            CONFIRM_PROGRAM=1 ;;
    --allow-shipped-bitstream) ALLOW_SHIPPED=1 ;;
    --help|-h)
      echo "Usage: $0 <bitstream.bit> [--confirm] [--allow-shipped-bitstream]"
      echo "  Default is dry-run (check only, no board contact)."
      exit 0 ;;
    *)                    BITSTREAM="$arg" ;;
  esac
done

say "AX7203 SRAM program  $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
say "bitstream: ${BITSTREAM:-(none)}"
say "mode:      $([ "$DRY_RUN" = "1" ] && echo DRY-RUN || echo LIVE)"
say "confirm:   $CONFIRM_PROGRAM   allow-shipped: $ALLOW_SHIPPED"

# ---- bitstream presence & gate ----------------------------------------------
say "--- gate: bitstream ---"
if [ -z "$BITSTREAM" ]; then
  gate "PROG-BITSTREAM" "bitstream path provided" fail "no bitstream argument"
  say "ABORT: provide a bitstream path."
  exit 1
fi
if [ ! -f "$BITSTREAM" ]; then
  gate "PROG-BITSTREAM" "bitstream file exists: $BITSTREAM" fail "NOT FOUND"
  say "ABORT: bitstream not found."
  exit 1
fi
gate "PROG-BITSTREAM" "bitstream file exists: $BITSTREAM" pass "$(shasum -a 256 "$BITSTREAM" | cut -d' ' -f1)"

# Xilinx bitstream sanity: header starts with 00 09 (length word) then sync area.
header_ok=0
if command -v xxd >/dev/null 2>&1; then
  first="$(xxd -l 4 -p "$BITSTREAM")"
  if [ "${first:0:4}" = "0009" ]; then header_ok=1; fi
fi
if [ "$header_ok" = "1" ]; then
  gate "PROG-HEADER" "bitstream starts with Xilinx length word 0x0009" pass "head=$first"
else
  gate "PROG-HEADER" "bitstream starts with Xilinx length word 0x0009" fail "unexpected header (may not be a .bit)"
fi

# Shipped-bitstream rejection: drives Wukong pins, wrong for AX7203 LEDs.
if is_shipped_bitstream "$BITSTREAM"; then
  if [ "$ALLOW_SHIPPED" = "1" ]; then
    gate "PROG-SHIPPED" "shipped bitstream used (allowed via --allow-shipped-bitstream)" pass \
      "WARNING: ships Wukong pins R23/T23 — AX7203 LEDs are $LED_PINS; expect no LED activity"
  else
    gate "PROG-SHIPPED" "shipped bitstream rejected (wrong pins for AX7203)" fail \
      "drives Wukong R23/T23; AX7203 LEDs are $LED_PINS. Use an AX7203-validated bitstream or pass --allow-shipped-bitstream"
    say "ABORT: shipped bitstream rejected. See docs/AX7203_HARDWARE_SMOKE_PLAN.md."
    exit 1
  fi
else
  gate "PROG-SHIPPED" "bitstream is not the shipped Wukong-pin bitstream" pass
fi

# ---- confirm gate ------------------------------------------------------------
if [ "$DRY_RUN" = "1" ]; then
  say "--- dry-run: skipping openFPGALoader program (would program $BITSTREAM) ---"
  gate "PROG-EXECUTE" "SRAM program executed" pass "dry-run skipped"
  say "DRY-RUN COMPLETE: no hardware touched. Re-run with --confirm to program."
  exit 0
fi

if ! require_confirm; then
  say "ABORT: confirmation required."
  exit 1
fi

# ---- program (SRAM, volatile) ------------------------------------------------
say "--- program: openFPGALoader -c digilent_hs2 $BITSTREAM ---"
say "(SRAM load — volatile by design; no flash write)"
set +e
prog_out="$(openFPGALoader -c digilent_hs2 "$BITSTREAM" 2>&1)"
prog_rc=$?
set -e
say "$prog_out"
if [ "$prog_rc" -eq 0 ]; then
  gate "PROG-EXECUTE" "SRAM program executed (openFPGALoader exit 0)" pass
else
  gate "PROG-EXECUTE" "SRAM program executed" fail "openFPGALoader exit $prog_rc"
  say "ABORT: programming failed."
  exit 1
fi

say "PROGRAM COMPLETE: design loaded into AX7203 SRAM (volatile)."
say "Next: run scripts/hardware_smoke/smoke_verify.sh to confirm done/idcode/XADC."
exit 0
