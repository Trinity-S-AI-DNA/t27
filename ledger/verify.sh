#!/usr/bin/env bash
# verify.sh — Verify KNOWN_GOOD.md matches chronology.jsonl

set -euo pipefail

LEDGER_FILE="/Users/playom/t27/ledger/chronology.jsonl"
SUMMARY_FILE="/Users/playom/t27/ledger/KNOWN_GOOD.md"

if [[ ! -f "$LEDGER_FILE" ]]; then
    echo "ERROR: Ledger file not found: $LEDGER_FILE" >&2
    exit 1
fi

if [[ ! -f "$SUMMARY_FILE" ]]; then
    echo "ERROR: Summary file not found: $SUMMARY_FILE" >&2
    exit 1
fi

# Count entries in JSONL
jsonl_count=$(jq -s 'length' "$LEDGER_FILE")

# Count entries in markdown (skip header/footer)
markdown_count=$(awk '/^\|.*Date.*UTC/ { in_table=1; next } /^[^|]/ && in_table { exit } { if(in_table && NF>1) count++ } END { print count }' "$SUMMARY_FILE")

if [[ "$jsonl_count" -eq "$markdown_count" ]]; then
    echo "✓ Verified: $jsonl_count entries match"
    exit 0
else
    echo "✗ Verification failed: JSONL has $jsonl_count entries, markdown has $markdown_count entries" >&2
    exit 1
fi