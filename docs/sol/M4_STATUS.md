# SOL roadmap M4 -- pluralistic governance status

Date 2026-11-19. Status: **CLOSED by owner 2026-11-19**. Decision recorded in `docs/sol/OWNER_DECISIONS.md` (M4)
(see `docs/sol/OWNER_DECISIONS.md`). Issue: `Trinity-S-AI-DNA/t27#14123`.

## 1. What was added

New `specs/sol/pluralism.t27` (imports `rights_schema` and `constitutional_quorum`, changes
neither):

| Requirement | Function | Rule |
|---|---|---|
| FR-001 conflict profiles | `ConflictProfile`, `ContestedDecision`, `weights_valid` | up to 5 profiles (stakeholder, position, right, weight), up to 3 alternatives; no profile weighs more than half of the total |
| FR-002 contested | `is_contested` | two profiles take opposite positions on the same right |
| FR-003 human approval | `pluralism_verdict` | contested and RISK_HIGH or above gives `VERDICT_HUMAN_APPROVAL`, never ALLOW |
| FR-004 alternatives | `record_complete` | a rights-affecting record with zero alternatives gives `VERDICT_DENY` |
| FR-005 no single judge | `settle_allowed`, `distinct_verified_roles` | at least 2 verified Ed25519 reviewer signatures over `decision_digest`, from at least 2 different roles, decider excluded |

`decision_digest` is SHA-256 over every field of the decision at full width (id, risk, decider,
counts, each profile, each alternative, `rights_affecting`). A first version truncated stakeholder,
weight and alternatives to one byte and left out `rights_affecting`; orchestrator review caught it
as a signature-replay hole and the fix added a test for it.

## 2. Tests (`specs/sol/m4_pluralism.t27`, 8/8)

- contested high-risk decision requires human approval, not ALLOW
- contested low-risk and uncontested decisions are allowed
- zero disclosed alternatives is refused
- a single reviewer cannot settle
- two signatures of the same role cannot settle
- two verified reviewers of different roles, not the decider, settle (also: forged signature,
  decider signing, digest of another decision)
- weight cap
- signatures for one decision do not settle a copy with stakeholder, weight or alternative
  changed by +256, or with `rights_affecting` flipped

## 3. Measurement (VPS, zig 0.17.1, t27c with the #14110 fix)

Command: `t27c test-report --all --specs-dir specs/sol`

| Run | specs BLOCKED | tests run | FAIL | exit |
|---|---|---|---|---|
| M4 tree (independent rerun by the orchestrator) | 0 | 66 | 0 | 0 |
| negative control: contested check forced false (implementer run, before the digest fix) | 0 | 65 | 1 | -- |

66 = 58 from M3 plus 8 in `m4_pluralism.t27`.

## 4. Residual risk (not claimed by M4)

- **Same-role test.** Each registered holder has its own role, so "two reviewers of the same role"
  is exercised only as one holder signing twice. A registry with two holders per role would test
  it directly (M11).
- **Low-risk conflicts.** A contested decision below RISK_HIGH is allowed without a human.
- **Stakeholder identity.** Profiles and weights are caller-supplied; who is affected is M5.
- **Keys.** Reviewer keys are the M3 TEST seeds (M6).
- **Overflow.** Weights are u32; a sum past 2^32 traps rather than wraps.
- `checked passes 0` caveat from M0 still holds.

## 5. Left for closure

- none: M4 closed by owner 2026-11-19.

No push, PR, merge, deploy or publication was done for M4.

`phi^2 + 1/phi^2 = 3 | TRINITY`
