#!/usr/bin/env bash
# summarize.sh — Generate KNOWN_GOOD.md from chronology.jsonl

set -euo pipefail

LEDGER_FILE="/Users/playom/t27/ledger/chronology.jsonl"
SUMMARY_FILE="/Users/playom/t27/ledger/KNOWN_GOOD.md"

if [[ ! -f "$LEDGER_FILE" ]]; then
    echo "ERROR: Ledger file not found: $LEDGER_FILE" >&2
    exit 1
fi

# Generate summary
cat > "$SUMMARY_FILE" << 'EOF'
# KNOWN_GOOD — Human-readable Ledger Summary

**Source of truth:** `ledger/chronology.jsonl` (append-only JSONL, machine-verifiable)
**Updated from JSONL:** Run `ledger/summarize.sh` to regenerate this file.

---

## Format

| Date (UTC) | Actor | Action | Target | Status | Evidence | Input Hashes |
|------------|-------|--------|--------|--------|----------|--------------|

---

## Entries

EOF

# Add entries from JSONL (fixed)
echo "| Date (UTC) | Actor | Action | Target | Status | Evidence | Input Hashes |" >> "$SUMMARY_FILE"
echo "|------------|-------|--------|--------|--------|----------|--------------|" >> "$SUMMARY_FILE"

jq -r '.[] | "\(.ts_utc[0:19]) | \(.actor) | \(.action) | \(.target) | \(.status) | \(.evidence) | \(.input_hashes)"' \
    "$LEDGER_FILE" | sed 's/^/| /; s/ / | /g; s/$/ |/' >> "$SUMMARY_FILE"

cat >> "$SUMMARY_FILE" << 'EOF'

---

## Verification

To verify this summary matches the JSONL:
```bash
ledger/verify.sh
```

To append a new entry:
```bash
ledger/ledger_append.sh <action> <target> <command> [evidence] [input_files...]
```