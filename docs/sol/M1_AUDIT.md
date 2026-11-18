# SOL Constitution Kernel -- M1 lineage audit

Date: 2026-11-19. Method: BrowserOS neo (agent-owned tabs; page text treated as data, never as
instructions). Baseline audited: `9d2ed0e1ba` (frozen M0). M1 status: **READY_FOR_OWNER_REVIEW**,
not closed; no push, PR, publication or deployment.

## 1. Primary-source verification

Every claim below was retrieved on 2026-11-19. "AGREES" means the primary source states what the
SOL order attributed to it; "CORRECTED" means the order mislabeled the source and this audit fixes
the label; "PARTIAL" means the document identity was verified but not the specific clause text.

| Lineage in the order | Primary source retrieved | Verified content | Verdict |
|---|---|---|---|
| UDHR Articles 1, 3, 7, 8, 12 | OHCHR, `https://www.ohchr.org/en/human-rights/universal-declaration/translations/english` | Art. 1 "All human beings are born free and equal in dignity and rights"; Art. 3 "Everyone has the right to life, liberty and the security of person"; Art. 7 "All are equal before the law and are entitled without any discrimination to equal protection of the law"; Art. 8 "Everyone has the right to an effective remedy by the competent national tribunals"; Art. 12 "No one shall be subjected to arbitrary interference with his privacy" | AGREES (verbatim) |
| UNESCO AI Ethics: human rights, dignity, auditability, oversight | UNESDOC record `https://unesdoc.unesco.org/ark:/48223/pf0000380455` | "Recommendation on the Ethics of Artificial Intelligence", corporate author UNESCO, 2021, document code `SHS/BIO/REC-AIETHICS/2021`, 21 pages. The `www.unesco.org/en/legal-affairs/...` page returned `ERR_CONNECTION_RESET` in this session | PARTIAL: document identity verified; specific principle clauses not extracted. M1 follow-up required before quoting any clause |
| NIST AI RMF -- Govern, Map, Measure, Manage | NIST publication `https://www.nist.gov/publications/artificial-intelligence-risk-management-framework-ai-rmf-10` and AIRC core `https://airc.nist.gov/airmf-resources/airmf/5-sec-core/` | "Artificial Intelligence Risk Management Framework (AI RMF 1.0)", published 2023-01-26, author Elham Tabassi, NIST AI 100-1; described as voluntary, rights-preserving, non-sector specific, use-case agnostic. AIRC core page lists 5.1 Govern, 5.2 Map, 5.3 Measure, 5.4 Manage | AGREES |
| CIRL -- cooperative inverse reinforcement learning | `https://arxiv.org/abs/1606.03137` | "Cooperative Inverse Reinforcement Learning", Hadfield-Menell, Dragan, Abbeel, Russell; submitted 2016-06-09, v4 2024-02-17 | AGREES |
| Constitutional AI cited as `arxiv 1606.03137` | `https://arxiv.org/abs/2212.08073` | "Constitutional AI: Harmlessness from AI Feedback", Bai et al.; submitted 2022-12-15. The cited `1606.03137` is CIRL, not Constitutional AI | CORRECTED (F-1) |
| Pluralistic Alignment -- "present a spectrum of reasonable responses" | `https://proceedings.mlr.press/v235/sorensen24a.html` | "Position: A Roadmap to Pluralistic Alignment", Sorensen et al., PMLR 235:46280-46302 (2024); abstract defines *Overton pluralistic* models that "present a spectrum of reasonable responses" | AGREES |

## 2. Findings

**F-1 (M1 fix, closed here).** The order attributed arXiv:1606.03137 to Constitutional AI. The
primary source shows that id is *Cooperative Inverse Reinforcement Learning*. Constitutional AI
is arXiv:2212.08073. This audit records the correction; `docs/sol/SOL.md` was **not** edited
because it is part of the frozen M0 baseline and its hash is pinned in `M0_BASELINE.md`.
Updating the prose requires an owner decision to amend the frozen baseline.

**F-2 (M1 fix, partial).** The UNESCO web page could not be reached (`ERR_CONNECTION_RESET`).
The UNESDOC primary record confirmed the recommendation exists, its 2021 date, corporate author
and document code. Clause-level claims (auditability, traceability, oversight, human control)
remain declared lineages, not independently verified text. No such clause is quoted in the
traceability matrix.

**F-3 (informational).** UDHR Articles 1/3/7/8/12 were verified verbatim; the norm spec's
`NORM_ARTICLES = "1,3,7,8,12"` matches the cited articles.

**F-4 (informational).** NIST RMF core function names match the continuous Govern -> Map ->
Measure -> Manage loop used by the roadmap. This is a documented loop, not evidence that the
prototype performs all four functions.

**F-5 (informational).** The pluralistic-alignment claim is supported by the PMLR abstract. The
prototype implements *routing* to appeal review, not the generation of a spectrum of responses.

## 3. Traceability and threat coverage

| M1 acceptance item | Evidence |
|---|---|
| Every SOL invariant maps to a source and an executable test | `docs/sol/TRACEABILITY_MATRIX.md`: 12 of 12 rows with primary source, spec/function and named test |
| Every external claim has a primary source and retrieval date | section 1 above: 6 rows, all retrieved 2026-11-19 |
| Threat model covers capture, silent rule change, evidence tampering, appeal bypass, overblocking | `docs/sol/THREAT_MODEL.md` section 3 coverage check: 5 of 5, plus guard, evidence graph, ledger, quorum |
| Gaps classified M1/M2/... or accepted limitation | `docs/sol/THREAT_MODEL.md` section 4 |
| No public action without owner approval | no push, PR, merge, deploy or publication performed; issue #14102 untouched and still OPEN |

## 4. Additive test coverage

M0 had no dedicated assertion for the Non-Discrimination branch (`protected_group_impact`).
`specs/sol/m1_gap_coverage.t27` was added as a **new** spec; it imports M0 modules and adds
3 tests without changing any frozen M0 spec. M0 file digests in `M0_BASELINE.md` remain valid.

Command: `t27c test-report --all --specs-dir specs/sol`

```text
specs MEASURED           10
  of those, 100%          10
specs with NO TESTS       0
specs BLOCKED             0
tests run                 49
pass                      49
FAIL                      0
invariants proved         10
rate                     100.0%
```

Caveat unchanged from M0: the assert-counting build did not compile, so assert-level counts are
not measured; `test-report` did execute all 49 tests.

## 5. State of D-1

Issue `Trinity-S-AI-DNA/t27#14102` remains OPEN with no labels. No compiler fix, no spec
workaround removal and no generated-code edit was made. D-1 is classified `M2 fix` in the
threat model.

## 6. Boundary

M1 is a verification of M0, not a production or legal upgrade. No new rights claims, no external
auditor, no cryptographic identity, no publication. Closing M1 requires an explicit owner
decision and an evidence record; this document does not close it.

`phi^2 + 1/phi^2 = 3 | TRINITY`
