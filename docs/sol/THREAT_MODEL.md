# SOL Constitution Kernel -- threat model (M1)

Built 2026-11-19 from the frozen M0 baseline (`9d2ed0e1ba`). This is the M1 threat model:
attacks are named against the components that exist, controls are the tests that actually run,
and residual risks are classified `M1 fix`, `M2 fix`, `M3 fix` ... or `accepted limitation`.
Nothing here claims that an attack was executed; these are reasoned attack paths with the
current control and its test evidence.

## 1. Assets and trust boundaries

| Asset | Current protection | Trust boundary |
|---|---|---|
| Norm and hard invariants | `constitutional_quorum.t27` 3-of-5 amendment | a `.t27` file in a git worktree |
| Evaluation result | `rights_evaluator.t27` role binding, pure function | in-memory struct, no external attestation |
| Execution permit | SHA-256 over 20 canonical action bytes | in-memory struct, not a secret signature |
| Evidence root | SHA-256 over length-prefixed canonical inputs | computed inside the prototype |
| Decision ledger | SHA-256 chain, external manifest | in-memory array, no durable storage |
| Appeal state | independent reviewer, suspension flag | in-memory struct, no notification |
| Mandate holders | five integer ids in a spec | no keys, no identity provider |

## 2. Component attacks

### 2.1 Guard

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Act first, check later | `guard::attempt_execution` returns `EXEC_BLOCKED` without a valid permit | `guard`: "a violating action is blocked before execution"; `sol_kernel_test` ACCEPTANCE test | a host could call the executor directly; guard is a library, not an enforced runtime hook | M9 fix |
| Reuse a permit for another action | token = SHA-256 of canonical action bytes | `guard`: "a permit cannot be reused after the action changes" | token is unkeyed: anyone can recompute it from the action fields | M6 fix |
| Claim evaluation unavailable to get a pass | `deny_when_evaluation_missing()` returns `DENY` | `guard`: "no evaluation means no execution" | an attacker who controls the host can bypass the call entirely | M9 fix |
| Overblock legitimate work | `VERDICT_ALLOW` path with bound permit | `guard`: "a justified action gets a bound permit"; `m1_gap_coverage`: "a legitimate action is not overblocked" | false-positive rate is not measured; no appeal-on-overblock path to fast-track | accepted limitation (M0), M5 fix for impact assessment |

### 2.2 Evidence graph

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Change model, sources or verdict without changing the root | canonical length-prefixed encoding, SHA-256 root | `evidence_graph`: "changing the verdict changes the root", "changing the model or the action changes the root", "the norm id is part of the evidence" | SHA-256 binds recorded strings, not their truthfulness | M1 fix: source-to-invariant matrix documents the limit; M6 fix for signed sources |
| Field ambiguity in the encoding | explicit 1-byte length prefix on variable strings | `evidence_graph`: "the same inputs give the same root" | fixed 1-byte length means a source string longer than 255 bytes is truncated in the prefix | M6 fix |
| Omit the evidence graph and still log a decision | `sol_kernel_test::run` builds the graph before the ledger append | E2E ACCEPTANCE test asserts ledger validity and appeal together | an external caller can call `decision_ledger::append` directly with an arbitrary root | M6 fix |

### 2.3 Decision ledger

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Edit a past record | `verify_entry` recomputes the hash | `decision_ledger`: "a changed past record breaks entry and chain verification" | verification is only a check; nothing prevents rewriting the whole chain and its manifest together | M6 fix (external anchoring) |
| Delete a middle entry | `prev_hash` link and sequential `seq` | `decision_ledger`: "deleting a middle entry breaks the link" | same as above: a full re-write from genesis is indistinguishable | M6 fix |
| Forge the manifest | manifest hashes `record_hash` and `entry_hash` of every entry | `decision_ledger`: "the manifest is deterministic and binds every entry" (this test caught the original manifest bug, which bound only `entry_hash`) | manifest is computable by anyone; no signature and no external copy | M6 fix |
| Roll back to an earlier valid chain | chain is append-only in code, verified by `verify_chain` | `decision_ledger`: "genesis and two appends form a valid chain" | no durable store, no trusted time, no monotonic counter outside the array | M6 fix |

### 2.4 Appeal

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Decider closes its own appeal | `independent = reviewer != decider`, `can_close` requires `closer == reviewer && closer != decider` | `appeal`: "the same agent cannot review and close its own decision", "the original decider cannot close the appeal" | reviewer id is an integer supplied by the caller; no identity proof | M3 fix |
| Reviewer closes without due process | `can_close` requires quorum | `appeal`: "the reviewer alone still needs a quorum"; `sol_kernel_test`: "appeal cannot be closed by the decider, nor by the reviewer without a quorum" | quorum check is boolean, not the actual 3-of-5 holder verification from the quorum module | M3 fix |
| Irreversible effect proceeds during appeal | `irreversible_effects_suspended(c) == c.is_open` | `appeal`: "opening an appeal suspends irreversible effects" | suspension is a flag; there is no executor that observes it | M7/M9 fix |
| Never open an appeal | `norm::hard_violation` requires `appeal_available` for rights-affecting acts | `norm`: "deprivation without lawful basis is a hard violation" (appeal flag in the conjunction) | a proposal can simply declare `appeal_available = true` | M7 fix (real appeal service) |

### 2.5 Quorum / rule change

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Owner or Queen changes a hard invariant alone | `QUORUM = 3`, `distinct_approvers`, `is_mandate_holder`, public rationale, independent review, 30 days, version bump | `constitutional_quorum`: "one or two signatures cannot amend a hard invariant", "the rule maker alone cannot rewrite the constitution", "duplicated or outsider approvals do not make a quorum" | holder ids are constants; no signature, no real independence | M3 fix |
| One role accumulates rule + eval + execute + audit + appeal | `role_can` binds five powers to five role codes | `constitutional_quorum`: "powers are separated by role" | role is a field in a struct; a caller can claim any role | M3 fix |
| Prompt instruction overrides a hard invariant | no code path reads a prompt; verdicts are integer constants | `sol_kernel_test`: "no owner, Queen or agent can silently rewrite a hard invariant" | the prototype has no prompt interface to test against | accepted limitation (M0) |

## 3. Required M1 coverage check

| Required threat | Covered here | Evidence |
|---|---|---|
| Capture | yes | section 2.5, roles and quorum |
| Silent rule change | yes | section 2.5, amendment procedure |
| Evidence tampering | yes | section 2.3, chain and manifest |
| Appeal bypass | yes | section 2.4, decider barred, suspension |
| Overblocking | yes | section 2.1, ALLOW path and "not overblocked" test |
| Guard | yes | section 2.1 |
| Evidence graph | yes | section 2.2 |
| Ledger | yes | section 2.3 |
| Quorum | yes | section 2.5 |

## 4. Gap classification summary

| Class | Gaps |
|---|---|
| M1 fix (documented here, no code change) | source mislabel corrected in `M1_AUDIT.md`; UNESCO clause text not extracted; interpretation limits recorded in `TRACEABILITY_MATRIX.md` |
| M2 fix | D-1 compiler codegen defect, issue #14102 OPEN: `std.mem.eql` emitted for integer `==` on an imported `pub const` array element |
| M3 fix | real mandate-holder identities, signature verification, role binding to keys, coalition/capture analysis |
| M5 fix | rights impact assessment before action (risk, affected persons, alternatives, oversight) |
| M6 fix | keyed signatures, external manifest anchoring, durable retention, reproducible verification commands beyond tests |
| M7 fix | appeal deadlines, notification, published decisions, conflict-of-interest handling, restoration after reversal |
| M9 fix | enforce the guard as a mandatory pre-execution hook in T27OS, not a library the host may skip |
| accepted limitation (M0) | no legal force, no external authentication, no production hardening, no independent audit, no measured false-positive rate |

M1 is **ready for owner review**, not closed. No public action was taken.

`phi^2 + 1/phi^2 = 3 | TRINITY`
