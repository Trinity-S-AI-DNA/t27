#!/usr/bin/env bash
# smoke_run.sh — AX7203 hardware smoke test orchestrator.
#
# Runs the ordered test sequence (env → program → verify), logging each step
# with PASS/FAIL to evidence/hardware_smoke/smoke_<timestamp>.log.
#
# Default is dry-run/check-only: validates environment and gates, programs
# nothing, touches no hardware. Use --confirm to enable live programming.
#
# Usage:
#   bash scripts/hardware_smoke/smoke_run.sh [--env-only|--program-only|--verify-only]
#                                             [--bitstream <file>]
#                                             [--confirm] [--allow-shipped-bitstream]
#                                             [--cable digilent_hs2]
set -euo pipefail

# Single stable log file shared with all sub-scripts (they read SMOKE_LOG_FILE).
REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
mkdir -p "$REPO_ROOT/evidence/hardware_smoke"
export SMOKE_LOG_FILE="${SMOKE_LOG_FILE:-$REPO_ROOT/evidence/hardware_smoke/smoke_$(date +%Y%m%d_%H%M%S).log}"

. "$(dirname "$0")/smoke_lib.sh"

cd "$REPO_ROOT" || exit 1
SCRIPT_DIR="$SMOKE_ROOT/hardware_smoke"
MODE="full"          # full | env-only | program-only | verify-only
BITSTREAM=""
for arg in "$@"; do
  case "$arg" in
    --env-only)          MODE="env-only" ;;
    --program-only)      MODE="program-only" ;;
    --verify-only)       MODE="verify-only" ;;
    --bitstream=*)       BITSTREAM="${arg#--bitstream=}" ;;
    --confirm)           CONFIRM_PROGRAM=1 ;;
    --allow-shipped-bitstream) ALLOW_SHIPPED=1 ;;
    --cable=*)           SMOKE_CABLE="${arg#--cable=}" ;;
    --help|-h)
      echo "Usage: $0 [--env-only|--program-only|--verify-only] [--bitstream <file>]"
      echo "            [--confirm] [--allow-shipped-bitstream] [--cable digilent_hs2]"
      echo "  Default: dry-run full sequence (check only, no board contact)."
      exit 0 ;;
    *)                   echo "unknown arg: $arg" >&2; exit 2 ;;
  esac
done

say "AX7203 hardware smoke test  $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
say "repo:     $REPO_ROOT"
say "board:    $BOARD_HOST:$BOARD_PORT (AX7203, XC7A200T-2, FBG484)"
say "cable:    ${SMOKE_CABLE:-digilent_hs2} (Digilent HS2 / FT232H, serial 210512180081)"
say "mode:     $MODE   dry-run: $DRY_RUN   confirm: $CONFIRM_PROGRAM"
say "log:      $LOG_FILE"
say ""

overall=0

# ---- Step block: environment -------------------------------------------------
if [ "$MODE" != "program-only" ] && [ "$MODE" != "verify-only" ]; then
  log_step "ENV — preflight environment check"
  bash "$SCRIPT_DIR/smoke_env.sh" || overall=1
fi

# ---- Step block: program -----------------------------------------------------
if [ "$MODE" != "env-only" ] && [ "$MODE" != "verify-only" ]; then
  log_step "PROG — SRAM program (volatile, confirm-gated)"
  prog_args=()
  [ -n "$BITSTREAM" ] && prog_args+=("$BITSTREAM")
  [ "$CONFIRM_PROGRAM" = "1" ] && prog_args+=(--confirm)
  [ "$ALLOW_SHIPPED" = "1" ] && prog_args+=(--allow-shipped-bitstream)
  if [ ${#prog_args[@]} -eq 0 ]; then
    bash "$SCRIPT_DIR/smoke_program.sh" || overall=1
  else
    bash "$SCRIPT_DIR/smoke_program.sh" "${prog_args[@]}" || overall=1
  fi
fi

# ---- Step block: verify ------------------------------------------------------
if [ "$MODE" != "env-only" ] && [ "$MODE" != "program-only" ]; then
  log_step "VERIFY — idcode / done / XADC health"
  ver_args=()
  [ -n "${SMOKE_CABLE:-}" ] && ver_args+=(--cable="$SMOKE_CABLE")
  if [ ${#ver_args[@]} -eq 0 ]; then
    bash "$SCRIPT_DIR/smoke_verify.sh" || overall=1
  else
    bash "$SCRIPT_DIR/smoke_verify.sh" "${ver_args[@]}" || overall=1
  fi
fi

# ---- summary -----------------------------------------------------------------
log_step "SMOKE RESULT"
# Gate counts are accumulated across sub-scripts in the shared log file.
GATE_PASS="$(grep -cE '=== [A-Z0-9-]+: PASS' "$LOG_FILE" 2>/dev/null || echo 0)"
GATE_FAIL="$(grep -cE '=== [A-Z0-9-]+: FAIL' "$LOG_FILE" 2>/dev/null || echo 0)"
say "steps run:  $((GATE_PASS + GATE_FAIL))"
say "pass:       $GATE_PASS"
say "fail:       $GATE_FAIL"
say "log:        $LOG_FILE"
if [ "$overall" -ne 0 ] || [ "$GATE_FAIL" -gt 0 ]; then
  say "SMOKE: FAIL — hardware not yet validated. Review FAIL gates above."
  say "Rollback (if configured): scripts/hardware_smoke/smoke_rollback.sh --confirm"
  exit 1
else
  say "SMOKE: PASS — AX7203 smoke sequence green."
  if [ "$DRY_RUN" = "1" ]; then
    say "NOTE: this was a dry-run. Re-run with --confirm to program the board."
  fi
  exit 0
fi
