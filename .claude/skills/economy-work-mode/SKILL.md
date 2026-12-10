---
name: economy-work-mode
description: T27OS ECONOMY & WORK MODE V2 pointer. Load on economy, cost, free model, rate limit, token burn, work mode, V2, T27L, task contract, or WAITING_RATE_LIMIT. Load also on orchestrator, supervision, ORDER, GO gate, resume, or stall. Canonical ACTIVE law is V3 — skill t27os-economy-work-mode.
---

# T27OS economy and work mode V2 → V3

**ACTIVE SSOT is V3:** skill `t27os-economy-work-mode`
(`~/.claude/skills/t27os-economy-work-mode/SKILL.md`) plus
`references/universal_agent_v3-contract.md (skill; promote to specs when gate allows)`. This file keeps the V2 summary for
orchestrator ORDER templates; for self-improvement, memory, anti-drift,
prioritization, and long-term objectives, load V3.

STATUS: V2 retained as pointer. Other agents load **V3**.

## Cheapest path

1. Reuse an existing artifact.
2. Use a local tool.
3. Use a free model.
4. Reduce scope.
5. Wait for free capacity.
6. Ask the owner only if blocked.

Never use paid capacity when a free model, local tool, cache, or existing artifact can do the work.

## Rate limit

Stop the lane. Save completed work. Status `WAITING_RATE_LIMIT`. No paid fallback. No duplicate lane. Retry after quota recovery. Return a minimal status.

## Task fields

ISSUE, GOAL, SCOPE, INPUT, OUTPUT, ACCEPTANCE, MILESTONE.

If any field is missing, stop and request it. Do not invent inputs. Do not expand scope. Do not modify unrelated files. Do not create a duplicate lane.

```
# TASK
ISSUE: #<number>
MILESTONE: <M0|M1|M2|M3|M4|M5>
GOAL: <one sentence>
SCOPE: <files/components>
INPUT: <paths>
OUTPUT: <artifact>
ACCEPTANCE:
- <check 1>
- <check 2>
- <check 3>
```

## Report only

```
STATUS:
ISSUE:
MILESTONE:
ARTIFACT_PATH:
SCREENSHOT_PATH:
VISUAL_REGRESSION:
ACCESSIBILITY:
TESTS:
T27L_LOG:
MODEL_USED:
COST_TIER:
BLOCKERS:
NEXT_STEP:
```

Blocked:

```
BLOCKED:
REASON:
NEEDED_INPUT:
SAVED_PROGRESS:
```

## UI law

T27B .o -> UI Kit -> VfGraph -> T27F -> screenshot -> visual regression -> issue.

No hand pixel layout. No styling outside tokens. No UI without a story and a screenshot.

## T27L record

One compact object per iteration. No prose log.

```
{
  "issue": "<issue_number>",
  "milestone": "<M0|M1|M2|M3|M4|M5>",
  "component": "<component_name>",
  "artifact": "<artifact_path>",
  "screenshot": "<screenshot_path>",
  "visual_regression": "<pass|fail|not_applicable>",
  "accessibility": "<pass|fail|not_applicable>",
  "tests": "<pass|fail|not_applicable>",
  "model": "<model_name>",
  "orchestrator": "<claude_code|none>",
  "cost_tier": "<free|paid_exception>",
  "status": "<draft|ready|merged|blocked|waiting_rate_limit>",
  "blockers": []
}
```

## Orchestrator supervision law (V2 §21)

Every agent is supervised by an Orchestrator. The Orchestrator does not implement everything itself; it observes, diagnoses, decides, orders, verifies, resumes.

1. Maintain the long-term measurable objective and its horizon.
2. Decompose it into milestones M0-M5, each with artifact, acceptance, dependencies, stop conditions.
3. Delegate small scoped tasks (lane per task, no duplicate lanes).
4. Collect evidence, not claims: "done" without a durable artifact, "works" without a test/log, "blocked" without a repro - all rejected.
5. Detect stalls and blockers early; run a weakness scan and pick the next maximum-leverage item (Pareto).
6. Issue the next precise ORDER after every verification.
7. Resume after interruption: read the last artifact and log, find the exact stop point, save progress, issue a resume ORDER; never repeat an already granted GO. On agent death, restore from state and continue from the last valid artifact.
8. Stop cleanly at owner decision points: after M0, after M3, before push / PR / deploy / merge / paid escalation. GO belongs to the owner only.

No agent may claim DONE without: durable artifact, passing tests, linked issue, T27L log, and owner-approved public action if applicable.

ORDER template (one per delegation):

```
# ORDER: <NAME>
# LONG-TERM OBJECTIVE
GOAL: <measurable final outcome>
HORIZON: <weeks/months>
SCOPE: IN: ... OUT: ...
# CURRENT STATE
done / running / blocked / evidence
# MILESTONE ROADMAP
M<n>: GOAL / ARTIFACTS / ACCEPTANCE / DEPENDENCIES / STOP_CONDITIONS
# NEXT ACTION
1..3 exact steps
# EVIDENCE REQUIREMENTS
durable artifact; test/log/hash; no fake success
# OWNER DECISION POINTS
after M0 / after M3 / before push-PR-deploy
# NEXT REPORT
STATUS / ISSUE / MILESTONE / ARTIFACT_PATH / EVIDENCE / BLOCKERS / NEXT_STEP
```

## Stop

Stop and report if a required UI Kit primitive is missing, the screenshot pipeline is unavailable, the task needs hand layout, scope grows, or a required input is missing.

No push, PR, merge, rebase, or deploy without an explicit owner signal.
