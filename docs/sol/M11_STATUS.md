# SOL roadmap M11 -- constitutional upgrade path status

Date 2026-11-19. Status: **READY FOR OWNER CLOSURE**. M11 stays open until the owner closes it
(see `docs/sol/OWNER_DECISIONS.md`). Issue: `Trinity-S-AI-DNA/t27#14129`.

## 1. What was added

New `specs/sol/constitutional_upgrade.t27`. It imports `rights_schema`, `constitutional_quorum`
and `tri::crypto` (SHA-256, Ed25519) and changes none of them.

| Step | Before (M3) | After (M11) |
|---|---|---|
| Proposal | `Amendment` with caller booleans | `UpgradeProposal`: amendment, `rationale_digest`, `proposed_day`, `review_closed_day`, `prev_rules_digest`, audit signature |
| Public rationale | `rationale_public: bool` | non-zero rationale digest, bound into `proposal_digest` |
| Review period | `discussion_days` written by the proposer | `review_closed_day - proposed_day >= 30`, from recorded days |
| Quorum | three verified signatures | unchanged, still required (`amendment_allowed`) |
| Independent audit | `independent_review: bool` | Ed25519 signature over `proposal_digest` by an AUDITOR who is neither the proposer nor a verified approver |
| Versioning | `new > old` | `RulesVersion` chain: `new == current + 1`, `prev_rules_digest == current.digest`; `enact` hashes previous digest, proposal digest and new version |
| Entrenchment | any valid target | `INV_HUMAN_PRIMACY` cannot be amended, whatever the signatures |

## 2. Tests (`m11_upgrade.t27` 11/11, `constitutional_upgrade.t27` 1 invariant proved)

1. an honest staged amendment is enacted and a second one chains on it;
2. no rationale digest: refused;
3. review too short: refused although `discussion_days` claims 30;
4. audit by one of the approvers: refused;
5. audit by the proposer: refused;
6. audit by a non-auditor: refused;
7. missing or tampered audit signature: refused;
8. a skipped rules version: refused;
9. a stale previous digest: refused;
10. an entrenched target with full quorum and audit: refused;
11. any field edit after the audit was signed: refused.

## 3. Reproducible verification

```
t27c test-report --all --specs-dir specs/sol
```

Expected lines: `specs BLOCKED 0`, `tests run 125`, `FAIL 0`. The FAIL line is the verdict:
`test-report` exits 0 even when tests fail.

| Run | specs BLOCKED | tests run | FAIL |
|---|---|---|---|
| M11 tree (independent rerun by the orchestrator, VPS) | 0 | 125 | 0 |
| negative control: audit check disabled (`false and`, implementer run) | 0 | 125 | 2 |

125 = 114 from M9 part 1 plus 11 M11 tests.

## 4. Residual risk (not claimed by M11)

- **No trusted time.** Review days are recorded numbers; a timestamp authority is M12.
- **Rationale publication.** The digest proves a rationale text exists, not that it was published;
  publication needs owner approval (M10).
- **One auditor, TEST keys.** Only holder 404 can audit; production keys and a second auditor: M12.
- **Silent refusal.** A refused `enact` returns the current version; callers compare versions.
- An auditor listed among approvals with a bad signature is not treated as an approver (the bad
  signature does not count toward quorum either).
- `checked passes 0` caveat from M0 still holds.

## 5. Left for closure

- owner decision: close M11.

No push, PR, merge, deploy or publication was done for M11.

`phi^2 + 1/phi^2 = 3 | TRINITY`
