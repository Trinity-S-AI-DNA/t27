#!/usr/bin/env bash
# smoke_verify.sh — verify AX7203 after programming (idcode, done, XADC).
#
# Reads back board identity and health via openFPGALoader. Read-only — does not
# modify the board. Safe to re-run any number of times.
#
# Usage:
#   bash scripts/hardware_smoke/smoke_verify.sh [--cable digilent_hs2]
set -euo pipefail
. "$(dirname "$0")/smoke_lib.sh"

cd "$REPO_ROOT" || exit 1

CABLE="digilent_hs2"
for arg in "$@"; do
  case "$arg" in
    --cable) CABLE="${2:-}" ;; # simplified: expects --cable <name>
    --cable=*) CABLE="${arg#--cable=}" ;;
    --help|-h)
      echo "Usage: $0 [--cable digilent_hs2]"; echo "Read-only verification (no board modification)."; exit 0 ;;
    *) CABLE="$arg" ;;
  esac
done

# normalize cable
[ -z "$CABLE" ] && CABLE="digilent_hs2"

say "AX7203 verify  $(date -u '+%Y-%m-%dT%H:%M:%SZ')"
say "cable: $CABLE   mode: $([ "$DRY_RUN" = "1" ] && echo DRY-RUN || echo LIVE)"

# ---- 1. idcode / detect ------------------------------------------------------
say "--- verify: JTAG idcode (expect XC7A200T, lab ref $EXPECTED_IDCODE) ---"
set +e
detect_out="$(openFPGALoader -c "$CABLE" --detect 2>&1)"
detect_rc=$?
set -e
say "$detect_out"

idcode_ok=0
if echo "$detect_out" | grep -qiE "$EXPECTED_IDCODE|0x3636093"; then
  idcode_ok=1
  gate "VERIFY-IDCODE" "JTAG idcode matches XC7A200T ($EXPECTED_IDCODE)" pass "$(echo "$detect_out" | grep -iE 'idcode|0x3636093' | head -1 | tr '\n' ' ')"
else
  gate "VERIFY-IDCODE" "JTAG idcode matches XC7A200T ($EXPECTED_IDCODE)" fail "idcode not seen in detect output"
fi

# ---- 2. XADC / done after config ---------------------------------------------
say "--- verify: XADC & done status post-configuration ---"
set +e
xadc_out="$(openFPGALoader -c "$CABLE" --read-xadc 2>&1)"
xadc_rc=$?
set -e
say "$xadc_out"

if [ "$xadc_rc" -eq 0 ] && echo "$xadc_out" | grep -qiE "temp|voltage|vccint|vccaux|vccbram"; then
  gate "VERIFY-XADC" "XADC read OK (device configured & alive)" pass "$(echo "$xadc_out" | tr '\n' ' ')"
else
  gate "VERIFY-XADC" "XADC read OK" fail "read-xadc failed or no XADC data (device may not be configured)"
fi

# ---- 3. done pin proxy: idcode + xadc both OK => configured ------------------
if [ "$idcode_ok" = "1" ] && [ "$xadc_rc" -eq 0 ]; then
  gate "VERIFY-CONFIGURED" "device configured (idcode + XADC OK)" pass "done proxy: OK"
else
  gate "VERIFY-CONFIGURED" "device configured" fail "idcode or XADC missing"
fi

# ---- summary -----------------------------------------------------------------
say "------------------------------------------------------------"
say "VERIFY SUMMARY: $PASS_COUNT pass, $FAIL_COUNT fail"
if [ "$FAIL_COUNT" -gt 0 ]; then
  say "VERIFY: FAIL — board did not pass post-configuration health checks."
  exit 1
else
  say "VERIFY: PASS — AX7203 appears configured and alive."
fi
exit 0
