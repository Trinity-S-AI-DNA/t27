# VPS dsh-poll: systemd timer and 50s interval

**2026-12-24 | Trinity S³AI / t27**

## The Subject

`specs/crons/fornex-dsh-poll.t27` — migration of the fornex-dsh-poll cron card on the Fornex VPS from cron scheduling to a systemd timer, disabled pending owner GO, with a 50s poll interval documented in the spec.

One spec, one file, two commits:

| # | Commit | Change | Lines |
|---|--------|--------|-------|
| 1 | `00d001e75` | spec(crons): migrate fornex-dsh-poll to systemd, disabled pending owner GO | +62 |
| 2 | `93a064021` | spec(crons): document dsh-poll systemd timer with 50s interval | +2/-1 |

## What This Enables

- The dsh-poll cadence is now expressed as a systemd `timer` unit (disabled) instead of a cron entry, keeping the VPS service definition in the same `.t27` spec.
- The 50s interval is documented in the spec itself, next to the timer unit, so the poll cadence lives with its source.
- Timer is disabled pending owner GO — no schedule activates until the owner enables it.

## Compliance

- No "lane" mentions — spec-only content, per project law ("no lane mentions law").
- Only `.t27` source changed — one file, `specs/crons/fornex-dsh-poll.t27`.
- ASCII/English identifiers only.

## Publication Status

Ready for blog-share publication:

- release_offerable: true
- may_ask_release: true
- release_first: true

Release: `dsh-poll-systemd-timer-v1.0.0`
PR: https://github.com/Trinity-S-AI-DNA/t27/pull/14468
Issue: https://github.com/Trinity-S-AI-DNA/t27/issues/14467

φ² + 1/φ² = 3 | TRINITY
