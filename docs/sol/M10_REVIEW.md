# SOL roadmap M10 -- independent pre-audit review

Date 2026-11-19. Reviewer: an AI agent (Claude), acting as an adversarial reader.
This is an AI pre-audit, NOT an independent human audit and NOT a publication.
It does not replace the external audit that M10 calls for.

## 1. Scope and method

Read in full (specs/sol/): guard, constitutional_quorum, appeal_ops, evidence_seal,
t27os_hook, constitutional_upgrade, rights_schema, rights_evaluator,
impact_assessment, decision_ledger, appeal. Read in part: norm_right_to_life_liberty_security
(1-140), evidence_graph (1-80), sol_kernel_test (1-60), m9_hook (1-120),
m6_evidence (1-60), pluralism (1-120), specs/t27os/native_policy (tool_class, decide).
Test names only: m3, m5, m6, m7, m9, m11.
Docs read: THREAT_MODEL, TRACEABILITY_MATRIX, OWNER_DECISIONS, SOL, AUDIT_PACK,
M7_STATUS, M9_STATUS, M11_STATUS.

Not read (see section 5): m4_pluralism, m8_cooperative, cooperative_policy, rest of
pluralism, M0-M6 and M8 docs, most m* test bodies.

Method: read the code, compare to the doc claim, then write attack probes as .t27
specs and run them with `t27c test-report` on the VPS under /tmp/agent-work/ (copy of
specs/sol only). A probe asserts that the ATTACK succeeds; a passing probe is a
confirmed defect. 9 of 9 authorization probes (P1-P9) passed, i.e. all nine attacks
work. Two edge-input probes aborted (F12). Probes were removed from the VPS afterwards;
nothing was added to this lane except this file. Caveat: the test runner exits 0 even on
FAIL and reports "counting build did not compile" (assert counts unmeasured), so the
FAIL/pass lines were the verdict. Release-build overflow semantics were not examined.

## 2. Findings

Severity: high = the stated guarantee can be defeated by an unprivileged caller;
medium = a guarantee is weakened or an operational failure is reachable;
low = hygiene. Lines are those of the files at the lane head.

| id | sev | file:line | claim checked | what actually happens | concrete attack / failing input | suggested fix |
|----|-----|-----------|---------------|-----------------------|---------------------------------|---------------|
| F1 | high | guard.t27:104-126 (issue_permit, can_execute) | Only the Kernel can issue an ExecutionPermit; no permit, no execution | The token is an unkeyed SHA-256 of the action bytes. `can_execute` only recomputes it. Any caller can build the struct. | Build `ExecutionPermit{issued=true, verdict=ALLOW, token=action_digest(a)}` for `violating_action`; `attempt_execution` returns EXEC_ALLOWED (probe P1). | Signed or keyed permit verified by the executor; or make issuance the only constructor at runtime (host-enforced gate). |
| F2 | high | guard.t27:104-117 | A permit follows from an evaluation of THIS action by an evaluator | The Evaluation is not bound to the action digest; `evaluator_role` is a caller-supplied u8. | `issue_permit(violating, clean_eval_of_compliant, ROLE_EVALUATOR).issued == true` (probe P2). | Put the action digest inside the Evaluation, sign it, and check it in `issue_permit`. |
| F3 | high | t27os_hook.t27:22-29, 43-54 | The T27OS hook composes native policy with the sealed permit and appeal state | The hook trusts caller inputs: `evaluation`, `evaluator_role`, `under_appeal`, and the action's own `rights_affecting`/`irreversible` flags. The assessor signature covers only the impact assessment, not the evaluation. The appeal is not bound to the action. The hook is not wired: native_agent and native_swarm still call `native_policy::decide` directly (M9 part 2 open). | Fabricated clean Evaluation plus a valid evaluator-signed assessment makes the hook ALLOW a violating RUN_COMMAND where the honest evaluation gives DENY_SOL (probe P4). `under_appeal=false` skips HOLD_APPEAL for an open case (probe P5). A non-command tool declaring `rights_affecting=false` avoids trust_critical. | Derive flags and appeal state inside the hook from signed, action-bound data; wire the hook as the only call path. |
| F4 | high | guard.t27:40-63 (action_bytes) | A permit authorizes one action | The permit covers abstract fields only: no target id, payload, nonce or expiry. One permit covers any number of executions and any target of that kind. `human_approved` and `risk` are self-declared. | Reuse one permit for 1000 executions on different targets (probe P3). | Bind the permit to a concrete request digest, a nonce and an expiry; make it single-use at the executor. |
| F5 | high | constitutional_quorum.t27:62-77 (key_of, test_seed) | Quorum, auditor and evaluator signatures are unforgeable (invariant 11 "implemented") | Every key is derived from a public `test_seed(id)`. There is no production key registry. The five holders 101/202/303/404/505 are hardcoded, cannot be rotated or amended, and nothing ties them to distinct real entities. The docs say key custody is out of scope yet mark the invariant implemented. | Anyone signs as holders 101, 202, 404 and gets a valid 3-of-5 quorum (probe P7 uses these seeds). All signature-based protections (quorum, auditor, assessor, appeal) collapse. | Registry of real public keys with rotation, bound to distinct entities; remove test seeds from any non-test path; say "NOT implemented" until then. |
| F6 | medium | constitutional_quorum.t27:134-145; constitutional_upgrade.t27 | Approvers approve THE proposal | Approvers sign only `amendment_digest`, which excludes `rationale_digest`, the review days and `prev_rules_digest`. Only the single auditor signs `proposal_digest`. The Amendment carries no content (only `target_invariant`), so what the invariant becomes is not signed. `proposer` is self-declared, so proposer-exclusion and auditor != proposer can be evaded with proposer=0. | The same approvals validate two proposals with different rationale and review days (probe P8). | Approvers sign the full proposal digest; Amendment carries the new text hash; proposer taken from a signature, not a field. |
| F7 | medium | constitutional_upgrade.t27 (enact); rights_evaluator | Enacting an amendment changes the rules the Kernel applies; "a hard invariant cannot be overridden by an owner setting" | `enact` returns a RulesVersion struct only. `RULES_VERSION` stays a compile-time const. Invariants live in source and change by an ordinary commit. | After an enact producing version 2, the evaluator still evaluates under version 1 (probe P9). | Make the evaluator take the rules version as an input checked against the enacted chain, or restate the claim as "documented procedure only". |
| F8 | medium | appeal.t27:43-57 (case_digest) | A case digest identifies the case; quorum signatures are bound to it | It hashes only `decision_digest` + `case_id`, truncated at 64 bytes. It omits decider, reviewer and opener. appeal_ops adds parties to the outcome digest but not decider or reviewer. | Two cases with differing decider/reviewer/opener, or with ids differing after byte 64, get identical digests; signatures replay across cases and roles (probe P6). | Hash all case fields with length prefixes, no truncation. |
| F9 | medium | appeal_ops.t27:132-139 (published), 165-176 (can_close) | A case closes only after its outcome is published in the ledger | `prev` is caller-supplied and not checked against the real ledger head or a signed manifest. No inclusion proof. | A case closes UPHELD against a self-made prev entry; `irreversible_effects_allowed` then returns true (probe P7). | Verify against the signed head and an inclusion proof. |
| F10 | medium | appeal_ops.t27:63, 77-90, 200-213; appeal.t27 | Deadlines and escalation prevent a stalled appeal; restore is checked | `tick` escalates once; the check at L79 makes any later tick a no-op. ESCALATED only sets a flag; the reviewer is not reassigned. `today` is caller-supplied (no trusted clock), so passing a smaller `today` hides overdue status. `parties` is declared by the opener or decider, so an empty set means no conflict. `restore` only sets a flag. The legacy `appeal::irreversible_effects_allowed` is `!is_open`, so effects are allowed after an overturn. | A case stays open forever; conflicted reviewer declared with empty parties; restore claimed with nothing restored. | Second-level escalation with reviewer reassignment; trusted clock input; party set derived from the ledger; verify restoration. |
| F11 | medium | evidence_seal.t27:108-118 (verify_manifest) | Ledger rollback is detected | Any previously signed (chain prefix, manifest) pair verifies. No monotonic counter, timestamp or newest-manifest pointer. Single auditor key. The docs admit this only partly. | Truncate the chain back to an old signed length; verification still passes. | Signed monotonic counter anchored outside the ledger (witness or timestamp service); multiple auditors. |
| F12 | medium | evidence_seal.t27:169-173; appeal_ops.t27:63; decision_ledger.t27 (manifest); evidence_graph.t27 (fingerprint) | Edge inputs are handled | `prune_allowed(10, 4294967295)` computes `keep_from + RETENTION_MIN_ENTRIES` and fails both `== true` and `== false`, so it traps. `open_ops` with `today=4294967290` (`today + 30`) behaves the same. `decision_ledger::manifest` on a 5-entry chain aborts (`verify_chain` on 5 passes), so signed manifests cap at 4 entries (512-byte buffer; docs list it as open). `evidence_graph::fingerprint` has a 256-byte buffer and a 1-byte length prefix, so a long `model_tag` overflows. `prune_allowed` is only a predicate; real pruning would break `verify_chain` and the signed manifest (no checkpoint design). | Large `today` or `keep_from`; a ledger of 5 entries; a model_tag over 255 bytes. A trap in a guard path is a denial of service, or a bypass if the host fails open. | Checked arithmetic; chunked manifests or a Merkle root; length-checked fingerprint; design checkpoints before claiming pruning. |
| F13 | low | norm_right_to_life_liberty_security.t27:61-66 (needs_human); rights_evaluator | Human approval path and evaluator independence | `needs_human` is true for high risk or irreversible regardless of `human_approved`, so no HUMAN_APPROVAL to ALLOW path exists: those actions can never get a permit (M9 docs call this over-hold), which pressures hosts to bypass the Kernel. `evaluate` never compares `a.actor_id` or `a.role` with the evaluator, so self-evaluation is possible. Evidence counts (`verified_source_count`) are self-declared. | An agent evaluates its own action; a host that needs high-risk work routes around SOL. | Add an explicit approval verdict path with a signed approver; reject actor == evaluator; derive counts from verified sources. |

Totals: 5 high (F1-F5), 7 medium (F6-F12), 1 low (F13). F1 to F5 share one root:
authorization is by self-declared data, not by verifiable credentials.

## 3. Claims in the docs that the code does not support

- SOL.md section 3: "A hard invariant cannot be overridden by an agent decision, an owner
  setting or a prompt instruction". Invariants are source constants (F7), and the
  authorization layer is forgeable (F1-F3, F5).
- SOL.md section 4, invariant 11 marked "implemented", and "no step may be skipped".
  Signatures use public test seeds (F5); the host may skip the hook (F3).
- SOL.md and THREAT_MODEL reference `distinct_approvers` and `quorum_ok`; these no longer
  exist (`count_verified` replaced them). Doc rot hides what is actually checked.
- EvidenceGraph "seven nodes and six edges": these are constants; the root hashes source
  counts, not source identities or the evaluation.
- TRACEABILITY and THREAT_MODEL mark risks "M3 fixed" or "M7 fixed" that rest on signatures
  from public test keys (F5).
- M7 "stall an appeal forever: fixed": escalation is a flag with no second path (F10).
- "Roll back: fixed": an old signed manifest replays (F11).
- "restore" and "restoration": flags only (F10).
- Threat model 2.1 "Act first, check later" classed as an M9 fix, but the hook is not
  wired (F3). The M9 doc itself says "the guard is a hook the host may skip".
- "Prune recent evidence: fixed": pruning is not implemented, only a predicate that can
  trap (F12).

## 4. Test gaps

A passing test that would still pass if the check were removed, or no test at all:

- Evaluation from another action is refused (P2): no test.
- Forged ExecutionPermit struct (P1) and permit replay (P3): no test.
- Hook with fabricated `evaluation` or `evaluator_role` (P4): no test.
- Hook with `under_appeal=false` and an open case (P5); appeal belongs to the action: no test.
- `case_digest` binds decider/reviewer; 64-byte truncation collision (P6): no test.
- `published` rejects a non-head `prev` (P7): no test.
- Approvals not reusable across proposals with different rationale (P8): no test.
- `enact` changes what the evaluator applies (P9): no test.
- Overflow and edge tests for `prune_allowed`, `open_ops`, `tick` with large days: none.
- Manifests longer than 4 entries; M6 chain tests are capped at 4 entries: none beyond.
- A second escalation; manifest rollback to an old signed pair: none.
- The m9 monotone sweep covers only 5 fixed call variants, not a generated space.
- Counted asserts are unmeasured ("checked passes 0", counting build does not compile), so
  assert totals in status docs cannot be confirmed. The "negative control" runs are
  self-reported by the implementer.

## 5. What an independent human auditor must still do

1. Key custody, identity and registry design: who the five holders are, that they are
   distinct, how keys rotate and revoke (F5, governance capture of a fixed 5-holder set).
2. Independent clock and external anchoring of the ledger head (F10, F11).
3. Wiring and enforcement: native_agent and native_swarm must call the hook, and the
   executor must verify permits itself (F1-F4).
4. Legal and ethical review of the norms and the appeal procedure; verify the cited sources.
5. Compiler and runtime review: overflow and trap semantics in release builds, and the
   `std.mem.eql` D-1 class of bugs (F12).
6. Fuzzing and false-positive measurement of the evaluator.
7. Read what this pre-audit did not: m3, m4, m5, m6, m7, m8, m9, m11 bodies,
   cooperative_policy, the rest of pluralism, M0-M8 docs.
8. Re-run the P1-P9 and edge probes after fixes; they should be committed as regression
   tests by the owners (this review adds none).
