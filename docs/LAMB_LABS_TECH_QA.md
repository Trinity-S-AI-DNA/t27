# Lamb Labs technical Q&A

This document prepares Dmitrii for hard technical questions on the Niki Kotecha call.
It is internal reference material — not required reading for Niki.

## Why binary weights?

Binary weights reduce storage to 1 bit per weight and enable direct hardware
mapping. A weight is either `-1` or `+1`, so a weight-activation product becomes
sign selection (`+a` or `-a`) rather than general-purpose multiplication. This
eliminates multipliers from the datapath; the entire dot product reduces to an
adder tree over signed activations.

On an FPGA, a weight bit can map directly to a LUT configuration bit, BRAM
initialization bit, or logic cell. On an ASIC, it can map to a hardcoded ROM or
even a fused gate. Weight-hardcoded inference means the model never needs to be
loaded into SRAM at runtime — it is baked into the fabric.

## Why int8 activations?

int8 activations preserve enough dynamic range for a first kernel while keeping
the datapath simple and hardware-friendly. They fit in a single byte, pair cleanly
with 1-bit packed weights, and accumulate into int16 without overflow in the
256-element envelope:

- Max positive: `256 * 127 = 32512` (int16 max: 32767) — fits
- Max negative: `256 * -128 = -32768` (int16 min: -32768) — fits exactly

No saturation is required in the golden model or RTL for the current test
envelope. Wraparound semantics are defined and verified bit-exact.

## Why int16 accumulator?

For a 256-element dot product with int8 activations and binary weights, the
accumulator range is `[-32768, 32512]`, which fits int16 exactly. A wider
accumulator (int32) would be needed only for larger fan-in or higher-precision
activations. The current kernel commits to int16 as the smallest sufficient
width, keeping the datapath minimal.

## What is bit-exact here?

Bit-exact means the Verilog RTL result must equal the Python golden-model result
for every conformance case — exact integer agreement, not statistical similarity.
The golden model uses plain Python integers (arbitrary precision); the RTL uses
int16. The test harness confirms equality across four directed vectors:

| Case | Weights | Activations | Expected |
|---|---|---|---|
| all_pos | all `+1` | all `+1` | +256 |
| all_neg | all `-1` | all `+1` | -256 |
| mixed | alternating | all `+1` | 0 |
| neg_acts | all `+1` | all `-1` | -256 |

The golden model computes over all 256 weights; the generated Verilog computes
over all 256 weights; both agree bit-for-bit.

## What is NOT proven?

| Claim | Status | Reason |
|---|---|---|
| B1 PnR completion | BLOCKED | chipdb integrity assertion (`archcheck.cc:48`) |
| B1 own bitstream | BLOCKED | PnR cannot complete without valid chipdb |
| B1 board execution | NOT_STARTED | No hardware access; PnR pending |
| Full B1 model inference | NOT_STARTED | First kernel is a single dot-product, not a model |
| ASIC tapeout experience | N/A | Open-source FPGA flow only; no foundry tapeout |

The chipdb blocker is documented in `evidence/CHIPDB_PNR_BLOCKER.md` with exact
error text, artifact hashes (`.bba`: 978 MB, `.bin`: 331 MB), and four unblock
paths.

## What is the next technical milestone?

1. Resolve chipdb integrity (compatible `nextpnr-xilinx` build, compiler toolchain
   on `w3070`, or separate Linux build host).
2. Run `bbasm` → valid `.bin` → `chipdb --test` PASS.
3. Run `nextpnr-xilinx` PnR on the B1 kernel.
4. Generate own `.bit` via `fasm2frames` + `xc7frames2bit`.
5. Execute board smoke test on AX7203.

## What would I build next?

1. **B1 matrix-vector kernel** — dot product with multiple activation vectors
2. **B1 layer with reusable weight storage** — weights in BRAM init / LUT config
3. **B1 activation pipeline** — chained layers with int8 → int16 accumulation
4. **Small end-to-end B1 inference graph** — full network in binary weights
5. **PnR and board smoke** — after chipdb unblock

## What does this mean for Lamb Labs?

The B1 track is a concrete, verifiable starting point for the binary-weight half
of Lamb Labs' thesis. It is simulation-proven today, with an honest and
documented blocker on the PnR side. The methodology — spec-first `.t27`,
compiler-generated RTL, golden-model conformance, open FPGA flow — transfers
directly to larger kernels and full models once PnR is unblocked.
