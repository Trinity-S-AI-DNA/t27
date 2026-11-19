# SOL roadmap M10 -- external audit status

Date 2026-11-19. Status: **IN PROGRESS**. M10 needs an independent human audit before it can close;
publication of any audit result needs owner approval. Issues: `Trinity-S-AI-DNA/t27#14130` (wave 1).

## 1. AI pre-audit

`docs/sol/M10_REVIEW.md`: an independent review by a fresh agent that was given the code, not the
authors' conclusions. 13 findings: 5 high, 7 medium, 1 low. F1-F9 were shown by attack probes run
on the VPS; the probes were deleted and are not in the tree. It is an AI review, not the external
audit the roadmap asks for.

## 2. Remediation

| Finding | Severity | State | Where |
|---|---|---|---|
| F1 forgeable permit token | high | fixed (wave 1) | `permit_seal.t27`: Kernel-signed permit |
| F2 evaluation not bound to the action | high | fixed (wave 1) | evaluation computed inside `kernel_verdict` |
| F3 hook trusts caller inputs | high | evaluation part fixed (wave 1); `under_appeal` and the wiring (M9 part 2) open | `t27os_hook.t27` |
| F4 permit reusable on any target | high | fixed (wave 1) | request digest, nonce set, expiry |
| F5 public TEST seeds, no key registry | high | open; doc claim corrected in `SOL.md` invariant 11 | needs real keys: M12, owner custody decision |
| F6-F12 | medium | open | wave 2 |
| F13 | low | open | wave 2 |

## 3. Wave 1 verification

```
t27c test-report --all --specs-dir specs/sol
```

| Run | specs BLOCKED | tests run | FAIL |
|---|---|---|---|
| wave 1 tree (independent rerun by the orchestrator, VPS) | 0 | 133 | 0 |
| negative control: permit signature check disabled (implementer run) | 0 | 133 | 2 |

133 = 125 from M11 plus 8 `m10_permit` tests. `m9_hook` was moved to the new call shape: its
human-approval test now asserts the Kernel keeps HOLD_HUMAN, because the caller can no longer
supply an evaluation.

## 4. Left before M10 can close

- wave 2: F3 appeal binding, F6-F13;
- the review's probes P1-P9 committed as regression tests;
- an independent human audit (review section 5);
- owner decision on publication and on closing M10.

No push, PR, merge, deploy or publication was done for M10.

`phi^2 + 1/phi^2 = 3 | TRINITY`
