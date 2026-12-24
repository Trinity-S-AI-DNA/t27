# AGENTS.md Manual Merge Plan

## Current Status
- Original AGENTS.md deleted in PR #23 branch
- UI Kit specifications added, but agent workflow rules lost
- Need to restore missing sections manually

## Missing Sections Needing Manual Recovery

### 1. Mesh Coordination (§17) - CRITICAL
This section was the target of the failed rebase and contains agent network rules.

**Key elements to restore:**
- Agent network setup: mac, w3070, fornex (Tailscale only)
- Agent presence updates: `mesh/agents/<name>.t27` updates every minute
- Task coordination: `mesh/tasks/<id>.t27` and conflict resolution
- Physical action rule: `requires_owner_go: true`
- Facts and secrets handling
- Master branch protection (no direct pushes)

### 2. Ladder Details
- Loopback-only setup (127.0.0.1)
- Free rung selection
- Failure handling (fail-closed body)

### 3. Additional Disk Hygiene Rules
- Specific file cleanup (.bba, .frames, .fasm)
- Evidence retention rules
- Disk threshold (10 GB)

## Implementation Plan
1. **Backup current PR branch** 
2. **Compare with origin/main** to identify missing sections
3. **Restore mesh coordination section** from main branch
4. **Merge remaining differences** manually
5. **Verify no lost references** to ledger, agents, etc.

## Command to Verify Differences
```bash
git diff origin/main -- AGENTS.md
git show origin/main:AGENTS.md | wc -l  # Count lines in original
git show HEAD:AGENTS.md | wc -l         # Count lines in PR branch
```

## Acceptance Criteria
- All original sections preserved
- Mesh coordination rules intact
- No loss of legal/reference content
- Clean merge without conflicts