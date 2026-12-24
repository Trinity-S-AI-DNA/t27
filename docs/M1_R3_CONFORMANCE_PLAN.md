# M1 — Ternary numeric core: R3 conformance pack plan

**Goal:** Complete `.t27` → Verilog compiler path with full conformance coverage and a standalone conformance pack gated by one command.

**Status:** IN_PROGRESS — core works (G2 green), but not 100%.

## Acceptance criteria (M1 DONE)

| # | Criterion |
|---|---|
| M1.1 | Every supported `.t27` construct compiles to Verilog without compiler errors |
| M1.2 | Golden-vector comparison passes for every generated RTL |
| M1.3 | Standalone conformance pack runs with one command (`make conformance` or equivalent) |
| M1.4 | CI remains green after conformance pack integration |
| M1.5 | No MEASURED claim without hardware evidence |

## Steps

1. **Inventory supported `.t27` constructs** — scan `specs/fpga/` and `specs/ternary/` for language features used (modules, structs, enums, arrays, clocks, resets, tests, etc.)
2. **Define Verilog emission contract** — document what each construct emits, edge cases, unsupported patterns
3. **Add missing emitter coverage** — fix compiler errors in BLOCKED specs (KNOWN_ISSUES.md: undeclared identifiers, missing struct fields, u8 array init, missing dependency files, comptime eval)
4. **Generate RTL for all supported specs** — run `t27c_lite.py` over every `.t27` that should compile
5. **Run golden-vector comparison** — pre-synthesis simulation vs golden vectors for every design
6. **Create standalone conformance pack** — `conformance/` directory with testbenches, golden vectors, one-command runner
7. **Integrate into CI** — conformance pack becomes G3 gate, `make conformance` target

## Dependencies

- `t27c_lite.py` (existing, reuse)
- `iverilog` (existing, CI-installed)
- KNOWN_ISSUES.md (43 BLOCKED specs to classify/fix)

## Deliverables

- `docs/M1_R3_CONFORMANCE_PLAN.md` (this file)
- `conformance/` — testbenches + golden vectors + runner
- CI: `make conformance` target green
- Updated `KNOWN_ISSUES.md` with fixed/remaining BLOCKED specs

## Exit condition

M1 can be closed only after conformance pack passes with one command and CI is green.
