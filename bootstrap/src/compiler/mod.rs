// bootstrap/src/compiler/mod.rs
// T27 -> Zig Compiler Core (Lexer + Parser + Codegen)
//
// This module contains the core compiler logic extracted for reusability.
// It can be used by both CLI and HTTP server contexts.
//
// It is split into submodules so that a release build hands LLVM several
// codegen units instead of one (rustc starts one codegen unit per module).
// The submodules share one namespace: each starts with `use super::*;` and
// is re-exported below with `pub use self::<name>::*;`, so paths such as
// `crate::compiler::Node` resolve exactly as they did for the single file.
// Every *.rs file in this directory is sealed by bootstrap/stage0/FROZEN_HASH
// (FROZEN.md section 4, CANON.md M5).

use std::default::Default;

use serde::Serialize;

mod ast;
mod lexer;
mod parser;
mod codegen_zig;
mod codegen_verilog;
mod codegen_c;
mod interface;
mod optimizer;
mod typecheck;
mod codegen_rust;
mod hir;
mod hir_toolchain;
mod hir_physical;
mod hir_soc;
mod hir_lower;
mod hir_optimizer;
mod hir_verilog;
mod hir_sim;
mod demo;
mod hir_tools;

// Five of these re-export nothing the rest of the crate names outside the unit
// tests, and `hir_toolchain` exports nothing bindings/wasm-explorer names (that
// crate mounts this directory by `#[path]`). They are kept so the namespace
// stays the single file's namespace, and allowed so that this does not warn.
pub use self::ast::*;
pub use self::lexer::*;
pub use self::parser::*;
pub use self::codegen_zig::*;
pub use self::codegen_verilog::*;
pub use self::codegen_c::*;
pub use self::interface::*;
pub use self::optimizer::*;
pub use self::typecheck::*;
pub use self::codegen_rust::*;
pub use self::hir::*;
#[allow(unused_imports)]
pub use self::hir_toolchain::*;
#[allow(unused_imports)]
pub use self::hir_physical::*;
#[allow(unused_imports)]
pub use self::hir_soc::*;
pub use self::hir_lower::*;
pub use self::hir_optimizer::*;
pub use self::hir_verilog::*;
#[allow(unused_imports)]
pub use self::hir_sim::*;
#[allow(unused_imports)]
pub use self::demo::*;
#[allow(unused_imports)]
pub use self::hir_tools::*;

// Unit-test modules. They are included textually rather than declared as
// submodules, so each one is still a direct child of this module and keeps
// its `compiler::tests_*` test path.
#[cfg(test)]
include!("tests_hir.rs");
#[cfg(test)]
include!("tests_flow.rs");
#[cfg(test)]
include!("tests_late.rs");
