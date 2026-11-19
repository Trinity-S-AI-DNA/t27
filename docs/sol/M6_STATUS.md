# SOL roadmap M6 -- evidence hardening status

Date 2026-11-19. Status: **CLOSED by owner 2026-11-19**. Decision recorded in `docs/sol/OWNER_DECISIONS.md` (M6)
(see `docs/sol/OWNER_DECISIONS.md`). Issue: `Trinity-S-AI-DNA/t27#14125`.

## 1. What was added

New `specs/sol/evidence_seal.t27`. It imports `decision_ledger`, `impact_assessment`,
`constitutional_quorum` and `tri::crypto` (SHA-256, Ed25519) and changes none of them.

| Area | Before (M5) | After (M6) |
|---|---|---|
| Ledger manifest | unsigned SHA-256 over the chain; a full rewrite recomputes it | `SignedManifest`: an auditor (role AUDITOR) signs root, length, rules version and signer id |
| Manifest check | `manifest(chain)` compared by the caller | `verify_manifest(chain, m, key)`: chain verifies, root, length and rules version match, key is the signer's registered auditor key, signature verifies |
| Truncation | a shortened chain verifies on its own | the signed length refuses it |
| Impact assessment | unsigned, caller-authored | `SignedAssessment`: an evaluator signs every field plus the assessor id; `sealed_permit` needs that signature and `gated_permit` |
| Retention | none | `RETENTION_MIN_ENTRIES = 2`; `prune_allowed` refuses pruning inside the window |

All digests use full-width fields (64-byte hashes, u16/u32 big-endian, booleans as 0/1).

## 2. Tests (`m6_evidence.t27` 9/9, `evidence_seal.t27` 1 invariant proved)

1. an honest signed manifest verifies;
2. a rewritten chain with recomputed hashes is refused, re-rooted or signed by a non-auditor;
3. a chain with dropped tail entries is refused, even with root and length recomputed;
4. each manifest field (root first and last byte, length, rules version, signer, signature) is bound;
5. a signed assessment gives a permit; editing `affected_count` after signing blocks it;
6. every assessment field and the assessor id is bound;
7. a non-evaluator signer or a zero signature gives no permit;
8. a valid signature cannot rescue an assessment the gate denies;
9. pruning inside the retention window is refused.

## 3. Reproducible verification (FR-005)

From a checkout of `specs/sol` with zig 0.17.1 and t27c carrying the #14110 fix:

```
t27c test-report --all --specs-dir specs/sol
```

Expected lines: `specs BLOCKED 0`, `tests run 88`, `FAIL 0`. The FAIL line is the verdict:
`test-report` exits 0 even when tests fail (compare `Trinity-S-AI-DNA/t27#7309`).

| Run | specs BLOCKED | tests run | FAIL |
|---|---|---|---|
| M6 tree (independent rerun by the orchestrator, VPS) | 0 | 88 | 0 |
| negative control: manifest signature check skipped (implementer run) | 0 | 88 | 2 |

The negative control failed the rewritten-chain and dropped-tail tests: without the signature an
attacker who re-roots the manifest is accepted. 88 = 79 from M5 plus 9 M6 tests.

## 4. Residual risk (not claimed by M6)

- **Manifest buffer.** `decision_ledger::manifest` packs 128 bytes per entry into a 512-byte buffer,
  so a chain longer than 4 entries overruns it. M6 tests use 4 entries. Fix belongs in
  `decision_ledger.t27` under its own issue (for example sign the head `entry_hash`, which already
  commits to the whole chain).
- **Key custody.** Keys are the public TEST seeds of `constitutional_quorum`; this proves the
  mechanism, not custody. Production keys and rotation: M11/M12.
- **No trusted time.** Retention counts entries, not days; there is no timestamp authority.
- **External manifest publication** (storing the signed manifest outside the ledger host) is a
  deployment step, M9/M12; M6 defines the record and its check.
- `checked passes 0` caveat from M0 still holds.

## 5. Left for closure

- none: M6 closed by owner 2026-11-19.

No push, PR, merge, deploy or publication was done for M6.

`phi^2 + 1/phi^2 = 3 | TRINITY`
