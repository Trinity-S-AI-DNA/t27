
## Addendum (fetch 2): TinyStories + Deduplication — the two papers closest to our bottleneck

**TinyStories — arXiv:2305.07759** (Eldan & Li, 2023; ID verified via arXiv
export API — note 2305.16264 is Muennighoff's data-constrained paper, an easy
ID collision). Models **below 10 million total parameters** — or a single
transformer block — trained on a SYNTHETIC dataset (GPT-3.5/4-generated short
stories, tiny vocabulary) produce fluent, consistent, diverse multi-paragraph
text with near-perfect grammar and reasoning. Evaluation paradigm: GPT-4
grades generations like a teacher (grammar/creativity/consistency).

Implications for our ruler:
1. Sub-10M byte-level models CAN reach task-valid output — the wall is data
   composition and curriculum, not a scale wall. Our task-format pack
   (prefix-0x00-body documents cut from real compile-verified specs) is the
   same class of synthetic instructional data TinyStories used.
2. TinyStories curriculum insight: small models need TWO slabs — broad
   knowledge + task reasoning. Our analog: general spec-LM slab + task-format
   slab; single-variable A/B next (slab mixing ratio on the 24-task ruler).
3. Their evaluation paradigm maps to our closed benchmark: instead of GPT-4
   grading, t27b compile + the module's own tests grade — stricter and free.

**Deduplicating Training Data — arXiv:2107.06499** (Lee et al., ACL 2022).
Near-duplicates in training data cause >1% verbatim output memorization;
deduplication gives 10x less memorized output, FEWER steps to same/better
accuracy, and removes train-test overlap (>4% of standard val sets) ->
accurate evaluation.

Implications:
1. Grounds feature F5 (MinHash-lite dedup) as a training-efficiency feature,
   not just hygiene: fewer steps to the same accuracy on deduped data.
2. Our leak discipline (v0.3 disjoint file splits, benchmark provenance
   rejection) matches the paper's train-test overlap concern; the audit now
   also covers NEAR-duplicates between train and benchmark tasks.
3. Verbatim-output symptom we measured (48 spaces / degenerate continuations)
   is consistent with repetition-heavy training data — dedup + diversity is
   the countermeasure our v0.4 plan already encodes.
