# SOL Constitution Kernel v0.1 -- Audit Pack

Measured 2026-11-19 in lane `/Users/playra/t27/.claude/worktrees/sol-kernel-v01`,
branch `sol/kernel-v01`, base commit `524b816ad626eae03f44bfa18a00b830aebf9493`.
No number in this file is quoted from memory: each row carries the command that produced it.

## 1. Toolchain

| Item | Measured value | Command |
|---|---|---|
| Compiler | `t27c 0.5.2`, `build 0 commit unknown` | `t27c --version` |
| CLI | `tri 0.1.0`, `build 0 commit unknown` | `tri --version` |
| Base commit | `524b816ad626eae03f44bfa18a00b830aebf9493` | `git rev-parse HEAD` |
| Lane scope | `?? docs/sol/`, `?? specs/sol/` only | `git status --short` |

## 2. Test evidence

Command:

```text
t27c test-report --all --specs-dir specs/sol
```

Measured result:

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
VACUOUS passes           0
```

Per-spec results:

| Spec | Tests | Invariant proved |
|---|---:|---:|
| `specs/sol/rights_schema.t27` | 3/3 | yes |
| `specs/sol/norm_right_to_life_liberty_security.t27` | 6/6 | yes |
| `specs/sol/rights_evaluator.t27` | 5/5 | yes |
| `specs/sol/guard.t27` | 6/6 | yes |
| `specs/sol/evidence_graph.t27` | 4/4 | yes |
| `specs/sol/decision_ledger.t27` | 4/4 | yes |
| `specs/sol/constitutional_quorum.t27` | 6/6 | yes |
| `specs/sol/appeal.t27` | 5/5 | yes |
| `specs/sol/sol_kernel_test.t27` | 7/7 | yes |

Caveat, stated exactly as the tool prints it: `checked passes 0`, `uncounted passes 46` --
the counting build did not compile, so runtime assert counts are **not** measured here.
This is not a vacuous-pass result: `test-report` executed all 46 tests. It means the separate
instrumentation that counts asserts inside a test is unavailable for this tree. Do not read
"46 pass" as "46 independently counted assert-level proofs".

## 3. Artifact digests

`t27c seal <spec>` reported a `spec_hash` for every spec, and all four `gen_hash_*` values were
present (none were `none`). Each `spec_hash` equals the `shasum -a 256` of the same file, checked
by running both commands on this tree.

| Spec | `spec_hash` (sha256) |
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

Command: `t27c seal <spec>` and `shasum -a 256 specs/sol/*.t27 docs/sol/*.md`.

ASCII purity (L3): `LC_ALL=C grep -n '[^ -~]' specs/sol/*.t27 docs/sol/*.md` returned exit 1,
i.e. no non-ASCII bytes in any new file. No generated file was hand-edited; no file under `gen/`
was changed.

## 4. Acceptance coverage

| Order acceptance item | Evidence |
|---|---|
| one UDHR-derived norm is machine-readable | `norm_right_to_life_liberty_security.t27` invariant + 6 tests |
| agent action is evaluated before execution | `sol_kernel_test.t27::run` calls evaluator before `guard::attempt_execution` |
| violating action is blocked | `ACCEPTANCE: ...` test: `VERDICT_DENY`, `permit_issued == false`, `EXEC_BLOCKED` |
| decision logged with evidence and hash | same test asserts `ledger_valid`; `evidence_graph`/`decision_ledger` prove determinism and tamper detection |
| appeal is created | same test asserts `appeal_open` and `effects_suspended` |
| hard invariant change requires quorum | `constitutional_quorum.t27` 6 tests; E2E "no owner, Queen or agent ..." |
| tests pass | section 2: 46/46, 0 blocked |
| no unrelated files changed | section 1: lane status shows only the two new directories |

## 5. Defect found during this build (D-1)

With `t27c 0.5.2`, the expression `MANDATE_HOLDERS[i] == id` in
`constitutional_quorum.t27` compiles correctly when that spec is tested standalone, but in the
merged build of `sol_kernel_test.t27` it is emitted as
`std.mem.eql(u8, MANDATE_HOLDERS[i], id)`, which does not compile
(`expected type '[]const u8', found 'u16'`).

Evidence: `t27c gen specs/sol/constitutional_quorum.t27` line 42 shows `MANDATE_HOLDERS[i] == id`;
`t27c gen specs/sol/sol_kernel_test.t27` line 228 shows the `std.mem.eql` form.
This is a cross-module codegen defect, not a spec error. Workaround applied in source:
two inequalities (`<=` and `>=`) are equivalent to equality for integers and lower correctly.
No generated code was edited. A proper fix belongs in t27c and is outside the scope of SOL-001;
this lane did not file an issue because the order did not authorise one.

## 6. Change outside the lane, explicitly reported

The owner's order also required adding `SOL CONSTITUTION LAW` above the prime directive in the
UNIVERSAL AGENT PROMPT. That prompt is the skill file
`~/.claude/skills/economy-work-mode/SKILL.md`; the section was inserted immediately before
`## 2. Economy order (prime directive)`. This file is outside the repository and is therefore not
part of the lane diff. The heading level was adapted to the file's `## N.` convention; the body is
the ordered text.

## 7. What this pack does NOT prove

- It does not prove legal validity or moral authority. The prototype is an engineering control.
- It has not re-verified UDHR, UNESCO, NIST, Constitutional AI, CIRL or Pluralistic Alignment
  source documents; they are named lineage from the order, not independently audited here.
- It does not authenticate identities or store keys. Mandate-holder IDs are integers in a spec.
- It does not provide durable storage, distributed consensus, a trusted clock or enforcement.
- It does not prove that "dignity" or the quality of a tradeoff argument is machine-decidable;
  those invariants are explicitly marked partial in `docs/sol/SOL.md`.
- It does not claim a signed receipt. The ledger is hash-chained and has a recomputable manifest;
  signature and external anchoring are future work.

`phi^2 + 1/phi^2 = 3 | TRINITY`
