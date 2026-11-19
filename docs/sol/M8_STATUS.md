# SOL roadmap M8 -- cooperative policy engine status

Date 2026-11-19. Status: **READY FOR OWNER CLOSURE**. M8 stays open until the owner closes it
(see `docs/sol/OWNER_DECISIONS.md`). Issue: `Trinity-S-AI-DNA/t27#14127`.

## 1. What was added

New `specs/sol/cooperative_policy.t27`. It imports `rights_schema` and `tri::crypto::sha256` and
changes no existing spec. Up to 4 `Candidate`s, each with an `ActionProposal`, a reversible flag,
requested and needed data bitmasks, and benefit and cost levels (0..3) for PERSON, COMMUNITY, AGENT.

1. `acceptable`: levels in range; requested data is a subset of needed data (minimization); on a
   rights-affecting action an AGENT benefit paired with a PERSON cost is refused.
2. `better`: reversible strictly before irreversible; then net benefit (compared by cross-addition,
   no negative values); ties keep the lower index.
3. `choose`: the best acceptable candidate, or `NO_CHOICE`.
4. `make_tradeoff` / `tradeoff_matches`: a record of the chosen index, the cost-bearer mask, and a
   SHA-256 digest over every slot (reversible, both masks, all benefits and costs).
5. `decide`: ALLOW only with a matching record; `NO_CHOICE` gives VERDICT_HUMAN_APPROVAL; a
   mismatched record gives DENY.

## 2. Tests (`m8_cooperative.t27` 7/7, `cooperative_policy.t27` 1 invariant proved)

1. a reversible option wins although the irreversible one scores higher;
2. data beyond what is needed, or a level above 3, is refused before scoring;
3. the trade-off record names the cost bearers; a hidden or wrong mask is refused;
4. an agent benefit bought with a person cost loses on a protected right;
5. nothing acceptable gives NO_CHOICE and VERDICT_HUMAN_APPROVAL;
6. ranking is deterministic and ties go to the lower index, in either order;
7. changing any cost, benefit, reversibility or data mask changes the digest; the stale record is refused.

## 3. Measurement (VPS, zig 0.17.1, t27c with the #14110 fix)

Command: `t27c test-report --all --specs-dir specs/sol`. The FAIL line is the verdict;
`test-report` exits 0 even when tests fail.

| Run | specs BLOCKED | tests run | FAIL |
|---|---|---|---|
| M8 tree (independent rerun by the orchestrator) | 0 | 106 | 0 |
| negative control: reversibility preference off (implementer run) | 0 | 106 | 2 |

106 = 99 from M7 plus 7 M8 tests.

## 4. Residual risk (not claimed by M8)

- **Not wired to the guard.** `decide` picks an option; the chosen proposal must still pass
  `guard`, the impact assessment and the evidence seal. That wiring is M9.
- **Self-reported levels.** Benefits, costs and data masks come from whoever builds the candidates;
  the signed assessment (M6) covers one action, not the candidate set.
- **Strict FR-004.** Any AGENT benefit with any PERSON cost on a rights-affecting action is refused,
  even a trivial one. Communities are not weighed against persons.
- **Fixed size.** At most 4 candidates.
- `checked passes 0` caveat from M0 still holds.

## 5. Left for closure

- owner decision: close M8.

No push, PR, merge, deploy or publication was done for M8.

`phi^2 + 1/phi^2 = 3 | TRINITY`
