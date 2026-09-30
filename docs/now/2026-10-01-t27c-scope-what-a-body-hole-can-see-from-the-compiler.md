# NOW -- t27c scope: what a body hole can see, from the compiler (2026-10-01)

## t27c scope: what a body hole can see, from the compiler

- t27c scope <spec> --fn NAME [--nth K] [--json]: params, return type, own consts/fns/structs (fields)/enums (variants), the bare builtins the Zig backend lowers, and every name `use` makes visible -- listed as t27 declarations to paste above the hole.
- Imports go through the SAME closure and ambiguity rule the splice applies: use_resolve::import_closure()/choose() were extracted from resolve() and shared with the new importable(). gen / gen-c / gen-rust byte-identical before/after on all 501 specs with `use` (1503/1503).
- The builtin table lives in the FROZEN compiler.rs; exporting it would move the seal, so scope keeps the list and scope::tests::builtins_match_the_frozen_codegen reads the frozen source and fails on drift.
- Gold gate (igla-coder-gpu, 466-item t27 fill-in-the-body bench at ef7781b5): every identifier of every gold body is a param, a body local, a language word, or in scope -- 466/466, strict 391/391; the first run missed only `abs`, which is what added the builtins.
- Also fixes the server-feature build of ParseProbe (`*stream` on a by-value bool) that broke `cargo test --features server` since 3f07e547c.
