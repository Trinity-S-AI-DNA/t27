#[allow(unused_imports)] // this submodule names nothing from its siblings
use super::*;

#[derive(Debug, Clone, PartialEq)]
pub enum HirSimState {
    Idle,
    Running,
    Paused,
    Done,
    Error,
}

#[derive(Debug, Clone)]
pub struct HirSimConfig {
    pub name: String,
    pub max_cycles: u32,
    pub clock_freq_hz: u32,
    pub trace_enabled: bool,
    pub vcd_output: bool,
    pub break_on_error: bool,
    pub vcd_path: String,
}

impl HirSimConfig {
    pub fn new(name: &str, max_cycles: u32) -> Self {
        HirSimConfig {
            name: name.to_string(),
            max_cycles,
            clock_freq_hz: 100_000_000,
            trace_enabled: false,
            vcd_output: false,
            break_on_error: true,
            vcd_path: String::new(),
        }
    }

    pub fn with_trace(mut self, vcd_path: &str) -> Self {
        self.trace_enabled = true;
        self.vcd_output = true;
        self.vcd_path = vcd_path.to_string();
        self
    }

    pub fn sim_time_ns(&self, cycles: u32) -> u32 {
        if self.clock_freq_hz == 0 {
            return 0;
        }
        ((cycles as u64) * 1_000_000_000 / self.clock_freq_hz as u64) as u32
    }

    pub fn sim_time_us(&self, cycles: u32) -> u32 {
        self.sim_time_ns(cycles) / 1000
    }

    pub fn sim_time_ms(&self, cycles: u32) -> u32 {
        self.sim_time_ns(cycles) / 1_000_000
    }

    pub fn cycles_for_time_ns(&self, ns: u32) -> u32 {
        if self.clock_freq_hz == 0 {
            return 0;
        }
        ((ns as u64) * self.clock_freq_hz as u64 / 1_000_000_000) as u32
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("sim config name must not be empty".to_string());
        }
        if self.max_cycles == 0 {
            errors.push("sim config max_cycles must be positive".to_string());
        }
        if self.clock_freq_hz == 0 {
            errors.push("sim config clock_freq_hz must be positive".to_string());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct HirSimResult {
    pub cycles: u32,
    pub state: HirSimState,
    pub errors: u32,
    pub assertions_fired: u32,
    pub coverage_points: u32,
}

impl HirSimResult {
    pub fn ok(cycles: u32, coverage: u32) -> Self {
        HirSimResult {
            cycles,
            state: HirSimState::Done,
            errors: 0,
            assertions_fired: 0,
            coverage_points: coverage,
        }
    }

    pub fn error(cycles: u32, errors: u32) -> Self {
        HirSimResult {
            cycles,
            state: HirSimState::Error,
            errors,
            assertions_fired: 0,
            coverage_points: 0,
        }
    }

    pub fn is_done(&self) -> bool {
        self.state == HirSimState::Done
    }
    pub fn is_error(&self) -> bool {
        self.state == HirSimState::Error
    }
    pub fn has_errors(&self) -> bool {
        self.errors > 0
    }
    pub fn passed(&self) -> bool {
        self.state == HirSimState::Done && self.errors == 0
    }
}
