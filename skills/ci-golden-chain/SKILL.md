---
name: ci-golden-chain
description: Use when validating CI gates, Golden Chain enforcement, and gate topology — extract 8-gate structure, fast path, caching, and CI gate patterns from Trinity-S-AI-DNA/t27 .github/workflows/ and specs/claw/.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [ci, gates, golden-chain, github-actions, workflow, validation]
    related_skills: [t27-compiler, t27-conformance, evidence-gates, agent-operations]
---

# ci-golden-chain Skill

## Purpose

Validate CI gates, enforce Golden Chain from source to silicon evidence, and manage gate topology. Source of truth: `Trinity-S-AI-DNA/t27` at `.github/workflows/` and `specs/claw/`.

## When to Use

- You need to add or modify a CI gate workflow
- You need to validate the 8-gate CI structure
- You need to check gate pass/fail status (G1–G8)
- You need to understand Golden Chain enforcement
- You need to work with TRI CLAW gate inventory
- You need to validate issue-gate or seal-coverage gates

## Source References (read-only, no modification)

| Area | Path | Commit |
|------|------|--------|
| CI workflows | `.github/workflows/` | `0e7aae1` |
| Gate inventory (SSOT) | `specs/claw/gates.t27` | `0e7aae1` |
| Service contract | `specs/claw/service.t27` | `0e7aae1` |
| Auto-fix recipes | `specs/claw/recipes.t27` | `0e7aae1` |
| Fix engine | `specs/claw/engine.t27` | `0e7aae1` |
| Issue gate | `.github/workflows/issue-gate.yml` | `0e7aae1` |
| L1 traceability | `.github/workflows/l1-traceability.yml` | `0e7aae1` |
| Seal coverage | `.github/workflows/seal-coverage.yml` | `0e7aae1` |
| Seal staleness | `.github/workflows/seal-staleness-warn.yml` | `0e7aae1` |
| Bit-exact gate | `.github/workflows/emit-bitexact-gate.yml` | `0e7aae1` |
| Conformance integrity | `.github/workflows/conformance-integrity-gate.yml` | `0e7aae1` |
| Gate topology | `.github/workflows/gate-topology.yml` | `0e7aae1` |
| FPGA build | `.github/workflows/fpga-build.yml` | `0e7aae1` |
| Vivado synth | `.github/workflows/vivado-synth.yml` | `0e7aae1` |
| Phi loop CI | `.github/workflows/phi-loop-ci.yml` | `0e7aae1` |
| Rings rust | `.github/workflows/rings-rust.yml` | `0e7aae1` |
| CI gate validation | `CI_GATE_VALIDATION.md` | `0e7aae1` |
| Validate script | `validate-ci-gate.sh` | `0e7aae1` |
| T27 enforcement config | `.t27-enforcement-config.yaml` | `0e7aae1` |
| T27 enforcement mode | `.t27-enforcement-mode.ts` | `0e7aae1` |

## CI Gate Structure (G1–G8)

From `CI_GATE_VALIDATION.md` and `.github/workflows/`:

| Gate | Name | Purpose | Workflow |
|------|------|---------|----------|
| G1 | Issue Gate | PR must reference issue (`Closes #N`) | `issue-gate.yml` |
| G2 | L1 Traceability | Commits traced to issues | `l1-traceability.yml` |
| G3 | Seal Coverage | Seal artifacts current | `seal-coverage.yml` |
| G4 | Seal Staleness | Warn on stale seals | `seal-staleness-warn.yml` |
| G5 | Bit-Exact | FPGA bit-exactness verified | `emit-bitexact-gate.yml` |
| G6 | Conformance Integrity | Conformance vectors valid | `conformance-integrity-gate.yml` |
| G7 | Own Language | No new Python on critical path | `own-language.yml` |
| G8 | Gate Topology | Workflow directory vs inventory | `gate-topology.yml` |

## Enforcement Modes (from `.t27-enforcement-config.yaml`)

| Mode | block_new | block_existing | report_only | ci_integration | baseline_suppression |
|------|-----------|----------------|-------------|----------------|---------------------|
| AUDIT_ONLY | false | false | true | false | false |
| BLOCK_NEW | true | false | false | true | true |
| CRITICAL_MIGRATION | true | false | false | true | true |
| FULL_ENFORCEMENT | true | true | false | true | true |

Current mode: **BLOCK_NEW** — 198 baseline violations, blocks new business logic violations.

## Golden Chain Enforcement

The Golden Chain is directional:
```
GoldenFloat → Golden Ruler → GOLDEN CHAIN
   numbers   →  verification → silicon evidence
```

Rule: **one `.t27` specification produces sealed, bit-exact software, tests, generated Zig/C/Verilog artifacts, synthesizable RTL, and reproducible FPGA evidence — without hand-editing generated code.**

Golden Chain lives in `specs/golden/`:
- `series.t27` — manifest
- `article3_golden_chain.t27` — Article 3
- `golden_invariant.t27`, `golden_oracle.t27`, `golden_head.t27`, `golden_foundry.t27`, `golden_spiral.t27`

## Commands

```bash
# Validate CI gate locally
chmod +x validate-ci-gate.sh && ./validate-ci-gate.sh

# Run T27-first audit
tri t27 audit --baseline specs/architecture/misplaced-logic-inventory.t27

# Check gate status
# GitHub: gh api repos/gHashTag/t27/actions/runs

# Validate seal coverage
# CI: seal-coverage.yml, seal-staleness-warn.yml

# Run bit-exact gate
# CI: emit-bitexact-gate.yml
```

## CI Gate Validation Test Cases (from CI_GATE_VALIDATION.md)

| Test | Description | Expected |
|------|-------------|----------|
| Test A: Baseline Pass | Clean repo, 198 baseline violations | Exit 0, PASS |
| Test B: New Violation Block | Add temporary violation | Exit != 0, FAIL |
| Test C: Baseline Reduction | Remove one baselined violation | Exit 0, PASS (197 violations) |
| Test D: CI Integration | Clean vs violation branch | Green/Red respectively |

## Acceptance Criteria

- [ ] Gate inventory in `specs/claw/gates.t27` matches `.github/workflows/` directory
- [ ] Every CI gate has a corresponding `.t27` spec
- [ ] Baseline violations suppressed but not auto-updated
- [ ] New violations block the build
- [ ] Baseline changes only through reviewed PR
- [ ] Golden Chain enforced: spec → generated → sealed → evidenced
- [ ] No Vivado dependency in CI gates (open-source FPGA flow preferred)
