# IR serialization design — #13617 (capability track, #5980 dependency)

Status: design v0 for review. No compiler behavior changes in this note.
Date: 2026-11-12. Author: session lane-research-graph-heat-bench-13045.

## Problem

The middle-end passes (const-fold, DSE, CSE, LICM; issue #13607) must be
`.t27`-first per the shrink-only rule (#8236): the pass decisions live in a
`.t27` specification lowered by `t27c gen-rust`, mounted into `cli/t27b` via
`#[path]`. A `.t27` specification cannot walk the hand-written Rust IR
(`Program`/`Node` in cli/t27b/src/ir.rs) — the proven gen-rust mount pattern
exposes byte-level and scalar functions only (precedents:
`specs/tri/t27b/test_restore.t27`, `specs/compiler/rust_num_suffix.t27`).

Therefore the passes need a SERIALIZED IR: a canonical byte/line form of
the module statements that a `.t27` pass function can read, transform, and
return, with `lower.rs` reduced to wiring (thread the serialized IR in,
apply the returned transformation).

## Serialized IR format, v0 (statement lines)

Scope of v0: module-level `var` declarations with literal integer
initializers and the four arithmetic operators — exactly the shape the
demo pass (constant folding, `specs/compiler/ir_pass_interface.t27`)
already handles. One statement per line:

```text
name = <int>;
name = <int> + <int>;
name = <int> - <int>;
name = <int> * <int>;
```

- `;` terminates the statement (never part of the expression; the
  terminator-trim defect is documented in #13606, comment-6800878621).
- `<int>`: optional `-`, then digits.
- Spaces around tokens are insignificant and are trimmed by the parser
  side (the missing b_lo space-skip was the second fold_line defect).
- Anything else in the line is copied byte-identically (FR-005).

## Round-trip contract

1. Idempotence: `fold(fold(x)) == fold(x)` for every supported line
   (tested in `specs/compiler/ir_pass_interface.t27`,
   `folding_is_idempotent`).
2. Identity for the unsupported subset: lines outside the v0 grammar are
   copied byte-identically (tested: `copies_non_literal_lines_unchanged`).
3. Rejection is loud: division (`/`) and unknown operators are reported by
   `fold_rejected` and NOT folded (tested: `division_is_reported_rejected`).
4. New for the full middle-end: the serialized form of a whole function
   body is a statement list; a pass is a function
   `pass(body: []const u8) -> []u8` with
   `pass(pass(x)) == pass(x)` (idempotence per pass) and
   `pass` never drops a semantics-relevant statement (DSE only removes
   stores to provably dead slots).

## lower.rs boundary (wiring only)

The mount consumes the serialized form of module-level `var` initializers —
the ONLY consumer today (constant folding of `name = <literal arithmetic>;`
init lines). Wiring is:

- `#[path]` mount + `mod` declaration (done in lane/t27c-zig-spacing,
  commit after d0af5f8fb4);
- the driver call site, disabled by default (FR-005: with no pass enabled,
  outputs stay byte-identical);
- no pass logic in `lower.rs` — pass bodies live in the `.t27` spec and
  reach Rust only through the generated module.

Function-body IR (DSE/CSE/LICM over statement lists inside fns) is v1 of
this interface and requires the per-function serialized statement stream
from the lower pipeline — that extension is the #5980 P4 dependency and is
NOT part of this design.

## Acceptance criteria for the capability (this ring)

1. `specs/compiler/ir_pass_interface.t27` green under `t27c` and `t27b`
   (currently 11 tests incl. the diagnostic; target: green without the
   diagnostic first-position crutch).
2. `lower.rs` mount compiles, the driver call site exists behind a
   disabled-by-default flag, outputs byte-identical with the flag off.
3. Zero new hand-written decision logic in any `.rs` file.
4. The demo (constant folding of fixture init lines) measured end-to-end
   and recorded via the #13230 harness into `paper_numbers.t27` (#13229).

## Non-goals

- Function-body IR serialization (v1, needs the lower pipeline stream —
  #5980 P4).
- Crypto lowering, regalloc, multi-file mode (separate issues, gated on
  this capability).
- Any claim that this closes the 3–5× tier-1 gap: the gap closes only when
  the passes actually run over function bodies (v1+).
