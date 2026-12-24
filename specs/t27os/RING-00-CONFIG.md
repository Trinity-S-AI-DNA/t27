# Ring 00 — Configuration

**Purpose:** Basic configuration validation and system integrity checks
**Dependencies:** None (first ring)
**Output:** Validated system configuration

## Tasks

### 1. Agent Configuration Validation
- Verify `len(AGENT_NAMES) == CARD_SLOTS == len(AGENT_ENABLED)`
- Check array ranges and consistency
- Validate agent names match enabled agents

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