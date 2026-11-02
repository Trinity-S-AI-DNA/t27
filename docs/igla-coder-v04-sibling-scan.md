# v0.4 Sibling-repo scan — verdict (subagent survey, 2026-11-02)

Repos: ~/trinity @ blog/backend-shootout (cf05fbe81), ~/trinity-fpga @
wasm-cmp-superfleets (45ab061ee, blob:none partial), ~/trios @ main.

## Verdict table

| Repo | .t27 | .tri/.vibee | gen tree | strict .t27->gen pairs | real vibee->output pairs | .tri->src/*.zig |
|---|---|---|---|---|---|---|
| trinity | 5,216 (5,107 = stale vendored website mirrors of t27's own specs) | 790/3,964 (188 skeleton-stamped) | **absent** (placeholders) | **0** | **22** (3.46 MB, git-tracked) | 221 (185 hand-sized -> MIXED provenance) |
| trinity-fpga | 72 (stale t27 copies) | 712/1,978 | placeholders | **0** | 28 = byte-copies of trinity's | 201 (same MIXED) |
| trios | 0 | 0 | none | 0 | 0 | 0 |

## Quality findings

- trinity/output/ bucket: REAL generated pairs (headers "Generated from .vibee
  specification"). Substantive specs: sacred_language_model (11.4 KB spec ->
  2.96 MB zig), ternary_matmul, sacred_formula, vibee_self_hosting_v1,
  trit_alu (7.2 KB). Skeleton-stamped ("Created by: tri strict fix"): 188/460
  vibee specs — excluded from the quality bucket. Domain skew: cycle99/100
  self-agent dashboards dominate -> per-domain cap needed.
- .tri -> src/*.zig pairs are NAME-MATCHED implementations (e.g. 235 B doc ->
  8.4 KB hand-written module), a DIFFERENT provenance class: separate bucket
  with per-pair verification, never mixed into spec->gen.
- Spec->Verilog pairs found (only place): bitnet_mac / trinity_ai_core /
  trit_alu -> .v — valuable for the Verilog-backend slice; 2 of 3 carry the
  skeleton-spec caveat.
- Tokenizer: NO compatible BPE tables in siblings (zero MERGE_LEFT hits);
  vendored igla/coder/tokenizer.t27 is an older incompatible snapshot.
  t27's specs/nn/hslm_tokenizer.t27 stays the single tokenizer source.

## Impact on the v0.4 plan (revised order)

1. **Main scale lever is NOT siblings** — it is gen-coverage expansion on the
   t27 HEAD itself: v0.3-real matched only 116 of the spec set because gen/
   artifacts exist for ~6% of specs; running t27c/t27b emission over the
   remaining tracked specs is mechanical and produces compile-backed pairs at
   full-repo scale.
2. Sibling add-on bucket: trinity/output 22 pairs (5 substantive), per-domain
   cap, skeleton-stamp exclusion — small but real diversity.
3. Verilog slice: 3 pairs (2 with skeleton caveat) — parked for the
   verilog-backend experiment, not the core corpus.
4. Excluded forever-classes: skeleton-stamped specs, name-matched
   implementations, stale vendored mirrors, trios (docs-only).
