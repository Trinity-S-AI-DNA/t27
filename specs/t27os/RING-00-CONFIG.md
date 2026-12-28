# Ring 00 — Configuration

**Purpose:** Basic configuration validation and system integrity checks
**Dependencies:** None (first ring)
**Output:** Validated system configuration

## Tasks

### 1. Agent Configuration Validation
- Verify `len(AGENT_NAMES) == CARD_SLOTS == len(AGENT_ENABLED)`
- Check array ranges and consistency
- Validate agent names match enabled agents
- Read `~/.t27os/agents.conf` once at start-up (ONE SHOT 2026-12-28): `name=/absolute/path`
  lines give an agent an absolute binary path that overrides the PATH lookup; `#` comments and
  blank lines are skipped; a value must start with `/` and hold no space, tab or newline
  (it travels inside a `/bin/sh -c` line). Default: auto-detection on the pane's PATH.
  Parsed by `pty_logic.agents_conf_lookup`.

### 2. System Resource Check
- Verify required binaries exist (t27os-pty, agent executables)
- Check file permissions and access
- Validate configuration file syntax

### 3. Initial State Setup
- Initialize boot logging system
- Create temporary directories
- Set up signal handlers for graceful shutdown

## Artifacts

- `~/.t27os/boot/ring-00.json` - Configuration validation results
- `~/.t27os/boot/last.json` - Last successful ring marker

## Exit Conditions

- **Success:** All validations pass, configuration is consistent
- **Failure:** Array size mismatch, missing binaries, invalid configuration

## Status Indicators

- `config ok (names=X slots=X enabled=X)` - Configuration validated
- `config error: array size mismatch` - Critical failure
- `config error: missing binaries` - Critical failure

## PATH provenance (ONE SHOT 2026-12-28)

A window opened from the Dock or Finder does not inherit the shell's PATH, so `claude` and
`opencode` went missing ("exec: claude not found") even though they are installed. The server
probes the user's login shell once at start-up (`$SHELL -l -c 'echo $PATH'`, 3 s bound), keeps
it in `T27OS_LOGIN_PATH` / `O_LOGINPATH`, and every pane's PATH is built by
`pty_logic.pane_path_build`: `<home>/.t27os/bin`, then the probed login PATH, then the
server's own PATH, then the known client directories (`~/.local/bin`, `~/.bun/bin`,
`~/.npm-global/bin`, `~/.opencode/bin`, `/opt/homebrew/bin`, `/usr/local/bin`), each at most
once. See `docs/t27os/rule-gui-path.md` for the rule and its evidence.