use super::*;

// ============================================================================
// HIR Optimizer — dead signal elimination + constant folding
// ============================================================================

pub struct HirOptimizer {
    pub(crate) removed_signals: u32,
    pub(crate) removed_assigns: u32,
    pub(crate) folded_constants: u32,
    pub(crate) merged_assigns: u32,
    pub(crate) pass_count: u32,
}

impl HirOptimizer {
    pub fn new() -> Self {
        HirOptimizer {
            removed_signals: 0,
            removed_assigns: 0,
            folded_constants: 0,
            merged_assigns: 0,
            pass_count: 0,
        }
    }

    pub fn optimize(&mut self, hir: &mut HirModule) {
        loop {
            let before_signals = hir.signals.len();
            let before_assigns = hir.assigns.len();
            let before_folded = self.folded_constants;
            let before_merged = self.merged_assigns;

            self.dead_signal_elimination(hir);
            self.constant_fold_assigns(hir);
            self.merge_chained_assigns(hir);

            let changed = hir.signals.len() != before_signals
                || hir.assigns.len() != before_assigns
                || self.folded_constants != before_folded
                || self.merged_assigns != before_merged;

            self.pass_count += 1;
            if !changed || self.pass_count >= 10 {
                break;
            }
        }
    }

    pub fn stats(&self) -> (u32, u32, u32, u32) {
        (
            self.removed_signals,
            self.removed_assigns,
            self.folded_constants,
            self.merged_assigns,
        )
    }

    pub fn resource_estimate(&self, hir: &HirModule) -> HirResourceEstimate {
        let mut luts = 0u32;
        let mut ffs = 0u32;
        let mut bram18 = 0u32;
        let mut dsp48 = 0u32;

        for sig in &hir.signals {
            match sig.kind {
                HwSignalKind::Reg => ffs += sig.ty.hw_width(),
                HwSignalKind::Wire => luts += sig.ty.hw_width() / 2,
            }
        }
        for _ in &hir.assigns {
            luts += 1;
        }
        for blk in &hir.always_blocks {
            luts += blk.body.len() as u32 * 2;
        }
        for mem in &hir.memories {
            bram18 += mem.bram18_count();
        }
        for fifo in &hir.fifos {
            bram18 += if fifo.total_bits() > 0 {
                fifo.total_bits() / 18432 + 1
            } else {
                0
            };
        }
        for bus in &hir.bus_ports {
            luts += bus.port_count() / 4;
        }
        for apb in &hir.apb_bridges {
            luts += apb.num_peripherals * 10;
        }
        for gf16 in &hir.gf16_accels {
            dsp48 += gf16.dsp48_count();
            bram18 += gf16.bram_count();
            luts += gf16.num_multipliers * 50;
        }
        for tc in &hir.ternary_cores {
            dsp48 += tc.dsp_count();
            bram18 += tc.bram_count();
            luts += tc.lut_estimate();
        }

        HirResourceEstimate {
            luts,
            ffs,
            bram18,
            dsp48,
            io_pins: hir.ports.len() as u32,
        }
    }

    pub(crate) fn dead_signal_elimination(&mut self, hir: &mut HirModule) {
        let used_names: std::collections::HashSet<String> = {
            let mut used = std::collections::HashSet::new();
            for p in &hir.ports {
                used.insert(p.name.clone());
            }
            for a in &hir.assigns {
                used.insert(a.target.clone());
                Self::extract_names(&a.value, &mut used);
            }
            for blk in &hir.always_blocks {
                for stmt in &blk.body {
                    Self::collect_stmt_names(stmt, &mut used);
                }
            }
            for inst in &hir.instances {
                for (_, sig) in &inst.port_map {
                    used.insert(sig.clone());
                }
            }
            for mem in &hir.memories {
                used.insert(mem.name.clone());
                for p in &mem.ports {
                    used.insert(p.name.clone());
                }
            }
            used
        };

        let before = hir.signals.len();
        hir.signals.retain(|s| {
            let keep = used_names.contains(&s.name) || s.kind == HwSignalKind::Reg;
            if !keep {
                self.removed_signals += 1;
            }
            keep
        });
        let _removed = before - hir.signals.len();
    }

    pub(crate) fn constant_fold_assigns(&mut self, hir: &mut HirModule) {
        let assign_targets: std::collections::HashSet<String> =
            hir.assigns.iter().map(|a| a.target.clone()).collect();
        let const_vals: std::collections::HashMap<String, String> = {
            let mut vals = std::collections::HashMap::new();
            for sig in &hir.signals {
                if sig.kind == HwSignalKind::Wire
                    && !sig.reset_value.is_empty()
                    && !assign_targets.contains(&sig.name)
                {
                    vals.insert(sig.name.clone(), sig.reset_value.clone());
                }
            }
            vals
        };

        for assign in &mut hir.assigns {
            if let Some(val) = const_vals.get(&assign.value) {
                assign.value = val.clone();
                self.folded_constants += 1;
            }
        }
    }

    pub(crate) fn merge_chained_assigns(&mut self, hir: &mut HirModule) {
        let assign_map: std::collections::HashMap<String, String> = {
            let mut map = std::collections::HashMap::new();
            for a in &hir.assigns {
                if !a.target.is_empty() && !a.value.is_empty() {
                    map.insert(a.target.clone(), a.value.clone());
                }
            }
            map
        };

        for assign in &mut hir.assigns {
            if let Some(val) = assign_map.get(&assign.value) {
                assign.value = val.clone();
                self.merged_assigns += 1;
            }
        }
    }

    pub(crate) fn extract_names(expr: &str, names: &mut std::collections::HashSet<String>) {
        let candidate: String = expr
            .chars()
            .filter(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if !candidate.is_empty() {
            names.insert(candidate);
        }
        for part in expr.split(|c: char| !c.is_alphanumeric() && c != '_') {
            if !part.is_empty() {
                names.insert(part.to_string());
            }
        }
    }

    pub(crate) fn collect_stmt_names(stmt: &HirAlwaysStmt, names: &mut std::collections::HashSet<String>) {
        if !stmt.target.is_empty() {
            names.insert(stmt.target.clone());
        }
        if !stmt.value.is_empty() {
            Self::extract_names(&stmt.value, names);
        }
        if !stmt.condition.is_empty() {
            Self::extract_names(&stmt.condition, names);
        }
        for s in &stmt.body {
            Self::collect_stmt_names(s, names);
        }
    }
}
