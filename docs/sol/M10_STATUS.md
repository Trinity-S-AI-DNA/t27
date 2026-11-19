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
| F3 hook trusts caller inputs | high | evaluation fixed (wave 1); wiring fixed (M9 part 2, #14131); request bound to the tool and appeal state derived from the appeal record (wave 2a, #14132); the caller can still omit an appeal record | `t27os_hook.t27`, `permit_seal.t27` |
| F4 permit reusable on any target | high | fixed (wave 1) | request digest, nonce set, expiry |
| F5 public TEST seeds, no key registry | high | open; doc claim corrected in `SOL.md` invariant 11 | needs real keys: M12, owner custody decision |
| F8 case digest omits parties, truncates at 64 bytes | medium | fixed (wave 2a, #14132) | `appeal.t27`: every field, length-prefixed, full-width id hash |
| F6, F7, F9-F12 | medium | open | wave 2b |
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

## 3a. Wave 2a verification (#14132)

| Run (VPS, independent rerun by the orchestrator) | BLOCKED | tests | FAIL |
|---|---|---|---|
| `test-report --all --specs-dir specs/sol` | 0 | 146 | 0 |
| `native_agent`, `native_swarm`, `native_host` | 0 | 18, 21, 3 | 0 |
| `native_accept` (13 inherited, #13228, same as HEAD) | 0 | 17 | 13 |
| negative control: old truncating case digest (implementer run) | 0 | 146 | 1 |
| negative control: tool check off (implementer run) | 0 | 146 | 1 |

146 = 142 plus 4 `m10_wave2a` tests (tool mismatch refused; open appeal on this request held
without a caller flag; appeal on another request ignored; cases differing in parties or late id
bytes get different digests). Existing tests changed only in call shape (`tool` field, appeal
built with `open_ops`). Compiler defect met: assigning a whole `[64]u8` into a nested field of a
struct copy copies only part of it in t27c; worked around, to be filed.

## 4. Left before M10 can close

- the appeal record is still carried by the caller (it can be omitted); a registry lookup is later work;
- wave 2b: F6, F7, F9-F13;
- the review's probes P1-P9 committed as regression tests;
- an independent human audit (review section 5);
- owner decision on publication and on closing M10.

No push, PR, merge, deploy or publication was done for M10.

`phi^2 + 1/phi^2 = 3 | TRINITY`
