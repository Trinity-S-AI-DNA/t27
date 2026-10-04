// Unit tests of the compiler core: HIR types, emitters, simulator and SoC models.
// This file is not a module: mod.rs pulls it in with `include!`, so every
// test module below keeps its `compiler::tests_*` path (test filters and
// scripts/ci/test-baseline.txt name tests by that path).

#[cfg(test)]
mod tests_hw_types {
    use super::*;

    #[test]
    fn test_bits_width() {
        assert_eq!(HwType::Bits(8).hw_width(), 8);
        assert_eq!(HwType::Bits(32).hw_width(), 32);
        assert_eq!(HwType::Bits(0).hw_width(), 0);
    }

    #[test]
    fn test_uint_width() {
        assert_eq!(HwType::UInt(8).hw_width(), 8);
        assert_eq!(HwType::UInt(1).hw_width(), 1);
        assert_eq!(HwType::UInt(64).hw_width(), 64);
    }

    #[test]
    fn test_sint_width() {
        assert_eq!(HwType::SInt(8).hw_width(), 8);
        assert_eq!(HwType::SInt(32).hw_width(), 32);
    }

    #[test]
    fn test_bool_width() {
        assert_eq!(HwType::Bool.hw_width(), 1);
    }

    #[test]
    fn test_clock_width() {
        assert_eq!(HwType::Clock.hw_width(), 1);
    }

    #[test]
    fn test_reset_width() {
        assert_eq!(
            HwType::Reset(HwResetKind::Async, HwResetPolarity::ActiveLow).hw_width(),
            1
        );
        assert_eq!(
            HwType::Reset(HwResetKind::Sync, HwResetPolarity::ActiveHigh).hw_width(),
            1
        );
    }

    #[test]
    fn test_vector_width() {
        let v = HwType::Vector(Box::new(HwType::UInt(8)), 4);
        assert_eq!(v.hw_width(), 32);
    }

    #[test]
    fn test_nested_vector_width() {
        let inner = HwType::Vector(Box::new(HwType::UInt(4)), 2);
        let outer = HwType::Vector(Box::new(inner), 3);
        assert_eq!(outer.hw_width(), 24);
    }

    #[test]
    fn test_bundle_width() {
        let bundle = HwType::Bundle(vec![
            ("a".into(), HwType::UInt(8)),
            ("b".into(), HwType::UInt(16)),
            ("c".into(), HwType::Bool),
        ]);
        assert_eq!(bundle.hw_width(), 25);
    }

    #[test]
    fn test_enum_width() {
        let e2 = HwType::Enum(vec![("A".into(), "".into()), ("B".into(), "".into())]);
        assert_eq!(e2.hw_width(), 1);

        let e5 = HwType::Enum(vec![
            ("A".into(), "".into()),
            ("B".into(), "".into()),
            ("C".into(), "".into()),
            ("D".into(), "".into()),
            ("E".into(), "".into()),
        ]);
        assert_eq!(e5.hw_width(), 3);
    }

    #[test]
    fn test_gf16_width() {
        assert_eq!(HwType::GF16.hw_width(), 16);
    }

    #[test]
    fn test_signedness() {
        assert!(HwType::SInt(32).is_signed());
        assert!(!HwType::UInt(32).is_signed());
        assert!(!HwType::Bool.is_signed());
        assert!(!HwType::Clock.is_signed());
    }

    #[test]
    fn test_clock_like() {
        assert!(HwType::Clock.is_clock_like());
        assert!(!HwType::Bool.is_clock_like());
        assert!(!HwType::UInt(1).is_clock_like());
    }

    #[test]
    fn test_reset_like() {
        assert!(HwType::Reset(HwResetKind::Async, HwResetPolarity::ActiveLow).is_reset_like());
        assert!(!HwType::Bool.is_reset_like());
    }

    #[test]
    fn test_verilog_range() {
        assert_eq!(HwType::Bool.verilog_range(), "");
        assert_eq!(HwType::UInt(8).verilog_range(), "[7:0]");
        assert_eq!(HwType::UInt(32).verilog_range(), "[31:0]");
        assert_eq!(HwType::GF16.verilog_range(), "[15:0]");
    }
}

#[cfg(test)]
mod tests_hir_module {
    use super::*;

    #[test]
    fn test_empty_module_name_fails() {
        let m = HirModule::new("");
        let errors = m.validate();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("empty"));
    }

    #[test]
    fn test_duplicate_port_names_fails() {
        let m = HirModule {
            name: "dup".into(),
            ports: vec![
                HirPort {
                    name: "a".into(),
                    dir: HwPortDir::Input,
                    ty: HwType::Bool,
                },
                HirPort {
                    name: "a".into(),
                    dir: HwPortDir::Output,
                    ty: HwType::Bool,
                },
            ],
            signals: vec![],
            assigns: vec![],
            always_blocks: vec![],
            instances: vec![],
            memories: vec![],
            clock_domains: vec![],
            clock_crossings: vec![],
            fifos: vec![],
            bus_ports: vec![],
            apb_bridges: vec![],
            gf16_accels: vec![],
            formal_asserts: vec![],
            formal_covers: vec![],
            formal_assumes: vec![],
            formal_config: None,
            ternary_cores: vec![],
        };
        let errors = m.validate();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("duplicate port"));
    }

    #[test]
    fn test_duplicate_signal_names_fails() {
        let m = HirModule {
            name: "dup_sig".into(),
            ports: vec![],
            signals: vec![
                HirSignal {
                    name: "counter".into(),
                    kind: HwSignalKind::Reg,
                    ty: HwType::UInt(8),
                    reset_value: "0".into(),
                },
                HirSignal {
                    name: "counter".into(),
                    kind: HwSignalKind::Wire,
                    ty: HwType::UInt(16),
                    reset_value: "".into(),
                },
            ],
            assigns: vec![],
            always_blocks: vec![],
            instances: vec![],
            memories: vec![],
            clock_domains: vec![],
            clock_crossings: vec![],
            fifos: vec![],
            bus_ports: vec![],
            apb_bridges: vec![],
            gf16_accels: vec![],
            formal_asserts: vec![],
            formal_covers: vec![],
            formal_assumes: vec![],
            formal_config: None,
            ternary_cores: vec![],
        };
        let errors = m.validate();
        assert_eq!(errors.len(), 1);
        assert!(errors[0].contains("duplicate signal"));
    }

    #[test]
    fn test_multiple_duplicates() {
        let m = HirModule {
            name: "".into(),
            ports: vec![
                HirPort {
                    name: "a".into(),
                    dir: HwPortDir::Input,
                    ty: HwType::Bool,
                },
                HirPort {
                    name: "a".into(),
                    dir: HwPortDir::Output,
                    ty: HwType::Bool,
                },
            ],
            signals: vec![
                HirSignal {
                    name: "x".into(),
                    kind: HwSignalKind::Reg,
                    ty: HwType::Bool,
                    reset_value: "".into(),
                },
                HirSignal {
                    name: "x".into(),
                    kind: HwSignalKind::Wire,
                    ty: HwType::Bool,
                    reset_value: "".into(),
                },
            ],
            assigns: vec![],
            always_blocks: vec![],
            instances: vec![],
            memories: vec![],
            clock_domains: vec![],
            clock_crossings: vec![],
            fifos: vec![],
            bus_ports: vec![],
            apb_bridges: vec![],
            gf16_accels: vec![],
            formal_asserts: vec![],
            formal_covers: vec![],
            formal_assumes: vec![],
            formal_config: None,
            ternary_cores: vec![],
        };
        let errors = m.validate();
        assert_eq!(errors.len(), 3);
    }

    #[test]
    fn test_module_new_fields() {
        let m = HirModule::new("my_module");
        assert_eq!(m.name, "my_module");
        assert!(m.ports.is_empty());
        assert!(m.signals.is_empty());
        assert!(m.assigns.is_empty());
        assert!(m.always_blocks.is_empty());
        assert!(m.instances.is_empty());
    }
}

#[cfg(test)]
mod tests_packed_struct_decl {
    use super::*;

    /// `pub const X = packed struct { ... };` must reach the backends as a
    /// StructDecl, exactly like the bare `struct` form.
    ///
    /// Before this was handled, `packed` (an Ident -- there is no KwPacked in
    /// this lexer) fell through to the generic expression path, the whole
    /// declaration became a ConstDecl, and the Verilog backend rendered its
    /// initializer as a scalar parameter:
    ///
    ///     parameter [31:0] Greeting = packed;
    ///
    /// `packed` is not a value. No spec in this repository declares one today,
    /// which is why nothing caught it -- but the corpus snapshot the website
    /// vendors does, in `specs/demos/hello_world.t27`, the spec the Spec
    /// Explorer opens on and describes as showing "every part of the language".
    /// So this test is the only thing standing between the construct and a
    /// silent regression.
    #[test]
    fn packed_struct_const_parses_as_a_struct_declaration() {
        let src = "module m;\npub const Greeting = packed struct {\n    length: u8,\n    trit: i8,\n};\n";
        let lex = Lexer::new(src);
        let mut parser = Parser::new(lex);
        let root = parser.parse().expect("packed struct should parse");

        let greeting = root
            .children
            .iter()
            .find(|d| d.name == "Greeting")
            .expect("Greeting declaration should be present");

        assert_eq!(
            greeting.kind,
            NodeKind::StructDecl,
            "packed struct must be a StructDecl, not a ConstDecl whose value is the token `packed`"
        );
        assert_eq!(greeting.children.len(), 2, "both fields should be parsed");
    }

    /// The bare form must keep working — this test exists so a future edit to
    /// the packed branch cannot quietly shadow the one beneath it.
    #[test]
    fn plain_struct_const_still_parses_as_a_struct_declaration() {
        let src = "module m;\npub const Plain = struct {\n    a: u8,\n};\n";
        let lex = Lexer::new(src);
        let mut parser = Parser::new(lex);
        let root = parser.parse().expect("plain struct should parse");
        let plain = root
            .children
            .iter()
            .find(|d| d.name == "Plain")
            .expect("Plain declaration should be present");
        assert_eq!(plain.kind, NodeKind::StructDecl);
    }
}

#[cfg(test)]
mod tests_ast_to_hir {
    use super::*;

    fn parse_single(code: &str) -> Node {
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        parser.parse().expect("parse should succeed")
    }

    fn dump_node(n: &Node, depth: usize) {
        eprintln!(
            "{}kind={:?} name='{}' mutable={} type='{}' ret_type='{}' children={}",
            "  ".repeat(depth),
            n.kind,
            n.name,
            n.extra_mutable,
            n.extra_type,
            n.extra_return_type,
            n.children.len()
        );
    }

    #[test]
    fn test_convert_empty_module() {
        let root = parse_single("module Empty { }");
        eprintln!(
            "ROOT: kind={:?} name='{}' children={}",
            root.kind,
            root.name,
            root.children.len()
        );
        for (i, c) in root.children.iter().enumerate() {
            eprintln!("  child[{}]: kind={:?} name='{}'", i, c.kind, c.name);
        }
        let hir = AstToHir::convert(&root).unwrap();
        assert_eq!(hir.name, "Empty");
        assert!(hir.ports.is_empty());
        assert!(hir.signals.is_empty());
    }

    #[test]
    fn test_convert_const_decl() {
        let code = "module M { pub const X : u32 = 42; }";
        let module = &parse_single(code);
        let hir = AstToHir::convert(module).unwrap();
        assert_eq!(hir.signals.len(), 1);
        assert_eq!(hir.signals[0].name, "X");
        assert_eq!(hir.signals[0].kind, HwSignalKind::Wire);
        assert_eq!(hir.signals[0].ty, HwType::UInt(32));
    }

    #[test]
    fn test_convert_var_is_reg() {
        let root = parse_single("module M { var counter : u16 = 0; }");
        let hir = AstToHir::convert(&root).unwrap();
        assert_eq!(hir.signals.len(), 1);
        assert_eq!(hir.signals[0].name, "counter");
        assert_eq!(hir.signals[0].kind, HwSignalKind::Reg);
        assert_eq!(hir.signals[0].ty, HwType::UInt(16));
    }

    #[test]
    fn test_convert_struct_to_bundle() {
        let code = "module M { pub struct Pair { lo : u8, hi : u8, } }";
        let module = &parse_single(code);
        let hir = AstToHir::convert(module).unwrap();
        assert_eq!(hir.signals.len(), 1);
        assert_eq!(hir.signals[0].name, "Pair");
        match &hir.signals[0].ty {
            HwType::Bundle(fields) => {
                assert_eq!(fields.len(), 2);
                assert_eq!(fields[0].0, "lo");
                assert_eq!(fields[1].0, "hi");
            }
            other => panic!("Expected Bundle, got {:?}", other),
        }
    }

    #[test]
    fn test_convert_fn_to_ports() {
        let code = "module M { pub fn add(a: u8, b: u8) -> u8 { return a; } }";
        let module = &parse_single(code);
        let hir = AstToHir::convert(module).unwrap();
        let port_names: Vec<&str> = hir.ports.iter().map(|p| p.name.as_str()).collect();
        assert!(port_names.contains(&"add_result"));
        assert!(port_names.contains(&"a"));
        assert!(port_names.contains(&"b"));
    }

    #[test]
    fn test_type_mapping() {
        assert_eq!(AstToHir::t27_type_to_hw("bool"), HwType::Bool);
        assert_eq!(AstToHir::t27_type_to_hw("u8"), HwType::UInt(8));
        assert_eq!(AstToHir::t27_type_to_hw("u16"), HwType::UInt(16));
        assert_eq!(AstToHir::t27_type_to_hw("u32"), HwType::UInt(32));
        assert_eq!(AstToHir::t27_type_to_hw("i8"), HwType::SInt(8));
        assert_eq!(AstToHir::t27_type_to_hw("i32"), HwType::SInt(32));
        assert_eq!(AstToHir::t27_type_to_hw("GF16"), HwType::GF16);
    }

    #[test]
    fn test_type_mapping_array() {
        let arr_ty = AstToHir::t27_type_to_hw("[4]u8");
        assert_eq!(arr_ty, HwType::Vector(Box::new(HwType::UInt(8)), 4));
        assert_eq!(arr_ty.hw_width(), 32);
    }

    #[test]
    fn test_convert_enum_decl() {
        let root =
            parse_single("module M { pub const Edge = enum(i8) { posedge = 0, negedge = 1, }; }");
        let hir = AstToHir::convert(&root).unwrap();
        assert_eq!(hir.signals.len(), 1);
        assert_eq!(hir.signals[0].name, "Edge");
        match &hir.signals[0].ty {
            HwType::Enum(variants) => {
                assert_eq!(variants.len(), 2);
                assert_eq!(variants[0].0, "posedge");
                assert_eq!(variants[1].0, "negedge");
            }
            other => panic!("Expected Enum, got {:?}", other),
        }
    }

    #[test]
    fn test_convert_fn_with_assignments() {
        let root =
            parse_single("module M { pub fn blink(led: u8) -> u8 { led = 1; return led; } }");
        let hir = AstToHir::convert(&root).unwrap();
        assert!(hir.assigns.iter().any(|a| a.target.contains("led")));
    }
}

#[cfg(test)]
mod tests_hir_memory {
    use super::*;

    #[test]
    fn test_bram_new() {
        let m = HirMemory::new_bram("test_ram", 1024, 32);
        assert_eq!(m.name, "test_ram");
        assert_eq!(m.depth, 1024);
        assert_eq!(m.data_width, 32);
        assert_eq!(m.addr_width, 10);
        assert_eq!(m.kind, HwMemKind::Bram);
        assert!(m.ports.is_empty());
    }

    #[test]
    fn test_bram_addr_width_small() {
        assert_eq!(HirMemory::new_bram("r", 4, 8).addr_width, 2);
        assert_eq!(HirMemory::new_bram("r", 1, 8).addr_width, 1);
        assert_eq!(HirMemory::new_bram("r", 2, 8).addr_width, 1);
        assert_eq!(HirMemory::new_bram("r", 256, 8).addr_width, 8);
    }

    #[test]
    fn test_bram_add_ports() {
        let mut m = HirMemory::new_bram("ram", 256, 16);
        m.add_read_port("rda");
        m.add_write_port("wra");
        assert_eq!(m.ports.len(), 2);
        assert!(m.has_read());
        assert!(m.has_write());
    }

    #[test]
    fn test_rom_no_write() {
        let mut m = HirMemory::new_rom("rom", 512, 8);
        m.add_read_port("rda");
        assert!(m.has_read());
        assert!(!m.has_write());
        assert_eq!(m.kind, HwMemKind::Rom);
    }

    #[test]
    fn test_total_bits() {
        let m = HirMemory::new_bram("ram", 1024, 32);
        assert_eq!(m.total_bits(), 32768);
    }

    #[test]
    fn test_bram18_count() {
        let m = HirMemory::new_bram("ram", 1024, 18);
        assert_eq!(m.bram18_count(), 1);
        let m2 = HirMemory::new_bram("ram", 4096, 36);
        assert!(m2.bram18_count() >= 8);
    }

    #[test]
    fn test_validate_ok() {
        let mut m = HirMemory::new_bram("ram", 256, 16);
        m.add_read_port("rda");
        assert!(m.validate().is_empty());
    }

    #[test]
    fn test_validate_empty_name() {
        let m = HirMemory::new_bram("", 256, 16);
        assert!(m.validate().iter().any(|e| e.contains("empty")));
    }

    #[test]
    fn test_validate_zero_depth() {
        let m = HirMemory::new_bram("ram", 0, 16);
        assert!(m.validate().iter().any(|e| e.contains("zero depth")));
    }

    #[test]
    fn test_validate_rom_with_write() {
        let mut m = HirMemory::new_rom("rom", 256, 16);
        m.add_write_port("wra");
        assert!(m.validate().iter().any(|e| e.contains("cannot have write")));
    }

    #[test]
    fn test_memory_verilog_emission() {
        let mut mem = HirMemory::new_bram("sram", 256, 16);
        mem.add_read_port("rda");
        mem.add_write_port("wra");
        let hir = HirModule {
            name: "MemTest".into(),
            ports: vec![],
            signals: vec![],
            assigns: vec![],
            always_blocks: vec![],
            instances: vec![],
            memories: vec![mem],
            clock_domains: vec![],
            clock_crossings: vec![],
            fifos: vec![],
            bus_ports: vec![],
            apb_bridges: vec![],
            gf16_accels: vec![],
            formal_asserts: vec![],
            formal_covers: vec![],
            formal_assumes: vec![],
            formal_config: None,
            ternary_cores: vec![],
        };
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("BRAM sram"));
        assert!(verilog.contains("reg [15:0] sram [0:255]"));
        assert!(verilog.contains("rda_addr"));
        assert!(verilog.contains("wra_addr"));
        assert!(verilog.contains("posedge clk"));
    }
}

#[cfg(test)]
mod tests_hir_fifo {
    use super::*;

    #[test]
    fn test_fifo_sync_new() {
        let f = HirFifo::new_sync("tx_fifo", 16, 8);
        assert_eq!(f.name, "tx_fifo");
        assert_eq!(f.depth, 16);
        assert_eq!(f.data_width, 8);
        assert_eq!(f.kind, HwFifoKind::Sync);
        assert_eq!(f.addr_width(), 4);
    }

    #[test]
    fn test_fifo_async_new() {
        let f = HirFifo::new_async("cross", 32, 16);
        assert_eq!(f.kind, HwFifoKind::Async);
        assert_eq!(f.addr_width(), 5);
    }

    #[test]
    fn test_fifo_total_bits() {
        let f = HirFifo::new_sync("f", 16, 32);
        assert_eq!(f.total_bits(), 512);
    }

    #[test]
    fn test_fifo_verilog_emission() {
        let mut hir = HirModule::new("FifoTest");
        hir.fifos.push(HirFifo::new_sync("tx_fifo", 16, 8));
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let v = emitter.into_string();
        assert!(v.contains("SYNC_FIFO tx_fifo"));
        assert!(v.contains("tx_fifo_mem"));
        assert!(v.contains("tx_fifo_empty"));
        assert!(v.contains("tx_fifo_full"));
        assert!(v.contains("tx_fifo_dout"));
        assert!(v.contains("tx_fifo_din"));
        assert!(v.contains("tx_fifo_wen"));
        assert!(v.contains("tx_fifo_ren"));
        assert!(v.contains("posedge clk"));
    }
}

#[cfg(test)]
mod tests_hir_clock_domain {
    use super::*;

    #[test]
    fn test_domain_new() {
        let d = HirClockDomain::new("sys", "sys_clk", 12_000_000);
        assert_eq!(d.name, "sys");
        assert_eq!(d.freq_hz, 12_000_000);
        assert_eq!(d.source_name, "sys_clk");
    }

    #[test]
    fn test_period_12mhz() {
        let d = HirClockDomain::new("sys", "clk", 12_000_000);
        assert_eq!(d.period_ns(), 83);
    }

    #[test]
    fn test_period_100mhz() {
        let d = HirClockDomain::new("fast", "pll", 100_000_000);
        assert_eq!(d.period_ns(), 10);
    }

    #[test]
    fn test_half_period() {
        let d = HirClockDomain::new("sys", "clk", 12_000_000);
        assert_eq!(d.half_period_ns(), 41);
    }

    #[test]
    fn test_period_zero_freq() {
        let d = HirClockDomain::new("zero", "clk", 0);
        assert_eq!(d.period_ns(), 0);
    }

    #[test]
    fn test_clock_crossing() {
        let c = HirClockCrossing {
            src_domain: "sys".into(),
            dst_domain: "fast".into(),
            strategy: HwCrossStrategy::TwoFlop,
            data_width: 32,
        };
        assert_eq!(c.src_domain, "sys");
        assert_eq!(c.data_width, 32);
        assert_eq!(c.strategy, HwCrossStrategy::TwoFlop);
    }
}

#[cfg(test)]
mod tests_hir_optimizer {
    use super::*;

    #[test]
    fn test_dead_signal_elimination() {
        let mut hir = HirModule::new("opt_test");
        hir.signals.push(HirSignal {
            name: "used_sig".into(),
            kind: HwSignalKind::Wire,
            ty: HwType::UInt(8),
            reset_value: "42".into(),
        });
        hir.signals.push(HirSignal {
            name: "unused_sig".into(),
            kind: HwSignalKind::Wire,
            ty: HwType::UInt(8),
            reset_value: "0".into(),
        });
        hir.assigns.push(HirAssign {
            target: "led".into(),
            value: "used_sig".into(),
        });
        let mut opt = HirOptimizer::new();
        opt.optimize(&mut hir);
        assert!(!hir.signals.iter().any(|s| s.name == "unused_sig"));
        assert!(opt.stats().0 >= 1);
        let led_assign = hir.assigns.iter().find(|a| a.target == "led").unwrap();
        assert_eq!(led_assign.value, "42");
    }

    #[test]
    fn test_reg_not_eliminated() {
        let mut hir = HirModule::new("reg_test");
        hir.signals.push(HirSignal {
            name: "unused_reg".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(16),
            reset_value: "0".into(),
        });
        let mut opt = HirOptimizer::new();
        opt.optimize(&mut hir);
        assert!(hir.signals.iter().any(|s| s.name == "unused_reg"));
    }

    #[test]
    fn test_constant_folding() {
        let mut hir = HirModule::new("fold_test");
        hir.signals.push(HirSignal {
            name: "CONST_VAL".into(),
            kind: HwSignalKind::Wire,
            ty: HwType::UInt(8),
            reset_value: "42".into(),
        });
        hir.assigns.push(HirAssign {
            target: "led".into(),
            value: "CONST_VAL".into(),
        });
        let mut opt = HirOptimizer::new();
        opt.optimize(&mut hir);
        let folded_assign = hir.assigns.iter().find(|a| a.target == "led").unwrap();
        assert_eq!(folded_assign.value, "42");
        let (_, _, folded, _) = opt.stats();
        assert_eq!(folded, 1);
    }

    #[test]
    fn test_no_optimization_needed() {
        let mut hir = HirModule::new("clean");
        hir.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        let mut opt = HirOptimizer::new();
        opt.optimize(&mut hir);
        let (r, a, f, _) = opt.stats();
        assert_eq!(r, 0);
        assert_eq!(a, 0);
        assert_eq!(f, 0);
    }

    #[test]
    fn test_merge_chained_assigns() {
        let mut hir = HirModule::new("merge_test");
        hir.assigns.push(HirAssign {
            target: "a".into(),
            value: "b + 1".into(),
        });
        hir.assigns.push(HirAssign {
            target: "c".into(),
            value: "a".into(),
        });
        let mut opt = HirOptimizer::new();
        opt.optimize(&mut hir);
        let c_assign = hir.assigns.iter().find(|a| a.target == "c").unwrap();
        assert_eq!(c_assign.value, "b + 1");
    }

    #[test]
    fn test_multipass_converges() {
        let mut hir = HirModule::new("multipass");
        hir.signals.push(HirSignal {
            name: "A".into(),
            kind: HwSignalKind::Wire,
            ty: HwType::UInt(8),
            reset_value: "5".into(),
        });
        hir.signals.push(HirSignal {
            name: "B".into(),
            kind: HwSignalKind::Wire,
            ty: HwType::UInt(8),
            reset_value: "0".into(),
        });
        hir.assigns.push(HirAssign {
            target: "B".into(),
            value: "A".into(),
        });
        hir.assigns.push(HirAssign {
            target: "out".into(),
            value: "B".into(),
        });
        let mut opt = HirOptimizer::new();
        opt.optimize(&mut hir);
        let out_assign = hir.assigns.iter().find(|a| a.target == "out").unwrap();
        assert_eq!(out_assign.value, "5");
        assert!(opt.pass_count <= 10);
    }

    #[test]
    fn test_resource_estimate() {
        let mut hir = HirModule::new("res_test");
        hir.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        hir.ports.push(HirPort {
            name: "data_in".into(),
            dir: HwPortDir::Input,
            ty: HwType::UInt(8),
        });
        hir.ports.push(HirPort {
            name: "data_out".into(),
            dir: HwPortDir::Output,
            ty: HwType::UInt(8),
        });
        hir.signals.push(HirSignal {
            name: "counter".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: "0".into(),
        });
        hir.assigns.push(HirAssign {
            target: "data_out".into(),
            value: "counter[7:0]".into(),
        });
        let mut mem = HirMemory::new_bram("ram", 512, 32);
        mem.add_read_port("rd");
        hir.memories.push(mem);
        let opt = HirOptimizer::new();
        let res = opt.resource_estimate(&hir);
        assert!(res.ffs > 0);
        assert!(res.bram18 > 0);
        assert!(res.io_pins >= 3);
    }
}

#[cfg(test)]
mod tests_hir_verilog_emitter {
    use super::*;

    #[test]
    fn test_emit_empty_module() {
        let hir = HirModule::new("EmptyMod");
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("module EmptyMod"));
        assert!(verilog.contains("endmodule"));
        assert!(verilog.contains("input  wire        clk"));
        assert!(verilog.contains("input  wire        rst_n"));
    }

    #[test]
    fn test_emit_module_with_ports() {
        let hir = HirModule {
            name: "LedBlinker".into(),
            ports: vec![
                HirPort {
                    name: "clk".into(),
                    dir: HwPortDir::Input,
                    ty: HwType::Clock,
                },
                HirPort {
                    name: "led".into(),
                    dir: HwPortDir::Output,
                    ty: HwType::UInt(4),
                },
            ],
            signals: vec![],
            assigns: vec![],
            always_blocks: vec![],
            instances: vec![],
            memories: vec![],
            clock_domains: vec![],
            clock_crossings: vec![],
            fifos: vec![],
            bus_ports: vec![],
            apb_bridges: vec![],
            gf16_accels: vec![],
            formal_asserts: vec![],
            formal_covers: vec![],
            formal_assumes: vec![],
            formal_config: None,
            ternary_cores: vec![],
        };
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("module LedBlinker"));
        assert!(verilog.contains("clk"));
        assert!(verilog.contains("output wire [3:0] led"));
    }

    #[test]
    fn test_emit_module_with_signals_and_assigns() {
        let hir = HirModule {
            name: "AssignTest".into(),
            ports: vec![
                HirPort {
                    name: "clk".into(),
                    dir: HwPortDir::Input,
                    ty: HwType::Clock,
                },
                HirPort {
                    name: "rst_n".into(),
                    dir: HwPortDir::Input,
                    ty: HwType::Reset(HwResetKind::Async, HwResetPolarity::ActiveLow),
                },
            ],
            signals: vec![
                HirSignal {
                    name: "counter".into(),
                    kind: HwSignalKind::Reg,
                    ty: HwType::UInt(16),
                    reset_value: "0".into(),
                },
                HirSignal {
                    name: "led_wire".into(),
                    kind: HwSignalKind::Wire,
                    ty: HwType::Bool,
                    reset_value: "".into(),
                },
            ],
            assigns: vec![HirAssign {
                target: "led_wire".into(),
                value: "counter[7]".into(),
            }],
            always_blocks: vec![],
            instances: vec![],
            memories: vec![],
            clock_domains: vec![],
            clock_crossings: vec![],
            fifos: vec![],
            bus_ports: vec![],
            apb_bridges: vec![],
            gf16_accels: vec![],
            formal_asserts: vec![],
            formal_covers: vec![],
            formal_assumes: vec![],
            formal_config: None,
            ternary_cores: vec![],
        };
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("reg  [15:0] counter"));
        assert!(verilog.contains("wire led_wire"));
        assert!(verilog.contains("assign led_wire = counter[7]"));
    }

    #[test]
    fn test_emit_signed_port() {
        let hir = HirModule {
            name: "SignedTest".into(),
            ports: vec![HirPort {
                name: "data_in".into(),
                dir: HwPortDir::Input,
                ty: HwType::SInt(8),
            }],
            signals: vec![],
            assigns: vec![],
            always_blocks: vec![],
            instances: vec![],
            memories: vec![],
            clock_domains: vec![],
            clock_crossings: vec![],
            fifos: vec![],
            bus_ports: vec![],
            apb_bridges: vec![],
            gf16_accels: vec![],
            formal_asserts: vec![],
            formal_covers: vec![],
            formal_assumes: vec![],
            formal_config: None,
            ternary_cores: vec![],
        };
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("signed"));
        assert!(verilog.contains("[7:0]"));
        assert!(verilog.contains("data_in"));
    }

    #[test]
    fn test_emit_always_block_posedge() {
        let hir = HirModule {
            name: "Counter".into(),
            ports: vec![
                HirPort {
                    name: "clk".into(),
                    dir: HwPortDir::Input,
                    ty: HwType::Clock,
                },
                HirPort {
                    name: "rst_n".into(),
                    dir: HwPortDir::Input,
                    ty: HwType::Reset(HwResetKind::Async, HwResetPolarity::ActiveLow),
                },
            ],
            signals: vec![],
            assigns: vec![],
            always_blocks: vec![HirAlwaysBlock {
                edge: HwEdge::Posedge,
                clock_name: "clk".into(),
                reset_name: "rst_n".into(),
                body: vec![HirAlwaysStmt {
                    kind: HirAlwaysStmtKind::NonBlockingAssign,
                    target: "counter".into(),
                    value: "counter + 1".into(),
                    condition: String::new(),
                    body: vec![],
                }],
            }],
            instances: vec![],
            memories: vec![],
            clock_domains: vec![],
            clock_crossings: vec![],
            fifos: vec![],
            bus_ports: vec![],
            apb_bridges: vec![],
            gf16_accels: vec![],
            formal_asserts: vec![],
            formal_covers: vec![],
            formal_assumes: vec![],
            formal_config: None,
            ternary_cores: vec![],
        };
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("always @(posedge clk)"));
        assert!(verilog.contains("if (!rst_n)"));
        assert!(verilog.contains("counter <= counter + 1"));
        assert!(verilog.contains("end"));
    }

    #[test]
    fn test_emit_instance() {
        let hir = HirModule {
            name: "Top".into(),
            ports: vec![],
            signals: vec![],
            assigns: vec![],
            always_blocks: vec![],
            instances: vec![HirInstance {
                name: "u_uart".into(),
                module_name: "UART_TX".into(),
                port_map: vec![
                    ("clk".into(), "clk".into()),
                    ("tx".into(), "uart_tx_pin".into()),
                ],
                param_map: vec![],
            }],
            memories: vec![],
            clock_domains: vec![],
            clock_crossings: vec![],
            fifos: vec![],
            bus_ports: vec![],
            apb_bridges: vec![],
            gf16_accels: vec![],
            formal_asserts: vec![],
            formal_covers: vec![],
            formal_assumes: vec![],
            formal_config: None,
            ternary_cores: vec![],
        };
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("UART_TX u_uart"));
        assert!(verilog.contains(".clk(clk)"));
        assert!(verilog.contains(".tx(uart_tx_pin)"));
    }
}

#[cfg(test)]
mod tests_hir_roundtrip {
    use super::*;

    fn roundtrip(code: &str) -> String {
        let lex = Lexer::new(code);
        let mut parser = Parser::new(lex);
        let ast = parser.parse().expect("parse should succeed");
        let hir = AstToHir::convert(&ast).expect("HIR conversion should succeed");
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        emitter.into_string()
    }

    #[test]
    fn test_roundtrip_simple_counter() {
        let code = r#"
module SimpleCounter {
    pub const WIDTH : u32 = 16;
    pub var counter : u16 = 0;
    pub fn tick(clk: bool) -> u16 {
        counter = counter + 1;
        return counter;
    }
}
"#;
        let verilog = roundtrip(code);
        assert!(verilog.contains("module SimpleCounter"));
        assert!(verilog.contains("endmodule"));
        assert!(verilog.contains("reg"));
        assert!(verilog.contains("counter"));
    }

    #[test]
    fn test_roundtrip_led_blinker() {
        let code = r#"
module LedBlinker {
    pub const MAX : u32 = 27000000;
    pub var counter : u32 = 0;
    pub var led : u8 = 0;
    pub fn update(clk: bool, rst_n: bool) -> u8 {
        counter = counter + 1;
        led = counter[24];
        return led;
    }
}
"#;
        let verilog = roundtrip(code);
        assert!(verilog.contains("module LedBlinker"));
        assert!(verilog.contains("counter"));
        assert!(verilog.contains("led"));
        assert!(verilog.contains("update_result"));
    }

    #[test]
    fn test_roundtrip_struct_type() {
        let code = r#"
module StructTest {
    pub struct Pair {
        lo : u8,
        hi : u8,
    }
    pub fn combine(a_lo: u8, a_hi: u8) -> u16 {
        return 0;
    }
}
"#;
        let verilog = roundtrip(code);
        assert!(verilog.contains("module StructTest"));
        assert!(verilog.contains("Pair"));
    }

    #[test]
    fn test_roundtrip_enum_type() {
        let code = r#"
module EnumTest {
    pub const State = enum(i8) {
        idle = 0,
        run = 1,
        done = 2,
    };
    pub fn next(state: u8) -> u8 {
        return 0;
    }
}
"#;
        let verilog = roundtrip(code);
        assert!(verilog.contains("module EnumTest"));
        assert!(verilog.contains("State"));
    }

    #[test]
    fn test_roundtrip_multiple_fns_dedup_ports() {
        let code = r#"
module DedupTest {
    pub fn read(addr: u32) -> u8 {
        return 0;
    }
    pub fn write(addr: u32, data: u8) -> bool {
        return true;
    }
}
"#;
        let verilog = roundtrip(code);
        assert!(verilog.contains("module DedupTest"));
        assert!(verilog.contains("addr"));
        assert!(verilog.contains("write_result"));
        assert!(verilog.contains("read_result"));
        assert!(verilog.contains("data"));
    }

    #[test]
    fn test_roundtrip_uart_spec() {
        let base = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
        let path = std::path::Path::new(&base).join("../specs/fpga/uart.t27");
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("uart.t27 not found at {:?}", path));
        let verilog = roundtrip(&source);
        assert!(verilog.contains("module ZeroDSP_UART"));
        assert!(verilog.contains("endmodule"));
        assert!(verilog.contains("uart_tx_ready_result"));
        assert!(verilog.contains("UART_CLOCK_HZ"));
    }

    #[test]
    fn test_roundtrip_bridge_spec() {
        let base = std::env::var("CARGO_MANIFEST_DIR").unwrap_or_else(|_| ".".into());
        let path = std::path::Path::new(&base).join("../specs/fpga/bridge.t27");
        let source = std::fs::read_to_string(&path)
            .unwrap_or_else(|_| panic!("bridge.t27 not found at {:?}", path));
        let verilog = roundtrip(&source);
        assert!(verilog.contains("module FPGA_Bridge"));
        assert!(verilog.contains("endmodule"));
    }
}

#[cfg(test)]
mod tests_hir_bus_port {
    use super::*;

    #[test]
    fn test_axi4_lite_slave_creation() {
        let bus = HirBusPort::axi4_lite_slave("s0", 32, 32);
        assert_eq!(bus.name, "s0");
        assert_eq!(bus.kind, HwBusKind::Axi4Lite);
        assert_eq!(bus.role, HwBusRole::Slave);
        assert_eq!(bus.addr_width, 32);
        assert_eq!(bus.data_width, 32);
        assert_eq!(bus.id_width, 0);
    }

    #[test]
    fn test_axi4_lite_master_creation() {
        let bus = HirBusPort::axi4_lite_master("m0", 32, 32);
        assert_eq!(bus.role, HwBusRole::Master);
        assert!(bus.is_lite());
        assert!(bus.is_master());
    }

    #[test]
    fn test_axi4_full_slave_creation() {
        let bus = HirBusPort::axi4_full_slave("s1", 32, 64, 4);
        assert_eq!(bus.kind, HwBusKind::Axi4Full);
        assert_eq!(bus.data_width, 64);
        assert_eq!(bus.id_width, 4);
        assert!(bus.is_full());
        assert!(bus.is_slave());
    }

    #[test]
    fn test_axi4_full_master_creation() {
        let bus = HirBusPort::axi4_full_master("m1", 32, 64, 4);
        assert!(bus.is_full());
        assert!(bus.is_master());
    }

    #[test]
    fn test_strb_width() {
        let bus32 = HirBusPort::axi4_lite_slave("s0", 32, 32);
        assert_eq!(bus32.strb_width(), 4);
        let bus64 = HirBusPort::axi4_full_slave("s1", 32, 64, 4);
        assert_eq!(bus64.strb_width(), 8);
    }

    #[test]
    fn test_validate_lite_ok() {
        let bus = HirBusPort::axi4_lite_slave("s0", 32, 32);
        assert!(bus.validate().is_empty());
    }

    #[test]
    fn test_validate_full_ok() {
        let bus = HirBusPort::axi4_full_slave("s1", 32, 64, 4);
        assert!(bus.validate().is_empty());
    }

    #[test]
    fn test_validate_empty_name() {
        let bus = HirBusPort::axi4_lite_slave("", 32, 32);
        assert!(!bus.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_addr() {
        let bus = HirBusPort::axi4_lite_slave("s0", 0, 32);
        assert!(!bus.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_data() {
        let bus = HirBusPort::axi4_lite_slave("s0", 32, 0);
        assert!(!bus.validate().is_empty());
    }

    #[test]
    fn test_validate_non_byte_data() {
        let bus = HirBusPort {
            name: "s0".into(),
            kind: HwBusKind::Axi4Lite,
            role: HwBusRole::Slave,
            addr_width: 32,
            data_width: 12,
            id_width: 0,
        };
        assert!(!bus.validate().is_empty());
    }

    #[test]
    fn test_validate_full_no_id() {
        let bus = HirBusPort::axi4_full_slave("s1", 32, 32, 0);
        assert!(!bus.validate().is_empty());
    }

    #[test]
    fn test_port_count_lite() {
        let bus = HirBusPort::axi4_lite_slave("s0", 32, 32);
        let count = bus.port_count();
        assert!(count > 0);
    }

    #[test]
    fn test_port_count_full_more_than_lite() {
        let lite = HirBusPort::axi4_lite_slave("s0", 32, 32);
        let full = HirBusPort::axi4_full_slave("s1", 32, 32, 4);
        assert!(full.port_count() > lite.port_count());
    }

    #[test]
    fn test_total_signal_bits_positive() {
        let bus = HirBusPort::axi4_lite_slave("s0", 32, 32);
        assert!(bus.total_signal_bits() > 0);
    }

    #[test]
    fn test_total_signal_bits_full_more_than_lite() {
        let lite = HirBusPort::axi4_lite_slave("s0", 32, 32);
        let full = HirBusPort::axi4_full_slave("s1", 32, 64, 4);
        assert!(full.total_signal_bits() > lite.total_signal_bits());
    }

    #[test]
    fn test_emit_axi4_lite_slave() {
        let mut hir = HirModule::new("AxiLiteSlave");
        hir.bus_ports
            .push(HirBusPort::axi4_lite_slave("s0", 32, 32));
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("AXI4-LITE"));
        assert!(verilog.contains("SLAVE"));
        assert!(verilog.contains("s0_awaddr"));
        assert!(verilog.contains("s0_wdata"));
        assert!(verilog.contains("s0_araddr"));
        assert!(verilog.contains("s0_rdata"));
        assert!(verilog.contains("s0_bresp"));
        assert!(verilog.contains("s0_awprot"));
        assert!(verilog.contains("s0_arprot"));
    }

    #[test]
    fn test_emit_axi4_full_master() {
        let mut hir = HirModule::new("AxiFullMaster");
        hir.bus_ports
            .push(HirBusPort::axi4_full_master("m0", 32, 64, 4));
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("AXI4-FULL"));
        assert!(verilog.contains("MASTER"));
        assert!(verilog.contains("m0_awlen"));
        assert!(verilog.contains("m0_awburst"));
        assert!(verilog.contains("m0_wlast"));
        assert!(verilog.contains("m0_rlast"));
        assert!(verilog.contains("m0_awcache"));
        assert!(verilog.contains("m0_awid"));
        assert!(verilog.contains("m0_arid"));
        assert!(verilog.contains("m0_rid"));
    }

    #[test]
    fn test_bus_in_module_validate() {
        let mut hir = HirModule::new("BusModule");
        hir.bus_ports
            .push(HirBusPort::axi4_lite_slave("s0", 32, 32));
        let errors = hir.validate();
        assert!(errors.is_empty());
    }

    #[test]
    fn test_bad_bus_in_module_validate() {
        let mut hir = HirModule::new("BadBusModule");
        hir.bus_ports.push(HirBusPort::axi4_lite_slave("", 0, 0));
        let errors = hir.validate();
        assert!(!errors.is_empty());
    }
}

#[cfg(test)]
mod tests_hir_apb_bridge {
    use super::*;

    #[test]
    fn test_apb_bridge_creation() {
        let apb = HirApbBridge::new("apb0", 32, 32, 4);
        assert_eq!(apb.name, "apb0");
        assert_eq!(apb.addr_width, 32);
        assert_eq!(apb.data_width, 32);
        assert_eq!(apb.num_peripherals, 4);
        assert!(!apb.has_pslverr);
    }

    #[test]
    fn test_apb_bridge_with_error() {
        let apb = HirApbBridge::new("apb1", 32, 32, 8).with_error_response();
        assert!(apb.has_pslverr);
        assert!(apb.has_pprot);
    }

    #[test]
    fn test_apb_strb_width() {
        let apb = HirApbBridge::new("apb0", 32, 32, 4);
        assert_eq!(apb.strb_width(), 4);
        let apb16 = HirApbBridge::new("apb0", 16, 16, 4);
        assert_eq!(apb16.strb_width(), 2);
    }

    #[test]
    fn test_addr_bits_for_peripherals() {
        assert_eq!(
            HirApbBridge::new("a", 32, 32, 1).addr_bits_for_peripherals(),
            0
        );
        assert_eq!(
            HirApbBridge::new("a", 32, 32, 2).addr_bits_for_peripherals(),
            1
        );
        assert_eq!(
            HirApbBridge::new("a", 32, 32, 4).addr_bits_for_peripherals(),
            2
        );
        assert_eq!(
            HirApbBridge::new("a", 32, 32, 8).addr_bits_for_peripherals(),
            3
        );
    }

    #[test]
    fn test_add_peripheral() {
        let mut apb = HirApbBridge::new("apb0", 32, 32, 4);
        apb.add_peripheral("uart0", 0x1000, 256, 0);
        apb.add_peripheral("spi0", 0x2000, 256, 1);
        assert_eq!(apb.periph_maps.len(), 2);
        assert_eq!(apb.periph_maps[0].name, "uart0");
        assert_eq!(apb.periph_maps[1].base_addr, 0x2000);
    }

    #[test]
    fn test_select_peripheral() {
        let mut apb = HirApbBridge::new("apb0", 32, 32, 2);
        apb.add_peripheral("uart0", 0x1000, 256, 0);
        apb.add_peripheral("spi0", 0x2000, 256, 1);
        assert_eq!(apb.select_peripheral(0x1050), Some(0));
        assert_eq!(apb.select_peripheral(0x20A0), Some(1));
        assert_eq!(apb.select_peripheral(0x9999), None);
    }

    #[test]
    fn test_validate_ok() {
        let apb = HirApbBridge::new("apb0", 32, 32, 4);
        assert!(apb.validate().is_empty());
    }

    #[test]
    fn test_validate_empty_name() {
        let apb = HirApbBridge::new("", 32, 32, 4);
        assert!(!apb.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_addr() {
        let apb = HirApbBridge::new("apb0", 0, 32, 4);
        assert!(!apb.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_data() {
        let apb = HirApbBridge::new("apb0", 32, 0, 4);
        assert!(!apb.validate().is_empty());
    }

    #[test]
    fn test_validate_non_byte_data() {
        let apb = HirApbBridge::new("apb0", 32, 12, 4);
        assert!(!apb.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_peripherals() {
        let apb = HirApbBridge::new("apb0", 32, 32, 0);
        assert!(!apb.validate().is_empty());
    }

    #[test]
    fn test_emit_apb_bridge() {
        let mut hir = HirModule::new("ApbTop");
        let mut apb = HirApbBridge::new("apb0", 32, 32, 2);
        apb.add_peripheral("uart0", 0x1000, 256, 0);
        apb.add_peripheral("spi0", 0x2000, 256, 1);
        hir.apb_bridges.push(apb);
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("APB BRIDGE apb0"));
        assert!(verilog.contains("apb0_psel"));
        assert!(verilog.contains("apb0_paddr"));
        assert!(verilog.contains("apb0_pwdata"));
        assert!(verilog.contains("apb0_prdata"));
        assert!(verilog.contains("apb0_pready"));
        assert!(verilog.contains("apb0_periph0_sel"));
        assert!(verilog.contains("apb0_periph1_sel"));
    }

    #[test]
    fn test_emit_apb_bridge_with_error() {
        let mut hir = HirModule::new("ApbTopErr");
        hir.apb_bridges
            .push(HirApbBridge::new("apb1", 32, 32, 4).with_error_response());
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("apb1_pslverr"));
        assert!(verilog.contains("apb1_pprot"));
    }

    #[test]
    fn test_apb_in_module_validate() {
        let mut hir = HirModule::new("ApbModule");
        hir.apb_bridges.push(HirApbBridge::new("apb0", 32, 32, 4));
        let errors = hir.validate();
        assert!(errors.is_empty());
    }

    #[test]
    fn test_bad_apb_in_module_validate() {
        let mut hir = HirModule::new("BadApbModule");
        hir.apb_bridges.push(HirApbBridge::new("", 0, 0, 0));
        let errors = hir.validate();
        assert!(!errors.is_empty());
    }
}

#[cfg(test)]
mod tests_hir_gf16_accel {
    use super::*;

    #[test]
    fn test_basic_config() {
        let accel = HirGf16Accel::basic("gf0", 8);
        assert_eq!(accel.num_multipliers, 8);
        assert!(accel.has_mac);
        assert!(!accel.has_fft);
        assert!(!accel.has_dot_product);
        assert!(!accel.has_matmul);
    }

    #[test]
    fn test_full_config() {
        let accel = HirGf16Accel::full("gf1", 16, 32);
        assert_eq!(accel.num_multipliers, 16);
        assert_eq!(accel.vector_width, 32);
        assert!(accel.has_mac);
        assert!(accel.has_fft);
        assert!(accel.has_dot_product);
        assert!(accel.has_matmul);
    }

    #[test]
    fn test_total_gf16_bits() {
        let accel = HirGf16Accel::basic("gf0", 8);
        assert_eq!(accel.total_gf16_bits(), 32);
    }

    #[test]
    fn test_mac_unit_count_with_mac() {
        let accel = HirGf16Accel::basic("gf0", 8);
        assert_eq!(accel.mac_unit_count(), 8);
    }

    #[test]
    fn test_mac_unit_count_without_mac() {
        let mut accel = HirGf16Accel::basic("gf0", 4);
        accel.has_mac = false;
        assert_eq!(accel.mac_unit_count(), 0);
    }

    #[test]
    fn test_dsp48_count() {
        let accel = HirGf16Accel::basic("gf0", 8);
        assert_eq!(accel.dsp48_count(), 8);
    }

    #[test]
    fn test_bram_count_basic() {
        let accel = HirGf16Accel::basic("gf0", 8);
        assert_eq!(accel.bram_count(), 0);
    }

    #[test]
    fn test_bram_count_full() {
        let accel = HirGf16Accel::full("gf0", 16, 32);
        assert!(accel.bram_count() > 0);
    }

    #[test]
    fn test_add_mac_unit() {
        let mut accel = HirGf16Accel::basic("gf0", 8);
        accel.add_mac_unit("mac0", 32, 3);
        assert_eq!(accel.mac_units.len(), 1);
        assert_eq!(accel.mac_units[0].accumulator_width, 32);
        assert_eq!(accel.mac_units[0].pipeline_stages, 3);
    }

    #[test]
    fn test_set_fft() {
        let mut accel = HirGf16Accel::full("gf0", 16, 32);
        accel.set_fft("fft0", 16, 2);
        let fft = accel.fft_config.as_ref().unwrap();
        assert_eq!(fft.num_points, 16);
        assert_eq!(fft.radix, 2);
        assert_eq!(fft.fft_stages(), 4);
        assert_eq!(fft.twiddle_count(), 8);
    }

    #[test]
    fn test_fft_stages_64pt_radix4() {
        let fft = HirGf16FftConfig {
            name: "fft0".into(),
            num_points: 64,
            radix: 4,
        };
        assert_eq!(fft.fft_stages(), 3);
    }

    #[test]
    fn test_matmul_cycles() {
        let accel = HirGf16Accel::full("gf0", 8, 16);
        assert!(accel.matmul_cycles(4) > 0);
    }

    #[test]
    fn test_matmul_cycles_no_matmul() {
        let accel = HirGf16Accel::basic("gf0", 8);
        assert_eq!(accel.matmul_cycles(4), 0);
    }

    #[test]
    fn test_dot_product_cycles() {
        let accel = HirGf16Accel::full("gf0", 8, 16);
        assert!(accel.dot_product_cycles(16) > 0);
    }

    #[test]
    fn test_dot_product_cycles_no_dot() {
        let accel = HirGf16Accel::basic("gf0", 8);
        assert_eq!(accel.dot_product_cycles(16), 0);
    }

    #[test]
    fn test_validate_ok() {
        let accel = HirGf16Accel::basic("gf0", 8);
        assert!(accel.validate().is_empty());
    }

    #[test]
    fn test_validate_empty_name() {
        let accel = HirGf16Accel::basic("", 8);
        assert!(!accel.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_mult() {
        let accel = HirGf16Accel::basic("gf0", 0);
        assert!(!accel.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_vec_width() {
        let mut accel = HirGf16Accel::basic("gf0", 8);
        accel.vector_width = 0;
        assert!(!accel.validate().is_empty());
    }

    #[test]
    fn test_emit_gf16_basic() {
        let mut hir = HirModule::new("Gf16Top");
        hir.gf16_accels.push(HirGf16Accel::basic("gf0", 4));
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("GF16 ACCELERATOR gf0"));
        assert!(verilog.contains("gf0_start"));
        assert!(verilog.contains("gf0_opcode"));
        assert!(verilog.contains("gf0_done"));
        assert!(verilog.contains("gf0_busy"));
        assert!(verilog.contains("gf0_a_data"));
        assert!(verilog.contains("gf0_b_data"));
        assert!(verilog.contains("gf0_result_data"));
        assert!(verilog.contains("gf16_multiply"));
        assert!(verilog.contains("phi^2"));
    }

    #[test]
    fn test_emit_gf16_full_with_fft() {
        let mut hir = HirModule::new("Gf16FullTop");
        let mut accel = HirGf16Accel::full("gf1", 8, 16);
        accel.add_mac_unit("mac0", 32, 2);
        accel.set_fft("fft0", 16, 2);
        hir.gf16_accels.push(accel);
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("GF16 ACCELERATOR gf1"));
        assert!(verilog.contains("MAC accumulator"));
        assert!(verilog.contains("FFT butterfly"));
        assert!(verilog.contains("gf1_mac0_acc"));
        assert!(verilog.contains("gf1_fft_mem"));
        assert!(verilog.contains("gf1_fft_twiddle"));
    }

    #[test]
    fn test_gf16_in_module_validate() {
        let mut hir = HirModule::new("Gf16Module");
        hir.gf16_accels.push(HirGf16Accel::basic("gf0", 8));
        let errors = hir.validate();
        assert!(errors.is_empty());
    }

    #[test]
    fn test_bad_gf16_in_module_validate() {
        let mut hir = HirModule::new("BadGf16Module");
        hir.gf16_accels.push(HirGf16Accel::basic("", 0));
        let errors = hir.validate();
        assert!(!errors.is_empty());
    }
}

#[cfg(test)]
mod tests_hir_formal {
    use super::*;

    #[test]
    fn test_immediate_assert() {
        let a = HirFormalAssert::immediate(
            "no_overflow",
            "count < MAX",
            HwAssertSeverity::Error,
            "counter never overflows",
        );
        assert_eq!(a.kind, HwAssertKind::Immediate);
        assert_eq!(a.condition, "count < MAX");
    }

    #[test]
    fn test_concurrent_assert() {
        let a = HirFormalAssert::concurrent(
            "handshake",
            "valid ##1 ready",
            "clk",
            "rst_n",
            "valid followed by ready",
        );
        assert_eq!(a.kind, HwAssertKind::Concurrent);
        assert_eq!(a.clock, "clk");
        assert_eq!(a.reset, "rst_n");
    }

    #[test]
    fn test_cover_point() {
        let c = HirCoverPoint::new(
            "all_states",
            "state == S0 || state == S1",
            "clk",
            "cover all states",
        );
        assert_eq!(c.name, "all_states");
        assert!(!c.condition.is_empty());
    }

    #[test]
    fn test_assume() {
        let a = HirFormalAssume::new(
            "stable_reset",
            "!$isunknown(rst_n)",
            "clk",
            "reset is never X",
        );
        assert_eq!(a.name, "stable_reset");
    }

    #[test]
    fn test_formal_config() {
        let cfg = HirFormalConfig::new("uart_props", "UART_TX", "clk", "rst_n");
        assert_eq!(cfg.name, "uart_props");
        assert_eq!(cfg.module_name, "UART_TX");
        assert_eq!(cfg.depth, 20);
        assert_eq!(cfg.timeout_cycles, 100);
    }

    #[test]
    fn test_formal_config_with_depth() {
        let cfg = HirFormalConfig::new("f", "M", "clk", "rst_n").with_depth(50);
        assert_eq!(cfg.depth, 50);
    }

    #[test]
    fn test_formal_config_with_timeout() {
        let cfg = HirFormalConfig::new("f", "M", "clk", "rst_n").with_timeout(500);
        assert_eq!(cfg.timeout_cycles, 500);
    }

    #[test]
    fn test_validate_assertion_ok() {
        let a = HirFormalAssert::immediate("ok", "x > 0", HwAssertSeverity::Error, "desc");
        assert!(a.validate().is_empty());
    }

    #[test]
    fn test_validate_assertion_empty_name() {
        let a = HirFormalAssert::immediate("", "x > 0", HwAssertSeverity::Error, "desc");
        assert!(!a.validate().is_empty());
    }

    #[test]
    fn test_validate_assertion_empty_condition() {
        let a = HirFormalAssert::immediate("a", "", HwAssertSeverity::Error, "desc");
        assert!(!a.validate().is_empty());
    }

    #[test]
    fn test_validate_concurrent_no_clock() {
        let a = HirFormalAssert::concurrent("a", "x ##1 y", "", "rst_n", "desc");
        assert!(!a.validate().is_empty());
    }

    #[test]
    fn test_validate_cover_empty_name() {
        let c = HirCoverPoint::new("", "x", "clk", "desc");
        assert!(!c.validate().is_empty());
    }

    #[test]
    fn test_validate_assume_ok() {
        let a = HirFormalAssume::new("a", "x", "clk", "desc");
        assert!(a.validate().is_empty());
    }

    #[test]
    fn test_validate_assume_empty() {
        let a = HirFormalAssume::new("", "", "clk", "desc");
        assert!(!a.validate().is_empty());
    }

    #[test]
    fn test_validate_config_ok() {
        let cfg = HirFormalConfig::new("f", "M", "clk", "rst_n");
        assert!(cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_config_empty_name() {
        let cfg = HirFormalConfig::new("", "M", "clk", "rst_n");
        assert!(!cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_config_empty_clock() {
        let cfg = HirFormalConfig::new("f", "M", "", "rst_n");
        assert!(!cfg.validate().is_empty());
    }

    #[test]
    fn test_emit_formal() {
        let mut hir = HirModule::new("FormalTest");
        hir.formal_config = Some(HirFormalConfig::new("f", "FormalTest", "clk", "rst_n"));
        hir.formal_asserts.push(HirFormalAssert::immediate(
            "no_x",
            "!$isunknown(data)",
            HwAssertSeverity::Error,
            "data is never X",
        ));
        hir.formal_asserts.push(HirFormalAssert::concurrent(
            "handshake",
            "valid |-> ##[1:3] ready",
            "clk",
            "rst_n",
            "valid eventually gets ready",
        ));
        hir.formal_covers.push(HirCoverPoint::new(
            "all_states",
            "state inside {IDLE, RUN, DONE}",
            "clk",
            "cover all states",
        ));
        hir.formal_assumes.push(HirFormalAssume::new(
            "stable_reset",
            "!$isunknown(rst_n)",
            "clk",
            "reset is never X",
        ));
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("Formal verification assertions"));
        assert!(verilog.contains("assert property"));
        assert!(verilog.contains("no_x"));
        assert!(verilog.contains("handshake"));
        assert!(verilog.contains("cover property"));
        assert!(verilog.contains("all_states"));
        assert!(verilog.contains("assume property"));
        assert!(verilog.contains("stable_reset"));
        assert!(verilog.contains("disable iff"));
        assert!(verilog.contains("$error"));
        assert!(verilog.contains("FORMAL"));
    }

    #[test]
    fn test_formal_in_module_validate() {
        let mut hir = HirModule::new("FormalModule");
        hir.formal_config = Some(HirFormalConfig::new("f", "FormalModule", "clk", "rst_n"));
        hir.formal_asserts.push(HirFormalAssert::immediate(
            "a1",
            "x > 0",
            HwAssertSeverity::Error,
            "desc",
        ));
        let errors = hir.validate();
        assert!(errors.is_empty());
    }

    #[test]
    fn test_bad_formal_in_module_validate() {
        let mut hir = HirModule::new("BadFormalModule");
        hir.formal_asserts.push(HirFormalAssert::immediate(
            "",
            "",
            HwAssertSeverity::Error,
            "",
        ));
        let errors = hir.validate();
        assert!(!errors.is_empty());
    }
}

#[cfg(test)]
mod tests_hir_ternary_core {
    use super::*;

    #[test]
    fn test_basic_core_creation() {
        let core = HirTernaryCore::basic("tri0");
        assert_eq!(core.num_alus, 1);
        assert!(core.has_gf16_unit);
        assert!(core.has_ternary_alu);
        assert!(!core.has_branch_predictor);
        assert_eq!(core.pipeline_depth, 5);
    }

    #[test]
    fn test_full_core_creation() {
        let core = HirTernaryCore::full("tri1");
        assert_eq!(core.num_alus, 4);
        assert!(core.has_branch_predictor);
        assert_eq!(core.pipeline_depth, 7);
    }

    #[test]
    fn test_core_dsp_count_basic() {
        let core = HirTernaryCore::basic("tri0");
        assert_eq!(core.dsp_count(), 5);
    }

    #[test]
    fn test_core_dsp_count_full() {
        let core = HirTernaryCore::full("tri1");
        assert_eq!(core.dsp_count(), 8);
    }

    #[test]
    fn test_core_bram_count() {
        let core = HirTernaryCore::basic("tri0");
        assert_eq!(core.bram_count(), 3);
    }

    #[test]
    fn test_core_lut_estimate() {
        let core = HirTernaryCore::basic("tri0");
        assert_eq!(core.lut_estimate(), 11500);
        let full = HirTernaryCore::full("tri1");
        assert_eq!(full.lut_estimate(), 18000);
    }

    #[test]
    fn test_core_fmax() {
        let core = HirTernaryCore::basic("tri0");
        assert_eq!(core.fmax_mhz(), 100);
    }

    #[test]
    fn test_fits_arty_a7() {
        let basic = HirTernaryCore::basic("tri0");
        assert!(basic.fits_arty_a7());
        let full = HirTernaryCore::full("tri1");
        assert!(full.fits_arty_a7());
    }

    #[test]
    fn test_fits_xc7a100t() {
        let basic = HirTernaryCore::basic("tri0");
        assert!(basic.fits_xc7a100t());
    }

    #[test]
    fn test_pipeline_stages() {
        let mut core = HirTernaryCore::basic("tri0");
        core.add_pipeline_stage("IF", 1, false);
        core.add_pipeline_stage("ID", 1, false);
        core.add_pipeline_stage("EX", 1, true);
        core.add_pipeline_stage("MEM", 1, true);
        core.add_pipeline_stage("WB", 1, false);
        assert_eq!(core.pipeline_stages.len(), 5);
        assert_eq!(core.pipeline_total_latency(), 5);
    }

    #[test]
    fn test_alu_ops() {
        let mut core = HirTernaryCore::basic("tri0");
        core.add_alu_op("t_add", 1, 1, false);
        core.add_alu_op("t_mul", 2, 2, false);
        core.add_alu_op("gf_mul", 16, 3, true);
        core.add_alu_op("gf_mac", 17, 4, true);
        assert_eq!(core.alu_ops.len(), 4);
        assert!(!core.alu_ops[0].uses_gf16);
        assert!(core.alu_ops[2].uses_gf16);
    }

    #[test]
    fn test_regfile() {
        let rf = HirTernaryRegFile::new("regfile0");
        assert_eq!(rf.num_regs, 27);
        assert_eq!(rf.trit_width, 27);
        assert_eq!(rf.read_ports, 2);
        assert_eq!(rf.write_ports, 1);
        assert!(rf.total_bits() > 0);
        assert!(rf.bram18_count() > 0);
    }

    #[test]
    fn test_core_with_regfile() {
        let core = HirTernaryCore::basic("tri0").with_regfile(HirTernaryRegFile::new("regfile0"));
        assert!(core.reg_file.is_some());
        let rf = core.reg_file.unwrap();
        assert_eq!(rf.num_regs, 27);
    }

    #[test]
    fn test_validate_ok() {
        let core = HirTernaryCore::basic("tri0");
        assert!(core.validate().is_empty());
    }

    #[test]
    fn test_validate_empty_name() {
        let core = HirTernaryCore::basic("");
        assert!(!core.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_alus() {
        let mut core = HirTernaryCore::basic("tri0");
        core.num_alus = 0;
        assert!(!core.validate().is_empty());
    }

    #[test]
    fn test_emit_ternary_core() {
        let mut hir = HirModule::new("TernaryTop");
        let mut core = HirTernaryCore::basic("tri0").with_regfile(HirTernaryRegFile::new("rf0"));
        core.add_pipeline_stage("IF", 1, false);
        core.add_pipeline_stage("ID", 1, false);
        core.add_pipeline_stage("EX", 1, true);
        core.add_pipeline_stage("MEM", 1, true);
        core.add_pipeline_stage("WB", 1, false);
        core.add_alu_op("t_add", 1, 1, false);
        core.add_alu_op("gf_mul", 16, 3, true);
        hir.ternary_cores.push(core);
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        let verilog = emitter.into_string();
        assert!(verilog.contains("TERNARY CORE tri0"));
        assert!(verilog.contains("tri0_instr"));
        assert!(verilog.contains("tri0_mem_rdata"));
        assert!(verilog.contains("tri0_regs"));
        assert!(verilog.contains("Register file: 27 regs"));
        assert!(verilog.contains("Pipeline stages:"));
        assert!(verilog.contains("IF"));
        assert!(verilog.contains("ALU operations:"));
        assert!(verilog.contains("t_add"));
        assert!(verilog.contains("gf_mul"));
        assert!(verilog.contains("[GF16]"));
        assert!(verilog.contains("phi^2"));
        assert!(verilog.contains("tri0_pc"));
        assert!(verilog.contains("tri0_state"));
    }

    #[test]
    fn test_ternary_in_module_validate() {
        let mut hir = HirModule::new("TernaryModule");
        hir.ternary_cores.push(HirTernaryCore::basic("tri0"));
        let errors = hir.validate();
        assert!(errors.is_empty());
    }

    #[test]
    fn test_bad_ternary_in_module_validate() {
        let mut hir = HirModule::new("BadTernaryModule");
        let mut core = HirTernaryCore::basic("");
        core.num_alus = 0;
        hir.ternary_cores.push(core);
        let errors = hir.validate();
        assert!(!errors.is_empty());
    }
}

#[cfg(test)]
mod tests_hir_stdlib {
    use super::*;

    #[test]
    fn test_resource_estimate_zero() {
        let r = HirResourceEstimate::zero();
        assert_eq!(r.luts, 0);
        assert_eq!(r.ffs, 0);
        assert_eq!(r.bram18, 0);
        assert_eq!(r.dsp48, 0);
    }

    #[test]
    fn test_resource_estimate_new() {
        let r = HirResourceEstimate::new(100, 50, 2, 1, 8);
        assert_eq!(r.luts, 100);
        assert_eq!(r.ffs, 50);
        assert_eq!(r.bram18, 2);
        assert_eq!(r.dsp48, 1);
        assert_eq!(r.io_pins, 8);
    }

    #[test]
    fn test_board_resources_arty() {
        let b = HirBoardResources::arty_a7();
        assert_eq!(b.luts, 33800);
        assert_eq!(b.bram18, 60);
        assert_eq!(b.dsp48, 90);
    }

    #[test]
    fn test_board_resources_xc7a100t() {
        let b = HirBoardResources::xc7a100t();
        assert_eq!(b.luts, 63400);
        assert_eq!(b.bram18, 135);
    }

    #[test]
    fn test_empty_catalog() {
        let cat = HirIpCatalog::new("test");
        assert_eq!(cat.total_luts(), 0);
        assert_eq!(cat.total_bram18(), 0);
        assert_eq!(cat.total_dsp48(), 0);
    }

    #[test]
    fn test_add_cores() {
        let mut cat = HirIpCatalog::new("test");
        cat.add_core("uart_tx", 200, 100, 1, 0, 4, 100);
        cat.add_core("spi_master", 150, 80, 0, 0, 6, 100);
        assert_eq!(cat.cores.len(), 2);
        assert_eq!(cat.total_luts(), 350);
        assert_eq!(cat.total_ffs(), 180);
    }

    #[test]
    fn test_fits_board_empty() {
        let cat = HirIpCatalog::new("test");
        let board = HirBoardResources::arty_a7();
        assert!(cat.fits_board(&board));
    }

    #[test]
    fn test_fits_board_small() {
        let mut cat = HirIpCatalog::new("test");
        cat.add_core("uart_tx", 200, 100, 1, 0, 4, 100);
        let board = HirBoardResources::arty_a7();
        assert!(cat.fits_board(&board));
    }

    #[test]
    fn test_luts_remaining() {
        let mut cat = HirIpCatalog::new("test");
        cat.add_core("uart_tx", 200, 100, 1, 0, 4, 100);
        let board = HirBoardResources::arty_a7();
        assert_eq!(cat.luts_remaining(&board), 33600);
    }

    #[test]
    fn test_utilization_zero() {
        let cat = HirIpCatalog::new("test");
        let board = HirBoardResources::arty_a7();
        assert_eq!(cat.utilization_percent(&board), 0);
    }

    #[test]
    fn test_utilization_small() {
        let mut cat = HirIpCatalog::new("test");
        cat.add_core("big_core", 3380, 1000, 5, 10, 20, 100);
        let board = HirBoardResources::arty_a7();
        assert_eq!(cat.utilization_percent(&board), 10);
    }

    #[test]
    fn test_validate_ok() {
        let mut cat = HirIpCatalog::new("test");
        cat.add_core("uart_tx", 200, 100, 1, 0, 4, 100);
        assert!(cat.validate().is_empty());
    }

    #[test]
    fn test_validate_empty_name() {
        let cat = HirIpCatalog::new("");
        assert!(!cat.validate().is_empty());
    }

    #[test]
    fn test_validate_core_empty_name() {
        let mut cat = HirIpCatalog::new("test");
        cat.cores.push(HirIpCore {
            name: String::new(),
            resources: HirResourceEstimate::zero(),
            clock_freq_mhz: 100,
            verified: false,
        });
        assert!(!cat.validate().is_empty());
    }

    #[test]
    fn test_full_catalog_fits() {
        let mut cat = HirIpCatalog::new("t27_full");
        cat.add_core("uart_tx", 200, 100, 1, 0, 4, 100);
        cat.add_core("uart_rx", 250, 120, 1, 0, 4, 100);
        cat.add_core("spi_master", 150, 80, 0, 0, 6, 100);
        cat.add_core("gf16_accel", 3000, 1500, 3, 8, 0, 100);
        cat.add_core("ternary_core", 11500, 5000, 3, 5, 0, 100);
        cat.add_core("bram_ctrl", 100, 50, 10, 0, 0, 100);
        let arty = HirBoardResources::arty_a7();
        let xc7a = HirBoardResources::xc7a100t();
        assert!(cat.fits_board(&arty));
        assert!(cat.fits_board(&xc7a));
        assert!(cat.utilization_percent(&xc7a) < 100);
    }
}

#[cfg(test)]
mod tests_hir_simulator {
    use super::*;

    #[test]
    fn test_sim_config_creation() {
        let cfg = HirSimConfig::new("uart_sim", 10000);
        assert_eq!(cfg.max_cycles, 10000);
        assert!(!cfg.trace_enabled);
    }

    #[test]
    fn test_sim_config_with_trace() {
        let cfg = HirSimConfig::new("uart_sim", 10000).with_trace("uart.vcd");
        assert!(cfg.trace_enabled);
        assert!(cfg.vcd_output);
        assert_eq!(cfg.vcd_path, "uart.vcd");
    }

    #[test]
    fn test_sim_ok_result() {
        let r = HirSimResult::ok(5000, 10);
        assert!(r.is_done());
        assert!(!r.is_error());
        assert!(r.passed());
        assert!(!r.has_errors());
        assert_eq!(r.cycles, 5000);
        assert_eq!(r.coverage_points, 10);
    }

    #[test]
    fn test_sim_error_result() {
        let r = HirSimResult::error(3000, 2);
        assert!(!r.is_done());
        assert!(r.is_error());
        assert!(!r.passed());
        assert!(r.has_errors());
        assert_eq!(r.errors, 2);
    }

    #[test]
    fn test_sim_time_ns() {
        let cfg = HirSimConfig::new("sim", 10000);
        assert_eq!(cfg.sim_time_ns(100), 1000);
    }

    #[test]
    fn test_sim_time_us() {
        let cfg = HirSimConfig::new("sim", 10000);
        assert_eq!(cfg.sim_time_us(100000), 1000);
    }

    #[test]
    fn test_sim_time_ms() {
        let cfg = HirSimConfig::new("sim", 10000);
        assert_eq!(cfg.sim_time_ms(100_000_000), 1000);
    }

    #[test]
    fn test_cycles_for_time_ns() {
        let cfg = HirSimConfig::new("sim", 10000);
        assert_eq!(cfg.cycles_for_time_ns(1000), 100);
    }

    #[test]
    fn test_validate_ok() {
        let cfg = HirSimConfig::new("sim", 10000);
        assert!(cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_empty_name() {
        let cfg = HirSimConfig::new("", 10000);
        assert!(!cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_freq() {
        let mut cfg = HirSimConfig::new("sim", 100);
        cfg.clock_freq_hz = 0;
        assert!(!cfg.validate().is_empty());
    }
}

#[cfg(test)]
mod tests_hir_assembler {
    use super::*;

    #[test]
    fn test_asm_config_creation() {
        let cfg = AsmConfig::new("t27_asm");
        assert_eq!(cfg.text_base, 0);
        assert_eq!(cfg.data_base, 4096);
        assert_eq!(cfg.word_size, 4);
        assert!(cfg.has_gf16_ext);
        assert!(cfg.has_ternary_ext);
    }

    #[test]
    fn test_text_section_creation() {
        let sec = AsmSection::text(0);
        assert_eq!(sec.kind, AsmSectionKind::Text);
        assert_eq!(sec.base_address, 0);
    }

    #[test]
    fn test_data_section_creation() {
        let sec = AsmSection::data(4096);
        assert_eq!(sec.kind, AsmSectionKind::Data);
        assert_eq!(sec.base_address, 4096);
    }

    #[test]
    fn test_r_instruction_creation() {
        let instr = AssembledInstr::r_type(1, 5, 6, 7);
        assert!(instr.is_r_type());
        assert!(!instr.is_i_type());
        assert!(!instr.is_gf16_instr());
    }

    #[test]
    fn test_i_instruction_creation() {
        let instr = AssembledInstr::i_type(2, 5, 6, 42);
        assert!(instr.is_i_type());
        assert!(!instr.is_r_type());
    }

    #[test]
    fn test_gf16_instruction_creation() {
        let instr = AssembledInstr::gf16(16, 5, 6, 7);
        assert!(instr.is_gf16_instr());
        assert!(instr.is_r_type());
    }

    #[test]
    fn test_encode_r_type() {
        let instr = AssembledInstr::r_type(1, 5, 6, 7);
        let encoded = instr.encode_r_type();
        assert!(encoded > 0);
        assert_eq!(encoded, (1u32 << 26) | (5 << 21) | (6 << 16) | (7 << 11));
    }

    #[test]
    fn test_encode_i_type() {
        let instr = AssembledInstr::i_type(2, 5, 6, 42);
        let encoded = instr.encode_i_type();
        assert!(encoded > 0);
        assert_eq!(encoded, (2u32 << 26) | (5 << 21) | (6 << 16) | 42);
    }

    #[test]
    fn test_section_end() {
        let sec = AsmSection {
            name: ".text".into(),
            kind: AsmSectionKind::Text,
            base_address: 0,
            size: 128,
        };
        assert_eq!(sec.end(), 128);
    }

    #[test]
    fn test_align_address_zero() {
        assert_eq!(align_address(5, 4), 8);
    }

    #[test]
    fn test_align_address_already_aligned() {
        assert_eq!(align_address(8, 4), 8);
    }

    #[test]
    fn test_align_address_zero_alignment() {
        assert_eq!(align_address(5, 0), 5);
    }

    #[test]
    fn test_instr_count() {
        let cfg = AsmConfig::new("test");
        assert_eq!(cfg.instr_count(128), 32);
    }

    #[test]
    fn test_symbol_creation() {
        let sym = AsmSymbol::new("main", 0, AsmSectionKind::Text, true);
        assert_eq!(sym.name, "main");
        assert!(sym.is_global);
    }

    #[test]
    fn test_reloc_creation() {
        let r = AsmRelocEntry::new(64, AsmRelocKind::Abs32, "data_start", 0);
        assert_eq!(r.offset, 64);
        assert_eq!(r.symbol, "data_start");
    }

    #[test]
    fn test_validate_config_ok() {
        let cfg = AsmConfig::new("test");
        assert!(cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_config_empty_name() {
        let cfg = AsmConfig {
            name: String::new(),
            text_base: 0,
            data_base: 4096,
            word_size: 4,
            has_gf16_ext: true,
            has_ternary_ext: true,
        };
        assert!(!cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_symbol_ok() {
        let sym = AsmSymbol::new("main", 0, AsmSectionKind::Text, true);
        assert!(sym.validate().is_empty());
    }

    #[test]
    fn test_validate_symbol_empty_name() {
        let sym = AsmSymbol::new("", 0, AsmSectionKind::Text, true);
        assert!(!sym.validate().is_empty());
    }

    #[test]
    fn test_assembler_emit_sequence() {
        let mut asm = HirAssembler::new("test_prog");
        asm.define_symbol("_start", true);
        let addr0 = asm.emit_r(1, 1, 2, 3);
        let addr1 = asm.emit_i(2, 4, 5, 100);
        assert_eq!(addr0, 0);
        assert_eq!(addr1, 4);
        assert_eq!(asm.total_instructions(), 2);
        assert_eq!(asm.total_bytes(), 8);
    }

    #[test]
    fn test_assembler_symbol_resolution() {
        let mut asm = HirAssembler::new("test_sym");
        asm.define_symbol("main", true);
        asm.emit_r(1, 1, 2, 3);
        assert_eq!(asm.resolve_symbol("main"), Some(0));
        assert_eq!(asm.resolve_symbol("nonexistent"), None);
    }

    #[test]
    fn test_assembler_relocation() {
        let mut asm = HirAssembler::new("test_reloc");
        asm.define_symbol("data_start", true);
        let addr = asm.emit_i(2, 1, 0, 0);
        asm.add_relocation(addr, AsmRelocKind::Abs32, "data_start", 0);
        assert_eq!(asm.relocations.len(), 1);
        let applied = asm.apply_relocations().unwrap();
        assert_eq!(applied, 1);
    }

    #[test]
    fn test_assembler_encode_all() {
        let mut asm = HirAssembler::new("test_encode");
        asm.emit_r(1, 2, 3, 4);
        asm.emit_i(5, 6, 7, 42);
        let encoded = asm.encode_all();
        assert_eq!(encoded.len(), 2);
        assert!(encoded[0] > 0);
        assert!(encoded[1] > 0);
    }

    #[test]
    fn test_assembler_to_binary() {
        let mut asm = HirAssembler::new("test_bin");
        asm.emit_r(1, 2, 3, 4);
        let bytes = asm.to_binary();
        assert_eq!(bytes.len(), 4);
    }

    #[test]
    fn test_assembler_section_switch() {
        let mut asm = HirAssembler::new("test_sec");
        asm.emit_r(1, 1, 2, 3);
        assert_eq!(asm.sections[0].size, 4);
        asm.set_section(".data").unwrap();
        asm.emit_i(2, 4, 5, 100);
        assert_eq!(asm.sections[1].size, 4);
        assert_eq!(asm.total_instructions(), 2);
    }

    #[test]
    fn test_assembler_gf16_ext() {
        let mut asm = HirAssembler::new("test_gf16");
        asm.emit_gf16(16, 1, 2, 3);
        assert_eq!(asm.total_instructions(), 1);
        let instr = &asm.instructions[0];
        assert!(instr.is_gf16_instr());
        assert!(instr.is_r_type());
    }

    #[test]
    fn test_assembler_validate() {
        let asm = HirAssembler::new("valid_asm");
        assert!(asm.validate().is_empty());
    }

    #[test]
    fn test_section_kind_roundtrip() {
        assert_eq!(
            AsmSectionKind::from_i8(AsmSectionKind::Text.to_i8()),
            AsmSectionKind::Text
        );
        assert_eq!(
            AsmSectionKind::from_i8(AsmSectionKind::Data.to_i8()),
            AsmSectionKind::Data
        );
        assert_eq!(
            AsmSectionKind::from_i8(AsmSectionKind::Bss.to_i8()),
            AsmSectionKind::Bss
        );
        assert_eq!(
            AsmSectionKind::from_i8(AsmSectionKind::Rodata.to_i8()),
            AsmSectionKind::Rodata
        );
    }

    #[test]
    fn test_reloc_kind_roundtrip() {
        assert_eq!(
            AsmRelocKind::from_i8(AsmRelocKind::Abs32.to_i8()),
            AsmRelocKind::Abs32
        );
        assert_eq!(
            AsmRelocKind::from_i8(AsmRelocKind::Rel21.to_i8()),
            AsmRelocKind::Rel21
        );
        assert_eq!(
            AsmRelocKind::from_i8(AsmRelocKind::Gf16Label.to_i8()),
            AsmRelocKind::Gf16Label
        );
    }

    #[test]
    fn test_full_assembly_program() {
        let mut asm = HirAssembler::new("trinity_hello");
        asm.define_symbol("_start", true);
        asm.emit_r(1, 1, 27, 0);
        asm.emit_i(3, 2, 1, 42);
        asm.emit_r(1, 3, 2, 1);
        asm.define_symbol("loop", false);
        asm.emit_i(4, 0, 0, 0);
        let target = asm.resolve_symbol("loop").unwrap();
        asm.add_relocation(
            asm.instructions.last().unwrap().address,
            AsmRelocKind::Rel21,
            "loop",
            0,
        );
        asm.apply_relocations().unwrap();
        assert_eq!(asm.total_instructions(), 4);
        assert_eq!(asm.total_bytes(), 16);
        assert_eq!(asm.symbols.len(), 2);
        assert_eq!(asm.relocations.len(), 1);
        let encoded = asm.encode_all();
        assert_eq!(encoded.len(), 4);
        let bin = asm.to_binary();
        assert_eq!(bin.len(), 16);
    }
}

#[cfg(test)]
mod tests_hir_testbench {
    use super::*;

    #[test]
    fn test_clock_cfg_creation() {
        let cfg = TbClockCfg::new(10);
        assert_eq!(cfg.period_ns, 10);
        assert_eq!(cfg.duty_cycle, 50);
        assert_eq!(cfg.half_period(), 5);
    }

    #[test]
    fn test_reset_cfg_creation() {
        let cfg = TbResetCfg::new(5, 10);
        assert!(cfg.active_low);
        assert_eq!(cfg.delay_cycles, 5);
        assert_eq!(cfg.duration_cycles, 10);
        assert_eq!(cfg.reset_end_cycle(), 15);
    }

    #[test]
    fn test_stimulus_creation() {
        let s = TbStimulus::new(10, "uart_tx", 1);
        assert_eq!(s.cycle, 10);
        assert_eq!(s.signal, "uart_tx");
        assert_eq!(s.value, 1);
    }

    #[test]
    fn test_check_creation() {
        let c = TbCheck::new(20, "led", 5);
        assert_eq!(c.cycle, 20);
        assert_eq!(c.signal, "led");
        assert_eq!(c.expected, 5);
        assert_eq!(c.mask, 0xFFFF_FFFF);
    }

    #[test]
    fn test_check_with_mask() {
        let c = TbCheck::with_mask(20, "data", 255, 255);
        assert_eq!(c.mask, 255);
    }

    #[test]
    fn test_tb_config_creation() {
        let cfg = TbConfig::new("uart_top", 10000);
        assert_eq!(cfg.dut_name, "uart_top");
        assert_eq!(cfg.max_cycles, 10000);
        assert_eq!(cfg.timeout_ns, 100000);
    }

    #[test]
    fn test_validate_tb_config_ok() {
        let cfg = TbConfig::new("dut", 1000);
        assert!(cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_tb_config_empty_dut() {
        let cfg = TbConfig {
            name: "tb".into(),
            dut_name: String::new(),
            timescale: "1ns/1ps".into(),
            max_cycles: 1000,
            timeout_ns: 10000,
            fail_fast: true,
        };
        assert!(!cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_stimulus_ok() {
        let s = TbStimulus::new(0, "clk", 1);
        assert!(s.validate().is_empty());
    }

    #[test]
    fn test_validate_stimulus_empty_signal() {
        let s = TbStimulus {
            cycle: 0,
            signal: String::new(),
            value: 0,
        };
        assert!(!s.validate().is_empty());
    }

    #[test]
    fn test_validate_check_ok() {
        let c = TbCheck::new(10, "out", 42);
        assert!(c.validate().is_empty());
    }

    #[test]
    fn test_testbench_creation() {
        let tb = HirTestbench::new("uart_top", 10000, 10);
        assert_eq!(tb.config.dut_name, "uart_top");
        assert_eq!(tb.clock.period_ns, 10);
        assert!(tb.stimuli.is_empty());
        assert!(tb.checks.is_empty());
    }

    #[test]
    fn test_testbench_add_stimulus() {
        let mut tb = HirTestbench::new("dut", 1000, 10);
        tb.add_stimulus(5, "data_in", 42);
        tb.add_stimulus(10, "data_in", 99);
        assert_eq!(tb.stimuli.len(), 2);
        assert_eq!(tb.stimuli[0].cycle, 5);
        assert_eq!(tb.stimuli[1].value, 99);
    }

    #[test]
    fn test_testbench_add_check() {
        let mut tb = HirTestbench::new("dut", 1000, 10);
        tb.add_check(20, "data_out", 42);
        assert_eq!(tb.checks.len(), 1);
        assert_eq!(tb.checks[0].expected, 42);
    }

    #[test]
    fn test_testbench_add_check_masked() {
        let mut tb = HirTestbench::new("dut", 1000, 10);
        tb.add_check_masked(20, "status", 0xFF, 0xFF);
        assert_eq!(tb.checks[0].mask, 0xFF);
    }

    #[test]
    fn test_testbench_masked_assert_parenthesises_and_before_eq_w49() {
        // W49 R-EMIT-1 / issue #921 regression: in Verilog `==` has higher
        // precedence than `&`, so a masked equality MUST be emitted as
        // `(signal & MASK) == EXPECTED`. The previous emitter wrote
        // `signal & MASK == EXPECTED`, which Verilog parses as
        // `signal & (MASK == EXPECTED)` -- silently turning the check into
        // a 1-bit AND of `signal` with the result of the comparison and
        // producing false passes on real silicon.
        let mut tb = HirTestbench::new("dut", 1000, 10);
        tb.add_check_masked(50, "status", 0xABCD, 0xFFFF);
        let verilog = tb.emit_verilog();
        // The corrected form (with parens around the AND) must appear.
        assert!(
            verilog.contains("(uut.status & 32'h0000FFFF) == 32'h0000ABCD"),
            "masked assert missing parentheses around the AND; got:\n{}",
            verilog
        );
        // The broken form (no parens) must NOT appear anywhere.
        assert!(
            !verilog.contains("uut.status & 32'h0000FFFF == 32'h0000ABCD"),
            "masked assert still emits the precedence-bug shape; got:\n{}",
            verilog
        );
    }

    #[test]
    fn test_testbench_probe() {
        let mut tb = HirTestbench::new("dut", 1000, 10);
        tb.probe("counter");
        tb.probe("led");
        assert_eq!(tb.probe_signals.len(), 2);
    }

    #[test]
    fn test_total_sim_ns() {
        let tb = HirTestbench::new("dut", 1000, 10);
        assert_eq!(tb.total_sim_ns(), 10000);
    }

    #[test]
    fn test_testbench_validate() {
        let tb = HirTestbench::new("valid_dut", 1000, 10);
        assert!(tb.validate().is_empty());
    }

    #[test]
    fn test_testbench_emit_verilog() {
        let mut tb = HirTestbench::new("uart_top", 1000, 10);
        tb.add_stimulus(20, "data_in", 0xAB);
        tb.add_check(50, "data_out", 0xCD);
        tb.probe("tx_busy");
        let verilog = tb.emit_verilog();
        assert!(verilog.contains("module tb"));
        assert!(verilog.contains("endmodule"));
        assert!(verilog.contains("uart_top uut"));
        assert!(verilog.contains("clk"));
        assert!(verilog.contains("rst_n"));
        assert!(verilog.contains("forever #5"));
        assert!(verilog.contains("data_in"));
        assert!(verilog.contains("data_out"));
        assert!(verilog.contains("probe_tx_busy"));
        assert!(verilog.contains("TIMEOUT"));
        assert!(verilog.contains("SIM PASSED"));
    }

    #[test]
    fn test_testbench_emit_verilog_minimal() {
        let tb = HirTestbench::new("simple_dut", 100, 20);
        let verilog = tb.emit_verilog();
        assert!(verilog.contains("`timescale 1ns/1ps"));
        assert!(verilog.contains("module tb"));
        assert!(verilog.contains("simple_dut uut"));
        assert!(verilog.contains("forever #10"));
    }
}

#[cfg(test)]
mod tests_hir_vcd_trace {
    use super::*;

    #[test]
    fn test_vcd_var_creation() {
        let v = VcdVar::wire(32, "counter", "!");
        assert_eq!(v.kind, VcdVarKind::Wire);
        assert_eq!(v.size, 32);
        assert_eq!(v.name, "counter");
    }

    #[test]
    fn test_var_wire_creation() {
        let v = VcdVar::wire(1, "clk", "!");
        assert_eq!(v.kind, VcdVarKind::Wire);
    }

    #[test]
    fn test_var_reg_creation() {
        let v = VcdVar::reg(8, "data", "!");
        assert_eq!(v.kind, VcdVarKind::Reg);
    }

    #[test]
    fn test_vcd_change_creation() {
        let c = VcdChange::new(1000, "!", 1, 1);
        assert_eq!(c.timestamp_ps, 1000);
        assert_eq!(c.ident, "!");
        assert_eq!(c.value, 1);
    }

    #[test]
    fn test_vcd_header_creation() {
        let h = VcdHeader::new("t27c v0.1", "1 ps");
        assert_eq!(h.version, "t27c v0.1");
        assert_eq!(h.timescale, "1 ps");
    }

    #[test]
    fn test_vcd_trace_creation() {
        let t = HirVcdTrace::new("t27c v0.1");
        assert_eq!(t.end_time_ps, 0);
        assert_eq!(t.header.version, "t27c v0.1");
        assert!(t.variables.is_empty());
        assert!(t.changes.is_empty());
    }

    #[test]
    fn test_changes_at_timestamp() {
        let mut trace = HirVcdTrace::new("test");
        trace.add_wire(1, "clk");
        trace.record(100, "clk", 0);
        trace.record(150, "clk", 1);
        trace.record(200, "clk", 0);
        trace.record(200, "clk", 1);
        assert_eq!(trace.changes_at(100), 1);
        assert_eq!(trace.changes_at(200), 2);
        assert_eq!(trace.changes_at(999), 0);
    }

    #[test]
    fn test_earliest_change() {
        let mut trace = HirVcdTrace::new("test");
        trace.add_wire(1, "clk");
        trace.record(500, "clk", 0);
        trace.record(100, "clk", 1);
        trace.record(300, "clk", 0);
        assert_eq!(trace.earliest_timestamp(), 100);
    }

    #[test]
    fn test_latest_change() {
        let mut trace = HirVcdTrace::new("test");
        trace.add_wire(1, "clk");
        trace.record(500, "clk", 0);
        trace.record(100, "clk", 1);
        trace.record(300, "clk", 0);
        assert_eq!(trace.latest_timestamp(), 500);
    }

    #[test]
    fn test_trace_duration() {
        let mut trace = HirVcdTrace::new("test");
        trace.add_wire(1, "clk");
        trace.record(100, "clk", 0);
        trace.record(500, "clk", 1);
        assert_eq!(trace.duration_ps(), 400);
    }

    #[test]
    fn test_trace_duration_empty() {
        let trace = HirVcdTrace::new("test");
        assert_eq!(trace.duration_ps(), 0);
    }

    #[test]
    fn test_validate_var_ok() {
        let v = VcdVar::wire(1, "sig", "!");
        assert!(v.validate().is_empty());
    }

    #[test]
    fn test_validate_var_empty_name() {
        let v = VcdVar {
            kind: VcdVarKind::Wire,
            size: 1,
            name: String::new(),
            ident: "!".into(),
        };
        assert!(!v.validate().is_empty());
    }

    #[test]
    fn test_validate_var_empty_ident() {
        let v = VcdVar {
            kind: VcdVarKind::Wire,
            size: 1,
            name: "sig".into(),
            ident: String::new(),
        };
        assert!(!v.validate().is_empty());
    }

    #[test]
    fn test_validate_change_ok() {
        let c = VcdChange::new(0, "!", 0, 1);
        assert!(c.validate().is_empty());
    }

    #[test]
    fn test_validate_change_empty_ident() {
        let c = VcdChange {
            timestamp_ps: 0,
            ident: String::new(),
            value: 0,
            bit_width: 1,
        };
        assert!(!c.validate().is_empty());
    }

    #[test]
    fn test_validate_change_zero_width() {
        let c = VcdChange {
            timestamp_ps: 0,
            ident: "!".into(),
            value: 0,
            bit_width: 0,
        };
        assert!(!c.validate().is_empty());
    }

    #[test]
    fn test_add_wire_and_reg() {
        let mut trace = HirVcdTrace::new("test");
        trace.add_wire(1, "clk");
        trace.add_reg(32, "counter");
        trace.add_wire(8, "data");
        assert_eq!(trace.variables.len(), 3);
        assert_eq!(trace.variables[0].kind, VcdVarKind::Wire);
        assert_eq!(trace.variables[1].kind, VcdVarKind::Reg);
    }

    #[test]
    fn test_ident_from_index() {
        assert_eq!(HirVcdTrace::ident_from_index(0), "!");
        assert_eq!(HirVcdTrace::ident_from_index(1), "\"");
        assert_eq!(HirVcdTrace::ident_from_index(93), "~");
    }

    #[test]
    fn test_emit_vcd() {
        let mut trace = HirVcdTrace::new("t27c v0.1");
        trace.add_wire(1, "clk");
        trace.add_reg(8, "data");
        trace.record(0, "clk", 0);
        trace.record(5000, "clk", 1);
        trace.record(5000, "data", 0xAB);
        trace.record(10000, "clk", 0);
        let vcd = trace.emit_vcd();
        assert!(vcd.contains("$date"));
        assert!(vcd.contains("$version"));
        assert!(vcd.contains("t27c v0.1"));
        assert!(vcd.contains("$timescale 1 ps"));
        assert!(vcd.contains("$scope module top"));
        assert!(vcd.contains("$var wire 1"));
        assert!(vcd.contains("clk"));
        assert!(vcd.contains("$var reg 8"));
        assert!(vcd.contains("data"));
        assert!(vcd.contains("$dumpvars"));
        assert!(vcd.contains("#0"));
        assert!(vcd.contains("#5000"));
        assert!(vcd.contains("#10000"));
        assert!(vcd.contains("b10101011"));
    }

    #[test]
    fn test_emit_vcd_empty() {
        let trace = HirVcdTrace::new("empty");
        let vcd = trace.emit_vcd();
        assert!(vcd.contains("$date"));
        assert!(vcd.contains("$enddefinitions"));
    }

    #[test]
    fn test_format_binary_single_bit() {
        // #969: scalar change must carry the signal ident (`<value><ident>`).
        let c = VcdChange::new(0, "!", 1, 1);
        assert_eq!(c.format_binary(), "1!");
        let c0 = VcdChange::new(0, "#", 0, 1);
        assert_eq!(c0.format_binary(), "0#");
    }

    #[test]
    fn test_format_binary_multi_bit() {
        let c = VcdChange::new(0, "!", 0xAB, 8);
        let s = c.format_binary();
        assert!(s.contains("10101011"));
        assert!(s.contains("!"));
    }

    #[test]
    fn test_vcd_trace_validate() {
        let trace = HirVcdTrace::new("test");
        assert!(trace.validate().is_empty());
    }

    #[test]
    fn test_full_simulation_trace() {
        let mut trace = HirVcdTrace::new("t27c sim");
        trace.add_wire(1, "clk");
        trace.add_wire(1, "rst_n");
        trace.add_reg(32, "counter");
        trace.add_wire(8, "led");
        trace.record(0, "rst_n", 0);
        trace.record(10000, "rst_n", 1);
        for i in 0..20u32 {
            let ts = (i as u64) * 5000;
            trace.record(ts, "clk", 0);
            trace.record(ts + 2500, "clk", 1);
            if i > 2 {
                trace.record(ts + 2500, "counter", i * 4);
            }
        }
        assert_eq!(trace.variables.len(), 4);
        assert!(trace.changes.len() > 40);
        assert!(trace.duration_ps() > 0);
        let vcd = trace.emit_vcd();
        assert!(vcd.contains("$var wire 1"));
        assert!(vcd.contains("$var reg 32"));
        assert!(vcd.contains("#97500"));
    }
}

#[cfg(test)]
mod tests_hir_soc_integration {
    use super::*;

    fn build_full_soc() -> HirModule {
        let mut soc = HirModule::new("TrinitySoC");

        soc.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        soc.ports.push(HirPort {
            name: "rst_n".into(),
            dir: HwPortDir::Input,
            ty: HwType::Reset(HwResetKind::Async, HwResetPolarity::ActiveLow),
        });
        soc.ports.push(HirPort {
            name: "uart_tx".into(),
            dir: HwPortDir::Output,
            ty: HwType::Bool,
        });
        soc.ports.push(HirPort {
            name: "uart_rx".into(),
            dir: HwPortDir::Input,
            ty: HwType::Bool,
        });
        soc.ports.push(HirPort {
            name: "spi_mosi".into(),
            dir: HwPortDir::Output,
            ty: HwType::Bool,
        });
        soc.ports.push(HirPort {
            name: "spi_miso".into(),
            dir: HwPortDir::Input,
            ty: HwType::Bool,
        });
        soc.ports.push(HirPort {
            name: "spi_sck".into(),
            dir: HwPortDir::Output,
            ty: HwType::Bool,
        });
        soc.ports.push(HirPort {
            name: "spi_cs_n".into(),
            dir: HwPortDir::Output,
            ty: HwType::Bool,
        });

        soc.signals.push(HirSignal {
            name: "counter".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: "0".into(),
        });
        soc.signals.push(HirSignal {
            name: "led".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(4),
            reset_value: "0".into(),
        });

        soc.assigns.push(HirAssign {
            target: "led".into(),
            value: "counter[27]".into(),
        });

        let mut bram = HirMemory::new_bram("main_ram", 1024, 32);
        bram.add_read_port("rd");
        bram.add_write_port("wr");
        soc.memories.push(bram);

        soc.clock_domains
            .push(HirClockDomain::new("sys", "ext", 100_000_000));

        soc.fifos.push(HirFifo::new_sync("tx_fifo", 16, 8));
        soc.fifos.push(HirFifo::new_sync("rx_fifo", 16, 8));

        soc.bus_ports
            .push(HirBusPort::axi4_lite_slave("axi_ctrl", 32, 32));
        soc.bus_ports
            .push(HirBusPort::axi4_full_master("axi_mem", 32, 64, 4));

        let mut apb = HirApbBridge::new("apb_periph", 32, 32, 4);
        apb.add_peripheral("uart0", 0x1000, 256, 0);
        apb.add_peripheral("spi0", 0x2000, 256, 1);
        apb.add_peripheral("gpio0", 0x3000, 256, 2);
        apb.add_peripheral("timer0", 0x4000, 256, 3);
        soc.apb_bridges.push(apb);

        let mut gf16 = HirGf16Accel::full("gf16_core", 8, 16);
        gf16.add_mac_unit("mac0", 32, 2);
        gf16.set_fft("fft0", 16, 2);
        soc.gf16_accels.push(gf16);

        let mut ternary =
            HirTernaryCore::basic("tri_core").with_regfile(HirTernaryRegFile::new("regfile"));
        ternary.add_pipeline_stage("IF", 1, false);
        ternary.add_pipeline_stage("ID", 1, false);
        ternary.add_pipeline_stage("EX", 1, true);
        ternary.add_pipeline_stage("MEM", 1, true);
        ternary.add_pipeline_stage("WB", 1, false);
        ternary.add_alu_op("t_add", 1, 1, false);
        ternary.add_alu_op("t_mul", 2, 2, false);
        ternary.add_alu_op("gf_mul", 16, 3, true);
        ternary.add_alu_op("gf_mac", 17, 4, true);
        soc.ternary_cores.push(ternary);

        soc.formal_config = Some(HirFormalConfig::new(
            "soc_props",
            "TrinitySoC",
            "clk",
            "rst_n",
        ));
        soc.formal_asserts.push(HirFormalAssert::immediate(
            "no_x_on_uart",
            "!$isunknown(uart_tx)",
            HwAssertSeverity::Error,
            "UART TX never X",
        ));
        soc.formal_asserts.push(HirFormalAssert::concurrent(
            "apb_select_onehot",
            "apb_periph_psel |-> $onehot({apb_periph_periph0_sel, apb_periph_periph1_sel})",
            "clk",
            "rst_n",
            "Only one peripheral selected at a time",
        ));
        soc.formal_covers.push(HirCoverPoint::new(
            "uart_activity",
            "uart_tx !== 1'b1",
            "clk",
            "UART actually transmits",
        ));
        soc.formal_assumes.push(HirFormalAssume::new(
            "stable_clock",
            "!$isunknown(clk)",
            "clk",
            "Clock is never X",
        ));

        soc
    }

    #[test]
    fn test_soc_validate() {
        let soc = build_full_soc();
        let errors = soc.validate();
        assert!(errors.is_empty(), "SoC validation errors: {:?}", errors);
    }

    #[test]
    fn test_soc_verilog_emission() {
        let soc = build_full_soc();
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&soc);
        let verilog = emitter.into_string();

        assert!(verilog.contains("module TrinitySoC"));
        assert!(verilog.contains("endmodule"));
        assert!(verilog.contains("clk"));
        assert!(verilog.contains("rst_n"));
        assert!(verilog.contains("uart_tx"));
        assert!(verilog.contains("uart_rx"));
        assert!(verilog.contains("BRAM main_ram"));
        assert!(verilog.contains("SYNC_FIFO tx_fifo"));
        assert!(verilog.contains("SYNC_FIFO rx_fifo"));
        assert!(verilog.contains("AXI4-LITE"));
        assert!(verilog.contains("axi_ctrl"));
        assert!(verilog.contains("AXI4-FULL"));
        assert!(verilog.contains("axi_mem"));
        assert!(verilog.contains("APB BRIDGE apb_periph"));
        assert!(verilog.contains("GF16 ACCELERATOR gf16_core"));
        assert!(verilog.contains("TERNARY CORE tri_core"));
        assert!(verilog.contains("Formal verification assertions"));
        assert!(verilog.contains("assert_no_x_on_uart"));
        assert!(verilog.contains("assert_apb_select_onehot"));
        assert!(verilog.contains("cover_uart_activity"));
        assert!(verilog.contains("assume_stable_clock"));
        assert!(verilog.contains("phi^2"));
    }

    #[test]
    fn test_soc_resource_estimation() {
        let soc = build_full_soc();
        let mut catalog = HirIpCatalog::new("trinity_soc");
        catalog.add_core("uart", 300, 150, 1, 0, 4, 100);
        catalog.add_core("spi", 200, 100, 0, 0, 4, 100);
        catalog.add_core("bram_32k", 50, 30, 2, 0, 0, 100);
        catalog.add_core("gf16_accel", 3000, 1500, 3, 8, 0, 100);
        catalog.add_core("ternary_core", 11500, 5000, 3, 5, 0, 100);
        catalog.add_core("apb_bridge", 300, 200, 0, 0, 0, 100);
        catalog.add_core("axi_interconnect", 500, 300, 1, 0, 0, 100);
        catalog.add_core("fifo_pair", 100, 60, 2, 0, 0, 100);

        let arty = HirBoardResources::arty_a7();
        let xc7a = HirBoardResources::xc7a100t();

        assert!(catalog.fits_board(&arty), "SoC should fit Arty A7");
        assert!(catalog.fits_board(&xc7a), "SoC should fit XC7A100T");
        assert!(
            catalog.utilization_percent(&xc7a) < 50,
            "SoC should use < 50% of XC7A100T"
        );
    }

    #[test]
    fn test_soc_all_node_types() {
        let soc = build_full_soc();

        assert!(!soc.ports.is_empty(), "ports");
        assert!(!soc.signals.is_empty(), "signals");
        assert!(!soc.assigns.is_empty(), "assigns");
        assert!(!soc.memories.is_empty(), "memories");
        assert!(!soc.clock_domains.is_empty(), "clock_domains");
        assert!(!soc.fifos.is_empty(), "fifos");
        assert!(!soc.bus_ports.is_empty(), "bus_ports");
        assert!(!soc.apb_bridges.is_empty(), "apb_bridges");
        assert!(!soc.gf16_accels.is_empty(), "gf16_accels");
        assert!(!soc.ternary_cores.is_empty(), "ternary_cores");
        assert!(soc.formal_config.is_some(), "formal_config");
        assert!(!soc.formal_asserts.is_empty(), "formal_asserts");
        assert!(!soc.formal_covers.is_empty(), "formal_covers");
        assert!(!soc.formal_assumes.is_empty(), "formal_assumes");
    }

    #[test]
    fn test_soc_optimization() {
        let mut soc = build_full_soc();
        soc.signals.push(HirSignal {
            name: "unused_wire".into(),
            kind: HwSignalKind::Wire,
            ty: HwType::UInt(8),
            reset_value: "0".into(),
        });
        let before = soc.signals.len();
        let mut opt = HirOptimizer::new();
        opt.optimize(&mut soc);
        assert!(soc.signals.len() < before);
        assert!(!soc.signals.iter().any(|s| s.name == "unused_wire"));
        let res = opt.resource_estimate(&soc);
        assert!(res.luts > 0);
        assert!(res.bram18 > 0);
        assert!(res.dsp48 > 0);
        let xc7a = HirBoardResources::xc7a100t();
        assert!(res.luts < xc7a.luts);
    }
}
