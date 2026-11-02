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

## Priority order for IGLA CODER (13M ternary, byte vocab, warm-start)

1. F17 re-warm schedule (2308.04014) - cheapest, affects the next run now.
2. F18 CPT loss instrumentation (2505.07796) - runner change, saves budget.
3. F16 data mixing law fit (2403.16952) - uses existing per-domain evals.
4. F15 median-quantization ablation (2407.09527) - small-model ternary.
5. F14 synthetic curriculum (2305.07759) - v0.4 corpus lever.
6. F13 DoReMi DRO tuner (2305.10429) - learned mixture, after F16.
