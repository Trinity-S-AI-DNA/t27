# Safety Guard host wiring — DESIGN ONLY (#13632 follow-up)

Status: design for review. NO implementation in this slice. Date: 2026-11-13.
Accepted policy: specs/safety/agent_host_guard.t27 (commit f52369e013,
7/7 both backends). The policy decides; nothing here runs commands.

## The mount-point question

The incident pattern: an agent session issued a shell command that
SIGKILLed its own host/web process; launchd restarted the service; the
loop became the outage. The policy covers the DECISION; the wiring must
place that decision where agent-issued commands actually flow, BEFORE
process spawn.

Candidate mount points, surveyed from how this project's agents run:

- **M1. The session command executor (pre-exec).** Every harness that
  spawns shell commands for an agent (Terminal tabs, worktree runners,
  lane runners) consults `guard_decision` first. This is the only point
  that sees ALL agent-issued commands, so it is the only complete one.
- **M2. The supervisor unit.** launchd/systemd wrap the host/web
  services; a guard there sees restart/kill attempts against the
  service, but NOT agent-side broad kills of sibling processes.
  Complements M1, cannot replace it.
- **M3. The audit sink.** Append-only record of every decision (file
  append or a git ref/notes entry). Required by FR-006 regardless of
  A/B.

## Options

### A. Minimal wiring (recommended first slice)

- One call site: the session command executor asks the guard before
  spawn. Mount shape: the executor invokes a tiny built helper
  (`t27c run`-style or a generated binary shell-out) with
  `--cmd ... --self-session ... --quarantined ... --port-busy ...`;
  exit 0 = ALLOW, exit 2 = BLOCK, exit 3 = QUARANTINE; the executor
  refuses non-zero. No daemon, no state file: the three facts come from
  the executor's own context (self-session: its own worktree/port
  table; quarantined: session ledger flag; port-busy: one lsof probe
  or the executor's own listener registry).
- Audit sink: one append line per decision to a local guard log
  (M3 minimal form).
- Host budget estimate: ~15-25 lines in the executor (read exit code,
  refuse) + the guard binary reused as-generated; zero lines in
  production services. The decision logic stays 100% in the .t27 spec.
- Covers: FR-001..FR-007 at the moment of spawn. Does NOT cover:
  commands issued outside the wired executors.

### B. Full lifecycle wiring

- A + M2: the supervisor units consult the guard for restart/kill
  verbs; quarantine state becomes a real store (the session ledger or
  a refs/notes entry) with an expiry; audit moves to an append-only
  ref (`refs/notes/guard`) visible across machines.
- Covers the gap A has (commands from un-wired executors are still
  uncovered; B reduces that by covering the supervisor path and making
  quarantine durable).
- Host budget estimate: ~60-100 lines across supervisor glue + the
  quarantine store + audit ref writer. This is ABOVE the 40-line/file
  cap -- needs the same exception shape as the CSE driver (exact diff,
  one file, quoted request), or several sub-cap slices.

### C. Defer

- Keep the policy slice standalone (it already compiles and tests on
  its own). Cost: the runtime remains unprotected -- the policy alone
  does not intercept commands (the owner's stated boundary).

## Failure modes (stated, per the ORDER)

- Guard binary unavailable at pre-exec: FAIL CLOSED (refuse the
  command) is the safe default for BLOCK-shaped decisions; the
  executor logs the failure as an audit event.
- The three facts mis-supplied (e.g. port-busy stale): the decision
  degrades to ALLOW/BLOCK per the stale fact -- the audit line records
  the inputs, so postmortems see them.
- Quarantine flag bypassed by a fresh session id: B's durable store
  addresses it; A accepts the limitation explicitly.

## Recommendation

A first (sub-cap, complete for wired executors, no daemon), B as a
separate approved slice when the quarantine store is specified.
Implementation is NOT started here, per the ORDER.
