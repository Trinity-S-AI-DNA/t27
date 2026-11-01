Refs #13044 (the TRINITY physics model order), Refs #13045 (slice 1, the measured case), Refs #13020
(one agent thread = one issue), Refs #13028 (the DSH MCP bridge task, PR 13037), Refs #11316 (the
pending pane verbs wait and status).

## Summary

Measured on 2026-11-01 while T27 OS pane 12 (claude, glm-4.5-flash, worktree
`lane-research-graph-heat-bench-13045`) ran slice 1 of the physics model order (#13045), coordinated
from a Claude Code session over `T27OS_CTL=list|write|read`:

1. The pane showed state 130 (the BLOCKED light) more than once. Two were real permission dialogs: the
   model had rebuilt the worktree path from the slash branch name (`worktrees/lane/research-graph-...`
   for the directory `lane-research-graph-...`) and asked to Read a nonexistent path outside its cwd.
   The right handling was a task error (answer 3 = reject, then a correction naming the directory and
   ordering relative paths), not a grant. The others came right after the Stop hook of a finished
   turn: Claude Code's Notification hook fires for the idle prompt as well as for a permission dialog,
   and `hook_event` in `specs/t27os/pane_state.t27` maps every Notification to `P_HOOK_NOTIFY`, so
   `pane_step` makes the pane `S_BLOCKED` and `pane_needs_you` is true with nobody to answer. The test
   `unseen_survives_a_prompt_and_clears_on_looking` asserts this Stop-then-Notify-is-BLOCKED path as
   the expected behaviour.
2. The pane's own gate run was denied by the user-level PreToolUse hook `mac-no-heavy.py`
   (`~/.claude/settings.json` applies to the pane's Claude Code too); the pane wrote "gate tests: not
   run (MAC_LOAD_RULE)" into its report and ended its turn in state 132 (turn done), not blocked. The
   supervisor had no row for "finished with the gate skipped". The gate then ran in a shell cell
   (agent 9, pane 13) in the same worktree: the test host that #13045 FR-006 names. That move is not a general repair for a refused hook: without such a contract line a refusal is a blocker to report, not a reason to switch interface (owner, 2026-11-01).
3. The coordinator classified every case by reading the pane's Claude Code transcript jsonl tail,
   because `read` returns only the oldest 4088 bytes and no verb reports the dialog text (#11316).

Owner's lesson (2026-11-01): no new watcher, queue or loop; the existing supervisor handles `blocked`:
read the cause, decide task error versus real permission request, fix the delivery within the pane's
permissions, confirm the pane continues. This issue turns that lesson into tests on the existing specs
and nothing else. The lanes view already has `LVS_BLOCKED` and `lv_pane_state`
(`specs/t27os/lanes_view.t27`); the sidebar already has `pane_needs_you` and `list_flags` bit 1
(`specs/t27os/pty_logic.t27`). A cause word on those rows is the whole visible change.

Not in this issue: the DSH side (no DSH MCP exists, #13028), a `wait` or `status` verb (#11316), any
change to the hooks themselves, and any host code in `specs/t27os/glass_window.t27` beyond passing the
payload field and the dialog text it already reads.

## Boundary

- specs/t27os/pane_state.t27
- specs/t27os/pty_logic.t27
- specs/t27os/lanes_view.t27
- docs/coordination/inter-agent-handoff/2026-11-01-doctor-blocked-pane-test.md

## User Scenarios

- **Given** a pane in `S_WORKING` after `P_HOOK_SUBMIT`, **when** a Notification hook arrives whose
  kind is the permission dialog, **then** the pane is `S_BLOCKED`, `pane_needs_you` is true and
  `lv_pane_state` is `LVS_BLOCKED`.
- **Given** a pane that just received `P_HOOK_STOP`, **when** a Notification hook arrives whose kind is
  the idle prompt, **then** the pane stays `S_IDLE` with unseen set, `shown_state` is `S_DONE`,
  `pane_needs_you` is false and `list_flags` bit 1 is clear.
- **Given** a blocked pane whose dialog asks to read a path outside the pane's cwd that does not
  exist, **when** the cause is classified, **then** the verdict is a task error and the prescribed
  answer is the reject digit plus a correction, never the allow digit.
- **Given** a blocked pane whose dialog names a command that is on the worktree's allow list, **when**
  the cause is classified, **then** the verdict is a permission-rule defect (the allow list did not
  match), surfaced as such and not answered by a grant.
- **Given** a pane whose turn ended with a report line saying the gate was not run, **when** the lanes
  row is built, **then** the row says the gate is unrun, so a finished turn cannot pass as a verified
  one.
- **Given** the measured sequence of pane 12 (submit, dialog, reject, correction, submit, stop, idle
  notification, submit, hook-denied gate, stop), **when** it is replayed through `pane_step` in a
  test, **then** the shown states match the measured ones at each step, and that test is the
  reproducible Doctor case of 2026-11-01.

## Requirements

- FR-001: `specs/t27os/pane_state.t27` MUST read the kind of a Notification hook payload (Claude Code
  sends distinct kinds for the permission dialog and the idle prompt; the lane MUST measure the exact
  field name and values from a live pane's hook payload and record them in the handoff doc) and MUST
  map only the permission-dialog kind to `S_BLOCKED`; the idle-prompt kind MUST leave the state as it
  was and set unseen.
- FR-002: `specs/t27os/pane_state.t27` MUST gain a cause classification for a blocked pane with at
  least four causes (path outside cwd, allow-listed command, other permission request, unknown) and
  the prescribed answer per cause (reject plus correction, rule defect, human decision, read the
  transcript); the classification MUST be a pure function of the dialog text and the cwd and MUST
  have one test per cause.
- FR-003: `specs/t27os/pty_logic.t27` MUST pass the Notification kind into the pane step and MUST keep
  `list_flags` bit 1 equal to `pane_needs_you` of the new step; no new flag bit is added.
- FR-004: `specs/t27os/lanes_view.t27` MUST show a cause word on an `LVS_BLOCKED` row and an
  unrun-gate word on a finished row whose report says the gate was not run; no new view, panel, loop,
  queue or store is added.
- FR-005: The replay test of the 2026-11-01 case MUST exist in `specs/t27os/pane_state.t27` under a
  name that carries `doctor` and `13045`, and MUST fail if the idle notification is mapped to
  `S_BLOCKED` again.
- FR-006: The tests MUST be executed in a T27 OS shell cell (agent 9) in the lane worktree, never
  through a claude pane's Bash and never on the Mac outside a pane; the report MUST name the pane id,
  the host, each command, each count and the tested head.
- FR-007: The slice MUST NOT touch `gen/`, `.trinity/seals/`, `specs/t27os/glass_window.t27`, any
  hook file or any file outside the Boundary; English and ASCII only; no secret and no absolute home
  path in a committed file.

## Success Criteria

- `t27c test-report` of each of the three specs in the Boundary ends with 0 failing tests and 0
  vacuous passes and `exit 0` in the shell cell, and `t27b test specs/t27os/pane_state.t27 --check
  --quiet` ends with `exit 0`.
- `git grep -c "doctor" specs/t27os/pane_state.t27` prints at least 1, and the replay test names
  13045.
- The handoff doc `docs/coordination/inter-agent-handoff/2026-11-01-doctor-blocked-pane-test.md`
  records the measured Notification kind field and its values, with the date and the pane id.
- The diff adds 0 files under `gen/` and `.trinity/`, 0 new loop, queue, watcher or store files, and
  0 lines in `specs/t27os/glass_window.t27`.
- 1 lane branch pushed, 0 pull requests opened by the lane, 1 commit trailer `Refs #13045`.
