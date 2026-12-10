# MEMORY template (V3 §21)

Lane/agent compact memory. Prefer `.trinity/state/agent-memory.md` in the
active worktree, or update this shape in the orchestrator brief.

```
MEMORY:
ACTIVE_GOAL:
CURRENT_MILESTONE: <M0|M1|...>
OPEN_BLOCKERS:
- <blocker> — <SAFE-LOCAL|NEEDS-OWNER|IMPOSSIBLE>
PROVEN_RULES:
- <rule-id>: <one line>
FAILED_APPROACHES:
- <approach> — <why failed> — <evidence>
NEXT_VERIFICATION:
```

Update only from completed tasks, verified tests, real logs, owner decisions,
repeated patterns.
