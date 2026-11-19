# SOL roadmap M9 -- T27OS integration status (part 1: the hook)

Date 2026-11-19. Status: **PART 1 READY FOR OWNER REVIEW**. M9 stays open until part 2 lands and
the owner closes it (see `docs/sol/OWNER_DECISIONS.md`). Issue: `Trinity-S-AI-DNA/t27#14128`.

## 1. What was added

New `specs/sol/t27os_hook.t27`. It imports `rights_schema`, `impact_assessment`, `evidence_seal`,
`appeal_ops` and `t27os::native_policy` and changes none of them.

| Area | Before (M8) | After (M9 part 1) |
|---|---|---|
| T27OS tool decision | `native_policy::decide` alone; an approved command, network or spawn tool runs with no rights check | `hook_decide(p, tool, call)`: native decision first, then the SOL permit for trust-critical calls |
| Trust-critical | not defined | `trust_critical`: command, network, spawn tools, or any rights-affecting or irreversible action |
| New decisions | -- | `DEC_HOLD_HUMAN` 6, `DEC_DENY_SOL` 7, `DEC_HOLD_APPEAL` 8 (disjoint from native 0..5 and 255, invariant proved) |
| Appeal | library only | a call under an open appeal is held unless the appeal closed UPHELD |

The hook can only tighten: any native decision other than ALLOW is returned unchanged.

## 2. Tests (`m9_hook.t27` 8/8, `t27os_hook.t27` 1 invariant proved)

1. approved command, rights-affecting action, no signed assessment: DENY_SOL; with a signed one: ALLOW;
2. irreversible action, valid signature, no human approval: HOLD_HUMAN;
3. recorded human approval with `needs_human` still set: HOLD_HUMAN (see residual risk);
4. read-only tool, non-rights action: native decision; `trust_critical` true for command, network, spawn;
5. native denial (not listed, unknown, approval hold, no spawn policy) survives a perfect SOL record;
6. open appeal: HOLD_APPEAL; UPHELD: allowed; OVERTURNED: held;
7. monotone tightening (FR-005): 6 policies x 5 calls x tool ids 0..TOOL_MAX+2, with non-vacuity checks;
8. tampered signed assessment: DENY_SOL.

## 3. Reproducible verification

From a checkout with `specs/sol`, `specs/t27os/{native_policy,session_store,native_provider,agents}.t27`
and `specs/provider/call.t27`, zig 0.17.1 and t27c carrying the #14110 fix:

```
t27c test-report --all --specs-dir specs/sol
```

Expected lines: `specs BLOCKED 0`, `tests run 114`, `FAIL 0`. The FAIL line is the verdict:
`test-report` exits 0 even when tests fail.

| Run | specs BLOCKED | tests run | FAIL |
|---|---|---|---|
| M9 tree (independent rerun by the orchestrator, VPS) | 0 | 114 | 0 |
| negative control: permit check replaced by ALLOW (implementer run) | 0 | 114 | 4 |

114 = 106 from M8 plus 8 M9 tests.

## 4. Residual risk (not claimed by part 1)

- **Not wired.** T27OS still calls `native_policy::decide` at `native_agent.t27` and
  `native_swarm.t27`. Part 2 rewires them; those specs are sealed, so it needs owner approval and
  its own issue. Until then the guard is a hook the host may skip.
- **Caller-supplied inputs.** `evaluation`, `evaluator_role` and the appeal state come from the
  caller; only the assessment is signature-checked.
- **Over-hold.** A recorded `human_approved` does not clear `evaluation.needs_human`, so an
  irreversible action stays HOLD_HUMAN after approval. Tightening only; part 2 decides how
  approval is carried.
- **Name collision.** `guard::decide` and `native_policy::decide` collide in the t27c splicer
  (`UNRESOLVED decide ... ambiguous`); the hook does not import `sol::guard`. Needs its own t27c issue.
- `checked passes 0` caveat from M0 still holds.

## 5. Left for closure

- owner approval and issue for part 2 (rewire the sealed T27OS call sites);
- owner decision: close M9 after part 2.

No push, PR, merge, deploy or publication was done for M9.

`phi^2 + 1/phi^2 = 3 | TRINITY`
