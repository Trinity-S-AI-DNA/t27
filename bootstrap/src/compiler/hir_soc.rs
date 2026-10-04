use super::*;

#[derive(Debug, Clone)]
pub struct ConfigReg {
    pub name: String,
    pub offset: u32,
    pub width: u32,
    pub reset_value: u32,
    pub writable: bool,
    pub description: String,
}

impl ConfigReg {
    pub fn rw(name: &str, offset: u32, width: u32, reset: u32) -> Self {
        ConfigReg {
            name: name.into(),
            offset,
            width,
            reset_value: reset,
            writable: true,
            description: String::new(),
        }
    }
    pub fn ro(name: &str, offset: u32, width: u32) -> Self {
        ConfigReg {
            name: name.into(),
            offset,
            width,
            reset_value: 0,
            writable: false,
            description: String::new(),
        }
    }
    pub fn byte_offset(&self) -> u32 {
        self.offset / 8
    }
}

#[derive(Debug)]
pub struct HirConfigBlock {
    pub name: String,
    pub base_address: u32,
    pub registers: Vec<ConfigReg>,
}

impl HirConfigBlock {
    pub fn new(name: &str, base: u32) -> Self {
        HirConfigBlock {
            name: name.into(),
            base_address: base,
            registers: Vec::new(),
        }
    }
    pub fn add_rw(&mut self, name: &str, width: u32, reset: u32) {
        let offset = self
            .registers
            .iter()
            .map(|r| r.offset + r.width)
            .max()
            .unwrap_or(0);
        self.registers
            .push(ConfigReg::rw(name, offset, width, reset));
    }
    pub fn add_ro(&mut self, name: &str, width: u32) {
        let offset = self
            .registers
            .iter()
            .map(|r| r.offset + r.width)
            .max()
            .unwrap_or(0);
        self.registers.push(ConfigReg::ro(name, offset, width));
    }
    pub fn total_bytes(&self) -> u32 {
        let total_bits = self.registers.iter().map(|r| r.width).sum::<u32>();
        total_bits.div_ceil(8)
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("config block name empty".into());
        }
        for r in &self.registers {
            if r.name.is_empty() {
                errors.push("reg name empty".into());
            }
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct IrqSource {
    pub name: String,
    pub id: u32,
    pub priority: u32,
    pub edge_triggered: bool,
}

impl IrqSource {
    pub fn level(name: &str, id: u32, priority: u32) -> Self {
        IrqSource {
            name: name.into(),
            id,
            priority,
            edge_triggered: false,
        }
    }
    pub fn edge(name: &str, id: u32, priority: u32) -> Self {
        IrqSource {
            name: name.into(),
            id,
            priority,
            edge_triggered: true,
        }
    }
}

#[derive(Debug)]
pub struct HirInterruptCtrl {
    pub name: String,
    pub sources: Vec<IrqSource>,
    pub num_priorities: u32,
    pub nesting_enabled: bool,
    pub vector_table_base: u32,
}

impl HirInterruptCtrl {
    pub fn new(name: &str, num_priorities: u32) -> Self {
        HirInterruptCtrl {
            name: name.into(),
            sources: Vec::new(),
            num_priorities,
            nesting_enabled: true,
            vector_table_base: 0,
        }
    }
    pub fn add_level_irq(&mut self, name: &str, id: u32, priority: u32) {
        self.sources.push(IrqSource::level(name, id, priority));
    }
    pub fn add_edge_irq(&mut self, name: &str, id: u32, priority: u32) {
        self.sources.push(IrqSource::edge(name, id, priority));
    }
    pub fn highest_priority(&self) -> Option<&IrqSource> {
        self.sources.iter().min_by_key(|s| s.priority)
    }
    pub fn pending_count(&self) -> u32 {
        self.sources.len() as u32
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("irq ctrl name empty".into());
        }
        errors
    }

    pub fn emit_verilog(&self) -> String {
        let mut v = String::new();
        v.push_str(&format!("// Interrupt Controller: {}\n", self.name));
        v.push_str(&format!(
            "// Sources: {}, Priorities: {}\n",
            self.sources.len(),
            self.num_priorities
        ));
        v.push_str(&format!("module irq_{} (\n", self.name));
        v.push_str("    input  wire        clk,\n");
        v.push_str("    input  wire        rst_n,\n");
        for src in &self.sources {
            let trig = if src.edge_triggered { "edge" } else { "level" };
            v.push_str(&format!(
                "    input  wire        irq_{}_{}_{},\n",
                src.name, trig, src.id
            ));
        }
        v.push_str("    output reg  [31:0] irq_vector,\n");
        v.push_str("    output reg         irq_pending\n");
        v.push_str(");\n");
        v.push_str(&format!(
            "    // {} interrupt sources\n",
            self.sources.len()
        ));
        v.push_str("    reg [7:0] irq_priority [0:31];\n");
        v.push_str("    reg [31:0] irq_active;\n");
        v.push_str("    always @(posedge clk or negedge rst_n) begin\n");
        v.push_str("        if (!rst_n) begin\n");
        v.push_str("            irq_active <= 0;\n");
        v.push_str("            irq_vector <= 0;\n");
        v.push_str("            irq_pending <= 0;\n");
        v.push_str("        end else begin\n");
        for src in &self.sources {
            v.push_str(&format!(
                "            if (irq_{}_{}_{}) irq_active[{}] <= 1'b1;\n",
                src.name,
                if src.edge_triggered { "edge" } else { "level" },
                src.id,
                src.id
            ));
        }
        v.push_str("            irq_pending <= |irq_active;\n");
        v.push_str("        end\n");
        v.push_str("    end\n");
        v.push_str("endmodule\n");
        v
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DmaTransferKind {
    Single,
    Burst,
    ScatterGather,
}

#[derive(Debug, Clone)]
pub struct DmaChannel {
    pub name: String,
    pub index: u32,
    pub src_addr: u32,
    pub dst_addr: u32,
    pub length_bytes: u32,
    pub kind: DmaTransferKind,
    pub burst_size: u32,
}

impl DmaChannel {
    pub fn single(name: &str, idx: u32, src: u32, dst: u32, len: u32) -> Self {
        DmaChannel {
            name: name.into(),
            index: idx,
            src_addr: src,
            dst_addr: dst,
            length_bytes: len,
            kind: DmaTransferKind::Single,
            burst_size: 1,
        }
    }
    pub fn burst(name: &str, idx: u32, src: u32, dst: u32, len: u32, burst: u32) -> Self {
        DmaChannel {
            name: name.into(),
            index: idx,
            src_addr: src,
            dst_addr: dst,
            length_bytes: len,
            kind: DmaTransferKind::Burst,
            burst_size: burst,
        }
    }
    pub fn transfer_cycles(&self) -> u32 {
        if self.burst_size == 0 {
            return 0;
        }
        let num_bursts = self.length_bytes.div_ceil(self.burst_size);
        num_bursts * (self.burst_size + 2)
    }
    pub fn bandwidth_mbps(&self, clock_mhz: u32) -> u32 {
        if self.transfer_cycles() == 0 || clock_mhz == 0 {
            return 0;
        }
        ((self.length_bytes as u64 * 8 * clock_mhz as u64) / self.transfer_cycles() as u64) as u32
    }
}

#[derive(Debug)]
pub struct HirDmaEngine {
    pub name: String,
    pub channels: Vec<DmaChannel>,
    pub data_width: u32,
    pub max_burst: u32,
}

impl HirDmaEngine {
    pub fn new(name: &str, data_width: u32) -> Self {
        HirDmaEngine {
            name: name.into(),
            channels: Vec::new(),
            data_width,
            max_burst: 16,
        }
    }
    pub fn add_single(&mut self, name: &str, src: u32, dst: u32, len: u32) {
        let idx = self.channels.len() as u32;
        self.channels
            .push(DmaChannel::single(name, idx, src, dst, len));
    }
    pub fn add_burst(&mut self, name: &str, src: u32, dst: u32, len: u32, burst: u32) {
        let idx = self.channels.len() as u32;
        self.channels
            .push(DmaChannel::burst(name, idx, src, dst, len, burst));
    }
    pub fn total_transfer_cycles(&self) -> u32 {
        self.channels.iter().map(|c| c.transfer_cycles()).sum()
    }
    pub fn total_bytes(&self) -> u32 {
        self.channels.iter().map(|c| c.length_bytes).sum()
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("dma name empty".into());
        }
        if self.data_width == 0 {
            errors.push("data_width zero".into());
        }
        errors
    }

    pub fn emit_verilog(&self) -> String {
        let mut v = String::new();
        v.push_str(&format!(
            "// DMA Engine: {} ({} channels, {}-bit)\n",
            self.name,
            self.channels.len(),
            self.data_width
        ));
        v.push_str(&format!("module dma_{} (\n", self.name));
        v.push_str("    input  wire        clk,\n    input  wire        rst_n,\n");
        v.push_str("    input  wire [31:0] src_addr,\n    input  wire [31:0] dst_addr,\n");
        v.push_str("    input  wire [15:0] xfer_len,\n    output reg         dma_done,\n    output reg         dma_error\n);\n");
        for ch in &self.channels {
            v.push_str(&format!(
                "    // Channel {}: {} bytes\n",
                ch.name, ch.length_bytes
            ));
        }
        v.push_str("    reg [31:0] src_ptr; reg [31:0] dst_ptr; reg [15:0] count; reg active;\n");
        v.push_str("    always @(posedge clk or negedge rst_n) begin\n        if (!rst_n) begin\n            src_ptr <= 0; dst_ptr <= 0; count <= 0; active <= 0; dma_done <= 0; dma_error <= 0;\n        end else if (active) begin\n            if (count >= xfer_len) begin active <= 0; dma_done <= 1; end\n            else count <= count + 1;\n        end\n    end\nendmodule\n");
        v
    }
}

#[derive(Debug, Clone)]
pub struct CrossOptPass {
    pub name: String,
    pub num_modules: u32,
    pub constants_propagated: u32,
    pub dead_signals_removed: u32,
    pub instances_merged: u32,
}

impl CrossOptPass {
    pub fn empty() -> Self {
        CrossOptPass {
            name: "empty".into(),
            num_modules: 0,
            constants_propagated: 0,
            dead_signals_removed: 0,
            instances_merged: 0,
        }
    }
    pub fn new(name: &str, mods: u32, consts: u32, dead: u32, merged: u32) -> Self {
        CrossOptPass {
            name: name.into(),
            num_modules: mods,
            constants_propagated: consts,
            dead_signals_removed: dead,
            instances_merged: merged,
        }
    }
    pub fn total_improvements(&self) -> u32 {
        self.constants_propagated + self.dead_signals_removed + self.instances_merged
    }
    pub fn has_improvements(&self) -> bool {
        self.total_improvements() > 0
    }
    pub fn improvement_density(&self) -> u32 {
        if self.num_modules == 0 {
            return 0;
        }
        self.total_improvements() / self.num_modules
    }
}

#[derive(Debug, Clone)]
pub struct CrossOptReport {
    pub total_passes: u32,
    pub total_constants: u32,
    pub total_dead: u32,
    pub total_merged: u32,
    pub total_modules: u32,
}

impl CrossOptReport {
    pub fn new(passes: u32, consts: u32, dead: u32, merged: u32, mods: u32) -> Self {
        CrossOptReport {
            total_passes: passes,
            total_constants: consts,
            total_dead: dead,
            total_merged: merged,
            total_modules: mods,
        }
    }
    pub fn total_optimizations(&self) -> u32 {
        self.total_constants + self.total_dead + self.total_merged
    }
    pub fn is_effective(&self) -> bool {
        self.total_optimizations() > 0
    }
}

#[derive(Debug)]
pub struct HirCrossOptimizer {
    pub passes: Vec<CrossOptPass>,
}

impl HirCrossOptimizer {
    pub fn new() -> Self {
        HirCrossOptimizer { passes: Vec::new() }
    }

    pub fn run_pass(&mut self, modules: &mut [HirModule]) -> CrossOptPass {
        let n = modules.len() as u32;
        let mut consts: u32 = 0;
        let mut dead: u32 = 0;
        for m in modules.iter_mut() {
            let before = m.signals.len();
            let const_vals: std::collections::HashMap<String, String> = m
                .assigns
                .iter()
                .filter(|a| a.value.parse::<u32>().is_ok())
                .map(|a| (a.target.clone(), a.value.clone()))
                .collect();
            consts += const_vals.len() as u32;
            m.assigns.retain(|a| !const_vals.contains_key(&a.target));
            m.signals.retain(|s| {
                let used_in_assigns = m
                    .assigns
                    .iter()
                    .any(|a| a.value.contains(&s.name) || a.target == s.name);
                let used_in_always = m.always_blocks.iter().any(|ab| {
                    ab.body
                        .iter()
                        .any(|stmt| stmt.target.contains(&s.name) || stmt.value.contains(&s.name))
                });
                let is_port = m.ports.iter().any(|p| p.name == s.name);
                is_port || used_in_assigns || used_in_always
            });
            dead += (before - m.signals.len()) as u32;
        }
        let pass = CrossOptPass::new(&format!("pass_{}", self.passes.len()), n, consts, dead, 0);
        self.passes.push(pass.clone());
        pass
    }

    pub fn report(&self) -> CrossOptReport {
        CrossOptReport::new(
            self.passes.len() as u32,
            self.passes.iter().map(|p| p.constants_propagated).sum(),
            self.passes.iter().map(|p| p.dead_signals_removed).sum(),
            self.passes.iter().map(|p| p.instances_merged).sum(),
            self.passes.iter().map(|p| p.num_modules).max().unwrap_or(0),
        )
    }
}

#[derive(Debug, Clone)]
pub struct BootStage {
    pub name: String,
    pub index: u32,
    pub size_bytes: u32,
    pub entry_addr: u32,
}

impl BootStage {
    pub fn new(name: &str, idx: u32, size: u32, entry: u32) -> Self {
        BootStage {
            name: name.into(),
            index: idx,
            size_bytes: size,
            entry_addr: entry,
        }
    }
    pub fn end(&self) -> u32 {
        self.entry_addr.saturating_add(self.size_bytes)
    }
}

#[derive(Debug, Clone)]
pub struct BootConfig {
    pub name: String,
    pub rom_base: u32,
    pub rom_size: u32,
    pub has_integrity_check: bool,
    pub has_chain_loader: bool,
}

impl BootConfig {
    pub fn new(name: &str, rom_size: u32) -> Self {
        BootConfig {
            name: name.into(),
            rom_base: 0,
            rom_size,
            has_integrity_check: true,
            has_chain_loader: true,
        }
    }
    pub fn end(&self) -> u32 {
        self.rom_base.saturating_add(self.rom_size)
    }
    pub fn fits(&self, stages: &[BootStage]) -> bool {
        let total: u32 = stages.iter().map(|s| s.size_bytes).sum();
        total <= self.rom_size
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("boot config name empty".into());
        }
        if self.rom_size == 0 {
            errors.push("rom_size zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct WatchdogConfig {
    pub name: String,
    pub counter_width: u32,
    pub timeout_cycles: u32,
    pub window_open: u32,
    pub window_close: u32,
    pub generate_reset: bool,
    pub generate_interrupt: bool,
}

impl WatchdogConfig {
    pub fn new(name: &str, timeout: u32) -> Self {
        WatchdogConfig {
            name: name.into(),
            counter_width: 32,
            timeout_cycles: timeout,
            window_open: timeout / 4,
            window_close: timeout * 3 / 4,
            generate_reset: true,
            generate_interrupt: true,
        }
    }
    pub fn windowed(name: &str, timeout: u32, open: u32, close: u32) -> Self {
        WatchdogConfig {
            name: name.into(),
            counter_width: 32,
            timeout_cycles: timeout,
            window_open: open,
            window_close: close,
            generate_reset: true,
            generate_interrupt: true,
        }
    }
    pub fn timeout_ns(&self, clock_ns: u32) -> u64 {
        (self.timeout_cycles as u64) * (clock_ns as u64)
    }
    pub fn in_window(&self, count: u32) -> bool {
        count >= self.window_open && count <= self.window_close
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("wdt name empty".into());
        }
        if self.timeout_cycles == 0 {
            errors.push("timeout zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct MemMapEntry {
    pub name: String,
    pub base: u32,
    pub size: u32,
    pub kind: String,
    pub readable: bool,
    pub writable: bool,
}

impl MemMapEntry {
    pub fn rom(name: &str, base: u32, size: u32) -> Self {
        MemMapEntry {
            name: name.into(),
            base,
            size,
            kind: "rom".into(),
            readable: true,
            writable: false,
        }
    }
    pub fn ram(name: &str, base: u32, size: u32) -> Self {
        MemMapEntry {
            name: name.into(),
            base,
            size,
            kind: "ram".into(),
            readable: true,
            writable: true,
        }
    }
    pub fn peripheral(name: &str, base: u32, size: u32) -> Self {
        MemMapEntry {
            name: name.into(),
            base,
            size,
            kind: "periph".into(),
            readable: true,
            writable: true,
        }
    }
    pub fn end(&self) -> u32 {
        self.base.saturating_add(self.size)
    }
    pub fn contains(&self, addr: u32) -> bool {
        addr >= self.base && addr < self.end()
    }
}

#[derive(Debug)]
pub struct HirMemMap {
    pub entries: Vec<MemMapEntry>,
}

impl HirMemMap {
    pub fn new() -> Self {
        HirMemMap {
            entries: Vec::new(),
        }
    }
    pub fn add_rom(&mut self, name: &str, base: u32, size: u32) {
        self.entries.push(MemMapEntry::rom(name, base, size));
    }
    pub fn add_ram(&mut self, name: &str, base: u32, size: u32) {
        self.entries.push(MemMapEntry::ram(name, base, size));
    }
    pub fn add_periph(&mut self, name: &str, base: u32, size: u32) {
        self.entries.push(MemMapEntry::peripheral(name, base, size));
    }
    pub fn lookup(&self, addr: u32) -> Option<&MemMapEntry> {
        self.entries.iter().find(|e| e.contains(addr))
    }
    pub fn total_size(&self) -> u32 {
        self.entries.iter().map(|e| e.size).sum()
    }
    pub fn check_overlaps(&self) -> Vec<(String, String)> {
        let mut overlaps = Vec::new();
        for i in 0..self.entries.len() {
            for j in (i + 1)..self.entries.len() {
                let a = &self.entries[i];
                let b = &self.entries[j];
                if a.base < b.end() && b.base < a.end() {
                    overlaps.push((a.name.clone(), b.name.clone()));
                }
            }
        }
        overlaps
    }
}

#[derive(Debug, Clone)]
pub struct SerDesConfig {
    pub name: String,
    pub lanes: u32,
    pub line_rate_gbps: u32,
    pub data_width: u32,
    pub encoding: String,
}

impl SerDesConfig {
    pub fn new(name: &str, lanes: u32, rate_gbps: u32) -> Self {
        SerDesConfig {
            name: name.into(),
            lanes,
            line_rate_gbps: rate_gbps,
            data_width: 32,
            encoding: "8b10b".into(),
        }
    }
    pub fn total_bandwidth_gbps(&self) -> u32 {
        self.lanes * self.line_rate_gbps
    }
    pub fn throughput_bytes_per_sec(&self) -> u64 {
        (self.total_bandwidth_gbps() as u64) * 1_000_000_000 / 10 * 8 / 8
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("serdes name empty".into());
        }
        if self.lanes == 0 {
            errors.push("lanes zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct BuildStep {
    pub name: String,
    pub tool: String,
    pub input_file: String,
    pub output_file: String,
    pub duration_estimated_ms: u32,
}

#[derive(Debug)]
pub struct HirBuildOrchestrator {
    pub steps: Vec<BuildStep>,
    pub total_estimated_ms: u32,
}

impl HirBuildOrchestrator {
    pub fn new() -> Self {
        HirBuildOrchestrator {
            steps: Vec::new(),
            total_estimated_ms: 0,
        }
    }

    pub fn add_step(&mut self, name: &str, tool: &str, input: &str, output: &str, est_ms: u32) {
        self.total_estimated_ms += est_ms;
        self.steps.push(BuildStep {
            name: name.into(),
            tool: tool.into(),
            input_file: input.into(),
            output_file: output.into(),
            duration_estimated_ms: est_ms,
        });
    }

    pub fn standard_fpga_flow(&mut self) {
        self.add_step("synthesize", "yosys", "top.v", "synth.json", 30000);
        self.add_step("place_route", "nextpnr", "synth.json", "top.rpt", 60000);
        self.add_step("fasm_gen", "fasm2frames", "top.rpt", "top.frames", 5000);
        self.add_step("bitstream", "frames2bit", "top.frames", "top.bit", 3000);
    }

    pub fn step_count(&self) -> u32 {
        self.steps.len() as u32
    }
    pub fn has_step(&self, name: &str) -> bool {
        self.steps.iter().any(|s| s.name == name)
    }
}
