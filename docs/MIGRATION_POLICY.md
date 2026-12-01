# Migration policy: product code is `.t27`, toolchain stays Rust until self-hosted

Status: ACTIVE (owner directive, 2026-12-01, loopback GODMODE channel).
Scope: the whole t27-family tree (main clone and all worktrees).
The manifest below is the owner's text, verbatim.

## What may stay Rust, and why

`.rs` are forbidden for product, behavior, domain and hardware-spec logic — but
not for the current compiler bootstrap. `compiler.rs`, `codegen_*.rs`, `main.rs`,
`entry_points.rs`, `host/` and `bridge/` are the toolchain that must compile and
run `.t27`; rewriting them in `.t27` before `t27c gen-wasm` and a self-hosted
compiler exists would stop the project (nothing left to compile the compiler
with). Until then the Rust toolchain is a bootstrap dependency, not a violation.

`t27c v0.5.2` has no `gen-wasm`; the WASM execution path is not ready, so
porting runtime code to `.t27` now would create a dependency on a capability
that does not exist.

## The manifest

```text
MIGRATION_POLICY:
  PRODUCT_AND_BEHAVIOR: .t27
  TOOLCHAIN_BOOTSTRAP: rust_until_self_hosted
  HARDWARE_SPEC: .t27
  GENERATED_CODE: compiler_output_only

PHASE_1_FILES:
  behavior_sva.t27
  behavior_sva_v2.t27
  catalog_gate.t27
  cc_gate.t27
  check_calls.t27
  impl_status.t27
  lex_conform.t27
  math_bayes.t27
  math_compare.t27
  formula_eval.t27
  chimera_engine.t27

BLOCKED_UNTIL_GEN_WASM:
  controller_wasm_execution
  self_hosted_compiler_rewrite
```

## Code categories

| Category | Target language | Current Rust files |
|---|---|---|
| Behavior / specs / gates | `.t27` | `behavior_sva.rs`, `behavior_sva_v2.rs`, `catalog_gate.rs`, `cc_gate.rs`, `check_calls.rs`, `impl_status.rs`, `lex_conform.rs`, `math_bayes.rs`, `math_compare.rs`, `formula_eval.rs` (all under `bootstrap/src/`) |
| Domain / engine logic | `.t27` | `chimera_engine.rs`, domain-specific logic inside `bitnet_*` |
| Compiler / codegen | Rust for now | `compiler.rs`, `codegen_js.rs`, `codegen_python.rs`, `codegen_ts.rs`, `main.rs`, `entry_points.rs` |
| Host runtime / bridge | Rust for now | `host/`, `bridge/`, `bridge.rs`, `jwt.rs` |
| Hardware / IP | `.t27` spec + generated RTL | `bitnet_axi.rs`, `bitnet_buffers.rs`, `bitnet_bundle.rs`, `bitnet_dma.rs`, `bitnet_irq.rs`, `bitnet_pipeline.rs`, `bitnet_top.rs` |

## Migration ladder

### Phase 1 — behavior to `.t27`

Port first, one behavior per `.t27` source, no hidden Rust duplicate. The Rust
version is deleted only after green tests and evidence:

`behavior_sva`, `behavior_sva_v2`, `catalog_gate`, `cc_gate`, `check_calls`,
`impl_status`, `lex_conform`, `math_bayes`, `math_compare`, `formula_eval`,
`chimera_engine`.

### Phase 2 — hardware specs to `.t27`

Do not rewrite `bitnet_*` as plain Rust. First describe architecture and
behavior in `.t27` specs (`bitnet_top.t27`, `bitnet_pipeline.t27`,
`bitnet_dma.t27`, `bitnet_irq.t27`, `bitnet_buffers.t27`, `bitnet_bundle.t27`,
`bitnet_axi.t27`), then generate the implementation / RTL through the compiler
backend. Hand-written Rust is not the source of truth for hardware behavior.

### Phase 3 — compiler self-hosting

Only after a working `gen-wasm` and a stable `.t27` runtime:
`compiler.rs`, `codegen_js.rs` / `codegen_ts.rs` / `codegen_python.rs`,
`main.rs` / `entry_points.rs`, `host/`, `bridge/`, `jwt.rs` to `.t27` or thin
generated adapters.

## Forbidden

- Mass-renaming `.rs` to `.t27` without a compiler and tests.
- Duplicating guard / behavior logic in JS / TS / Python.
- Deleting the Rust compiler before a self-hosted replacement exists.
- Generating `.wasm` from Rust and calling it `.t27` behavior.
- Writing `.t27` that does not pass `t27c` parse / typecheck / tests.
- Treating `codegen_python.t27` as a ready example without verifying its real
  role and coverage.

## Verdict (owner, verbatim)

```text
STATUS: T27_MIGRATION_POLICY_DEFINED
RULE: NO_RS_FOR_BEHAVIOR_OR_PRODUCT_LOGIC
EXCEPTION: RUST_TOOLCHAIN_BOOTSTRAP_UNTIL_SELF_HOSTED
NEXT_STEP: CREATE_MIGRATION_MANIFEST_AND_PORT_PHASE_1_BEHAVIORS
```
