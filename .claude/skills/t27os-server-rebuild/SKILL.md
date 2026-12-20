---
name: t27os-server-rebuild
description: "Rebuild t27os-pty binary before launch."
version: 1
author: Hermes Agent
license: Apache-2.0
tags: ["t27os", "server", "rebuild", "t27"]
---

# T27 OS Server Rebuild Rule

## When to Use
Before launching `t27os-pty` after any change to `.t27` sources under `specs/t27os/` (pty_server.t27, pty_logic.t27, session_store.t27, pty_proto.t27, agents.t27, or any imported module). Never launch a stale binary against edited sources.

## Hard rule
If any `.t27` source changed, the `t27os-pty` binary must be rebuilt from those sources and the old server process stopped before the new binary is started. A running server with an outdated binary silently ignores source fixes.

## Procedure
1. Stop any running `t27os-pty` (`pkill -f t27os-pty`), wait for exit, remove stale socket `/Users/playra/.t27os/pty.sock`.
2. Rebuild: `t27b build specs/t27os/pty_server.t27 -o /tmp/pty_server.o --macho`
3. Link: `ld -arch arm64 -platform_version macos 11.0 $(xcrun --show-sdk-version) -syslibroot $(xcrun --show-sdk-path) -e _main -lSystem -o target/t27os/t27os-pty /tmp/pty_server.o`
4. Verify: `codesign -v target/t27os/t27os-pty` passes; binary differs from the pre-edit backup.
5. Start the new binary. Confirm LIST returns the expected pane count and agent ids.
6. Never patch a running server by editing files on disk — rebuild first, then launch.

## Pitfalls
- Running the old binary after editing `.t27` sources: the fix never lands; panels keep showing the old behavior.
- Editing session records (`~/.t27os/sessions/*.rec`) while a server is running: the server keeps its in-memory copy; restart the server after record edits.
- **Do not keep a fragile symlink into `Hermes Agent.app/…/node-26.x` for `node`**; copy the binary into `~/.local/bin` (already on the server PATH) so Hermes updates cannot break `codex`/`gemini`.

## One-time setup (run once, after Hermes install or node relocate)
1. If `~/.local/bin/node` is a symlink into `Hermes Agent.app/…`, **cp** it to a real file: `cp ~/.local/bin/node ~/.local/bin/node.bak 2>/dev/null; rm ~/.local/bin/node; cp /Applications/Hermes\ Agent.app/Contents/Resources/agent-payload/tools/node-26.12.1-darwin-arm64/bin/node ~/.local/bin/node` — this prevents Hermes updates from breaking `codex`/`gemini` via their `#!/usr/bin/env node` shebang.
2. Install the launchd agent so `t27os-pty` starts at login: `cp specs/t27os/launch_agent.t27 . && # then from a shell outside Hermes: launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/ai.t27.os.pty.plist && launchctl enable gui/$(id -u)/ai.t27.os.pty`

## OpenCode pane rescue
If OpenCode pane (agent 3) is empty, check `~/.t27os/sessions/pane-3.rec`. If slot ≥ 128 (`TASK_SLOT_FIRST`), the restore loop skips it: change slot to `0` so `restore_plan` returns `R_RELAUNCH` → fresh `opencode` launches.
