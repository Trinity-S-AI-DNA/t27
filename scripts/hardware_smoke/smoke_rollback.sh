#!/usr/bin/env bash
# smoke_rollback.sh — rollback AX7203 to a known-good SRAM image (volatile).
#
# Safety (see docs/ROLLBACK_RECOVERY.md):
#   - SRAM load only. NEVER writes flash (`-f`).
#   - Requires --confirm before touching hardware.
#   - SRAM is volatile: a board power-cycle also clears the configuration
#     (guaranteed return to factory/flash boot image without JTAG).
#
# Usage:
#   bash scripts/hardware_smoke/smoke_rollback.sh [--bitstream <known-good.bit>] [--confirm] [--power-cycle-hint]
#   Default bitstream: the shipped bitstream (Wukong pins — NOT for AX7203 LED
#   verification, only as a 'configured and unconfigured' control). Pass an
#   AX7203-validated bitstream for real rollback.
set -euo pipefail
. "$(dirname "$0")/smoke_lib.sh"

cd "$REPO_ROOT" || exit 1

BITSTREAM=""
for arg in "$@"; do
  case "$arg" in
    --bitstream=*) BITSTREAM="${arg#--bitstream=}" ;;
    --confirm)     CONFIRM_PROGRAM=1 ;;
    --power-cycle-hint) say "ROLLBACK HINT: power-cycle the AX7203 to clear SRAM (volatile config) without JTAG." ;;
    --help|-h)
      echo "Usage: $0 [--bitstream <file>] [--confirm] [--power-cycle-hint]"
      echo "  Default bitstream: shipped (Wukong-pin) — control only, not AX7203-valid."
      exit 0 ;;
    *)             BITSTREAM="$arg" ;;
  esac
done

say "AX7203 rollback  $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
say "mode:            $([ "$DRY_RUN" = "1" ] && echo DRY-RUN || echo LIVE)"
say "confirm:         $CONFIRM_PROGRAM"

if [ -z "$BITSTREAM" ]; then
  BITSTREAM="$SHIPPED_BITSTREAM"
  say "no --bitstream given; using shipped bitstream as control: $BITSTREAM"
  say "WARNING: this drives Wukong pins R23/T23 — not AX7203 LEDs ($LED_PINS)."
fi

if [ ! -f "$BITSTREAM" ]; then
  gate "ROLLBACK-BITSTREAM" "rollback bitstream exists: $BITSTREAM" fail "NOT FOUND"
  say "ABORT: rollback bitstream not found."
  exit 1
fi
gate "ROLLBACK-BITSTREAM" "rollback bitstream exists: $BITSTREAM" pass "$(shasum -a 256 "$BITSTREAM" | cut -d' ' -f1)"

if [ "$DRY_RUN" = "1" ]; then
  say "--- dry-run: would SRAM-load $BITSTREAM (no hardware touched) ---"
  gate "ROLLBACK-EXECUTE" "SRAM reload executed" pass "dry-run skipped"
  say "DRY-RUN COMPLETE: no hardware touched. Re-run with --confirm to reload."
  exit 0
fi

if ! require_confirm; then
  say "ABORT: confirmation required."
  exit 1
fi

say "--- rollback: openFPGALoader -c digilent_hs2 $BITSTREAM (SRAM, volatile) ---"
set +e
out="$(openFPGALoader -c digilent_hs2 "$BITSTREAM" 2>&1)"
rc=$?
set -e
say "$out"
if [ "$rc" -eq 0 ]; then
  gate "ROLLBACK-EXECUTE" "SRAM reload executed (exit 0)" pass
else
  gate "ROLLBACK-EXECUTE" "SRAM reload executed" fail "openFPGALoader exit $rc"
  exit 1
fi

say "------------------------------------------------------------"
say "ROLLBACK: $([ "$rc" -eq 0 ] && echo COMPLETE || echo FAILED)"
say "SRAM is volatile: the board returns to its flash boot image on power-cycle."
[ "$rc" -eq 0 ] || exit 1
exit 0
