#[allow(unused_imports)] // this submodule names nothing from its siblings
use super::*;

// ============================================================================
// Hardware IR (HIR) — Phase 0 FPGA foundation
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
// Variant S (#969 dead-code audit, HIR/FPGA grammar layer): the Hardware IR
// node-kind enums below model the full target HDL/FPGA grammar surface
// (clock/reset kinds, edge sensitivity, always-block statement kinds, memory
// kinds, clock-domain-crossing and FIFO strategies). Several variants are not
// yet constructed by the current lowering passes, so each emits a
// `never constructed` dead_code warning -- but they are an intentional,
// spec-complete AST surface kept for the Phase-0 FPGA foundation, not dead
// code. A targeted per-enum allow documents that without removing any variant
// or weakening the type; same conservative annotate-not-delete pattern as the
// #1111 / #1122 host slices. Scoped narrowly to these enums (NOT the file).
#[allow(dead_code)]
pub enum HwType {
    Bits(u32),
    UInt(u32),
    SInt(u32),
    Bool,
    Clock,
    Reset(HwResetKind, HwResetPolarity),
    Vector(Box<HwType>, u32),
    Bundle(Vec<(String, HwType)>),
    Enum(Vec<(String, String)>),
    GF16,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum HwResetKind {
    Async,
    Sync,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum HwResetPolarity {
    ActiveHigh,
    ActiveLow,
}

impl HwType {
    pub fn hw_width(&self) -> u32 {
        match self {
            HwType::Bits(w) | HwType::UInt(w) | HwType::SInt(w) => *w,
            HwType::Bool | HwType::Clock => 1,
            HwType::Reset(_, _) => 1,
            HwType::Vector(elem, len) => elem.hw_width() * len,
            HwType::Bundle(fields) => fields.iter().map(|(_, t)| t.hw_width()).sum(),
            HwType::Enum(variants) => {
                let n = variants.len() as u32;
                if n <= 2 {
                    1
                } else if n <= 4 {
                    2
                } else if n <= 8 {
                    3
                } else if n <= 16 {
                    4
                } else if n <= 32 {
                    5
                } else if n <= 64 {
                    6
                } else {
                    8
                }
            }
            HwType::GF16 => 16,
        }
    }

    pub fn is_signed(&self) -> bool {
        matches!(self, HwType::SInt(_))
    }

    pub fn is_clock_like(&self) -> bool {
        matches!(self, HwType::Clock)
    }

    pub fn is_reset_like(&self) -> bool {
        matches!(self, HwType::Reset(_, _))
    }

    pub fn verilog_range(&self) -> String {
        let w = self.hw_width();
        if w <= 1 {
            String::new()
        } else {
            format!("[{}:0]", w - 1)
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HwPortDir {
    Input,
    Output,
    Inout,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HwSignalKind {
    Wire,
    Reg,
}

#[derive(Debug, Clone)]
pub struct HirPort {
    pub name: String,
    pub dir: HwPortDir,
    pub ty: HwType,
}

#[derive(Debug, Clone)]
pub struct HirSignal {
    pub name: String,
    pub kind: HwSignalKind,
    pub ty: HwType,
    pub reset_value: String,
}

#[derive(Debug, Clone)]
pub struct HirAssign {
    pub target: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum HwEdge {
    Posedge,
    Negedge,
    Comb,
}

#[derive(Debug, Clone)]
pub struct HirAlwaysBlock {
    pub edge: HwEdge,
    pub clock_name: String,
    pub reset_name: String,
    pub body: Vec<HirAlwaysStmt>,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum HirAlwaysStmtKind {
    BlockingAssign,
    NonBlockingAssign,
    IfElse,
    Case,
    ForLoop,
    Block,
}

#[derive(Debug, Clone)]
pub struct HirAlwaysStmt {
    pub kind: HirAlwaysStmtKind,
    pub target: String,
    pub value: String,
    pub condition: String,
    pub body: Vec<HirAlwaysStmt>,
}

#[derive(Debug, Clone)]
pub struct HirInstance {
    pub name: String,
    pub module_name: String,
    pub port_map: Vec<(String, String)>,
    pub param_map: Vec<(String, String)>,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum HwMemKind {
    Bram,
    Dram,
    Rom,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HwMemPortKind {
    Read,
    Write,
    ReadWrite,
}

#[derive(Debug, Clone)]
pub struct HirMemPort {
    pub name: String,
    pub kind: HwMemPortKind,
    pub addr_width: u32,
    pub data_width: u32,
}

#[derive(Debug, Clone)]
pub struct HirMemory {
    pub name: String,
    pub kind: HwMemKind,
    pub depth: u32,
    pub data_width: u32,
    pub addr_width: u32,
    pub ports: Vec<HirMemPort>,
}

impl HirMemory {
    pub fn new_bram(name: &str, depth: u32, data_width: u32) -> Self {
        let addr_width = Self::calc_addr_width(depth);
        HirMemory {
            name: name.to_string(),
            kind: HwMemKind::Bram,
            depth,
            data_width,
            addr_width,
            ports: Vec::new(),
        }
    }

    pub fn new_rom(name: &str, depth: u32, data_width: u32) -> Self {
        let addr_width = Self::calc_addr_width(depth);
        HirMemory {
            name: name.to_string(),
            kind: HwMemKind::Rom,
            depth,
            data_width,
            addr_width,
            ports: Vec::new(),
        }
    }

    pub(crate) fn calc_addr_width(depth: u32) -> u32 {
        if depth <= 1 {
            return 1;
        }
        let mut w = 0u32;
        let mut d = depth;
        while d > 1 {
            w += 1;
            d /= 2;
        }
        w.max(1)
    }

    pub fn add_read_port(&mut self, name: &str) {
        self.ports.push(HirMemPort {
            name: name.to_string(),
            kind: HwMemPortKind::Read,
            addr_width: self.addr_width,
            data_width: self.data_width,
        });
    }

    pub fn add_write_port(&mut self, name: &str) {
        self.ports.push(HirMemPort {
            name: name.to_string(),
            kind: HwMemPortKind::Write,
            addr_width: self.addr_width,
            data_width: self.data_width,
        });
    }

    pub fn has_read(&self) -> bool {
        self.ports
            .iter()
            .any(|p| p.kind == HwMemPortKind::Read || p.kind == HwMemPortKind::ReadWrite)
    }

    pub fn has_write(&self) -> bool {
        self.ports
            .iter()
            .any(|p| p.kind == HwMemPortKind::Write || p.kind == HwMemPortKind::ReadWrite)
    }

    pub fn total_bits(&self) -> u32 {
        self.depth * self.data_width
    }

    pub fn bram18_count(&self) -> u32 {
        let bits = self.total_bits();
        let count = bits / 18432;
        if !bits.is_multiple_of(18432) {
            count + 1
        } else {
            count
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("memory name must not be empty".to_string());
        }
        if self.depth == 0 {
            errors.push(format!("memory '{}' has zero depth", self.name));
        }
        if self.data_width == 0 {
            errors.push(format!("memory '{}' has zero data width", self.name));
        }
        if self.kind == HwMemKind::Rom && self.has_write() {
            errors.push(format!("ROM '{}' cannot have write ports", self.name));
        }
        errors
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HwClkSrcKind {
    External,
    Pll,
    Dcm,
    Mmcm,
}

#[derive(Debug, Clone)]
pub struct HirClkSource {
    pub name: String,
    pub kind: HwClkSrcKind,
    pub freq_hz: u32,
    pub phase_deg: u32,
    pub jitter_ps: u32,
}

#[derive(Debug, Clone)]
pub struct HirClockDomain {
    pub name: String,
    pub source_name: String,
    pub freq_hz: u32,
    pub posedge: bool,
}

impl HirClockDomain {
    pub fn new(name: &str, source: &str, freq_hz: u32) -> Self {
        HirClockDomain {
            name: name.to_string(),
            source_name: source.to_string(),
            freq_hz,
            posedge: true,
        }
    }

    pub fn period_ns(&self) -> u32 {
        if self.freq_hz == 0 {
            return 0;
        }
        1_000_000_000 / self.freq_hz
    }

    pub fn half_period_ns(&self) -> u32 {
        self.period_ns() / 2
    }
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum HwCrossStrategy {
    TwoFlop,
    FifoAsync,
    Handshake,
}

#[derive(Debug, Clone)]
pub struct HirClockCrossing {
    pub src_domain: String,
    pub dst_domain: String,
    pub strategy: HwCrossStrategy,
    pub data_width: u32,
}

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum HwFifoKind {
    Sync,
    Async,
}

#[derive(Debug, Clone)]
pub struct HirFifo {
    pub name: String,
    pub kind: HwFifoKind,
    pub depth: u32,
    pub data_width: u32,
    pub has_almost_empty: bool,
    pub has_almost_full: bool,
    pub almost_empty_threshold: u32,
    pub almost_full_threshold: u32,
}

impl HirFifo {
    pub fn new_sync(name: &str, depth: u32, data_width: u32) -> Self {
        HirFifo {
            name: name.to_string(),
            kind: HwFifoKind::Sync,
            depth,
            data_width,
            has_almost_empty: false,
            has_almost_full: false,
            almost_empty_threshold: 0,
            almost_full_threshold: 0,
        }
    }

    pub fn new_async(name: &str, depth: u32, data_width: u32) -> Self {
        HirFifo {
            name: name.to_string(),
            kind: HwFifoKind::Async,
            depth,
            data_width,
            has_almost_empty: false,
            has_almost_full: false,
            almost_empty_threshold: 0,
            almost_full_threshold: 0,
        }
    }

    pub fn addr_width(&self) -> u32 {
        if self.depth <= 1 {
            return 1;
        }
        let mut w = 0u32;
        let mut d = self.depth;
        while d > 1 {
            w += 1;
            d /= 2;
        }
        w.max(1)
    }

    pub fn total_bits(&self) -> u32 {
        self.depth * self.data_width
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HwBusKind {
    Axi4Lite,
    Axi4Full,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HwBusRole {
    Master,
    Slave,
}

#[derive(Debug, Clone)]
pub struct HirBusPort {
    pub name: String,
    pub kind: HwBusKind,
    pub role: HwBusRole,
    pub addr_width: u32,
    pub data_width: u32,
    pub id_width: u32,
}

impl HirBusPort {
    pub fn axi4_lite_slave(name: &str, addr_width: u32, data_width: u32) -> Self {
        HirBusPort {
            name: name.to_string(),
            kind: HwBusKind::Axi4Lite,
            role: HwBusRole::Slave,
            addr_width,
            data_width,
            id_width: 0,
        }
    }

    pub fn axi4_lite_master(name: &str, addr_width: u32, data_width: u32) -> Self {
        HirBusPort {
            name: name.to_string(),
            kind: HwBusKind::Axi4Lite,
            role: HwBusRole::Master,
            addr_width,
            data_width,
            id_width: 0,
        }
    }

    pub fn axi4_full_slave(name: &str, addr_width: u32, data_width: u32, id_width: u32) -> Self {
        HirBusPort {
            name: name.to_string(),
            kind: HwBusKind::Axi4Full,
            role: HwBusRole::Slave,
            addr_width,
            data_width,
            id_width,
        }
    }

    pub fn axi4_full_master(name: &str, addr_width: u32, data_width: u32, id_width: u32) -> Self {
        HirBusPort {
            name: name.to_string(),
            kind: HwBusKind::Axi4Full,
            role: HwBusRole::Master,
            addr_width,
            data_width,
            id_width,
        }
    }

    pub fn strb_width(&self) -> u32 {
        self.data_width / 8
    }

    pub fn is_lite(&self) -> bool {
        self.kind == HwBusKind::Axi4Lite
    }

    pub fn is_full(&self) -> bool {
        self.kind == HwBusKind::Axi4Full
    }

    pub fn is_slave(&self) -> bool {
        self.role == HwBusRole::Slave
    }

    pub fn is_master(&self) -> bool {
        self.role == HwBusRole::Master
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("bus port name must not be empty".to_string());
        }
        if self.addr_width == 0 {
            errors.push(format!("bus '{}' has zero address width", self.name));
        }
        if self.data_width == 0 {
            errors.push(format!("bus '{}' has zero data width", self.name));
        }
        if !self.data_width.is_multiple_of(8) {
            errors.push(format!(
                "bus '{}' data width {} is not byte-aligned",
                self.name, self.data_width
            ));
        }
        if self.kind == HwBusKind::Axi4Full && self.id_width == 0 {
            errors.push(format!(
                "AXI4-Full bus '{}' must have non-zero ID width",
                self.name
            ));
        }
        errors
    }

    pub fn port_count(&self) -> u32 {
        let mut count = 0u32;
        let has_id = self.id_width > 0;
        let is_lite = self.kind == HwBusKind::Axi4Lite;
        // AW channel: valid, addr, [id], len, size, burst, [cache], [prot], [qos], [region], [lock]
        count += 2; // awvalid, awready
        count += 1; // awaddr
        if has_id {
            count += 1;
        }
        if !is_lite {
            count += 3; // awlen, awsize, awburst
        }
        if !is_lite {
            count += 1; // awcache
        }
        count += 1; // awprot
        if !is_lite {
            count += 1; // awqos
            count += 1; // awregion
            count += 1; // awlock
        }
        // W channel: valid, data, strb, last, ready
        count += 2; // wvalid, wready
        count += 1; // wdata
        count += 1; // wstrb
        if !is_lite {
            count += 1; // wlast
        }
        // B channel: valid, resp, [id], ready
        count += 2; // bvalid, bready
        count += 1; // bresp
        if has_id {
            count += 1;
        }
        // AR channel: valid, addr, [id], len, size, burst, [cache], [prot], [qos], [region], [lock]
        count += 2; // arvalid, arready
        count += 1; // araddr
        if has_id {
            count += 1;
        }
        if !is_lite {
            count += 3; // arlen, arsize, arburst
        }
        if !is_lite {
            count += 1; // arcache
        }
        count += 1; // arprot
        if !is_lite {
            count += 1; // arqos
            count += 1; // arregion
            count += 1; // arlock
        }
        // R channel: valid, data, resp, last, [id], ready
        count += 2; // rvalid, rready
        count += 1; // rdata
        count += 1; // rresp
        if !is_lite {
            count += 1; // rlast
        }
        if has_id {
            count += 1;
        }
        count
    }

    pub fn total_signal_bits(&self) -> u32 {
        let mut bits = 0u32;
        let has_id = self.id_width > 0;
        let is_lite = self.kind == HwBusKind::Axi4Lite;
        // AW
        bits += self.addr_width;
        if has_id {
            bits += self.id_width;
        }
        if !is_lite {
            bits += 8 + 3 + 2 + 4 + 4 + 4 + 1;
        }
        bits += 3; // prot
        bits += 2; // valid/ready
                   // W
        bits += self.data_width + self.strb_width();
        if !is_lite {
            bits += 1;
        }
        bits += 2; // valid/ready
                   // B
        bits += 2;
        if has_id {
            bits += self.id_width;
        }
        bits += 2; // valid/ready
                   // AR
        bits += self.addr_width;
        if has_id {
            bits += self.id_width;
        }
        if !is_lite {
            bits += 8 + 3 + 2 + 4 + 4 + 4 + 1;
        }
        bits += 3;
        bits += 2;
        // R
        bits += self.data_width + 2;
        if !is_lite {
            bits += 1;
        }
        if has_id {
            bits += self.id_width;
        }
        bits += 2;
        bits
    }
}

#[derive(Debug, Clone)]
pub struct HirApbPeriphMap {
    pub name: String,
    pub base_addr: u32,
    pub size: u32,
    pub index: u32,
}

#[derive(Debug, Clone)]
pub struct HirApbBridge {
    pub name: String,
    pub addr_width: u32,
    pub data_width: u32,
    pub num_peripherals: u32,
    pub has_pslverr: bool,
    pub has_pprot: bool,
    pub periph_maps: Vec<HirApbPeriphMap>,
}

impl HirApbBridge {
    pub fn new(name: &str, addr_width: u32, data_width: u32, num_peripherals: u32) -> Self {
        HirApbBridge {
            name: name.to_string(),
            addr_width,
            data_width,
            num_peripherals,
            has_pslverr: false,
            has_pprot: false,
            periph_maps: Vec::new(),
        }
    }

    pub fn with_error_response(mut self) -> Self {
        self.has_pslverr = true;
        self.has_pprot = true;
        self
    }

    pub fn add_peripheral(&mut self, name: &str, base_addr: u32, size: u32, index: u32) {
        self.periph_maps.push(HirApbPeriphMap {
            name: name.to_string(),
            base_addr,
            size,
            index,
        });
    }

    pub fn strb_width(&self) -> u32 {
        self.data_width / 8
    }

    pub fn addr_bits_for_peripherals(&self) -> u32 {
        let mut n = self.num_peripherals;
        if n <= 1 {
            return 0;
        }
        let mut bits = 0u32;
        while n > 1 {
            bits += 1;
            n /= 2;
        }
        bits
    }

    pub fn select_peripheral(&self, addr: u32) -> Option<u32> {
        for m in &self.periph_maps {
            if addr >= m.base_addr && addr < m.base_addr + m.size {
                return Some(m.index);
            }
        }
        None
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("APB bridge name must not be empty".to_string());
        }
        if self.addr_width == 0 {
            errors.push(format!("APB bridge '{}' has zero address width", self.name));
        }
        if self.data_width == 0 {
            errors.push(format!("APB bridge '{}' has zero data width", self.name));
        }
        if !self.data_width.is_multiple_of(8) {
            errors.push(format!(
                "APB bridge '{}' data width {} is not byte-aligned",
                self.name, self.data_width
            ));
        }
        if self.num_peripherals == 0 {
            errors.push(format!(
                "APB bridge '{}' has zero peripheral count",
                self.name
            ));
        }
        errors
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Gf16OpKind {
    Mul,
    Add,
    Mac,
    Dot,
    Fft,
    Ifft,
    Matmul,
    Inverse,
}

#[derive(Debug, Clone)]
pub struct HirGf16MacUnit {
    pub name: String,
    pub accumulator_width: u32,
    pub pipeline_stages: u32,
}

#[derive(Debug, Clone)]
pub struct HirGf16FftConfig {
    pub name: String,
    pub num_points: u32,
    pub radix: u32,
}

impl HirGf16FftConfig {
    pub fn fft_stages(&self) -> u32 {
        let mut n = self.num_points;
        let r = self.radix;
        if r == 0 {
            return 0;
        }
        let mut stages = 0u32;
        while n > 1 {
            stages += 1;
            n /= r;
        }
        stages
    }

    pub fn twiddle_count(&self) -> u32 {
        self.num_points / 2
    }
}

#[derive(Debug, Clone)]
pub struct HirGf16Accel {
    pub name: String,
    pub num_multipliers: u32,
    pub vector_width: u32,
    pub has_mac: bool,
    pub has_fft: bool,
    pub has_dot_product: bool,
    pub has_matmul: bool,
    pub clock_freq_hz: u32,
    pub mac_units: Vec<HirGf16MacUnit>,
    pub fft_config: Option<HirGf16FftConfig>,
}

impl HirGf16Accel {
    pub fn basic(name: &str, num_mult: u32) -> Self {
        HirGf16Accel {
            name: name.to_string(),
            num_multipliers: num_mult,
            vector_width: num_mult,
            has_mac: true,
            has_fft: false,
            has_dot_product: false,
            has_matmul: false,
            clock_freq_hz: 100_000_000,
            mac_units: Vec::new(),
            fft_config: None,
        }
    }

    pub fn full(name: &str, num_mult: u32, vec_width: u32) -> Self {
        HirGf16Accel {
            name: name.to_string(),
            num_multipliers: num_mult,
            vector_width: vec_width,
            has_mac: true,
            has_fft: true,
            has_dot_product: true,
            has_matmul: true,
            clock_freq_hz: 100_000_000,
            mac_units: Vec::new(),
            fft_config: None,
        }
    }

    pub fn add_mac_unit(&mut self, name: &str, acc_width: u32, stages: u32) {
        self.mac_units.push(HirGf16MacUnit {
            name: name.to_string(),
            accumulator_width: acc_width,
            pipeline_stages: stages,
        });
    }

    pub fn set_fft(&mut self, name: &str, num_points: u32, radix: u32) {
        self.fft_config = Some(HirGf16FftConfig {
            name: name.to_string(),
            num_points,
            radix,
        });
    }

    pub fn total_gf16_bits(&self) -> u32 {
        self.num_multipliers * 4
    }

    pub fn mac_unit_count(&self) -> u32 {
        if self.has_mac {
            self.num_multipliers
        } else {
            0
        }
    }

    pub fn dsp48_count(&self) -> u32 {
        self.num_multipliers
    }

    pub fn bram_count(&self) -> u32 {
        let mut count = 0u32;
        if self.has_fft {
            count += self.vector_width / 4;
        }
        if self.has_matmul {
            count += 2;
        }
        count
    }

    pub fn matmul_cycles(&self, n: u32) -> u32 {
        if self.has_matmul && self.num_multipliers > 0 {
            n * n * n / self.num_multipliers
        } else {
            0
        }
    }

    pub fn dot_product_cycles(&self, vec_len: u32) -> u32 {
        if self.has_dot_product && self.num_multipliers > 0 {
            vec_len / self.num_multipliers + 2
        } else {
            0
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("GF16 accelerator name must not be empty".to_string());
        }
        if self.num_multipliers == 0 {
            errors.push(format!(
                "GF16 accelerator '{}' has zero multipliers",
                self.name
            ));
        }
        if self.vector_width == 0 {
            errors.push(format!(
                "GF16 accelerator '{}' has zero vector width",
                self.name
            ));
        }
        if self.clock_freq_hz == 0 {
            errors.push(format!(
                "GF16 accelerator '{}' has zero clock frequency",
                self.name
            ));
        }
        errors
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum HwAssertKind {
    Immediate,
    Concurrent,
    Cover,
    Assume,
}

#[derive(Debug, Clone, PartialEq)]
pub enum HwAssertSeverity {
    Info,
    Warning,
    Error,
    Fatal,
}

#[derive(Debug, Clone)]
pub struct HirFormalAssert {
    pub name: String,
    pub kind: HwAssertKind,
    pub severity: HwAssertSeverity,
    pub condition: String,
    pub clock: String,
    pub reset: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct HirCoverPoint {
    pub name: String,
    pub condition: String,
    pub clock: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct HirFormalAssume {
    pub name: String,
    pub condition: String,
    pub clock: String,
    pub description: String,
}

#[derive(Debug, Clone)]
pub struct HirFormalConfig {
    pub name: String,
    pub module_name: String,
    pub clock: String,
    pub reset: String,
    pub depth: u32,
    pub timeout_cycles: u32,
}

impl HirFormalConfig {
    pub fn new(name: &str, module_name: &str, clock: &str, reset: &str) -> Self {
        HirFormalConfig {
            name: name.to_string(),
            module_name: module_name.to_string(),
            clock: clock.to_string(),
            reset: reset.to_string(),
            depth: 20,
            timeout_cycles: 100,
        }
    }

    pub fn with_depth(mut self, depth: u32) -> Self {
        self.depth = depth;
        self
    }

    pub fn with_timeout(mut self, timeout: u32) -> Self {
        self.timeout_cycles = timeout;
        self
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("formal config name must not be empty".to_string());
        }
        if self.module_name.is_empty() {
            errors.push("formal config module name must not be empty".to_string());
        }
        if self.clock.is_empty() {
            errors.push("formal config clock must not be empty".to_string());
        }
        if self.depth == 0 {
            errors.push("formal config depth must be positive".to_string());
        }
        if self.timeout_cycles == 0 {
            errors.push("formal config timeout must be positive".to_string());
        }
        errors
    }
}

impl HirFormalAssert {
    pub fn immediate(
        name: &str,
        condition: &str,
        severity: HwAssertSeverity,
        description: &str,
    ) -> Self {
        HirFormalAssert {
            name: name.to_string(),
            kind: HwAssertKind::Immediate,
            severity,
            condition: condition.to_string(),
            clock: String::new(),
            reset: String::new(),
            description: description.to_string(),
        }
    }

    pub fn concurrent(
        name: &str,
        condition: &str,
        clock: &str,
        reset: &str,
        description: &str,
    ) -> Self {
        HirFormalAssert {
            name: name.to_string(),
            kind: HwAssertKind::Concurrent,
            severity: HwAssertSeverity::Error,
            condition: condition.to_string(),
            clock: clock.to_string(),
            reset: reset.to_string(),
            description: description.to_string(),
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("assertion name must not be empty".to_string());
        }
        if self.condition.is_empty() {
            errors.push(format!("assertion '{}' has empty condition", self.name));
        }
        if self.kind == HwAssertKind::Concurrent && self.clock.is_empty() {
            errors.push(format!(
                "concurrent assertion '{}' needs a clock",
                self.name
            ));
        }
        errors
    }
}

impl HirCoverPoint {
    pub fn new(name: &str, condition: &str, clock: &str, description: &str) -> Self {
        HirCoverPoint {
            name: name.to_string(),
            condition: condition.to_string(),
            clock: clock.to_string(),
            description: description.to_string(),
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("cover point name must not be empty".to_string());
        }
        if self.condition.is_empty() {
            errors.push(format!("cover point '{}' has empty condition", self.name));
        }
        errors
    }
}

impl HirFormalAssume {
    pub fn new(name: &str, condition: &str, clock: &str, description: &str) -> Self {
        HirFormalAssume {
            name: name.to_string(),
            condition: condition.to_string(),
            clock: clock.to_string(),
            description: description.to_string(),
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("assumption name must not be empty".to_string());
        }
        if self.condition.is_empty() {
            errors.push(format!("assumption '{}' has empty condition", self.name));
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct HirTernaryAluOp {
    pub name: String,
    pub opcode: u32,
    pub latency: u32,
    pub uses_gf16: bool,
}

#[derive(Debug, Clone)]
pub struct HirPipelineStage {
    pub name: String,
    pub latency: u32,
    pub has_forwarding: bool,
}

#[derive(Debug, Clone)]
pub struct HirTernaryRegFile {
    pub name: String,
    pub num_regs: u32,
    pub trit_width: u32,
    pub read_ports: u32,
    pub write_ports: u32,
    pub has_forwarding: bool,
}

#[derive(Debug, Clone)]
pub struct HirTernaryCore {
    pub name: String,
    pub data_width: u32,
    pub addr_width: u32,
    pub num_alus: u32,
    pub has_gf16_unit: bool,
    pub has_ternary_alu: bool,
    pub has_branch_predictor: bool,
    pub pipeline_depth: u32,
    pub clock_freq_hz: u32,
    pub reg_file: Option<HirTernaryRegFile>,
    pub pipeline_stages: Vec<HirPipelineStage>,
    pub alu_ops: Vec<HirTernaryAluOp>,
}

impl HirTernaryCore {
    pub fn basic(name: &str) -> Self {
        HirTernaryCore {
            name: name.to_string(),
            data_width: 64,
            addr_width: 32,
            num_alus: 1,
            has_gf16_unit: true,
            has_ternary_alu: true,
            has_branch_predictor: false,
            pipeline_depth: 5,
            clock_freq_hz: 100_000_000,
            reg_file: None,
            pipeline_stages: Vec::new(),
            alu_ops: Vec::new(),
        }
    }

    pub fn full(name: &str) -> Self {
        HirTernaryCore {
            name: name.to_string(),
            data_width: 64,
            addr_width: 32,
            num_alus: 4,
            has_gf16_unit: true,
            has_ternary_alu: true,
            has_branch_predictor: true,
            pipeline_depth: 7,
            clock_freq_hz: 100_000_000,
            reg_file: None,
            pipeline_stages: Vec::new(),
            alu_ops: Vec::new(),
        }
    }

    pub fn with_regfile(mut self, rf: HirTernaryRegFile) -> Self {
        self.reg_file = Some(rf);
        self
    }

    pub fn add_pipeline_stage(&mut self, name: &str, latency: u32, has_forwarding: bool) {
        self.pipeline_stages.push(HirPipelineStage {
            name: name.to_string(),
            latency,
            has_forwarding,
        });
    }

    pub fn add_alu_op(&mut self, name: &str, opcode: u32, latency: u32, uses_gf16: bool) {
        self.alu_ops.push(HirTernaryAluOp {
            name: name.to_string(),
            opcode,
            latency,
            uses_gf16,
        });
    }

    pub fn dsp_count(&self) -> u32 {
        let mut count = self.num_alus;
        if self.has_gf16_unit {
            count += 4;
        }
        count
    }

    pub fn bram_count(&self) -> u32 {
        let mut count = 2u32;
        if self.has_gf16_unit {
            count += 1;
        }
        count
    }

    pub fn lut_estimate(&self) -> u32 {
        let mut luts = 5000u32;
        luts += self.num_alus * 2000;
        if self.has_gf16_unit {
            luts += 3000;
        }
        if self.has_ternary_alu {
            luts += 1500;
        }
        if self.has_branch_predictor {
            luts += 500;
        }
        luts
    }

    pub fn fmax_mhz(&self) -> u32 {
        self.clock_freq_hz / 1_000_000
    }

    pub fn fits_arty_a7(&self) -> bool {
        self.lut_estimate() < 33800
    }

    pub fn fits_xc7a100t(&self) -> bool {
        self.lut_estimate() < 63400
    }

    pub fn pipeline_total_latency(&self) -> u32 {
        self.pipeline_stages.iter().map(|s| s.latency).sum()
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("ternary core name must not be empty".to_string());
        }
        if self.data_width == 0 {
            errors.push(format!("core '{}' has zero data width", self.name));
        }
        if self.num_alus == 0 {
            errors.push(format!("core '{}' has zero ALUs", self.name));
        }
        if self.pipeline_depth == 0 {
            errors.push(format!("core '{}' has zero pipeline depth", self.name));
        }
        if self.clock_freq_hz == 0 {
            errors.push(format!("core '{}' has zero clock frequency", self.name));
        }
        errors
    }
}

impl HirTernaryRegFile {
    pub fn new(name: &str) -> Self {
        HirTernaryRegFile {
            name: name.to_string(),
            num_regs: 27,
            trit_width: 27,
            read_ports: 2,
            write_ports: 1,
            has_forwarding: true,
        }
    }

    pub fn total_bits(&self) -> u32 {
        self.num_regs * self.trit_width * 2
    }

    pub fn bram18_count(&self) -> u32 {
        self.total_bits() / 18432 + 1
    }
}

#[derive(Debug, Clone)]
pub struct HirResourceEstimate {
    pub luts: u32,
    pub ffs: u32,
    pub bram18: u32,
    pub dsp48: u32,
    pub io_pins: u32,
}

impl HirResourceEstimate {
    pub fn zero() -> Self {
        HirResourceEstimate {
            luts: 0,
            ffs: 0,
            bram18: 0,
            dsp48: 0,
            io_pins: 0,
        }
    }

    pub fn new(luts: u32, ffs: u32, bram18: u32, dsp48: u32, io_pins: u32) -> Self {
        HirResourceEstimate {
            luts,
            ffs,
            bram18,
            dsp48,
            io_pins,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HirIpCore {
    pub name: String,
    pub resources: HirResourceEstimate,
    pub clock_freq_mhz: u32,
    pub verified: bool,
}

#[derive(Debug, Clone)]
pub struct HirBoardResources {
    pub name: String,
    pub luts: u32,
    pub ffs: u32,
    pub bram18: u32,
    pub dsp48: u32,
    pub io_pins: u32,
}

impl HirBoardResources {
    pub fn arty_a7() -> Self {
        HirBoardResources {
            name: "arty_a7".into(),
            luts: 33800,
            ffs: 67600,
            bram18: 60,
            dsp48: 90,
            io_pins: 210,
        }
    }

    pub fn xc7a100t() -> Self {
        HirBoardResources {
            name: "xc7a100t".into(),
            luts: 63400,
            ffs: 126800,
            bram18: 135,
            dsp48: 240,
            io_pins: 300,
        }
    }
}

#[derive(Debug, Clone)]
pub struct HirIpCatalog {
    pub name: String,
    pub cores: Vec<HirIpCore>,
}

impl HirIpCatalog {
    pub fn new(name: &str) -> Self {
        HirIpCatalog {
            name: name.to_string(),
            cores: Vec::new(),
        }
    }

    pub fn add_core(
        &mut self,
        name: &str,
        luts: u32,
        ffs: u32,
        bram18: u32,
        dsp48: u32,
        io: u32,
        freq_mhz: u32,
    ) {
        self.cores.push(HirIpCore {
            name: name.to_string(),
            resources: HirResourceEstimate::new(luts, ffs, bram18, dsp48, io),
            clock_freq_mhz: freq_mhz,
            verified: false,
        });
    }

    pub fn total_luts(&self) -> u32 {
        self.cores.iter().map(|c| c.resources.luts).sum()
    }
    pub fn total_ffs(&self) -> u32 {
        self.cores.iter().map(|c| c.resources.ffs).sum()
    }
    pub fn total_bram18(&self) -> u32 {
        self.cores.iter().map(|c| c.resources.bram18).sum()
    }
    pub fn total_dsp48(&self) -> u32 {
        self.cores.iter().map(|c| c.resources.dsp48).sum()
    }

    pub fn fits_board(&self, board: &HirBoardResources) -> bool {
        self.total_luts() <= board.luts
            && self.total_ffs() <= board.ffs
            && self.total_bram18() <= board.bram18
            && self.total_dsp48() <= board.dsp48
    }

    pub fn luts_remaining(&self, board: &HirBoardResources) -> u32 {
        board.luts.saturating_sub(self.total_luts())
    }

    pub fn utilization_percent(&self, board: &HirBoardResources) -> u32 {
        if board.luts == 0 {
            return 0;
        }
        self.total_luts() * 100 / board.luts
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("catalog name must not be empty".to_string());
        }
        for core in &self.cores {
            if core.name.is_empty() {
                errors.push("IP core name must not be empty".to_string());
            }
            if core.clock_freq_mhz == 0 {
                errors.push(format!("IP core '{}' has zero clock frequency", core.name));
            }
        }
        errors
    }
}
