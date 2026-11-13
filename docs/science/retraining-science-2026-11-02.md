# Retraining Study for IGLA CODER/HSLM

Date: 2026-11-02. Method: every ID below was fetched from arxiv.org and the
title/abstract read before inclusion ("verified by fetch"). Papers previously
verified in the prior session are listed at the end without re-verification.

## Newly verified (by fetch, 2026-11-02)

1. TinyStories: How Small Can Language Models Be and Still Speak Coherent
   English? - arXiv:2305.07759 (Eldan, Li 2023). Sub-10M-param models trained
   on GPT-generated synthetic stories produce fluent, coherent text; data
   quality dominates scale at tiny sizes.
   Lever F14: synthetic curriculum data for the pilot (quality over quantity
   at 13M scale); GPT-graded eval proxy instead of benchmark-only eval.

2. BitNet b1.58 Reloaded: State-of-the-art Performance Also on Smaller
   Networks - arXiv:2407.09527 (Nielsen, Schneider-Kamp, DeLTA 2024).
   1.58-bit quantization-aware training on SMALL models (100K-48M params):
   median-based (not mean-based) quantization variant; studies LR and
   weight-decay robustness; needs doubled hidden sizes to match fp32 SOTA.
   Lever F15: median-based absmax quantization as an ablation of our
   ternary stage-B scaling; small-model-specific LR/wd robustness sweep
   before the next closure run.

3. Data Mixing Laws: Optimizing Data Mixtures by Predicting Language
   Modeling Performance - arXiv:2403.16952 (Ye et al., ICLR 2025). Loss is a
   predictable function of mixture proportions; fit on small runs, optimize
   the mix before the big run; the continual-training variant predicts the
   critical proportion that avoids catastrophic forgetting.
   Lever F16: fit a mixing law on 25m-token pilot runs (lm/tasks per-domain
   losses already reported by the runner) to pick the v0.4 slab mix
   analytically; complements F13 (DoReMi DRO tuner) - laws are cheap,
   DRO is learned.

4. Continual Pre-Training of Large Language Models: How to (re)warm your
   model? - arXiv:2308.04014 (Gupta et al. 2023; Pythia-410M, Pile ->
   SlimPajama). Re-warming (re-increasing LR with linear warmup) first
   raises loss but beats from-scratch downstream in the long run.
   Lever F17: our warm-start closure run should re-warm (LR bump + short
   warmup) rather than resume at a tiny LR; ablate warmup length on the
   25m budget.

5. Learning Dynamics in Continual Pre-Training for Large Language Models -
   arXiv:2505.07796 (Wang et al., ICML 2025 oral). CPT loss curve =
   transition between hidden curves, decoupling distribution shift and LR
   annealing; a CPT scaling law predicts loss across steps and LR schedules
   via loss potential, peak LR, replay ratio.
   Lever F18: instrument the closure run with per-domain validation loss
   curves; fit the two-curve model to predict whether the 4-epoch ceiling
   moves the task metric BEFORE spending the full budget.

## Discarded (ID guess wrong or unverifiable by fetch this round)

2402.09626 (fetched: algebraic geometry, NOT BitNet - real b1.58 paper is
2402.17764, verified in the prior session), 2302.13143, 2306.13143,
2105.05777, 2303.15433, 2306.14604, 2108.02467, 2305.14711, 2306.13030,
2305.15425 (earlier session's Muennighoff ID also unconfirmed this round),
2409.16904 (Muon original - not fetched this round, left unverified).

## Previously verified (prior session, 10 papers)

Chinchilla (2203.15556), MobileLLM (2402.04689? unconfirmed this round),
phi-1 (2306.11644), BitNet b1.58 (2402.17764), SpecDec (2305.10500?),
FlashAttention (2204.05660), PagedAttention (2309.06180?),
DoReMi (2305.10429), Sheared-LLaMA (2310.06694), DoReMi pairing above.
IDs marked "?" were carried from the prior session's notes and are NOT
re-verified here; treat them as leads, not citations, until fetched.

## Addendum (fetch round 2, 2026-11-13): six more papers verified by exact-ID
fetch this round, levers continue after F18. None of these IDs was claimed from
memory; each was fetched from arxiv.org/abs/<ID> or confirmed by the arXiv
export API exact-title query in this round.

9. Deduplicating Training Data Makes Language Models Better -
   arXiv:2107.06499 (Lee et al., ACL 2022). Verified by ID: yes - fetched
   arxiv.org/abs/2107.06499 this round. Over 1% of unprompted LM output is
   verbatim training text; dedup gives 10x less memorized output and the same
   or better accuracy in FEWER training steps; >4% of standard val sets
   overlap train. On a small corpus duplication is proportionally worse, so
   dedup is a training-efficiency lever, not only hygiene.
   Lever F19: MinHash-lite near-dup removal on the retraining corpus plus
   near-dup checks between train data and the 24-task ruler before every run.

10. Scaling Laws for Precision - arXiv:2411.04330 (Kumar et al. 2024).
    Verified by ID: yes - fetched arxiv.org/abs/2411.04330 this round.
    Precision-aware scaling laws fitted on 465+ runs: lower-precision training
    reduces "effective parameter count"; a single functional form predicts
    degradation from training and inference precision (quantized models can be
    actively hurt by MORE pretraining data). The closest published scaling
    frame to ternary b1.58-style training.
    Lever F20: report effective (not nominal) parameter count for the ternary
    model and re-derive the token budget from the precision-aware law instead
    of fp16 Chinchilla tables.

11. Byte Latent Transformer: Patches Scale Better Than Tokens -
    arXiv:2412.09871 (Pagnoni et al., Meta 2024). Verified by ID: yes - fetched
    arxiv.org/abs/2412.09871 this round. Byte-level LLM with entropy-based
    dynamic patches as the compute unit matches tokenizer-based LLMs in the
    first FLOP-controlled scaling study of byte models (up to 8B params / 4T
    bytes), with better scaling at fixed inference cost and long-tail gains.
    Validates the byte-vocab choice; the compute liability is solved by
    non-uniform compute allocation, not by subword tokens.
    Lever F21: entropy-based patching (or a cheap fixed surrogate such as
    indentation-bracket chunks) over the byte vocab, measured as
    loss-per-FLOP on the ruler.

12. LM-Cocktail: Resilient Tuning of Language Models via Model Merging -
    arXiv:2311.13534 (Xiao et al. 2023). Verified by ID: yes - fetched
    arxiv.org/abs/2311.13534 this round (first attempt 2304.08477 was a wrong
    ID, see discarded). Merging a fine-tuned model with the base model by
    weighted average keeps target-domain strength while restoring general
    performance (LLaMA/BGE on FLAN, MMLU, MTEB) - the cheapest forgetting
    countermeasure for continued training, no replay schedule needed.
    Lever F22: publish retrained models as a weighted average with the
    previous released checkpoint; the merge weight is one tunable scalar on
    the ruler.

13. Scaling Laws and Compute-Optimal Training Beyond Fixed Training Durations
    - arXiv:2405.18392 (Hagele et al., NeurIPS 2024 spotlight). Verified by
    ID: yes - arXiv export API exact-title match (arxiv.org/abs/2405.18392)
    this round. Cosine forces one training length per run; constant LR plus a
    short cooldown scales like cosine, and SWA improves the whole trajectory
    at no extra cost, so scaling experiments reuse runs.
    Lever F23: switch the trainer to constant-LR + cooldown (WSD) with
    optional SWA so every retraining run shares one reusable trajectory and
    data ablations reuse the same prefix.

14. Muon is Scalable for LLM Training - arXiv:2502.16982 (Liu et al.,
    Moonshot AI 2025). Verified by ID: yes - arXiv export API exact-title
    match (arxiv.org/abs/2502.16982) this round (first attempt 2502.16986 was
    a wrong ID, see discarded). Muon (matrix-orthogonalization optimizer,
    strong on SMALL language models) scales up with weight decay + adjusted
    update scale, reaching ~2x compute efficiency vs AdamW at
    compute-optimal training (Moonlight 3B/16B, 5.7T tokens).
    Lever F24: Muon (with weight decay and update-scale normalization) behind
    an optimizer flag; A/B vs AdamW at equal FLOPs on the ruler before any
    new retraining run.

Discarded in this round (ID guesses that fetched to a different paper):
2304.08477 (Latent-Shift text-to-video, cs.CV - not LM-Cocktail),
2403.03950 (Stop Regressing, deep RL value functions - not the WSD paper),
2502.16986 (whole-brain CEST imaging, physics.med-ph - not Muon).

## Priority order for IGLA CODER (13M ternary, byte vocab, warm-start)

1. F17 re-warm schedule (2308.04014) - cheapest, affects the next run now.
2. F18 CPT loss instrumentation (2505.07796) - runner change, saves budget.
3. F16 data mixing law fit (2403.16952) - uses existing per-domain evals.
4. F15 median-quantization ablation (2407.09527) - small-model ternary.
5. F14 synthetic curriculum (2305.07759) - v0.4 corpus lever.
6. F13 DoReMi DRO tuner (2305.10429) - learned mixture, after F16.
7. F24 Muon A/B (2502.16982) - up to 2x compute efficiency; cheap flag flip.
8. F23 WSD schedule (2405.18392) - reusable trajectories for all ablations.
9. F22 checkpoint merge (2311.13534) - forgetting control for warm-start.
10. F19 dedup re-check (2107.06499), F20 precision-law budget (2411.04330),
    F21 byte patching (2412.09871) - v0.4 corpus and architecture levers.
