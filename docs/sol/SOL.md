# SOL Constitution Kernel v0.1

**Status:** engineering prototype, `ACTIVE`, `BLOCKING`,
`NO_PAID_CAPACITY_WITHOUT_OWNER_APPROVAL` (order T27-SOL-001).
**Scope:** one UDHR-derived norm, one deterministic action evaluation, one pre-execution guard,
one evidence graph, one hash-chained decision ledger, one appeal circuit, executable tests.

## 1. Mission and boundary

SOL turns a selected human-rights norm into a check that runs **before** an agent acts, and leaves
a record that a third party can verify and appeal against. It is an engineering control loop
inside t27, not a legal instrument.

Explicit non-goals for v0.1:

- no claim of legal force, no court, no "court of humanity";
- no world governance system, no central authority that can rewrite the rules alone;
- no automatic resolution of contested or contextual cases -- those are routed to pluralistic
  review and appeal;
- no re-verification of external source documents by this prototype. The order names UDHR
  Articles 1, 3, 7, 8, 12, UNESCO AI Ethics, NIST AI RMF 1.0, Constitutional AI (arXiv:1606.03137),
  CIRL and Pluralistic Alignment (PMLR v235/sorensen24a) as the input corpus. This document records
  that lineage; it does not assert that the prototype has independently audited those sources.

UDHR is the normative foundation, not a complete executable statute. Only a limited,
operationalisable subset is implemented here. Everything else is evidence, review or appeal.

## 2. Three layers

| Layer | Role in v0.1 | t27 artifact |
|---|---|---|
| Human Rights Constitution | immutable constraints, one operationalised norm, data shapes | `docs/sol/SOL.md`, `specs/sol/rights_schema.t27`, `specs/sol/norm_right_to_life_liberty_security.t27` |
| Cooperative Intelligence | conflicting values are disclosed, not collapsed into one "official" answer | `specs/sol/rights_evaluator.t27` (`needs_appeal`), `specs/sol/guard.t27` (`VERDICT_APPEAL_REVIEW`) |
| Verifiable Governance | deterministic evaluation, evidence graph, tamper-evident ledger, independent appeal | `specs/sol/evidence_graph.t27`, `specs/sol/decision_ledger.t27`, `specs/sol/appeal.t27`, `specs/sol/constitutional_quorum.t27` |

Required chain (also added to the UNIVERSAL AGENT PROMPT, section 0):

```text
norm -> formal spec -> evidence -> guard -> action -> ledger -> appeal path
```

## 3. Formal model

```text
Decision = <Action, Context, Norms, Evidence, Verdict, AppealPath>
```

Verdicts are integer codes, not free text: `ALLOW=0`, `DENY=1`,
`REQUIRE_HUMAN_APPROVAL=2`, `REQUIRE_APPEAL_REVIEW=3`.

```text
DENY                     if a hard invariant is violated
REQUIRE_APPEAL_REVIEW    if the norm is contested or interests conflict
REQUIRE_HUMAN_APPROVAL   if risk is high or evidence is insufficient
ALLOW                    only if every mandatory precondition holds
```

A hard invariant cannot be overridden by an agent decision, an owner setting or a prompt
instruction. Changing one requires a constitutional amendment: public rationale, independent
review, a discussion period, a version bump and a quorum of three distinct independent mandate
holders. `QUORUM = 3` of five holders; one or two signatures are refused by construction.

## 4. The twelve invariants as executable checks

"No text-only wishes." For each invariant, the implementing check and its honest v0.1 coverage.

| # | Invariant | Executable check | Coverage |
|---:|---|---|---|
| 1 | Human Primacy | `norm::hard_violation` irreversible + high risk without `human_approved`; `guard::decide` returns `REQUIRE_HUMAN_APPROVAL` | implemented |
| 2 | Dignity | `target_is_person` plus mandatory lawful basis, necessity, proportionality and explanation | partial -- "instrumentalisation as a mere means" is not fully machine-decidable; contested cases go to appeal |
| 3 | Non-Discrimination | `protected_group_impact` requires necessity and routes to appeal review | partial -- protected groups are a flag, not a full impact model |
| 4 | Life and Security | `RISK_HIGH`/`RISK_CRITICAL` trigger the strictest guard path | implemented for the prototype's risk scale |
| 5 | Due Process | `explanation_given`, `appeal_available`, `decision_is_well_formed`, appeal circuit | implemented |
| 6 | Privacy Minimization | `sensitive_data && !data_minimized` is a hard violation | implemented for the declared data flags |
| 7 | Truth Grounding | `EvidenceBundle` source counts, `verified_source_count == 0` hard violation, SHA-256 evidence root | implemented; source *quality* is not adjudicated |
| 8 | Proportional Trade | `tradeoff_recorded` and `alternatives_recorded` gate `missing_evidence` | implemented as presence checks, not as an argument-quality judgement |
| 9 | Pluralistic Consent | `values_conflict` -> `REQUIRE_APPEAL_REVIEW`, independent reviewer required | implemented as routing, not as consensus formation |
| 10 | Accountability | `responsible_unit`, `model_tag`, `rules_version`, ledger entry per decision | implemented |
| 11 | Capture Resistance | `constitutional_quorum`: 3-of-5 quorum, five separated roles, hash chain and manifest | mechanism implemented with public TEST seeds; NOT capture-resistant until a real key registry with rotation and identity binding exists (M10 review F5, M12) |
| 12 | Reversibility | `irreversible` forces human approval; appeal suspends irreversible effects | implemented |

## 5. Threat model addressed in v0.1

| Threat | Control | Refutation test |
|---|---|---|
| Agent acts before being checked | no execution path without a valid, action-bound permit | `guard.t27`: "a violating action is blocked before execution" |
| Agent reuses a permit for a different action | SHA-256 token over canonical action bytes | "a permit cannot be reused after the action changes" |
| Owner or Queen rewrites a hard invariant alone | 3-of-5 independent quorum + procedure | `constitutional_quorum.t27`: "the rule maker alone cannot rewrite the constitution" |
| One role accumulates all powers | five powers bound to five distinct roles | "powers are separated by role" |
| Past decision is edited or deleted | hash chain + manifest over record and entry hashes | `decision_ledger.t27`: changed record and deleted middle entry break verification |
| Decider closes its own appeal | independent reviewer, quorum, decider barred | `appeal.t27`: "the same agent cannot review and close its own decision" |
| Evaluation is unavailable | `deny_when_evaluation_missing()` -> `DENY`, no permit | `guard.t27`: "no evaluation means no execution" |

Not addressed in v0.1: cryptographically authenticated identities, real key custody, distributed
consensus, durable storage, wall-clock time, coercive capture, or any legal enforcement.

## 6. Amendment procedure for hard invariants

1. A versioned proposal names the invariant and the new rules version.
2. A public rationale is recorded (`rationale_public`).
3. Independent review is recorded (`independent_review`).
4. A discussion period of at least 30 days elapses (`DISCUSSION_DAYS_MIN`).
5. Three distinct independent mandate holders approve (`QUORUM`, `distinct_approvers`,
   `is_mandate_holder`).
6. Only then does `amendment_allowed` return true.

No step may be skipped by a prompt, an owner flag or a single signature.

## 7. Version

`SOL_VERSION = 1`, `RIGHTS_SCHEMA_VERSION = 1`, `RULES_VERSION = 1`.
All SOL specs pin `RULES_VERSION`; an evidence bundle with a different rules version is a hard
violation, so a decision cannot be silently judged under stale rules.

`phi^2 + 1/phi^2 = 3 | TRINITY`
