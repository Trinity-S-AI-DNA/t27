# t27b Feature List — IGLA CODER line (science-grounded)

**Date:** 2026-11-02 · Owner authorization: new t27b features approved.
**Grounding:** 8 verified papers — Chinchilla (2203.15556), Data-Constrained
scaling (2305.16264), MobileLLM (2402.14905), phi-1 Textbooks (2306.11644),
BitNet b1.58 (2402.17764), Speculative Decoding (2211.17192), FlashAttention
(2205.14135), PagedAttention (2309.06180). Our measurements: 5-run ladder
(4.49M→12.69M params, 82K→4.5M tokens), CPU step profile (94.2% matmul),
task-metric 0/24 at ≤4.5M tokens (Chinchilla deficit 0.35 tok/param vs ~20).

Every feature: .t27 spec first, t27b-verified, acceptance stated. Host keeps
only primitives (open/read/write/close, driver calls). No rule duplication.

---

## TIER 1 — data path (feeds the ruler; phi-1 + Muennighoff justify)

### F4. BPE trainer in .t27 (train merges from a corpus)
- Science: byte-level BPE tables are currently PORTED (hslm_tokenizer.t27);
  a trainer enables v0.4+ tokenizers per-corpus without external tools.
- Spec: merge-count loop (priority = pair frequency, tie by join order —
  the ported scan logic run in reverse), candidate pruning cap.
- Acceptance: trained table reproduces the ported table on the HSLM corpus
  (byte-exact), determinism across runs (xorshift seed), benches.
- Effort: S-M. Tier-1 because the sibling corpus (trinity 8,847 specs) needs
  its own vocab before token-level training makes sense.

### F5. Corpus dedup pass (MinHash-lite) in .t27
- Science: Muennighoff removes commonly used filters / dedups to extend
  effective unique data; phi-1: quality gates are the lever in our size class.
- Spec: shingle → hash (FNV/xorshift integer ops — t27b-native) → bucket
  sketch → Jaccard-ish threshold report. Output: drop-list per pair.
- Acceptance: a planted duplicate pair is flagged; clean pairs pass; benches.
- Effort: S. Runs on v0.4 candidates BEFORE they enter the ruler.

### F12. Chinchilla/data-constrained budget LAW in .t27
- Science: ~20 tok/param compute-optimal (Chinchilla); ≤4 epochs (Muennighoff).
- Spec: given params + unique_tokens -> max_value_tokens = min(4×unique,
  k×params), verdict on a proposed run (gate for GPU-criterion C and for CPU
  marathons), k declared as an assumption constant with F_MEASURED=false.
- Acceptance: verdict tests on our ladder (12.69M params, 1.67M unique ->
  max 6.68M tokens: warm-start run 5 was AT the cap — law retro-validates).
- Effort: S. This law already governs the next training decision.

## TIER 2 — native vertical (after R0/R1; the model task itself)

### F1. Speculative decoding pair (draft 4.49M 13m + target 12.69M 25m)
- Science: exact outputs, 2-3× speedup, no retraining (2211.17192).
- Both models exist in OUR ladder and share the byte tokenizer — the paper's
  core observation (easy subtasks approximated by a small model) fits
  spec-completion: bodies are highly predictable → high draft acceptance.
- Spec: draft-K loop + target verification + rejection sampling (greedy
  variant: token equality check — simpler, exact); acceptance: greedy output
  IDENTICAL to target-only greedy, measured tok/s + acceptance rate.
- Effort: M. Depends on R0 vertical (both forwards in t27).

### F11. Immediate block-wise weight sharing (MobileLLM-LS recipe)
- Science: same weights applied twice per block, +0.7/0.8% quality, zero
  size cost (2402.14905).
- Spec: trivial once the R0/R1 vertical exists — call the block fn twice;
  the paper's block-share is our `blk(x)` re-invocation.
- Acceptance: task-metric delta on the ruler (single-variable experiment).
- Effort: S (spec-level) — the cheapest capacity-like lever.

### F7. Weight-export banks + loader (Track C, R0 dependency)
- Binary bank format (name/sha/shape header like MSLH) + host_read loader in
  the ml-backend + hash-verify before use; corrupted/truncated/foreign file
  rejection tests (extends file_io_contract damaged-file tests to this layout).
- Acceptance: fresh-process reload reproduces R0 generations; damaged files
  rejected with distinct codes.
- Effort: S-M.

## TIER 3 — scale-up levers (measured profile: 94.2% matmul)

### F2. Tiled (FlashAttention-style) attention in .t27
- Science: IO-aware exact attention (2205.14135); our speed=3 layer-wise
  windows are the same tiling instinct applied to training.
- Spec: block-wise QK^T+softmax+V accumulation with running max/denominator
  (numerically stable online softmax); acceptance: bit-exact vs naive on
  small ctx, memory O(block) not O(T²) — measured via arena high-water.
- Effort: M. Becomes decisive at seq ≥2048 (P6 scale-up), not at seq 256.

### F3. Paged KV-cache on arena_heap (PagedAttention-lite)
- Science: near-zero cache waste via paging (2309.06180).
- Spec: page table over arena slots, per-sequence page lists, append/lookup;
  acceptance: generation parity + measured waste ≈ arena overhead only.
- Effort: M. Relevant for serving/batch decode (post-R5).

### F6. int8 × packed-trits GEMM — FIRST MEASUREMENT (t27t #457)
- Science/law: NOT_MEASURED; the CPU step profile says matmul dominates.
- Spec: unpack-ternary-trits-to-int8 vs packed-loop GEMM kernels; acceptance:
  bit-exact vs unpacked reference + tok/s both variants (this closes #457
  honestly, on AArch64 — a real first datapoint, GPU numbers stay separate).
- Effort: M. Measured BEFORE any R3 forecast cites it (owner directive).

## TIER 4 — compiler/runtime development tasks (Track B, coordinate separately)

### F9. Tensor descriptor ABI (#8972 extension)
dtype/shape/strides/storage/bounds/device descriptor; slices exportable.
Unblocks: weight-file loading through t27b objects, clean Tensor API per
owner Track B. Acceptance: pilot_r0a slice-fns become exported directly.
Effort: L (compiler-side).

### F10. Writable data section for t27b objects
module-var state in objects (currently refused: "no writable data section").
Unblocks: stateful native runtime without ml-backend; owner Track A/B.
Effort: L (compiler-side).

---

## Sequencing (single-variable, each measured on the fixed 24-task ruler)

1. F12 (law) + F5 (dedup) + F4 (BPE trainer) — data path for v0.4
2. R0 vertical (in flight) -> F7 banks -> F1 speculative pair + F11 block-share
3. F6 #457 measurement (native, closes the law's open flag)
4. F2/F3 at scale-up; F9/F10 as compiler epics via owner coordination
