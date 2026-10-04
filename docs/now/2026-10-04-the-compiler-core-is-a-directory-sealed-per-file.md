# NOW -- The compiler core is a directory, sealed per file (2026-10-04)

## The compiler core is a directory, sealed per file (Closes #5928)

- `bootstrap/src/compiler.rs` was 44,636 lines in one module, so a release build handed it to LLVM as one codegen unit. It is now `bootstrap/src/compiler/`: `mod.rs` plus 23 files cut at the existing section boundaries. Each starts `use super::*;` and is re-exported with `pub use self::<name>::*;`, so every `crate::compiler::` path and every `compiler::tests_*` test path resolves as before. Private items became `pub(crate)`; apart from that, `use` lines and `#[allow]` attributes, no line of code changed.
- `bootstrap/stage0/FROZEN_HASH` is seal v2: one `<sha256> <repo-relative-path>` line per `*.rs` file of the directory, sorted. `build.rs` checks every line and that the sealed set equals the live set, so a file added without a line or a sealed file removed fails the build like an edit does. A v1 one-line seal still parses.
- The remedy `build.rs` prints is now `cargo run --release -p tri -- reseal write`. The old one, `cargo run --release -- frozen-digest`, rebuilt t27c, re-ran the failing check and stopped, so it could never print anything while the seal was stale (#5928). FROZEN.md section 5 and CANON.md say the same.
- Output is unchanged: 1192 specs x 20 backends plus compile-all / compile-project for zig, verilog and c match the pre-split binary byte for byte, except the order-only noise the old binary also shows run to run and the 4 specs this change edits, where old and new binaries agree 80 of 80.
- Negative controls, each restored: a space appended to a sealed file, an empty `compiler/zz.rs`, one seal line deleted. `cargo build --release -p t27c` exits 101 on each and names the file.
