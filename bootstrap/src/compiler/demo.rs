#[allow(unused_imports)] // this submodule names nothing from its siblings
use super::*;

#[derive(Debug, Clone)]
pub struct DemoKernel {
    pub name: String,
    pub instr_count: u32,
    pub gf16_ops: u32,
    pub alu_ops: u32,
    pub mem_ops: u32,
}

impl DemoKernel {
    pub fn hello_trinity() -> Self {
        DemoKernel {
            name: "hello_trinity".into(),
            instr_count: 12,
            gf16_ops: 4,
            alu_ops: 6,
            mem_ops: 2,
        }
    }

    pub fn gf16_mac_demo() -> Self {
        DemoKernel {
            name: "gf16_mac_demo".into(),
            instr_count: 20,
            gf16_ops: 10,
            alu_ops: 6,
            mem_ops: 4,
        }
    }

    pub fn kernel_size_bytes(&self) -> u32 {
        self.instr_count * 4
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("kernel name must not be empty".to_string());
        }
        if self.instr_count == 0 {
            errors.push("kernel instr_count must be positive".to_string());
        }
        errors
    }
}

#[derive(Debug, Clone)]
pub struct PipeResult {
    pub cycles: u32,
    pub instr_retired: u32,
    pub stalls: u32,
    pub gf16_results: u32,
    pub errors: u32,
}

impl PipeResult {
    pub fn ok(cycles: u32, retired: u32, gf16: u32) -> Self {
        PipeResult {
            cycles,
            instr_retired: retired,
            stalls: 0,
            gf16_results: gf16,
            errors: 0,
        }
    }

    pub fn error(cycles: u32, errors: u32) -> Self {
        PipeResult {
            cycles,
            instr_retired: 0,
            stalls: 0,
            gf16_results: 0,
            errors,
        }
    }

    pub fn ipc(&self) -> u32 {
        if self.cycles == 0 {
            return 0;
        }
        self.instr_retired * 100 / self.cycles
    }

    pub fn cpi(&self) -> u32 {
        if self.instr_retired == 0 {
            return 0;
        }
        self.cycles / self.instr_retired
    }

    pub fn gf16_throughput(&self, clock_mhz: u32) -> u32 {
        if self.cycles == 0 || clock_mhz == 0 {
            return 0;
        }
        self.gf16_results * clock_mhz * 1000 / self.cycles
    }

    pub fn passed(&self) -> bool {
        self.errors == 0 && self.instr_retired > 0
    }
}

#[derive(Debug, Clone)]
pub struct DemoConfig {
    pub kernel: DemoKernel,
    pub clock_mhz: u32,
    pub max_cycles: u32,
    pub trace_enabled: bool,
    pub formal_check: bool,
}

impl DemoConfig {
    pub fn new(kernel: DemoKernel) -> Self {
        DemoConfig {
            kernel,
            clock_mhz: 100,
            max_cycles: 100_000,
            trace_enabled: true,
            formal_check: true,
        }
    }

    pub fn sim_time_us(&self, cycles: u32) -> u32 {
        if self.clock_mhz == 0 {
            return 0;
        }
        cycles / self.clock_mhz
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = self.kernel.validate();
        if self.clock_mhz == 0 {
            errors.push("clock_mhz must be positive".to_string());
        }
        if self.max_cycles == 0 {
            errors.push("max_cycles must be positive".to_string());
        }
        errors
    }
}
