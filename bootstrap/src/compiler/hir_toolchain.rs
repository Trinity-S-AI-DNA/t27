#[allow(unused_imports)] // this submodule names nothing from its siblings
use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum AsmSectionKind {
    Text,
    Data,
    Bss,
    Rodata,
}

impl AsmSectionKind {
    pub fn from_i8(v: i8) -> Self {
        match v {
            0 => AsmSectionKind::Text,
            1 => AsmSectionKind::Data,
            2 => AsmSectionKind::Bss,
            3 => AsmSectionKind::Rodata,
            _ => AsmSectionKind::Text,
        }
    }
    pub fn to_i8(&self) -> i8 {
        match self {
            AsmSectionKind::Text => 0,
            AsmSectionKind::Data => 1,
            AsmSectionKind::Bss => 2,
            AsmSectionKind::Rodata => 3,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum AsmRelocKind {
    Abs32,
    Rel21,
    Gf16Label,
}

impl AsmRelocKind {
    pub fn from_i8(v: i8) -> Self {
        match v {
            0 => AsmRelocKind::Abs32,
            1 => AsmRelocKind::Rel21,
            2 => AsmRelocKind::Gf16Label,
            _ => AsmRelocKind::Abs32,
        }
    }
    pub fn to_i8(&self) -> i8 {
        match self {
            AsmRelocKind::Abs32 => 0,
            AsmRelocKind::Rel21 => 1,
            AsmRelocKind::Gf16Label => 2,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AssembledInstr {
    pub address: u32,
    pub opcode: u32,
    pub rd: u32,
    pub rs1: u32,
    pub rs2: u32,
    pub imm: u32,
    pub label: String,
    pub is_gf16: bool,
}

impl AssembledInstr {
    pub fn r_type(opcode: u32, rd: u32, rs1: u32, rs2: u32) -> Self {
        AssembledInstr {
            address: 0,
            opcode,
            rd,
            rs1,
            rs2,
            imm: 0,
            label: String::new(),
            is_gf16: false,
        }
    }

    pub fn i_type(opcode: u32, rd: u32, rs1: u32, imm: u32) -> Self {
        AssembledInstr {
            address: 0,
            opcode,
            rd,
            rs1,
            rs2: 0,
            imm,
            label: String::new(),
            is_gf16: false,
        }
    }

    pub fn gf16(opcode: u32, rd: u32, rs1: u32, rs2: u32) -> Self {
        AssembledInstr {
            address: 0,
            opcode,
            rd,
            rs1,
            rs2,
            imm: 0,
            label: String::new(),
            is_gf16: true,
        }
    }

    pub fn is_r_type(&self) -> bool {
        self.imm == 0 && self.rs2 > 0
    }

    pub fn is_i_type(&self) -> bool {
        self.imm > 0
    }

    pub fn is_gf16_instr(&self) -> bool {
        self.is_gf16
    }

    pub fn encode_r_type(&self) -> u32 {
        (self.opcode << 26) | (self.rd << 21) | (self.rs1 << 16) | (self.rs2 << 11)
    }

    pub fn encode_i_type(&self) -> u32 {
        (self.opcode << 26) | (self.rd << 21) | (self.rs1 << 16) | (self.imm & 0xFFFF)
    }

    pub fn encode(&self) -> u32 {
        if self.is_gf16 {
            self.encode_r_type()
        } else if self.is_i_type() {
            self.encode_i_type()
        } else {
            self.encode_r_type()
        }
    }
}

#[derive(Debug, Clone)]
pub struct AsmRelocEntry {
    pub offset: u32,
    pub kind: AsmRelocKind,
    pub symbol: String,
    pub addend: u32,
}

impl AsmRelocEntry {
    pub fn new(offset: u32, kind: AsmRelocKind, symbol: &str, addend: u32) -> Self {
        AsmRelocEntry {
            offset,
            kind,
            symbol: symbol.to_string(),
            addend,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AsmSymbol {
    pub name: String,
    pub address: u32,
    pub size: u32,
    pub section: AsmSectionKind,
    pub is_global: bool,
}

impl AsmSymbol {
    pub fn new(name: &str, address: u32, section: AsmSectionKind, is_global: bool) -> Self {
        AsmSymbol {
            name: name.to_string(),
            address,
            size: 0,
            section,
            is_global,
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("symbol name must not be empty".to_string());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct AsmSection {
    pub name: String,
    pub kind: AsmSectionKind,
    pub base_address: u32,
    pub size: u32,
}

impl AsmSection {
    pub fn text(base: u32) -> Self {
        AsmSection {
            name: ".text".to_string(),
            kind: AsmSectionKind::Text,
            base_address: base,
            size: 0,
        }
    }

    pub fn data(base: u32) -> Self {
        AsmSection {
            name: ".data".to_string(),
            kind: AsmSectionKind::Data,
            base_address: base,
            size: 0,
        }
    }

    pub fn bss(base: u32) -> Self {
        AsmSection {
            name: ".bss".to_string(),
            kind: AsmSectionKind::Bss,
            base_address: base,
            size: 0,
        }
    }

    pub fn rodata(base: u32) -> Self {
        AsmSection {
            name: ".rodata".to_string(),
            kind: AsmSectionKind::Rodata,
            base_address: base,
            size: 0,
        }
    }

    pub fn end(&self) -> u32 {
        self.base_address.saturating_add(self.size)
    }
}

#[derive(Debug, Clone)]
pub struct AsmConfig {
    pub name: String,
    pub text_base: u32,
    pub data_base: u32,
    pub word_size: u32,
    pub has_gf16_ext: bool,
    pub has_ternary_ext: bool,
}

impl AsmConfig {
    pub fn new(name: &str) -> Self {
        AsmConfig {
            name: name.to_string(),
            text_base: 0,
            data_base: 4096,
            word_size: 4,
            has_gf16_ext: true,
            has_ternary_ext: true,
        }
    }

    pub fn instr_count(&self, bytes: u32) -> u32 {
        if self.word_size == 0 {
            return 0;
        }
        bytes / self.word_size
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("assembler config name must not be empty".to_string());
        }
        if self.word_size == 0 {
            errors.push("word size must be positive".to_string());
        }
        errors
    }
}

pub fn align_address(addr: u32, alignment: u32) -> u32 {
    if alignment == 0 {
        return addr;
    }
    let remainder = addr % alignment;
    if remainder == 0 {
        addr
    } else {
        addr + alignment - remainder
    }
}

#[derive(Debug, Clone)]
pub struct HirAssembler {
    pub config: AsmConfig,
    pub sections: Vec<AsmSection>,
    pub instructions: Vec<AssembledInstr>,
    pub symbols: Vec<AsmSymbol>,
    pub relocations: Vec<AsmRelocEntry>,
    pub current_section: usize,
    pub errors: Vec<String>,
}

impl HirAssembler {
    pub fn new(name: &str) -> Self {
        let config = AsmConfig::new(name);
        let text_section = AsmSection::text(config.text_base);
        let data_section = AsmSection::data(config.data_base);
        HirAssembler {
            config,
            sections: vec![text_section, data_section],
            instructions: Vec::new(),
            symbols: Vec::new(),
            relocations: Vec::new(),
            current_section: 0,
            errors: Vec::new(),
        }
    }

    pub fn with_config(config: AsmConfig) -> Self {
        let text_section = AsmSection::text(config.text_base);
        let data_section = AsmSection::data(config.data_base);
        HirAssembler {
            config,
            sections: vec![text_section, data_section],
            instructions: Vec::new(),
            symbols: Vec::new(),
            relocations: Vec::new(),
            current_section: 0,
            errors: Vec::new(),
        }
    }

    pub fn set_section(&mut self, name: &str) -> Result<(), String> {
        for (i, sec) in self.sections.iter().enumerate() {
            if sec.name == name {
                self.current_section = i;
                return Ok(());
            }
        }
        Err(format!("unknown section: {}", name))
    }

    pub fn emit_r(&mut self, opcode: u32, rd: u32, rs1: u32, rs2: u32) -> u32 {
        let section = &self.sections[self.current_section];
        let addr = section.end();
        let mut instr = AssembledInstr::r_type(opcode, rd, rs1, rs2);
        instr.address = addr;
        self.instructions.push(instr);
        self.sections[self.current_section].size += self.config.word_size;
        addr
    }

    pub fn emit_i(&mut self, opcode: u32, rd: u32, rs1: u32, imm: u32) -> u32 {
        let section = &self.sections[self.current_section];
        let addr = section.end();
        let mut instr = AssembledInstr::i_type(opcode, rd, rs1, imm);
        instr.address = addr;
        self.instructions.push(instr);
        self.sections[self.current_section].size += self.config.word_size;
        addr
    }

    pub fn emit_gf16(&mut self, opcode: u32, rd: u32, rs1: u32, rs2: u32) -> u32 {
        let section = &self.sections[self.current_section];
        let addr = section.end();
        let mut instr = AssembledInstr::gf16(opcode, rd, rs1, rs2);
        instr.address = addr;
        self.instructions.push(instr);
        self.sections[self.current_section].size += self.config.word_size;
        addr
    }

    pub fn define_symbol(&mut self, name: &str, is_global: bool) {
        let section = &self.sections[self.current_section];
        let address = section.end();
        let section_kind = section.kind.clone();
        self.symbols
            .push(AsmSymbol::new(name, address, section_kind, is_global));
    }

    pub fn resolve_symbol(&self, name: &str) -> Option<u32> {
        self.symbols
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.address)
    }

    pub fn add_relocation(&mut self, offset: u32, kind: AsmRelocKind, symbol: &str, addend: u32) {
        self.relocations
            .push(AsmRelocEntry::new(offset, kind, symbol, addend));
    }

    pub fn apply_relocations(&mut self) -> Result<u32, String> {
        let mut applied: u32 = 0;
        for reloc in &self.relocations {
            if let Some(addr) = self.resolve_symbol(&reloc.symbol) {
                let resolved = addr.saturating_add(reloc.addend);
                for instr in &mut self.instructions {
                    if instr.address == reloc.offset {
                        instr.imm = resolved & 0xFFFF;
                    }
                }
                applied += 1;
            } else {
                self.errors
                    .push(format!("undefined symbol: {}", reloc.symbol));
            }
        }
        if self.errors.is_empty() {
            Ok(applied)
        } else {
            Err(format!("relocation errors: {}", self.errors.join("; ")))
        }
    }

    pub fn total_bytes(&self) -> u32 {
        self.sections.iter().map(|s| s.size).sum()
    }

    pub fn total_instructions(&self) -> u32 {
        self.instructions.len() as u32
    }

    pub fn encode_all(&self) -> Vec<u32> {
        self.instructions.iter().map(|i| i.encode()).collect()
    }

    pub fn to_binary(&self) -> Vec<u8> {
        let words = self.encode_all();
        let mut bytes = Vec::with_capacity(words.len() * 4);
        for w in &words {
            bytes.extend_from_slice(&w.to_le_bytes());
        }
        bytes
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = self.config.validate();
        for sym in &self.symbols {
            errors.extend(sym.validate());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct TbClockCfg {
    pub period_ns: u32,
    pub duty_cycle: u32,
    pub phase_ns: u32,
}

impl TbClockCfg {
    pub fn new(period_ns: u32) -> Self {
        TbClockCfg {
            period_ns,
            duty_cycle: 50,
            phase_ns: 0,
        }
    }

    pub fn half_period(&self) -> u32 {
        self.period_ns / 2
    }
}

#[derive(Debug, Clone)]
pub struct TbResetCfg {
    pub active_low: bool,
    pub delay_cycles: u32,
    pub duration_cycles: u32,
}

impl TbResetCfg {
    pub fn new(delay: u32, duration: u32) -> Self {
        TbResetCfg {
            active_low: true,
            delay_cycles: delay,
            duration_cycles: duration,
        }
    }

    pub fn reset_end_cycle(&self) -> u32 {
        self.delay_cycles.saturating_add(self.duration_cycles)
    }
}

#[derive(Debug, Clone)]
pub struct TbStimulus {
    pub cycle: u32,
    pub signal: String,
    pub value: u32,
}

impl TbStimulus {
    pub fn new(cycle: u32, signal: &str, value: u32) -> Self {
        TbStimulus {
            cycle,
            signal: signal.to_string(),
            value,
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.signal.is_empty() {
            errors.push("stimulus signal must not be empty".to_string());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct TbCheck {
    pub cycle: u32,
    pub signal: String,
    pub expected: u32,
    pub mask: u32,
}

impl TbCheck {
    pub fn new(cycle: u32, signal: &str, expected: u32) -> Self {
        TbCheck {
            cycle,
            signal: signal.to_string(),
            expected,
            mask: 0xFFFF_FFFF,
        }
    }

    pub fn with_mask(cycle: u32, signal: &str, expected: u32, mask: u32) -> Self {
        TbCheck {
            cycle,
            signal: signal.to_string(),
            expected,
            mask,
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.signal.is_empty() {
            errors.push("check signal must not be empty".to_string());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct TbConfig {
    pub name: String,
    pub dut_name: String,
    pub timescale: String,
    pub max_cycles: u32,
    pub timeout_ns: u32,
    pub fail_fast: bool,
}

impl TbConfig {
    pub fn new(dut: &str, max_cycles: u32) -> Self {
        TbConfig {
            name: "tb".to_string(),
            dut_name: dut.to_string(),
            timescale: "1ns/1ps".to_string(),
            max_cycles,
            timeout_ns: max_cycles * 10,
            fail_fast: true,
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.dut_name.is_empty() {
            errors.push("DUT name must not be empty".to_string());
        }
        if self.max_cycles == 0 {
            errors.push("max_cycles must be positive".to_string());
        }
        errors
    }
}

#[derive(Debug)]
pub struct HirTestbench {
    pub config: TbConfig,
    pub clock: TbClockCfg,
    pub reset: TbResetCfg,
    pub stimuli: Vec<TbStimulus>,
    pub checks: Vec<TbCheck>,
    pub probe_signals: Vec<String>,
}

impl HirTestbench {
    pub fn new(dut: &str, max_cycles: u32, clock_period_ns: u32) -> Self {
        HirTestbench {
            config: TbConfig::new(dut, max_cycles),
            clock: TbClockCfg::new(clock_period_ns),
            reset: TbResetCfg::new(5, 10),
            stimuli: Vec::new(),
            checks: Vec::new(),
            probe_signals: Vec::new(),
        }
    }

    pub fn add_stimulus(&mut self, cycle: u32, signal: &str, value: u32) {
        self.stimuli.push(TbStimulus::new(cycle, signal, value));
    }

    pub fn add_check(&mut self, cycle: u32, signal: &str, expected: u32) {
        self.checks.push(TbCheck::new(cycle, signal, expected));
    }

    pub fn add_check_masked(&mut self, cycle: u32, signal: &str, expected: u32, mask: u32) {
        self.checks
            .push(TbCheck::with_mask(cycle, signal, expected, mask));
    }

    pub fn probe(&mut self, signal: &str) {
        self.probe_signals.push(signal.to_string());
    }

    pub fn total_sim_ns(&self) -> u32 {
        self.clock.period_ns.saturating_mul(self.config.max_cycles)
    }

    pub fn emit_verilog(&self) -> String {
        let mut tb = String::new();
        tb.push_str(&format!("`timescale {}\n\n", self.config.timescale));
        tb.push_str(&format!("module {};\n", self.config.name));

        tb.push_str("    // Clock and reset\n");
        tb.push_str("    reg clk;\n");
        tb.push_str("    reg rst_n;\n\n");

        let dut = &self.config.dut_name;
        tb.push_str("    // DUT instance\n");
        tb.push_str(&format!("    {} uut (\n", dut));
        tb.push_str("        .clk(clk),\n");
        tb.push_str("        .rst_n(rst_n)\n");
        tb.push_str("    );\n\n");

        tb.push_str(&format!(
            "    // Clock generation: period={}ns\n",
            self.clock.period_ns
        ));
        tb.push_str("    initial begin\n");
        tb.push_str("        clk = 0;\n");
        tb.push_str(&format!(
            "        forever #{} clk = ~clk;\n",
            self.clock.half_period()
        ));
        tb.push_str("    end\n\n");

        let reset_val = if self.reset.active_low { "0" } else { "1" };
        let reset_inactive = if self.reset.active_low { "1" } else { "0" };
        let reset_delay_ps = self.reset.delay_cycles * self.clock.period_ns * 1000;
        let reset_dur_ps = self.reset.duration_cycles * self.clock.period_ns * 1000;
        tb.push_str("    // Reset generation\n");
        tb.push_str("    initial begin\n");
        tb.push_str(&format!("        rst_n = {};\n", reset_val));
        tb.push_str(&format!(
            "        #{} rst_n = {};\n",
            reset_delay_ps, reset_inactive
        ));
        tb.push_str(&format!("        #{};\n", reset_dur_ps));
        tb.push_str("    end\n\n");

        if !self.stimuli.is_empty() {
            tb.push_str("    // Stimulus\n");
            tb.push_str("    initial begin\n");
            for s in &self.stimuli {
                let delay_ps = s.cycle * self.clock.period_ns * 1000;
                tb.push_str(&format!(
                    "        #{} uut.{} = {};\n",
                    delay_ps, s.signal, s.value
                ));
            }
            tb.push_str("    end\n\n");
        }

        if !self.checks.is_empty() {
            tb.push_str("    // Checks\n");
            tb.push_str("    initial begin\n");
            for c in &self.checks {
                let delay_ps = c.cycle * self.clock.period_ns * 1000;
                // W49 R-EMIT-1 (issue #921): Verilog `==` binds TIGHTER than
                // `&`, so `signal & MASK == EXPECTED` parses as
                // `signal & (MASK == EXPECTED)` -- a 1-bit AND of `signal`
                // with the comparison result, not the intended masked
                // equality. Wrap the masked load in explicit parentheses so
                // the emitted check is `(signal & MASK) == EXPECTED`.
                tb.push_str(&format!(
                    "        #{} assert((uut.{} & 32'h{:08X}) == 32'h{:08X})\n",
                    delay_ps, c.signal, c.mask, c.expected
                ));
                tb.push_str(&format!(
                    "            else $error(\"CHECK FAIL: {} cycle {} expected {} mask {}\");\n",
                    c.signal, c.cycle, c.expected, c.mask
                ));
            }
            tb.push_str("    end\n\n");
        }

        if !self.probe_signals.is_empty() {
            tb.push_str("    // Probe signals\n");
            for sig in &self.probe_signals {
                tb.push_str(&format!("    wire probe_{};\n", sig));
                tb.push_str(&format!("    assign probe_{} = uut.{};\n", sig, sig));
            }
            tb.push('\n');
        }

        let timeout_ps = self.config.timeout_ns * 1000;
        tb.push_str("    // Timeout watchdog\n");
        tb.push_str("    initial begin\n");
        tb.push_str(&format!("        #{};\n", timeout_ps));
        tb.push_str(&format!(
            "        $display(\"TIMEOUT after {}ns\");\n",
            self.config.timeout_ns
        ));
        tb.push_str(&format!(
            "        $display(\"Simulated {} cycles\");\n",
            self.config.max_cycles
        ));
        tb.push_str("        $finish;\n");
        tb.push_str("    end\n\n");

        tb.push_str("    // Completion\n");
        tb.push_str("    initial begin\n");
        tb.push_str(&format!("        #{};\n", self.total_sim_ns() * 1000));
        tb.push_str("        $display(\"SIM PASSED\");\n");
        tb.push_str("        $finish;\n");
        tb.push_str("    end\n\n");

        tb.push_str("endmodule\n");
        tb
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = self.config.validate();
        for s in &self.stimuli {
            errors.extend(s.validate());
        }
        for c in &self.checks {
            errors.extend(c.validate());
        }
        errors
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum VcdVarKind {
    Wire,
    Reg,
    Integer,
    Parameter,
}

impl VcdVarKind {
    pub fn vcd_str(&self) -> &'static str {
        match self {
            VcdVarKind::Wire => "wire",
            VcdVarKind::Reg => "reg",
            VcdVarKind::Integer => "integer",
            VcdVarKind::Parameter => "parameter",
        }
    }
}

#[derive(Debug, Clone)]
pub struct VcdVar {
    pub kind: VcdVarKind,
    pub size: u32,
    pub name: String,
    pub ident: String,
}

impl VcdVar {
    pub fn wire(size: u32, name: &str, ident: &str) -> Self {
        VcdVar {
            kind: VcdVarKind::Wire,
            size,
            name: name.to_string(),
            ident: ident.to_string(),
        }
    }

    pub fn reg(size: u32, name: &str, ident: &str) -> Self {
        VcdVar {
            kind: VcdVarKind::Reg,
            size,
            name: name.to_string(),
            ident: ident.to_string(),
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("VCD var name must not be empty".to_string());
        }
        if self.ident.is_empty() {
            errors.push("VCD var ident must not be empty".to_string());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct VcdChange {
    pub timestamp_ps: u64,
    pub ident: String,
    pub value: u32,
    pub bit_width: u32,
}

impl VcdChange {
    pub fn new(ts: u64, ident: &str, value: u32, width: u32) -> Self {
        VcdChange {
            timestamp_ps: ts,
            ident: ident.to_string(),
            value,
            bit_width: width,
        }
    }

    pub fn format_binary(&self) -> String {
        if self.bit_width == 1 {
            // VCD scalar value change is `<value><ident>` with no separator
            // (IEEE 1364 VCD). The ident was previously dropped, producing an
            // invalid dump line. Fix for #969.
            format!("{}{}", self.value & 1, self.ident)
        } else {
            format!(
                "b{:0width$b} {}",
                self.value,
                self.ident,
                width = self.bit_width as usize
            )
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.ident.is_empty() {
            errors.push("VCD change ident must not be empty".to_string());
        }
        if self.bit_width == 0 {
            errors.push("VCD change bit_width must be positive".to_string());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct VcdHeader {
    pub date: String,
    pub version: String,
    pub timescale: String,
    pub comment: String,
}

impl VcdHeader {
    pub fn new(version: &str, timescale: &str) -> Self {
        VcdHeader {
            date: "2026-04-10".to_string(),
            version: version.to_string(),
            timescale: timescale.to_string(),
            comment: "T27 Trinity VCD".to_string(),
        }
    }
}

#[derive(Debug)]
pub struct HirVcdTrace {
    pub header: VcdHeader,
    pub variables: Vec<VcdVar>,
    pub changes: Vec<VcdChange>,
    pub end_time_ps: u64,
}

impl HirVcdTrace {
    pub fn new(version: &str) -> Self {
        HirVcdTrace {
            header: VcdHeader::new(version, "1 ps"),
            variables: Vec::new(),
            changes: Vec::new(),
            end_time_ps: 0,
        }
    }

    pub fn add_var(&mut self, kind: VcdVarKind, size: u32, name: &str) {
        let idx = self.variables.len();
        let ident = HirVcdTrace::ident_from_index(idx);
        self.variables.push(VcdVar {
            kind,
            size,
            name: name.to_string(),
            ident,
        });
    }

    pub fn add_wire(&mut self, size: u32, name: &str) {
        self.add_var(VcdVarKind::Wire, size, name);
    }

    pub fn add_reg(&mut self, size: u32, name: &str) {
        self.add_var(VcdVarKind::Reg, size, name);
    }

    pub fn record(&mut self, timestamp_ps: u64, var_name: &str, value: u32) {
        if let Some(var) = self.variables.iter().find(|v| v.name == var_name) {
            let ident = var.ident.clone();
            let width = var.size;
            self.changes
                .push(VcdChange::new(timestamp_ps, &ident, value, width));
            if timestamp_ps > self.end_time_ps {
                self.end_time_ps = timestamp_ps;
            }
        }
    }

    pub fn changes_at(&self, ts: u64) -> u32 {
        self.changes.iter().filter(|c| c.timestamp_ps == ts).count() as u32
    }

    pub fn earliest_timestamp(&self) -> u64 {
        self.changes
            .iter()
            .map(|c| c.timestamp_ps)
            .min()
            .unwrap_or(0)
    }

    pub fn latest_timestamp(&self) -> u64 {
        self.changes
            .iter()
            .map(|c| c.timestamp_ps)
            .max()
            .unwrap_or(0)
    }

    pub fn duration_ps(&self) -> u64 {
        if self.changes.is_empty() {
            return 0;
        }
        self.latest_timestamp()
            .saturating_sub(self.earliest_timestamp())
    }

    pub fn ident_from_index(idx: usize) -> String {
        let mut s = String::new();
        let mut i = idx;
        loop {
            s.push((b'!' + (i % 94) as u8) as char);
            i /= 94;
            if i == 0 {
                break;
            }
        }
        s
    }

    pub fn emit_vcd(&self) -> String {
        let mut vcd = String::new();
        vcd.push_str("$date\n");
        vcd.push_str(&format!("    {}\n", self.header.date));
        vcd.push_str("$end\n");
        vcd.push_str("$version\n");
        vcd.push_str(&format!("    {}\n", self.header.version));
        vcd.push_str("$end\n");
        vcd.push_str("$comment\n");
        vcd.push_str(&format!("    {}\n", self.header.comment));
        vcd.push_str("$end\n");
        vcd.push_str(&format!("$timescale {}\n$end\n", self.header.timescale));
        vcd.push_str("$scope module top $end\n");
        for var in &self.variables {
            vcd.push_str(&format!(
                "$var {} {} {} {} $end\n",
                var.kind.vcd_str(),
                var.size,
                var.ident,
                var.name
            ));
        }
        vcd.push_str("$upscope $end\n");
        vcd.push_str("$enddefinitions $end\n");
        vcd.push_str("$dumpvars\n");
        for var in &self.variables {
            vcd.push_str(&format!("x {}\n", var.ident));
        }
        vcd.push_str("$end\n");
        let mut sorted_changes = self.changes.clone();
        sorted_changes.sort_by_key(|c| c.timestamp_ps);
        let mut last_ts: Option<u64> = None;
        for change in &sorted_changes {
            if last_ts != Some(change.timestamp_ps) {
                vcd.push_str(&format!("#{}\n", change.timestamp_ps));
                last_ts = Some(change.timestamp_ps);
            }
            vcd.push_str(&format!("{}\n", change.format_binary()));
        }
        vcd.push_str(&format!("#{}\n", self.end_time_ps));
        vcd
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        for v in &self.variables {
            errors.extend(v.validate());
        }
        for c in &self.changes {
            errors.extend(c.validate());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct LinkSection {
    pub name: String,
    pub vaddr: u32,
    pub size: u32,
    pub flags: u32,
    pub align: u32,
}

impl LinkSection {
    pub fn text(vaddr: u32, size: u32) -> Self {
        LinkSection {
            name: ".text".into(),
            vaddr,
            size,
            flags: 5,
            align: 4,
        }
    }

    pub fn data(vaddr: u32, size: u32) -> Self {
        LinkSection {
            name: ".data".into(),
            vaddr,
            size,
            flags: 3,
            align: 4,
        }
    }

    pub fn bss(vaddr: u32, size: u32) -> Self {
        LinkSection {
            name: ".bss".into(),
            vaddr,
            size,
            flags: 2,
            align: 4,
        }
    }

    pub fn end(&self) -> u32 {
        self.vaddr.saturating_add(self.size)
    }
}

#[derive(Debug, Clone)]
pub struct LinkedSymbol {
    pub name: String,
    pub value: u32,
    pub size: u32,
    pub section_idx: u32,
    pub bind: u32,
    pub kind: u32,
}

impl LinkedSymbol {
    pub fn new(name: &str, value: u32, section_idx: u32) -> Self {
        LinkedSymbol {
            name: name.to_string(),
            value,
            size: 0,
            section_idx,
            bind: 1,
            kind: 2,
        }
    }

    pub fn is_global(&self) -> bool {
        self.bind == 1
    }

    pub fn is_local(&self) -> bool {
        self.bind == 0
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("symbol name must not be empty".to_string());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct LinkSegment {
    pub kind: u32,
    pub vaddr: u32,
    pub memsz: u32,
    pub filesz: u32,
    pub align: u32,
}

impl LinkSegment {
    pub fn text(vaddr: u32, size: u32) -> Self {
        LinkSegment {
            kind: 1,
            vaddr,
            memsz: size,
            filesz: size,
            align: 4096,
        }
    }

    pub fn data(vaddr: u32, memsz: u32, filesz: u32) -> Self {
        LinkSegment {
            kind: 1,
            vaddr,
            memsz,
            filesz,
            align: 4096,
        }
    }
}

#[derive(Debug, Clone)]
pub struct LinkerConfig {
    pub entry: String,
    pub text_base: u32,
    pub data_base: u32,
    pub stack_size: u32,
    pub heap_size: u32,
    pub output_format: i8,
}

impl LinkerConfig {
    pub fn new(entry: &str) -> Self {
        LinkerConfig {
            entry: entry.to_string(),
            text_base: 0,
            data_base: 4096,
            stack_size: 1024,
            heap_size: 4096,
            output_format: 0,
        }
    }

    pub fn stack_top(&self) -> u32 {
        self.data_base.saturating_add(self.stack_size)
    }

    pub fn heap_start(&self) -> u32 {
        self.data_base
            .saturating_add(self.data_base)
            .saturating_add(self.stack_size)
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.entry.is_empty() {
            errors.push("linker entry must not be empty".to_string());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct LinkResult {
    pub entry_addr: u32,
    pub total_text: u32,
    pub total_data: u32,
    pub total_bss: u32,
    pub num_symbols: u32,
    pub num_segments: u32,
    pub errors: u32,
}

impl LinkResult {
    pub fn ok(entry: u32, text: u32, data: u32, bss: u32) -> Self {
        LinkResult {
            entry_addr: entry,
            total_text: text,
            total_data: data,
            total_bss: bss,
            num_symbols: 0,
            num_segments: 2,
            errors: 0,
        }
    }

    pub fn fail(errors: u32) -> Self {
        LinkResult {
            entry_addr: 0,
            total_text: 0,
            total_data: 0,
            total_bss: 0,
            num_symbols: 0,
            num_segments: 0,
            errors,
        }
    }

    pub fn total_image_size(&self) -> u32 {
        self.total_text
            .saturating_add(self.total_data)
            .saturating_add(self.total_bss)
    }

    pub fn passed(&self) -> bool {
        self.errors == 0
    }
}

#[derive(Debug)]
pub struct HirLinker {
    pub config: LinkerConfig,
    pub sections: Vec<LinkSection>,
    pub symbols: Vec<LinkedSymbol>,
    pub segments: Vec<LinkSegment>,
    pub merged_text: Vec<u32>,
    pub merged_data: Vec<u32>,
}

impl HirLinker {
    pub fn new(entry: &str) -> Self {
        HirLinker {
            config: LinkerConfig::new(entry),
            sections: Vec::new(),
            symbols: Vec::new(),
            segments: Vec::new(),
            merged_text: Vec::new(),
            merged_data: Vec::new(),
        }
    }

    pub fn add_object(&mut self, asm: &HirAssembler) {
        for sym in &asm.symbols {
            self.symbols
                .push(LinkedSymbol::new(&sym.name, sym.address, 0));
        }
        let encoded = asm.encode_all();
        self.merged_text.extend(encoded);
    }

    pub fn link(&mut self) -> LinkResult {
        let errors = self.config.validate();
        if !errors.is_empty() {
            return LinkResult::fail(errors.len() as u32);
        }
        self.sections.push(LinkSection::text(
            self.config.text_base,
            self.merged_text.len() as u32 * 4,
        ));
        self.sections.push(LinkSection::data(
            self.config.data_base,
            self.merged_data.len() as u32 * 4,
        ));

        let text_size = self.merged_text.len() as u32 * 4;
        let data_size = self.merged_data.len() as u32 * 4;

        self.segments
            .push(LinkSegment::text(self.config.text_base, text_size));
        if data_size > 0 {
            self.segments.push(LinkSegment::data(
                self.config.data_base,
                data_size,
                data_size,
            ));
        }

        let entry_addr = self.resolve_entry();
        match entry_addr {
            Some(addr) => LinkResult::ok(addr, text_size, data_size, 0),
            None => LinkResult::fail(1),
        }
    }

    pub fn resolve_entry(&self) -> Option<u32> {
        for sym in &self.symbols {
            if sym.name == self.config.entry {
                return Some(sym.value);
            }
        }
        if self.config.entry == "_start" && !self.merged_text.is_empty() {
            return Some(0);
        }
        None
    }

    pub fn resolve_symbol(&self, name: &str) -> Option<u32> {
        self.symbols
            .iter()
            .find(|s| s.name == name)
            .map(|s| s.value)
    }

    pub fn emit_image(&self) -> Vec<u8> {
        let mut image = Vec::new();
        for w in &self.merged_text {
            image.extend_from_slice(&w.to_le_bytes());
        }
        for w in &self.merged_data {
            image.extend_from_slice(&w.to_le_bytes());
        }
        image
    }

    pub fn emit_hex(&self) -> String {
        let mut hex = String::new();
        hex.push_str("@00000000\n");
        for (i, w) in self.merged_text.iter().enumerate() {
            hex.push_str(&format!("{:08x}", w));
            if (i + 1) % 8 == 0 {
                hex.push('\n');
            } else {
                hex.push(' ');
            }
        }
        if !self.merged_data.is_empty() {
            let data_addr = self.config.data_base;
            hex.push_str(&format!("\n@{:08x}\n", data_addr));
            for (i, w) in self.merged_data.iter().enumerate() {
                hex.push_str(&format!("{:08x}", w));
                if (i + 1) % 8 == 0 {
                    hex.push('\n');
                } else {
                    hex.push(' ');
                }
            }
        }
        hex
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = self.config.validate();
        for sym in &self.symbols {
            errors.extend(sym.validate());
        }
        errors
    }
}
