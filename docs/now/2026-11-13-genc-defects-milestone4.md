# gen-c defects found by Milestone 4 slice A — 2026-11-13

Two deterministic gen-c lowering defects, both with minimal repros, both
file-ready for #5980 (self-host compiler defects).

## Defect 1: budget gate silently passes violations (master @ 99067e5d92)

gen-c output of `specs/policy/own_language.t27` mis-evaluates the
`reason('A', path)` / `counts_against_budget(path)` / `ext_dot(path, 0, n)`
call tree for standalone path slices: ext_dot returns 0, counts_against_budget
returns false, check_budget returns 0 on cap-violating rows. The zig
projection of the same law returns 1. Consequence: the C budget gate (the old
lefthook hook, and any CI C path) can pass violating diffs silently —
consistent with #13063 removing the local hook.
Repro: compile gen-c output, call check_budget on "41\t41\tbootstrap/src/service.rs\n"
(31 bytes): C n=0 (no message on some builds, cap message without count on
others); zig n=1.

## Defect 2: `str + integer` lowered as pointer arithmetic

Minimal repro (11 lines):

    module StrNum {
        pub fn meta(intra: u32) -> str {
            return "internal calls " + intra;
        }
        test meta_formats {
            assert meta(3) == "internal calls 3";
        }
    }

- `t27c-pinned test` (zig): PASS — formats "internal calls 3".
- `t27c gen-c`: emits `return ("internal calls " + intra);` — legal C
  (pointer arithmetic) but returns a pointer 41 bytes into the literal,
  not the formatted string. Compiles clean, silently wrong.

Expected: gen-c either formats (like zig) or refuses the spec at compile
time with a clear "str + integer not lowerable to C" error — not a silent
wrong pointer.

## Impact on Milestone 4 slice A

The trinity index law (specs/policy/second_brain_index_law.t27) uses
meta_format (defect 2 shape) — its C projection is unusable, so C-path
verification of the law is BLOCKED by compiler capability (recorded per the
owner's order; all independent milestone parts continue on the zig path,
which is green: 8/8 law tests, determinism 3/3 identical SHAs, freshness
PASS, DoD facts verified: square_reach_t -> abs_f = 3 call sites -> 1 unique
relation, 0 self-loops, 159 corpus test calls).
