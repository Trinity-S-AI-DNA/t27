# SOL roadmap M3 -- capture resistance status

Date 2026-11-19. Status: **CLOSED by owner 2026-11-19**. Decision recorded in `docs/sol/OWNER_DECISIONS.md` (M3)
(see `docs/sol/OWNER_DECISIONS.md`). Issue: `Trinity-S-AI-DNA/t27#14121`.

## 1. What changed

| Area | Before (M2) | After (M3) |
|---|---|---|
| Mandate holder | integer id in a constant list | id bound to one role (`role_of`) and one Ed25519 public key (`key_of`) |
| Amendment approval | list of approver ids, distinctness check | `[5]SignedApproval`; a signature over `amendment_digest` counts only if it verifies against the holder's registered key |
| Replay | not modelled | the digest binds target invariant, proposer, flags, discussion days and both rules versions |
| Self-approval | not modelled | the proposer's own signature is excluded from `count_verified` |
| Appeal closure | `quorum_ok` boolean from the caller | 3 verified holder signatures over `case_digest` (decision digest + case id), decider excluded |
| Separation of powers | `role_can(role, power)` | the same, plus each holder has exactly one role in the registry |

Files: `specs/sol/constitutional_quorum.t27`, `specs/sol/appeal.t27`,
`specs/sol/sol_kernel_test.t27` (call sites), new `specs/sol/m3_capture.t27` (9 tests).
Ed25519 and SHA-256 come from `specs/tri/crypto/`; no SOL code implements cryptography.

## 2. Capture tests (`m3_capture.t27`, 9/9)

- a single holder cannot amend a hard invariant
- two colluding holders cannot amend a hard invariant
- three distinct holders amend with the full procedure
- a forged signature with one flipped bit is not counted
- a signature for a different amendment is not counted (replay)
- the decider's own signature is excluded from its appeal quorum
- an outsider key or id is not counted
- an appeal quorum signed for another case does not close this one
- one role cannot hold two powers

## 3. Measurement (VPS, zig 0.17.1, t27c with the #14110 fix)

Command: `t27c test-report --all --specs-dir specs/sol`

| Run | specs BLOCKED | tests run | FAIL | exit |
|---|---|---|---|---|
| M3 tree (independent rerun by the orchestrator) | 0 | 58 | 0 | 0 |
| negative control: signature verification skipped (implementer run) | 0 | 58 | 4 | not recorded |

Note: `test-report` exits 0 even when tests fail (seen in the M5 negative control), so the FAIL
line, not the exit code, is the verdict.

58 = 49 from M2 plus 9 in `m3_capture.t27`. The negative control failed exactly the forged,
replay, outsider and other-case tests, so those tests detect a missing verification.

## 4. Residual risk (not claimed by M3)

- **Key custody.** Keys derive from public TEST seeds in source. Anyone can sign as any holder.
  This is a test fixture, not a production key. Owner: M6.
- **Coalition.** Three colluding holders can amend by design. Diversity of who holds the five
  mandates is M4.
- **Registry change.** The id-role-key table is a constant; changing it is an ordinary commit.
  Upgrade path: M11.
- **Closer identity.** The ids of reviewer and closer still come from the caller. Real appeal
  operations: M7.
- `checked passes 0` caveat from M0 still holds; assert-level counting is not measured.

## 5. Left for closure

- none: M3 closed by owner 2026-11-19.

No push, PR, merge, deploy or publication was done for M3.

`phi^2 + 1/phi^2 = 3 | TRINITY`
