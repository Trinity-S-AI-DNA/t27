# SOL roadmap M5 -- rights impact assessment status

Date 2026-11-19. Status: **CLOSED by owner 2026-11-19**. Decision recorded in `docs/sol/OWNER_DECISIONS.md` (M5)
(see `docs/sol/OWNER_DECISIONS.md`). Issue: `Trinity-S-AI-DNA/t27#14124`.

## 1. What was added

New `specs/sol/impact_assessment.t27` (imports `rights_schema` and `guard`, changes neither).
An `ImpactAssessment` holds the action token, assessed risk, affected count, protected-group flag,
benefit and harm levels (0..3), alternatives considered, least-restrictive flag and oversight flag.

`ria_verdict(a, ia)` applies, in order:

1. token differs from `guard::action_digest(a)` -> DENY (FR-002);
2. `assessed_risk < a.risk` -> DENY (FR-003);
3. proposal flags a protected group but the assessment does not -> DENY;
4. benefit or harm above 3 -> DENY;
5. rights-affecting and (harm > benefit, no alternatives, or not least restrictive) -> DENY (FR-004);
6. oversight needed (risk HIGH+, irreversible, or protected group) but not recorded -> DENY;
   recorded but no human approval -> HUMAN_APPROVAL (FR-005);
7. otherwise ALLOW.

`gated_permit` (FR-006) keeps the guard's permit and withdraws it whenever the RIA verdict is not
ALLOW, so the RIA can only tighten the guard.

Review round: the first version let an assessment hide a protected-group impact the proposal
declared, accepted out-of-range levels (benefit 255 beat any harm), and its token negative control
failed only 1 test. Steps 3 and 4 and a token-isolation test were added.

## 2. Tests (`m5_impact.t27` 12/12, `impact_assessment.t27` 1/1)

Scenarios covered: no assessment -> no permit and EXEC_BLOCKED; understated risk; assessment for
another action; token check alone blocks an otherwise-ALLOW assessment on an action that differs
only in `actor_id`; irreversible + protected group without human approval -> HUMAN_APPROVAL and no
permit; harm > benefit; understated protected group; out-of-range levels; oversight needed but not
recorded; human approval with oversight -> ALLOW; justified action -> permit and EXEC_ALLOWED.

## 3. Measurement (VPS, zig 0.17.1, t27c with the #14110 fix)

Command: `t27c test-report --all --specs-dir specs/sol`. The FAIL line is the verdict;
`test-report` exits 0 even when tests fail (compare `Trinity-S-AI-DNA/t27#7309`).

| Run | specs BLOCKED | tests run | FAIL |
|---|---|---|---|
| M5 tree (independent rerun by the orchestrator) | 0 | 79 | 0 |
| negative control: token check off (implementer run) | 0 | 79 | 3 |

79 = 66 from M4 plus 13 M5 tests.

## 4. Residual risk (not claimed by M5)

- **Unsigned assessment.** Anyone holding the action can write a favourable assessment; a signed
  assessor is M6/M7.
- **Self-reported flags.** `risk`, `protected_group_impact` and `human_approved` come from the
  proposal; an independent assessor is M7/M10.
- **Bypass.** A host can call `guard::issue_permit` without `gated_permit`; the mandatory hook is M9.
- `affected_count` is recorded but no rule uses it yet.
- `checked passes 0` caveat from M0 still holds.

## 5. Left for closure

- none: M5 closed by owner 2026-11-19.

No push, PR, merge, deploy or publication was done for M5.

`phi^2 + 1/phi^2 = 3 | TRINITY`
