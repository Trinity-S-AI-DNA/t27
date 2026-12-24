---
name: agent-operations
description: Use when managing agent state, skills, worktrees, approval gates, and experience logs — extract .agents/, .tri/, .trinity/ patterns and AGENTS.md governance rules from Trinity-S-AI-DNA/t27.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [agent, operations, worktree, approval, seal, experience, tri-cli]
    related_skills: [ci-golden-chain, agent-operations]
---

# agent-operations Skill

## Purpose

Manage agent state, skill activation, worktree policy, approval gates, and experience logs for Trinity S³AI / t27 development. Source of truth: `Trinity-S-AI-DNA/t27` at `.agents/`, `.tri/`, `.trinity/`, `AGENTS.md`.

## When to Use

- You need to activate or check a skill before mutation
- You need to create or manage a worktree
- You need to enforce approval gates before commit/push
- You need to record experience in `.trinity/experience/`
- You need to check agent health or current task state
- You need to wrap up a session and persist learnings

## Source References (read-only, no modification)

| Area | Path | Commit |
|------|------|--------|
| Agent skills | `.agents/skills/` | `0e7aae1` |
| Tri environments | `.tri/environments.json` | `0e7aae1` |
| Trinity state | `.trinity/state/` | `0e7aae1` |
| Trinity experience | `.trinity/experience/` | `0e7aae1` |
| Trinity seals | `.trinity/seals/` | `0e7aae1` |
| Trinity receipts | `.trinity/receipts/` | `0e7aae1` |
| Trinity agent events | `.trinity/agent_events.jsonl` | `0e7aae1` |
| Repo policy | `.trinity/repo_policy.json` | `0e7aae1` |
| AGENTS.md | `AGENTS.md` | `0e7aae1` |
| Active skill | `.trinity/state/active-skill.json` | `0e7aae1` |
| Issue binding | `.trinity/state/issue-binding.json` | `0e7aae1` |
| Episodes | `.trinity/experience/episodes.jsonl` | `0e7aae1` |

## Constitutional Laws for Agents (from T27-CONSTITUTION.md)

| Law | Name | Requirement | Enforcement |
|-----|------|-------------|-------------|
| L0 | PURPOSE | Everything below interface written once in `.t27` | Measured `.t27` share must not fall |
| L1 | TRACEABILITY | No code merged without `Closes #N` | `.github/workflows/issue-gate.yml` |
| L2 | GENERATION | Files under `gen/` are generated, never hand-edited | `t27c validate-gen-headers` |
| L3 | PURITY | ASCII-only, English identifiers | `SOUL.md`, `build.rs` language checks |
| L4 | TESTABILITY | Every `.t27` spec has test/invariant/bench | Ring 037 / #132 |
| L5 | IDENTITY | φ² = φ + 1; φ² + φ⁻² = 3 | NUMERIC-CORE-PALETTE-REGISTRY.md |
| L6 | CEILING | FORMAT-SPEC-001.json + gf16.t27 numeric ceiling | Seal coverage CI |
| L7 | UNITY | No new shell scripts on critical path | SOUL.md Article VIII |

## Agent Model (27-letter Alphabet)

- Each path, spec, widget, and app surface has its agents (owner rule)
- Path maps to one letter through `KEY_FILES` in `specs/t27os/domain_pulse.t27`
- Primary contact for a path is the **Primary** listed in nearest `OWNERS.md`
- One lane per letter; never more lanes than kernel's agent cap (`specs/t27os/kernel.t27`)

## Approval Gates

| Gate | Requirement | Command |
|------|-------------|---------|
| Issue binding | Mutation must be bound to GitHub issue | `tri skill begin --issue N` |
| Active skill | Mutation requires active skill in state | `.trinity/state/active-skill.json` |
| Claim before mutate | Acquire exclusive claim on spec_path | `tri claim acquire` |
| Read-first | Read `.trinity/state/` and `.trinity/experience/` before action | — |
| Verdict before commit | `tri verdict` + `tri git commit` + `tri wrapup` | — |
| GOD MODE | Passwords, payments, secrets, public claims without measurement → owner request | — |

## Commands

```bash
# Check agent status
tri status

# Begin a skill session bound to issue
tri skill begin --issue N

# Check active skill
cat .trinity/state/active-skill.json

# Acquire claim on spec path
tri claim acquire specs/<path>/<module>.t27

# Run verdict (check all 7 laws)
tri verdict

# Commit with issue reference
tri git commit -m "message Closes #N"

# Wrap up session
tri wrapup --summary "..." --decisions "..." --files "..." --steps "..."

# Check seals
cat .trinity/seals/<module>.json
```

## Worktree Policy

- All t27 work lives in `~/t27` and its worktrees
- No clones, worktrees, or scratch in `~`, `/tmp`, or `/private/tmp`
- 5.4 GiB must be free before a new worktree
- Watch: `CLAUDE.md` "Where t27 work lives"; T27 OS DOCTOR enforces

## Experience Log

Experience entries in `.trinity/experience/`:
- JSON format with date, ring, sprint, description
- `episodes.jsonl` — completed PHI LOOP episodes
- Example: `.trinity/experience/2026-04-07_ring-050_sprint-3.5_radix-economy.json`

## Failure Modes

| Failure | Cause | Fix |
|---------|-------|-----|
| No active skill | Mutation attempted without active skill | `tri skill begin --issue N` first |
| No issue binding | Commit without `Closes #N` | Rebase with issue reference |
| Stale seal | Spec changed without reseal | Run `tri seal` |
| Claim not acquired | Concurrent mutation on same spec | `tri claim acquire` first |
| Worktree in /tmp | Violates litter rule | Move to `~/t27/` worktree |

## Evidence Law (12 items)

From AGENTS.md: 12 durable evidence items documented in `AGENT-WORKFLOW-MAP.md` items 1-12. Every mutation must preserve evidence.

## Acceptance Criteria

- [ ] Active skill set before any mutation
- [ ] Issue binding for every commit (`Closes #N`)
- [ ] Claim acquired on spec path before edit
- [ ] `tri verdict` passes (all 7 laws)
- [ ] Experience log updated after session
- [ ] Wrap-up completed (`tri wrapup`)
- [ ] No work in `/tmp` or `~` outside `~/t27/`
