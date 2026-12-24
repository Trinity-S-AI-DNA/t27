# NOW 2026-11-29: Lamb Labs handoff and FPGA/T27 experience

## Changes
- Created `HANDOFF.md` with 9 critical lessons, board detection details, resume contract status (NOT PROVEN), DOOM status, and yosys fix documentation
- Updated `AGENTS.md` section 8 with Lamb Labs / T27 / FPGA Experience subsection covering board detection, yosys fix, resume contract verification, DOOM status, 9 critical lessons summary, remote remotes, and preserved evidence
- Fixed `bootstrap/src/service.rs`: removed `sources.extend(tops.iter().cloned())` and added `hierarchy -top {top_name}` to yosys `-p` script to fix "File `VerifiedBenchBoards' not found" error

## Status
- yosys stage passes (rc=0) after rebuild
- Resume contract: NOT PROVEN — external Python harness verification complete; .t27 tests contain only vacuous `assert true`
- INVALID marking in `evidence/resume_vacuous/` preserved; must not be overwritten during sync
- Changes committed locally as part of preparing push to lamb-labs master
