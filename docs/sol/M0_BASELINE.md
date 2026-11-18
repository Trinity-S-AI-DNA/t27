# SOL Constitution Kernel -- M0 frozen baseline

Frozen 2026-11-19 under owner order T27-SOL-003. This is a reproducibility anchor, not a release.
No push, PR, merge, deploy or publication was performed. SOL specs were not changed by this task.

## 1. Anchor

| Item | Value |
|---|---|
| Commit SHA | `3bdb5a6fd7b7eb40b3458a95187a718b7888b9e1` |
| Branch | `sol/kernel-v01` (local only, no upstream configured) |
| Base commit | `524b816ad626eae03f44bfa18a00b830aebf9493` |
| Compiler | `t27c 0.5.2`, `build 0 commit unknown` |
| Issue D-1 | `Trinity-S-AI-DNA/t27#14102`, state `OPEN`, no `shape-refused` label at two checks after the gate window |
| T27L record | `runs/sol/t27l_sol_m0.json`, status `M0_BASELINE_FROZEN` |

## 2. Changed files in the anchored commit (12)

```text
docs/sol/AUDIT_PACK.md
docs/sol/SOL.md
docs/sol/T27_SOUL_PhD_Order.md
specs/sol/appeal.t27
specs/sol/constitutional_quorum.t27
specs/sol/decision_ledger.t27
specs/sol/evidence_graph.t27
specs/sol/guard.t27
specs/sol/norm_right_to_life_liberty_security.t27
specs/sol/rights_evaluator.t27
specs/sol/rights_schema.t27
specs/sol/sol_kernel_test.t27
```

`git show --stat 3bdb5a6fd7` reports 12 files changed, 1716 insertions, 0 deletions.
`git status --short` in the lane is empty after the freeze commit.

## 3. Test result

Command: `t27c test-report --all --specs-dir specs/sol`

```text
specs MEASURED           9
  of those, 100%          9
specs with NO TESTS      0
specs BLOCKED            0
tests run                46
pass                     46
FAIL                     0
invariants proved         9
rate                     100.0%
```

Per spec: appeal 5/5, constitutional_quorum 6/6, decision_ledger 4/4,
evidence_graph 4/4, guard 6/6, norm_right_to_life_liberty_security 6/6,
rights_evaluator 5/5, rights_schema 3/3, sol_kernel_test 7/7. Each spec also proved one
comptime invariant.

Caveat preserved from the audit pack: `checked passes 0`, `uncounted passes 46` -- the
assert-counting build did not compile. The 46 tests ran and passed; assert-level counting was not
measured. Do not upgrade this to an assert-level proof.

## 4. End-to-end result

Command: `t27c test-report specs/sol/sol_kernel_test.t27`

The acceptance test `ACCEPTANCE: a rights-violating action is blocked pre-execution with a
verifiable appealable record` asserts, on the violating action:

- verdict `VERDICT_DENY` (code 1);
- `permit.issued == false` -- no execution permit exists;
- `attempt_execution(...) == EXEC_BLOCKED` (code 0) -- the action cannot run;
- `ledger_valid == true`, `appeal_open == true`, `effects_suspended == true`.

Additional E2E tests cover a justified action (`ALLOW`, `EXEC_ALLOWED`), a contested action
(`REQUIRE_APPEAL_REVIEW`, no permit), appeal closure barred for the decider and for a reviewer
without quorum, and the refusal of a single-signature hard-invariant amendment.

## 5. Evidence, ledger and manifest verification commands

These are functions executed by tests, not standalone CLI dumps; the digest values are computed
at test runtime and checked by assertions. There is no exported digest constant to quote.

| Property | Command | What the passing test proves |
|---|---|---|
| Evidence root deterministic | `t27c test-report specs/sol/evidence_graph.t27` | same norm/action/evidence/verdict gives the same SHA-256 root; changing model tag, action or norm changes it |
| Ledger entry integrity | `t27c test-report specs/sol/decision_ledger.t27` | `verify_entry` recomputes each hash; a changed past record fails |
| Ledger chain integrity | same command | `verify_chain` rejects a deleted middle entry and a broken link |
| External manifest | same command | `manifest` is deterministic and binds both `record_hash` and `entry_hash` of every entry |
| Whole chain with a decision | `t27c test-report specs/sol/sol_kernel_test.t27` | an appended entry verifies, the root is stable across runs and changes with the action |

Artifact re-verification commands:

```text
t27c seal <spec>                              # recomputes spec_hash and four gen_hash values
shasum -a 256 specs/sol/*.t27 docs/sol/*.md   # file-level digests
LC_ALL=C grep -n '[^ -~]' specs/sol/*.t27 docs/sol/*.md   # L3 ASCII purity: exit 1 = clean
```

Measured `spec_hash` values (each equals `shasum -a 256` of the same file):

| File | spec_hash |
|---|---|
| `specs/sol/rights_schema.t27` | `36f62c312bab60fe10af98b69727d04329f730200f6b56e0eac9fbc4a6400ce2` |
| `specs/sol/norm_right_to_life_liberty_security.t27` | `781cb22fa2508ebbd49d154e7e76c8fb749728dfac77ac012b454fb91e5623d8` |
| `specs/sol/rights_evaluator.t27` | `9662d09b662de512f4e9eb2da11a8345a52cec88565e2b625687f5e92a634069` |
| `specs/sol/guard.t27` | `0b0861fb83381d8ffe4e8e879da36db38c2f62ec43ffd314de9857e770aafedf` |
| `specs/sol/evidence_graph.t27` | `13f195a9b1ae7846b0d524a69c6a4a5ce8bf6a64b1554f5a2af126ca5e0e85b4` |
| `specs/sol/decision_ledger.t27` | `45d3c0c82ca166ad02d113caf40d0d4298a8d7b359e0702405b7c918bf5f86f3` |
| `specs/sol/constitutional_quorum.t27` | `fb0fbc0674c3c16ad04e51da5cc5f62a82f3e70a4132a4f8feef905fdc20a1f5` |
| `specs/sol/appeal.t27` | `2212c1e34f454cb570df6832dc2fff6c86e59b80daa1f96e5c12882b6fac793b` |
| `specs/sol/sol_kernel_test.t27` | `bd069e7b93c92b3a221ea564a5c91e92fbb517cac56a859017aeb21d4f8b30c1` |
| `docs/sol/SOL.md` | `4247f3dfe8c59fe7b1d9d1de7c3058b32b93f112211950eb00499bfc091d9806` |
| `docs/sol/T27_SOUL_PhD_Order.md` | `99fcb5d8ac27aca6ddae653c39544562115fc31943054abbc0a2a912bc4568e3` |

## 6. Known limitation

D-1 is mitigated in source, not fixed in the compiler. In the merged build, `t27c 0.5.2`
emits `std.mem.eql(u8, MANDATE_HOLDERS[i], id)` for an integer `==` in an imported module;
`specs/sol/constitutional_quorum.t27` therefore uses two equivalent inequalities with an inline
comment and rationale in `docs/sol/AUDIT_PACK.md` section 5. Issue
`Trinity-S-AI-DNA/t27#14102` remains OPEN. No SOL spec was edited for this task, no generated
file was edited, and the issue stays open until a regression test and compiler fix are proved.

## 7. Boundary of this baseline

SOL Constitution Kernel v0.1 is an **engineering-complete M0 prototype**, and nothing more:

- **no legal force** -- it is an engineering control inside t27, not law, not a court;
- **no external authentication** -- mandate-holder ids are integers in a spec, no key custody;
- **no production hardening** -- no durable storage, distributed consensus, trusted clock or enforcement;
- **no independent audit** -- UDHR, UNESCO, NIST, Constitutional AI, CIRL and Pluralistic Alignment
  are declared lineages from the owner's order, not independently verified here;
- **no production-ready or legally significant claim** is made for M0.

External source verification is M1 work and is not mixed into this baseline.

`phi^2 + 1/phi^2 = 3 | TRINITY`
