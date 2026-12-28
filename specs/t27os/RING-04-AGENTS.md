# Ring 04 — Agents

**Purpose:** Agent registry and validation
**Dependencies:** Ring 03 (Sessions)
**Output:** Validated agent registry with enabled agents

## Tasks

### 1. Agent Registry Validation
- Verify enabled agents have executable binaries
- Check agent configurations against session data
- Validate agent state transitions
- Before every launch (ONE SHOT 2026-12-28): resolve the agent's binary -- an
  `~/.t27os/agents.conf` absolute path first, then the pane's PATH directory by directory
  (`open(dir/bin, 0)`). A missing binary never reaches `/bin/sh`: the pane's scrollback gets
  `pty_logic.missing_agent_text` (what is missing, where was looked, how an absolute path
  fixes it, that starting it again retries) and the pane takes state `S_NOT_INSTALLED` (6),
  which LIST carries like any state and the sidebar words "not installed". Never a raw
  "exec: X not found".

### 2. Agent Startup
- Launch agents for enabled slots
- Set up agent communication channels
- Configure agent event handlers

### 3. Agent Network
- Establish inter-agent communication
- Set up agent event routing
- Configure agent lifecycle management

## Artifacts

- `~/.t27os/boot/ring-04.json` - Agent registry status
- Active agent processes
- Agent communication channels

## Exit Conditions

- **Success:** Agent registry validated, agents ready
- **Failure:** Missing agent binaries, communication errors

## Status Indicators

- `X enabled` - Enabled agents validated
- `error: missing agent binaries` - Critical failure
- `error: communication failed` - Network issue
- pane state `6` (`S_NOT_INSTALLED`) - the agent's binary is nowhere on the pane's PATH; the
  pane's scrollback carries the plain message and `~/.t27os/agents.conf` or the login-shell
  probe fixes it (sidebar word: "not installed", dot: DOT_MISSING)