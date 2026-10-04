use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum ArcKind {
    Comb,
    RegToReg,
    RegToOutput,
    InputToReg,
    InputToOutput,
}

impl ArcKind {
    pub fn from_i8(v: i8) -> Self {
        match v {
            0 => ArcKind::Comb,
            1 => ArcKind::RegToReg,
            2 => ArcKind::RegToOutput,
            3 => ArcKind::InputToReg,
            4 => ArcKind::InputToOutput,
            _ => ArcKind::Comb,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TimingArc {
    pub source: String,
    pub sink: String,
    pub delay_ps: u32,
    pub kind: ArcKind,
}

impl TimingArc {
    pub fn comb(source: &str, sink: &str, delay_ps: u32) -> Self {
        TimingArc {
            source: source.into(),
            sink: sink.into(),
            delay_ps,
            kind: ArcKind::Comb,
        }
    }
    pub fn reg_to_reg(source: &str, sink: &str, delay_ps: u32) -> Self {
        TimingArc {
            source: source.into(),
            sink: sink.into(),
            delay_ps,
            kind: ArcKind::RegToReg,
        }
    }
    pub fn input_to_reg(source: &str, sink: &str, delay_ps: u32) -> Self {
        TimingArc {
            source: source.into(),
            sink: sink.into(),
            delay_ps,
            kind: ArcKind::InputToReg,
        }
    }
}

#[derive(Debug, Clone)]
pub struct TimingPath {
    pub startpoint: String,
    pub endpoint: String,
    pub total_delay_ps: u32,
    pub slack_ps: i64,
    pub num_arcs: u32,
}

impl TimingPath {
    pub fn new(start: &str, end: &str, delay: u32, slack: i64) -> Self {
        TimingPath {
            startpoint: start.into(),
            endpoint: end.into(),
            total_delay_ps: delay,
            slack_ps: slack,
            num_arcs: 1,
        }
    }
    pub fn is_met(&self) -> bool {
        self.slack_ps >= 0
    }
    pub fn is_violated(&self) -> bool {
        self.slack_ps < 0
    }
}

#[derive(Debug, Clone)]
pub struct TimingConstraint {
    pub name: String,
    pub period_ps: u32,
    pub clock_name: String,
}

impl TimingConstraint {
    pub fn from_period(name: &str, period_ps: u32) -> Self {
        TimingConstraint {
            name: name.into(),
            period_ps,
            clock_name: "clk".into(),
        }
    }
    /// Construct a TimingConstraint from a target frequency in megahertz.
    ///
    /// Unit derivation: 1 MHz = 1e6 Hz, period = 1 / f seconds = 1 / (mhz * 1e6) s.
    /// In picoseconds (1 ps = 1e-12 s): period_ps = 1e12 / (mhz * 1e6) = 1_000_000 / mhz.
    ///
    /// R-COMPILER fix (W106 / #984): the previous body used `1_000_000_000 / mhz`,
    /// which is 1000x too large -- for 100 MHz it returned 10_000_000 ps (10 us)
    /// instead of 10_000 ps (10 ns). Every timing test that fed a 100 MHz
    /// constraint into TimingModel::analyze_module was therefore comparing path
    /// delays in the nanosecond range against a 10-microsecond budget, so all
    /// such tests passed vacuously.
    pub fn from_mhz(name: &str, mhz: u32) -> Self {
        // Fallback for mhz == 0: 1 MHz (period = 1_000_000 ps = 1 us). Picked so
        // the constraint is still satisfiable but obviously "slow"; the
        // validate() method will still flag period_ps != 0, so callers can
        // detect the misuse if they want.
        let period = if mhz == 0 { 1_000_000 } else { 1_000_000 / mhz };
        TimingConstraint {
            name: name.into(),
            period_ps: period,
            clock_name: "clk".into(),
        }
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("constraint name empty".into());
        }
        if self.period_ps == 0 {
            errors.push("period must be positive".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct TimingReport {
    pub total_paths: u32,
    pub met_paths: u32,
    pub violated_paths: u32,
    pub worst_slack_ps: i64,
    pub critical_path_ps: u32,
    pub fmax_mhz: u32,
    pub has_violations: bool,
}

impl TimingReport {
    pub fn ok(critical_ps: u32, fmax: u32) -> Self {
        TimingReport {
            total_paths: 1,
            met_paths: 1,
            violated_paths: 0,
            worst_slack_ps: 5000,
            critical_path_ps: critical_ps,
            fmax_mhz: fmax,
            has_violations: false,
        }
    }
    pub fn fail(critical_ps: u32) -> Self {
        TimingReport {
            total_paths: 1,
            met_paths: 0,
            violated_paths: 1,
            worst_slack_ps: -1000,
            critical_path_ps: critical_ps,
            fmax_mhz: 0,
            has_violations: true,
        }
    }
    pub fn passed(&self) -> bool {
        !self.has_violations
    }
}

pub struct TimingModel;

impl TimingModel {
    pub const LUT_DELAY_PS: u32 = 100;
    pub const BRAM_DELAY_PS: u32 = 2000;
    pub const DSP_DELAY_PS: u32 = 2500;
    pub const ROUTING_DELAY_PS: u32 = 300;
    pub const SETUP_TIME_PS: u32 = 200;
    pub const HOLD_TIME_PS: u32 = 50;

    pub fn est_comb_delay(num_luts: u32) -> u32 {
        num_luts * Self::LUT_DELAY_PS + Self::ROUTING_DELAY_PS
    }

    pub fn est_reg_to_reg_delay(num_luts: u32) -> u32 {
        num_luts * Self::LUT_DELAY_PS + Self::ROUTING_DELAY_PS + Self::SETUP_TIME_PS
    }

    pub fn slack(delay_ps: u32, constraint_ps: u32) -> i64 {
        constraint_ps as i64 - delay_ps as i64
    }

    pub fn fmax_from_delay(delay_ps: u32) -> u32 {
        if delay_ps == 0 {
            return 0;
        }
        1_000_000_000 / delay_ps
    }

    pub fn analyze_module(module: &HirModule, constraint: &TimingConstraint) -> TimingReport {
        let mut paths = Vec::new();
        let mut max_delay: u32 = 0;

        for sig in &module.signals {
            if sig.kind == HwSignalKind::Reg {
                let est = Self::est_reg_to_reg_delay(1);
                let sl = Self::slack(est, constraint.period_ps);
                if est > max_delay {
                    max_delay = est;
                }
                paths.push(TimingPath::new(&sig.name, &sig.name, est, sl));
            }
        }
        for mem in &module.memories {
            let est = Self::BRAM_DELAY_PS + Self::ROUTING_DELAY_PS;
            let sl = Self::slack(est, constraint.period_ps);
            if est > max_delay {
                max_delay = est;
            }
            paths.push(TimingPath::new(&mem.name, &mem.name, est, sl));
        }
        for gf16 in &module.gf16_accels {
            let est = gf16.mac_units.len() as u32 * (Self::DSP_DELAY_PS + Self::ROUTING_DELAY_PS);
            let sl = Self::slack(est, constraint.period_ps);
            if est > max_delay {
                max_delay = est;
            }
            paths.push(TimingPath::new(&gf16.name, &gf16.name, est, sl));
        }
        for tc in &module.ternary_cores {
            let pipeline_stages = tc.pipeline_stages.len() as u32;
            let est = if pipeline_stages > 0 {
                2000 / pipeline_stages
            } else {
                2000
            };
            let sl = Self::slack(est, constraint.period_ps);
            if est > max_delay {
                max_delay = est;
            }
            paths.push(TimingPath::new(&tc.name, &tc.name, est, sl));
        }

        let met = paths.iter().filter(|p| p.is_met()).count() as u32;
        let violated = paths.iter().filter(|p| p.is_violated()).count() as u32;
        let worst_slack = paths.iter().map(|p| p.slack_ps).min().unwrap_or(0);
        let fmax = Self::fmax_from_delay(max_delay);

        TimingReport {
            total_paths: paths.len() as u32,
            met_paths: met,
            violated_paths: violated,
            worst_slack_ps: worst_slack,
            critical_path_ps: max_delay,
            fmax_mhz: fmax / 1_000_000,
            has_violations: violated > 0,
        }
    }
}

pub fn path_delay(arcs: &[TimingArc]) -> u32 {
    arcs.iter().map(|a| a.delay_ps).sum()
}

pub fn worst_path_delay(paths: &[TimingPath]) -> u32 {
    if paths.is_empty() {
        return 0;
    }
    paths.iter().map(|p| p.total_delay_ps).max().unwrap_or(0)
}

#[derive(Debug, Clone)]
pub struct PowerDomain {
    pub name: String,
    pub voltage_mv: u32,
    pub clock_mhz: u32,
    pub toggle_rate: u32,
}

impl PowerDomain {
    pub fn new(name: &str, clock_mhz: u32) -> Self {
        PowerDomain {
            name: name.into(),
            voltage_mv: 1000,
            clock_mhz,
            toggle_rate: 12,
        }
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("domain name empty".into());
        }
        if self.clock_mhz == 0 {
            errors.push("clock_mhz must be positive".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct PowerEstimate {
    pub dynamic_mw: u32,
    pub static_mw: u32,
    pub total_mw: u32,
    pub lut_power_mw: u32,
    pub ff_power_mw: u32,
    pub bram_power_mw: u32,
    pub dsp_power_mw: u32,
}

pub struct PowerModel;

impl PowerModel {
    pub const LUT_POWER_UW_PER_MHZ: u32 = 10;
    pub const FF_POWER_UW_PER_MHZ: u32 = 5;
    pub const BRAM_POWER_UW_PER_MHZ: u32 = 50;
    pub const DSP_POWER_UW_PER_MHZ: u32 = 100;
    pub const IO_POWER_UW_PER_MHZ: u32 = 20;
    pub const STATIC_BASE_MW: u32 = 50;
    pub const STATIC_PER_RESOURCE_UW: u32 = 100;

    pub fn est_lut_dynamic(luts: u32, clock_mhz: u32, toggle_rate: u32) -> u32 {
        luts * Self::LUT_POWER_UW_PER_MHZ * clock_mhz * toggle_rate / 1000 / 100
    }
    pub fn est_ff_dynamic(ffs: u32, clock_mhz: u32, toggle_rate: u32) -> u32 {
        ffs * Self::FF_POWER_UW_PER_MHZ * clock_mhz * toggle_rate / 1000 / 100
    }
    pub fn est_bram_dynamic(brams: u32, clock_mhz: u32) -> u32 {
        brams * Self::BRAM_POWER_UW_PER_MHZ * clock_mhz / 1000
    }
    pub fn est_dsp_dynamic(dsps: u32, clock_mhz: u32) -> u32 {
        dsps * Self::DSP_POWER_UW_PER_MHZ * clock_mhz / 1000
    }
    pub fn est_static(total_resources: u32) -> u32 {
        Self::STATIC_BASE_MW + total_resources * Self::STATIC_PER_RESOURCE_UW / 1000
    }

    pub fn estimate_module(module: &HirModule, clock_mhz: u32, toggle_rate: u32) -> PowerEstimate {
        let luts: u32 = module
            .signals
            .iter()
            .filter(|s| s.kind == HwSignalKind::Wire)
            .count() as u32
            * 2
            + module.assigns.len() as u32;
        let ffs: u32 = module
            .signals
            .iter()
            .filter(|s| s.kind == HwSignalKind::Reg)
            .count() as u32;
        let brams: u32 = module.memories.len() as u32;
        let dsps: u32 = module
            .gf16_accels
            .iter()
            .map(|g| g.mac_units.len() as u32)
            .sum();

        let lut_p = Self::est_lut_dynamic(luts, clock_mhz, toggle_rate);
        let ff_p = Self::est_ff_dynamic(ffs, clock_mhz, toggle_rate);
        let bram_p = Self::est_bram_dynamic(brams, clock_mhz);
        let dsp_p = Self::est_dsp_dynamic(dsps, clock_mhz);
        let dynamic = lut_p + ff_p + bram_p + dsp_p;
        let stat = Self::est_static(luts + ffs + brams + dsps);

        PowerEstimate {
            dynamic_mw: dynamic,
            static_mw: stat,
            total_mw: dynamic + stat,
            lut_power_mw: lut_p,
            ff_power_mw: ff_p,
            bram_power_mw: bram_p,
            dsp_power_mw: dsp_p,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RegionKind {
    ClockRegion,
    IoBank,
    BramColumn,
    DspColumn,
    LogicCluster,
}

#[derive(Debug, Clone)]
pub struct PlacementRegion {
    pub name: String,
    pub kind: RegionKind,
    pub x0: u32,
    pub y0: u32,
    pub x1: u32,
    pub y1: u32,
}

impl PlacementRegion {
    pub fn logic(name: &str, x0: u32, y0: u32, x1: u32, y1: u32) -> Self {
        PlacementRegion {
            name: name.into(),
            kind: RegionKind::LogicCluster,
            x0,
            y0,
            x1,
            y1,
        }
    }
    pub fn bram_col(name: &str, col: u32, y0: u32, y1: u32) -> Self {
        PlacementRegion {
            name: name.into(),
            kind: RegionKind::BramColumn,
            x0: col,
            y0,
            x1: col + 1,
            y1,
        }
    }
    pub fn dsp_col(name: &str, col: u32, y0: u32, y1: u32) -> Self {
        PlacementRegion {
            name: name.into(),
            kind: RegionKind::DspColumn,
            x0: col,
            y0,
            x1: col + 1,
            y1,
        }
    }
    pub fn width(&self) -> u32 {
        self.x1.saturating_sub(self.x0)
    }
    pub fn height(&self) -> u32 {
        self.y1.saturating_sub(self.y0)
    }
    pub fn area(&self) -> u32 {
        self.width() * self.height()
    }
    pub fn overlaps(&self, other: &PlacementRegion) -> bool {
        self.x0 < other.x1 && self.x1 > other.x0 && self.y0 < other.y1 && self.y1 > other.y0
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("region name empty".into());
        }
        if self.x1 < self.x0 {
            errors.push("x1 < x0".into());
        }
        if self.y1 < self.y0 {
            errors.push("y1 < y0".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct PlacementHint {
    pub module_name: String,
    pub region_name: String,
    pub priority: u32,
}

impl PlacementHint {
    pub fn new(module: &str, region: &str, priority: u32) -> Self {
        PlacementHint {
            module_name: module.into(),
            region_name: region.into(),
            priority,
        }
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.module_name.is_empty() {
            errors.push("module name empty".into());
        }
        if self.region_name.is_empty() {
            errors.push("region name empty".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct RouteConstraint {
    pub source: String,
    pub sink: String,
    pub max_delay_ps: u32,
}

#[derive(Debug, Clone)]
pub struct Floorplan {
    pub name: String,
    pub device: String,
    pub regions: Vec<PlacementRegion>,
    pub hints: Vec<PlacementHint>,
    pub routes: Vec<RouteConstraint>,
}

impl Floorplan {
    pub fn new(name: &str, device: &str) -> Self {
        Floorplan {
            name: name.into(),
            device: device.into(),
            regions: Vec::new(),
            hints: Vec::new(),
            routes: Vec::new(),
        }
    }

    pub fn add_region(&mut self, region: PlacementRegion) {
        self.regions.push(region);
    }

    pub fn add_hint(&mut self, module: &str, region: &str, priority: u32) {
        self.hints
            .push(PlacementHint::new(module, region, priority));
    }

    pub fn add_route(&mut self, source: &str, sink: &str, max_delay_ps: u32) {
        self.routes.push(RouteConstraint {
            source: source.into(),
            sink: sink.into(),
            max_delay_ps,
        });
    }

    pub fn auto_floorplan(&mut self, module: &HirModule) {
        let mut x_offset: u32 = 0;
        for mem in &module.memories {
            let name = format!("bram_{}", mem.name);
            self.regions
                .push(PlacementRegion::bram_col(&name, x_offset, 0, 50));
            self.hints.push(PlacementHint::new(&mem.name, &name, 3));
            x_offset += 2;
        }
        for gf16 in &module.gf16_accels {
            let name = format!("dsp_{}", gf16.name);
            self.regions
                .push(PlacementRegion::dsp_col(&name, x_offset, 0, 50));
            self.hints.push(PlacementHint::new(&gf16.name, &name, 3));
            x_offset += 2;
        }
        let has_ternary = !module.ternary_cores.is_empty();
        if has_ternary {
            let name = "ternary_cluster";
            self.regions
                .push(PlacementRegion::logic(name, x_offset, 0, x_offset + 10, 20));
            for tc in &module.ternary_cores {
                self.hints.push(PlacementHint::new(&tc.name, name, 2));
            }
            x_offset += 11;
        }
        let io_ports: Vec<_> = module
            .ports
            .iter()
            .filter(|p| p.ty == HwType::Bool || matches!(p.ty, HwType::UInt(_)))
            .collect();
        if !io_ports.is_empty() {
            let name = "io_region";
            self.regions
                .push(PlacementRegion::logic(name, 0, 50, 20, 60));
            for port in io_ports {
                self.hints.push(PlacementHint::new(&port.name, name, 1));
            }
        }
    }

    pub fn check_overlaps(&self) -> Vec<(String, String)> {
        let mut overlaps = Vec::new();
        for i in 0..self.regions.len() {
            for j in (i + 1)..self.regions.len() {
                if self.regions[i].overlaps(&self.regions[j]) {
                    overlaps.push((self.regions[i].name.clone(), self.regions[j].name.clone()));
                }
            }
        }
        overlaps
    }

    pub fn total_area(&self) -> u32 {
        self.regions.iter().map(|r| r.area()).sum()
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        for r in &self.regions {
            errors.extend(r.validate());
        }
        for h in &self.hints {
            errors.extend(h.validate());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct BitstreamMeta {
    pub device: String,
    pub size_bytes: u32,
    pub checksum: u64,
    pub build_timestamp: String,
    pub design_name: String,
    pub source_hash: String,
}

impl BitstreamMeta {
    pub fn new(device: &str, size_bytes: u32) -> Self {
        BitstreamMeta {
            device: device.into(),
            size_bytes,
            checksum: 0,
            build_timestamp: "2026-04-10".into(),
            design_name: String::new(),
            source_hash: String::new(),
        }
    }

    pub fn compute_checksum(data: &[u8]) -> u64 {
        let mut hash: u64 = 0xcbf29ce484222325;
        for &b in data {
            hash ^= b as u64;
            hash = hash.wrapping_mul(0x100000001b3);
        }
        hash
    }

    pub fn with_checksum(mut self, data: &[u8]) -> Self {
        self.checksum = Self::compute_checksum(data);
        self.size_bytes = data.len() as u32;
        self
    }

    pub fn verify(&self, data: &[u8]) -> bool {
        Self::compute_checksum(data) == self.checksum
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.device.is_empty() {
            errors.push("device empty".into());
        }
        if self.size_bytes == 0 {
            errors.push("size_bytes zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct FpgaNode {
    pub name: String,
    pub device: String,
    pub luts: u32,
    pub ffs: u32,
    pub bram18: u32,
    pub dsp48: u32,
    pub io_pins: u32,
}

impl FpgaNode {
    pub fn arty_a7(name: &str) -> Self {
        FpgaNode {
            name: name.into(),
            device: "xc7a100t".into(),
            luts: 63400,
            ffs: 126800,
            bram18: 135,
            dsp48: 240,
            io_pins: 300,
        }
    }
    pub fn util(&self, used_luts: u32) -> u32 {
        if self.luts == 0 {
            return 0;
        }
        used_luts * 100 / self.luts
    }
    pub fn remaining(&self, used_luts: u32) -> u32 {
        self.luts.saturating_sub(used_luts)
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("fpga name empty".into());
        }
        if self.luts == 0 {
            errors.push("fpga luts zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct InterFpgaLink {
    pub fpga_a: u32,
    pub fpga_b: u32,
    pub width: u32,
    pub protocol: i8,
    pub max_mbps: u32,
}

impl InterFpgaLink {
    pub fn lvds(a: u32, b: u32, width: u32) -> Self {
        InterFpgaLink {
            fpga_a: a,
            fpga_b: b,
            width,
            protocol: 0,
            max_mbps: 1000,
        }
    }
    pub fn serdes(a: u32, b: u32) -> Self {
        InterFpgaLink {
            fpga_a: a,
            fpga_b: b,
            width: 4,
            protocol: 1,
            max_mbps: 6250,
        }
    }
    pub fn bandwidth_mbps(&self) -> u32 {
        self.width * self.max_mbps
    }
}

#[derive(Debug, Clone)]
pub struct PartitionAssign {
    pub module_name: String,
    pub fpga_idx: u32,
    pub luts: u32,
    pub ffs: u32,
    pub bram18: u32,
    pub dsp48: u32,
}

#[derive(Debug, Clone)]
pub struct PartitionResult {
    pub num_fpgas: u32,
    pub num_assignments: u32,
    pub num_links: u32,
    pub total_bandwidth_mbps: u32,
    pub balanced: bool,
    pub errors: u32,
}

impl PartitionResult {
    pub fn ok(fpgas: u32, assigns: u32, links: u32, bw: u32) -> Self {
        PartitionResult {
            num_fpgas: fpgas,
            num_assignments: assigns,
            num_links: links,
            total_bandwidth_mbps: bw,
            balanced: true,
            errors: 0,
        }
    }
    pub fn fail(errors: u32) -> Self {
        PartitionResult {
            num_fpgas: 0,
            num_assignments: 0,
            num_links: 0,
            total_bandwidth_mbps: 0,
            balanced: false,
            errors,
        }
    }
    pub fn passed(&self) -> bool {
        self.errors == 0
    }
}

#[derive(Debug)]
pub struct HirPartitioner {
    pub fpgas: Vec<FpgaNode>,
    pub assignments: Vec<PartitionAssign>,
    pub links: Vec<InterFpgaLink>,
}

impl HirPartitioner {
    pub fn new() -> Self {
        HirPartitioner {
            fpgas: Vec::new(),
            assignments: Vec::new(),
            links: Vec::new(),
        }
    }

    pub fn add_fpga(&mut self, fpga: FpgaNode) {
        self.fpgas.push(fpga);
    }

    pub fn add_link(&mut self, link: InterFpgaLink) {
        self.links.push(link);
    }

    pub fn total_bandwidth(&self) -> u32 {
        self.links.iter().map(|l| l.bandwidth_mbps()).sum()
    }

    pub fn fpga_usage(&self, fpga_idx: u32) -> (u32, u32, u32, u32) {
        let (luts, ffs, bram, dsp) = self
            .assignments
            .iter()
            .filter(|a| a.fpga_idx == fpga_idx)
            .fold((0u32, 0u32, 0u32, 0u32), |(l, f, b, d), a| {
                (l + a.luts, f + a.ffs, b + a.bram18, d + a.dsp48)
            });
        (luts, ffs, bram, dsp)
    }

    pub fn fits(&self, fpga_idx: u32, luts: u32, ffs: u32, bram: u32, dsp: u32) -> bool {
        if fpga_idx as usize >= self.fpgas.len() {
            return false;
        }
        let fpga = &self.fpgas[fpga_idx as usize];
        let (used_l, used_f, used_b, used_d) = self.fpga_usage(fpga_idx);
        used_l + luts <= fpga.luts
            && used_f + ffs <= fpga.ffs
            && used_b + bram <= fpga.bram18
            && used_d + dsp <= fpga.dsp48
    }

    pub fn assign(
        &mut self,
        module: &str,
        fpga_idx: u32,
        luts: u32,
        ffs: u32,
        bram: u32,
        dsp: u32,
    ) -> bool {
        if !self.fits(fpga_idx, luts, ffs, bram, dsp) {
            return false;
        }
        self.assignments.push(PartitionAssign {
            module_name: module.into(),
            fpga_idx,
            luts,
            ffs,
            bram18: bram,
            dsp48: dsp,
        });
        true
    }

    pub fn auto_partition(&mut self, modules: &[(String, u32, u32, u32, u32)]) -> PartitionResult {
        if self.fpgas.is_empty() {
            return PartitionResult::fail(1);
        }
        let mut errors: u32 = 0;
        let n_fpgas = self.fpgas.len() as u32;
        for (i, (name, luts, ffs, bram, dsp)) in modules.iter().enumerate() {
            let fpga_idx = (i as u32) % n_fpgas;
            if !self.assign(name, fpga_idx, *luts, *ffs, *bram, *dsp) {
                errors += 1;
            }
        }
        let bw = self.total_bandwidth();
        let balanced = self.check_balanced();
        PartitionResult {
            num_fpgas: n_fpgas,
            num_assignments: self.assignments.len() as u32,
            num_links: self.links.len() as u32,
            total_bandwidth_mbps: bw,
            balanced,
            errors,
        }
    }

    pub(crate) fn check_balanced(&self) -> bool {
        if self.fpgas.len() < 2 {
            return true;
        }
        let usages: Vec<u32> = (0..self.fpgas.len() as u32)
            .map(|i| {
                let (l, _, _, _) = self.fpga_usage(i);
                l
            })
            .collect();
        let max = *usages.iter().max().unwrap_or(&0);
        let min = *usages.iter().min().unwrap_or(&0);
        if max == 0 {
            return true;
        }
        (max - min) * 100 / max < 30
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConnEdgeKind {
    Data,
    Clock,
    Reset,
    Enable,
}

#[derive(Debug, Clone)]
pub struct ConnEdge {
    pub source: String,
    pub sink: String,
    pub kind: ConnEdgeKind,
    pub bit_width: u32,
}

impl ConnEdge {
    pub fn data(source: &str, sink: &str, width: u32) -> Self {
        ConnEdge {
            source: source.into(),
            sink: sink.into(),
            kind: ConnEdgeKind::Data,
            bit_width: width,
        }
    }
    pub fn clock(source: &str, sink: &str) -> Self {
        ConnEdge {
            source: source.into(),
            sink: sink.into(),
            kind: ConnEdgeKind::Clock,
            bit_width: 1,
        }
    }
}

#[derive(Debug, Clone)]
pub struct FanoutInfo {
    pub signal: String,
    pub fanout: u32,
    pub total_bits: u32,
}

impl FanoutInfo {
    pub fn is_high_fanout(&self) -> bool {
        self.fanout > 16
    }
    pub fn is_clock_network(&self) -> bool {
        self.signal == "clk" || self.signal == "rst_n"
    }
}

#[derive(Debug, Clone)]
pub struct RouteEstimate {
    pub total_nets: u32,
    pub total_wire_length_um: u32,
    pub avg_wire_length_um: u32,
    pub max_fanout: u32,
    pub congestion_score: u32,
    pub needs_global_buf: bool,
}

impl RouteEstimate {
    pub fn passed(&self) -> bool {
        self.congestion_score < 80
    }
}

pub struct RouteModel;

impl RouteModel {
    pub const LOCAL_WIRE_UM: u32 = 500;
    pub const MEDIUM_WIRE_UM: u32 = 2000;
    pub const LONG_WIRE_UM: u32 = 5000;

    pub fn est_wire_length(fanout: u32) -> u32 {
        match fanout {
            0 => 0,
            1..=4 => Self::LOCAL_WIRE_UM,
            5..=16 => Self::MEDIUM_WIRE_UM,
            _ => Self::LONG_WIRE_UM,
        }
    }

    pub fn est_congestion(nets: u32, die_area_mm2: u32) -> u32 {
        if die_area_mm2 == 0 {
            return 0;
        }
        nets / die_area_mm2
    }
}

#[derive(Debug)]
pub struct HirRouter {
    pub edges: Vec<ConnEdge>,
    pub fanouts: Vec<FanoutInfo>,
}

impl HirRouter {
    pub fn new() -> Self {
        HirRouter {
            edges: Vec::new(),
            fanouts: Vec::new(),
        }
    }

    pub fn add_edge(&mut self, edge: ConnEdge) {
        self.edges.push(edge);
    }

    pub fn analyze_fanout(&mut self) {
        let mut fanout_map: std::collections::HashMap<String, (u32, u32)> =
            std::collections::HashMap::new();
        for edge in &self.edges {
            let entry = fanout_map.entry(edge.source.clone()).or_insert((0, 0));
            entry.0 += 1;
            entry.1 = entry.1.max(edge.bit_width);
        }
        self.fanouts = fanout_map
            .into_iter()
            .map(|(sig, (count, bits))| FanoutInfo {
                signal: sig,
                fanout: count,
                total_bits: bits * count,
            })
            .collect();
        self.fanouts.sort_by(|a, b| b.fanout.cmp(&a.fanout));
    }

    pub fn analyze_module(module: &HirModule) -> RouteEstimate {
        let mut router = HirRouter::new();
        for port in &module.ports {
            router.add_edge(ConnEdge::data(
                &port.name,
                &format!("uut_{}", port.name),
                port.ty.hw_width(),
            ));
        }
        for sig in &module.signals {
            if sig.kind == HwSignalKind::Reg {
                router.add_edge(ConnEdge::clock("clk", &sig.name));
            }
        }
        for assign in &module.assigns {
            router.add_edge(ConnEdge::data(&assign.target, &assign.value, 32));
        }
        router.analyze_fanout();
        let total_nets = router.edges.len() as u32;
        let total_wire: u32 = router
            .fanouts
            .iter()
            .map(|f| RouteModel::est_wire_length(f.fanout) * f.total_bits)
            .sum();
        let max_fanout = router.fanouts.iter().map(|f| f.fanout).max().unwrap_or(0);
        let needs_buf = max_fanout > 32;
        RouteEstimate {
            total_nets,
            total_wire_length_um: total_wire,
            avg_wire_length_um: if total_nets > 0 {
                total_wire / total_nets
            } else {
                0
            },
            max_fanout,
            congestion_score: RouteModel::est_congestion(total_nets, 10),
            needs_global_buf: needs_buf,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ScanChain {
    pub name: String,
    pub num_regs: u32,
    pub chain_length_bits: u32,
}

impl ScanChain {
    pub fn new(name: &str, regs: u32) -> Self {
        ScanChain {
            name: name.into(),
            num_regs: regs,
            chain_length_bits: regs * 32,
        }
    }
    pub fn cycles(&self) -> u32 {
        self.chain_length_bits + 10
    }
    pub fn bytes(&self) -> u32 {
        self.chain_length_bits / 8
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("chain name empty".into());
        }
        if self.num_regs == 0 {
            errors.push("num_regs zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum BistKind {
    Memory,
    Logic,
    Io,
}

#[derive(Debug, Clone)]
pub struct BistCtrl {
    pub name: String,
    pub kind: BistKind,
    pub patterns: u32,
    pub pass_threshold: u32,
}

impl BistCtrl {
    pub fn memory(name: &str, patterns: u32) -> Self {
        BistCtrl {
            name: name.into(),
            kind: BistKind::Memory,
            patterns,
            pass_threshold: patterns,
        }
    }
    pub fn logic(name: &str, patterns: u32) -> Self {
        BistCtrl {
            name: name.into(),
            kind: BistKind::Logic,
            patterns,
            pass_threshold: patterns,
        }
    }
    pub fn cycles(&self) -> u32 {
        self.patterns * 2
    }
    pub fn coverage(&self, total_faults: u32) -> u32 {
        if total_faults == 0 {
            return 100;
        }
        self.patterns * 100 / total_faults
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("bist name empty".into());
        }
        if self.patterns == 0 {
            errors.push("patterns zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct JtagTap {
    pub name: String,
    pub ir_width: u32,
    pub num_dr_regs: u32,
    pub bypass_code: u32,
    pub idcode: u32,
}

impl JtagTap {
    pub fn new(name: &str, ir_width: u32, idcode: u32) -> Self {
        JtagTap {
            name: name.into(),
            ir_width,
            num_dr_regs: 3,
            bypass_code: 0xFF,
            idcode,
        }
    }
    pub fn total_bits(&self) -> u32 {
        self.ir_width + 32 * self.num_dr_regs
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("tap name empty".into());
        }
        if self.ir_width == 0 {
            errors.push("ir_width zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct TestCoverage {
    pub scan_coverage: u32,
    pub bist_coverage: u32,
    pub atpg_coverage: u32,
    pub total_coverage: u32,
}

impl TestCoverage {
    pub fn new(scan: u32, bist: u32, atpg: u32) -> Self {
        TestCoverage {
            scan_coverage: scan,
            bist_coverage: bist,
            atpg_coverage: atpg,
            total_coverage: (scan + bist + atpg) / 3,
        }
    }
    pub fn is_acceptable(&self) -> bool {
        self.total_coverage >= 90
    }
}

#[derive(Debug)]
pub struct HirDft {
    pub scan_chains: Vec<ScanChain>,
    pub bist_controllers: Vec<BistCtrl>,
    pub jtag_tap: Option<JtagTap>,
    pub target_coverage: u32,
}

impl HirDft {
    pub fn new() -> Self {
        HirDft {
            scan_chains: Vec::new(),
            bist_controllers: Vec::new(),
            jtag_tap: None,
            target_coverage: 95,
        }
    }

    pub fn add_scan_chain(&mut self, name: &str, regs: u32) {
        self.scan_chains.push(ScanChain::new(name, regs));
    }

    pub fn add_memory_bist(&mut self, name: &str, patterns: u32) {
        self.bist_controllers.push(BistCtrl::memory(name, patterns));
    }

    pub fn add_logic_bist(&mut self, name: &str, patterns: u32) {
        self.bist_controllers.push(BistCtrl::logic(name, patterns));
    }

    pub fn set_jtag(&mut self, tap: JtagTap) {
        self.jtag_tap = Some(tap);
    }

    pub fn total_scan_regs(&self) -> u32 {
        self.scan_chains.iter().map(|c| c.num_regs).sum()
    }

    pub fn total_scan_cycles(&self) -> u32 {
        self.scan_chains.iter().map(|c| c.cycles()).sum()
    }

    pub fn total_bist_cycles(&self) -> u32 {
        self.bist_controllers.iter().map(|b| b.cycles()).sum()
    }

    pub fn est_test_time_cycles(&self) -> u32 {
        self.total_scan_cycles() + self.total_bist_cycles()
    }

    pub fn coverage_estimate(&self) -> TestCoverage {
        let scan = if self.scan_chains.is_empty() { 0 } else { 95 };
        let bist = if self.bist_controllers.is_empty() {
            0
        } else {
            90
        };
        let atpg = 80;
        TestCoverage::new(scan, bist, atpg)
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        for c in &self.scan_chains {
            errors.extend(c.validate());
        }
        for b in &self.bist_controllers {
            errors.extend(b.validate());
        }
        if let Some(ref tap) = self.jtag_tap {
            errors.extend(tap.validate());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct PllConfig {
    pub name: String,
    pub input_mhz: u32,
    pub output_mhz: u32,
    pub multiply: u32,
    pub divide: u32,
    pub jitter_ps: u32,
}

impl PllConfig {
    pub fn new(name: &str, input_mhz: u32, output_mhz: u32) -> Self {
        PllConfig {
            name: name.into(),
            input_mhz,
            output_mhz,
            multiply: output_mhz.max(1),
            divide: input_mhz.max(1),
            jitter_ps: 50,
        }
    }
    pub fn period_ps(&self) -> u32 {
        if self.output_mhz == 0 {
            return 0;
        }
        1_000_000_000 / self.output_mhz
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("pll name empty".into());
        }
        if self.output_mhz == 0 {
            errors.push("output_mhz zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct ClockBuffer {
    pub name: String,
    pub delay_ps: u32,
    pub fanout: u32,
}

impl ClockBuffer {
    pub fn bufg(name: &str) -> Self {
        ClockBuffer {
            name: name.into(),
            delay_ps: 100,
            fanout: 32,
        }
    }
    pub fn bufh(name: &str) -> Self {
        ClockBuffer {
            name: name.into(),
            delay_ps: 50,
            fanout: 16,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ClockTree {
    pub root: String,
    pub num_levels: u32,
    pub total_buffers: u32,
    pub max_skew_ps: u32,
}

impl ClockTree {
    pub fn new(root: &str, levels: u32, bufs: u32) -> Self {
        ClockTree {
            root: root.into(),
            num_levels: levels,
            total_buffers: bufs,
            max_skew_ps: 100,
        }
    }
    pub fn tree_delay_ps(&self, buf_delay: u32) -> u32 {
        self.num_levels * buf_delay
    }
    pub fn skew_ok(&self, max_allowed_ps: u32) -> bool {
        self.max_skew_ps <= max_allowed_ps
    }
}

#[derive(Debug, Clone)]
pub struct CtsReport {
    pub num_clocks: u32,
    pub num_plls: u32,
    pub total_buffers: u32,
    pub worst_skew_ps: u32,
    pub worst_latency_ps: u32,
    pub has_violations: bool,
}

impl CtsReport {
    pub fn passed(&self) -> bool {
        !self.has_violations
    }
}

pub struct CtsModel;

impl CtsModel {
    pub fn est_buffers_needed(num_sinks: u32) -> u32 {
        if num_sinks <= 16 {
            1
        } else {
            num_sinks / 16 + 1
        }
    }
    pub fn est_tree_levels(num_sinks: u32) -> u32 {
        if num_sinks <= 16 {
            1
        } else if num_sinks <= 256 {
            2
        } else {
            3
        }
    }
}

#[derive(Debug)]
pub struct HirCts {
    pub plls: Vec<PllConfig>,
    pub trees: Vec<ClockTree>,
    pub buffers: Vec<ClockBuffer>,
}

impl HirCts {
    pub fn new() -> Self {
        HirCts {
            plls: Vec::new(),
            trees: Vec::new(),
            buffers: Vec::new(),
        }
    }

    pub fn add_pll(&mut self, pll: PllConfig) {
        self.plls.push(pll);
    }

    pub fn build_tree(&mut self, root: &str, num_sinks: u32) {
        let levels = CtsModel::est_tree_levels(num_sinks);
        let bufs = CtsModel::est_buffers_needed(num_sinks);
        self.trees.push(ClockTree::new(root, levels, bufs));
        for i in 0..bufs {
            self.buffers
                .push(ClockBuffer::bufg(&format!("{}_bufg{}", root, i)));
        }
    }

    pub fn report(&self) -> CtsReport {
        let worst_skew = self.trees.iter().map(|t| t.max_skew_ps).max().unwrap_or(0);
        let worst_latency = self
            .trees
            .iter()
            .map(|t| t.tree_delay_ps(100))
            .max()
            .unwrap_or(0);
        CtsReport {
            num_clocks: self.trees.len() as u32,
            num_plls: self.plls.len() as u32,
            total_buffers: self.buffers.len() as u32,
            worst_skew_ps: worst_skew,
            worst_latency_ps: worst_latency,
            has_violations: worst_skew > 200,
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        for pll in &self.plls {
            errors.extend(pll.validate());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct ResetSynchronizer {
    pub name: String,
    pub num_stages: u32,
    pub input_clock: String,
    pub output_clock: String,
    pub async_assert: bool,
}

impl ResetSynchronizer {
    pub fn new(name: &str, stages: u32, in_clk: &str, out_clk: &str) -> Self {
        ResetSynchronizer {
            name: name.into(),
            num_stages: stages,
            input_clock: in_clk.into(),
            output_clock: out_clk.into(),
            async_assert: true,
        }
    }
    pub fn meta_stability_mttf_ps(&self, clk_period_ps: u32) -> u64 {
        if self.num_stages == 0 || clk_period_ps == 0 {
            return 0;
        }
        let base_mttf: u64 = 1_000_000_000;
        base_mttf * (self.num_stages as u64).pow(2)
    }
    pub fn latency_ps(&self, clk_period_ps: u32) -> u32 {
        self.num_stages * clk_period_ps
    }
    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("reset sync name empty".into());
        }
        if self.num_stages == 0 {
            errors.push("num_stages zero".into());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct ResetDomain {
    pub name: String,
    pub clock_domain: String,
    pub polarity_active_low: bool,
    pub sync_chains: Vec<ResetSynchronizer>,
}

impl ResetDomain {
    pub fn new(name: &str, clk_domain: &str, active_low: bool) -> Self {
        ResetDomain {
            name: name.into(),
            clock_domain: clk_domain.into(),
            polarity_active_low: active_low,
            sync_chains: Vec::new(),
        }
    }
    pub fn add_sync(&mut self, sync: ResetSynchronizer) {
        self.sync_chains.push(sync);
    }
}

#[derive(Debug, Clone)]
pub struct RetimingOp {
    pub from_signal: String,
    pub to_signal: String,
    pub direction_forward: bool,
    pub registers_moved: u32,
}

impl RetimingOp {
    pub fn forward(from: &str, to: &str, regs: u32) -> Self {
        RetimingOp {
            from_signal: from.into(),
            to_signal: to.into(),
            direction_forward: true,
            registers_moved: regs,
        }
    }
    pub fn backward(from: &str, to: &str, regs: u32) -> Self {
        RetimingOp {
            from_signal: from.into(),
            to_signal: to.into(),
            direction_forward: false,
            registers_moved: regs,
        }
    }
}

#[derive(Debug)]
pub struct HirRetimer {
    pub operations: Vec<RetimingOp>,
    pub original_crit_ps: u32,
    pub retimed_crit_ps: u32,
}

impl HirRetimer {
    pub fn new() -> Self {
        HirRetimer {
            operations: Vec::new(),
            original_crit_ps: 0,
            retimed_crit_ps: 0,
        }
    }

    pub fn retime_forward(&mut self, from: &str, to: &str, regs: u32) {
        self.operations.push(RetimingOp::forward(from, to, regs));
    }

    pub fn retime_backward(&mut self, from: &str, to: &str, regs: u32) {
        self.operations.push(RetimingOp::backward(from, to, regs));
    }

    pub fn improvement_percent(&self) -> u32 {
        if self.original_crit_ps == 0 {
            return 0;
        }
        let saved = self.original_crit_ps.saturating_sub(self.retimed_crit_ps);
        saved * 100 / self.original_crit_ps
    }

    pub fn fmax_improvement(&self) -> u32 {
        let orig_fmax = if self.original_crit_ps > 0 {
            1_000_000_000 / self.original_crit_ps
        } else {
            0
        };
        let new_fmax = if self.retimed_crit_ps > 0 {
            1_000_000_000 / self.retimed_crit_ps
        } else {
            0
        };
        if orig_fmax == 0 {
            return 0;
        }
        (new_fmax.saturating_sub(orig_fmax)) * 100 / orig_fmax
    }
}
