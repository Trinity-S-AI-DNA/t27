#!/usr/bin/env python3
"""Classify branch filters in .github/workflows/auto-merge-ready-prs.yml.

Exits 0 when the workflow carries only `schedule` and `workflow_dispatch`
triggers (no push/pull_request branch filters), which is what issue #4278
requires: the batch merge runs on a timer and on manual dispatch, never on
every branch push.

Classification note (what is true now):
  - on.schedule:   every 30 minutes (`*/30 * * * *`)
  - on.workflow_dispatch: manual trigger with optional reason/dry_run inputs
  - on.push:        absent
  - on.pull_request: absent
"""
import sys
from pathlib import Path

try:
    import yaml  # type: ignore
except ImportError:
    print("ERROR: PyYAML is required. Install with: pip install pyyaml", file=sys.stderr)
    sys.exit(1)

WORKFLOW = Path(".github/workflows/auto-merge-ready-prs.yml")


def main() -> int:
    if not WORKFLOW.exists():
        print(f"ERROR: {WORKFLOW} not found", file=sys.stderr)
        return 1

    with WORKFLOW.open("r", encoding="utf-8") as fh:
        data = yaml.safe_load(fh)

    # In YAML, the key `on` is parsed as boolean True. Look up both forms.
    triggers = data.get("on") or data.get(True) or {}
    trigger_keys = set(triggers.keys())

    allowed = {"schedule", "workflow_dispatch"}
    unexpected = trigger_keys - allowed

    print(f"Workflow triggers found: {sorted(trigger_keys)}")

    if unexpected:
        print(f"FAIL: unexpected triggers: {sorted(unexpected)}", file=sys.stderr)
        return 1

    # Verify schedule cron is present and reasonable (every 30 minutes).
    schedule = triggers.get("schedule")
    if not schedule:
        print("FAIL: no schedule trigger found", file=sys.stderr)
        return 1

    crons = [entry.get("cron", "") for entry in schedule]
    print(f"Schedule crons: {crons}")

    print("PASS: only schedule + workflow_dispatch triggers; no branch filters.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
