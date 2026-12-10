# UNIVERSAL AGENT PROMPT V3 (pointer)

**SSOT skill:** `.claude/skills/t27os-economy-work-mode/SKILL.md`  
**Home mirror:** `~/.claude/skills/t27os-economy-work-mode/`  
**Compact contract (markdown until VF gate allows `specs/`):**  
`.claude/skills/t27os-economy-work-mode/references/universal_agent_v3-contract.md`

## Load order for every T27OS lane / subagent / orchestrator

1. `t27os-economy-work-mode` (this V3 contract)
2. `work-cheap` (paste COST RULES into every brief)
3. Task-specific skill (`t27os-dev-loop`, `lesson-shell`, …)

## Durable templates

| Template | Path |
|----------|------|
| RETRO | `.claude/skills/t27os-economy-work-mode/references/retro.md` |
| MEMORY | `.claude/skills/t27os-economy-work-mode/references/memory.md` |
| LONG-TERM OBJECTIVE | `.claude/skills/t27os-economy-work-mode/references/long-term-objective.md` |
| T27L record | `.claude/skills/t27os-economy-work-mode/references/t27l-record.json` |

Live runtime memory (not necessarily committed): `.trinity/state/agent-memory.md`  
Live retro append (gitignored under `.trinity/experience/`): `retro.jsonl`

## Law that V3 points at (do not duplicate)

- `specs/claw/cost_policy.t27`
- `specs/claw/model_route.t27`
- `specs/claw/cursor_route.t27`
- `specs/t27os/t27l.t27`

## PHI LOOP

`/goal` → decompose → delegate → execute → evidence → verify → weakness scan → Pareto → retro → memory/rules → next `/goal`

Owner: 2026-12-09. No push/deploy without GO.
