# T27-SOUL-PHD-ORDER -- SOL Constitution Kernel v0.1

This is the owner's order T27-SOL-001 converted into a bounded task contract. It is the scope
fence: work outside it is not part of v0.1 and is not implied by this document.

## Contract

```text
ISSUE:     SOL-001 (sol: implement constitution kernel v0.1 -- vertical prototype)
MILESTONE: M0
GOAL:      Block one rights-violating agent action before execution and produce a
           verifiable, appealable record.
SCOPE:     one norm, one evaluator, one guard, one evidence graph, one ledger entry,
           one appeal flow, tests.
INPUT:     UDHR Articles 1, 3, 7, 8, 12; SOL invariant set v0.1.
OUTPUT:    SOL Constitution Kernel v0.1 (executable specs + tests + evidence artifacts).
STATUS:    ACTIVE, BLOCKING, NO_PAID_CAPACITY_WITHOUT_OWNER_APPROVAL.
```

## Scope freeze

Included: `specs/sol/*.t27`, `docs/sol/SOL.md`, this order, `docs/sol/AUDIT_PACK.md`, and the one
ordered insertion into the UNIVERSAL AGENT PROMPT (section 0, above the prime directive).

Excluded: any change to the compiler, CI, other domains, generated files, external services,
any GitHub issue or PR, any paid capacity, and any claim of legal force. No unrelated files were
changed by this lane. No issue or PR was filed, because the order did not authorise one.

## Artifact map

| Artifact | Purpose |
|---|---|
| `specs/sol/rights_schema.t27` | rights, prohibitions, risk levels, verdicts, roles, data shapes |
| `specs/sol/norm_right_to_life_liberty_security.t27` | the operationalised UDHR norm and the rule predicates |
| `specs/sol/rights_evaluator.t27` | deterministic evaluation, evaluator-role binding |
| `specs/sol/guard.t27` | pre-execution blocking, verdict mapping, action-bound SHA-256 permit |
| `specs/sol/evidence_graph.t27` | seven nodes, six edges, canonical SHA-256 root |
| `specs/sol/decision_ledger.t27` | append-only hash chain, entry verification, external manifest |
| `specs/sol/constitutional_quorum.t27` | 3-of-5 quorum, amendment procedure, separation of powers |
| `specs/sol/appeal.t27` | independent reviewer, suspension of irreversible effects |
| `specs/sol/sol_kernel_test.t27` | end-to-end acceptance gate for SOL-001 |
| `docs/sol/AUDIT_PACK.md` | measured commands, hashes, coverage, defects |

## Acceptance criteria and their executable refutation

| Acceptance criterion | Test that decides it |
|---|---|
| one UDHR-derived norm is machine-readable | `norm_right_to_life_liberty_security.t27`: `invariant "the norm is hard and pinned to its source"` |
| agent action is evaluated before execution | `sol_kernel_test.t27`: `run()` evaluates before `guard::attempt_execution` |
| violating action is blocked | `sol_kernel_test.t27`: `ACCEPTANCE: ...` asserts `DENY`, no permit, `EXEC_BLOCKED` |
| evidence graph and decision ledger are produced | `ACCEPTANCE ...` asserts `ledger_valid`; `evidence_graph.t27` proves root determinism and sensitivity |
| appeal is created | `ACCEPTANCE ...` asserts `appeal_open` and `effects_suspended` |
| hard invariants cannot be silently changed | `constitutional_quorum.t27`: one/two signatures refused; `sol_kernel_test.t27`: rule maker alone refused |
| tests pass | `t27c test-report` per spec and `t27c test-report --all --specs-dir specs/sol` (see audit pack) |
| no unrelated files changed | `git status --short` in the lane; only the paths above appear |

## Stop condition

If pre-execution blocking, immutability of hard invariants, or ledger verifiability could not be
guaranteed, v0.1 would be declared `BLOCKED`, progress saved and the exact missing input
requested. The stop condition is satisfied only when the three acceptance tests above pass with
real exit codes, not when the documents assert success.

## Version

`SOL_VERSION = 1`, `RULES_VERSION = 1`. Changing a hard invariant follows section 6 of `SOL.md`,
not an edit to this file.
