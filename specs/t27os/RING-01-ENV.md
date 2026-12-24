# Ring 01 — Environment

**Purpose:** Environment validation and PATH setup
**Dependencies:** Ring 00 (Config)
**Output:** Ready execution environment

## Tasks

### 1. PATH and Binary Validation
- Verify all agent binaries are in PATH
- Check t27os-pty executable exists
- Validate required system libraries

### 2. Environment Variables
- Set up T27-specific environment variables
- Configure temporary directory locations
- Initialize logging paths

### 3. File System Setup
- Create required directories (~/.t27os/sessions, ~/.t27os/boot)
- Set up file permissions for session storage
- Initialize cache directories

## Artifacts

- `~/.t27os/boot/ring-01.json` - Environment validation results
- Updated `~/.t27os/boot/last.json`

## Exit Conditions

- **Success:** All binaries found, environment configured
- **Failure:** Missing binaries, permission errors, invalid paths

## Status Indicators

- `PATH ok, binaries found` - Environment ready
- `PATH error: missing agent binaries` - Critical failure
- `PATH error: permission denied` - Recovery needed