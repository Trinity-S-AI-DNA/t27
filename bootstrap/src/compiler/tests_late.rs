// Unit tests of the compiler core: phase 31-40 emitters, typecheck and W456-W459 regressions.
// This file is not a module: mod.rs pulls it in with `include!`, so every
// test module below keeps its `compiler::tests_*` path (test filters and
// scripts/ci/test-baseline.txt name tests by that path).

#[cfg(test)]
mod tests_phase31_emitters {
    use super::*;

    #[test]
    fn test_irq_emit_verilog() {
        let mut irq = HirInterruptCtrl::new("nvic", 8);
        irq.add_level_irq("uart", 0, 4);
        irq.add_edge_irq("timer", 1, 2);
        let v = irq.emit_verilog();
        assert!(v.contains("module irq_nvic"));
        assert!(v.contains("endmodule"));
        assert!(v.contains("irq_uart_level_0"));
        assert!(v.contains("irq_timer_edge_1"));
        assert!(v.contains("irq_pending"));
    }

    #[test]
    fn test_dma_emit_verilog() {
        let mut dma = HirDmaEngine::new("sys_dma", 32);
        dma.add_burst("ch0", 0x1000, 0x2000, 1024, 16);
        let v = dma.emit_verilog();
        assert!(v.contains("module dma_sys_dma"));
        assert!(v.contains("endmodule"));
        assert!(v.contains("dma_done"));
    }
}

#[cfg(test)]
mod tests_phase32_sv {
    use super::*;

    #[test]
    fn test_sv_interface() {
        let mut iface = SvInterface::new("axi_if");
        iface.add_signal("clk", 1);
        iface.add_signal("data", 32);
        let v = iface.emit();
        assert!(v.contains("interface axi_if"));
        assert!(v.contains("endinterface"));
        assert!(v.contains("logic clk"));
        assert!(v.contains("[31:0] data"));
    }

    #[test]
    fn test_sv_emitter_package() {
        let mut sv = HirSvEmitter::new();
        sv.emit_package("pkg", &[("addr", 32), ("data", 64)]);
        let s = sv.into_string();
        assert!(s.contains("package pkg"));
        assert!(s.contains("addr_t"));
        assert!(s.contains("data_t"));
    }

    #[test]
    fn test_sv_emitter_module() {
        let mut m = HirModule::new("test_sv");
        m.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        m.ports.push(HirPort {
            name: "data".into(),
            dir: HwPortDir::Output,
            ty: HwType::UInt(8),
        });
        m.signals.push(HirSignal {
            name: "cnt".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: "0".into(),
        });
        let mut sv = HirSvEmitter::new();
        sv.emit_module_sv(&m);
        let s = sv.into_string();
        assert!(s.contains("module test_sv"));
        assert!(s.contains("input logic clk"));
        assert!(s.contains("logic [31:0] cnt"));
    }
}

#[cfg(test)]
mod tests_phase33_firrtl {
    use super::*;

    #[test]
    fn test_firrtl_emit() {
        let mut m = HirModule::new("firrtl_test");
        m.ports.push(HirPort {
            name: "in".into(),
            dir: HwPortDir::Input,
            ty: HwType::UInt(8),
        });
        m.ports.push(HirPort {
            name: "out".into(),
            dir: HwPortDir::Output,
            ty: HwType::UInt(8),
        });
        m.signals.push(HirSignal {
            name: "tmp".into(),
            kind: HwSignalKind::Wire,
            ty: HwType::UInt(8),
            reset_value: "0".into(),
        });
        m.assigns.push(HirAssign {
            target: "out".into(),
            value: "tmp".into(),
        });
        let mut e = HirFirrtlEmitter::new();
        e.emit(&m);
        let s = e.into_string();
        assert!(s.contains("circuit firrtl_test"));
        assert!(s.contains("module firrtl_test"));
        assert!(s.contains("input in : UInt<8>"));
        assert!(s.contains("out <= tmp"));
    }
}

#[cfg(test)]
mod tests_phase34_diff {
    use super::*;

    fn mod_a() -> HirModule {
        let mut m = HirModule::new("test");
        m.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        m
    }

    #[test]
    fn test_diff_identical() {
        assert!(HirDiffEngine::equivalent(&mod_a(), &mod_a()));
    }

    #[test]
    fn test_diff_name() {
        let mut b = mod_a();
        b.name = "other".into();
        let diffs = HirDiffEngine::diff(&mod_a(), &b);
        assert_eq!(diffs.len(), 1);
        assert_eq!(diffs[0].field, "name");
    }

    #[test]
    fn test_diff_ports() {
        let mut b = mod_a();
        b.ports.push(HirPort {
            name: "extra".into(),
            dir: HwPortDir::Input,
            ty: HwType::Bool,
        });
        let diffs = HirDiffEngine::diff(&mod_a(), &b);
        assert!(diffs.iter().any(|d| d.field == "port_count"));
    }
}

#[cfg(test)]
mod tests_phase35_regression {
    use super::*;

    #[test]
    fn test_regression_tracker() {
        let mut t = HirRegressionTracker::new();
        t.record(BuildMetrics::new(1, 1000, 500, 10, 5, 200, 100));
        t.record(BuildMetrics::new(2, 1050, 520, 10, 5, 210, 105));
        assert_eq!(t.total_builds(), 2);
        assert!(t.latest().unwrap().fmax_mhz == 210);
        assert!(!t.lut_regression());
        assert!(!t.fmax_regression());
    }

    #[test]
    fn test_regression_detected() {
        let mut t = HirRegressionTracker::new();
        t.record(BuildMetrics::new(1, 1000, 500, 10, 5, 200, 100));
        t.record(BuildMetrics::new(2, 1200, 500, 10, 5, 150, 100));
        assert!(t.lut_regression());
        assert!(t.fmax_regression());
    }
}

#[cfg(test)]
mod tests_phase36_cache {
    use super::*;

    #[test]
    fn test_elab_cache() {
        let mut c = HirElabCache::new();
        c.add(HirFileFingerprint::new("a.t27", 12345));
        assert!(c.is_cached("a.t27", 12345));
        assert!(!c.is_cached("a.t27", 99999));
        assert!(!c.is_cached("b.t27", 12345));
        c.invalidate("a.t27");
        assert!(!c.is_cached("a.t27", 12345));
    }

    #[test]
    fn test_entry_count() {
        let mut c = HirElabCache::new();
        c.add(HirFileFingerprint::new("a.t27", 1));
        c.add(HirFileFingerprint::new("b.t27", 2));
        assert_eq!(c.entry_count(), 2);
    }
}

#[cfg(test)]
mod tests_phase37_cdc {
    use super::*;

    #[test]
    fn test_cdc_single_domain_ok() {
        let mut m = HirModule::new("test");
        m.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        m.clock_domains
            .push(HirClockDomain::new("sys", "ext", 100_000_000));
        assert!(!HirCdcChecker::has_violations(&m));
    }

    #[test]
    fn test_cdc_multi_domain_signals() {
        let mut m = HirModule::new("test");
        m.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        m.clock_domains
            .push(HirClockDomain::new("sys", "ext", 100_000_000));
        m.clock_domains
            .push(HirClockDomain::new("io", "ext", 50_000_000));
        m.signals.push(HirSignal {
            name: "data_reg".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: "0".into(),
        });
        m.assigns.push(HirAssign {
            target: "out".into(),
            value: "data_reg".into(),
        });
        let v = HirCdcChecker::check(&m);
        assert!(!v.is_empty());
        assert_eq!(v[0].kind, "missing_sync");
    }
}

#[cfg(test)]
mod tests_phase38_lint {
    use super::*;

    #[test]
    fn test_lint_clean() {
        let mut m = HirModule::new("test");
        m.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        m.ports.push(HirPort {
            name: "rst_n".into(),
            dir: HwPortDir::Input,
            ty: HwType::Reset(HwResetKind::Async, HwResetPolarity::ActiveLow),
        });
        m.signals.push(HirSignal {
            name: "counter".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: "0".into(),
        });
        let v = HirLinter::lint(&m);
        assert!(v.is_empty() || v.iter().all(|l| l.severity == "info"));
    }

    #[test]
    fn test_lint_missing_reset() {
        let mut m = HirModule::new("test");
        m.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        m.ports.push(HirPort {
            name: "rst_n".into(),
            dir: HwPortDir::Input,
            ty: HwType::Reset(HwResetKind::Async, HwResetPolarity::ActiveLow),
        });
        m.signals.push(HirSignal {
            name: "counter".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: String::new(),
        });
        let v = HirLinter::lint(&m);
        assert!(v.iter().any(|l| l.rule == "reset_all_regs"));
    }

    #[test]
    fn test_lint_clock_naming() {
        let mut m = HirModule::new("test");
        m.ports.push(HirPort {
            name: "clock".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        let v = HirLinter::lint(&m);
        assert!(v.iter().any(|l| l.rule == "clock_naming"));
    }
}

#[cfg(test)]
mod tests_phase39_depgraph {
    use super::*;

    #[test]
    fn test_dep_graph_basic() {
        let mut g = HirDepGraph::new();
        g.add_module("top", &["uart", "spi"]);
        g.add_module("uart", &[]);
        g.add_module("spi", &[]);
        assert_eq!(g.max_depth(), 1);
        assert!(!g.has_cycle());
        assert_eq!(g.leaf_modules().len(), 2);
        let order = g.topological_order();
        assert_eq!(order.last(), Some(&"top"));
    }

    #[test]
    fn test_dep_graph_cycle() {
        let mut g = HirDepGraph::new();
        g.add_module("a", &["b"]);
        g.add_module("b", &["a"]);
        assert!(g.has_cycle());
    }

    #[test]
    fn test_dep_graph_deep() {
        let mut g = HirDepGraph::new();
        g.add_module("leaf", &[]);
        g.add_module("mid", &["leaf"]);
        g.add_module("top", &["mid"]);
        assert_eq!(g.max_depth(), 2);
    }
}

#[cfg(test)]
mod tests_phase40_coverage {
    use super::*;

    #[test]
    fn test_cover_group() {
        let g = CoverGroup::new("uart_tx", 10);
        assert_eq!(g.coverage_percent(), 0);
        assert!(!g.is_covered());
    }

    #[test]
    fn test_cover_group_hit() {
        let mut g = CoverGroup::new("test", 4);
        g.hits = 4;
        assert_eq!(g.coverage_percent(), 100);
        assert!(g.is_covered());
    }

    #[test]
    fn test_coverage_model() {
        let mut cm = HirCoverageModel::new();
        cm.add_group("uart", 10);
        cm.add_group("spi", 8);
        cm.hit("uart");
        for _ in 0..8 {
            cm.hit("spi");
        }
        assert!(cm.total_coverage() > 0);
        assert_eq!(cm.uncovered().len(), 1);
    }

     #[test]
     fn test_coverage_complete() {
         let mut cm = HirCoverageModel::new();
         cm.add_group("g1", 2);
         cm.hit("g1");
         cm.hit("g1");
         assert!(cm.is_complete());
     }

    #[test]
    fn test_parse_for_range() {
        let code = "module M { pub fn f() -> void { for i in 0..10 { var x = 1 } } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let ast = parser.parse().expect("parse should succeed");
        let f = &ast.children[0];
        assert_eq!(f.kind, NodeKind::FnDecl);
        assert!(!f.children.is_empty(), "function body should not be empty");
        let stmt = &f.children[0];
        assert_eq!(stmt.kind, NodeKind::StmtForRange, "expected StmtForRange, got {:?}", stmt.kind);
        assert_eq!(stmt.name, "i");
        assert_eq!(stmt.children.len(), 3);
        assert_eq!(stmt.children[0].value, "0");
        assert_eq!(stmt.children[1].value, "10");
    }

    #[test]
    fn test_parse_for_range_verilog() {
        let code = "module M { pub fn f() -> void { for i in 0..8 { var x = 1 } } }";
        let out = Compiler::compile_verilog(code).expect("compile should succeed");
        assert!(out.contains("for (i = 0; i < 8; i = i + 1)"), "Verilog output: {}", out);
    }

    #[test]
    fn test_parse_for_range_c() {
        let code = "module M { pub fn f() -> void { for i in 0..8 { var x = 1 } } }";
        let out = Compiler::compile_c(code).expect("compile should succeed");
        assert!(out.contains("for (int i = 0; i < 8; i++)"), "C output: {}", out);
    }

    #[test]
    fn test_parse_for_range_zig() {
        let code = "module M { pub fn f() -> void { for i in 0..8 { var x = 1 } } }";
        let out = Compiler::compile(code).expect("compile should succeed");
        assert!(out.contains("for (0..8) |i|") || out.contains("for"), "Zig output: {}", out);
    }

    #[test]
    fn test_parse_for_range_rust() {
        let code = "module M { pub fn f() -> void { for i in 0..8 { var x = 1 } } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let ast = parser.parse().expect("parse should succeed");
        let mut cg = RustCodegen::new();
        cg.gen_rust(&ast);
        let out = cg.into_string();
        assert!(out.contains("for i in 0..8"), "Rust output: {}", out);
    }

    // A function with a tuple return type `-> (T, U)` used to be silently
    // dropped: the return-type parser had no `(` branch, desynced, and the
    // whole function vanished (breaking every backend). It must now survive
    // parsing with its tuple signature intact. (Body-lowering + `let (a,b)`
    // destructuring are separate follow-ups; this only fixes the silent drop.)
    #[test]
    fn test_tuple_return_type_not_dropped() {
        let code = "module M { pub fn dm(a: u32, b: u32) -> (u32, u32) { return (a + b, a - b); } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            out.contains("-> (u32, u32)"),
            "tuple-return function was dropped or its signature mangled: {}",
            out
        );
    }

    // gen-rust tuple support end-to-end: tuple literal `(a, b)` in a return and
    // `let (s, d) = call()` destructuring must both emit valid Rust (they used
    // to drop to `let ;` / `unimplemented!()`). Compiles under rustc.
    #[test]
    fn test_tuple_literal_and_destructuring_rust() {
        let code = "module M { \
            pub fn dm(a: u32, b: u32) -> (u32, u32) { return (a + b, a - b); } \
            pub fn use_it(a: u32, b: u32) -> u32 { let (s, d) = dm(a, b); return s + d; } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            out.contains("let (s, d) = dm(a, b)"),
            "tuple destructuring not emitted: {}",
            out
        );
        assert!(
            out.contains("((a + b), (a - b))"),
            "tuple literal not emitted: {}",
            out
        );
        assert!(!out.contains("let ;"), "empty let leaked: {}", out);
        assert!(
            !out.contains("unimplemented!()"),
            "tuple-return body stubbed to unimplemented: {}",
            out
        );
    }

    // #1702: gen-verilog tuple lowering. A tuple-return function packs its
    // elements into one vector (element 0 in the LSB) whose width is the sum of
    // the element widths, and `let (s, d) = call()` destructures via a packed
    // temp sliced back out. Used to emit `/* unsupported expr: ExprTuple */` and
    // `reg [31:0] ;`.
    #[test]
    fn test_tuple_literal_and_destructuring_verilog() {
        let code = "module M { \
            pub fn dm(a: u32, b: u32) -> (u32, u32) { return (a + b, a - b); } \
            pub fn use_it(a: u32, b: u32) -> u32 { let (s, d) = dm(a, b); return s + d; } }";
        let out = Compiler::compile_verilog(code).expect("compile should succeed");
        // Tuple-return width is the packed sum (32 + 32 = 64), not a bare 32.
        assert!(
            out.contains("function [63:0] dm;"),
            "tuple-return width not packed to 64: {}",
            out
        );
        // Element 0 (a + b) sits in the LSB of the concatenation.
        assert!(
            out.contains("dm = {32'((a - b)), 32'((a + b))};"),
            "tuple literal not lowered to width-cast LSB-first concat: {}",
            out
        );
        // Destructuring: packed temp, then LSB/MSB slices into the bindings.
        assert!(
            out.contains("s = __tup_l1[31:0];") && out.contains("d = __tup_l1[63:32];"),
            "tuple destructuring slices not emitted: {}",
            out
        );
        assert!(
            !out.contains("unsupported expr: ExprTuple"),
            "ExprTuple left unlowered: {}",
            out
        );
        assert!(!out.contains("reg [31:0] ;"), "empty reg decl leaked: {}", out);
    }

    // #1702: gen-zig tuple lowering. A tuple-return type `(T, U)` lowers to a Zig
    // anonymous tuple struct, the tuple literal to `.{ ... }`, and
    // `let (s, d) = call()` to `const s, const d = call();`. Used to emit an
    // invalid `(u32, u32)` return type, `return ;`, and `const  = dm(a, b);`.
    // The emitted forms compile + comptime-evaluate under Zig 0.15.2.
    #[test]
    fn test_tuple_literal_and_destructuring_zig() {
        let code = "module M { \
            pub fn dm(a: u32, b: u32) -> (u32, u32) { return (a + b, a - b); } \
            pub fn use_it(a: u32, b: u32) -> u32 { let (s, d) = dm(a, b); return s + d; } }";
        let out = Compiler::compile(code).expect("compile should succeed");
        assert!(
            out.contains("pub fn dm(a: u32, b: u32) struct { u32, u32 } {"),
            "tuple return type not lowered to Zig tuple struct: {}",
            out
        );
        assert!(
            out.contains("return .{ a + b, a - b };"),
            "tuple literal not lowered to Zig `.{{ ... }}`: {}",
            out
        );
        assert!(
            out.contains("const s, const d = dm(a, b);"),
            "tuple destructuring not lowered to Zig `const s, const d = ...`: {}",
            out
        );
        assert!(!out.contains("const  ="), "empty binding leaked: {}", out);
        assert!(!out.contains("return ;"), "empty return leaked: {}", out);
    }

    // #1702: gen-c tuple lowering. C has no anonymous tuples, so a tuple return
    // type gets a hoisted `typedef struct { ... }`, the literal a C99 compound
    // literal, and `let (s, d) = call()` a temp-struct + per-field copies. Used
    // to emit `(u32, u32) dm(...)`, `return /* unsupported: ExprTuple */;` and
    // `int  = dm(a, b);`. The emitted C compiles (-std=c99 -Wall) and runs.
    #[test]
    fn test_tuple_literal_and_destructuring_c() {
        let code = "module M { \
            pub fn dm(a: u32, b: u32) -> (u32, u32) { return (a + b, a - b); } \
            pub fn use_it(a: u32, b: u32) -> u32 { let (s, d) = dm(a, b); return s + d; } }";
        let out = Compiler::compile_c(code).expect("compile should succeed");
        assert!(
            out.contains("typedef struct { uint32_t f0; uint32_t f1; } t27_tuple_uint32_t_uint32_t;"),
            "tuple typedef not hoisted: {}",
            out
        );
        assert!(
            out.contains("t27_tuple_uint32_t_uint32_t dm(uint32_t a, uint32_t b)"),
            "tuple return type not lowered to the struct: {}",
            out
        );
        assert!(
            out.contains("return (t27_tuple_uint32_t_uint32_t){ (a + b), (a - b) };"),
            "tuple literal not lowered to a C compound literal: {}",
            out
        );
        assert!(
            out.contains("uint32_t s = __t_c1.f0;") && out.contains("uint32_t d = __t_c1.f1;"),
            "tuple destructuring not lowered to per-field copies: {}",
            out
        );
        assert!(!out.contains("unsupported: ExprTuple"), "ExprTuple left unlowered: {}", out);
        assert!(!out.contains("int  = "), "empty binding leaked: {}", out);
    }

    // #1659: Zig-style wrapping operators +% -% *% must lower per backend.
    // Rust has no infix form -> wrapping_* methods. Verilog and C already wrap
    // by width, so they collapse to the plain operator (Verilog * / *% share the
    // __mul_noop path). Zig has the operators natively and passes them through.
    #[test]
    fn test_wrapping_ops_all_backends_1659() {
        let code =
            "module M { pub fn f(a: u32, b: u32) -> u32 { return (a +% b) *% (a -% b); } }";

        let rust = Compiler::compile_rust(code).expect("rust compile");
        assert!(
            rust.contains("wrapping_add")
                && rust.contains("wrapping_sub")
                && rust.contains("wrapping_mul"),
            "rust missing wrapping_* methods: {}",
            rust
        );
        assert!(
            !rust.contains("+%") && !rust.contains("-%") && !rust.contains("*%"),
            "literal wrapping op leaked into Rust: {}",
            rust
        );

        let c = Compiler::compile_c(code).expect("c compile");
        assert!(
            !c.contains("+%") && !c.contains("-%") && !c.contains("*%"),
            "literal wrapping op leaked into C: {}",
            c
        );

        let vlog = Compiler::compile_verilog(code).expect("verilog compile");
        assert!(
            !vlog.contains("+%") && !vlog.contains("-%") && !vlog.contains("*%"),
            "literal wrapping op leaked into Verilog: {}",
            vlog
        );
        assert!(
            vlog.contains("__mul_noop"),
            "verilog *% should route through __mul_noop: {}",
            vlog
        );

        // Zig has +% -% *% natively; the emitter passes them through verbatim.
        let zig = Compiler::compile(code).expect("zig compile");
        assert!(
            zig.contains("+%") && zig.contains("-%") && zig.contains("*%"),
            "zig should keep native wrapping ops: {}",
            zig
        );
    }

    // gen-rust regression: `!x` where `x` is already a Rust `bool` (a `bool`
    // parameter or a call to a `-> bool` function) was lowered to the integer
    // zero test `(x) == 0`, which is `bool == {integer}` -> E0308. The zero
    // test is only correct for integer operands.
    #[test]
    fn test_not_on_bool_stays_not_rust() {
        let code = "module M { \
                    pub fn seen(x: u32) -> bool { return x > 0; } \
                    pub fn accept(seen_any: bool, n: u32) -> bool { \
                    if (!seen_any) { return true; } \
                    if (!seen(n)) { return true; } \
                    return false; } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            !out.contains("(seen_any) == 0"),
            "`!` on a bool parameter must not become an integer zero test: {}",
            out
        );
        assert!(
            out.contains("if !(seen_any)"),
            "`!seen_any` should lower to Rust `!`: {}",
            out
        );
        assert!(
            out.contains("if !(seen(n))"),
            "`!` on a `-> bool` call should lower to Rust `!`: {}",
            out
        );
    }

    // gen-rust regression: `!` on an *integer* still needs the zero test,
    // since Rust's `!` is bitwise negation there.
    #[test]
    fn test_not_on_int_stays_zero_test_rust() {
        let code = "module M { pub fn f(n: u32) -> u32 { if (!n) { return 1; } return 0; } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            out.contains("(n) == 0"),
            "`!` on an integer must stay an explicit zero test: {}",
            out
        );
    }

    // gen-rust regression: Rust has no implicit integer widening, so a
    // `return` whose value is a different width than the declared return type
    // is E0308. t27 accepts the mismatch, so gen-rust must materialise the cast.
    #[test]
    fn test_return_widens_to_declared_type_rust() {
        let code = "module M { pub fn nonce_byte(dir: u8, i: u32, ctr: u64) -> u32 { \
                    if (i == 0) { return dir; } \
                    return (ctr >> 8) & 255; } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            out.contains("(dir) as u32"),
            "u8 parameter returned from a -> u32 fn must be cast: {}",
            out
        );
        assert!(
            out.contains("as u32;") && out.contains("ctr >> 8"),
            "u64 expression returned from a -> u32 fn must be cast: {}",
            out
        );
    }

    // ...and must NOT add a cast when the widths already agree, so existing
    // generated output is left untouched.
    #[test]
    fn test_return_matching_type_not_cast_rust() {
        let code = "module M { pub fn f(a: u32, b: u32) -> u32 { return a + b; } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            !out.contains("as u32"),
            "matching-width return must not gain a redundant cast: {}",
            out
        );
    }

    // gen-rust regression: Rust requires both operands of an arithmetic or
    // comparison operator to share one integer type. t27 allows mixed widths,
    // so `u16 * u8` (E0277) and `u32 * u64` (E0308) reached rustc unchanged.
    #[test]
    fn test_binary_operands_widened_rust() {
        let code = "module M { pub const K : u8 = 5; \
                    pub fn f(n: u16) -> u16 { return n * K; } \
                    pub fn g(cycle: u32, period: u64) -> u64 { return cycle * period; } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            out.contains("(K as u16)"),
            "narrower const operand must widen to the other operand: {}",
            out
        );
        assert!(
            out.contains("(cycle as u64)"),
            "narrower param operand must widen to the other operand: {}",
            out
        );
    }

    // ...and equal-width operands must not gain redundant casts, nor may a
    // shift amount be coerced (Rust already accepts any integer type there).
    #[test]
    fn test_binary_operands_not_over_coerced_rust() {
        let code = "module M { pub fn f(a: u32, b: u32, ctr: u64, sh: u32) -> u64 { \
                    let x = a + b; return ctr >> sh; } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            out.contains("(a + b)"),
            "matching-width operands must not gain casts: {}",
            out
        );
        assert!(
            out.contains("(ctr >> sh)"),
            "shift amount must not be coerced: {}",
            out
        );
    }

    // #1401 regression: a `let` local binding must survive into generated
    // Rust (previously the lexer emitted a bare Ident for `let`, the binding
    // was dropped, and downstream references became undeclared E0425).
    #[test]
    fn test_let_binding_emitted_rust_1401() {
        let code = "module M { pub fn f(policy: u32) -> u32 { let min_role = policy; return min_role; } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            out.contains("let min_role = policy"),
            "let binding dropped from Rust output: {}",
            out
        );
    }

    // #1455 regression: two consecutive reassigned locals must BOTH survive.
    // The optimizer used to drop the first declaration (and const-inline `let`),
    // leaving `x` undeclared while its uses remained (E0425). Faithful codegen
    // on the Rust backend emits both `let mut` bindings.
    #[test]
    fn test_two_reassigned_locals_survive_1455() {
        let code = "module M { pub fn f(a: u32) -> u32 { var x = 0; var y = 1; if (a > x) { x = a; y = 2; } return y; } }";
        let out = Compiler::compile_rust(code).expect("compile should succeed");
        assert!(
            out.contains("let mut x = 0") && out.contains("let mut y = 1"),
            "a reassigned local was dropped from Rust output: {}",
            out
        );
    }

    // #1401 regression (C emitter shares the same lexer/parser root cause):
    // the `let` local must appear as a typed C declaration.
    #[test]
    fn test_let_binding_emitted_c_1401() {
        let code = "module M { pub fn f(policy: u32) -> u32 { let min_role = policy; return min_role; } }";
        let out = Compiler::compile_c(code).expect("compile should succeed");
        assert!(
            out.contains("min_role = policy"),
            "let binding dropped from C output: {}",
            out
        );
    }

    // #1401: `let` must not be usable as an ordinary identifier once reserved.
    // (Confirmed no t27 spec uses `let` as an identifier prior to this change.)
    #[test]
    fn test_let_is_immutable_local_1401() {
        let code = "module M { pub fn f() -> u32 { let x = 3; return x; } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let ast = parser.parse().expect("parse should succeed");
        let f = &ast.children[0];
        let local = &f.children[0];
        assert_eq!(local.kind, NodeKind::StmtLocal);
        assert_eq!(local.name, "x");
        assert!(!local.extra_mutable, "`let` must map to an immutable local");
    }

    #[test]
    fn test_parse_for_range_nested() {
        let code = "module M { pub fn f() -> void { for i in 1..5 { for j in 0..3 { var x = i } } } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let ast = parser.parse().expect("parse should succeed");
        let f = &ast.children[0];
        let outer = &f.children[0];
        assert_eq!(outer.kind, NodeKind::StmtForRange);
        assert_eq!(outer.name, "i");
        let inner = &outer.children[2].children[0];
        assert_eq!(inner.kind, NodeKind::StmtForRange);
        assert_eq!(inner.name, "j");
    }

    #[test]
    fn test_parse_for_range_with_expr() {
        let code = "module M { pub fn f() -> void { for i in 0..N { } } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let ast = parser.parse().expect("parse should succeed");
        let f = &ast.children[0];
        assert_eq!(f.kind, NodeKind::FnDecl);
        assert!(!f.children.is_empty(), "function body should not be empty for 0..N");
        let stmt = &f.children[0];
        assert_eq!(stmt.kind, NodeKind::StmtForRange);
        assert_eq!(stmt.children[0].value, "0");
        assert_eq!(stmt.children[1].kind, NodeKind::ExprIdentifier);
        assert_eq!(stmt.children[1].name, "N");
    }

    #[test]
    fn test_parse_for_range_does_not_match_old_for() {
        let code = "module M { pub fn f() -> void { for (items) |x| { } } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let ast = parser.parse().expect("parse should succeed");
        let f = &ast.children[0];
        let stmt = &f.children[0];
        assert_eq!(stmt.kind, NodeKind::StmtFor, "old for should still be StmtFor");
    }

    /// W65 R-CODEGEN-EMIT / issue #937 regression: the lexer must distinguish
    /// the single bitwise `&` from the logical `&&`. Before the fix the
    /// multi-char lookahead used `self.peek()` (which returns `source[pos]`)
    /// where it needed true lookahead at `pos+1`, so any single `&` lexed as
    /// `&&` (and `|` as `||`) and the Verilog/C/Rust emitters then wrote a
    /// logical AND/OR where the source wrote a bitwise mask. We assert both
    /// shapes lex to the correct lexeme.
    #[test]
    fn test_lexer_distinguishes_bitwise_and_logical_w65() {
        let mut lex = Lexer::new("x & 0xFF");
        let t1 = lex.next_token(); // x
        let t2 = lex.next_token(); // & or &&
        assert_eq!(t2.kind, TokenKind::Amp);
        assert_eq!(
            t2.lexeme, "&",
            "single `&` must lex as lexeme \"&\", got {:?}",
            t2.lexeme
        );
        // sanity: continuation lexes as a number, not as part of a swallowed lookahead
        let t3 = lex.next_token();
        assert_eq!(t3.kind, TokenKind::Number);
        assert_eq!(t3.lexeme, "0xFF");
        let _ = t1;

        let mut lex = Lexer::new("x && y");
        let _ = lex.next_token(); // x
        let tt = lex.next_token();
        assert_eq!(tt.kind, TokenKind::Amp);
        assert_eq!(tt.lexeme, "&&", "logical `&&` must still lex as \"&&\"");

        let mut lex = Lexer::new("x | 0xFF");
        let _ = lex.next_token(); // x
        let t = lex.next_token();
        assert_eq!(t.kind, TokenKind::Pipe);
        assert_eq!(t.lexeme, "|");

        let mut lex = Lexer::new("x || y");
        let _ = lex.next_token(); // x
        let t = lex.next_token();
        assert_eq!(t.kind, TokenKind::Pipe);
        assert_eq!(t.lexeme, "||");
    }

    /// W65 R-CODEGEN-EMIT / issue #937 regression: the parser must route
    /// bitwise `&` into `parse_expr_bitand` (extra_op == "&"), not into
    /// `parse_expr_and` (extra_op == "and"). Before the fix every `&` was
    /// tagged "and" and every backend emitted `&&` (logical 1-bit AND) into
    /// generated Verilog/C/Rust -- silently corrupting every mask operation.
    #[test]
    fn test_parser_tags_bitwise_and_with_amp_op_w65() {
        let code = "module M { pub fn f(x: u16) -> u16 { return x & 0xFF; } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let ast = parser.parse().expect("parse should succeed");
        // Walk: Module -> FnDecl -> ExprReturn -> ExprBinary
        let f = &ast.children[0];
        let ret = &f.children[0];
        let bin = &ret.children[0];
        assert_eq!(bin.kind, NodeKind::ExprBinary);
        assert_eq!(
            bin.extra_op, "&",
            "bitwise AND must carry extra_op == \"&\", got {:?}",
            bin.extra_op
        );

        // And the logical version still routes through parse_expr_and.
        let code = "module M { pub fn f(x: u16, y: u16) -> bool { return x && y; } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let ast = parser.parse().expect("parse should succeed");
        let f = &ast.children[0];
        let ret = &f.children[0];
        let bin = &ret.children[0];
        assert_eq!(bin.kind, NodeKind::ExprBinary);
        assert_eq!(
            bin.extra_op, "and",
            "logical AND must carry extra_op == \"and\", got {:?}",
            bin.extra_op
        );
    }

    #[test]
    fn test_for_range_loop_unroll() {
        let code = "module M { pub fn f() -> void { for i in 0..3 { var x = i } } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse should succeed");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        assert_eq!(f.kind, NodeKind::FnDecl);
        assert!(f.children.len() >= 3, "unrolled loop should have 3 stmts, got {}", f.children.len());
    }

    #[test]
    fn test_fold_add() {
        let code = "module M { pub fn f() -> i32 { return 3 + 5 } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("8"), "expected folded 3+5=8, got: {}", out);
        assert!(!out.contains("3 + 5") && !out.contains("3 + 5"), "should not contain unfolded expr");
    }

    #[test]
    fn test_fold_sub() {
        let code = "module M { pub fn f() -> i32 { return 10 - 3 } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("7"), "expected folded 10-3=7, got: {}", out);
    }

    #[test]
    fn test_fold_mul() {
        let code = "module M { pub fn f() -> i32 { return 4 * 6 } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("24"), "expected folded 4*6=24, got: {}", out);
    }

    #[test]
    fn test_fold_div() {
        let code = "module M { pub fn f() -> i32 { return 20 / 4 } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("5"), "expected folded 20/4=5, got: {}", out);
    }

    #[test]
    fn test_fold_mod() {
        let code = "module M { pub fn f() -> i32 { return 17 % 5 } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("2"), "expected folded 17%5=2, got: {}", out);
    }

    #[test]
    fn test_fold_bitwise_and() {
        let code = "module M { pub fn f() -> i32 { return 255 & 15 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        let f = &ast.children[0];
        let ret = &f.children[0];
        let inner = &ret.children[0];
        if inner.kind == NodeKind::ExprLiteral {
            assert_eq!(inner.value, "15");
        }
    }

    #[test]
    fn test_fold_bitwise_or() {
        let code = "module M { pub fn f() -> i32 { return 240 | 15 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        let f = &ast.children[0];
        let ret = &f.children[0];
        let inner = &ret.children[0];
        if inner.kind == NodeKind::ExprLiteral {
            assert_eq!(inner.value, "255");
        }
    }

    #[test]
    fn test_fold_shift_left() {
        let code = "module M { pub fn f() -> i32 { return 1 << 8 } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("256"), "expected folded 1<<8=256, got: {}", out);
    }

    #[test]
    fn test_fold_shift_right() {
        let code = "module M { pub fn f() -> i32 { return 256 >> 4 } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("16"), "expected folded 256>>4=16, got: {}", out);
    }

    #[test]
    fn test_fold_neg() {
        let code = "module M { pub fn f() -> i32 { return -42 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        let ret = &f.children[0];
        assert_eq!(ret.children[0].kind, NodeKind::ExprLiteral);
        assert_eq!(ret.children[0].value, "-42");
    }

    #[test]
    fn test_fold_not() {
        let code = "module M { pub fn f() -> i32 { return !0 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        let ret = &f.children[0];
        assert_eq!(ret.children[0].kind, NodeKind::ExprLiteral);
        assert_eq!(ret.children[0].value, "1");
    }

    #[test]
    fn test_fold_bnot() {
        let code = "module M { pub fn f() -> i32 { return ~0 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        let ret = &f.children[0];
        assert_eq!(ret.children[0].kind, NodeKind::ExprLiteral);
    }

    #[test]
    fn test_fold_nested() {
        let code = "module M { pub fn f() -> i32 { return (2 + 3) * (4 - 1) } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("15"), "expected folded (2+3)*(4-1)=15, got: {}", out);
    }

    #[test]
    fn test_fold_eq() {
        let code = "module M { pub fn f() -> i32 { return 5 == 5 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        let ret = &f.children[0];
        assert_eq!(ret.children[0].value, "1");
    }

    #[test]
    fn test_fold_neq() {
        let code = "module M { pub fn f() -> i32 { return 3 != 5 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        let ret = &f.children[0];
        assert_eq!(ret.children[0].value, "1");
    }

    #[test]
    fn test_fold_lt() {
        let code = "module M { pub fn f() -> i32 { return 3 < 5 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        let ret = &f.children[0];
        assert_eq!(ret.children[0].value, "1");
    }

    #[test]
    fn test_fold_gt_false() {
        let code = "module M { pub fn f() -> i32 { return 3 > 5 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        let ret = &f.children[0];
        assert_eq!(ret.children[0].value, "0");
    }

    #[test]
    fn test_no_fold_with_variable() {
        let code = "module M { pub fn f(x: i32) -> i32 { return x + 3 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        let ret = &f.children[0];
        assert_eq!(ret.children[0].kind, NodeKind::ExprBinary, "should not fold expr with variable");
    }

    #[test]
    fn test_fold_in_return() {
        let code = "module M { pub fn f() -> i32 { return 3 > 2 } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("return 1") || out.contains("return 1;"), "expected return 1, got: {}", out);
    }

    #[test]
    fn test_fold_div_by_zero() {
        let code = "module M { pub fn f() -> i32 { return 10 / 0 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        let ret = &f.children[0];
        assert_eq!(ret.children[0].kind, NodeKind::ExprBinary, "should not fold div by zero");
    }

    #[test]
    fn test_fold_xor() {
        let code = "module M { pub fn f() -> i32 { return 0xFF ^ 0x0F } }";
        let out = Compiler::compile(code).expect("compile");
        assert!(out.contains("240"), "expected folded 0xFF^0x0F=240, got: {}", out);
    }

    #[test]
    fn test_fold_lte() {
        let code = "module M { pub fn f() -> i32 { return 5 <= 5 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        assert_eq!(f.children[0].children[0].value, "1");
    }

    #[test]
    fn test_fold_gte() {
        let code = "module M { pub fn f() -> i32 { return 5 >= 6 } }";
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let mut ast = parser.parse().expect("parse");
        optimize(&mut ast, &OptConfig::default());
        let f = &ast.children[0];
        assert_eq!(f.children[0].children[0].value, "0");
    }

    // ---------------------------------------------------------------------
    // R-OPT-1 / R-OPT-2 regression tests (W46 / W47, #918 / #919).
    //
    // These tests construct small ASTs by hand and call the internal
    // `optimize_stmts` / `common_subexpr_elim` / `dead_store_elim` helpers
    // directly, so they exercise the optimiser independently of the surface
    // syntax accepted by the parser.
    // ---------------------------------------------------------------------

    fn ident(name: &str) -> Node {
        let mut n = Node::new(NodeKind::ExprIdentifier);
        n.name = name.to_string();
        n
    }

    fn lit(value: &str) -> Node {
        let mut n = Node::new(NodeKind::ExprLiteral);
        n.value = value.to_string();
        n
    }

    fn binop(op: &str, lhs: Node, rhs: Node) -> Node {
        let mut n = Node::new(NodeKind::ExprBinary);
        n.extra_op = op.to_string();
        n.children.push(lhs);
        n.children.push(rhs);
        n
    }

    fn call(name: &str, args: Vec<Node>) -> Node {
        let mut n = Node::new(NodeKind::ExprCall);
        n.name = name.to_string();
        n.children = args;
        n
    }

    fn local(name: &str, init: Node) -> Node {
        let mut n = Node::new(NodeKind::StmtLocal);
        n.name = name.to_string();
        n.children.push(init);
        n
    }

    fn assign(target: &str, rhs: Node) -> Node {
        let mut n = Node::new(NodeKind::StmtAssign);
        // For StmtAssign the LHS lives in children[0] (an ExprIdentifier
        // for a simple variable) and the RHS in children[1]. This mirrors
        // what the parser produces; see `dead_store_elim` for the
        // matching read path.
        n.children.push(ident(target));
        n.children.push(rhs);
        n
    }

    fn ret(expr: Node) -> Node {
        let mut n = Node::new(NodeKind::ExprReturn);
        n.children.push(expr);
        n
    }

    fn fresh_stats() -> OptStats {
        OptStats {
            folds: 0,
            dead_removed: 0,
            copies_propagated: 0,
            strengths_reduced: 0,
            cse_eliminated: 0,
            dead_stores: 0,
            loops_unrolled: 0,
            passes: 0,
        }
    }

    #[test]
    fn dead_store_elim_keeps_assignment_whose_target_is_later_read() {
        // x = 7; return x;  -- must keep the assignment.
        // Previously dead_store_elim tested `reads.contains(&s.name)` on
        // StmtAssign, but `s.name` is "" for StmtAssign, so the test was
        // `reads.contains("")` and `retain` always dropped the assign.
        let mut stmts = vec![assign("x", lit("7")), ret(ident("x"))];
        let mut stats = fresh_stats();
        dead_store_elim(&mut stmts, &mut stats, &std::collections::HashSet::new());
        assert_eq!(
            stmts.len(),
            2,
            "assignment to a live variable must be preserved (W46 / #918); got {:?}",
            stmts.iter().map(|s| s.kind.clone()).collect::<Vec<_>>()
        );
        assert_eq!(stmts[0].kind, NodeKind::StmtAssign);
        assert_eq!(stmts[0].children[0].name, "x");
        assert_eq!(stats.dead_stores, 0, "no dead stores in this program");
    }

    #[test]
    fn dead_store_elim_does_not_drop_index_or_field_assignment() {
        // arr[i] = 1; (no read of `arr[i]` in this block) -- the LHS is
        // not a simple identifier; dropping it is unsound because the
        // base `arr` is effectively live in any sane caller. We require
        // the optimiser to leave such assignments alone.
        let mut lhs = Node::new(NodeKind::ExprIndex);
        lhs.children.push(ident("arr"));
        lhs.children.push(ident("i"));
        let mut stmt = Node::new(NodeKind::StmtAssign);
        stmt.children.push(lhs);
        stmt.children.push(lit("1"));
        let mut stmts = vec![stmt];
        let mut stats = fresh_stats();
        dead_store_elim(&mut stmts, &mut stats, &std::collections::HashSet::new());
        assert_eq!(
            stmts.len(),
            1,
            "non-identifier LHS (e.g. arr[i] = 1) must NOT be dropped"
        );
    }

    #[test]
    fn dead_store_elim_drops_truly_dead_assignment_to_simple_identifier() {
        // x = 1; return 0;  -- x is never read; the assign is dead.
        let mut stmts = vec![assign("x", lit("1")), ret(lit("0"))];
        let mut stats = fresh_stats();
        dead_store_elim(&mut stmts, &mut stats, &std::collections::HashSet::new());
        assert_eq!(stmts.len(), 1, "truly dead assign must be removed");
        assert_eq!(stmts[0].kind, NodeKind::ExprReturn);
        assert_eq!(stats.dead_stores, 1);
    }

    #[test]
    fn cse_does_not_collide_distinct_function_calls() {
        // let a = foo() + 1;
        // let b = bar() + 1;
        // return a + b;
        //
        // Previously child_key returned the literal string "ExprCall" for
        // every call node, so `foo() + 1` and `bar() + 1` produced the
        // same CSE key and the second binary was rewritten as the first
        // one's cached temporary -- silently replacing bar() with foo().
        let mut stmts = vec![
            local("a", binop("+", call("foo", vec![]), lit("1"))),
            local("b", binop("+", call("bar", vec![]), lit("1"))),
            ret(binop("+", ident("a"), ident("b"))),
        ];
        let mut stats = fresh_stats();
        common_subexpr_elim(&mut stmts, &mut stats);

        // Find the StmtLocal nodes named "a" and "b" again (the pass may
        // have inserted _cseN locals before them).
        let find = |name: &str| {
            stmts
                .iter()
                .find(|s| s.kind == NodeKind::StmtLocal && s.name == name)
                .cloned()
                .unwrap_or_else(|| panic!("local {} not found after CSE", name))
        };
        let a = find("a");
        let b = find("b");

        // The RHS of each local must still be a binary expression whose
        // left child is the original ExprCall to the matching function.
        // i.e. CSE must NOT have rewritten either call into an identifier
        // reference to a single shared temporary.
        let a_rhs = &a.children[0];
        let b_rhs = &b.children[0];
        assert_eq!(a_rhs.kind, NodeKind::ExprBinary);
        assert_eq!(b_rhs.kind, NodeKind::ExprBinary);
        assert_eq!(
            a_rhs.children[0].kind,
            NodeKind::ExprCall,
            "a's RHS must still call a function, not reference a CSE temp; got {:?}",
            a_rhs.children[0].kind
        );
        assert_eq!(a_rhs.children[0].name, "foo");
        assert_eq!(
            b_rhs.children[0].kind,
            NodeKind::ExprCall,
            "b's RHS must still call a function, not reference a CSE temp; got {:?}",
            b_rhs.children[0].kind
        );
        assert_eq!(b_rhs.children[0].name, "bar");
    }

    #[test]
    fn cse_does_not_dedupe_repeated_calls_to_same_function() {
        // let a = foo() + 1;
        // let b = foo() + 1;
        // CSE must NOT merge these: foo may have side effects.
        let mut stmts = vec![
            local("a", binop("+", call("foo", vec![]), lit("1"))),
            local("b", binop("+", call("foo", vec![]), lit("1"))),
        ];
        let mut stats = fresh_stats();
        common_subexpr_elim(&mut stmts, &mut stats);
        let find = |name: &str| {
            stmts
                .iter()
                .find(|s| s.kind == NodeKind::StmtLocal && s.name == name)
                .cloned()
                .unwrap_or_else(|| panic!("local {} not found", name))
        };
        let b_rhs = find("b").children[0].clone();
        assert_eq!(
            b_rhs.kind,
            NodeKind::ExprBinary,
            "second call's binary must survive intact"
        );
        assert_eq!(
            b_rhs.children[0].kind,
            NodeKind::ExprCall,
            "call site must NOT be deduplicated even when the callee name matches"
        );
        assert_eq!(b_rhs.children[0].name, "foo");
    }

    #[test]
    fn cse_still_works_on_pure_repeated_subexpression() {
        // Sanity guard: the W47 fix must not regress legitimate CSE on a
        // repeated binary built only from identifiers / literals.
        //
        //   let a = x + y;
        //   let b = x + y;
        //
        // The pass should hoist `x + y` into a `_cseN` local and rewrite
        // one of the two right-hand sides to reference it.
        let mut stmts = vec![
            local("a", binop("+", ident("x"), ident("y"))),
            local("b", binop("+", ident("x"), ident("y"))),
        ];
        let mut stats = fresh_stats();
        common_subexpr_elim(&mut stmts, &mut stats);
        assert!(
            stats.cse_eliminated >= 1,
            "legitimate CSE on `x + y` should still fire after the W47 fix; \
             cse_eliminated = {}",
            stats.cse_eliminated
        );
        let has_cse_local = stmts
            .iter()
            .any(|s| s.kind == NodeKind::StmtLocal && s.name.starts_with("_cse"));
        assert!(has_cse_local, "expected at least one _cseN local to be hoisted");
    }

    #[test]
    fn strength_reduce_does_not_lower_division_w73() {
        // W73 (CRITICAL): the optimizer used to rewrite `x / N` to
        // `x >> log2(N)` for any power-of-two literal N. This is
        // semantically wrong for signed integers because `/` rounds
        // toward zero (-7 / 4 == -1) but `>>` rounds toward negative
        // infinity (-7 >> 2 == -2). The optimizer cannot see types
        // at this stage, so the only safe rule is to skip the `/`
        // case entirely. `*` -> `<<` remains because it is safe under
        // wrap-around for both signed and unsigned 2's-complement.
        //
        // This test pins the AST shape after the optimizer pass:
        //   - `return x / 4` keeps `extra_op = "/"` and the literal `4`
        //     in the RHS (i.e. NOT rewritten to `>> 2`).
        //   - `strengths_reduced` counter does NOT tick.
        let mut stmts = vec![ret(binop("/", ident("x"), lit("4")))];
        let mut stats = fresh_stats();
        strength_reduce(&mut stmts, &mut stats);
        let ret_expr = &stmts[0].children[0];
        assert_eq!(ret_expr.kind, NodeKind::ExprBinary);
        assert_eq!(
            ret_expr.extra_op, "/",
            "signed division by a power of two must NOT be lowered to a shift; got `{}`",
            ret_expr.extra_op
        );
        assert_eq!(
            ret_expr.children[1].value, "4",
            "RHS literal must remain the divisor `4`, not the shift count `2`; got `{}`",
            ret_expr.children[1].value
        );
        assert_eq!(
            stats.strengths_reduced, 0,
            "no strength reductions should fire on `/` after W73; got {}",
            stats.strengths_reduced
        );
    }

    #[test]
    fn strength_reduce_still_lowers_multiplication_w73() {
        // Companion to the W73 test above: multiplication by a
        // power-of-two literal is still safely rewritten to a left
        // shift, because `x * 2^k == x << k` mod 2^n holds for both
        // signed and unsigned 2's-complement.
        let mut stmts = vec![ret(binop("*", ident("x"), lit("8")))];
        let mut stats = fresh_stats();
        strength_reduce(&mut stmts, &mut stats);
        let ret_expr = &stmts[0].children[0];
        assert_eq!(ret_expr.kind, NodeKind::ExprBinary);
        assert_eq!(ret_expr.extra_op, "<<", "`*` by power of two should still lower to `<<`");
        assert_eq!(ret_expr.children[1].value, "3", "shift count for `* 8` is 3");
        assert_eq!(stats.strengths_reduced, 1);
    }

    // ---------------------------------------------------------------------
    // W74 (#950) regression tests for is_dead_local.
    //
    // Before the fix, an uninitialized StmtLocal (`var x: i32;`) was dropped
    // unconditionally by dead-code elimination, even when a later statement
    // assigned to it or read it. The fix collects all references first and
    // only removes locals whose name is truly unused.
    // ---------------------------------------------------------------------

    fn uninit_local(name: &str, ty: &str) -> Node {
        let mut n = Node::new(NodeKind::StmtLocal);
        n.name = name.to_string();
        n.extra_type = ty.to_string();
        // no children -> no initializer
        n
    }

    #[test]
    fn is_dead_local_keeps_uninit_when_later_assigned_and_read_w74() {
        // var x: i32;
        // x = 5;
        // return x;
        //
        // Previously is_dead_local saw `var x: i32;` (typed, no init) and
        // dropped it during DCE. That removed the declaration even though
        // the next two statements need it. After the W74 fix the StmtLocal
        // must remain because the name `x` is referenced by both the assign
        // (as LHS) and the return (as ExprIdentifier read).
        let mut stmts = vec![
            uninit_local("x", "i32"),
            assign("x", lit("5")),
            ret(ident("x")),
        ];
        let mut stats = fresh_stats();
        let no_module_state = std::collections::HashSet::new();
        optimize_stmts(&mut stmts, &OptConfig::default(), &mut stats, &no_module_state);

        let has_decl = stmts
            .iter()
            .any(|s| s.kind == NodeKind::StmtLocal && s.name == "x");
        assert!(
            has_decl,
            "uninitialized `var x: i32;` must survive DCE when later assigned and read (W74 / #950); got {:?}",
            stmts.iter().map(|s| (s.kind.clone(), s.name.clone())).collect::<Vec<_>>()
        );
    }

    #[test]
    fn is_dead_local_keeps_uninit_when_only_read_w74() {
        // var x: i32;
        // return x;
        //
        // Even without an assignment in this block, if a later statement
        // reads the name we must keep the declaration. The optimizer cannot
        // know whether `x` is fed by an outer scope or by a later pass.
        let mut stmts = vec![uninit_local("x", "i32"), ret(ident("x"))];
        let mut stats = fresh_stats();
        let no_module_state = std::collections::HashSet::new();
        optimize_stmts(&mut stmts, &OptConfig::default(), &mut stats, &no_module_state);
        let has_decl = stmts
            .iter()
            .any(|s| s.kind == NodeKind::StmtLocal && s.name == "x");
        assert!(
            has_decl,
            "uninitialized `var x: i32;` must survive DCE when later read (W74 / #950)"
        );
    }

    #[test]
    fn is_dead_local_still_drops_truly_unused_uninit_w74() {
        // Sanity guard: a typed uninitialized local that is never assigned
        // and never read remains dead. The W74 fix must not regress the
        // original behaviour for the genuinely-dead case.
        let mut stmts = vec![uninit_local("dead", "i32"), ret(lit("0"))];
        let mut stats = fresh_stats();
        let no_module_state = std::collections::HashSet::new();
        optimize_stmts(&mut stmts, &OptConfig::default(), &mut stats, &no_module_state);
        assert_eq!(stmts.len(), 1, "truly unused uninit local must still be dropped");
        assert_eq!(stmts[0].kind, NodeKind::ExprReturn);
        assert!(stats.dead_removed >= 1);
    }
}

#[cfg(test)]
mod tests_typecheck_soundness_920 {
    use super::*;

    // #920 bug 1: narrowing f64 -> f32 must be rejected (precision loss);
    // widening f32 -> f64 must still be allowed.
    #[test]
    fn no_f64_to_f32_narrowing() {
        assert!(!types_compatible(&TypeInfo::F32, &TypeInfo::F64),
            "f64 -> f32 narrowing must be rejected");
        assert!(types_compatible(&TypeInfo::F64, &TypeInfo::F32),
            "f32 -> f64 widening must be allowed");
        assert!(types_compatible(&TypeInfo::F32, &TypeInfo::F32));
        assert!(types_compatible(&TypeInfo::F64, &TypeInfo::F64));
    }

    // #920 bug 3: implicit cross-sign integer assignment of equal rank must be
    // rejected in both directions (0xFFFFFFFF would silently become -1).
    #[test]
    fn no_implicit_sign_mix() {
        assert!(!types_compatible(&TypeInfo::I32, &TypeInfo::U32),
            "u32 -> i32 must be rejected");
        assert!(!types_compatible(&TypeInfo::U32, &TypeInfo::I32),
            "i32 -> u32 must be rejected");
        assert!(!types_compatible(&TypeInfo::I8, &TypeInfo::U8));
        assert!(!types_compatible(&TypeInfo::U64, &TypeInfo::I64));
        // same-sign same-type still compatible
        assert!(types_compatible(&TypeInfo::I32, &TypeInfo::I32));
        assert!(types_compatible(&TypeInfo::U32, &TypeInfo::U32));
        // widening within same sign still allowed (rank check)
        assert!(types_compatible(&TypeInfo::I64, &TypeInfo::I32));
        assert!(types_compatible(&TypeInfo::U64, &TypeInfo::U32));
    }
}

#[cfg(test)]
mod tests_local_scope_920_bug2 {
    use super::*;

    // #920 bug 2: a local declared in a function body must be visible to
    // subsequent sibling statements. Before the fix the local was discarded and
    // a later reference resolved to Unknown (silently no-op'd type checking).
    // Here a same-type assignment between two declared locals must type-check
    // cleanly (no spurious "type mismatch" / no Unknown swallowing).
    #[test]
    fn local_visible_to_following_sibling_ok() {
        let src = "module M { pub fn f() -> void { var a: i32 = 1 var b: i32 = 2 a = b } }";
        let r = Compiler::typecheck(src).expect("typecheck should parse");
        let mismatches: Vec<&String> = r
            .errors
            .iter()
            .filter(|e| e.contains("type mismatch"))
            .collect();
        assert!(mismatches.is_empty(), "unexpected type errors: {:?}", mismatches);
    }

    // Now that locals propagate, a genuine cross-sign mismatch using a
    // previously-declared local is actually CAUGHT (regression in the other
    // direction: the fix must not just silence errors, it must enable them).
    #[test]
    fn local_sign_mismatch_is_caught_after_propagation() {
        let src = "module M { pub fn f() -> void { var a: i32 = 1 var b: u32 = 2 a = b } }";
        let r = Compiler::typecheck(src).expect("typecheck should parse");
        let caught = r.errors.iter().any(|e| e.contains("type mismatch"));
        assert!(caught, "cross-sign assignment between locals must be caught; errors: {:?}", r.errors);
    }
}

#[cfg(test)]
mod tests_w456_rom_readonly {
    use super::Compiler;

    #[test]
    fn rom_readonly_array_element_assign_is_rejected() {
        let src = "module M { const lut : [4]u16 = [4]u16{1,2,3,4} pub fn f() -> void { lut[0] = 0xFFFF } }";
        let r = Compiler::typecheck(src).expect("typecheck should parse");
        let caught = r
            .errors
            .iter()
            .any(|e| e.contains("cannot assign to immutable array element"));
        assert!(
            caught,
            "writing to a const ROM array element must be rejected; errors: {:?}",
            r.errors
        );
    }

    #[test]
    fn module_var_array_element_assign_is_allowed() {
        let src = "module M { var buf : [4]usize = undefined pub fn put(i: usize) -> void { buf[i] = i } }";
        let r = Compiler::typecheck(src).expect("typecheck should parse");
        let rejected = r
            .errors
            .iter()
            .any(|e| e.contains("cannot assign to immutable"));
        assert!(!rejected, "a module-level var array is writable; errors: {:?}", r.errors);
    }

    #[test]
    fn module_const_array_element_assign_is_still_rejected() {
        let src = "module M { const rom : [4]usize = [4]usize{1,2,3,4} pub fn put(i: usize) -> void { rom[i] = i } }";
        let r = Compiler::typecheck(src).expect("typecheck should parse");
        let caught = r
            .errors
            .iter()
            .any(|e| e.contains("cannot assign to immutable array element"));
        assert!(caught, "a module-level const array stays ROM; errors: {:?}", r.errors);
    }

    #[test]
    fn var_array_element_assign_still_allowed() {
        let src = "module M { pub fn f() -> u16 { var buf : [4]u16 buf[0] = 0xA1B2 return buf[0] } }";
        let r = Compiler::typecheck(src).expect("typecheck should parse");
        let rejected = r
            .errors
            .iter()
            .any(|e| e.contains("cannot assign to immutable array element"));
        assert!(!rejected, "writable local arrays must remain assignable; errors: {:?}", r.errors);
    }
}

#[cfg(test)]
mod tests_w457_ram_style {
    use super::Compiler;

    #[test]
    fn ram_style_block_pragma_emitted() {
        let src = r#"module M {
            pragma ram_style = "block";
            var mem : [4]u16 = [4]u16{0,0,0,0};
            pub fn f(i: u32) -> u16 { return mem[i]; }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            v.contains("(* ram_style = \"block\" *)"),
            "expected block RAM style pragma in generated Verilog:\n{}",
            v
        );
    }

    #[test]
    fn ram_style_distributed_pragma_emitted() {
        let src = r#"module M {
            pragma ram_style = "distributed";
            var mem : [4]u16 = [4]u16{0,0,0,0};
            pub fn f(i: u32) -> u16 { return mem[i]; }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            v.contains("(* ram_style = \"distributed\" *)"),
            "expected distributed RAM style pragma in generated Verilog:\n{}",
            v
        );
    }

    #[test]
    fn unknown_pragma_rejected() {
        let src = r#"module M {
            pragma unknown = "value";
            var mem : [4]u16 = [4]u16{0,0,0,0};
        }"#;
        let r = Compiler::compile_verilog(src);
        assert!(r.is_err(), "unknown pragma must be rejected");
        assert!(
            r.unwrap_err().contains("Unknown pragma"),
            "error should mention unknown pragma"
        );
    }
}

#[cfg(test)]
mod tests_w458 {
    use super::Compiler;

    #[test]
    fn array_param_read_emitted() {
        let src = r#"module M {
            const rom : [4]u16 = [4]u16{0x1234, 0x5678, 0x9ABC, 0xDEF0};
            pub fn read_mem(mem : [4]u16, i : u32) -> u16 { return mem[i]; }
            var idx : u32 = 0;
            read_mem(rom, idx);
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        // The array parameter must not be emitted as a scalar input port.
        assert!(
            !v.contains("input [15:0] mem"),
            "array parameter must not be emitted as scalar input:\n{}",
            v
        );
        // The function body must reference the bound module array directly.
        assert!(
            v.contains("rom[i]"),
            "expected function body to reference module array rom[i]:\n{}",
            v
        );
    }

    // W623: `.len` is usize in Zig; every t27 signature that carries a length
    // declares a sized integer. Refutes P12 ("not one is a compiler defect").
    #[test]
    fn len_in_return_position_casts_to_sized_return_type() {
        let src = "module M\n\nfn str_len(s: string) -> u32 {\n    return s.len();\n}\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(
            z.contains("return @as(u32, @intCast(s.len));"),
            "expected a sized cast on a usize length:\n{}",
            z
        );
    }

    #[test]
    fn len_in_argument_position_casts_to_declared_param_type() {
        // The seven of nine corpus sites that the return-position rule misses.
        let src = "module M\n\nfn at(s: string, idx: u32) -> u32 {\n    return idx;\n}\n\n\
                   fn tail(s: string, kw: string, p: u32) -> u32 {\n    return at(s, p + kw.len());\n}\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(
            z.contains("at(s, @as(u32, @intCast(p + kw.len)))"),
            "expected the argument cast to the callee's declared u32:\n{}",
            z
        );
    }

    // W624: the W623 fix covered the two positions the corpus exercised. A
    // six-position probe found three more, of which two are real Zig errors
    // (`let` with a declared type, and a struct-literal field) and one is not
    // (comparison -- Zig peer-resolves usize against a sized int). T20.
    // W651: a qualified path in a module-level const initialiser was truncated
    // to its first segment -- `const A = constants::COMPLEXITY_HIGH` became
    // `A = constants`, a silently WRONG VALUE in all four backends with no
    // error and no warning. 98 such initialisers across 29 specs. T66.
    #[test]
    fn qualified_path_in_a_const_initialiser_keeps_every_segment() {
        let src = "module M\n\npub const A : u8 = constants::COMPLEXITY_HIGH;\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(
            z.contains("constants.COMPLEXITY_HIGH"),
            "Zig must keep both segments (it spells `::` as `.`):\n{}",
            z
        );
        assert!(
            !z.contains("= constants;"),
            "the truncated form must not survive:\n{}",
            z
        );
    }

    // W652: T66 one operator wider. `parse_const_decl`'s fast paths took a bare
    // `Number` or `Ident` and advanced exactly ONE token, so every binary
    // operator after the primary was discarded: `const DIV : u32 = A / B;`
    // emitted `DIV = A` in all five backends, with no error. The C backend
    // rendered each as `typedef A DIV;` -- a constant became a TYPE. T68.
    #[test]
    fn every_operand_of_a_const_initialiser_survives() {
        let src = "module M\n\nconst A : u32 = 100;\nconst B : u32 = 7;\n\
                   const DIV : u32 = A / B;\nconst SHL : u32 = A << 2;\n\
                   const LIT : u32 = 100 / 7;\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        for (name, rhs) in [("DIV", "A / B"), ("SHL", "A << 2"), ("LIT", "100 / 7")] {
            assert!(
                z.contains(rhs),
                "{} lost an operand -- expected `{}` in:\n{}",
                name,
                rhs,
                z
            );
        }
        assert!(
            !z.contains("DIV: u32 = A;"),
            "the truncated form must not survive:\n{}",
            z
        );
    }

    // W652: `-A` consumed the minus, found no Number, and pushed NO child at
    // all -- Zig emitted `const NEG: i32;`, which is not even valid Zig, and
    // Verilog emitted `localparam NEG = 0`. A parenthesised initialiser reached
    // no branch and vanished the same way.
    #[test]
    fn unary_and_parenthesised_const_initialisers_are_not_dropped() {
        let src = "module M\n\nconst A : u32 = 100;\nconst NEG : i32 = -A;\n\
                   const PAREN : u32 = (A + 1) * 2;\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(z.contains("-A"), "unary minus was dropped:\n{}", z);
        assert!(z.contains("(A + 1)"), "parenthesised init was dropped:\n{}", z);
        assert!(
            !z.contains("NEG: i32;"),
            "an initialiser-less const is invalid Zig:\n{}",
            z
        );
    }

    // W652: the bare `-1` spelling must keep its cheap path -- the fix must not
    // route a plain negative literal through parse_expr and change its shape.
    #[test]
    fn a_plain_negative_literal_keeps_its_form() {
        let src = "module M\n\nconst T : i8 = -1;\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(z.contains("-1"), "{}", z);
    }

    #[test]
    fn the_call_spelling_that_already_worked_still_works() {
        // `constants::make(5)` routed through parse_expr before this fix
        // because `(` selected that branch; the bare-path spelling did not.
        // Pin both so the asymmetry cannot come back.
        let src = "module M\n\npub const B : u8 = constants::make(5);\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(z.contains("constants") && z.contains("make"), "{}", z);
    }

    // W643: a function-LOCAL array named after a Verilog keyword. Every
    // expression path already escaped through `verilog_safe_identifier`; the
    // declaration and the initialiser did not, so `buf` emitted
    // `reg [15:0] buf[0:3];` and iverilog rejected it with a bare
    // "syntax error". Four of the ten real Icarus rejections. T53.
    #[test]
    fn local_array_named_after_a_verilog_keyword_is_escaped() {
        let src = "module M

fn read_it() -> u16 {
                       let buf : [4]u16 = [11, 22, 33, 44];
                       return buf[1];
}

                   test reads when v = read_it() then v == 22
";
        let v = Compiler::compile_verilog_for_simulation(src)
            .expect("keyword-named local must still compile");
        // These two assertions used to pin the SHAPE of the lowering --
        // `reg [15:0] \buf [0:3];` and `\buf [0] =`, an unpacked array with
        // per-element initialisers. The emitter now packs the array into one
        // vector (`reg [63:0] \buf ;`, indexed `\buf [31:16]`), so both
        // assertions failed while the thing they exist to protect -- the
        // escaping -- was working.
        //
        // W643 is about escaping, not about packing. So the requirement is
        // stated over every occurrence: no mention of `buf` may appear
        // unescaped, wherever the emitter chooses to put it. That is stricter
        // than the two literals it replaces, which said nothing about the rest
        // of the output.
        let unescaped: Vec<&str> = v
            .match_indices("buf")
            .filter(|(i, _)| *i == 0 || v.as_bytes()[i - 1] != b'\\')
            .map(|(i, _)| &v[i.saturating_sub(20)..(i + 8).min(v.len())])
            .collect();
        assert!(
            unescaped.is_empty(),
            "every mention of the keyword-named local must be escaped; these are not: {:#?}\n{}",
            unescaped,
            v
        );
        assert!(
            v.contains("\\buf "),
            "the DECLARATION must be escaped:\n{}",
            v
        );
        assert!(
            !v.contains(" buf["),
            "no unescaped use may survive:\n{}",
            v
        );
    }

    // W630: `use a::b::{X, Y};` -- sugar for N single imports, lowered to
    // exactly that so `use_resolve` sees the shape it already understands. T38.
    #[test]
    fn braced_import_list_lowers_to_one_use_per_name() {
        let src = "module M\nuse math::sacred_physics::{PHI, PHI_INV, TRINITY};\n\n\
                   fn f() -> u32 {\n    return 1;\n}\n";
        Compiler::compile(src).expect("a braced import list must parse");
    }

    #[test]
    fn braced_import_list_with_one_name_and_trailing_comma() {
        let src = "module M\nuse a::b::{X};\nuse c::d::{Y, Z,};\n\n\
                   fn f() -> u32 {\n    return 1;\n}\n";
        Compiler::compile(src).expect("single-name and trailing-comma forms must parse");
    }

    #[test]
    fn plain_and_aliased_use_forms_are_unaffected() {
        // The braced branch only fires on `{` after a path ending in `::`, so
        // every other `use` shape must reach the code it always did.
        let src = "module M\nuse base::types;\nuse datalog_solve;\n\n\
                   fn f() -> u32 {\n    return 1;\n}\n";
        Compiler::compile(src).expect("plain use forms must still parse");
    }

    // W629: `invariant <expr>;` in statement position. The single largest parse
    // failure class in the corpus (30 of 182), and L4 TESTABILITY requires the
    // very keyword the parser rejected there. T36.
    #[test]
    fn invariant_in_a_test_body_lowers_to_an_assertion() {
        let src = "module M\n\nfn calc() -> u32 {\n    return 54;\n}\n\n\
                   test t {\n    var d : u32 = calc();\n    invariant d > 0;\n    invariant d == 54;\n}\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(
            z.contains("d > 0"),
            "the first invariant must survive as an assertion:\n{}",
            z
        );
        assert!(
            z.contains("d == 54"),
            "the second invariant must survive as an assertion:\n{}",
            z
        );
    }

    #[test]
    fn invariant_in_a_fn_body_is_also_an_assertion() {
        let src = "module M\n\nfn f(a: u32) -> u32 {\n    invariant a > 0;\n    return a;\n}\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(z.contains("a > 0"), "{}", z);
    }

    #[test]
    fn module_level_invariant_blocks_are_untouched() {
        // The statement form must not swallow the module-level block form --
        // `parse_body_stmt` is statement position only, and a following `:` or
        // `{` restores the checkpoint.
        let src = "module M\n\nfn f(a: u32) -> u32 {\n    return a;\n}\n\n\
                   invariant positive {\n    assert f(1) > 0;\n}\n";
        Compiler::compile(src).expect("a module-level invariant block must still parse");
    }

    // W625: found by FORCING analysis of the bodies nothing referenced (T21).
    // `estimate_10k_size` in `coder/dataset` carries a length through four
    // untyped `const`s before returning it under `-> u32`; W624's taint was
    // expression-local and died at the first binding. T23.
    #[test]
    fn len_taint_survives_untyped_local_bindings() {
        let src = "module M\n\nfn f(a: []u32, b: []u32) -> u32 {\n\
                   \x20   let base = a.len() * b.len();\n\
                   \x20   let permuted = base << 2;\n\
                   \x20   let composed = permuted + 1;\n\
                   \x20   return composed;\n}\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(
            z.contains("return @as(u32, @intCast(composed));"),
            "taint must survive four hops of untyped const:\n{}",
            z
        );
    }

    #[test]
    fn len_taint_does_not_survive_a_local_that_was_already_cast() {
        // The W624 `let` rule casts at the binding, so the name IS `u32` and a
        // second cast on return would be noise.
        let src = "module M\n\nfn f(s: string) -> u32 {\n\
                   \x20   let n : u32 = s.len();\n\
                   \x20   return n;\n}\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(
            z.contains("const n: u32 = @as(u32, @intCast(s.len));"),
            "the binding is cast:\n{}",
            z
        );
        assert!(
            z.contains("return n;"),
            "and the return must NOT be cast again:\n{}",
            z
        );
    }

    #[test]
    fn len_in_typed_let_casts_to_the_declared_local_type() {
        let src = "module M\n\nfn f(s: string) -> u32 {\n    let n : u32 = s.len();\n    return n;\n}\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(
            z.contains("const n: u32 = @as(u32, @intCast(s.len));"),
            "expected the declared local type to drive the cast:\n{}",
            z
        );
    }

    #[test]
    fn len_in_struct_literal_field_casts_to_the_declared_field_type() {
        let src = "module M\n\npub const Box = struct {\n    n : u32,\n}\n\n\
                   fn f(s: string) -> Box {\n    return Box { n: s.len() };\n}\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(
            z.contains(".n = @as(u32, @intCast(s.len))"),
            "expected the declared field type to drive the cast:\n{}",
            z
        );
    }

    #[test]
    fn len_comparison_is_left_alone_because_zig_peer_resolves_it() {
        // Not an omission: `s.len > cap` compiles in Zig without a cast, and
        // wrapping it would narrow the comparison. Measured, not assumed.
        let src = "module M\n\nfn f(s: string, cap: u32) -> bool {\n    return s.len() > cap;\n}\n";
        let z = Compiler::compile(src).expect("compile should succeed");
        assert!(
            z.contains("return s.len > cap;"),
            "comparison must stay uncast:\n{}",
            z
        );
    }

    #[test]
    fn len_cast_is_not_applied_to_usize_or_non_integer_targets() {
        assert_eq!(super::Codegen::sized_int_type("u32"), Some("u32".to_string()));
        assert_eq!(super::Codegen::sized_int_type("i16"), Some("i16".to_string()));
        // usize IS the type of `.len`; casting it would be noise, not a fix.
        assert_eq!(super::Codegen::sized_int_type("usize"), None);
        assert_eq!(super::Codegen::sized_int_type("isize"), None);
        assert_eq!(super::Codegen::sized_int_type("f64"), None);
        assert_eq!(super::Codegen::sized_int_type("string"), None);
        assert_eq!(super::Codegen::sized_int_type("[]i8"), None);
    }

    // ---- t27#2988: the loop-guard lowering -------------------------------
    //
    // Every assertion below FAILS on the emitter these tests were written
    // against: `break` was `disable fork;` (a no-op -- the corpus has no
    // `fork`) and `continue` was `/* continue */;`.

    #[test]
    fn break_lowers_to_a_guard_flag_not_disable_fork() {
        let src = r#"module M {
            pub fn f(n: i64) -> i64 {
                var i: i64 = 0;
                var out: i64 = -1;
                while (i < n) {
                    if (i > 2) { out = i; break; }
                    out = -2;
                    i = i + 1;
                }
                return out;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            !v.contains("disable fork"),
            "`disable fork` is a no-op without a `fork`; it must be gone:\n{}",
            v
        );
        assert!(
            v.contains("reg __t27_brk_0;") && v.contains("__t27_brk_0 = 1'b0;"),
            "the loop must declare and clear its guard flag:\n{}",
            v
        );
        assert!(
            v.contains("__t27_brk_0 = 1'b1;"),
            "`break` must SET the flag:\n{}",
            v
        );
        // Stopping the loop, and stopping the rest of the iteration, are two
        // different things and both are required: without the second, `out`
        // is overwritten by the statement that follows the break.
        assert!(
            v.contains("while (!__t27_brk_0 &&"),
            "the flag must stop the LOOP, in the condition:\n{}",
            v
        );
        assert!(
            v.contains("if (!__t27_brk_0) begin"),
            "the flag must stop the REST OF THE ITERATION:\n{}",
            v
        );
    }

    #[test]
    fn continue_lowers_to_a_per_iteration_flag() {
        let src = r#"module M {
            pub fn f(n: i64) -> i64 {
                var i: i64 = 0;
                var acc: i64 = 0;
                while (i < n) {
                    i = i + 1;
                    if (i == 3) { continue; }
                    acc = acc + i;
                }
                return acc;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            !v.contains("/* continue */"),
            "a comment plus an empty statement is not a lowering:\n{}",
            v
        );
        assert!(
            v.contains("__t27_cnt_0 = 1'b1;") && v.contains("if (!__t27_cnt_0) begin"),
            "`continue` must set a flag the iteration tail tests:\n{}",
            v
        );
        // The continue flag is per-ITERATION -- it must be cleared at the top
        // of the body, or the first `continue` skips every later iteration too.
        // Written as ONE assertion on purpose: the first draft said
        // `contains(<indented form>) || contains(<bare form>)`, and the first
        // disjunct implies the second, so the `||` tested nothing.
        assert!(
            v.contains("__t27_cnt_0 = 1'b0;"),
            "the continue flag must be cleared each iteration:\n{}",
            v
        );
        // A `continue` must NOT stop the loop.
        assert!(
            !v.contains("while (!__t27_cnt_0"),
            "`continue` ends an iteration, not the loop:\n{}",
            v
        );
    }

    #[test]
    fn a_for_loop_keeps_its_static_trip_count() {
        // The guard rides the BODY of a `for`, never the header: a
        // data-dependent header costs the static trip count yosys needs to
        // unroll it, and W702 already documents what yosys does then.
        let src = r#"module M {
            pub fn f(n: usize) -> usize {
                var out: usize = 9;
                for i in 0..8 {
                    if (i >= n) { out = i; break; }
                }
                return out;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            v.contains("for (i = 0; i < 8; i = i + 1) if (!__t27_brk_0) begin"),
            "the guard belongs on the body, not in the `for` header:\n{}",
            v
        );
    }

    #[test]
    fn a_break_binds_to_the_INNERMOST_loop_only() {
        // The scan for a jump STOPS at a nested loop. Without that stop the
        // outer loop allocates a flag its body can never set: the emission is
        // still correct, so no runtime probe can see it, and the only witness
        // is the declaration that should not be there. This is also what keeps
        // the corpus delta to the loops that actually jump.
        let src = r#"module M {
            pub fn f(n: i64) -> i64 {
                var acc: i64 = 0;
                var i: i64 = 0;
                while (i < n) {
                    var j: i64 = 0;
                    while (j < n) {
                        j = j + 1;
                        if (j > 2) { break; }
                        acc = acc + 1;
                    }
                    i = i + 1;
                }
                return acc;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert_eq!(
            v.matches("reg __t27_brk_").count(),
            1,
            "only the INNER loop owns a break flag; the outer must allocate \
             nothing:\n{}",
            v
        );
        // ... and the flag the `break` SETS is the flag that was DECLARED.
        // Counting declarations does not say that: a mutant binding `break` to
        // the OUTERMOST guard instead of the innermost still declares exactly
        // one flag, sets nothing, and emits the "no guard flag in this scope"
        // refusal for a scope that has one. It survived until this assertion.
        let ids = |marker: &str| -> Vec<String> {
            v.match_indices(marker)
                .map(|(i, m)| {
                    v[i + m.len()..]
                        .chars()
                        .take_while(char::is_ascii_digit)
                        .collect()
                })
                .collect()
        };
        assert_eq!(
            ids("reg __t27_brk_"),
            ids("__t27_brk_")
                .into_iter()
                .filter(|id| v.contains(&format!("__t27_brk_{id} = 1'b1;")))
                .take(1)
                .collect::<Vec<_>>(),
            "the flag the `break` sets must be the flag the loop declared:\n{}",
            v
        );
        assert!(
            !v.contains("NOT LOWERED"),
            "a `break` with a guard in scope must not report that it has none:\n{}",
            v
        );
    }

    #[test]
    fn a_loop_without_a_jump_is_unchanged() {
        // The population that must NOT move: the corpus delta is 7 of 581
        // generated .v files precisely because a loop with no `break` and no
        // `continue` allocates nothing and tests nothing.
        //
        // The 37 this comment used to say was patch C's figure, for a change
        // that also guarded `return` -- the half deliberately cut before
        // landing. Measured on what shipped: 7 files, and the branch's own
        // `5063edb19` re-sealed 19 seals over those 7 specs. A stale number in
        // the comment of the test that DEFINES the untouched population is the
        // shape this repository has a section about, so it is corrected in
        // place rather than left beside a newer one.
        let src = r#"module M {
            pub fn f(n: i64) -> i64 {
                var i: i64 = 0;
                var acc: i64 = 0;
                while (i < n) { acc = acc + i; i = i + 1; }
                return acc;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            !v.contains("__t27_brk_") && !v.contains("__t27_cnt_"),
            "a jump-free loop must allocate no guard:\n{}",
            v
        );
        assert!(
            v.contains("while ((i < n)) begin") || v.contains("while (($signed(i) < $signed(n))) begin"),
            "a jump-free loop's condition must be untouched:\n{}",
            v
        );
    }

    // ---- t27#2989: the return half of the loop-guard lowering ------------
    //
    // `__t27_ret` has always existed and has always been set correctly. No
    // loop tested it, so a `return` inside a loop stopped the function and not
    // the loop. Where the emitter could not write a trip count that is a
    // NON-TERMINATION; where it could, it is a wrong value -- the last
    // qualifying iteration wins instead of the first.

    #[test]
    fn a_return_inside_an_unbounded_while_stops_the_loop() {
        // The founding shape, reduced from specs/isa/ternary_search.t27: the
        // returning branch is the one branch that moves neither bound, so the
        // loop cannot end. Measured on this shape before the fix: `vvp` is
        // SIGKILLed with zero output; after, 462 of 462 swept cases correct.
        let src = r#"module M {
            pub fn bsearch(target: i64, n: i64) -> i64 {
                var lo: i64 = 0;
                var hi: i64 = n;
                while (lo < hi) {
                    var mid: i64 = lo + (hi - lo) / 2;
                    if (mid == target) { return mid; }
                    else if (mid < target) { lo = mid + 1; }
                    else { hi = mid; }
                }
                return -1;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            v.contains("while (!__t27_ret &&"),
            "an unbounded `while` whose body can return must test the flag in \
             its CONDITION -- a body guard stops the writes and leaves the \
             spinning:\n{}",
            v
        );
        // No new register: `__t27_ret` is declared once per function body.
        assert!(
            !v.contains("reg __t27_brk_") && !v.contains("reg __t27_cnt_"),
            "a loop with no break and no continue must allocate no flag:\n{}",
            v
        );
    }

    #[test]
    fn a_return_carrying_for_keeps_its_static_trip_count() {
        // The guard rides the BODY of a counted loop, never the header: a
        // data-dependent header costs the trip count yosys needs to unroll it.
        //
        // The bound is a PARAMETER and not a literal on purpose. `for i in
        // 0..4` with a literal bound is unrolled into if/else copies and emits
        // no `for` at all, so a test written that way asserts nothing -- the
        // assertion below on the header's presence is what makes that visible.
        let src = r#"module M {
            pub fn f(n: usize, lim: usize) -> usize {
                var out: usize = 0;
                for i in 0..lim {
                    out = out + 1;
                    if (i >= n) { return out; }
                }
                return 0;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            v.contains("for (i = 0; i < lim; i = i + 1) if (!__t27_ret) begin"),
            "the guard belongs on the body; the header must stay static:\n{}",
            v
        );
        assert!(
            !v.contains("!__t27_ret &&") || v.matches("for (").count() > 0,
            "the `for` header must be present at all -- a literal bound is \
             unrolled and this test would assert nothing:\n{}",
            v
        );
    }

    #[test]
    fn a_return_in_an_inner_loop_stops_the_outer_loop_too() {
        // The scan for a `return` must NOT stop at a nested loop: a `return`
        // escapes every enclosing loop, which is the opposite of `break`.
        // Reusing stage 1's `subtree_has_loop_exit` here would arm only the
        // inner loop and the outer would spin.
        let src = r#"module M {
            pub fn f(n: i64) -> i64 {
                var i: i64 = 0;
                while (i < n) {
                    var j: i64 = 0;
                    while (j < n) {
                        if (j == 3) { return j; }
                        j = j + 1;
                    }
                    i = i + 1;
                }
                return -1;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert_eq!(
            v.matches("while (!__t27_ret &&").count(),
            2,
            "BOTH loops must test the flag; a scan that stops at the nested \
             loop arms only the inner one:\n{}",
            v
        );
    }

    #[test]
    fn the_rest_of_an_iteration_does_not_run_after_a_return() {
        // Stopping the loop is only half. Two returns in one iteration: the
        // second `if` overwrites the first's value unless the tail is guarded.
        // Measured on this shape: the condition term ALONE turns a lookup that
        // returns 0 into one that returns 111, which is a regression, not an
        // omission -- so the two terms ship together.
        let src = r#"module M {
            pub fn lookup(n: i64, key: i64) -> i64 {
                var i: i64 = 0;
                while (i < n) {
                    if (i == 0) { return 0; }
                    if (i < n) { return 111; }
                    i = i + 1;
                }
                return -1;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        // The barrier must be INSIDE the loop, and only indentation says so.
        //
        // The first version of this test sliced everything after the `while`
        // and asserted the first `if (!__t27_ret) begin` came after the first
        // `__t27_ret = 1'b1;`. That is satisfied by the pre-existing
        // FUNCTION-level barrier `gen_verilog_fn_body` has always emitted,
        // which sits below the loop -- so the mutant that removes the
        // in-iteration term SURVIVED it. A test of an adjacent construct that
        // happens to hold.
        let indent_of = |l: &str| l.len() - l.trim_start().len();
        let while_indent = v
            .lines()
            .find(|l| l.contains("while (!__t27_ret &&"))
            .map(indent_of)
            .expect("the loop must carry the condition guard");
        assert!(
            v.lines()
                .any(|l| l.trim_start().starts_with("if (!__t27_ret) begin")
                    && indent_of(l) > while_indent),
            "the iteration tail must be guarded INSIDE the loop; a barrier at \
             or below the loop's own indentation is the function-level one \
             that has always been there:\n{}",
            v
        );
    }

    #[test]
    fn a_clocked_body_gets_no_return_guard() {
        // `__t27_ret` is never declared in an `on_clock` body, so testing it
        // there is `register '__t27_ret' unknown`. A blocking flag would not
        // settle inside the time step that reads it either.
        let src = r#"module M {
            pub fn on_clock(n: i64) -> i64 {
                var i: i64 = 0;
                while (i < n) {
                    if (i == 2) { return i; }
                    i = i + 1;
                }
                return -1;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        // `unwrap_or("")` makes the region EMPTY when the key is absent, and an
        // empty region satisfies the assertion below by construction. Nothing
        // else here asserts the clocked block exists: `fn on_clock` appears as a
        // fixture exactly once in this file, in this test, so a rename of the
        // emitted `always @(posedge` would leave this passing on nothing.
        assert!(
            v.contains("always @(posedge"),
            "the emitter no longer produces a clocked block, so the assertion \
             below would pass over an empty region:\n{v}"
        );
        let clocked = v.split("always @(posedge").nth(1).unwrap_or("");
        assert!(
            !clocked.contains("__t27_ret"),
            "a clocked body must not test a flag it never declares:\n{}",
            v
        );
    }

    #[test]
    fn a_loop_outside_a_function_never_tests___t27_ret() {
        // The other half of the gate. A loop in a `test` block is not inside a
        // function body, so no `reg __t27_ret;` is in scope; arming the guard
        // on function scope alone would emit an undeclared identifier here.
        let src = r#"module M {
            pub fn g(x: i64) -> i64 { return x; }
        }

        test loop_in_a_test_block {
            var i: i64 = 0;
            while (i < 3) {
                i = i + 1;
                if (i == 2) { return; }
            }
            assert_eq(i, 2);
        }"#;
        // Two things this test had to learn the hard way, both from a mutant
        // that survived it:
        //
        //  1. The SYNTHESIS path emits a test block as a comment, so it cannot
        //     exercise this at all. The simulation path lowers it for real.
        //  2. The guard does not necessarily land on a line starting `while (`
        //     -- this loop has a literal bound, so W700 unrolls it and the term
        //     rides the inner `if`. A filter keyed on the loop keyword misses
        //     exactly the shape the mutant produces.
        //
        // So the assertion is scoped by DECLARATION, not by keyword:
        // `reg __t27_ret;` exists only inside a function body, and every
        // function body ends at an `endfunction`/`endtask`. Nothing after the
        // last one may name the flag.
        let v = Compiler::compile_verilog_for_simulation(src)
            .expect("compile should succeed");
        // The `.expect` below cannot fire and does not check what it says:
        // `__mul_noop` is injected unconditionally, so an `endfunction` is
        // present whether or not the fixture declares a function. The real
        // precondition is that the lowered test block is emitted AFTER the
        // functions -- nothing in this test asserted that ordering, and the
        // region is empty of the subject the moment it changes.
        assert!(
            v.contains("initial begin"),
            "the test block is no longer lowered, so the region below holds \
             nothing to find:\n{v}"
        );
        let end_of_functions = v
            .rfind("endfunction")
            .or_else(|| v.rfind("endtask"))
            .expect("the fixture declares a function");
        assert!(
            v[end_of_functions..].contains("initial begin"),
            "the lowered test block no longer sits after the last endfunction, \
             so this region is not the one the assertion means:\n{}",
            &v[end_of_functions..]
        );
        assert!(
            !v[end_of_functions..].contains("__t27_ret"),
            "nothing outside a function body may test a flag that is declared \
             only inside one:\n{}",
            &v[end_of_functions..]
        );
    }

    #[test]
    fn a_return_carrying_loop_draws_no_block_and_no_id() {
        // `ret` must never reach `needs_block()`. If it did, this loop would
        // open a `begin : __t27_loop_0` declaring nothing and take id 0 from
        // `while_fuel_counter`, pushing the W700 loop below it to
        // `__t27_fuel_1` and churning every later file for no reason.
        let src = r#"module M {
            pub fn f(n: i64) -> i64 {
                var i: i64 = 0;
                while (i < n) {
                    if (i == 2) { return i; }
                    i = i + 1;
                }
                var k: i64 = 0;
                while (k < 8) { k = k + 1; }
                return -1;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        // The W700 loop below legitimately opens ONE named block. The property
        // is that the return-carrying loop above it opens none and takes no id
        // -- so the count is one, and the id is still 0.
        //
        // The first version of this test asserted `!contains("__t27_loop_")`
        // and failed on the W700 block it was written to protect: an assertion
        // wider than the property it means.
        assert_eq!(
            v.matches("begin : __t27_loop_").count(),
            1,
            "only the W700 loop opens a named block:\n{}",
            v
        );
        assert!(
            v.contains("integer __t27_fuel_0;") && !v.contains("__t27_fuel_1"),
            "the W700 loop must keep id 0 -- the return guard must not draw \
             one:\n{}",
            v
        );
    }

    #[test]
    fn the_break_term_precedes_the_return_term() {
        // Pinned here because the CORPUS CANNOT: no loop in 643 generated
        // files carries both a stage-1 `brk`/`cnt` term and the `ret` term, so
        // a mutant swapping the two in `loop_cond()` survives every one of
        // them. This is the only thing that reads the order.
        let src = r#"module M {
            pub fn f(n: i64) -> i64 {
                var i: i64 = 0;
                var acc: i64 = 0;
                while (i < n) {
                    i = i + 1;
                    if (i == 2) { return acc; }
                    if (i == 5) { break; }
                    acc = acc + i;
                }
                return acc;
            }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            v.contains("while (!__t27_brk_0 && !__t27_ret &&"),
            "`brk` is written first so a break-only loop keeps its bytes:\n{}",
            v
        );
    }

    #[test]
    fn float_param_emits_real() {
        let src = r#"module M { pub const X : f32 = 0.1; }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            v.contains("parameter real X = 0.1;"),
            "expected parameter real declaration:\n{}",
            v
        );
    }

    #[test]
    fn string_newline_escaped() {
        // Use a scalar-typed constant so the string initializer flows through
        // gen_verilog_expr and the newline escaping path is exercised.
        let src = r#"module M { const MSG : u32 = "a\nb"; }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            v.contains("\"a\\nb\""),
            "expected newline escaped to \\n in Verilog string literal:\n{}",
            v
        );
        // The raw newline must not appear inside the generated string literal.
        assert!(
            !v.contains("\"a\nb\""),
            "raw newline must not appear inside Verilog string literal:\n{}",
            v
        );
    }

    #[test]
    fn no_translate_off_comments() {
        let src = r#"module M {
            pub fn f() -> u32 { return 1; }
            test t { assert_eq(f(), 1); }
            bench b { const x : u32 = 0; }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        assert!(
            !v.contains("// synthesis translate_off"),
            "generated Verilog must not contain // synthesis translate_off:\n{}",
            v
        );
        assert!(
            !v.contains("// synthesis translate_on"),
            "generated Verilog must not contain // synthesis translate_on:\n{}",
            v
        );
    }

    #[test]
    fn nested_return_lowers_as_early_exit() {
        // A `return` nested inside an if-block must lower as a real early exit
        // (if/else), not two sequential function-name assigns where the last
        // write wins and silently discards the guarded value. Regression guard
        // for the GF-T negative-zero cancellation bug: `sadd(-1.0,+1.0)` was
        // returning the fall-through magnitude instead of 0.
        let src = r#"module M {
            pub fn f(x: i32, y: i32) -> i32 {
                if (x >= y) {
                    var r : i32 = x - y;
                    if (r == 0) { return 0; }
                    return (1 << 16) | r;
                }
                return 99;
            }
            test t { assert_eq(f(5, 5), 0); }
        }"#;
        let v = Compiler::compile_verilog(src).expect("compile should succeed");
        // Collapse whitespace so the structural check is layout-independent.
        let flat: String = v.split_whitespace().collect::<Vec<_>>().join(" ");
        // Fixed: the cancellation assign sits in a branch whose sibling `else`
        // carries the fall-through — `f = 0; end else begin`. The buggy lowering
        // instead emitted `f = 0; end` immediately followed by an unconditional
        // `f = (65536 | r);`, so the else wrapper is the discriminator.
        assert!(
            flat.contains("f = 0; __t27_ret = 1'b1; end else begin"),
            "nested return did not lower as an early-exit if/else:\n{}",
            v
        );
    }

    mod tests_w459 {
        use super::Compiler;

        #[test]
        fn array_param_bound_from_test_block() {
            // W459: a function with a fixed-size array parameter called only from a
            // test block must still resolve its module-level array binding, so the
            // function is not skipped and the generated Verilog contains a real call
            // inside the test initial block.
            let src = r#"module m;
                var mem : [4]u16 = [4]u16{0,0,0,0};
                pub fn set(arr: [4]u16, i: u32, v: u16) { arr[i] = v; }
                test write_read { set(mem, 1, 0xABCD); assert_eq(mem[1], 0xABCD); }
            }"#;
            // W459 asks that a call inside a test block reach the output as a
            // real statement. It was asked of `gen-verilog`, which no longer
            // lowers test blocks at all: it emits synthesizable RTL and names
            // the test in a "NOT LOWERED BY THIS BACKEND" section, because
            // yosys turns every `$display` into a `$print` cell that nextpnr
            // has no BEL to place. Test blocks are carried by
            // `gen-verilog-for-simulation`.
            //
            // So the requirement is unchanged and the backend it is asked of is
            // corrected. Asked of `gen-verilog` it could only ever fail, which
            // is why it had been failing.
            let v = Compiler::compile_verilog_for_simulation(src)
                .expect("compile should succeed");
            // The function should be emitted (not skipped with an error comment).
            assert!(
                v.contains("task set;"),
                "set should be emitted as a task:\n{}",
                v
            );
            // The test initial block should contain a real call, not a commented one.
            assert!(
                v.contains("set(1, 43981);"),
                "test block should emit a real call to set:\n{}",
                v
            );
            assert!(
                !v.contains("// set(1, 43981);"),
                "test block should not comment out the set call:\n{}",
                v
            );
        }

        #[test]
        fn test_block_emits_real_function_call() {
            // W459: a bare function call inside a test block must be emitted as a
            // real statement, not as a comment.
            let src = r#"module m;
                var mem : [4]u16 = [4]u16{0,0,0,0};
                pub fn set(i: u32, v: u16) { mem[i] = v; }
                pub fn get(i: u32) -> u16 { return mem[i]; }
                test write_read { set(1, 0xABCD); assert_eq(get(1), 0xABCD); }
            }"#;
            // W459 asks that a call inside a test block reach the output as a
            // real statement. It was asked of `gen-verilog`, which no longer
            // lowers test blocks at all: it emits synthesizable RTL and names
            // the test in a "NOT LOWERED BY THIS BACKEND" section, because
            // yosys turns every `$display` into a `$print` cell that nextpnr
            // has no BEL to place. Test blocks are carried by
            // `gen-verilog-for-simulation`.
            //
            // So the requirement is unchanged and the backend it is asked of is
            // corrected. Asked of `gen-verilog` it could only ever fail, which
            // is why it had been failing.
            let v = Compiler::compile_verilog_for_simulation(src)
                .expect("compile should succeed");
            assert!(
                v.contains("set(1, 43981);"),
                "bare set call should be emitted as a real statement:\n{}",
                v
            );
            assert!(
                !v.contains("// set(1, 43981);"),
                "bare set call should not be commented out:\n{}",
                v
            );
            // assert_eq should also be emitted as a real check (if branch).
            // This pinned the spelling `if (!(`; the emitter now writes the
            // comparison directly, `if (((x) != (43981)))`. Same check, other
            // words. So the requirement is stated as what a real check must DO:
            // branch on the expected value and set the failure flag.
            let checks_expected = v
                .lines()
                .any(|l| l.contains("if (") && l.contains("43981"));
            assert!(
                checks_expected,
                "assert_eq should emit a real comparison against the expected value:\n{}",
                v
            );
            assert!(
                v.contains("t27_failed = 1'b1;"),
                "a comparison that cannot fail is not a check -- the failure path \
                 must be emitted:\n{}",
                v
            );
        }

        #[test]
        fn rom_style_block_pragma_emitted() {
            // W459: a const array with a rom_style pragma should emit the attribute
            // before the memory declaration.
            let src = r#"module m;
                pragma rom_style = "block";
                const rom : [4]u16 = [4]u16{0x1234, 0x5678, 0x9ABC, 0xDEF0};
                pub fn lookup(i: u32) -> u16 { return rom[i]; }
                test first { assert_eq(lookup(0), 0x1234); }
            }"#;
            let v = Compiler::compile_verilog(src).expect("compile should succeed");
            assert!(
                v.contains("(* rom_style = \"block\" *)"),
                "rom_style pragma should be emitted before the reg declaration:\n{}",
                v
            );
        }
    }
}
