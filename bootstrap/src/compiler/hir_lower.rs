use super::*;

#[derive(Debug)]
pub struct HirModule {
    pub name: String,
    pub ports: Vec<HirPort>,
    pub signals: Vec<HirSignal>,
    pub assigns: Vec<HirAssign>,
    pub always_blocks: Vec<HirAlwaysBlock>,
    pub instances: Vec<HirInstance>,
    pub memories: Vec<HirMemory>,
    pub clock_domains: Vec<HirClockDomain>,
    pub clock_crossings: Vec<HirClockCrossing>,
    pub fifos: Vec<HirFifo>,
    pub bus_ports: Vec<HirBusPort>,
    pub apb_bridges: Vec<HirApbBridge>,
    pub gf16_accels: Vec<HirGf16Accel>,
    pub formal_asserts: Vec<HirFormalAssert>,
    pub formal_covers: Vec<HirCoverPoint>,
    pub formal_assumes: Vec<HirFormalAssume>,
    pub formal_config: Option<HirFormalConfig>,
    pub ternary_cores: Vec<HirTernaryCore>,
}

impl HirModule {
    pub fn new(name: &str) -> Self {
        HirModule {
            name: name.to_string(),
            ports: Vec::new(),
            signals: Vec::new(),
            assigns: Vec::new(),
            always_blocks: Vec::new(),
            instances: Vec::new(),
            memories: Vec::new(),
            clock_domains: Vec::new(),
            clock_crossings: Vec::new(),
            fifos: Vec::new(),
            bus_ports: Vec::new(),
            apb_bridges: Vec::new(),
            gf16_accels: Vec::new(),
            formal_asserts: Vec::new(),
            formal_covers: Vec::new(),
            formal_assumes: Vec::new(),
            formal_config: None,
            ternary_cores: Vec::new(),
        }
    }

    pub fn validate(&self) -> Vec<String> {
        let mut errors = Vec::new();
        if self.name.is_empty() {
            errors.push("module name must not be empty".to_string());
        }
        for i in 0..self.ports.len() {
            for j in (i + 1)..self.ports.len() {
                if self.ports[i].name == self.ports[j].name {
                    errors.push(format!("duplicate port name: {}", self.ports[i].name));
                }
            }
        }
        for i in 0..self.signals.len() {
            for j in (i + 1)..self.signals.len() {
                if self.signals[i].name == self.signals[j].name {
                    errors.push(format!("duplicate signal name: {}", self.signals[i].name));
                }
            }
        }
        for mem in &self.memories {
            errors.extend(mem.validate());
        }
        for bus in &self.bus_ports {
            errors.extend(bus.validate());
        }
        for apb in &self.apb_bridges {
            errors.extend(apb.validate());
        }
        for gf16 in &self.gf16_accels {
            errors.extend(gf16.validate());
        }
        for fa in &self.formal_asserts {
            errors.extend(fa.validate());
        }
        for fc in &self.formal_covers {
            errors.extend(fc.validate());
        }
        for fam in &self.formal_assumes {
            errors.extend(fam.validate());
        }
        if let Some(ref fcfg) = self.formal_config {
            errors.extend(fcfg.validate());
        }
        for tc in &self.ternary_cores {
            errors.extend(tc.validate());
        }
        errors
    }
}

pub struct AstToHir;

impl AstToHir {
    pub fn convert(ast: &Node) -> Result<HirModule, String> {
        let module_name = if !ast.name.is_empty() {
            ast.name.clone()
        } else {
            "unknown".to_string()
        };

        let mut hir = HirModule::new(&module_name);

        for child in &ast.children {
            match child.kind {
                NodeKind::ConstDecl => {
                    Self::convert_const_to_signal(child, &mut hir)?;
                }
                NodeKind::EnumDecl => {
                    Self::convert_enum_to_signal(child, &mut hir)?;
                }
                NodeKind::StructDecl => {
                    Self::convert_struct_to_bundle(child, &mut hir)?;
                }
                NodeKind::FnDecl => {
                    Self::convert_fn_to_comb(child, &mut hir)?;
                }
                _ => {}
            }
        }

        let errors = hir.validate();
        if !errors.is_empty() {
            return Err(format!("HIR validation failed: {}", errors.join("; ")));
        }

        Ok(hir)
    }

    pub(crate) fn convert_const_to_signal(node: &Node, hir: &mut HirModule) -> Result<(), String> {
        let hw_type = Self::t27_type_to_hw(&node.extra_type);
        hir.signals.push(HirSignal {
            name: node.name.clone(),
            kind: if node.extra_mutable {
                HwSignalKind::Reg
            } else {
                HwSignalKind::Wire
            },
            ty: hw_type,
            reset_value: if !node.children.is_empty() {
                node.children[0].value.clone()
            } else {
                node.value.clone()
            },
        });
        Ok(())
    }

    pub(crate) fn convert_struct_to_bundle(node: &Node, hir: &mut HirModule) -> Result<(), String> {
        let fields: Vec<(String, HwType)> = node
            .children
            .iter()
            .filter(|c| c.kind == NodeKind::ExprIdentifier && !c.name.is_empty())
            .map(|c| (c.name.clone(), Self::t27_type_to_hw(&c.extra_type)))
            .collect();
        hir.signals.push(HirSignal {
            name: node.name.clone(),
            kind: HwSignalKind::Wire,
            ty: HwType::Bundle(fields),
            reset_value: String::new(),
        });
        Ok(())
    }

    pub(crate) fn convert_fn_to_comb(node: &Node, hir: &mut HirModule) -> Result<(), String> {
        let fn_name = &node.name;
        let ret_type = Self::t27_type_to_hw(&node.extra_return_type);
        if !node.extra_return_type.is_empty() && ret_type.hw_width() > 0 {
            let port_name = format!("{}_result", fn_name);
            hir.ports.push(HirPort {
                name: port_name,
                dir: HwPortDir::Output,
                ty: ret_type,
            });
        }
        for (pname, ptype) in &node.params {
            let hw_ty = Self::t27_type_to_hw(ptype);
            let existing = hir
                .ports
                .iter()
                .find(|p| p.name == *pname && p.dir == HwPortDir::Input && p.ty == hw_ty);
            if existing.is_none() {
                let conflict = hir.ports.iter().any(|p| p.name == *pname);
                let port_name = if conflict {
                    format!("{}_{}", fn_name, pname)
                } else {
                    pname.clone()
                };
                hir.ports.push(HirPort {
                    name: port_name,
                    dir: HwPortDir::Input,
                    ty: hw_ty,
                });
            }
        }
        for stmt in &node.children {
            if stmt.kind == NodeKind::StmtAssign {
                if let (Some(lhs), Some(rhs)) = (stmt.children.first(), stmt.children.get(1)) {
                    hir.assigns.push(HirAssign {
                        target: Self::expr_to_string(lhs),
                        value: Self::expr_to_string(rhs),
                    });
                }
            }
        }
        Ok(())
    }

    pub(crate) fn convert_enum_to_signal(node: &Node, hir: &mut HirModule) -> Result<(), String> {
        let variants: Vec<(String, String)> = node
            .children
            .iter()
            .filter(|c| c.kind == NodeKind::EnumVariant && !c.name.is_empty())
            .map(|c| (c.name.clone(), c.value.clone()))
            .collect();
        hir.signals.push(HirSignal {
            name: node.name.clone(),
            kind: HwSignalKind::Wire,
            ty: HwType::Enum(variants),
            reset_value: String::new(),
        });
        Ok(())
    }

    pub(crate) fn expr_to_string(node: &Node) -> String {
        match node.kind {
            NodeKind::ExprIdentifier => node.name.clone(),
            NodeKind::ExprLiteral => node.value.clone(),
            NodeKind::ExprFieldAccess => {
                if let Some(obj) = node.children.first() {
                    format!("{}.{}", Self::expr_to_string(obj), node.name)
                } else {
                    node.name.clone()
                }
            }
            NodeKind::ExprIndex => {
                if let Some(arr) = node.children.first() {
                    if let Some(idx) = node.children.get(1) {
                        format!(
                            "{}[{}]",
                            Self::expr_to_string(arr),
                            Self::expr_to_string(idx)
                        )
                    } else {
                        Self::expr_to_string(arr)
                    }
                } else {
                    node.name.clone()
                }
            }
            NodeKind::ExprBinary => {
                let lhs = node
                    .children
                    .first()
                    .map(Self::expr_to_string)
                    .unwrap_or_default();
                let rhs = node
                    .children
                    .get(1)
                    .map(Self::expr_to_string)
                    .unwrap_or_default();
                format!("{} {} {}", lhs, node.extra_op, rhs)
            }
            NodeKind::ExprCall => {
                let args: Vec<String> = node
                    .children
                    .iter()
                    .map(Self::expr_to_string)
                    .collect();
                format!("{}({})", node.name, args.join(", "))
            }
            _ => node.name.clone(),
        }
    }

    pub(crate) fn t27_type_to_hw(ty: &str) -> HwType {
        let t = ty.trim();
        match t {
            "bool" => HwType::Bool,
            "u8" => HwType::UInt(8),
            "u16" => HwType::UInt(16),
            "u32" => HwType::UInt(32),
            "u64" => HwType::UInt(64),
            "i8" => HwType::SInt(8),
            "i16" => HwType::SInt(16),
            "i32" => HwType::SInt(32),
            "i64" => HwType::SInt(64),
            "f32" => HwType::Bits(32),
            "f64" => HwType::Bits(64),
            "GF16" | "gf16" => HwType::GF16,
            "" => HwType::Bits(0),
            other => {
                if other.starts_with('[') {
                    if let Some(bracket_end) = other.find(']') {
                        let size_str = &other[1..bracket_end];
                        let elem_str = &other[bracket_end + 1..];
                        if let Ok(size) = size_str.parse::<u32>() {
                            let elem = Self::t27_type_to_hw(elem_str);
                            return HwType::Vector(Box::new(elem), size);
                        }
                    }
                    HwType::Bits(32)
                } else {
                    HwType::Bits(32)
                }
            }
        }
    }
}
