# SOL roadmap M7 -- appeal operations status

Date 2026-11-19. Status: **READY FOR OWNER CLOSURE**. M7 stays open until the owner closes it
(see `docs/sol/OWNER_DECISIONS.md`). Issue: `Trinity-S-AI-DNA/t27#14126`.

## 1. What was added

New `specs/sol/appeal_ops.t27`. It imports `appeal`, `constitutional_quorum`, `decision_ledger`
and `tri::crypto` and changes none of them.

| Area | Before (M6) | After (M7) |
|---|---|---|
| Deadlines | none | `REVIEW_DEADLINE_DAYS`; `tick` moves an overdue open case to ESCALATED with a new `ESCALATION_DEADLINE_DAYS` deadline; effects stay suspended |
| Reviewer independence | reviewer != decider | `can_assign`: not the decider, a registered holder, a different role from the decider, not in the conflict set |
| Conflict of interest | decider excluded from quorum | the party set is fixed at `open_ops`, stored in the case, and every party's signature is excluded |
| Quorum message | `case_digest` | `outcome_digest_of`: case digest, outcome, closing day and the party set, so a signature for UPHELD cannot close as OVERTURNED |
| Publication | none | a case closes only when the outcome digest is appended to the decision ledger by the reviewer (`published`) |
| Restoration | none | OVERTURNED sets `restoration_due`; `restore` marks it done; irreversible effects of an overturned decision stay forbidden |
| Duplicate signers | handled in `count_verified` | `count_quorum` counts each holder once |

## 2. Tests (`m7_appeal_ops.t27` 11/11, `appeal_ops.t27` 1 invariant proved)

1. an unanswered case escalates the day after the deadline, stays open and suspended; a second tick is a no-op;
2. a reviewer who is the decider, shares its role or is a party is refused and cannot close;
3. a party's signature does not count toward the closing quorum;
4. the decider's signature never counts;
5. one holder signing three times counts once;
6. OVERTURNED is published to the ledger, restoration is due, effects stay suspended after `restore`, the chain verifies;
7. closure without a matching ledger entry (zero entry, wrong record, wrong day) is refused;
8. honest UPHELD closure publishes the outcome and lets effects proceed;
9. outcome, closing day and the high day byte each change the outcome digest;
10. a quorum signed for UPHELD cannot close the case as OVERTURNED;
11. the party set is fixed at open: a party signature cannot be rescued at close, and the set survives `tick`.

## 3. Measurement (VPS, zig 0.17.1, t27c with the #14110 fix)

Command: `t27c test-report --all --specs-dir specs/sol`. The FAIL line is the verdict;
`test-report` exits 0 even when tests fail.

| Run | specs BLOCKED | tests run | FAIL |
|---|---|---|---|
| M7 tree (independent rerun by the orchestrator) | 0 | 99 | 0 |
| negative control: conflict exclusion off (implementer run) | 0 | 99 | 2 |

99 = 88 from M6 plus 11 M7 tests.

Review round: the first version took the party set from the caller at close time, so a closer
could pass an empty set and count a party's signature. The set is now stored at open and bound
into the signed outcome digest (test 11).

## 4. Residual risk (not claimed by M7)

- **Party set completeness.** Whoever opens the case declares the parties; an omitted party is not
  excluded. An independent registry of interests is M10/M11.
- **Second escalation.** `tick` escalates once; nothing handles a case that is overdue again after
  escalation, and day counters have no wrap guard.
- **Publication is local.** "Published" means appended to the ledger; publishing it off-host is a
  deployment step (M9/M12). Ledger manifest is still limited to 4 entries (see M6).
- `count_quorum` takes a `parties` argument publicly; only `can_close` (with `ops.parties`) decides closure.
- Keys are the TEST seeds. `checked passes 0` caveat from M0 still holds.

## 5. Left for closure

- owner decision: close M7.

No push, PR, merge, deploy or publication was done for M7.

`phi^2 + 1/phi^2 = 3 | TRINITY`
