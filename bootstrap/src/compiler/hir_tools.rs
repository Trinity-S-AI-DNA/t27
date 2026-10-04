use super::*;

#[derive(Debug, Clone)]
pub struct SvInterface {
    pub name: String,
    pub signals: Vec<(String, u32)>,
}

impl SvInterface {
    pub fn new(name: &str) -> Self {
        SvInterface {
            name: name.into(),
            signals: Vec::new(),
        }
    }
    pub fn add_signal(&mut self, name: &str, width: u32) {
        self.signals.push((name.into(), width));
    }
    pub fn emit(&self) -> String {
        let mut v = String::new();
        v.push_str(&format!("interface {};\n", self.name));
        for (name, width) in &self.signals {
            if *width == 1 {
                v.push_str(&format!("    logic {};\n", name));
            } else {
                v.push_str(&format!("    logic [{}:0] {};\n", width - 1, name));
            }
        }
        v.push_str("endinterface\n");
        v
    }
}

#[derive(Debug)]
pub struct HirSvEmitter {
    pub(crate) output: String,
    pub(crate) indent: usize,
}

impl HirSvEmitter {
    pub fn new() -> Self {
        HirSvEmitter {
            output: String::new(),
            indent: 0,
        }
    }
    pub fn into_string(self) -> String {
        self.output
    }

    pub fn emit_package(&mut self, name: &str, types: &[(&str, u32)]) {
        self.output.push_str(&format!("package {};\n", name));
        for (tname, width) in types {
            self.output.push_str(&format!(
                "    typedef logic [{}:0] {}_t;\n",
                width - 1,
                tname
            ));
        }
        self.output.push_str("endpackage\n\n");
    }

    pub fn emit_interface(&mut self, iface: &SvInterface) {
        self.output.push_str(&iface.emit());
        self.output.push('\n');
    }

    pub fn emit_module_sv(&mut self, hir: &HirModule) {
        self.output.push_str(&format!("module {} (\n", hir.name));
        for (i, port) in hir.ports.iter().enumerate() {
            let dir = match port.dir {
                HwPortDir::Input => "input",
                HwPortDir::Output => "output",
                HwPortDir::Inout => "inout",
            };
            let comma = if i < hir.ports.len() - 1 { "," } else { "" };
            let w = port.ty.hw_width();
            if w <= 1 {
                self.output
                    .push_str(&format!("    {} logic {} {}\n", dir, port.name, comma));
            } else {
                self.output.push_str(&format!(
                    "    {} logic [{}:0] {} {}\n",
                    dir,
                    w - 1,
                    port.name,
                    comma
                ));
            }
        }
        self.output.push_str(");\n");
        for sig in &hir.signals {
            let w = sig.ty.hw_width();
            let kind = if sig.kind == HwSignalKind::Reg {
                "logic"
            } else {
                "wire logic"
            };
            if w <= 1 {
                self.output
                    .push_str(&format!("    {} {};\n", kind, sig.name));
            } else {
                self.output
                    .push_str(&format!("    {} [{}:0] {};\n", kind, w - 1, sig.name));
            }
        }
        self.output.push_str("endmodule\n");
    }
}

#[derive(Debug)]
pub struct HirFirrtlEmitter {
    pub(crate) output: String,
}

impl HirFirrtlEmitter {
    pub fn new() -> Self {
        HirFirrtlEmitter {
            output: String::new(),
        }
    }
    pub fn into_string(self) -> String {
        self.output
    }

    pub fn emit(&mut self, hir: &HirModule) {
        self.output.push_str(&format!("circuit {} :\n", hir.name));
        self.output.push_str(&format!("  module {} :\n", hir.name));
        for port in &hir.ports {
            let dir = match port.dir {
                HwPortDir::Input => "input",
                HwPortDir::Output => "output",
                _ => "output",
            };
            let w = port.ty.hw_width();
            self.output
                .push_str(&format!("    {} {} : UInt<{}>\n", dir, port.name, w));
        }
        for sig in &hir.signals {
            let w = sig.ty.hw_width();
            self.output
                .push_str(&format!("    wire {} : UInt<{}>\n", sig.name, w));
        }
        for assign in &hir.assigns {
            self.output
                .push_str(&format!("    {} <= {}\n", assign.target, assign.value));
        }
    }
}

#[derive(Debug, Clone)]
pub struct HirDiff {
    pub field: String,
    pub left: String,
    pub right: String,
}

#[derive(Debug)]
pub struct HirDiffEngine;

impl HirDiffEngine {
    pub fn diff(a: &HirModule, b: &HirModule) -> Vec<HirDiff> {
        let mut diffs = Vec::new();
        if a.name != b.name {
            diffs.push(HirDiff {
                field: "name".into(),
                left: a.name.clone(),
                right: b.name.clone(),
            });
        }
        if a.ports.len() != b.ports.len() {
            diffs.push(HirDiff {
                field: "port_count".into(),
                left: a.ports.len().to_string(),
                right: b.ports.len().to_string(),
            });
        }
        if a.signals.len() != b.signals.len() {
            diffs.push(HirDiff {
                field: "signal_count".into(),
                left: a.signals.len().to_string(),
                right: b.signals.len().to_string(),
            });
        }
        if a.memories.len() != b.memories.len() {
            diffs.push(HirDiff {
                field: "memory_count".into(),
                left: a.memories.len().to_string(),
                right: b.memories.len().to_string(),
            });
        }
        if a.bus_ports.len() != b.bus_ports.len() {
            diffs.push(HirDiff {
                field: "bus_count".into(),
                left: a.bus_ports.len().to_string(),
                right: b.bus_ports.len().to_string(),
            });
        }
        if a.gf16_accels.len() != b.gf16_accels.len() {
            diffs.push(HirDiff {
                field: "gf16_count".into(),
                left: a.gf16_accels.len().to_string(),
                right: b.gf16_accels.len().to_string(),
            });
        }
        if a.ternary_cores.len() != b.ternary_cores.len() {
            diffs.push(HirDiff {
                field: "ternary_count".into(),
                left: a.ternary_cores.len().to_string(),
                right: b.ternary_cores.len().to_string(),
            });
        }
        diffs
    }
    pub fn equivalent(a: &HirModule, b: &HirModule) -> bool {
        Self::diff(a, b).is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct BuildMetrics {
    pub build_id: u32,
    pub luts: u32,
    pub ffs: u32,
    pub bram18: u32,
    pub dsp48: u32,
    pub fmax_mhz: u32,
    pub power_mw: u32,
    pub timing_met: bool,
}

impl BuildMetrics {
    pub fn new(id: u32, luts: u32, ffs: u32, bram: u32, dsp: u32, fmax: u32, power: u32) -> Self {
        BuildMetrics {
            build_id: id,
            luts,
            ffs,
            bram18: bram,
            dsp48: dsp,
            fmax_mhz: fmax,
            power_mw: power,
            timing_met: true,
        }
    }
}

#[derive(Debug)]
pub struct HirRegressionTracker {
    pub builds: Vec<BuildMetrics>,
}

impl HirRegressionTracker {
    pub fn new() -> Self {
        HirRegressionTracker { builds: Vec::new() }
    }
    pub fn record(&mut self, m: BuildMetrics) {
        self.builds.push(m);
    }
    pub fn latest(&self) -> Option<&BuildMetrics> {
        self.builds.last()
    }
    pub fn lut_regression(&self) -> bool {
        if self.builds.len() < 2 {
            return false;
        }
        let prev = &self.builds[self.builds.len() - 2];
        let curr = &self.builds[self.builds.len() - 1];
        curr.luts > prev.luts * 110 / 100
    }
    pub fn fmax_regression(&self) -> bool {
        if self.builds.len() < 2 {
            return false;
        }
        let prev = &self.builds[self.builds.len() - 2];
        let curr = &self.builds[self.builds.len() - 1];
        curr.fmax_mhz < prev.fmax_mhz * 90 / 100
    }
    pub fn total_builds(&self) -> u32 {
        self.builds.len() as u32
    }
}

#[derive(Debug, Clone)]
pub struct HirFileFingerprint {
    pub path: String,
    pub hash: u64,
    pub timestamp_ms: u64,
}

impl HirFileFingerprint {
    pub fn new(path: &str, hash: u64) -> Self {
        HirFileFingerprint {
            path: path.into(),
            hash,
            timestamp_ms: 0,
        }
    }
}

#[derive(Debug)]
pub struct HirElabCache {
    pub fingerprints: Vec<HirFileFingerprint>,
}

impl HirElabCache {
    pub fn new() -> Self {
        HirElabCache {
            fingerprints: Vec::new(),
        }
    }
    pub fn add(&mut self, fp: HirFileFingerprint) {
        self.fingerprints.push(fp);
    }
    pub fn is_cached(&self, path: &str, hash: u64) -> bool {
        self.fingerprints
            .iter()
            .any(|fp| fp.path == path && fp.hash == hash)
    }
    pub fn invalidate(&mut self, path: &str) {
        self.fingerprints.retain(|fp| fp.path != path);
    }
    pub fn entry_count(&self) -> u32 {
        self.fingerprints.len() as u32
    }
}

#[derive(Debug, Clone)]
pub struct CdcViolation {
    pub signal: String,
    pub src_domain: String,
    pub dst_domain: String,
    pub kind: String,
    pub severity: String,
}

#[derive(Debug)]
pub struct HirCdcChecker;

impl HirCdcChecker {
    pub fn check(module: &HirModule) -> Vec<CdcViolation> {
        let mut violations = Vec::new();
        let domains: Vec<_> = module
            .clock_domains
            .iter()
            .map(|d| d.name.clone())
            .collect();
        if domains.len() < 2 {
            return violations;
        }
        for sig in &module.signals {
            if sig.kind == HwSignalKind::Reg {
                let used_across = module
                    .assigns
                    .iter()
                    .filter(|a| a.value.contains(&sig.name))
                    .count();
                if used_across > 0 && domains.len() > 1 {
                    violations.push(CdcViolation {
                        signal: sig.name.clone(),
                        src_domain: domains[0].clone(),
                        dst_domain: if domains.len() > 1 {
                            domains[1].clone()
                        } else {
                            domains[0].clone()
                        },
                        kind: "missing_sync".into(),
                        severity: "error".into(),
                    });
                }
            }
        }
        violations
    }
    pub fn has_violations(module: &HirModule) -> bool {
        !Self::check(module).is_empty()
    }
}

#[derive(Debug, Clone)]
pub struct LintViolation {
    pub rule: String,
    pub signal: String,
    pub message: String,
    pub severity: String,
}

#[derive(Debug)]
pub struct HirLinter {
    pub rules: Vec<String>,
}

impl HirLinter {
    pub fn new() -> Self {
        HirLinter {
            rules: vec![
                "reset_all_regs".into(),
                "no_unnamed_signals".into(),
                "clock_naming".into(),
                "reset_polarity".into(),
                "signal_width_consistency".into(),
            ],
        }
    }

    pub fn lint(module: &HirModule) -> Vec<LintViolation> {
        let mut violations = Vec::new();
        let has_rst = module.ports.iter().any(|p| p.ty.is_reset_like());
        if has_rst {
            for sig in &module.signals {
                if sig.kind == HwSignalKind::Reg && sig.reset_value.is_empty() {
                    violations.push(LintViolation {
                        rule: "reset_all_regs".into(),
                        signal: sig.name.clone(),
                        message: "register missing reset value".into(),
                        severity: "warning".into(),
                    });
                }
            }
        }
        for sig in &module.signals {
            if sig.name.starts_with('_') || sig.name.len() < 2 {
                violations.push(LintViolation {
                    rule: "no_unnamed_signals".into(),
                    signal: sig.name.clone(),
                    message: "signal name too short".into(),
                    severity: "info".into(),
                });
            }
        }
        for port in &module.ports {
            if port.ty.is_clock_like() && !port.name.contains("clk") {
                violations.push(LintViolation {
                    rule: "clock_naming".into(),
                    signal: port.name.clone(),
                    message: "clock should contain 'clk'".into(),
                    severity: "warning".into(),
                });
            }
        }
        violations
    }
    pub fn lint_count(module: &HirModule) -> u32 {
        Self::lint(module).len() as u32
    }
}

#[derive(Debug, Clone)]
pub struct DepNode {
    pub name: String,
    pub dependencies: Vec<String>,
    pub depth: u32,
}

#[derive(Debug)]
pub struct HirDepGraph {
    pub nodes: Vec<DepNode>,
}

impl HirDepGraph {
    pub fn new() -> Self {
        HirDepGraph { nodes: Vec::new() }
    }
    pub fn add_module(&mut self, name: &str, deps: &[&str]) {
        let depth = if deps.is_empty() {
            0
        } else {
            self.nodes
                .iter()
                .filter(|n| deps.contains(&n.name.as_str()))
                .map(|n| n.depth)
                .max()
                .unwrap_or(0)
                + 1
        };
        self.nodes.push(DepNode {
            name: name.into(),
            dependencies: deps.iter().map(|s| s.to_string()).collect(),
            depth,
        });
    }
    pub fn topological_order(&self) -> Vec<&str> {
        let mut sorted: Vec<&DepNode> = self.nodes.iter().collect();
        sorted.sort_by_key(|n| n.depth);
        sorted.iter().map(|n| n.name.as_str()).collect()
    }
    pub fn has_cycle(&self) -> bool {
        for node in &self.nodes {
            if node.dependencies.contains(&node.name) {
                return true;
            }
        }
        for node in &self.nodes {
            for dep in &node.dependencies {
                if let Some(dep_node) = self.nodes.iter().find(|n| n.name == *dep) {
                    if dep_node.dependencies.contains(&node.name) {
                        return true;
                    }
                }
            }
        }
        false
    }
    pub fn leaf_modules(&self) -> Vec<&str> {
        self.nodes
            .iter()
            .filter(|n| n.dependencies.is_empty())
            .map(|n| n.name.as_str())
            .collect()
    }
    pub fn max_depth(&self) -> u32 {
        self.nodes.iter().map(|n| n.depth).max().unwrap_or(0)
    }
}

#[derive(Debug, Clone)]
pub struct CoverGroup {
    pub name: String,
    pub bins: u32,
    pub hits: u32,
}

impl CoverGroup {
    pub fn new(name: &str, bins: u32) -> Self {
        CoverGroup {
            name: name.into(),
            bins,
            hits: 0,
        }
    }
    pub fn coverage_percent(&self) -> u32 {
        if self.bins == 0 {
            return 100;
        }
        self.hits * 100 / self.bins
    }
    pub fn is_covered(&self) -> bool {
        self.coverage_percent() >= 100
    }
}

#[derive(Debug)]
pub struct HirCoverageModel {
    pub groups: Vec<CoverGroup>,
}

impl HirCoverageModel {
    pub fn new() -> Self {
        HirCoverageModel { groups: Vec::new() }
    }
    pub fn add_group(&mut self, name: &str, bins: u32) {
        self.groups.push(CoverGroup::new(name, bins));
    }
    pub fn hit(&mut self, group_name: &str) {
        if let Some(g) = self.groups.iter_mut().find(|g| g.name == group_name) {
            g.hits += 1;
        }
    }
    pub fn total_coverage(&self) -> u32 {
        if self.groups.is_empty() {
            return 100;
        }
        self.groups
            .iter()
            .map(|g| g.coverage_percent())
            .sum::<u32>()
            / self.groups.len() as u32
    }
    pub fn is_complete(&self) -> bool {
        self.total_coverage() >= 90
    }
    pub fn uncovered(&self) -> Vec<&str> {
        self.groups
            .iter()
            .filter(|g| !g.is_covered())
            .map(|g| g.name.as_str())
            .collect()
    }
}
