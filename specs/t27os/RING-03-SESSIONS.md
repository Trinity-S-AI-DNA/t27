# Ring 03 — Sessions

**Purpose:** Session restoration and management
**Dependencies:** Ring 02 (PTY Server)
**Output:** Active or restored sessions for each agent

## Tasks

### 1. Session Discovery
- Scan ~/.t27os/sessions/ for existing sessions
- Parse session metadata files
- Determine session state (working, blocked, idle, stopped)

### 2. Session Restoration
- Resume sessions with RESUME_OK state
- Relaunch sessions with RELAUNCH state
- Skip sessions with SKIP state

### 3. Session Management
- Update session registry
- Set up session monitors
- Configure session timeouts

## Artifacts

- `~/.t27os/boot/ring-03.json` - Session summary
- Updated session metadata files
- Session registry in memory

## Exit Conditions

- **Success:** Sessions discovered and processed
- **Failure:** Corrupted session files, permission errors

## Status Indicators

- `restored X` - Sessions successfully restored
- `relaunched Y` - New sessions started
- `error: corrupted session data` - Recovery needed