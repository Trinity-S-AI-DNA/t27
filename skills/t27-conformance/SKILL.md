---
name: t27-conformance
description: Use when running conformance tiers, golden vectors, and test gates for .t27 specs — extract tier structure, vector schemas, and pass criteria from Trinity-S-AI-DNA/t27 conformance/.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [t27, conformance, testing, vectors, golden, gates]
    related_skills: [t27-compiler, evidence-gates, ci-golden-chain]
---

# t27-conformance Skill

## Purpose

Run conformance test tiers, validate golden vectors, and enforce test gates for `.t27` specifications. Source of truth: `Trinity-S-AI-DNA/t27` at `conformance/`.

## When to Use

- You need to run conformance tests for a `.t27` spec
- You need to add golden vectors or test cases to a spec
- You need to validate conformance JSON schemas
- You need to run the full conformance suite (`tests/run_all.sh` or `tri test`)
- You need to check tier pass/fail status (Tier A/B/B2/B3)

## Source References (read-only, no modification)

| Area | Path | Commit |
|------|------|--------|
| Conformance root | `conformance/` | `0e7aae1` |
| Format spec (GoldenFloat layout) | `conformance/FORMAT-SPEC-001.json` | `0e7aae1` |
| Schema V2 | `conformance/SCHEMA_V2.json` | `0e7aae1` |
| Verdict schema | `conformance/VERDICT_SCHEMA.json` | `0e7aae1` |
| Axiom system | `conformance/axiom_system.json` | `0e7aae1` |
| Base types | `conformance/base_types.json` | `0e7aae1` |
| Base ops | `conformance/base_ops.json` | `0e7aae1` |
| GF16 vectors | `conformance/gf16_vectors.json` | `0e7aae1` |
| FPGA MAC vectors | `conformance/fpga_mac_vectors.json` | `0e7aae1` |
| Conformance automation | `conformance/automation/` | `0e7aae1` |
| Integrity dir | `conformance/integrity/` | `0e7aae1` |
| Vectors dir | `conformance/vectors/` | `0e7aae1` |
| Witness dir | `conformance/witness/` | `0e7aae1` |
| Validation script | `tests/validate_conformance.sh` | `0e7aae1` |
| TDD contract | `docs/nona-03-manifest/TDD-CONTRACT.md` | `0e7aae1` |

## Conformance Tiers

| Tier | Description | Example Result | Law |
|------|-------------|----------------|-----|
| Tier A | RTL-VERIFIED (ternary_mac_top, iverilog bit-exact) | 29/29 pass | L4 TESTABILITY |
| Tier B | SPEC-VERIFIED (stream_ternary_mac.t27 golden + edge vectors) | 10/10 pass | L4 TESTABILITY |
| Tier B2 | RTL-VERIFIED (dot27_top.v, t27c_lite-emitted, iverilog vs golden) | 50/50 pass | L4 TESTABILITY |
| Tier B3 | RTL-VERIFIED (stream_ternary_mac_top.v, on_clock leg) | 174/174 pass | L4 TESTABILITY |

## Commands

```bash
# Validate conformance vectors
bash tests/validate_conformance.sh

# Run tri test on a spec
tri test specs/ring-NNN-name.t27

# Run full conformance sweep
./scripts/tri test

# Check tier status
tri verdict
```

## Invariants

- **L4 TESTABILITY**: Every `.t27` spec must contain `test` / `invariant` / `bench` section
- **L6 CEILING**: `conformance/FORMAT-SPEC-001.json` + `specs/numeric/gf16.t27` are numeric ceiling — never forked

## Test Format (Assembly-Style, from SOUL.md Article II)

```t27
.test
    ; test_bind_unbind_identity
    ; Verify: bind and unbind are inverses for all trits
    ; Setup: create vector a, bind with b, unbind with b
    ; Expected: result == a

.invariant
    ; no_trit_overflow
    ; All trit values must remain in {-1, 0, 1}
```

## Oracle Strategies (from GOLDEN-CHAIN-TESTING-ATLAS.md)

Combine at least two families before treating a subsystem as "trusted":
1. **Reference** — compare to trusted implementation (high setup cost)
2. **Golden/snapshot** — freeze expected output, fail on diff (fast)
3. **Metamorphic relation** — same program under transformation (no single "right" number)
4. **Formal** — proof or exhaustive enumeration over small domain (expensive, strongest)
5. **Seal** — cryptographic binding of artifact to policy

## Failure Modes

| Failure | Cause | Fix |
|---------|-------|-----|
| Spec has no test/invariant/bench | Violates L4 TESTABILITY | Add test section to spec |
| Vector schema mismatch | FORMAT-SPEC-001.json violation | Align vector to schema |
| Golden diff | Semantic regression in codegen | Fix spec or regenerate |
| Seal stale | Spec changed without reseal | Run `tri seal` |

## Evidence Format

Conformance results stored in `evidence/conformance/`:
- `coverage_matrix_<date>.json` — per-spec compilable/blocked/unsupported counts
- `conformance_result_<date>.json` — tier results with pass/fail counts

Schema validation: `SCHEMA_V2.json`, `VERDICT_SCHEMA.json`

## Acceptance Criteria

- [ ] Every `.t27` spec contains at least one test/invariant/bench
- [ ] Conformance vectors validate against SCHEMA_V2.json
- [ ] All tiers pass (100% for measured specs)
- [ ] Blocked specs classified with reasons (not treated as regressions)
- [ ] Seal hash current for all changed specs
