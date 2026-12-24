# Meeting narrative — Niki Kotecha, Lamb Labs (YC S26)

## Opening

Your thesis is binary and ternary weights hardcoded into silicon instead of
adapting processor architectures. I have been working in exactly that territory
end to end, in the open.

## What I can show today

I have a ternary track (TNF, ternary datapath, `t27c` compiler) and a new
binary-weight track (B1) that directly addresses your binary-weight half.

The B1 track already has:

- a `.t27` spec (`b1/specs/b1_dot_product_256.t27`)
- a Python golden model (`b1/golden/b1_reference.py`)
- generated Verilog (`t27c gen-verilog`)
- a bit-exact Icarus testbench (`b1/tests/test_b1_dot_product.v`)
- four passing conformance cases

The first kernel is a 256-weight binary dot product: binary weights `{-1, +1}`,
int8 activations, int16 accumulator, verified bit-exact against the golden
model. One command reproduces everything: `make b1-check`.

## What is honest

The B1 simulation is complete. PnR is currently blocked by a chipdb integrity
mismatch (`nextpnr-xilinx` fails `spec_bel != BelId()` during packing).
I documented the exact failure, artifact hashes (`.bba`: 978 MB, `.bin`: 331 MB),
and four unblock paths in `evidence/CHIPDB_PNR_BLOCKER.md`.

I am not claiming M3 is done. I am claiming the simulation layer is proven and
the PnR blocker is identified and documented.

## What I bring

- TNF ternary format — published, journal manuscript under review
- Spec-first compiler (`t27c 0.5.1`): `.t27` to Verilog, C, and Zig from one source
- Open FPGA flow: Yosys, nextpnr-xilinx, FASM, `xc7frames2bit` — `.bit` generated without Vivado
- Verification-first: Python golden models, Icarus bit-exact, six conformance packs
- 16+ merged patches into openXC7/nextpnr-xilinx (clocking, ILOGIC/OLOGIC, BRAM bitstream bugs)
- arXiv:2606.09686 — numeric format catalog with bit-exact conformance packs

## What I want to discuss

- Binary versus ternary datapath trade-offs for your target precision
- On-chip weight storage: ROM, BRAM init, or logic?
- Accumulator width: is int16 sufficient for your layers, or do you need int32?
- Compiler-driven hardware generation: `.t27` as the single source of truth
- What "bit-exact by construction" means across compiler, simulation, and silicon

## Not on the table today

- No claims of finished ASIC tapeout (my GF16 dot-product accelerator is submitted to Tiny Tapeout but not yet fabricated)
- No board-level B1 evidence yet (PnR blocked)
- No replacement of the ternary track — B1 is complementary
