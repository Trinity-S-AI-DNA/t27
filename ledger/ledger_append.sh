#!/usr/bin/env bash
# ledger_append.sh — Single wrapper for all state-changing actions
# Usage: ledger_append.sh <action> <target> <command> [evidence] [input_files...]
# Action: flash|build|commit|push|merge|deploy|delete|status_change
# Returns: entry UUID on stdout

set -euo pipefail

LEDGER_FILE="/Users/playom/t27/ledger/chronology.jsonl"
mkdir -p "$(dirname "$LEDGER_FILE")"

action="${1:-}"
target="${2:-}"
cmd="${3:-}"
evidence="${4:-}"
shift 4
input_files=("$@")

if [[ -z "$action" || -z "$target" || -z "$cmd" ]]; then
    echo "Usage: $0 <action> <target> <command> [evidence] [input_files...]" >&2
    exit 1
fi

# Generate UUID (using macOS uuidgen)
id=$(uuidgen | tr '[:upper:]' '[:lower:]')
ts_utc=$(date -u +"%Y-%m-%dT%H:%M:%SZ")
ts_local=$(date +"%Y-%m-%dT%H:%M:%S%z" | sed 's/\([0-9][0-9]\)$/:\1/')

# Compute input hashes
input_hashes=""
if [[ ${#input_files[@]} -gt 0 ]]; then
    for f in "${input_files[@]}"; do
    if [[ -f "$f" ]]; then
        h=$(shasum -a 256 "$f" | cut -d' ' -f1)
        input_hashes+="\"$f\":\"sha256:$h\","
    fi
done
    input_hashes="{${input_hashes%,}}"
else
    input_hashes="{}"
fi

# STARTED entry
started_json=$(jq -n \
    --arg id "$id" \
    --arg ts_utc "$ts_utc" \
    --arg ts_local "$ts_local" \
    --arg actor "agent" \
    --arg action "$action" \
    --arg target "$target" \
    --argjson input_hashes "$input_hashes" \
    --arg evidence "$evidence" \
    --arg status "STARTED" \
    --arg supersedes "" \
    '{id:$id, ts_utc:$ts_utc, ts_local:$ts_local, actor:$actor, action:$action, target:$target, input_hashes:$input_hashes, evidence:$evidence, status:$status, supersedes:($supersedes|if .=="" then null else . end)}')

echo "$started_json" >> "$LEDGER_FILE"

# Execute the command
set +e
eval "$cmd"
cmd_exit=$?
set -e

# DONE/FAILED entry
ts_utc_done=$(date -u +"%Y-%m-%dT%H:%M:%SZ")
ts_local_done=$(date +"%Y-%m-%dT%H:%M:%S%z" | sed 's/\([0-9][0-9]\)$/:\1/')

if [[ $cmd_exit -eq 0 ]]; then
    status="DONE"
else
    status="FAILED"
fi

done_json=$(jq -n \
    --arg id "$id" \
    --arg ts_utc "$ts_utc_done" \
    --arg ts_local "$ts_local_done" \
    --arg actor "agent" \
    --arg action "$action" \
    --arg target "$target" \
    --argjson input_hashes "$input_hashes" \
    --arg evidence "$evidence" \
    --arg status "$status" \
    --arg supersedes "" \
    '{id:$id, ts_utc:$ts_utc, ts_local:$ts_local, actor:$actor, action:$action, target:$target, input_hashes:$input_hashes, evidence:$evidence, status:$status, supersedes:($supersedes|if .=="" then null else . end)}')

echo "$done_json" >> "$LEDGER_FILE"

echo "$id"
exit $cmd_exit