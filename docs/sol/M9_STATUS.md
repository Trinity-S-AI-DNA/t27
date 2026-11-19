# SOL roadmap M9 -- T27OS integration status (part 1: the hook; part 2: the wiring)

Date 2026-11-19. Status: **PART 2 DONE, READY FOR OWNER DECISION**. M9 closes only by the owner
(see `docs/sol/OWNER_DECISIONS.md`). Issues: `Trinity-S-AI-DNA/t27#14128` (part 1),
`Trinity-S-AI-DNA/t27#14131` (part 2, owner-approved 2026-11-19).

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

Part 1 note: the "caller-supplied evaluation" item above was fixed by M10 wave 1 (#14130); the
Kernel now evaluates the request itself.

## 5. Part 2: the wiring (#14131)

| Call site | Before | After |
|---|---|---|
| `native_agent::agent_request_tool` | `native_policy::decide(agent_policy(a), tool)` | takes `call: t27os_hook::SolCall`, decides with `hook_decide`; SOL refusals (6-8) audited with `hook_label`, decision code and tool only |
| `native_swarm::swarm_assign` | `native_policy::decide(p, TOOL_SPAWN_AGENT)` | takes `call`, refuses with SE_SPAWN_DENIED unless `hook_decide` gives ALLOW |
| `native_host::host_run_agent` | -- | passes `native_agent::sol_unsigned_call()`: unsigned, non-rights-affecting; enough for its read-only clock tool, refused for any trust-critical tool |

`grep -n "decide(" specs/t27os/native_agent.t27 specs/t27os/native_swarm.t27` shows only
`hook_decide`. The pre-signed test call lives in `specs/sol/m9_fixtures.t27` (TEST ONLY,
public TEST seed) and no production function calls it. `native_policy.t27` is unchanged. These
specs have no seal files, so nothing was resealed.

Tests: `m9_wire.t27` 9/9 (SOL deny of a granted tool with audit and no slot; read-only tool
unchanged; spawn held for a human refused; clean rights-affecting request allowed; native codes
monotone; swarm native refusals unchanged; host clock tool with the unsigned call ALLOW; spawn with
the unsigned call refused while the signed fixture passes).

| Run (VPS, independent rerun by the orchestrator) | BLOCKED | tests | FAIL |
|---|---|---|---|
| `test-report --all --specs-dir specs/sol` | 0 | 142 | 0 |
| `native_agent.t27`, `native_swarm.t27`, `native_host.t27` | 0 | 18, 21, 3 | 0 |
| `native_accept.t27` | 0 | 17 | 13 |
| `native_accept.t27` on an unmodified HEAD copy | 0 | 17 | 13 |
| negative control: hook given the clean fixture call (implementer run) | 0 | m9_wire 7 | 2 (agent), 3 (agent + swarm) |

The 13 native_accept FAILs are the same tests on HEAD (LM Studio, files, ports: externs are not run
in test mode, `Trinity-S-AI-DNA/t27#13228`). Inherited, not caused by part 2.

## 6. Residual risk after part 2

- **The SOL call is still supplied by the caller.** The hook now runs on every tool request, but the
  `SolCall` (request, assessment, appeal state) is built by whoever calls `agent_request_tool`, and
  nothing binds the request to the tool being run. With the public TEST seeds (M10 F5) anyone can
  build a signed clean call. The check is mandatory, not yet trustworthy. M10 wave 2 and M12.
- **Fixture in the compile closure.** `native_agent.t27` imports `m9_fixtures::test_clean_call` for
  its in-file tests; never called by production code. Moving those tests out removes it.
- **Hosts must build a real call** before they request a trust-critical tool; today the host
  requests only its read-only clock tool.
- Over-hold and name collision as in section 4.

## 7. Left for closure

- owner decision: close M9 now (wiring done, residuals recorded) or after M10 wave 2 binds the
  call to the tool. Recommended: after wave 2.

No push, PR, merge, deploy or publication was done for M9.

`phi^2 + 1/phi^2 = 3 | TRINITY`
