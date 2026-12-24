#!/usr/bin/env bash
# Disk space check for t27 FPGA/build workflows
# Logs free space to evidence/disk_log.txt and exits non-zero if free < 10 GB
# Usage: ./tools/check_disk.sh

set -euo pipefail

MIN_FREE_GB=10
LOG_FILE="evidence/disk_log.txt"
TARGET="/System/Volumes/Data"

# Create evidence directory if it doesn't exist
mkdir -p "$(dirname "$LOG_FILE")"

# Get free space in GB (using df -g for macOS, which reports in 1G blocks)
if df -g "$TARGET" >/dev/null 2>&1; then
    # macOS: df -g reports in 1G blocks
    FREE_GB=$(df -g "$TARGET" | awk 'NR==2 {print $4}')
else
    # Fallback: parse df -h output
    FREE_STR=$(df -h "$TARGET" | awk 'NR==2 {print $4}')
    # Convert to GB (handle G, M, T suffixes)
    if [[ "$FREE_STR" == *G ]]; then
        FREE_GB=${FREE_STR%G}
    elif [[ "$FREE_STR" == *M ]]; then
        FREE_GB=$(echo "scale=0; ${FREE_STR%M} / 1024" | bc)
    elif [[ "$FREE_STR" == *T ]]; then
        FREE_GB=$(echo "scale=0; ${FREE_STR%T} * 1024" | bc)
    else
        FREE_GB=0
    fi
fi

# Ensure FREE_GB is an integer
FREE_GB=${FREE_GB:-0}

# Timestamp
TIMESTAMP=$(date '+%F %T')

# Log entry
echo "${TIMESTAMP} free=${FREE_GB}GB" >> "$LOG_FILE"

# Check threshold
if (( FREE_GB < MIN_FREE_GB )); then
    echo "ERROR: Free space on $TARGET is ${FREE_GB}GB (minimum ${MIN_FREE_GB}GB required)"
    echo "Stopping build. Clean up disk space before continuing."
    exit 1
fi

echo "OK: Free space on $TARGET is ${FREE_GB}GB (minimum ${MIN_FREE_GB}GB required)"
exit 0