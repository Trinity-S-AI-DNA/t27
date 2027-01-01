# Branch push policy

**Rule:** no direct push, merge, reopen of PR #14487, or edit of CI workflows to any protected branch without explicit GO from the repository administrator.

## Protected branches (no push without GO)

| Branch | Protection source | Notes |
|--------|-------------------|-------|
| `main` | GitHub branch protection | Status check `Check L1 TRACEABILITY` required |
| `master` | Policy-only (this file) | GitHub protection OFF — default branch, unprotected at platform level |
| `fix/remove-notebook-sync` | Policy-only | Feature branch under review |

## Platform verification

- `main`: protected via GitHub branch protection API (`required_status_checks` with context `Check L1 TRACEABILITY`).
- `master`: `Branch not protected` (HTTP 404 from GitHub protection API). Default branch per `defaultBranchRef`.
- `main` (8eb803012e) and `master` (ac6e2574c2df) point to **different commits** — they have diverged.

Any change to this list must be committed to an `agent/*` branch and approved by the administrator.
