---
id: autonomous-pr-gate
name: Autonomous PR Gate
description: The conservative merge gate for autonomous agents. Use before merging or judging any PR, so an automation never merges a red, dirty, conflicted or author-blocked change.
---

# Autonomous PR Gate

The decision law is `specs/tri/pr/gate.t27`. The `tri pr gate` glue only fetches the GitHub facts and
prints the verdict; every rule lives in the spec and fails closed.

## Verdicts

```text
CLEAN          -- eligible for merge under repo policy
FOREIGN_BLOCKED -- a red check or stale branch on a foreign author's files; hold, ask the owner
OWN_BLOCKED    -- the lane's own defect; fix in its own branch
SHARED_BLOCKED -- a shared hot path is red or stale; coordinate before editing
UNSAFE         -- never merge: blocked / conflicted / not mergeable / author policy
```

## Never

- force push
- bypass the gates
- merge red, dirty, flaky or conflicted PRs
- merge an author-blocked PR (do-not-merge / blocked / needs-author)
- edit another agent's branch
- delete archives, corners, review source, or active worktrees
- bypass the foreign-budget / own-language policy (#8236)

## Always

- preserve work as a patch before a risky operation
- verify restore before deleting local state
- classify a blocker OWN / FOREIGN / SHARED and hold a FOREIGN one with an owner request
- one issue = one agent lease; no second agent may claim an open lease

## Verify

- `t27c test specs/tri/pr/gate.t27` must pass every verdict test.
- A hard blocker (blocked label, conflict, unmergeable, author miss) outranks every soft one.
