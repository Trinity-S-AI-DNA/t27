// Unit tests of the compiler core: end-to-end demo, HIR physical flow, compiler rejections.
// This file is not a module: mod.rs pulls it in with `include!`, so every
// test module below keeps its `compiler::tests_*` path (test filters and
// scripts/ci/test-baseline.txt name tests by that path).

#[cfg(test)]
mod tests_e2e_demo {
    use super::*;

    #[test]
    fn test_hello_kernel() {
        let k = DemoKernel::hello_trinity();
        assert_eq!(k.name, "hello_trinity");
        assert_eq!(k.instr_count, 12);
        assert_eq!(k.gf16_ops, 4);
        assert_eq!(k.alu_ops, 6);
        assert_eq!(k.mem_ops, 2);
    }

    #[test]
    fn test_gf16_mac_kernel() {
        let k = DemoKernel::gf16_mac_demo();
        assert_eq!(k.name, "gf16_mac_demo");
        assert_eq!(k.instr_count, 20);
        assert_eq!(k.gf16_ops, 10);
    }

    #[test]
    fn test_pipe_result_ok() {
        let r = PipeResult::ok(100, 95, 10);
        assert_eq!(r.cycles, 100);
        assert_eq!(r.instr_retired, 95);
        assert_eq!(r.stalls, 0);
        assert_eq!(r.gf16_results, 10);
        assert_eq!(r.errors, 0);
    }

    #[test]
    fn test_pipe_result_error() {
        let r = PipeResult::error(50, 2);
        assert_eq!(r.errors, 2);
        assert_eq!(r.instr_retired, 0);
    }

    #[test]
    fn test_ipc() {
        let r = PipeResult::ok(100, 50, 0);
        assert_eq!(r.ipc(), 50);
    }

    #[test]
    fn test_ipc_zero() {
        let r = PipeResult::ok(0, 0, 0);
        assert_eq!(r.ipc(), 0);
    }

    #[test]
    fn test_cpi() {
        let r = PipeResult::ok(200, 100, 0);
        assert_eq!(r.cpi(), 2);
    }

    #[test]
    fn test_cpi_zero() {
        let r = PipeResult::ok(100, 0, 0);
        assert_eq!(r.cpi(), 0);
    }

    #[test]
    fn test_gf16_throughput() {
        let r = PipeResult::ok(1000, 500, 100);
        assert_eq!(r.gf16_throughput(100), 10000);
    }

    #[test]
    fn test_sim_time() {
        let cfg = DemoConfig::new(DemoKernel::hello_trinity());
        assert_eq!(cfg.sim_time_us(100_000), 1000);
    }

    #[test]
    fn test_kernel_size_bytes() {
        let k = DemoKernel::hello_trinity();
        assert_eq!(k.kernel_size_bytes(), 48);
    }

    #[test]
    fn test_passed() {
        let r = PipeResult::ok(100, 50, 10);
        assert!(r.passed());
    }

    #[test]
    fn test_passed_errors() {
        let r = PipeResult::error(100, 1);
        assert!(!r.passed());
    }

    #[test]
    fn test_validate_kernel_ok() {
        let k = DemoKernel::hello_trinity();
        assert!(k.validate().is_empty());
    }

    #[test]
    fn test_validate_kernel_empty() {
        let k = DemoKernel {
            name: String::new(),
            instr_count: 0,
            gf16_ops: 0,
            alu_ops: 0,
            mem_ops: 0,
        };
        assert!(!k.validate().is_empty());
    }

    #[test]
    fn test_validate_config_ok() {
        let cfg = DemoConfig::new(DemoKernel::hello_trinity());
        assert!(cfg.validate().is_empty());
    }

    #[test]
    fn test_e2e_full_pipeline() {
        let kernel = DemoKernel::hello_trinity();
        let cfg = DemoConfig::new(kernel.clone());

        let mut asm = HirAssembler::new("e2e_demo");
        asm.define_symbol("_start", true);
        for _ in 0..kernel.gf16_ops {
            asm.emit_gf16(16, 1, 2, 3);
        }
        for i in 0..kernel.alu_ops {
            asm.emit_r(1, i as u32 % 27, (i as u32 + 1) % 27, (i as u32 + 2) % 27);
        }
        for i in 0..kernel.mem_ops {
            asm.emit_i(4, i as u32 % 27, 0, 0x100);
        }
        assert_eq!(asm.total_instructions(), kernel.instr_count);
        assert_eq!(asm.total_bytes(), kernel.kernel_size_bytes());
        asm.apply_relocations().unwrap();

        let mut trace = HirVcdTrace::new("t27c e2e");
        trace.add_wire(1, "clk");
        trace.add_wire(1, "rst_n");
        trace.add_reg(32, "pc");
        trace.add_reg(32, "ir");
        let result = PipeResult::ok(kernel.instr_count * 5, kernel.instr_count, kernel.gf16_ops);
        for i in 0..kernel.instr_count {
            let ts = (i as u64) * 50_000;
            trace.record(ts, "clk", 0);
            trace.record(ts + 25_000, "clk", 1);
            trace.record(ts + 25_000, "pc", i * 4);
        }
        assert!(trace.duration_ps() > 0);
        assert!(result.passed());
        assert!(result.ipc() > 0);

        let mut ternary =
            HirTernaryCore::basic("e2e_tri").with_regfile(HirTernaryRegFile::new("rf"));
        ternary.add_pipeline_stage("IF", 1, false);
        ternary.add_pipeline_stage("ID", 1, false);
        ternary.add_pipeline_stage("EX", 1, true);
        ternary.add_pipeline_stage("MEM", 1, true);
        ternary.add_pipeline_stage("WB", 1, false);
        ternary.add_alu_op("gf_mul", 16, 3, true);
        ternary.add_alu_op("gf_mac", 17, 4, true);
        assert!(ternary.validate().is_empty());

        let mut gf16 = HirGf16Accel::full("e2e_gf16", kernel.gf16_ops as u32, 16);
        gf16.add_mac_unit("mac0", 32, 2);
        assert!(gf16.validate().is_empty());

        let vcd = trace.emit_vcd();
        assert!(vcd.contains("$date"));
        assert!(vcd.contains("e2e"));
        assert!(vcd.contains("#0"));
    }

    #[test]
    fn test_e2e_soc_with_program() {
        let kernel = DemoKernel::gf16_mac_demo();
        let mut asm = HirAssembler::new("gf16_program");
        asm.define_symbol("gf16_entry", true);
        for i in 0..kernel.gf16_ops {
            asm.emit_gf16(16 + (i as u32) % 4, 1, 2, 3);
        }
        assert_eq!(asm.total_instructions(), kernel.gf16_ops);

        let words = asm.encode_all();
        assert_eq!(words.len(), kernel.gf16_ops as usize);

        let mut soc = HirModule::new("TrinitySoC_Program");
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
        let mut bram = HirMemory::new_bram("prog_mem", 4096, 32);
        bram.add_read_port("fetch");
        soc.memories.push(bram);
        soc.clock_domains
            .push(HirClockDomain::new("sys", "ext", 100_000_000));
        let mut ternary =
            HirTernaryCore::basic("tri_core").with_regfile(HirTernaryRegFile::new("rf"));
        ternary.add_pipeline_stage("IF", 1, false);
        ternary.add_pipeline_stage("ID", 1, false);
        ternary.add_pipeline_stage("EX", 2, true);
        ternary.add_pipeline_stage("WB", 1, false);
        ternary.add_alu_op("gf_mul", 16, 3, true);
        soc.ternary_cores.push(ternary);
        let mut gf16 = HirGf16Accel::full("gf16_accel", 8, 16);
        gf16.add_mac_unit("mac0", 32, 2);
        soc.gf16_accels.push(gf16);
        soc.bus_ports
            .push(HirBusPort::axi4_lite_slave("ctrl", 32, 32));

        let errors = soc.validate();
        assert!(errors.is_empty(), "SoC validation: {:?}", errors);

        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&soc);
        let verilog = emitter.into_string();
        assert!(verilog.contains("module TrinitySoC_Program"));
        assert!(verilog.contains("BRAM prog_mem"));
        assert!(verilog.contains("TERNARY CORE tri_core"));
        assert!(verilog.contains("GF16 ACCELERATOR gf16_accel"));
        assert!(verilog.contains("AXI4-LITE"));

        let mut opt = HirOptimizer::new();
        opt.optimize(&mut soc);
        let res = opt.resource_estimate(&soc);
        assert!(res.luts > 0);
        assert!(res.bram18 > 0);
        assert!(res.dsp48 > 0);

        let board = HirBoardResources::xc7a100t();
        assert!(res.luts < board.luts);
    }
}

#[cfg(test)]
mod tests_hir_linker {
    use super::*;

    #[test]
    fn test_link_text_creation() {
        let sec = LinkSection::text(0, 128);
        assert_eq!(sec.name, ".text");
        assert_eq!(sec.vaddr, 0);
        assert_eq!(sec.size, 128);
        assert_eq!(sec.end(), 128);
    }

    #[test]
    fn test_link_data_creation() {
        let sec = LinkSection::data(4096, 256);
        assert_eq!(sec.name, ".data");
        assert_eq!(sec.vaddr, 4096);
    }

    #[test]
    fn test_link_bss_creation() {
        let sec = LinkSection::bss(8192, 512);
        assert_eq!(sec.name, ".bss");
        assert_eq!(sec.flags, 2);
    }

    #[test]
    fn test_linked_symbol_creation() {
        let sym = LinkedSymbol::new("_start", 0, 0);
        assert_eq!(sym.name, "_start");
        assert_eq!(sym.value, 0);
        assert!(sym.is_global());
    }

    #[test]
    fn test_linked_symbol_local() {
        let mut sym = LinkedSymbol::new("x", 0, 0);
        sym.bind = 0;
        assert!(sym.is_local());
        assert!(!sym.is_global());
    }

    #[test]
    fn test_linker_config_creation() {
        let cfg = LinkerConfig::new("_start");
        assert_eq!(cfg.entry, "_start");
        assert_eq!(cfg.text_base, 0);
        assert_eq!(cfg.data_base, 4096);
        assert_eq!(cfg.stack_size, 1024);
    }

    #[test]
    fn test_link_ok() {
        let r = LinkResult::ok(0, 128, 256, 64);
        assert_eq!(r.entry_addr, 0);
        assert_eq!(r.total_text, 128);
        assert_eq!(r.errors, 0);
        assert!(r.passed());
    }

    #[test]
    fn test_link_fail() {
        let r = LinkResult::fail(3);
        assert_eq!(r.errors, 3);
        assert!(!r.passed());
    }

    #[test]
    fn test_total_image_size() {
        let r = LinkResult::ok(0, 128, 256, 64);
        assert_eq!(r.total_image_size(), 448);
    }

    #[test]
    fn test_stack_top() {
        let cfg = LinkerConfig::new("_start");
        assert_eq!(cfg.stack_top(), 5120);
    }

    #[test]
    fn test_validate_config_ok() {
        let cfg = LinkerConfig::new("_start");
        assert!(cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_config_no_entry() {
        let cfg = LinkerConfig {
            entry: String::new(),
            text_base: 0,
            data_base: 4096,
            stack_size: 1024,
            heap_size: 4096,
            output_format: 0,
        };
        assert!(!cfg.validate().is_empty());
    }

    #[test]
    fn test_validate_symbol_ok() {
        let sym = LinkedSymbol::new("main", 0, 0);
        assert!(sym.validate().is_empty());
    }

    #[test]
    fn test_validate_symbol_empty() {
        let sym = LinkedSymbol {
            name: String::new(),
            value: 0,
            size: 0,
            section_idx: 0,
            bind: 0,
            kind: 0,
        };
        assert!(!sym.validate().is_empty());
    }

    #[test]
    fn test_text_segment() {
        let seg = LinkSegment::text(0, 1024);
        assert_eq!(seg.vaddr, 0);
        assert_eq!(seg.memsz, 1024);
        assert_eq!(seg.filesz, 1024);
    }

    #[test]
    fn test_data_segment() {
        let seg = LinkSegment::data(4096, 2048, 1024);
        assert_eq!(seg.vaddr, 4096);
        assert_eq!(seg.memsz, 2048);
        assert_eq!(seg.filesz, 1024);
    }

    #[test]
    fn test_linker_basic_link() {
        let mut asm = HirAssembler::new("mod1");
        asm.define_symbol("_start", true);
        asm.emit_r(1, 1, 2, 3);
        asm.emit_i(2, 4, 5, 42);

        let mut linker = HirLinker::new("_start");
        linker.add_object(&asm);
        let result = linker.link();
        assert!(result.passed());
        assert_eq!(result.total_text, 8);
        assert_eq!(result.num_segments, 2);
    }

    #[test]
    fn test_linker_multi_object() {
        let mut asm1 = HirAssembler::new("mod1");
        asm1.define_symbol("_start", true);
        asm1.emit_r(1, 1, 2, 3);

        let mut asm2 = HirAssembler::new("mod2");
        asm2.define_symbol("helper", true);
        asm2.emit_i(2, 4, 5, 10);
        asm2.emit_r(3, 6, 7, 8);

        let mut linker = HirLinker::new("_start");
        linker.add_object(&asm1);
        linker.add_object(&asm2);
        let result = linker.link();
        assert!(result.passed());
        assert_eq!(result.total_text, 12);
        assert_eq!(linker.symbols.len(), 2);
    }

    #[test]
    fn test_linker_resolve_symbol() {
        let mut asm = HirAssembler::new("mod");
        asm.define_symbol("main", true);
        asm.emit_r(1, 1, 2, 3);

        let mut linker = HirLinker::new("main");
        linker.add_object(&asm);
        linker.link();
        assert_eq!(linker.resolve_symbol("main"), Some(0));
        assert_eq!(linker.resolve_symbol("missing"), None);
    }

    #[test]
    fn test_linker_emit_image() {
        let mut asm = HirAssembler::new("mod");
        asm.define_symbol("_start", true);
        asm.emit_r(1, 1, 2, 3);
        let mut linker = HirLinker::new("_start");
        linker.add_object(&asm);
        linker.link();
        let image = linker.emit_image();
        assert_eq!(image.len(), 4);
    }

    #[test]
    fn test_linker_emit_hex() {
        let mut asm = HirAssembler::new("mod");
        asm.define_symbol("_start", true);
        asm.emit_r(1, 1, 2, 3);
        let mut linker = HirLinker::new("_start");
        linker.add_object(&asm);
        linker.link();
        let hex = linker.emit_hex();
        assert!(hex.contains("@00000000"));
    }

    #[test]
    fn test_linker_validate() {
        let linker = HirLinker::new("_start");
        assert!(linker.validate().is_empty());
    }

    #[test]
    fn test_linker_gf16_program() {
        let mut asm = HirAssembler::new("gf16_prog");
        asm.define_symbol("gf16_entry", true);
        for i in 0..8u32 {
            asm.emit_gf16(16 + i % 4, 1, 2, 3);
        }
        let mut linker = HirLinker::new("gf16_entry");
        linker.add_object(&asm);
        let result = linker.link();
        assert!(result.passed());
        assert_eq!(result.total_text, 32);
        let image = linker.emit_image();
        assert_eq!(image.len(), 32);
        assert_eq!(linker.symbols.len(), 1);
    }
}

#[cfg(test)]
mod tests_hir_timing {
    use super::*;

    #[test]
    fn test_comb_arc() {
        let a = TimingArc::comb("a", "b", 500);
        assert_eq!(a.source, "a");
        assert_eq!(a.sink, "b");
        assert_eq!(a.delay_ps, 500);
        assert_eq!(a.kind, ArcKind::Comb);
    }

    #[test]
    fn test_reg_to_reg_arc() {
        let a = TimingArc::reg_to_reg("r1", "r2", 800);
        assert_eq!(a.kind, ArcKind::RegToReg);
    }

    #[test]
    fn test_input_to_reg_arc() {
        let a = TimingArc::input_to_reg("din", "r1", 400);
        assert_eq!(a.kind, ArcKind::InputToReg);
    }

    #[test]
    fn test_timing_path_met() {
        let p = TimingPath::new("r1", "r2", 5000, 5000);
        assert!(p.is_met());
        assert!(!p.is_violated());
    }

    #[test]
    fn test_timing_path_violated() {
        let p = TimingPath::new("r1", "r2", 12000, -2000);
        assert!(!p.is_met());
        assert!(p.is_violated());
    }

    #[test]
    fn test_clock_constraint() {
        let c = TimingConstraint::from_period("clk_fast", 5000);
        assert_eq!(c.period_ps, 5000);
        assert_eq!(c.clock_name, "clk");
    }

    #[test]
    fn test_clock_mhz() {
        // 100 MHz -> period = 10 ns = 10_000 ps. The pre-W106 value (10_000_000)
        // was 10 us and made every downstream timing assertion vacuous.
        let c = TimingConstraint::from_mhz("clk_100", 100);
        assert_eq!(c.period_ps, 10_000);
    }

    #[test]
    fn test_clock_mhz_various_frequencies() {
        // Spot-check the unit conversion across realistic FPGA clock targets.
        assert_eq!(TimingConstraint::from_mhz("c", 1).period_ps, 1_000_000); // 1 MHz -> 1 us
        assert_eq!(TimingConstraint::from_mhz("c", 50).period_ps, 20_000);   // 50 MHz -> 20 ns
        assert_eq!(TimingConstraint::from_mhz("c", 100).period_ps, 10_000);  // 100 MHz -> 10 ns
        assert_eq!(TimingConstraint::from_mhz("c", 200).period_ps, 5_000);   // 200 MHz -> 5 ns
        assert_eq!(TimingConstraint::from_mhz("c", 500).period_ps, 2_000);   // 500 MHz -> 2 ns
    }

    #[test]
    fn test_clock_mhz_zero() {
        // mhz == 0 must not divide by zero. The fallback period is 1_000_000 ps
        // (1 MHz), chosen so the constraint is satisfiable but obviously slow.
        let c = TimingConstraint::from_mhz("bad", 0);
        assert_eq!(c.period_ps, 1_000_000);
    }

    #[test]
    fn test_timing_ok_report() {
        let r = TimingReport::ok(5000, 200);
        assert_eq!(r.critical_path_ps, 5000);
        assert_eq!(r.fmax_mhz, 200);
        assert!(r.passed());
    }

    #[test]
    fn test_timing_fail_report() {
        let r = TimingReport::fail(15000);
        assert!(r.has_violations);
        assert!(!r.passed());
    }

    #[test]
    fn test_path_delay() {
        let arcs = vec![
            TimingArc::comb("a", "b", 100),
            TimingArc::comb("b", "c", 200),
            TimingArc::comb("c", "d", 300),
        ];
        assert_eq!(path_delay(&arcs), 600);
    }

    #[test]
    fn test_slack_positive() {
        assert_eq!(TimingModel::slack(5000, 10000), 5000);
    }

    #[test]
    fn test_slack_negative() {
        assert_eq!(TimingModel::slack(15000, 10000), -5000);
    }

    #[test]
    fn test_fmax_from_delay() {
        assert_eq!(TimingModel::fmax_from_delay(5000), 200_000);
    }

    #[test]
    fn test_fmax_zero() {
        assert_eq!(TimingModel::fmax_from_delay(0), 0);
    }

    #[test]
    fn test_est_comb_delay() {
        assert_eq!(TimingModel::est_comb_delay(3), 600);
    }

    #[test]
    fn test_est_reg_to_reg_delay() {
        assert_eq!(TimingModel::est_reg_to_reg_delay(3), 800);
    }

    #[test]
    fn test_worst_path() {
        let paths = vec![
            TimingPath::new("a", "b", 500, 0),
            TimingPath::new("c", "d", 1200, 0),
            TimingPath::new("e", "f", 800, 0),
        ];
        assert_eq!(worst_path_delay(&paths), 1200);
    }

    #[test]
    fn test_worst_path_empty() {
        assert_eq!(worst_path_delay(&[]), 0);
    }

    #[test]
    fn test_validate_constraint_ok() {
        let c = TimingConstraint::from_period("clk", 10000);
        assert!(c.validate().is_empty());
    }

    #[test]
    fn test_validate_constraint_empty_name() {
        let c = TimingConstraint {
            name: String::new(),
            period_ps: 10000,
            clock_name: "clk".into(),
        };
        assert!(!c.validate().is_empty());
    }

    #[test]
    fn test_timing_model_constants() {
        assert_eq!(TimingModel::LUT_DELAY_PS, 100);
        assert_eq!(TimingModel::BRAM_DELAY_PS, 2000);
        assert_eq!(TimingModel::DSP_DELAY_PS, 2500);
        assert_eq!(TimingModel::ROUTING_DELAY_PS, 300);
        assert_eq!(TimingModel::SETUP_TIME_PS, 200);
    }

    #[test]
    fn test_analyze_module() {
        let mut soc = HirModule::new("test_timing");
        soc.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        soc.signals.push(HirSignal {
            name: "counter".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: "0".into(),
        });
        let mut bram = HirMemory::new_bram("ram", 1024, 32);
        bram.add_read_port("rd");
        soc.memories.push(bram);
        let mut gf16 = HirGf16Accel::full("gf16", 4, 16);
        gf16.add_mac_unit("m0", 32, 2);
        soc.gf16_accels.push(gf16);

        let constraint = TimingConstraint::from_mhz("sys_clk", 100);
        let report = TimingModel::analyze_module(&soc, &constraint);
        assert!(report.total_paths > 0);
        assert!(report.critical_path_ps > 0);
        assert!(report.passed());
    }

    #[test]
    fn test_analyze_ternary_core_timing() {
        let mut soc = HirModule::new("tri_timing");
        soc.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        let mut tc = HirTernaryCore::basic("core").with_regfile(HirTernaryRegFile::new("rf"));
        tc.add_pipeline_stage("IF", 1, false);
        tc.add_pipeline_stage("EX", 2, true);
        tc.add_pipeline_stage("WB", 1, false);
        soc.ternary_cores.push(tc);
        let constraint = TimingConstraint::from_mhz("sys_clk", 100);
        let report = TimingModel::analyze_module(&soc, &constraint);
        assert!(report.total_paths > 0);
        assert!(report.critical_path_ps > 0);
    }
}

#[cfg(test)]
mod tests_hir_power {
    use super::*;

    #[test]
    fn test_power_domain_creation() {
        let d = PowerDomain::new("core", 100);
        assert_eq!(d.name, "core");
        assert_eq!(d.voltage_mv, 1000);
        assert_eq!(d.clock_mhz, 100);
        assert_eq!(d.toggle_rate, 12);
    }

    #[test]
    fn test_zero_power() {
        let p = PowerEstimate {
            dynamic_mw: 0,
            static_mw: 0,
            total_mw: 0,
            lut_power_mw: 0,
            ff_power_mw: 0,
            bram_power_mw: 0,
            dsp_power_mw: 0,
        };
        assert_eq!(p.dynamic_mw, 0);
        assert_eq!(p.total_mw, 0);
    }

    #[test]
    fn test_power_estimate_creation() {
        let p = PowerEstimate {
            dynamic_mw: 200,
            static_mw: 100,
            total_mw: 300,
            lut_power_mw: 0,
            ff_power_mw: 0,
            bram_power_mw: 0,
            dsp_power_mw: 0,
        };
        assert_eq!(p.dynamic_mw, 200);
        assert_eq!(p.static_mw, 100);
        assert_eq!(p.total_mw, 300);
    }

    #[test]
    fn test_est_lut_dynamic() {
        assert!(PowerModel::est_lut_dynamic(1000, 100, 12) > 0);
    }

    #[test]
    fn test_est_ff_dynamic() {
        assert!(PowerModel::est_ff_dynamic(2000, 100, 12) > 0);
    }

    #[test]
    fn test_est_bram_dynamic() {
        assert_eq!(PowerModel::est_bram_dynamic(10, 100), 50);
    }

    #[test]
    fn test_est_dsp_dynamic() {
        assert_eq!(PowerModel::est_dsp_dynamic(8, 100), 80);
    }

    #[test]
    fn test_est_static() {
        assert!(PowerModel::est_static(5000) > PowerModel::STATIC_BASE_MW);
    }

    #[test]
    fn test_est_static_base() {
        assert_eq!(PowerModel::est_static(0), PowerModel::STATIC_BASE_MW);
    }

    #[test]
    fn test_power_constants() {
        assert_eq!(PowerModel::LUT_POWER_UW_PER_MHZ, 10);
        assert_eq!(PowerModel::FF_POWER_UW_PER_MHZ, 5);
        assert_eq!(PowerModel::BRAM_POWER_UW_PER_MHZ, 50);
        assert_eq!(PowerModel::DSP_POWER_UW_PER_MHZ, 100);
        assert_eq!(PowerModel::STATIC_BASE_MW, 50);
    }

    #[test]
    fn test_validate_domain_ok() {
        let d = PowerDomain::new("core", 100);
        assert!(d.validate().is_empty());
    }

    #[test]
    fn test_validate_domain_empty() {
        let d = PowerDomain {
            name: String::new(),
            voltage_mv: 1000,
            clock_mhz: 100,
            toggle_rate: 12,
        };
        assert!(!d.validate().is_empty());
    }

    #[test]
    fn test_validate_domain_zero_clock() {
        let d = PowerDomain {
            name: "core".into(),
            voltage_mv: 1000,
            clock_mhz: 0,
            toggle_rate: 12,
        };
        assert!(!d.validate().is_empty());
    }

    #[test]
    fn test_estimate_module() {
        let mut soc = HirModule::new("power_test");
        soc.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        soc.signals.push(HirSignal {
            name: "wire_a".into(),
            kind: HwSignalKind::Wire,
            ty: HwType::UInt(8),
            reset_value: "0".into(),
        });
        soc.signals.push(HirSignal {
            name: "reg_b".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: "0".into(),
        });
        let mut bram = HirMemory::new_bram("ram", 1024, 32);
        bram.add_read_port("rd");
        soc.memories.push(bram);
        let mut gf16 = HirGf16Accel::full("gf16", 4, 16);
        gf16.add_mac_unit("m0", 32, 2);
        soc.gf16_accels.push(gf16);

        let est = PowerModel::estimate_module(&soc, 100, 12);
        assert!(est.dynamic_mw > 0);
        assert!(est.static_mw > 0);
        assert!(est.total_mw > est.dynamic_mw);
        assert!(est.total_mw > est.static_mw);
    }

    #[test]
    fn test_estimate_empty_module() {
        let soc = HirModule::new("empty");
        let est = PowerModel::estimate_module(&soc, 100, 12);
        assert_eq!(est.dynamic_mw, 0);
        assert_eq!(est.static_mw, PowerModel::STATIC_BASE_MW);
    }
}

#[cfg(test)]
mod tests_hir_placement {
    use super::*;

    #[test]
    fn test_region_creation() {
        let r = PlacementRegion::logic("core", 10, 20, 30, 40);
        assert_eq!(r.name, "core");
        assert_eq!(r.kind, RegionKind::LogicCluster);
        assert_eq!(r.width(), 20);
        assert_eq!(r.height(), 20);
    }

    #[test]
    fn test_logic_cluster() {
        let r = PlacementRegion::logic("logic0", 0, 0, 10, 10);
        assert_eq!(r.kind, RegionKind::LogicCluster);
    }

    #[test]
    fn test_bram_column() {
        let r = PlacementRegion::bram_col("bram0", 5, 0, 50);
        assert_eq!(r.kind, RegionKind::BramColumn);
        assert_eq!(r.width(), 1);
    }

    #[test]
    fn test_dsp_column() {
        let r = PlacementRegion::dsp_col("dsp0", 8, 0, 50);
        assert_eq!(r.kind, RegionKind::DspColumn);
    }

    #[test]
    fn test_region_area() {
        let r = PlacementRegion::logic("big", 0, 0, 20, 30);
        assert_eq!(r.area(), 600);
    }

    #[test]
    fn test_regions_overlap_yes() {
        let a = PlacementRegion::logic("a", 0, 0, 10, 10);
        let b = PlacementRegion::logic("b", 5, 5, 15, 15);
        assert!(a.overlaps(&b));
    }

    #[test]
    fn test_regions_overlap_no() {
        let a = PlacementRegion::logic("a", 0, 0, 10, 10);
        let b = PlacementRegion::logic("b", 20, 20, 30, 30);
        assert!(!a.overlaps(&b));
    }

    #[test]
    fn test_hint_creation() {
        let h = PlacementHint::new("uart_tx", "io_region", 1);
        assert_eq!(h.module_name, "uart_tx");
        assert_eq!(h.region_name, "io_region");
        assert_eq!(h.priority, 1);
    }

    #[test]
    fn test_route_constraint() {
        let rc = RouteConstraint {
            source: "uart_tx".into(),
            sink: "uart_rx".into(),
            max_delay_ps: 500,
        };
        assert_eq!(rc.max_delay_ps, 500);
    }

    #[test]
    fn test_floorplan_creation() {
        let f = Floorplan::new("arty_soc", "xc7a100t");
        assert_eq!(f.name, "arty_soc");
        assert_eq!(f.device, "xc7a100t");
    }

    #[test]
    fn test_validate_region_ok() {
        let r = PlacementRegion::logic("ok", 0, 0, 10, 10);
        assert!(r.validate().is_empty());
    }

    #[test]
    fn test_validate_region_bad_coords() {
        let r = PlacementRegion {
            name: "bad".into(),
            kind: RegionKind::LogicCluster,
            x0: 30,
            y0: 0,
            x1: 20,
            y1: 10,
        };
        assert!(!r.validate().is_empty());
    }

    #[test]
    fn test_validate_hint_ok() {
        let h = PlacementHint::new("mod", "reg", 1);
        assert!(h.validate().is_empty());
    }

    #[test]
    fn test_validate_hint_empty() {
        let h = PlacementHint {
            module_name: String::new(),
            region_name: String::new(),
            priority: 0,
        };
        assert!(!h.validate().is_empty());
    }

    #[test]
    fn test_floorplan_auto() {
        let mut soc = HirModule::new("test_soc");
        soc.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        soc.ports.push(HirPort {
            name: "uart_tx".into(),
            dir: HwPortDir::Output,
            ty: HwType::Bool,
        });
        let mut bram = HirMemory::new_bram("ram", 1024, 32);
        bram.add_read_port("rd");
        soc.memories.push(bram);
        let mut gf16 = HirGf16Accel::full("gf16", 4, 16);
        gf16.add_mac_unit("m0", 32, 2);
        soc.gf16_accels.push(gf16);
        let mut tc = HirTernaryCore::basic("tri").with_regfile(HirTernaryRegFile::new("rf"));
        tc.add_pipeline_stage("IF", 1, false);
        soc.ternary_cores.push(tc);

        let mut fp = Floorplan::new("test_floorplan", "xc7a100t");
        fp.auto_floorplan(&soc);
        assert!(
            fp.regions.len() >= 3,
            "expected >= 3 regions, got {}",
            fp.regions.len()
        );
        assert!(!fp.hints.is_empty());
        assert!(fp.total_area() > 0);
        assert!(fp.validate().is_empty());
    }

    #[test]
    fn test_floorplan_check_overlaps() {
        let mut fp = Floorplan::new("test", "xc7a100t");
        fp.add_region(PlacementRegion::logic("a", 0, 0, 10, 10));
        fp.add_region(PlacementRegion::logic("b", 5, 5, 15, 15));
        fp.add_region(PlacementRegion::logic("c", 20, 20, 30, 30));
        let overlaps = fp.check_overlaps();
        assert_eq!(overlaps.len(), 1);
        assert_eq!(overlaps[0].0, "a");
        assert_eq!(overlaps[0].1, "b");
    }

    #[test]
    fn test_floorplan_no_overlaps() {
        let mut fp = Floorplan::new("test", "xc7a100t");
        fp.add_region(PlacementRegion::logic("a", 0, 0, 10, 10));
        fp.add_region(PlacementRegion::logic("b", 20, 20, 30, 30));
        assert!(fp.check_overlaps().is_empty());
    }
}

#[cfg(test)]
mod tests_hir_bitstream {
    use super::*;

    #[test]
    fn test_bitstream_meta_creation() {
        let m = BitstreamMeta::new("xc7a100t", 1024);
        assert_eq!(m.device, "xc7a100t");
        assert_eq!(m.size_bytes, 1024);
        assert_eq!(m.checksum, 0);
    }

    #[test]
    fn test_compute_checksum_empty() {
        let h = BitstreamMeta::compute_checksum(&[]);
        assert_ne!(h, 0);
    }

    #[test]
    fn test_compute_checksum_deterministic() {
        let data = vec![0xDE, 0xAD, 0xBE, 0xEF];
        let h1 = BitstreamMeta::compute_checksum(&data);
        let h2 = BitstreamMeta::compute_checksum(&data);
        assert_eq!(h1, h2);
    }

    #[test]
    fn test_compute_checksum_different() {
        let d1 = vec![0x01, 0x02];
        let d2 = vec![0x02, 0x01];
        assert_ne!(
            BitstreamMeta::compute_checksum(&d1),
            BitstreamMeta::compute_checksum(&d2)
        );
    }

    #[test]
    fn test_with_checksum() {
        let data = vec![0xAB, 0xCD, 0xEF, 0x01];
        let m = BitstreamMeta::new("xc7a100t", 0).with_checksum(&data);
        assert_eq!(m.size_bytes, 4);
        assert_ne!(m.checksum, 0);
    }

    #[test]
    fn test_verify_ok() {
        let data = vec![0x42; 100];
        let m = BitstreamMeta::new("xc7a100t", 0).with_checksum(&data);
        assert!(m.verify(&data));
    }

    #[test]
    fn test_verify_fail() {
        let data = vec![0x42; 100];
        let m = BitstreamMeta::new("xc7a100t", 0).with_checksum(&data);
        let mut bad = data.clone();
        bad[50] = 0xFF;
        assert!(!m.verify(&bad));
    }

    #[test]
    fn test_validate_ok() {
        let m = BitstreamMeta::new("xc7a100t", 1024);
        assert!(m.validate().is_empty());
    }

    #[test]
    fn test_validate_empty_device() {
        let m = BitstreamMeta::new("", 1024);
        assert!(!m.validate().is_empty());
    }

    #[test]
    fn test_validate_zero_size() {
        let m = BitstreamMeta::new("xc7a100t", 0);
        assert!(!m.validate().is_empty());
    }
}

#[cfg(test)]
mod tests_hir_pipeline_parity {
    use super::*;

    fn spec_source(name: &str) -> String {
        format!(
            r#"module {} {{
    pub const CLK_FREQ : u32 = 100000000
    pub fn add(a: u32, b: u32) -> u32 {{
        return a + b
    }}
    pub fn counter(prev: u32) -> u32 {{
        return prev + 1
    }}
}}"#,
            name
        )
    }

    #[test]
    fn test_ast_roundtrip() {
        let src = spec_source("ParityTest1");
        let ast = Compiler::parse_ast(&src).unwrap();
        assert_eq!(ast.name, "ParityTest1");
        assert!(ast.children.len() >= 2);
    }

    #[test]
    fn test_hir_roundtrip() {
        let src = spec_source("ParityTest2");
        let ast = Compiler::parse_ast(&src).unwrap();
        let hir = AstToHir::convert(&ast).unwrap();
        assert_eq!(hir.name, "ParityTest2");
        assert!(!hir.signals.is_empty());
        let errors = hir.validate();
        assert!(errors.is_empty(), "Validation errors: {:?}", errors);
    }

    #[test]
    fn test_verilog_direct() {
        let src = spec_source("ParityTest3");
        let result = Compiler::compile_verilog(&src);
        assert!(result.is_ok(), "Direct verilog failed: {:?}", result.err());
        let verilog = result.unwrap();
        assert!(verilog.contains("module ParityTest3"));
        assert!(verilog.contains("endmodule"));
    }

    #[test]
    fn test_verilog_hir() {
        let src = spec_source("ParityTest4");
        let result = Compiler::compile_verilog_hir(&src);
        assert!(result.is_ok(), "HIR verilog failed: {:?}", result.err());
        let verilog = result.unwrap();
        assert!(verilog.contains("module ParityTest4"));
        assert!(verilog.contains("endmodule"));
    }

    #[test]
    fn test_both_produce_modules() {
        let src = spec_source("ParityTest5");
        let direct = Compiler::compile_verilog(&src).unwrap();
        let hir = Compiler::compile_verilog_hir(&src).unwrap();
        assert!(direct.contains("module ParityTest5"));
        assert!(hir.contains("module ParityTest5"));
        assert!(direct.contains("endmodule"));
        assert!(hir.contains("endmodule"));
    }

    #[test]
    fn test_verilog_struct_field_access_indexed() {
        let src = r#"module FieldAccessTest {
    pub struct Pair { a : u8, b : u8 }
    pub fn get_a(idx: u32) -> u8 {
        var pairs : [2]Pair = [Pair{a: 1, b: 2}, Pair{a: 3, b: 4}]
        return pairs[idx].a
    }
}"#;
        let v = Compiler::compile_verilog(src).unwrap();
        assert!(
            !v.contains("pairsa"),
            "indexed field access must not concatenate names: got 'pairsa'"
        );
        assert!(
            !v.contains("pairs_a"),
            "indexed field access must not use flattened name pairs_a"
        );
        assert!(
            v.contains("pairs[((idx) * 16 + 0) +: 8]"),
            "expected packed slice for indexed field access, got:\n{}",
            v
        );
    }

    #[test]
    fn test_verilog_keyword_named_param_escaped_at_use() {
        // T64: a parameter whose name is a Verilog keyword was escaped at its
        // DECLARATION (`\cross `) and emitted bare at every USE, so the
        // part-select read `cross[8 +: 32]` and iverilog answered with a plain
        // "syntax error" -- 4 of them in the corpus, and each one truncated
        // the file, hiding whatever elaboration errors came after it.
        let src = r#"module KeywordParam {
    pub struct Crossing { kind : u8, bits : u32 }
    pub fn crossing_bits(cross: Crossing) -> u32 {
        return cross.bits
    }
}"#;
        let v = Compiler::compile_verilog(src).unwrap();
        assert!(
            v.contains("\\cross [8 +: 32]"),
            "keyword-named param must stay escaped where it is USED, got:\n{}",
            v
        );
        assert!(
            !v.contains(" cross[8 +: 32]"),
            "bare keyword in a part-select is a syntax error, got:\n{}",
            v
        );
    }

    #[test]
    fn test_verilog_reg_no_inline_init() {
        let src = r#"module RegInitTest {
    pub fn compute(x: u32) -> u32 {
        var acc : u32 = 0
        acc = acc + x
        return acc
    }
}"#;
        let v = Compiler::compile_verilog(src).unwrap();
        for line in v.lines() {
            let trimmed = line.trim();
            if trimmed.starts_with("reg ") && trimmed.contains("= ") {
                panic!("reg declaration with inline initializer found: {}", trimmed);
            }
        }
    }

    #[test]
    fn test_verilog_cast_no_as_keyword() {
        let src = r#"module CastTest {
    pub fn cast_it(x: u8) -> u32 {
        return x as u32
    }
}"#;
        let v = Compiler::compile_verilog(src).unwrap();
        assert!(!v.contains(" as "), "cast should not emit 'as' keyword in Verilog");
        // Regression #1087: `as` was lexed as a bare identifier, so the cast
        // target leaked out as stray statements `as;` and `u32;`. The parser now
        // folds `x as u32` into an ExprCast that lowers to just the operand.
        assert!(!v.contains("u32;"), "cast should not emit bare type name");
        assert!(!v.contains("as;"), "cast should not emit a stray `as` statement");
        // Positive check: the function adopts its declared return width (u32 -> 32
        // bits) and assigns the inner operand directly.
        assert!(
            v.contains("function [31:0] cast_it;"),
            "cast target u32 should drive a 32-bit function result, got:\n{}",
            v
        );
        assert!(
            v.contains("cast_it = x;"),
            "cast should assign the inner operand verbatim, got:\n{}",
            v
        );
    }

    #[test]
    fn test_verilog_cast_width_correct() {
        // Variant E: width-correct cast lowering.
        //  * narrowing unsigned (u32 -> u8) truncates with a mask;
        //  * widening unsigned of a known-width parameter (u8 -> u32) emits the
        //    operand verbatim (no redundant mask);
        //  * signed target (u8 -> i16) sign-extends via $signed.
        let src = r#"module CastWidth {
    pub fn narrow(x: u32) -> u8 {
        return x as u8
    }
    pub fn widen(x: u8) -> u32 {
        return x as u32
    }
    pub fn signedcast(x: u8) -> i16 {
        return x as i16
    }
}"#;
        let v = Compiler::compile_verilog(src).unwrap();
        // narrowing keeps an 8-bit truncation mask
        assert!(
            v.contains("narrow = (x & {8{1'b1}});"),
            "narrowing u32->u8 should truncate to 8 bits, got:\n{}",
            v
        );
        // widening a u8 parameter to u32 needs no mask
        assert!(
            v.contains("widen = x;"),
            "widening u8->u32 should emit operand verbatim, got:\n{}",
            v
        );
        // signed target sign-extends
        assert!(
            v.contains("signedcast = $signed(x);"),
            "signed cast u8->i16 should use $signed, got:\n{}",
            v
        );
        assert!(
            v.contains("function signed [15:0] signedcast;"),
            "i16 return should declare a signed 16-bit function, got:\n{}",
            v
        );
    }

    #[test]
    fn test_verilog_keyword_parameter_escaped() {
        // Regression for gen-verilog weak point #1245: a function parameter whose
        // name is a Verilog keyword (`task`) must be emitted as the escaped
        // identifier `\\task ` so Yosys/iverilog accept the module.
        let src = r#"module KeywordParamTest {
    pub fn evaluate_task_at_k(task: u32, k: u32) -> bool {
        return task == k
    }
}"#;
        let v = Compiler::compile_verilog(src).unwrap();
        assert!(
            v.contains("input [31:0] \\task "),
            "parameter named `task` must be escaped as `\\\\task `, got:\n{}",
            v
        );
        assert!(
            !v.contains("input [31:0] task;"),
            "parameter named `task` must NOT be emitted as bare keyword, got:\n{}",
            v
        );
        // The function body references the parameter; the reference must also
        // use the escaped form so it resolves to the escaped declaration.
        assert!(
            v.contains("\\task  == k"),
            "reference to escaped parameter must use `\\\\task `, got:\n{}",
            v
        );
    }

    #[test]
    fn test_verilog_keyword_local_and_module_escaped() {
        // Extension of the keyword-escape fix: local variables and module-level
        // consts/vars that collide with Verilog keywords must be escaped in both
        // declaration and reference sites so the emitted Verilog is
        // internally consistent.
        let src = r#"module KeywordLocalTest {
    pub const wire : u16 = 1
    pub var reg : u32 = 2

    pub fn use_module_level() -> u32 {
        var task : u32 = 3
        return wire as u32 + reg + task
    }
}"#;
        let v = Compiler::compile_verilog(src).unwrap();
        assert!(
            v.contains("[15:0] \\wire ") || v.contains("localparam \\wire ") || v.contains("parameter \\wire "),
            "module-level const `wire` must be escaped, got:\n{}",
            v
        );
        assert!(
            v.contains("reg [31:0] \\reg "),
            "module-level var `reg` must be escaped, got:\n{}",
            v
        );
        assert!(
            v.contains("reg [31:0] \\task "),
            "local variable `task` must be escaped, got:\n{}",
            v
        );
        assert!(
            v.contains("\\wire ") && v.contains("\\reg ") && v.contains("\\task "),
            "all references to escaped identifiers must use escaped form, got:\n{}",
            v
        );
    }

    #[test]
    fn test_parser_rejects_unknown_cast_type() {
        // Hardened contract (t27#1940): the bogus cast type is now a
        // hard compile error, not a silently-dropped statement.
        let src = r#"module BadCast {
    pub fn f(x: u8) -> u8 {
        return x as widget
    }
}"#;
        assert!(Compiler::compile_verilog(src).is_err(), "bogus cast must fail to compile");
    }

    #[test]
    fn test_hir_debug_output() {
        let src = spec_source("ParityTest6");
        let result = Compiler::debug_hir(&src);
        assert!(result.is_ok(), "Debug HIR failed: {:?}", result.err());
        let debug = result.unwrap();
        assert!(debug.contains("ParityTest6"));
    }

    #[test]
    fn test_full_toolchain_spec() {
        let src = r#"module ToolchainTest {
    pub const WIDTH : u32 = 8
    pub fn mul2(x: u32) -> u32 {
        return x + x
    }
}"#;
        let ast = Compiler::parse_ast(src).unwrap();
        let hir = AstToHir::convert(&ast).unwrap();
        assert!(hir.validate().is_empty());
        let direct = Compiler::compile_verilog(src).unwrap();
        let via_hir = Compiler::compile_verilog_hir(src).unwrap();
        assert!(direct.contains("ToolchainTest"));
        assert!(via_hir.contains("ToolchainTest"));

        let mut opt = HirOptimizer::new();
        let mut hir_opt = AstToHir::convert(&ast).unwrap();
        opt.optimize(&mut hir_opt);
        let res = opt.resource_estimate(&hir_opt);
        let board = HirBoardResources::xc7a100t();
        assert!(res.luts < board.luts);

        let constraint = TimingConstraint::from_mhz("sys", 100);
        let timing = TimingModel::analyze_module(&hir_opt, &constraint);

        let power = PowerModel::estimate_module(&hir_opt, 100, 12);
        assert!(power.total_mw > 0);

        let mut fp = Floorplan::new("toolchain", "xc7a100t");
        fp.auto_floorplan(&hir_opt);
    }
}

/// Dedicated negative-tests gate for the parser/cast contract.
///
/// `parse_cast_target_type` validates the base type of an `as` cast, and the
/// function-body parser uses statement-level error recovery
/// (`recover_to_stmt_boundary`): a malformed statement is DROPPED and the body
/// is left `// TODO: implement` rather than aborting the whole compile. That
/// recovery is deliberate, but it makes parser rejections silent. These tests
/// turn the silent recovery into an explicit, checked contract: for each
/// malformed source we assert the bogus token NEVER reaches codegen and the
/// offending statement is dropped (body left unimplemented) -- not that the
/// compile fails. Each case is documented as `source -> expected outcome`.
#[cfg(test)]
mod tests_compiler_rejects {
    use super::*;

    /// Helper: compile and return the emitted Verilog. Recovery means the
    /// compile still succeeds even for malformed bodies, so `unwrap()` is safe
    /// and lets us inspect exactly what (did not) reach codegen.
    fn emit(src: &str) -> String {
        Compiler::compile_verilog(src)
            .unwrap_or_else(|e| panic!("compile_verilog failed unexpectedly: {}", e))
    }

    /// Assert the recovered function body is left unimplemented and the bogus
    /// token never leaked into codegen.
    fn assert_dropped(v: &str, fn_name: &str, bogus_tokens: &[&str]) {
        assert!(
            v.contains("// TODO: implement"),
            "recovered body should be left unimplemented, got:\n{}",
            v
        );
        assert!(
            !v.contains(&format!("{} = ", fn_name)),
            "the rejected statement must be dropped, not lowered (no `{} = `), got:\n{}",
            fn_name,
            v
        );
        for tok in bogus_tokens {
            assert!(
                !v.contains(tok),
                "bogus token `{}` must never reach codegen, got:\n{}",
                tok,
                v
            );
        }
    }

    // Case 1: unknown cast type. `x as widget` -> the type is not in
    // VALID_CAST_TYPES, so the statement is dropped; `widget` never emitted.
    #[test]
    fn rejects_unknown_cast_type() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module RejUnknownCast {
    pub fn f(x: u8) -> u8 {
        return x as widget
    }
}"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }

    // Case 2: `as` with no type at all. `x as` (followed by `}`) -> the cast
    // parser hits a non-identifier and errors; statement dropped.
    #[test]
    fn rejects_cast_with_no_type() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module RejNoType {
    pub fn g(x: u8) -> u8 {
        return x as
    }
}"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }

    // Case 3: invalid width. `u3` is not a real integer width and is not in
    // VALID_CAST_TYPES -> rejected; `u3` never reaches codegen.
    #[test]
    fn rejects_invalid_width_u3() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module RejBadWidth {
    pub fn h(x: u8) -> u8 {
        return x as u3
    }
}"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }

    // Case 4: nested cast where the inner target is invalid. `(x as widget) as
    // u8` -> the inner `widget` is rejected, so the whole statement is dropped;
    // neither `widget` nor a lowered assignment may appear.
    #[test]
    fn rejects_nested_cast_with_inner_error() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module RejNestedCast {
    pub fn k(x: u8) -> u8 {
        return (x as widget) as u8
    }
}"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }

    // Case 5 (contrast / guard against over-rejection): a VALID cast still
    // lowers correctly, proving the gate rejects only malformed input and does
    // not regress the happy path.
    #[test]
    fn accepts_valid_cast_as_control() {
        let v = emit(
            r#"module AcceptValidCast {
    pub fn ok(x: u8) -> u32 {
        return x as u32
    }
}"#,
        );
        assert!(
            v.contains("ok = x;"),
            "valid widening cast must still lower to the operand, got:\n{}",
            v
        );
        assert!(
            !v.contains("// TODO: implement"),
            "valid cast body must NOT be dropped, got:\n{}",
            v
        );
    }

    // -----------------------------------------------------------------------
    // Variant K: extend the contract beyond casts. The parser/codegen reacts to
    // malformed input in three distinct, empirically-observed ways; each is
    // pinned here so a future change that alters the behavior fails loudly.
    //
    //   (a) DROP-TO-TODO   -- an expression that fails mid-parse triggers
    //                         statement-level recovery; the statement is dropped
    //                         and the body is left `// TODO: implement`.
    //   (b) HARD ERROR     -- a malformation the *module* parser cannot recover
    //                         from (unterminated module, value-less const)
    //                         aborts the whole compile with Err.
    //   (c) SILENT LEAK    -- a stray token that still lexes as an identifier is
    //                         accepted as a bare no-op statement and leaks into
    //                         codegen. This is a KNOWN GAP, not a guarantee; the
    //                         test characterizes the current behavior so the gap
    //                         is visible and a future fix is detected.
    // -----------------------------------------------------------------------

    /// Helper: compile and return Ok(verilog) or the Err string, without
    /// panicking, so module-level hard errors can be asserted directly.
    fn try_emit(src: &str) -> Result<String, String> {
        Compiler::compile_verilog(src)
    }

    // (a) Unclosed parenthesis in a return expression -> drop-to-TODO.
    #[test]
    fn rejects_unclosed_paren() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module RejUnclosedParen {
    pub fn f(x: u8) -> u8 {
        return (x + 1
    }
}"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }

    // (a) Malformed binary expression (`x + * 2`) -> drop-to-TODO.
    #[test]
    fn rejects_malformed_binop() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module RejBadBinop {
    pub fn g(x: u8) -> u8 {
        return x + * 2
    }
}"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }

    // (b) Unterminated module (missing closing brace) -> HARD compile error.
    #[test]
    fn rejects_unterminated_module() {
        let r = try_emit(
            r#"module RejUnterminated {
    pub fn f(x: u8) -> u8 {
        return x
    }"#,
        );
        assert!(
            r.is_err(),
            "an unterminated module must fail to compile, got Ok:\n{:?}",
            r
        );
    }

    // (b) Const declaration with no value (`const W : u32 =`) -> HARD error.
    #[test]
    fn rejects_const_without_value() {
        let r = try_emit(r#"module RejBadConst { pub const W : u32 = }"#);
        assert!(
            r.is_err(),
            "a value-less const must fail to compile, got Ok:\n{:?}",
            r
        );
    }

    // (c) GAP CLOSED (#1110 -> #1115): a stray token that still lexes as an
    // identifier (`frobnicate x`) used to be accepted as a bare no-op statement
    // and LEAK into codegen as `frobnicate;`. The bare-expression branch in
    // `parse_body_stmt` now rejects a dangling token after an expression, so the
    // malformed statement triggers statement-level recovery and the body is
    // dropped to `// TODO: implement` -- the bogus `frobnicate` never reaches
    // codegen. This was a characterization test for the known gap; with the gap
    // closed it is now a rejection assertion (renamed accordingly).
    #[test]
    fn rejects_stray_ident() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module GapStrayIdent {
    pub fn k(x: u8) -> u8 {
        frobnicate x
        return x
    }
}"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }
    // -----------------------------------------------------------------------
    // Variant Q: extend the negative-test contract from the statement level
    // (variants K/M, inside function bodies) UP to the module/declaration
    // level. The top-level declaration parser reacts to malformed input in the
    // SAME three empirically-observed ways as the statement parser, so the
    // contract is symmetric and pinned here:
    //
    //   (a) DROP-RECOVERY  -- a malformed top-level item that still lexes as
    //                         identifiers (an unknown leading token, or a `fn`
    //                         with no body) is skipped by
    //                         `skip_to_next_top_level()`; the parser RESYNCS to
    //                         the next valid declaration and the module still
    //                         compiles. The bogus tokens never reach codegen,
    //                         and a VALID declaration that follows is still
    //                         parsed -- proving recovery, not truncation.
    //   (b) HARD ERROR     -- garbage that does NOT lex as a skippable
    //                         declaration token (a stray `@` between decls)
    //                         cannot be resynced; it propagates to the module's
    //                         closing-brace expectation and aborts the whole
    //                         compile with Err.
    //   (c) PERMISSIVE     -- the declaration parser intentionally accepts some
    //                         shapes WITHOUT error: an empty module body, and
    //                         two modules that share a name (no dedup check).
    //                         These are characterized, not asserted-against, so
    //                         that if a future change adds rejection the test
    //                         fails loudly and the decision is made on purpose.
    //
    // All outcomes below were observed empirically before being asserted.
    // -----------------------------------------------------------------------

    /// Helper: assert a bogus top-level token was dropped during recovery and
    /// never leaked into codegen, while the module skeleton still emitted.
    fn assert_decl_dropped(v: &str, module_name: &str, bogus_tokens: &[&str]) {
        assert!(
            v.contains(&format!("module {} (", module_name)),
            "the module skeleton must still emit after declaration recovery, got:\n{}",
            v
        );
        for tok in bogus_tokens {
            assert!(
                !v.contains(tok),
                "bogus top-level token `{}` must never reach codegen, got:\n{}",
                tok,
                v
            );
        }
    }

    // (a) Unknown leading top-level token (`gibberish foo`) -> the declaration
    // parser errors, `skip_to_next_top_level()` drops the bogus tokens, and the
    // module still compiles. Neither bogus identifier reaches codegen.
    #[test]
    fn rejects_unknown_top_level_token() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module QUnknownDecl { gibberish foo }"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }

    // (a) DROP-RECOVERY that RESYNCS: a bogus leading token is dropped, then a
    // VALID `const` declaration that follows it is still parsed and lowered.
    // This proves `skip_to_next_top_level()` resynchronizes rather than aborts
    // or truncates the rest of the module.
    #[test]
    fn recovers_to_next_decl_after_unknown_token() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module QResync { zzzbogus pub const KEEP : u32 = 99 }"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }

    // (a) A `fn` declaration with no body (`pub fn f(x: u8) -> u8` with no
    // `{ ... }`) is dropped at the declaration level; the function name never
    // reaches codegen and the module skeleton still emits.
    #[test]
    fn rejects_fn_declaration_without_body() {
        // Hardened contract (t27#1940): a malformed statement/declaration
        // is a COMPILE ERROR, not a silent drop.
        let r = try_emit(
            r#"module QNoBody { pub fn weirdfn(x: u8) -> u8 }"#,
        );
        assert!(r.is_err(), "malformed input must fail to compile, got Ok");
    }

    // (b) A stray token that does not lex as a skippable declaration start
    // (`@` between two consts) cannot be resynced and aborts the whole compile
    // with a HARD error -- the same class as an unterminated module.
    #[test]
    fn rejects_unrecoverable_garbage_between_decls() {
        let r = try_emit(r#"module QGarbage { pub const A : u32 = 1 @ pub const B : u32 = 2 }"#);
        assert!(
            r.is_err(),
            "unrecoverable garbage between declarations must fail to compile, got Ok:\n{:?}",
            r
        );
    }

    // (c) PERMISSIVE characterization: an empty module body compiles without
    // error and emits a valid (port-only) skeleton. Pinned so that adding a
    // "modules must be non-empty" rule later is a deliberate, test-visible
    // decision rather than a silent change.
    #[test]
    fn accepts_empty_module_body_characterization() {
        let v = emit(r#"module QEmpty { }"#);
        assert!(
            v.contains("module QEmpty ("),
            "an empty module is currently accepted and must still emit, got:\n{}",
            v
        );
    }

    // (c) PERMISSIVE characterization: two modules sharing the same name are
    // both accepted today (there is no duplicate-name check). Pinned as current
    // behavior, not endorsed -- a future dedup pass should flip this test.
    #[test]
    fn accepts_duplicate_module_names_characterization() {
        let r = try_emit(
            r#"module QDup { pub const A : u32 = 1 } module QDup { pub const B : u32 = 2 }"#,
        );
        assert!(
            r.is_ok(),
            "duplicate module names are currently accepted (no dedup check), got Err:\n{:?}",
            r
        );
    }

    // -----------------------------------------------------------------------
    // Variant T: positive control set, the mirror of variants K/M/Q. Those
    // pin what the parser REJECTS or recovers from; this pins what it ACCEPTS
    // and lowers, so the negative gate cannot silently start over-rejecting
    // valid input (the same role `accepts_valid_cast_as_control` plays for the
    // cast tests, lifted to the module/declaration level). Every assertion was
    // confirmed empirically against the current lowering before being written.
    // -----------------------------------------------------------------------

    // (T) Multiple `const` declarations in one module all lower to parameters.
    #[test]
    fn accepts_multiple_consts() {
        let v = emit(r#"module TMultiConst { pub const A : u32 = 7 pub const B : u32 = 9 }"#);
        assert!(
            v.contains("A = 7") && v.contains("B = 9"),
            "both consts must lower to parameters, got:\n{}",
            v
        );
        assert!(
            !v.contains("// TODO: implement"),
            "a valid module must not be dropped, got:\n{}",
            v
        );
    }

    // (T) A `fn` WITH a body lowers its operand (contrast with variant Q's
    // `rejects_fn_declaration_without_body`, where the body-less form is dropped).
    #[test]
    fn accepts_fn_with_body() {
        let v = emit(r#"module TFnBody { pub fn id(x: u8) -> u8 { return x } }"#);
        assert!(
            v.contains("id = x"),
            "a function with a body must lower its operand, got:\n{}",
            v
        );
        assert!(
            !v.contains("// TODO: implement"),
            "a valid function body must not be dropped, got:\n{}",
            v
        );
    }

    // (T) A module mixing a `const` and a `fn` lowers both -- declaration kinds
    // do not interfere with each other on the happy path.
    #[test]
    fn accepts_mixed_const_and_fn() {
        let v = emit(r#"module TMixed { pub const W : u32 = 4 pub fn id(x: u8) -> u8 { return x } }"#);
        assert!(
            v.contains("W = 4") && v.contains("id = x"),
            "both the const and the fn must lower, got:\n{}",
            v
        );
    }

    // (T) A `struct` declaration is accepted without error and without dropping
    // the module (it is metadata, not a Verilog assign, so we assert acceptance
    // and a clean -- non-TODO -- emit rather than a specific lowered token).
    #[test]
    fn accepts_struct_declaration() {
        let v = emit(r#"module TStruct { pub struct Pt { x: u8, y: u8 } }"#);
        assert!(
            v.contains("module TStruct ("),
            "a module with a struct decl must still emit, got:\n{}",
            v
        );
        assert!(
            !v.contains("// TODO: implement"),
            "a valid struct decl must not drop the module, got:\n{}",
            v
        );
    }

    // (T) CHARACTERIZATION of the multi-module surface. Variant Q pinned that two
    // top-level modules compile WITHOUT error; this records the *lowering* side of
    // that fact: only the FIRST module is emitted to Verilog (exactly one `module`
    // keyword, the second module's body does not appear). This is current
    // behavior, not an endorsement -- if multi-module emission is added later this
    // test must be updated deliberately.
    #[test]
    fn lowers_only_first_of_two_modules_characterization() {
        let v = emit(r#"module TFirst { pub const A : u32 = 1 } module TSecond { pub const B : u32 = 2 }"#);
        assert!(
            v.contains("module TFirst ("),
            "the first module must be emitted, got:\n{}",
            v
        );
        // Counting the substring "module " counted the comment
        // "this module cannot move a value across its boundary" as a second
        // module. The emitted Verilog was right the whole time -- one module,
        // TFirst -- and the ruler was wrong. Count DECLARATIONS: a line whose
        // first token is `module`.
        assert_eq!(
            v.lines()
                .filter(|l| l.trim_start().starts_with("module "))
                .count(),
            1,
            "only the first module is currently lowered (one `module` keyword), got:\n{}",
            v
        );
        assert!(
            !v.contains("TSecond"),
            "the second module is not currently lowered, got:\n{}",
            v
        );
    }

    // -----------------------------------------------------------------------
    // Variant X (#969 audit, expression/cast layer). Where #1123 (Q) pinned
    // declaration-level rejection and #1130 (T) pinned declaration-level
    // acceptance, this set pins EXPRESSION-LEVEL lowering: the exact Verilog a
    // valid return-expression lowers to. Each assertion was written by first
    // observing the current generator output, then locking it in -- so a future
    // change to expression codegen fails loudly rather than silently. These
    // characterize CURRENT behavior, they do not endorse or prescribe it.
    // -----------------------------------------------------------------------

    // A single binary add lowers to a parenthesized Verilog expression.
    #[test]
    fn lowers_binop_add_characterization() {
        let v = emit(r#"module XBin { pub fn add(x: u8) -> u8 { return x + 1 } }"#);
        assert!(
            v.contains("add = (x + 1);"),
            "a binary add should lower to `add = (x + 1);`, got:\n{}",
            v
        );
        assert!(
            !v.contains("// TODO: implement"),
            "a valid binop body must not be dropped, got:\n{}",
            v
        );
    }

    // A chained add is left-associative and fully parenthesized.
    #[test]
    fn lowers_chained_binop_left_assoc_characterization() {
        let v = emit(r#"module XChain { pub fn f(x: u8) -> u8 { return x + 1 + 2 } }"#);
        assert!(
            v.contains("f = ((x + 1) + 2);"),
            "a chained add should lower left-associatively to `((x + 1) + 2)`, got:\n{}",
            v
        );
    }

    // A redundant parenthesis around a bare operand is stripped on lowering.
    #[test]
    fn lowers_redundant_paren_to_operand_characterization() {
        let v = emit(r#"module XParen { pub fn f(x: u8) -> u8 { return (x) } }"#);
        assert!(
            v.contains("f = x;"),
            "`return (x)` should lower to the bare operand `f = x;`, got:\n{}",
            v
        );
    }

    // An identity-width cast (`x as u8` for a u8) lowers to the operand with no
    // width-change machinery and no dropped body.
    #[test]
    fn lowers_identity_cast_to_operand_characterization() {
        let v = emit(r#"module XIdc { pub fn f(x: u8) -> u8 { return x as u8 } }"#);
        assert!(
            v.contains("f = x;"),
            "an identity cast should lower to the operand `f = x;`, got:\n{}",
            v
        );
        assert!(
            !v.contains("// TODO: implement"),
            "an identity cast must not drop the body, got:\n{}",
            v
        );
    }

    // #1401: `let` is now an accepted synonym for `const` (immutable local),
    // so a `let` binding before the return is lowered as a proper local
    // declaration rather than falling back to the unimplemented stub. This
    // deliberately replaces the former GAP-characterization test
    // (`let_binding_falls_back_to_todo_characterization`), per its own note
    // that it must be updated once `let` lowering was added.
    #[test]
    fn let_binding_is_lowered_1401() {
        let v = emit(r#"module XLet { pub fn f(x: u8) -> u8 { let y = x return y } }"#);
        assert!(
            !v.contains("// TODO: implement"),
            "a `let` binding must no longer fall back to the unimplemented stub, got:\n{}",
            v
        );
        assert!(
            v.contains("reg") && v.contains("y = x"),
            "a `let y = x` binding must lower to a local declaration and assignment, got:\n{}",
            v
        );
    }
}

#[cfg(test)]
mod tests_hir_partition {
    use super::*;

    #[test]
    fn test_fpga_node() {
        let n = FpgaNode::arty_a7("fpga0");
        assert_eq!(n.name, "fpga0");
        assert_eq!(n.device, "xc7a100t");
        assert_eq!(n.luts, 63400);
    }

    #[test]
    fn test_lvds_link() {
        let l = InterFpgaLink::lvds(0, 1, 8);
        assert_eq!(l.fpga_a, 0);
        assert_eq!(l.bandwidth_mbps(), 8000);
    }

    #[test]
    fn test_serdes_link() {
        let l = InterFpgaLink::serdes(0, 1);
        assert_eq!(l.protocol, 1);
        assert_eq!(l.bandwidth_mbps(), 25000);
    }

    #[test]
    fn test_assignment() {
        let a = PartitionAssign {
            module_name: "uart".into(),
            fpga_idx: 0,
            luts: 200,
            ffs: 100,
            bram18: 1,
            dsp48: 0,
        };
        assert_eq!(a.module_name, "uart");
        assert_eq!(a.fpga_idx, 0);
    }

    #[test]
    fn test_partition_ok() {
        let r = PartitionResult::ok(2, 5, 1, 8000);
        assert_eq!(r.num_fpgas, 2);
        assert!(r.balanced);
        assert!(r.passed());
    }

    #[test]
    fn test_partition_fail() {
        let r = PartitionResult::fail(1);
        assert!(!r.passed());
    }

    #[test]
    fn test_total_bandwidth() {
        let mut p = HirPartitioner::new();
        p.add_link(InterFpgaLink::lvds(0, 1, 8));
        p.add_link(InterFpgaLink::lvds(1, 2, 4));
        assert_eq!(p.total_bandwidth(), 12000);
    }

    #[test]
    fn test_fpga_util() {
        let n = FpgaNode::arty_a7("fpga0");
        assert_eq!(n.util(31700), 50);
    }

    #[test]
    fn test_fpga_remaining() {
        let n = FpgaNode::arty_a7("fpga0");
        assert_eq!(n.remaining(10000), 53400);
    }

    #[test]
    fn test_fpga_remaining_over() {
        let n = FpgaNode::arty_a7("fpga0");
        assert_eq!(n.remaining(100000), 0);
    }

    #[test]
    fn test_validate_node_ok() {
        let n = FpgaNode::arty_a7("fpga0");
        assert!(n.validate().is_empty());
    }

    #[test]
    fn test_validate_node_empty() {
        let n = FpgaNode {
            name: String::new(),
            device: "xc7a100t".into(),
            luts: 0,
            ffs: 0,
            bram18: 0,
            dsp48: 0,
            io_pins: 0,
        };
        assert!(!n.validate().is_empty());
    }

    #[test]
    fn test_auto_partition_single_fpga() {
        let mut p = HirPartitioner::new();
        p.add_fpga(FpgaNode::arty_a7("fpga0"));
        let modules = vec![
            ("uart".into(), 200u32, 100u32, 1u32, 0u32),
            ("spi".into(), 150u32, 80u32, 0u32, 0u32),
            ("bram_ctrl".into(), 100u32, 50u32, 10u32, 0u32),
        ];
        let result = p.auto_partition(&modules);
        assert!(result.passed());
        assert_eq!(result.num_fpgas, 1);
        assert_eq!(result.num_assignments, 3);
    }

    #[test]
    fn test_auto_partition_multi_fpga() {
        let mut p = HirPartitioner::new();
        p.add_fpga(FpgaNode::arty_a7("fpga0"));
        p.add_fpga(FpgaNode::arty_a7("fpga1"));
        p.add_link(InterFpgaLink::lvds(0, 1, 8));
        let modules = vec![
            ("uart".into(), 200u32, 100u32, 1u32, 0u32),
            ("spi".into(), 150u32, 80u32, 0u32, 0u32),
            ("gf16_accel".into(), 3000u32, 1500u32, 3u32, 8u32),
            ("ternary_core".into(), 11500u32, 5000u32, 3u32, 5u32),
            ("bram_ctrl".into(), 100u32, 50u32, 10u32, 0u32),
            ("apb_bridge".into(), 300u32, 200u32, 0u32, 0u32),
        ];
        let result = p.auto_partition(&modules);
        assert!(result.passed());
        assert_eq!(result.num_fpgas, 2);
        assert_eq!(result.num_assignments, 6);
        assert_eq!(result.total_bandwidth_mbps, 8000);
    }

    #[test]
    fn test_partition_no_fpgas() {
        let mut p = HirPartitioner::new();
        let modules = vec![("uart".into(), 200u32, 100u32, 1u32, 0u32)];
        let result = p.auto_partition(&modules);
        assert!(!result.passed());
    }

    #[test]
    fn test_fpga_usage() {
        let mut p = HirPartitioner::new();
        p.add_fpga(FpgaNode::arty_a7("fpga0"));
        p.assign("uart", 0, 200, 100, 1, 0);
        p.assign("spi", 0, 150, 80, 0, 0);
        let (luts, ffs, bram, dsp) = p.fpga_usage(0);
        assert_eq!(luts, 350);
        assert_eq!(ffs, 180);
        assert_eq!(bram, 1);
        assert_eq!(dsp, 0);
    }

    #[test]
    fn test_does_not_fit() {
        let mut p = HirPartitioner::new();
        p.add_fpga(FpgaNode::arty_a7("fpga0"));
        assert!(!p.assign("huge", 0, 999999, 0, 0, 0));
    }
}

#[cfg(test)]
mod tests_hir_router {
    use super::*;

    #[test]
    fn test_data_edge() {
        let e = ConnEdge::data("a", "b", 32);
        assert_eq!(e.kind, ConnEdgeKind::Data);
        assert_eq!(e.bit_width, 32);
    }

    #[test]
    fn test_clock_edge() {
        let e = ConnEdge::clock("pll", "core");
        assert_eq!(e.kind, ConnEdgeKind::Clock);
        assert_eq!(e.bit_width, 1);
    }

    #[test]
    fn test_fanout_info() {
        let f = FanoutInfo {
            signal: "data_bus".into(),
            fanout: 8,
            total_bits: 32,
        };
        assert_eq!(f.fanout, 8);
        assert!(!f.is_high_fanout());
        assert!(!f.is_clock_network());
    }

    #[test]
    fn test_high_fanout() {
        let f = FanoutInfo {
            signal: "big".into(),
            fanout: 20,
            total_bits: 1,
        };
        assert!(f.is_high_fanout());
    }

    #[test]
    fn test_clock_network() {
        let f = FanoutInfo {
            signal: "clk".into(),
            fanout: 50,
            total_bits: 1,
        };
        assert!(f.is_clock_network());
    }

    #[test]
    fn test_wire_length_local() {
        assert_eq!(RouteModel::est_wire_length(2), 500);
    }
    #[test]
    fn test_wire_length_medium() {
        assert_eq!(RouteModel::est_wire_length(8), 2000);
    }
    #[test]
    fn test_wire_length_long() {
        assert_eq!(RouteModel::est_wire_length(32), 5000);
    }
    #[test]
    fn test_wire_length_zero() {
        assert_eq!(RouteModel::est_wire_length(0), 0);
    }

    #[test]
    fn test_congestion() {
        assert_eq!(RouteModel::est_congestion(1000, 10), 100);
    }
    #[test]
    fn test_congestion_zero_area() {
        assert_eq!(RouteModel::est_congestion(1000, 0), 0);
    }

    #[test]
    fn test_route_passed() {
        let r = RouteEstimate {
            total_nets: 100,
            total_wire_length_um: 50000,
            avg_wire_length_um: 500,
            max_fanout: 10,
            congestion_score: 20,
            needs_global_buf: false,
        };
        assert!(r.passed());
    }

    #[test]
    fn test_route_failed() {
        let r = RouteEstimate {
            total_nets: 1000,
            total_wire_length_um: 500000,
            avg_wire_length_um: 500,
            max_fanout: 50,
            congestion_score: 90,
            needs_global_buf: true,
        };
        assert!(!r.passed());
    }

    #[test]
    fn test_router_analyze_fanout() {
        let mut router = HirRouter::new();
        router.add_edge(ConnEdge::data("src", "d1", 8));
        router.add_edge(ConnEdge::data("src", "d2", 8));
        router.add_edge(ConnEdge::data("src", "d3", 8));
        router.add_edge(ConnEdge::data("other", "d4", 1));
        router.analyze_fanout();
        assert_eq!(router.fanouts.len(), 2);
        assert_eq!(router.fanouts[0].signal, "src");
        assert_eq!(router.fanouts[0].fanout, 3);
    }

    #[test]
    fn test_analyze_module_routing() {
        let mut soc = HirModule::new("route_test");
        soc.ports.push(HirPort {
            name: "clk".into(),
            dir: HwPortDir::Input,
            ty: HwType::Clock,
        });
        soc.ports.push(HirPort {
            name: "data_in".into(),
            dir: HwPortDir::Input,
            ty: HwType::UInt(32),
        });
        soc.ports.push(HirPort {
            name: "data_out".into(),
            dir: HwPortDir::Output,
            ty: HwType::UInt(32),
        });
        soc.signals.push(HirSignal {
            name: "counter".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: "0".into(),
        });
        soc.assigns.push(HirAssign {
            target: "data_out".into(),
            value: "counter".into(),
        });

        let est = HirRouter::analyze_module(&soc);
        assert!(est.total_nets > 0);
        assert!(est.total_wire_length_um > 0);
    }
}

#[cfg(test)]
mod tests_hir_dft {
    use super::*;

    #[test]
    fn test_scan_chain() {
        let c = ScanChain::new("core_chain", 100);
        assert_eq!(c.num_regs, 100);
        assert_eq!(c.chain_length_bits, 3200);
        assert_eq!(c.cycles(), 3210);
        assert_eq!(c.bytes(), 400);
    }

    #[test]
    fn test_memory_bist() {
        let b = BistCtrl::memory("bram_bist", 8);
        assert_eq!(b.kind, BistKind::Memory);
        assert_eq!(b.patterns, 8);
        assert_eq!(b.cycles(), 16);
    }

    #[test]
    fn test_logic_bist() {
        let b = BistCtrl::logic("logic_bist", 16);
        assert_eq!(b.kind, BistKind::Logic);
    }

    #[test]
    fn test_bist_coverage_full() {
        let b = BistCtrl::memory("b", 100);
        assert_eq!(b.coverage(100), 100);
    }

    #[test]
    fn test_bist_coverage_partial() {
        let b = BistCtrl::memory("b", 50);
        assert_eq!(b.coverage(200), 25);
    }

    #[test]
    fn test_bist_coverage_zero() {
        let b = BistCtrl::memory("b", 10);
        assert_eq!(b.coverage(0), 100);
    }

    #[test]
    fn test_jtag_tap() {
        let t = JtagTap::new("main_tap", 8, 0x12345678);
        assert_eq!(t.ir_width, 8);
        assert_eq!(t.num_dr_regs, 3);
        assert_eq!(t.bypass_code, 0xFF);
        assert_eq!(t.total_bits(), 104);
    }

    #[test]
    fn test_test_coverage() {
        let c = TestCoverage::new(95, 90, 85);
        assert_eq!(c.scan_coverage, 95);
        assert_eq!(c.total_coverage, 90);
    }

    #[test]
    fn test_coverage_acceptable() {
        let c = TestCoverage::new(95, 95, 90);
        assert!(c.is_acceptable());
    }

    #[test]
    fn test_coverage_not_acceptable() {
        let c = TestCoverage::new(80, 80, 80);
        assert!(!c.is_acceptable());
    }

    #[test]
    fn test_validate_chain_ok() {
        assert!(ScanChain::new("ok", 10).validate().is_empty());
    }

    #[test]
    fn test_validate_chain_empty() {
        let c = ScanChain {
            name: String::new(),
            num_regs: 0,
            chain_length_bits: 0,
        };
        assert!(!c.validate().is_empty());
    }

    #[test]
    fn test_validate_bist_ok() {
        assert!(BistCtrl::memory("ok", 8).validate().is_empty());
    }

    #[test]
    fn test_validate_tap_ok() {
        assert!(JtagTap::new("ok", 4, 0).validate().is_empty());
    }

    #[test]
    fn test_hir_dft_full() {
        let mut dft = HirDft::new();
        dft.add_scan_chain("core", 500);
        dft.add_scan_chain("io", 100);
        dft.add_memory_bist("bram_bist", 8);
        dft.add_logic_bist("logic_bist", 16);
        dft.set_jtag(JtagTap::new("main_tap", 8, 0x27DE_0123));
        assert_eq!(dft.total_scan_regs(), 600);
        assert!(dft.total_scan_cycles() > 0);
        assert!(dft.total_bist_cycles() > 0);
        assert!(dft.est_test_time_cycles() > 0);
        let cov = dft.coverage_estimate();
        assert!(cov.scan_coverage > 0);
        assert!(cov.bist_coverage > 0);
        assert!(dft.jtag_tap.is_some());
        assert!(dft.validate().is_empty());
    }
}

#[cfg(test)]
mod tests_hir_cts {
    use super::*;

    #[test]
    fn test_pll_config() {
        let p = PllConfig::new("sys_pll", 100, 200);
        assert_eq!(p.input_mhz, 100);
        assert_eq!(p.output_mhz, 200);
        assert_eq!(p.period_ps(), 5_000_000);
    }

    #[test]
    fn test_bufg() {
        let b = ClockBuffer::bufg("clk_buf");
        assert_eq!(b.delay_ps, 100);
        assert_eq!(b.fanout, 32);
    }

    #[test]
    fn test_bufh() {
        let b = ClockBuffer::bufh("clk_h");
        assert_eq!(b.delay_ps, 50);
        assert_eq!(b.fanout, 16);
    }

    #[test]
    fn test_clock_tree() {
        let t = ClockTree::new("clk", 2, 5);
        assert_eq!(t.root, "clk");
        assert_eq!(t.num_levels, 2);
        assert_eq!(t.total_buffers, 5);
        assert_eq!(t.tree_delay_ps(100), 200);
        assert!(t.skew_ok(200));
        assert!(!t.skew_ok(50));
    }

    #[test]
    fn test_cts_report_passed() {
        let r = CtsReport {
            num_clocks: 2,
            num_plls: 1,
            total_buffers: 10,
            worst_skew_ps: 80,
            worst_latency_ps: 300,
            has_violations: false,
        };
        assert!(r.passed());
    }

    #[test]
    fn test_est_buffers_one() {
        assert_eq!(CtsModel::est_buffers_needed(10), 1);
    }
    #[test]
    fn test_est_buffers_many() {
        assert_eq!(CtsModel::est_buffers_needed(100), 7);
    }
    #[test]
    fn test_est_tree_levels_one() {
        assert_eq!(CtsModel::est_tree_levels(10), 1);
    }
    #[test]
    fn test_est_tree_levels_two() {
        assert_eq!(CtsModel::est_tree_levels(100), 2);
    }
    #[test]
    fn test_est_tree_levels_three() {
        assert_eq!(CtsModel::est_tree_levels(500), 3);
    }

    #[test]
    fn test_validate_pll_ok() {
        assert!(PllConfig::new("ok", 100, 200).validate().is_empty());
    }

    #[test]
    fn test_validate_pll_empty() {
        let p = PllConfig {
            name: String::new(),
            input_mhz: 100,
            output_mhz: 0,
            multiply: 1,
            divide: 1,
            jitter_ps: 50,
        };
        assert!(!p.validate().is_empty());
    }

    #[test]
    fn test_hir_cts_full() {
        let mut cts = HirCts::new();
        cts.add_pll(PllConfig::new("sys_pll", 100, 200));
        cts.add_pll(PllConfig::new("io_pll", 100, 50));
        cts.build_tree("clk", 64);
        cts.build_tree("clk_io", 16);
        let report = cts.report();
        assert_eq!(report.num_clocks, 2);
        assert_eq!(report.num_plls, 2);
        assert!(report.total_buffers >= 2);
        assert!(report.passed());
        assert!(cts.validate().is_empty());
    }
}

#[cfg(test)]
mod tests_hir_reset {
    use super::*;
    #[test]
    fn test_reset_sync() {
        let rs = ResetSynchronizer::new("sys_sync", 3, "ext", "sys");
        assert_eq!(rs.num_stages, 3);
        assert!(rs.meta_stability_mttf_ps(10000) > 0);
        assert_eq!(rs.latency_ps(10000), 30000);
        assert!(rs.validate().is_empty());
    }
    #[test]
    fn test_reset_sync_zero_stages() {
        let rs = ResetSynchronizer {
            name: String::new(),
            num_stages: 0,
            input_clock: "a".into(),
            output_clock: "b".into(),
            async_assert: true,
        };
        assert!(!rs.validate().is_empty());
    }
    #[test]
    fn test_reset_domain() {
        let mut rd = ResetDomain::new("sys_rst", "sys_clk", true);
        rd.add_sync(ResetSynchronizer::new("s1", 2, "ext", "sys"));
        assert_eq!(rd.sync_chains.len(), 1);
        assert!(rd.polarity_active_low);
    }
}

#[cfg(test)]
mod tests_hir_retiming {
    use super::*;
    #[test]
    fn test_forward_retime() {
        let op = RetimingOp::forward("comb_a", "out_reg", 1);
        assert!(op.direction_forward);
        assert_eq!(op.registers_moved, 1);
    }
    #[test]
    fn test_backward_retime() {
        let op = RetimingOp::backward("in_reg", "comb_b", 2);
        assert!(!op.direction_forward);
    }
    #[test]
    fn test_retimer_improvement() {
        let mut rt = HirRetimer::new();
        rt.original_crit_ps = 10000;
        rt.retimed_crit_ps = 8000;
        assert_eq!(rt.improvement_percent(), 20);
    }
    #[test]
    fn test_retimer_fmax() {
        let mut rt = HirRetimer::new();
        rt.original_crit_ps = 10000;
        rt.retimed_crit_ps = 5000;
        let imp = rt.fmax_improvement();
        assert!(imp > 0);
    }
    #[test]
    fn test_retimer_no_improvement() {
        let rt = HirRetimer::new();
        assert_eq!(rt.improvement_percent(), 0);
    }
}

#[cfg(test)]
mod tests_hir_config_reg {
    use super::*;
    #[test]
    fn test_rw_reg() {
        let r = ConfigReg::rw("ctrl", 0, 32, 0);
        assert!(r.writable);
        assert_eq!(r.reset_value, 0);
    }
    #[test]
    fn test_ro_reg() {
        let r = ConfigReg::ro("status", 32, 16);
        assert!(!r.writable);
    }
    #[test]
    fn test_config_block() {
        let mut cb = HirConfigBlock::new("uart_cfg", 0x1000);
        cb.add_rw("ctrl", 32, 0);
        cb.add_rw("div", 16, 0);
        cb.add_ro("status", 32);
        assert_eq!(cb.registers.len(), 3);
        assert!(cb.total_bytes() > 0);
        assert!(cb.validate().is_empty());
    }
    #[test]
    fn test_config_block_empty_name() {
        let cb = HirConfigBlock::new("", 0);
        assert!(!cb.validate().is_empty());
    }
}

#[cfg(test)]
mod tests_hir_irq {
    use super::*;
    #[test]
    fn test_level_irq() {
        let src = IrqSource::level("uart_rx", 1, 5);
        assert!(!src.edge_triggered);
        assert_eq!(src.priority, 5);
    }
    #[test]
    fn test_edge_irq() {
        let src = IrqSource::edge("timer", 2, 3);
        assert!(src.edge_triggered);
    }
    #[test]
    fn test_irq_ctrl() {
        let mut ic = HirInterruptCtrl::new("nvic", 8);
        ic.add_level_irq("uart", 0, 4);
        ic.add_edge_irq("timer", 1, 2);
        ic.add_level_irq("spi", 2, 6);
        assert_eq!(ic.sources.len(), 3);
        assert_eq!(ic.pending_count(), 3);
        let hp = ic.highest_priority().unwrap();
        assert_eq!(hp.name, "timer");
        assert!(ic.validate().is_empty());
    }
    #[test]
    fn test_irq_ctrl_empty() {
        let ic = HirInterruptCtrl::new("", 8);
        assert!(!ic.validate().is_empty());
    }
}

#[cfg(test)]
mod tests_hir_dma {
    use super::*;
    #[test]
    fn test_single_transfer() {
        let ch = DmaChannel::single("ch0", 0, 0x1000, 0x2000, 64);
        assert_eq!(ch.kind, DmaTransferKind::Single);
        assert!(ch.transfer_cycles() > 0);
    }
    #[test]
    fn test_burst_transfer() {
        let ch = DmaChannel::burst("ch0", 0, 0x1000, 0x2000, 256, 16);
        assert_eq!(ch.kind, DmaTransferKind::Burst);
        assert!(ch.transfer_cycles() > 0);
        assert!(ch.bandwidth_mbps(100) > 0);
    }
    #[test]
    fn test_dma_engine() {
        let mut dma = HirDmaEngine::new("sys_dma", 32);
        dma.add_single("ch0", 0x1000, 0x2000, 128);
        dma.add_burst("ch1", 0x3000, 0x4000, 512, 16);
        assert_eq!(dma.channels.len(), 2);
        assert!(dma.total_transfer_cycles() > 0);
        assert_eq!(dma.total_bytes(), 640);
        assert!(dma.validate().is_empty());
    }
    #[test]
    fn test_dma_empty_name() {
        let dma = HirDmaEngine::new("", 0);
        assert!(!dma.validate().is_empty());
    }
    #[test]
    fn test_dma_bandwidth() {
        let ch = DmaChannel::burst("ch", 0, 0, 0, 1024, 16);
        let bw = ch.bandwidth_mbps(100);
        assert!(bw > 0);
    }
    #[test]
    fn test_dma_zero_burst() {
        let ch = DmaChannel {
            name: "ch".into(),
            index: 0,
            src_addr: 0,
            dst_addr: 0,
            length_bytes: 100,
            kind: DmaTransferKind::Burst,
            burst_size: 0,
        };
        assert_eq!(ch.transfer_cycles(), 0);
    }
}

#[cfg(test)]
mod tests_hir_crossopt {
    use super::*;

    #[test]
    fn test_pass_zero() {
        let p = CrossOptPass::empty();
        assert_eq!(p.num_modules, 0);
        assert_eq!(p.total_improvements(), 0);
        assert!(!p.has_improvements());
    }

    #[test]
    fn test_pass_result() {
        let p = CrossOptPass::new("const_prop", 3, 10, 5, 2);
        assert_eq!(p.name, "const_prop");
        assert_eq!(p.total_improvements(), 17);
        assert!(p.has_improvements());
    }

    #[test]
    fn test_improvement_density() {
        let p = CrossOptPass::new("opt", 5, 20, 10, 5);
        assert_eq!(p.improvement_density(), 7);
    }

    #[test]
    fn test_report() {
        let r = CrossOptReport::new(3, 30, 15, 5, 10);
        assert_eq!(r.total_passes, 3);
        assert_eq!(r.total_optimizations(), 50);
        assert!(r.is_effective());
    }

    #[test]
    fn test_report_empty() {
        let r = CrossOptReport::new(0, 0, 0, 0, 0);
        assert!(!r.is_effective());
    }

    #[test]
    fn test_cross_optimize_modules() {
        let mut m1 = HirModule::new("mod_a");
        m1.signals.push(HirSignal {
            name: "unused_x".into(),
            kind: HwSignalKind::Wire,
            ty: HwType::UInt(8),
            reset_value: "0".into(),
        });
        m1.assigns.push(HirAssign {
            target: "const_a".into(),
            value: "42".into(),
        });
        let mut m2 = HirModule::new("mod_b");
        m2.signals.push(HirSignal {
            name: "used_y".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(16),
            reset_value: "0".into(),
        });
        let mut opt = HirCrossOptimizer::new();
        let pass = opt.run_pass(&mut [m1, m2]);
        assert!(pass.num_modules == 2);
        let report = opt.report();
        assert!(report.total_passes >= 1);
    }
}

#[cfg(test)]
mod tests_hir_bootrom {
    use super::*;

    #[test]
    fn test_boot_stage() {
        let s = BootStage::new("fsbl", 0, 4096, 0);
        assert_eq!(s.name, "fsbl");
        assert_eq!(s.end(), 4096);
    }

    #[test]
    fn test_boot_config() {
        let c = BootConfig::new("trinity_boot", 32768);
        assert_eq!(c.rom_size, 32768);
        assert!(c.has_integrity_check);
        assert_eq!(c.end(), 32768);
    }

    #[test]
    fn test_validate_ok() {
        assert!(BootConfig::new("ok", 4096).validate().is_empty());
    }

    #[test]
    fn test_validate_empty() {
        let c = BootConfig {
            name: String::new(),
            rom_base: 0,
            rom_size: 0,
            has_integrity_check: true,
            has_chain_loader: true,
        };
        assert!(!c.validate().is_empty());
    }

    #[test]
    fn test_fits_yes() {
        let c = BootConfig::new("test", 8192);
        let stages = vec![
            BootStage::new("s1", 0, 4096, 0),
            BootStage::new("s2", 1, 2048, 4096),
        ];
        assert!(c.fits(&stages));
    }

    #[test]
    fn test_fits_no() {
        let c = BootConfig::new("test", 1024);
        let stages = vec![BootStage::new("s1", 0, 4096, 0)];
        assert!(!c.fits(&stages));
    }
}

#[cfg(test)]
mod tests_hir_watchdog {
    use super::*;

    #[test]
    fn test_wdt_basic() {
        let w = WatchdogConfig::new("sys_wdt", 1000000);
        assert_eq!(w.timeout_cycles, 1000000);
        assert!(w.generate_reset);
        assert!(w.generate_interrupt);
    }

    #[test]
    fn test_wdt_windowed() {
        let w = WatchdogConfig::windowed("wdt", 1000, 200, 800);
        assert_eq!(w.window_open, 200);
        assert_eq!(w.window_close, 800);
        assert!(w.in_window(500));
        assert!(!w.in_window(100));
    }

    #[test]
    fn test_wdt_timeout_ns() {
        let w = WatchdogConfig::new("wdt", 1000);
        assert_eq!(w.timeout_ns(10), 10000);
    }

    #[test]
    fn test_validate_ok() {
        assert!(WatchdogConfig::new("ok", 100).validate().is_empty());
    }
    #[test]
    fn test_validate_zero() {
        assert!(!WatchdogConfig::new("ok", 0).validate().is_empty());
    }
}

#[cfg(test)]
mod tests_hir_memmap {
    use super::*;

    #[test]
    fn test_memmap_entry() {
        let e = MemMapEntry::rom("boot", 0, 4096);
        assert_eq!(e.end(), 4096);
        assert!(e.contains(0));
        assert!(e.contains(4095));
        assert!(!e.contains(4096));
        assert!(!e.writable);
    }

    #[test]
    fn test_ram_entry() {
        let e = MemMapEntry::ram("main", 0x1000, 8192);
        assert!(e.readable);
        assert!(e.writable);
    }

    #[test]
    fn test_memmap_lookup() {
        let mut mm = HirMemMap::new();
        mm.add_rom("boot", 0, 4096);
        mm.add_ram("main", 0x1000, 8192);
        mm.add_periph("uart", 0x4000, 256);
        assert_eq!(mm.lookup(0).unwrap().name, "boot");
        assert_eq!(mm.lookup(0x2000).unwrap().name, "main");
        assert_eq!(mm.lookup(0x4010).unwrap().name, "uart");
        assert!(mm.lookup(0xFFFF).is_none());
    }

    #[test]
    fn test_memmap_no_overlaps() {
        let mut mm = HirMemMap::new();
        mm.add_rom("boot", 0, 4096);
        mm.add_ram("main", 0x1000, 4096);
        assert!(mm.check_overlaps().is_empty());
    }

    #[test]
    fn test_memmap_overlaps() {
        let mut mm = HirMemMap::new();
        mm.add_ram("a", 0, 4096);
        mm.add_ram("b", 2000, 4096);
        assert_eq!(mm.check_overlaps().len(), 1);
    }

    #[test]
    fn test_total_size() {
        let mut mm = HirMemMap::new();
        mm.add_rom("boot", 0, 4096);
        mm.add_ram("main", 0x1000, 8192);
        assert_eq!(mm.total_size(), 12288);
    }
}

#[cfg(test)]
mod tests_hir_serdes {
    use super::*;

    #[test]
    fn test_serdes_config() {
        let s = SerDesConfig::new("sfp0", 4, 6250);
        assert_eq!(s.lanes, 4);
        assert_eq!(s.total_bandwidth_gbps(), 25000);
        assert!(s.validate().is_empty());
    }

    #[test]
    fn test_serdes_empty() {
        let s = SerDesConfig {
            name: String::new(),
            lanes: 0,
            line_rate_gbps: 0,
            data_width: 32,
            encoding: "8b10b".into(),
        };
        assert!(!s.validate().is_empty());
    }

    #[test]
    fn test_serdes_throughput() {
        let s = SerDesConfig::new("sfp", 2, 10000);
        assert!(s.throughput_bytes_per_sec() > 0);
    }
}

#[cfg(test)]
mod tests_hir_build_orchestrator {
    use super::*;

    #[test]
    fn test_empty() {
        let b = HirBuildOrchestrator::new();
        assert_eq!(b.step_count(), 0);
    }

    #[test]
    fn test_add_step() {
        let mut b = HirBuildOrchestrator::new();
        b.add_step("synthesize", "yosys", "top.v", "synth.json", 30000);
        assert_eq!(b.step_count(), 1);
        assert_eq!(b.total_estimated_ms, 30000);
        assert!(b.has_step("synthesize"));
    }

    #[test]
    fn test_standard_flow() {
        let mut b = HirBuildOrchestrator::new();
        b.standard_fpga_flow();
        assert_eq!(b.step_count(), 4);
        assert!(b.has_step("synthesize"));
        assert!(b.has_step("place_route"));
        assert!(b.has_step("fasm_gen"));
        assert!(b.has_step("bitstream"));
        assert!(b.total_estimated_ms > 0);
    }
}

#[cfg(test)]
mod tests_mega_integration {
    use super::*;

    #[test]
    fn test_complete_fpga_toolchain() {
        let mut soc = HirModule::new("TrinitySoC_Full");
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
        soc.signals.push(HirSignal {
            name: "counter".into(),
            kind: HwSignalKind::Reg,
            ty: HwType::UInt(32),
            reset_value: "0".into(),
        });
        soc.assigns.push(HirAssign {
            target: "led".into(),
            value: "counter[27]".into(),
        });
        let mut bram = HirMemory::new_bram("prog_mem", 4096, 32);
        bram.add_read_port("fetch");
        soc.memories.push(bram);
        soc.clock_domains
            .push(HirClockDomain::new("sys", "ext", 100_000_000));
        soc.fifos.push(HirFifo::new_sync("tx_fifo", 16, 8));
        soc.bus_ports
            .push(HirBusPort::axi4_lite_slave("ctrl", 32, 32));
        let mut apb = HirApbBridge::new("apb", 32, 32, 4);
        apb.add_peripheral("uart0", 0x1000, 256, 0);
        soc.apb_bridges.push(apb);
        let mut gf16 = HirGf16Accel::full("gf16", 8, 16);
        gf16.add_mac_unit("mac0", 32, 2);
        soc.gf16_accels.push(gf16);
        let mut tc = HirTernaryCore::basic("tri").with_regfile(HirTernaryRegFile::new("rf"));
        tc.add_pipeline_stage("IF", 1, false);
        tc.add_pipeline_stage("EX", 2, true);
        tc.add_pipeline_stage("WB", 1, false);
        tc.add_alu_op("gf_mul", 16, 3, true);
        soc.ternary_cores.push(tc);
        soc.formal_config = Some(HirFormalConfig::new(
            "soc_props",
            "TrinitySoC_Full",
            "clk",
            "rst_n",
        ));

        assert!(soc.validate().is_empty());

        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&soc);
        let verilog = emitter.into_string();
        assert!(verilog.contains("module TrinitySoC_Full"));

        let mut opt = HirOptimizer::new();
        opt.optimize(&mut soc);
        let res = opt.resource_estimate(&soc);
        assert!(res.luts > 0 || res.bram18 > 0);

        let timing = TimingModel::analyze_module(&soc, &TimingConstraint::from_mhz("sys", 100));
        let power = PowerModel::estimate_module(&soc, 100, 12);
        assert!(power.total_mw > 0);

        let route = HirRouter::analyze_module(&soc);
        assert!(route.total_nets > 0);

        let mut fp = Floorplan::new("full_soc", "xc7a100t");
        fp.auto_floorplan(&soc);
        assert!(fp.regions.len() >= 2);

        let mut dft = HirDft::new();
        dft.add_scan_chain("soc_chain", 500);
        dft.add_memory_bist("bram_bist", 8);
        dft.set_jtag(JtagTap::new("tap", 8, 0x27DE_0123));
        assert!(dft.validate().is_empty());

        let mut cts = HirCts::new();
        cts.add_pll(PllConfig::new("sys_pll", 100, 200));
        cts.build_tree("clk", 32);
        assert!(cts.report().passed());

        let mut memmap = HirMemMap::new();
        memmap.add_rom("boot", 0, 4096);
        memmap.add_ram("main", 0x1000, 32768);
        memmap.add_periph("ctrl", 0x4000_0000, 4096);
        assert!(memmap.check_overlaps().is_empty());

        let mut dma = HirDmaEngine::new("sys_dma", 32);
        dma.add_burst("ch0", 0x1000, 0x4000_0000, 1024, 16);
        assert!(dma.validate().is_empty());

        let mut irq = HirInterruptCtrl::new("nvic", 8);
        irq.add_level_irq("uart", 0, 4);
        irq.add_edge_irq("timer", 1, 2);
        assert!(irq.validate().is_empty());

        let wdt = WatchdogConfig::new("sys_wdt", 1_000_000);
        assert!(wdt.validate().is_empty());

        let boot = BootConfig::new("trinity_boot", 32768);
        assert!(boot.validate().is_empty());

        let mut build = HirBuildOrchestrator::new();
        build.standard_fpga_flow();
        assert_eq!(build.step_count(), 4);

        let serdes = SerDesConfig::new("sfp", 2, 6250);
        assert_eq!(serdes.total_bandwidth_gbps(), 12500);

        let mut asm = HirAssembler::new("demo_prog");
        asm.define_symbol("_start", true);
        asm.emit_r(1, 1, 2, 3);
        asm.emit_gf16(16, 1, 2, 3);
        let mut linker = HirLinker::new("_start");
        linker.add_object(&asm);
        let link_result = linker.link();
        assert!(link_result.passed());

        let mut trace = HirVcdTrace::new("t27c full sim");
        trace.add_wire(1, "clk");
        trace.add_reg(32, "pc");
        trace.record(0, "clk", 0);
        trace.record(5000, "clk", 1);
        let vcd = trace.emit_vcd();
        assert!(vcd.contains("$date"));
    }
}
