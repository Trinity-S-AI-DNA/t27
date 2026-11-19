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
| Decider closes its own appeal | `independent = reviewer != decider`, `can_close` requires `closer == reviewer && closer != decider` | `appeal`: "the same agent cannot review and close its own decision", "the original decider cannot close the appeal" ; M3: closure also needs 3 verified Ed25519 holder signatures over `case_digest`, decider excluded (`m3_capture`: "the decider's own signature is excluded from its appeal quorum") | reviewer and closer ids still come from the caller; the signatures do not prove who pressed close | M3 fixed (signatures); M7 (closer identity) |
| Reviewer closes without due process | `can_close` requires quorum | `appeal`: "the reviewer alone still needs a quorum"; `sol_kernel_test`: "appeal cannot be closed by the decider, nor by the reviewer without a quorum" ; M3: `quorum_ok` removed; `count_verified(case_digest, approvals, decider) >= APPEAL_QUORUM` (`m3_capture`: "an appeal quorum signed for another case does not close this one") | keys come from public TEST seeds | M3 fixed; M6 (key custody) |
| Irreversible effect proceeds during appeal | `irreversible_effects_suspended(c) == c.is_open` | `appeal`: "opening an appeal suspends irreversible effects" | suspension is a flag; there is no executor that observes it | M7/M9 fix |
| Never open an appeal | `norm::hard_violation` requires `appeal_available` for rights-affecting acts | `norm`: "deprivation without lawful basis is a hard violation" (appeal flag in the conjunction) | a proposal can simply declare `appeal_available = true` | M7 fix (real appeal service) |

### 2.5 Quorum / rule change

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Owner or Queen changes a hard invariant alone | `QUORUM = 3`, `distinct_approvers`, `is_mandate_holder`, public rationale, independent review, 30 days, version bump | `constitutional_quorum`: "one or two signatures cannot amend a hard invariant", "the rule maker alone cannot rewrite the constitution", "duplicated or outsider approvals do not make a quorum" ; M3: approvals are Ed25519 signatures over `amendment_digest`, verified against the registered key (`m3_capture`: single holder, two colluders, forged bit, replay, outsider) | keys come from public TEST seeds; three colluding holders can still amend, by design | M3 fixed; M6 (key custody), M4 (coalition diversity) |
| One role accumulates rule + eval + execute + audit + appeal | `role_can` binds five powers to five role codes | `constitutional_quorum`: "powers are separated by role" ; M3: `role_of(id)` binds each registered holder to one role (`m3_capture`: "one role cannot hold two powers") | the id-to-role-to-key registry is a constant in source; changing it is an ordinary commit | M3 fixed; M11 (registry upgrade path) |
| Prompt instruction overrides a hard invariant | no code path reads a prompt; verdicts are integer constants | `sol_kernel_test`: "no owner, Queen or agent can silently rewrite a hard invariant" | the prototype has no prompt interface to test against | accepted limitation (M0) |

### 2.6 Pluralistic governance (M4)

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| One stakeholder dominates a contested decision | `weights_valid`: no profile weighs more than half of the total | `m4_pluralism`: weight-cap test | weights are caller-supplied; nothing proves who a stakeholder is | M4 fixed; M5 (affected-person assessment) |
| Kernel silently picks a winner in a high-risk conflict | `is_contested` + `pluralism_verdict` returns `VERDICT_HUMAN_APPROVAL` at RISK_HIGH or above | `m4_pluralism`: contested high-risk test; negative control (contested check forced false) fails 1 test | a contested decision below RISK_HIGH is allowed without a human | M4 fixed; accepted limitation |
| Decision hides its alternatives | `record_complete` refuses a rights-affecting record with zero alternatives | `m4_pluralism`: zero-alternatives test | an alternative is an id; its quality is not checked | M4 fixed; M8 (trade-offs) |
| One final judge settles a dispute | `settle_allowed`: 2 verified Ed25519 reviewers over `decision_digest`, 2 distinct roles, decider excluded | `m4_pluralism`: single reviewer, same holder twice, forged signature, decider, other decision, digest-field replay (+256 stakeholder, weight, alternative; `rights_affecting`) | each holder has its own role today, so "same role" is tested only as one holder signing twice; keys are TEST seeds | M4 fixed; M6 (keys), M11 (registry) |

### 2.7 Rights impact assessment (M5)

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Rights-affecting action runs with no assessment | `gated_permit` issues a permit only when `ria_verdict` and `guard::issue_permit` both give ALLOW | `m5_impact`: no assessment -> no permit, EXEC_BLOCKED | a host that calls `guard::issue_permit` directly skips the RIA | M5 fixed; M9 (mandatory hook) |
| Assessment reused for another action | `action_token` must equal `guard::action_digest` of the proposal | `m5_impact`: another-action test, token-isolation test; negative control (token check off) fails 3 tests | -- | M5 fixed |
| Assessment understates risk or protected-group impact | DENY when `assessed_risk < a.risk` or `a.protected_group_impact` and not `ia.protected_group` | `m5_impact`: understated risk, understated protected group | the proposal's own flags can still understate; nobody independent fills them | M5 fixed; M7/M10 (independent assessor) |
| Disproportionate or unnecessary restriction | DENY when harm > benefit, no alternatives, not least restrictive, or a level is above 3 | `m5_impact`: harm > benefit, out-of-range levels | levels are self-reported integers; the assessment is unsigned | M5 fixed; M6 (signed assessment) |
| Irreversible or protected-group action without a human | oversight required; HUMAN_APPROVAL until `human_approved` | `m5_impact`: irreversible + protected group without approval | `human_approved` is a caller flag, not a verified signature | M5 fixed; M7 |

### 2.8 Evidence hardening (M6)

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Rewrite the whole chain and recompute the manifest (rows "Edit a past record", "Delete a middle entry", "Forge the manifest") | `verify_manifest` needs an auditor Ed25519 signature over root, length, rules version, signer | `m6_evidence`: rewritten chain refused; negative control (signature skipped) fails 2 tests | an attacker holding the auditor key can re-sign; keys are TEST seeds | M6 fixed; M11/M12 (custody) |
| Drop tail entries (roll back) | the signed length must equal the chain length | `m6_evidence`: dropped tail refused even with root and length recomputed | a whole older signed manifest can be replayed if nobody keeps the newest one | M6 fixed; M9/M12 (off-host copy) |
| Swap a field of the signed record | every manifest field is in the digest | `m6_evidence`: root, length, rules version, signer, signature each bound | -- | M6 fixed |
| Edit an impact assessment after review | evaluator signature over every field; `sealed_permit` | `m6_evidence`: edited `affected_count` blocks the permit; non-evaluator or zero signature gives no permit | the evaluator can still sign a bad assessment | M6 fixed; M7/M10 |
| Prune recent evidence | `prune_allowed` keeps the newest `RETENTION_MIN_ENTRIES` | `m6_evidence`: pruning inside the window refused | counts entries, not days; no durable store | M6 fixed; M12 |
| Ledger longer than 4 entries | none | none | `decision_ledger::manifest` 512-byte buffer overruns | open; separate issue |

### 2.9 Appeal operations (M7)

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Stall an appeal forever | review deadline, `tick` escalates; effects suspended until closure | `m7_appeal_ops`: escalation test | one escalation only | M7 fixed |
| Decider picks a friendly reviewer | `can_assign`: not decider, registered, different role, not a party | `m7_appeal_ops`: reviewer assignment test | same-role check is coarse; colluding roles possible | M7 fixed; M10 |
| A party votes on its own case | party set fixed at open, bound into the outcome digest, excluded in `count_quorum` | `m7_appeal_ops`: party signature, fixed-at-open tests; negative control fails 2 | the opener can omit a party | M7 fixed; M10/M11 |
| Close quietly without a record | closure requires the outcome digest appended to the ledger by the reviewer | `m7_appeal_ops`: unpublished outcome refused | ledger is local | M7 fixed; M9/M12 |
| Reuse a quorum for the opposite outcome | outcome and closing day in the signed digest | `m7_appeal_ops`: UPHELD signature cannot close OVERTURNED | -- | M7 fixed |
| Overturned decision keeps its effect | `restoration_due`, `restore`; irreversible effects forbidden after overturn | `m7_appeal_ops`: overturn test | restoration is a flag; the real undo is in the host (M9) | M7 fixed; M9 |

### 2.10 Cooperative policy (M8)

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Prefer an irreversible action for a higher score | `better` ranks reversible strictly first | `m8_cooperative`: reversible wins; negative control fails 2 | reversibility is a caller flag | M8 fixed; M9 |
| Collect more personal data than the purpose needs | requested mask must be a subset of the needed mask | `m8_cooperative`: over-collection refused | the needed mask is self-declared | M8 fixed; M10 |
| Hide who pays for a choice | trade-off record with cost-bearer mask and digest over all candidates | `m8_cooperative`: hidden or wrong mask refused, stale record refused | levels are self-reported | M8 fixed; M6 (signing) |
| Agent interest overrides a person's protected right | `agent_over_person` refuses the candidate | `m8_cooperative`: agent-over-person test | communities not weighed against persons | M8 fixed |
| Pick the least bad when all options are unacceptable | NO_CHOICE gives VERDICT_HUMAN_APPROVAL | `m8_cooperative`: nothing acceptable | -- | M8 fixed |

### 2.11 T27OS pre-execution hook (M9 part 1)

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Run an approved command, network or spawn tool with no rights check | `hook_decide` asks `evidence_seal::sealed_permit` for every trust-critical call | `m9_hook`: no signed assessment gives DENY_SOL; negative control (permit skipped) fails 4 | the host still calls `native_policy::decide` directly until part 2 rewires `native_agent` and `native_swarm` | M9 part 1 fixed; M9 part 2 |
| Use a SOL record to loosen a native denial | the hook returns any non-ALLOW native decision unchanged | `m9_hook`: monotone sweep over 6 policies, 5 calls, every tool id | -- | M9 fixed |
| Execute while the decision is under appeal | DEC_HOLD_APPEAL unless `irreversible_effects_allowed` (UPHELD) | `m9_hook`: open, UPHELD, OVERTURNED | appeal state is supplied by the caller | M9 fixed; M9 part 2 |
| Forge an impact assessment to get a permit | Ed25519 check inside `sealed_permit` | `m9_hook`: tampered assessment gives DENY_SOL | `evaluation` and `evaluator_role` are trusted as supplied | M9 fixed; M10 |
| Recorded human approval ignored | hook holds (HOLD_HUMAN) while `evaluation.needs_human` is set | `m9_hook`: approval test | may over-hold; how approval is carried is decided in part 2 | M9 part 2 |
| Skip the hook by calling native decide (part 2, #14131) | `agent_request_tool` and `swarm_assign` decide only with `hook_decide`; no `decide(` call left | `m9_wire` 9/9; negative control (hook given a clean call) fails 2-3 | -- | M9 part 2 fixed |
| Pass a clean SOL call unrelated to the tool run | `Request.tool` bound and checked (wave 2a, #14132) | `m10_wave2a` | the caller still builds the call; with TEST seeds anyone can sign one (F5) | M10 wave 2a fixed; M12 |

### 2.12 Constitutional upgrade path (M11)

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Rush an amendment by declaring `discussion_days = 30` | review period computed from recorded `proposed_day` and `review_closed_day` | `m11_upgrade`: short review refused although discussion_days says 30 | days are recorded numbers, no trusted clock | M11 fixed; M12 |
| Amend without a published reason | non-zero `rationale_digest` bound into the proposal digest | `m11_upgrade`: no rationale refused | the digest proves a text exists, not that it was published | M11 fixed; M10 |
| Self-audit by a signer or the proposer | audit must be a verified AUDITOR signature over the proposal digest, by neither the proposer nor a verified approver | `m11_upgrade`: approver, proposer, non-auditor, missing and tampered audit refused; negative control (audit check off) fails 2 | one registered auditor; TEST keys | M11 fixed; M12 |
| Replay or fork the rules history | `new = current + 1`, `prev_rules_digest == current.digest`, enacted digest chains both | `m11_upgrade`: version skip and stale digest refused, chained second enactment | a refused `enact` returns `current`; callers compare versions | M11 fixed |
| Remove human primacy with a full quorum | `is_entrenched(INV_HUMAN_PRIMACY)` refuses unconditionally | `m11_upgrade`: entrenched target refused with quorum and audit | the entrenched set itself is fixed in code | M11 fixed |
| Edit a proposal after the audit | proposal digest covers amendment, rationale, days, previous digest | `m11_upgrade`: field edit after signing refused | -- | M11 fixed |

### 2.13 Execution permit (M10 remediation wave 1, review F1-F4)

| Attack | Current control | Executable evidence | Residual risk | Class |
|---|---|---|---|---|
| Build a permit record by hand (F1) | `permit_seal::SignedPermit`: Ed25519 signature by the Kernel signer (holder 303) over request digest, verdict, signer | `m10_permit`: zero signature, evaluator-key signature, legacy guard token refused; negative control (signature check off) fails 2 | TEST seed key (F5); `guard::ExecutionPermit` remains a legacy, non-authoritative path | M10 fixed; M12 |
| Pass a clean evaluation of another action (F2, F3 evaluation part) | the Kernel computes the evaluation from the request (`rights_evaluator::evaluate`); no caller Evaluation or role | `m10_permit`: relabelled permit refused; `m9_hook` updated | evidence bundle still comes from the requester | M10 fixed; M12 |
| Reuse one permit on many targets or many times (F4) | request digest binds action, evidence, target, payload digest, nonce, expiry; `execute` consumes the nonce, 16-entry set fails closed | `m10_permit`: target swap, payload swap, replay, expiry refused | `today` is caller-supplied; the hook decides but does not consume nonces | M10 fixed; M9 part 2 |
| Skip the appeal hold by `under_appeal = false` (F3 appeal part) | flag removed; the hook holds when the call's appeal record names this request digest | `m10_wave2a`: open appeal held, other request's appeal ignored | the caller can omit the appeal record | M10 wave 2a fixed; registry later |
| Use a clean call made for another tool (F3) | `Request.tool` in the signed digest; trust-critical tool must match | `m10_wave2a`: tool mismatch DENY_SOL; negative control fails 1 | non-trust-critical tools not bound | M10 wave 2a fixed |
| Replay quorum signatures across appeal cases (F8) | `case_digest` over every field, length-prefixed, full-width id hash | `m10_wave2a`: parties and late id bytes change the digest; negative control fails 1 | -- | M10 wave 2a fixed |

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
| M3 fix (done, see `M3_STATUS.md`) | holder identities bound to roles and Ed25519 keys, signature verification on amendments and appeal closure, capture tests; left: key custody (M6), coalition diversity (M4), registry upgrade (M11) |
| M4 fix (done, see `M4_STATUS.md`) | conflict profiles with a weight cap, human approval for contested high-risk decisions, mandatory disclosed alternatives, two-role verified review; left: stakeholder identity (M5), low-risk contested decisions run without a human |
| M5 fix (done, see `M5_STATUS.md`) | rights impact assessment bound to the action digest gates the permit: risk and protected-group understatement refused, proportionality, alternatives, oversight; left: unsigned assessment (M6), caller-set `human_approved` (M7), bypass by calling the guard directly (M9) |
| M6 fix (done, see `M6_STATUS.md`) | auditor-signed manifest (root, length, rules version, signer), evaluator-signed impact assessment, entry-count retention, documented reproducible command; left: 4-entry manifest buffer in `decision_ledger`, unkeyed action token and 1-byte evidence length prefix (rows above), TEST keys (M11/M12), publishing the manifest off-host (M9/M12), trusted time |
| M7 fix (done, see `M7_STATUS.md`) | deadlines with escalation, independent reviewer by role, party set fixed at open and excluded from quorum, outcome digest published to the ledger, restoration after overturn; left: notification, declared (not verified) party set, second escalation, off-host publication |
| M8 fix (done, see `M8_STATUS.md`) | cooperative choice among candidates: reversible first, data minimization, person over agent on protected rights, digest-bound trade-off record, NO_CHOICE escalates to a human; left: not wired to the guard (M9), self-reported levels |
| M9 fix (parts 1 and 2 done, see `M9_STATUS.md`) | `hook_decide` composes `native_policy::decide` with the SOL permit and appeal state and only tightens; `native_agent` and `native_swarm` call only the hook (#14131); left: the `SolCall` is caller-built and not bound to the tool, appeal state from the caller, human approval carriage |
| M11 fix (done, see `M11_STATUS.md`) | staged amendment: rationale digest, review period from recorded days, independent signed audit, versioned rules chain, entrenched human primacy; left: trusted time, publication of the rationale (M10), production keys and a second auditor (M12) |
| accepted limitation (M0) | no legal force, no external authentication, no production hardening, no independent audit, no measured false-positive rate |

M1 is **ready for owner review**, not closed. No public action was taken.

`phi^2 + 1/phi^2 = 3 | TRINITY`
