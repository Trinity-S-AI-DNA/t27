# Lamb Labs readiness

## Meeting readiness

| Item | Status |
|---|---|
| One-command B1 reproduction (`make b1-check`) | READY |
| B1 architecture explanation (`b1/docs/B1_ARCHITECTURE.md`) | READY |
| Honest status boundaries (SIMULATION_READY, not PROVEN) | READY |
| Chipdb blocker documented (`evidence/CHIPDB_PNR_BLOCKER.md`) | READY |
| Meeting narrative (`docs/MEETING_NIKI_KOTECHA.md`) | READY |
| Technical Q&A prepared (`docs/LAMB_LABS_TECH_QA.md`) | READY |
| CI includes B1 (`make b1-check` in `.github/workflows/regress.yml`) | REQUIRED — committed, not yet run on GitHub |
| Repo hygiene audit | REQUIRED — see below |

## What we can demonstrate

- B1 golden model — Python, bit-exact, 4/4 self-test PASS
- `.t27` compilation — `t27c check` 0 errors
- Verilog generation — `t27c gen-verilog` produces synthesizable RTL
- Icarus bit-exact conformance — 4/4 vectors match golden model
- Open FPGA tooling awareness — Yosys, nextpnr-xilinx, FASM, `xc7frames2bit`
- Verification-first workflow — golden model before RTL, conformance before claims

## What we cannot claim

| Claim | Status |
|---|---|
| B1 PnR completion | BLOCKED — chipdb integrity failure |
| B1 own bitstream | BLOCKED — PnR cannot complete |
| B1 board execution | NOT_STARTED — no hardware access |
| Full B1 model inference | NOT_STARTED — first kernel is a single dot-product |
| ASIC tapeout experience | N/A — open-source FPGA flow only |

## Repository hygiene audit

Run before every demo:

```bash
git status --porcelain                    # must be empty
grep -R "TODO\|FIXME\|XXX" b1 docs README.md AGENTS.md  # no stale TODOs in B1 docs
grep -R "PROVEN" README.md AGENTS.md b1 docs           # no false PROVEN claims
find . -name "*.vvp" -o -name "*.tmp" -o -name "*.log"  # no temporary artifacts
git log --oneline -1                             # HEAD must be pushed
```

Acceptance:
- No uncommitted changes
- No temporary artifacts committed
- No stale TODOs in B1 documentation
- No false PROVEN claims
- All documentation links resolve
- All evidence hashes recorded

## Technical questions Dmitrii can answer

- Binary vs ternary datapath trade-offs → see `docs/LAMB_LABS_TECH_QA.md`
- On-chip weight storage (ROM / BRAM init / logic) → B1 tracks all three
- Accumulator width → int16 sufficient for 256-element envelope
- Compiler-driven hardware generation → `.t27` as single source of truth
- Bit-exactness across compiler/simulation/silicon → golden model + Icarus + (pending PnR)
- Open source toolchain experience → 16+ patches to openXC7/nextpnr-xilinx
