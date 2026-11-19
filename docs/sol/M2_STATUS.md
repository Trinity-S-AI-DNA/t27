# SOL roadmap M2 -- D-1 fix status

Date 2026-11-19. Status: **READY FOR OWNER CLOSURE**. M2 is not closed until the owner says so
(see `docs/sol/OWNER_DECISIONS.md`). Issue: `Trinity-S-AI-DNA/t27#14115`.

## 1. Defect D-1 (fixed in the compiler)

`t27c 0.5.2` kept a compilation-wide `string_names` set. A string declaration in one imported
module turned a same-named integer parameter in another module into a slice, so `ARR[i] == id`
lowered to `std.mem.eql(u8, ARR[i], id_arg)` and Zig refused it.

- Issue `Trinity-S-AI-DNA/t27#14102`: CLOSED.
- Fix and regression test: PR `Trinity-S-AI-DNA/t27#14103`, merged as `ddaf9ea04d`
  (`bootstrap/tests/string_eq_zig.rs::imported_string_name_does_not_poison_a_numeric_parameter`).

## 2. Second defect found on the way (#14110)

With D-1 fixed, seven SOL specs were still BLOCKED: integer `[0] ** N` lowered to
`@splat(.{ 0 })`, which Zig refuses (the f64 case was fixed in #13962).

- Issue `Trinity-S-AI-DNA/t27#14110`: OPEN until its PR lands.
- Fix: commit `182b73d50f` on branch `fix/t27c-splat-int-14110` (local; push waits for the
  owner). Regression test
  `bootstrap/tests/string_eq_zig.rs::integer_single_element_repeat_lowers_to_scalar_splat`.

## 3. Workaround removed

`specs/sol/constitutional_quorum.t27`, `is_mandate_holder`: the two inequalities
`(MANDATE_HOLDERS[i] <= id) and (MANDATE_HOLDERS[i] >= id)` and the D-1 NOTE comment are
replaced by `MANDATE_HOLDERS[i] == id`. Generated Zig now reads
`if (MANDATE_HOLDERS[i] == id) {`.

This changes the `spec_hash` of `constitutional_quorum.t27` recorded in `M0_BASELINE.md`; the M0
anchor commit `3bdb5a6fd7` keeps the old file.

## 4. Measurement (VPS, zig 0.17.1)

Command: `t27c test-report --all --specs-dir specs/sol`

| t27c | specs BLOCKED | tests run | pass | FAIL |
|---|---|---|---|---|
| `fix/t27c-splat-int-14110` (`182b73d50f`) | 0 | 49 | 49 | 0 |
| master `ddaf9ea` (negative control) | 7 | 14 | 14 | 0 |

49 = the 46 M0 tests plus 3 in `m1_gap_coverage.t27`. Exit code 0. Compiler test file
`string_eq_zig`: 6/6 pass on the fix branch.

Caveat carried from M0: `checked passes 0`; the assert-counting build does not compile, so
assert-level counting is not measured.

## 5. Left for closure

- owner decision: close M2;
- owner signal: push `fix/t27c-splat-int-14110` and open its PR. Until it merges, master t27c
  still blocks seven SOL specs.

`phi^2 + 1/phi^2 = 3 | TRINITY`
