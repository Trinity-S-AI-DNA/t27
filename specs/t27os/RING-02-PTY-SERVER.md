# Ring 02 — PTY Server

**Purpose:** Terminal multiplexer server startup
**Dependencies:** Ring 01 (Environment)
**Output:** Running PTY server with active connections

## Tasks

### 1. PTY Server Initialization
- Start t27os-pty background process
- Create control socket (~/.t27os/pty.sock)
- Initialize terminal session management
- Probe the user's login-shell PATH once at start-up (ONE SHOT 2026-12-28):
  `$SHELL -l -c 'echo $PATH'` through a pipe (posix_spawn + file actions, 3 s bound,
  killed when slow), kept in `O_LOGINPATH` and exported as `T27OS_LOGIN_PATH`; read
  `~/.t27os/agents.conf` (RING-00-CONFIG) into `O_ACONF`. Any failure leaves the probe
  empty and the panes fall back to the server's own PATH plus the known directories.

### 2. Connection Setup
- Establish communication channels
- Set up signal handling for PTY events
- Configure terminal I/O handlers

### 3. Session Buffer Setup
- Initialize terminal buffers for each agent
- Set up scrollback management
- Configure terminal appearance

### 4. Pane PATH (every child process)
- `pane_path_first` builds each pane's PATH with `pty_logic.pane_path_build`:
  `<home>/.t27os/bin` first, then the probed login-shell PATH, then the server's own PATH
  (the system default when it has none), then the known client directories; no directory twice.
- A GUI-launched server (Dock, Finder, launchd) does not inherit the shell PATH; without the
  probe its panes could not find `claude`, `opencode`, `codex` or `gemini` (2026-12-28).

## Artifacts

- `~/.t27os/boot/ring-02.json` - PTY server status
- `~/.t27os/pty.sock` - Control socket
- Active PTY processes

## Exit Conditions

- **Success:** PTY server listening, sockets ready
- **Failure:** Socket creation errors, process startup failures

## Status Indicators

- `listening on pty.sock` - PTY server ready
- `socket error: bind failed` - Critical failure
- `pty error: fork failed` - System resource issue