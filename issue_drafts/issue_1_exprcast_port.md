## Issue 1 — Port ExprCast lowering fix from master to main (append to #14488)

### Context
- `t27c` built from `main` (commit `8eb803012`) emits invalid Zig (`as i8;`) for `ExprCast`, broken C output (`/* unsupported: ExprCast */` everywhere), and broken Rust output (`let exp_unbiased = ();`) for `ExprCast`.
- `t27c` built from `master` (commit `ac6e2574c`) correctly lowers `ExprCast` in all three backends:
  - Zig: `@as(i8, @intCast(...))`
  - C: `((int8_t)(...))`
  - Rust: `as i8` / `as u8` / `as f32` / `as i32`
- The fix comprises two commits on `master`:
  - `c4dc8eed6` `fix(gen-rust): lower ExprCast — emit '(operand as target)' instead of '()' (#1320)` — Rust backend
  - `3c912d97b` `fix(gen, gen-c): lower ExprCast in Zig and C emitters (#1337)` — Zig and C backends
- Both commits are ancestors of `master`, NOT ancestors of `main`, and post-date the merge-base `359d21fb5` (2026-04-04).
- `git cherry-pick -n c4dc8eed6 3c912d97b` on a temp copy of `main` produces conflicts in `bootstrap/src/compiler.rs` and `docs/NOW.md` (the two files diverged over 9 months).
- `ExprCast` is a shared node kind used by all codegen backends (Zig, C, Rust, Verilog) — not Zig-specific.
- The fix adds `NodeKind::ExprCast` arms in `gen_expr` (Zig), `gen_c_expr` (C), and `expr_to_rust` (Rust) in `bootstrap/src/compiler.rs`. Verilog already has its own ExprCast arm and was not touched.

### Task
Port the `ExprCast` lowering fix from `master` to `main`. Because cherry-pick conflicts, the fix must be manually applied to `main`'s `bootstrap/src/compiler.rs` (around the `NodeKind::ExprCast` arm in both the Zig and C emitters), verified to compile, and verified that `t27c gen`, `t27c gen-c`, and `t27c gen-rust` produce correct output on `specs/numeric/gf8.t27`.

### Boundary
- Only `bootstrap/src/compiler.rs` (and possibly `docs/NOW.md` if it documents cast lowering) may be modified.
- Do NOT redefine FR-001/FR-002.
- Do NOT change Verilog emitter (already has ExprCast arm).
- Do NOT create any new issues; this draft appends to existing issue #14488 body (do not replace existing content).

### Success Criteria
- `t27c` built from `main` (with the port applied) emits `@as`/`@intCast` for `ExprCast` in Zig output, not bare `as`.
- `t27c gen-c` on `main` emits proper C casts `((uint8_t)(...))` instead of `/* unsupported: ExprCast */`.
- `t27c gen-rust` on `main` emits valid Rust `as` casts instead of `()` empty expressions.
- `zig ast-check` passes on `t27c gen` output for `specs/numeric/gf8.t27`.
- `cargo build --release --bin t27c` on `main` succeeds with no new errors.
- The port is committed to `main` (or the working branch tracking `main`).
- Regression spec `specs/numeric/exprcast_regression.t27` added with casts for i8/i16/u8/i32/f32 in both directions, plus tests, invariant, and benchmarks; verified correct output from `t27c gen`, `t27c gen-c`, `t27c gen-rust`.
- Committed to branch `agent/20270101/exprcast-port` on origin; commit `0d5557f06`.
