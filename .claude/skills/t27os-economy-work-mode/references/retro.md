# RETRO template (V3 §20)

Fill after every completed, blocked, or repeatedly failed task.
Append to `.trinity/experience/retro.jsonl` as one JSON object when possible.

```
RETRO:
TASK:
OUTCOME: <completed|blocked|failed>
WHAT_WORKED:
WHAT_FAILED:
ROOT_CAUSE:
RULE_CREATED: <none | rule id>
EVIDENCE: <path or command>
NEXT_CHECK:
```

Rule object (only if §20 storage conditions met):

```json
{
  "id": "rule-<slug>",
  "trigger": "<when>",
  "action": "<do>",
  "evidence": "<path>",
  "verify": "<how to check>",
  "review_by": "<YYYY-MM-DD>",
  "from_tasks": ["#N", "#M"]
}
```
