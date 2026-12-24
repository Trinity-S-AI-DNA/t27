---
name: evidence-gates
description: Use when creating, validating, or sealing evidence artifacts — extract evidence schema, hash formats, manifest rules, and gate criteria from Trinity-S-AI-DNA/t27 evidence/ and .trinity/seals/.
version: 1.0.0
author: Hermes Agent
license: MIT
metadata:
  hermes:
    tags: [evidence, seal, hash, manifest, gates, verification]
    related_skills: [t27-compiler, t27-conformance, ci-golden-chain]
---

# evidence-gates Skill

## Purpose

Create, validate, and seal evidence artifacts for `.t27` specs and FPGA builds. Extract evidence schema, SHA-256 hash formats, manifest rules, and gate criteria. Source of truth: `Trinity-S-AI-DNA/t27` at `evidence/`, `.trinity/seals/`, `.trinity/experience/`.

## When to Use

- You need to create an evidence JSON artifact
- You need to seal a spec revision with a cryptographic hash
- You need to validate evidence against a schema
- You need to update ARTIFACT_MANIFEST.txt / ARTIFACT_HASHES.txt
- You need to check gate pass/fail criteria for evidence
- You need to record run experience in `.trinity/experience/`

## Source References (read-only, no modification)

| Area | Path | Commit |
|------|------|--------|
| Evidence root | `evidence/` | `0e7aae1` |
| Seals directory | `.trinity/seals/` | `0e7aae1` |
| Experience log | `.trinity/experience/` | `0e7aae1` |
| Receipts | `.trinity/receipts/` | `0e7aae1` |
| Repo policy | `.trinity/repo_policy.json` | `0e7aae1` |
| Agent events | `.trinity/agent_events.jsonl` | `0e7aae1` |
| Conformance evidence | `conformance/` | `0e7aae1` |
| ARTIFACT_MANIFEST | `ARTIFACT_MANIFEST.txt` (t27-lamb-labs) | — |
| ARTIFACT_HASHES | `ARTIFACT_HASHES.txt` (t27-lamb-labs) | — |
| Evidence schema | `evidence/pi-ai-timeout/` | `0e7aae1` |

## Evidence Artifact Types

| Type | Description | File Pattern |
|------|-------------|--------------|
| Seal | Cryptographic binding of spec to generated artifact | `.trinity/seals/<module>.json` |
| Conformance | Tier pass/fail results | `evidence/conformance/coverage_matrix_<date>.json` |
| Bitstream | FPGA bitstream generation evidence | `evidence/bitstream_generation/generation_evidence.json` |
| Experience | Run experience log | `.trinity/experience/<date>_ring-<N>.json` |
| Manifest | File inventory with hashes | `ARTIFACT_MANIFEST.txt` |
| Hashes | SHA-256 hashes per artifact | `ARTIFACT_HASHES.txt` |

## Seal Format (from .trinity/seals/)

Seal JSON files bind a module/revision to a SHA-256 hash. Example pattern:

```json
{
  "module": "<module_name>",
  "spec_path": "specs/<path>/<module>.t27",
  "spec_revision": "<git_commit_sha>",
  "generated_artifacts": ["gen/verilog/<module>.v", "gen/zig/<module>.zig"],
  "seal_hash": "<sha256_of_concatenated_artifacts>",
  "verified_by": "tri seal",
  "timestamp": "<ISO-8601>"
}
```

## Hash Format

All artifacts use SHA-256. Hash format in ARTIFACT_HASHES.txt:
```
<sha256_hex>  <repository-relative_path>
```

## Commands

```bash
# Seal a spec revision
t27c seal specs/<path>/<module>.t27

# Verify seal
t27c validate-gen-headers

# Record experience
# Written to .trinity/experience/ as JSON

# Update manifest (t27-lamb-labs)
python3 scripts/manifest.py

# Generate evidence JSON
# Include: tool versions, part number, hash, verdict, timestamps
```

## Invariants

- **L2 GENERATION**: Evidence binds generated artifacts, not hand-edited files
- **Seal coverage CI**: seal staleness checked via `seal-staleness-warn.yml` workflow
- **Gate rule**: seal staleness = failure; unsealed spec = neutral

## Failure Modes

| Failure | Cause | Fix |
|---------|-------|-----|
| Stale seal | Spec changed without reseal | Run `tri seal` on changed spec |
| Hash mismatch | Artifact modified after sealing | Regenerate artifact, reseal |
| Missing evidence | Gate not run | Run conformance/PnR, capture evidence |
| Schema mismatch | Evidence doesn't match schema | Align to SCHEMA_V2.json / VERDICT_SCHEMA.json |

## Gate Criteria (from CI)

- **seal-coverage.yml**: seal coverage must meet threshold
- **seal-staleness-warn.yml**: warns when seals are stale
- **claw/t27f**: changed specs judged by their seals
- **emit-bitexact-gate.yml**: bit-exactness gate for FPGA builds

## Evidence Validation Checklist

- [ ] Evidence JSON validates against schema
- [ ] SHA-256 hash recorded for each artifact
- [ ] Seal hash matches spec revision
- [ ] Tool versions documented (yosys, nextpnr, xc7frames2bit, etc.)
- [ ] Part number specified (xc7a200tfbg484-2, etc.)
- [ ] Verdict (pass/fail) explicitly stated
- [ ] Timestamp included
- [ ] Manifest updated (ARTIFACT_MANIFEST.txt)

## Acceptance Criteria

- [ ] Every deliverable has an evidence JSON with SHA-256 hash
- [ ] Seal artifacts current for all changed specs
- [ ] ARTIFACT_MANIFEST.txt reflects current file inventory
- [ ] Gate criteria documented and checkable
- [ ] No evidence claim without measurement (no "HTTP 200 only" claims)
