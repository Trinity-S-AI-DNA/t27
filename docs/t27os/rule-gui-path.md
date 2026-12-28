# Rule: a GUI app's processes do not inherit your shell's PATH

**Recorded:** 2026-12-28, after the recurring "exec: claude not found" failure (third report;
the same cause killed `bun not in PATH` under systemd and `codex`/`gemini` panes before it).

**The rule:** a process started from the Dock, Finder, launchd or systemd does not run through
a login shell, so it does not carry the PATH your terminal has. Anything T27OS spawns -- panes,
agents, tools -- must get its PATH explicitly: probe the user's login shell once at start-up
(`$SHELL -l -c 'echo $PATH'`), add the known client directories, and hand that PATH to every
child. Never assume a binary a terminal finds is findable from the app.

**Evidence (2026-12-28, on this machine):**
- Terminal PATH: `/Users/playra/.cargo/bin:...:/Users/playra/.local/bin:...` -- `which claude`
  and `which opencode` resolve under `~/.local/bin`.
- The app's PTY server, launched without a login shell, saw only the system directories;
  `claude` and `opencode` were "not found" although installed.
- Fix, live-checked with `env -i HOME=<fake> PATH=/usr/bin:/bin t27os-pty`:
  - `t27os-server: login-shell PATH probed` -- the start-up probe works from a minimal PATH.
  - Spawning agent 1 (`codex`, not installed) answers in the pane with the full message
    ("T27OS: agent "codex" is not installed. Looked in: ... agents.conf ... Check again")
    and LIST state `6` (`S_NOT_INSTALLED`) -- never the raw `/bin/sh` "exec: X not found".
  - `~/.t27os/agents.conf` with `codex=/bin/echo`: the pane launches (state `4` = done).
    With `claude=/Users/playra/.local/bin/claude`: the pane runs (state `195` = idle, live).
- Code: `pty_logic.pane_path_build` (PATH order and dedup), `pty_server.probe_login_path`
  (the probe), `pty_server.launch` (agents.conf override + the pre-launch check).

**Review date:** 2027-06-28. At review: confirm the probe still runs on this macOS (zsh),
confirm no other spawn path bypasses `pane_path_first`, and re-run the `env -i` demo above.
If the failure recurs before then, treat it as a new spawn path that skips the rule and fix
that path, not the rule.