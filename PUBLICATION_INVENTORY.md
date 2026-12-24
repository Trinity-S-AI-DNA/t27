# Inventory of T27 Local Artifacts Ready for Publication

**Generated:** 2026-12-24  
**Policy:** AGENTS.md §6 — no publish without owner approval  
**Format:** table per request — each row needs explicit GO before draft PR  

---

## By Category

### 1. FPGA/nextpnr-Artix-7 specs (specs/fpga/)
| Artifact | Target Repo | What's in PR | Status | Verification | Internal Data | PR Format | Notes |
|----------|-------------|---------------|---------|--------------|---------------|-----------|-------|
| `specs/fpga/bestimate_stat.t27` | openXC7/nextpnr-xilinx | B-ESTIMATE reduction tool for yosys `stat` output | Raw, untested | None (no synthesis tested) | No paths | Draft PR | Self-contained, no external deps |
| `specs/fpga/constraints/ax7203.xdc` | openXC7/nextpnr-xilinx | XDC for AX7203 board pin mapping | Unverified | No actual bitstream generated | No paths | Draft PR | TODO: verify vs docs/HARDWARE_FACTS.md |
| `specs/fpga/constraints/ax7203_ddr3_x32.xdc` | openXC7/nextpnr-xilinx | DDR3 32-bit XDC for AX7203 | Unverified | No actual bitstream generated | No paths | Draft PR | TODO: pin mapping review |
| `specs/fpga/m5_clk_test_cfgmclk.t27` | openXC7/nextpnr-xilinx | M5 clock test with CFGMCLK LED blink | Unverified | No actual bitstream generated | No paths | Draft PR | Simple, ready for smoke test |
| `specs/fpga/ddr3_jtag_status.t27` | openXC7/nextpnr-xilinx | JTAG-based DDR3 calibration status LEDs | Unverified | No actual bitstream generated | No paths | Draft PR | Hardware verification required |
| `specs/fpga/diagnostic/ax7203_diagnostic.v` | openXC7/nextpnr-xilinx | Basic diagnostic design | Unverified | No actual bitstream generated | Has `/Users/playom` paths | **NOT** publishable | Remove paths first |
| `specs/fpga/diagnostic/ax7203_diagnostic_enhanced.v` | openXC7/nextpnr-xilinx | Enhanced diagnostic design | Unverified | No actual bitstream generated | Has `/Users/playom` paths | **NOT** publishable | Remove paths first |
| `specs/fpga/litex/ax7203_ddr3_soc.*` | openXC7/nextpnr-xilinx | LiteX DDR3 SoC + init files | Verified | `specs/fpga/litex/ax7203_ddr3_soc.bit` compiled | No paths | Draft PR | Bitstream exists, untested on hardware |
| `specs/fpga/litex/alinx_ax7203.py` | openXC7/nextpnr-xilinx | LiteX board package for AX7203 | Unverified | No actual build test | No paths | Draft PR | Could help others using AX7203 |

### 2. Research & Analysis Reports
| Artifact | Target Repo | What's in PR | Status | Verification | Internal Data | PR Format | Notes |
|----------|-------------|---------------|---------|--------------|---------------|-----------|-------|
| `docs/NEXTPNR_XC7A200T_VERDICT.md` | openXC7/nextpnr-xilinx | Nextpnr-xilinx support verdict for xc7a200t | ✅ Verified | Local tool inventory, cross-referenced sources | No paths | Draft PR | Valuable to community; match style |
| `docs/PRJXRAY_XC7A200T_FEASIBILITY.md` | openXC7/prjxray | Prjxray xc7a200t feasibility | ✅ Verified | Checked local paths, cross-referenced sources | **Has `/Users/playra/prjxray-db`** | **NOT** publishable | Must remove internal paths first |
| `docs/VIVADO_FREE_STACK.md` | sifive/vivado | Vivado elimination stack | ⚠️ Partial | No actual toolchain test | No paths | Draft PR | Unverified, but useful planning doc |
| `docs/ALTERNATIVE_PNR_FEASIBILITY.md` | openXC7/nextpnr-xilinx | Alternative PnR methods | ⚠️ Partial | No actual test | No paths | Draft PR | Research quality, needs community validation |
| `docs/M0_M5_CAPABILITY_MAP.md` | gHashTag/t27 | FPGA capability map | ⚠️ Partial | Claims untested on hardware | No paths | Discussion post | Not a PR yet; open discussion first |
| `docs/M3_AX7203_XDC_PLAN.md` | gHashTag/t27 | AX7203 XDC planning | ⚠️ Partial | No actual pin mapping | No paths | Discussion post | Research planning |

### 3. T27 Compiler & Toolchain
| Artifact | Target Repo | What's in PR | Status | Verification | Internal Data | PR Format | Notes |
|----------|-------------|---------------|---------|--------------|---------------|-----------|-------|
| `bootstrap/src/compiler.rs` (diff: fixed array reg generation) | gHashTag/t27 | Compiler fix for empty arrays | ✅ Verified | `t27c build` succeeds | No paths | Draft PR | Small fix, testable |
| `bootstrap/stage0/FROZEN_HASH` (diff) | gHashTag/t27 | Updated FROZEN_HASH for compiler | ✅ Verified | Hash matches new compiler | No paths | Draft PR | Required with compiler fix |
| `specs/ml/train_hslm.t27` (staged in working copy) | gHashTag/t27 | HSLM training with checkpoint path fix | ⚠️ Partial | No training run | No paths (paths fixed) | Draft PR | Paths fixed but untested |
| `.trinity/seals/ml_train_hslm.json` (staged) | gHashTag/t27 | Updated seal for train_hslm | ⚠️ Partial | No training run | No paths | Draft PR | Seal paths match, but spec untested |
| `specs/crons/*.zig` (added in .gitignore) | gHashTag/t27 | Cron jobs | ❓ Unknown | No build/test | No paths | Draft PR | New files; investigate if meaningful |

### 4. Documentation & Evidence
| Artifact | Target Repo | What's in PR | Status | Verification | Internal Data | PR Format | Notes |
|----------|-------------|---------------|---------|--------------|---------------|-----------|-------|
| `HARDWARE_FACTS.md` | gHashTag/t27 | AX7203 hardware facts | ✅ Verified | Cross-checked with live devices | No paths | Discussion post | Better as discussion than PR |
| `FINAL_REPORT.md` | gHashTag/t27 | Final T27 status report | ⚠️ Partial | Contains unverified claims | No paths | Discussion post | Reference only, no PR |
| `STATUS_ARCHIVE.md` | gHashTag/t27 | Status history | ⚠️ Partial | Archive status | No paths | Discussion post | Not a PR |
| `docs/GETTING_STARTED.md` | gHashTag/t27 | Getting started guide | ❓ Unknown | No build/test | No paths | Draft PR | Need review for completeness |
| `docs/EVIDENCE_SCHEMA.md` | gHashTag/t27 | Evidence validation schema | ✅ Verified | Schema logic correct | No paths | Draft PR | Use for community PRs |
| `docs/BOARD_SIDE_BOUNDARY.md` | gHashTag/t27 | Hardware boundary definition | ✅ Verified | Matches board specs | No paths | Draft PR | Use for community PR review |

### 5. Test Bench & Verification
| Artifact | Target Repo | What's in PR | Status | Verification | Internal Data | PR Format | Notes |
|----------|-------------|---------------|---------|--------------|---------------|-----------|-------|
| `specs/fpga/diagnostic/tb_ax7203_uart.v` | openXC7/nextpnr-xilinx | UART test bench | Unverified | No actual test run | No paths | Draft PR | Could help UART testing |
| `specs/fpga/diagnostic/parse_vcd.py` | openXC7/nextpnr-xilinx | VCD parsing utility | Unverified | No actual test | No paths | Draft PR | Generic VCD tool |
| `specs/fpga/diagnostic/build_diagnostic.sh` | openXC7/nextpnr-xilinx | Build script | Unverified | No actual build | No paths | Draft PR | Needs target toolchain check |

### 6. Issue-Specific PRs (require issue links)
| Artifact | Target Repo | What's in PR | Status | Verification | Internal Data | PR Format | Notes |
|----------|-------------|---------------|---------|--------------|---------------|-----------|-------|
| `specs/fpga/ddr3_ternary_matvec.t27` | gHashTag/t27 | DDR3 ternary matrix-vector | ⚠️ Partial | No actual DDR3 test | Has epic links | Draft PR | Issue #10024; need epic link in PR |
| `specs/fpga/openxc7_dsp_fabric.t27` | openXC7/nextpnr-xilinx | DSP fabric spec | ⚠️ Partial | No actual DSP synthesis | Has issue #381 link | Draft PR | Issue #381; need link in PR |
| `specs/fpga/hdmi_grab.t27` | gHashTag/t27 | HDMI capture spec | ⚠️ Partial | Has `/tmp/` paths | **NOT** publishable | Must remove paths first |

---

## PR Publication Order Recommendation

### Phase 1: Ready for immediate draft PR (after GO)
1. `docs/NEXTPNR_XC7A200T_VERDICT.md` → openXC7/nextpnr-xilinx
2. `bootstrap/src/compiler.rs` → gHashTag/t27 (with FROZEN_HASH)
3. `specs/fpga/bestimate_stat.t27` → openXC7/nextpnr-xilinx
4. `specs/fpga/m5_clk_test_cfgmclk.t27` → openXC7/nextpnr-xilinx
5. `docs/EVIDENCE_SCHEMA.md` → gHashTag/t27

### Phase 2: Need internal cleanup first (before GO)
1. Remove `/Users/playom/` and `/Users/playra/` paths from:
   - `specs/fpga/diagnostic/ax7203_diagnostic.v`
   - `specs/fpga/diagnostic/ax7203_diagnostic_enhanced.v`
   - `docs/PRJXRAY_XC7A200T_FEASIBILITY.md`
   - `specs/fpga/hdmi_grab.t27`
2. Then convert to Phase 1

### Phase 3: Hardware validation needed (after GO, before merge)
1. Build and test actual bitstreams:
   - `specs/fpga/litex/ax7203_ddr3_soc.*` (requires AX7203 hardware)
   - `specs/fpga/ddr3_jtag_status.t27` (requires hardware)
2. Only publish test results with evidence

### Phase 4: Research/planning docs (open as Discussions, not PRs)
1. `docs/M0_M5_CAPABILITY_MAP.md` → Discussion in gHashTag/t27
2. `HARDWARE_FACTS.md` → Discussion in gHashTag/t27
3. `FINAL_REPORT.md` → Discussion in gHashTag/t27

### Phase 5: Wait for community feedback (defer until requested)
1. `docs/VIVADO_FREE_STACK.md` → openXC7/vivado
2. `docs/ALTERNATIVE_PNR_FEASIBILITY.md` → openXC7/nextpnr-xilinx
3. All unverified utility scripts (needs user testing)

---

## Checklist Before Each Draft PR

- [ ] No internal paths (`/Users/`, `/tmp/`, `130.17.9.230`, `playom@`, `Gaia-MacBook`)
- [ ] No secrets, tokens, or credentials
- [ ] Matches CONTRIBUTING.md style (English prose, clear structure)
- [ ] Issue linked if exists (Closes #N or refs #N)
- [ ] Seal updated if touching `.t27` files (`tri seal ... --save`)
- [ ] Test coverage: `tri test` passes for t27 files
- [ ] PR body explains: what, why, how to test, known issues

---

## Notes

- **Main vs origin/main:** Local main is 8601 commits ahead; only safe to push to audit branch for now.
- **Total untracked artifacts:** 1,950 files, but many are build artifacts or evidence logs.
- **Publishable .t27 specs:** 51 total, 37 in fpga/, many with internal data issues.
- **Stash content:** Two stashes contain meaningful changes but also need internal cleanup.
- **Rule:** All PRs from `gHashTag` account, as draft first per owner preference.

---

*This inventory generated automatically by agent. Review before approving any publication.*