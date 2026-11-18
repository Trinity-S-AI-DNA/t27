# SOL roadmap M2 -- D-1 fix status

Date 2026-11-19. Status: **BLOCKED on freeze ceremony**, not closed. No push, PR, publication or
generated-code edit.

## 1. Root cause (proved)

`t27c 0.5.2` keeps a compilation-wide `string_names: HashSet<String>`. With several modules
spliced into one build, a string declaration in one module poisons a same-named non-string
parameter in another:

- `specs/repro/c.t27` declares `pub const id : str = "s";`
- `specs/repro/a.t27` declares `pub fn contains(id: u16)` and compares `ARR[i] == id`
- the merged build emits `if (std.mem.eql(u8, ARR[i], id_arg)) {`, so Zig reports
  `expected type '[]const u8', found 'u16'`

`get_action_details` of the failure was checked in generated Zig:
`t27c gen .../specs/repro/b.t27 | grep 'ARR[i]'` gives line 28 `std.mem.eql(u8, ARR[i], id_arg)`.
The minimal two-module repro with only `a` passes; adding module `c` reproduces the defect.
The W735 shadow rule renames `id` to `id_arg` because a module-level `id` now exists.

## 2. Regression test (landed, intentionally failing)

Added `bootstrap/tests/string_eq_zig.rs::imported_string_name_does_not_poison_a_numeric_parameter`
(28 added lines, within the 40-line foreign budget; existing file, no new foreign file).
It writes a three-file import tree under a temp `specs/repro/`, runs `t27c gen`, and asserts that
no `std.mem.eql(u8, ARR[i]` appears and that the plain `ARR[i] == id` survives.

Command and measured result:

```text
cargo test -p t27c --test string_eq_zig imported_string_name -- --nocapture
...
D-1 slice comparison:
        if (std.mem.eql(u8, ARR[i], id_arg)) {
test result: FAILED. 0 passed; 1 failed; 0 ignored; 0 measured; 4 filtered out
```

The other four tests in that file pass. The single failure is the required regression signal: it
proves D-1, exactly as issue #14102 acceptance requires. It is not a green suite and must not be
reported as one.

## 3. Fix designed but not applied

`is_string_typed()` in `bootstrap/src/compiler.rs` consults only the global `string_names` set.
The correct resolution is: for `NodeKind::ExprIdentifier`, if the name is declared in the current
function's `zig_var_types`, use that declared type; if the identifier was renamed by W735, map it
back through `param_renames` first. A string parameter still resolves to `[]const u8`; a `u16`
parameter in another module no longer becomes a slice. This is a compiler change, not a generated
file edit.

A patch was written and then **reverted** when the build gate refused it. No compiler source is
modified in the committed tree.

## 4. Blocker

Building the patched compiler fails at `bootstrap/build.rs:278`:

```text
t27c FROZEN HASH violation: bootstrap/src/compiler.rs has changed without a seal update.
Expected seal: 29c50ada25c916b5f7f1f692f07a459d3cd367349e7006ac6165b14bf6f720ec
Live hash:     b80c5a1af20defd71985cdf1a42f4259ba81de7c16ba4cc630560a89b87622c9
```

`FROZEN.md` section 5 requires the M5 freeze ceremony: M1-M4 green per `CANON.md`, a `[GOLD-RING]` PR or
Architect-approved hotfix, `cargo run --release -- frozen-digest`, updating
`bootstrap/stage0/FROZEN_HASH`, and a build confirmation. The owner has forbidden PR and push in
this phase. There is no sanctioned local path to move the seal, and no gate bypass was used.

Required owner decision: authorise the freeze ceremony for this compiler fix (or defer M2).

## 5. State

- issue #14102: OPEN, untouched;
- SOL specs: unchanged (the documented `<=`/`>=` workaround remains; M0 digests valid);
- generated code: untouched;
- `cargo test` in `bootstrap/`: 4 pass / 1 intentional fail;
- `t27c test-report --all --specs-dir specs/sol`: 49/49, 10 invariants (SOL work unaffected);
- M2: **not closed** -- closure needs the regression test to pass after a sealed compiler fix,
  plus an explicit owner decision and evidence record.

`phi^2 + 1/phi^2 = 3 | TRINITY`
