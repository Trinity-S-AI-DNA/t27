## Branch protection and agent workflow

**Core task:** Enforce single source of truth and agent branch discipline.

### Requirements
1. **Branch protection** on `main` and `master`:
   - Require PR reviews (1+)
   - Require status checks to pass
   - Require linear history
   - No force pushes

2. **Agent branch prefix**: `agent/<agent-name>-<task>`
   - Enforced via GitHub branch protection rules or CI check
   - Each agent works in its own worktree

3. **PR-only workflow**: No direct pushes to protected branches

4. **Anchor issue**: Each PR must link to a GitHub issue (`Closes #N`)

### Acceptance criteria
- Branch protection rules active on main/master
- CI check validates `agent/` prefix
- Template for agent PR creation
- Documented in AGENTS.md §17

**Milestone:** M0 — Lab foundation