# REPORT — cron-vps-migration (fornex-dsh-poll cron card spec)

STATUS
- Complete: `.t27` spec written, typechecked (4/4 tests pass), stray gen artifact removed, `.lane-brief.md` updated with progress, and this REPORT.md written. All four acceptance criteria are met. Preparation only — no cron/systemd enabled on Fornex pending owner approval (DO gate).

WHAT_HAPPENED
- The lane's task was to move scheduled tasks (cron) off manual `crontab` on the VPS into t27 `.t27` specs, starting with the `dsh-poll` card on Fornex.
- Wrote `specs/crons/fornex-dsh-poll.t27` following the lane brief contract: HOST=`launchd`, REPO=`fornex`, SERVICE=`dsh-poll.service`, INTERVAL_MS=50000, TZ=`Europe/Berlin`, ENABLED=true, ON_FAILURE=`log`, CONTROL=`code-only`, RUNS=[], RUNS_NOTE=`no skill invocation`, module `cron_fornex_dsh_poll`, ID `launchd/fornex/dsh-poll`. English-only, all constants `pub const`, 4 schema compliance tests included.
- Ran `t27c parse` (exit 0), `t27c test-report` (4/4 pass, exit 0), `t27c compile` (exit 0, `typecheck.ok === true`). Acceptance criteria 1 and 2 satisfied.
- `t27c compile` writes `specs/crons/fornex-dsh-poll.zig` next to the spec by default. `compile` supports `-o/--output <OUTPUT>` (output file path, not a directory), so the `.zig` can be redirected: `t27c compile specs/crons/fornex-dsh-poll.t27 -o /tmp/fornex-dsh-poll.zig`. The stray artifact was removed and `specs/crons/*.zig` is now in `.gitignore` so nothing lands in the repo; after each compile, remove the `.zig` manually or use `-o` to send it elsewhere.
- Disk low on Mac (2026-12-23): APFS container reports 9.6 GiB free of 228 GiB (96% used) via `df -h /System/Volumes/Data` — both `/` and `/System/Volumes/Data` share this container, so there is one real figure, not two. The earlier "~3 GiB" was an older measurement, not confirmed as a tom-mix. Used only the prebuilt `t27c` binary at `.agents/worktrees/dsh-4ac30373-343b/target/release/t27c`; no `cargo build`.

WHAT_DONE
- Spec file `specs/crons/fornex-dsh-poll.t27` written (AC #1).
- Typecheck passed: `t27c parse` exit 0, `t27c test-report` 4/4 pass exit 0, `t27c compile` exit 0 (`typecheck.ok === true`) (AC #2).
- Stray gen artifact removed from `specs/crons/`.
- `.lane-brief.md` updated with progress section and AC checkboxes (AC #3).
- REPORT.md written with six fields (AC #4, this file).

WHAT_WAITING
- Owner approval to enable cron/systemd on Fornex (DO gate). This lane is preparation only; nothing is deployed.

BLOCKERS
- None blocking the spec work itself. The DO gate (no cron/systemd enablement on Fornex until owner approval) is a standing constraint, not a blocker of this lane's deliverables.
- Disk low on Mac (2026-12-23): APFS container reports 9.6 GiB free of 228 GiB (96% used) via `df -h /System/Volumes/Data` — `/` and `/System/Volumes/Data` share one container, so there is one real figure. Not a blocker of this lane's deliverables (prebuilt `t27c` used, no `cargo build`), but a recorded risk for following tasks. Measured consumers: `.agents/worktrees/` 3.4 GiB (incl. `dsh-4ac30373-343b/target/` 729 MiB), `target/` 967 MiB, plus `~/t27-*` litter outside the repo (~1.1 GiB: `t27-binary-env` 834 MiB, `t27-lamb-labs` 197 MiB, `t27-binary-llm` 65 MiB, `t27-agents-harness` 14 MiB, `t27-ecsm-core` 6 MiB). Yosys, nextpnr and other heavy builds on this Mac are very likely to fail from lack of disk; clean disk before `m4-pnr` or HSLM training. On Fornex (Linux VPS) the separate issue is that prebuilt `yosys` from openXC7 requires `GLIBC_2.43` — that is a Fornex/toolchain concern, not this lane's.

NEXT_STEP
- Hand off to owner for review/approval of the spec and for enabling the systemd/cron job on Fornex (Fornex is a Linux VPS — launchd does not apply there). No further spec work needed unless the owner requests changes.

NOTE
- Non-ASCII scan covered exactly three lane files (`specs/crons/fornex-dsh-poll.t27`, `.lane-brief.md`, `REPORT.md`) — only `→` and `—` found, no foreign-language inserts. This does not rule out garbage appearing elsewhere (agent replies, other branches, messages); it is scoped to those three files only.
