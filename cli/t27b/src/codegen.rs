//! AArch64 code generation from the t27b IR: one pass per function, directly
//! to machine words; the laws live in specs (tested there, L4), this is their emitter:
//! * Canonical register form, register classes, frame layout and stack
//!   probing: specs/tri/t27b/frame_layout.t27 (x0-x7 args, x8 scratch,
//!   x9-x15 temps, x16/x17 spill scratch, x18 untouched, x19-x28 homes,
//!   x29/x30 fp/lr; slots, saved callee-saved, temp slots, aggregate area
//!   below x29; big frames probed one page at a time, #7367), narrow-type
//!   normalisation by specs/tri/t27b/narrow_law.t27.
//! * Memory. Loads and stores take the narrowest instruction for the type
//!   (`ldrsb w` for i8, `ldrh` for u16, ...), so a loaded value is already in
//!   canonical form. A slot access close to x29 is one `ldur`/`stur`; read-only
//!   data is reached with `adrp` + `add`, resolved by the JIT loader or by
//!   PAGE21/PAGEOFF12 relocations in the object file. Large copies loop with
//!   x30 as the end pointer, which forces a frame.
//! * Traps: the stub law (site-recording vs `brk`, the assert_eq ABI, the reach) is specs/tri/t27b/trap_plan.t27.
//! * Calls inside the module are `bl` with the offset filled in by `link`.
use crate::a64::{self, Cond, Ext, LogOp, Reg, Shift, SP, ZR};
use crate::ir::*;
use crate::lower::me;
use crate::lower::pass_event;
use std::collections::HashMap;

// t27b-generated inline decision source of truth: specs/tri/t27b/inline.t27.
#[path = "../../../gen/rust/tri/t27b/inline.rs"]
#[allow(dead_code, unused_parens)]
pub(crate) mod inline_decision;
#[path = "../../../gen/rust/tri/t27b/narrow_law.rs"]
#[allow(dead_code, unused_parens)]
pub(crate) mod narrow_law;
// t27b-generated home-plan source of truth: specs/tri/t27b/home_plan.t27.
#[path = "../../../gen/rust/tri/t27b/home_plan.rs"]
#[allow(dead_code, unused_parens)]
pub(crate) mod home_plan;
// t27b-generated frame-layout source of truth: specs/tri/t27b/frame_layout.t27.
#[path = "../../../gen/rust/tri/t27b/frame_layout.rs"]
#[allow(dead_code, unused_parens)]
pub(crate) mod frame_layout;
#[path = "../../../gen/rust/tri/t27b/flow_plan.rs"] #[allow(dead_code, unused_parens)] // specs/tri/t27b/flow_plan.t27
pub(crate) mod flow_plan;
use flow_plan as fp;
// t27b-generated trap stub law: specs/tri/t27b/trap_plan.t27.
#[path = "../../../gen/rust/tri/t27b/trap_plan.rs"]
#[allow(dead_code, unused_parens)]
pub(crate) mod trap_plan;
#[path = "../../../gen/rust/tri/t27b/ifconv_plan.rs"] // specs/tri/t27b/ifconv_plan.t27
#[allow(dead_code, unused_parens)]
mod ifc;
// cinc peephole: cset + add -> cinc (specs/tri/t27b/cinc_peephole_plan.t27).
#[path = "../../../gen/rust/tri/t27b/cinc_peephole_plan.rs"]
#[allow(dead_code, unused_parens)]
mod cp;
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TrapStyle {
    /// In-process JIT: stubs record the site and branch to `trap_common`.
    Jit,
    /// Object file: stubs are `brk #kind`.
    Brk,
    /// ELF object file (specs/tri/t27b/elf.t27): `brk` stubs, and module-level vars in .data.
    Elf,
}
/// Machine code of one function before linking.
#[derive(Clone, Debug)]
pub struct FuncCode {
    pub func: FuncId,
    pub code: Vec<u32>,
    /// Word index of every `bl`, with its callee.
    pub calls: Vec<(usize, FuncId)>,
    /// Word index of every `b trap_common`.
    pub trap_jumps: Vec<usize>,
    /// Word index of every `adrp` (followed by its `add`), with the blob.
    pub data_refs: Vec<(usize, u32)>,
}
const GLOBAL_IN_OBJECT: &str = "module-level var in an object file";
/// A function the generator cannot encode (frame or branch range limits).
#[derive(Clone, Debug)]
pub struct CodegenError {
    pub func: String,
    pub line: u32,
    pub construct: &'static str,
    pub detail: String,
}
// Register classes and frame constants: specs/tri/t27b/frame_layout.t27 (mounted below), tested there (L4).
const X0: Reg = frame_layout::X0 as Reg;
const X8: Reg = frame_layout::SCRATCH as Reg;
const X16: Reg = frame_layout::SPILL_A as Reg;
const X17: Reg = frame_layout::SPILL_B as Reg;
const TEMP_REGS: usize = frame_layout::TEMP_COUNT as usize; // x9..x15
const MAX_SLOT_BYTES: u32 = frame_layout::MAX_SLOT_BYTES;
/// Largest aggregate area of one frame: each slot is then at most two SUB words below x29 (a64::sub_const).
pub const MAX_AGG_BYTES: u32 = (a64::SUB_CONST_REACH - 16) as u32;
/// Largest frame allocated in one step; the probe law lives in frame_layout.t27 (#7367).
const MAX_UNPROBED_FRAME: usize = frame_layout::MAX_UNPROBED_FRAME as usize;
/// One step of a probed frame: the smallest page size t27b runs on.
const PROBE_STEP: usize = frame_layout::PROBE_STEP as usize;
const LR: Reg = frame_layout::LR as Reg; const FP: Reg = frame_layout::FP as Reg; // x29/x30
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Home {
    None,
    Reg(Reg),
    /// Byte offset from sp.
    Slot(u32),
}
/// Where an evaluated value is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum V {
    /// A register owned by somebody else (a variable home, or the requested
    /// destination). Read-only for the consumer.
    Reg(Reg),
    /// Temp stack entry (x9+i for i < 7, else a frame slot).
    Temp(usize),
    /// A constant not yet materialised.
    Const(i128),
}
type Label = usize;
enum Stub {
    Site(SiteId),
    AssertEq(SiteId, Reg, Reg),
    Brk(TrapKind),
}
/// Float `ty` from general register `rn` to FP register `rd`, from FP register `rn` to general register `rd`
/// in canonical form, and a double-precision FP instruction `w` in `ty`'s precision: a64.t27's choices.
fn fp_in(ty: Ty, rd: Reg, rn: Reg) -> u32 { a64::fmov_in(ty == Ty::F32, rd, rn) }
fn fp_out(ty: Ty, rd: Reg, rn: Reg) -> u32 { a64::fmov_out(ty == Ty::F32, rd, rn) }
fn fp_op(ty: Ty, w: u32) -> u32 { a64::fp_prec(ty == Ty::F32, w) }
fn narrow_ext(ty: Ty) -> Option<Ext> {
    match narrow_law::narrow_ext(ty.bits(), ty.signed(), ty == Ty::Bool) {
        0 => Some(Ext::Uxtb),
        1 => Some(Ext::Uxth),
        4 => Some(Ext::Sxtb),
        5 => Some(Ext::Sxth),
        _ => None,
    }
}
/// The one instruction that puts the low `ty.bits()` bits of `n` into `d` in canonical form: a64.t27's `narrow_word`.
fn narrow_word(sf: bool, d: Reg, n: Reg, ty: Ty) -> Option<u32> { Some(a64::narrow_word(sf, d, n, ty.bits(), ty.signed())).filter(|&w| w != 0) }
/// The condition after `cmp` (`fcmp` for a float) that holds when `op` does: specs/tri/t27b/cmp_op.t27's `cond_bits`.
fn cond_for(op: CmpOp, ty: Ty) -> Cond { Cond::from_bits(co::cond_bits(op as u8, ty.is_float(), ty.signed())) }
/// d registers used as scratch for one floating point operation. Values
/// live in X registers as bit patterns between operations; d8-d15 (callee
/// saved) are never touched.
const D16: Reg = 16;
const D17: Reg = 17;
struct Gen<'a> {
    prog: &'a Program,
    f: &'a Func,
    style: TrapStyle,
    code: Vec<u32>,
    labels: Vec<Option<usize>>,
    fixes: Vec<(usize, Label)>,
    calls: Vec<(usize, FuncId)>,
    trap_jumps: Vec<usize>,
    homes: Vec<Home>,
    depth: usize,
    temp_base: u32,
    max_slot: usize,
    loops: Vec<(Label, Label)>,
    stubs: Vec<(Label, Stub)>,
    stub_by_site: HashMap<SiteId, Label>,
    brk_by_kind: HashMap<u32, Label>,
    ret_label: Label,
    ret_jumps: Vec<usize>,
    used_callee: Vec<Reg>,
    nvar_slots: u32,
    has_call: bool,
    error: Option<String>,
    /// Offset of each `Func::slots` entry from the bottom of the aggregate area.
    agg_off: Vec<u32>,
    /// Size of the aggregate area (a multiple of 16).
    agg_bytes: u32,
    /// x30 is used as scratch (copy loops): the function needs a frame.
    uses_lr: bool,
    /// Some parameter arrives on the stack (read from x29, so a frame).
    stack_params: bool,
    data_refs: Vec<(usize, u32)>,
    /// middle_end.t27 LICM_CONST: constants built once in the prologue (canonical value, sf, register).
    hoist: Vec<(u64, bool, Reg)>,
}

// ----------------------------------------------------------------------------------------------------------
// PASS_SSA slice (#14012, middle_end.t27 ssa_inc_facts): the INC-IF fold.
//   w = w + c;  if (w cmp k) { A } else { B }
// becomes
//   vt = w + c;  if (vt cmp k) { A' } else { B'; w = vt }
// so an arm's `w - c` reads the pre-increment home of w (ordered selects,
// ifconv_plan.t27 arm_reads_ok_ordered) and the separate `sub w, #c` disappears.
// ----------------------------------------------------------------------------------------------------------
fn ssa_local_inc(f: &mut Func) -> bool {
    let mut ctr = 0u32;
    ssa_body(&mut f.body, &mut f.vars, &mut ctr)
}

/// The step statement: `w = w + c` with `w` U64 and `0 < c < 4096`.
fn ssa_step(s: &Stmt) -> Option<(VarId, i128, ArithOp)> {
    if let Stmt::Assign { var: w, value } = s {
        if let ExprKind::Arith { op: o @ (ArithOp::Add | ArithOp::AddW), lhs, rhs, .. } = &value.kind {
            if value.ty == Ty::U64 {
                if let (ExprKind::Var(x), ExprKind::Const(c)) = (&lhs.kind, &rhs.kind) {
                    if *x == *w && (1..4096).contains(c) {
                        return Some((*w, *c, *o));
                    }
                }
            }
        }
    }
    None
}

/// Does every read of `w` in this arm value sit in the fold shape `w - c`, or is a plain
/// `Var(w)` (a read of the NEW w)? Anything else (a call argument, a deeper mix) refuses.
fn ssa_reads_foldable(e: &Expr, w: VarId, c: i128) -> bool {
    match &e.kind {
        ExprKind::Const(_) => true,
        ExprKind::Var(v) if *v == w => true,
        ExprKind::Arith { op: o @ (ArithOp::Sub | ArithOp::SubW), lhs, rhs, .. } => {
            if let (ExprKind::Var(v), ExprKind::Const(k)) = (&lhs.kind, &rhs.kind) {
                if *v == w && *k == c {
                    return true; // the fold: reads the OLD w
                }
            }
            ssa_reads_foldable(lhs, w, c) && ssa_reads_foldable(rhs, w, c)
        }
        ExprKind::Arith { lhs, rhs, .. } | ExprKind::Cmp { lhs, rhs, .. } => ssa_reads_foldable(lhs, w, c) && ssa_reads_foldable(rhs, w, c),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => ssa_reads_foldable(a, w, c) && ssa_reads_foldable(b, w, c),
        ExprKind::Not(a) | ExprKind::BitNot(a) => ssa_reads_foldable(a, w, c),
        ExprKind::Call { args, .. } => args.iter().all(|a| !ssa_mentions(a, w)),
        _ => !ssa_mentions(e, w),
    }
}

fn ssa_mentions(e: &Expr, w: VarId) -> bool {
    match &e.kind {
        ExprKind::Const(_) => false,
        ExprKind::Var(v) => *v == w,
        ExprKind::Arith { lhs, rhs, .. } | ExprKind::Cmp { lhs, rhs, .. } => ssa_mentions(lhs, w) || ssa_mentions(rhs, w),
        ExprKind::And(a, b) | ExprKind::Or(a, b) => ssa_mentions(a, w) || ssa_mentions(b, w),
        ExprKind::Not(a) | ExprKind::BitNot(a) => ssa_mentions(a, w),
        ExprKind::Call { args, .. } => args.iter().any(|a| ssa_mentions(a, w)),
        _ => false,
    }
}

/// Rewrite one arm value: the fold node `w - c` becomes a plain read of `w` (the old value, taken before
/// w's own select emits); every other read of the NEW w becomes a read of the temp `vt`.
fn ssa_rw(e: &Expr, w: VarId, c: i128, vt: VarId) -> Expr {
    let k = match &e.kind {
        ExprKind::Arith { op: o @ (ArithOp::Sub | ArithOp::SubW), lhs, rhs, site } => {
            if let (ExprKind::Var(v), ExprKind::Const(k)) = (&lhs.kind, &rhs.kind) {
                if *v == w && *k == c {
                    return Expr { ty: e.ty, kind: ExprKind::Var(w) };
                }
            }
            ExprKind::Arith { op: *o, lhs: Box::new(ssa_rw(lhs, w, c, vt)), rhs: Box::new(ssa_rw(rhs, w, c, vt)), site: *site }
        }
        ExprKind::Arith { op, lhs, rhs, site } => ExprKind::Arith { op: *op, lhs: Box::new(ssa_rw(lhs, w, c, vt)), rhs: Box::new(ssa_rw(rhs, w, c, vt)), site: *site },
        ExprKind::Cmp { op, lhs, rhs } => ExprKind::Cmp { op: *op, lhs: Box::new(ssa_rw(lhs, w, c, vt)), rhs: Box::new(ssa_rw(rhs, w, c, vt)) },
        ExprKind::And(a, b) => ExprKind::And(Box::new(ssa_rw(a, w, c, vt)), Box::new(ssa_rw(b, w, c, vt))),
        ExprKind::Or(a, b) => ExprKind::Or(Box::new(ssa_rw(a, w, c, vt)), Box::new(ssa_rw(b, w, c, vt))),
        ExprKind::Not(a) => ExprKind::Not(Box::new(ssa_rw(a, w, c, vt))),
        ExprKind::BitNot(a) => ExprKind::BitNot(Box::new(ssa_rw(a, w, c, vt))),
        ExprKind::Var(v) if *v == w => ExprKind::Var(vt),
        _ => return e.clone(),
    };
    Expr { ty: e.ty, kind: k }
}

fn ssa_body(ss: &mut [Stmt], vars: &mut Vec<Var>, ctr: &mut u32) -> bool {
    let mut changed = false;
    let mut i = 0;
    while i + 1 < ss.len() {
        let Some((w, c, op)) = ssa_step(&ss[i]) else { i += 1; continue };
        let (stmt_i, if_s) = ss.split_at_mut(i + 1);
        let Stmt::If { cond, then, els } = &mut if_s[0] else { i += 1; continue };
        // the if must compare w against a constant (after the rewrite: against vt)
        let Expr { ty: Ty::Bool, kind: ExprKind::Cmp { lhs, .. } } = cond else { i += 1; continue };
        if !matches!(&lhs.kind, ExprKind::Var(g) if *g == w) { i += 1; continue; }
        let ok = |b: &Vec<Stmt>| b.iter().all(|s| matches!(s, Stmt::Assign { .. }));
        if !ok(then) || !ok(els) { i += 1; continue; }
        let wt = then.iter().any(|s| matches!(s, Stmt::Assign { var, .. } if *var == w));
        let we = els.iter().any(|s| matches!(s, Stmt::Assign { var, .. } if *var == w));
        if wt == we { i += 1; continue; } // exactly one branch defines w
        let f_then = then.iter().all(|s| if let Stmt::Assign { value, .. } = s { ssa_reads_foldable(value, w, c) } else { false });
        let f_els = els.iter().all(|s| if let Stmt::Assign { value, .. } = s { ssa_reads_foldable(value, w, c) } else { false });
        if !f_then || !f_els { i += 1; continue; }
        if vars.len() + 1 > VarId::MAX as usize { i += 1; continue; }
        let vt = vars.len() as VarId;
        vars.push(Var { name: format!("__t27b_ssa{}", ctr), ty: Ty::U64 });
        *ctr += 1;
        // step becomes vt = w + c (same op: a checked add keeps its trap site)
        if let Stmt::Assign { var, .. } = &mut stmt_i[i] { *var = vt; }
        // the if now compares vt
        if let ExprKind::Cmp { lhs, .. } = &mut cond.kind {
            if let ExprKind::Var(g) = &mut lhs.kind { *g = vt; }
        }
        // rewrite arms; the branch that never defined w gains `w = vt`, so w is defined on both paths
        for b in [&mut *then, &mut *els] {
            let defines_w = b.iter().any(|s| matches!(s, Stmt::Assign { var, .. } if *var == w));
            for s in b.iter_mut() {
                if let Stmt::Assign { value, .. } = s { *value = ssa_rw(value, w, c, vt); }
            }
            if !defines_w {
                b.push(Stmt::Assign { var: w, value: Expr { ty: Ty::U64, kind: ExprKind::Var(vt) } });
            }
        }
        changed = true;
        i += 2;
    }
    for s in ss.iter_mut() {
        if let Stmt::While { body, step, .. } = s {
            changed |= ssa_body(body, vars, ctr);
            changed |= ssa_body(step, vars, ctr);
        }
        if let Stmt::If { then, els, .. } = s {
            changed |= ssa_body(then, vars, ctr);
            changed |= ssa_body(els, vars, ctr);
        }
    }
    changed
}

/// Compile every function of `prog` (tests too when `with_tests`).
pub fn compile(prog: &Program, style: TrapStyle, with_tests: bool) -> Result<Vec<FuncCode>, CodegenError> {
    let mut out = Vec::with_capacity(prog.funcs.len());
    for (i, f) in prog.funcs.iter().enumerate() {
        if (f.is_test && !with_tests) || (f.name.starts_with('@') && style != TrapStyle::Jit) { // an import (#8946) has no code in an object
            continue;
        }
        out.push(compile_func(prog, i as FuncId, style)?);
    }
    Ok(out)
}
pub fn compile_func(prog: &Program, id: FuncId, style: TrapStyle) -> Result<FuncCode, CodegenError> {
    let mut fown = prog.funcs[id as usize].clone();
    ssa_local_inc(&mut fown); // #14012: the INC-IF fold, before homes are planned
    let f = &fown;
    let mut g = Gen {
        prog,
        f,
        style,
        code: Vec::with_capacity(64),
        labels: Vec::new(),
        fixes: Vec::new(),
        calls: Vec::new(),
        trap_jumps: Vec::new(),
        homes: vec![Home::None; f.vars.len()],
        depth: 0,
        temp_base: 0,
        max_slot: 0,
        loops: Vec::new(),
        stubs: Vec::new(),
        stub_by_site: HashMap::new(),
        brk_by_kind: HashMap::new(),
        ret_label: 0,
        ret_jumps: Vec::new(),
        used_callee: Vec::new(),
        nvar_slots: 0,
        has_call: false,
        error: None,
        agg_off: Vec::with_capacity(f.slots.len()),
        agg_bytes: 0,
        uses_lr: false,
        stack_params: false,
        data_refs: Vec::new(),
        hoist: Vec::new(),
    };
    let mut top = 0u32;
    for sl in &f.slots {
        let a = sl.align.clamp(1, ip::ALIGN);
        let off = (top + a - 1) / a * a;
        g.agg_off.push(off);
        top = off + sl.size;
    }
    g.agg_bytes = (top + 15) & !15;
    if g.agg_bytes > MAX_AGG_BYTES {
        return Err(CodegenError {
            func: f.name.clone(),
            line: f.line,
            construct: "FnDecl(frame size)",
            detail: format!(
                "{} bytes of local aggregates; at most {} per frame",
                g.agg_bytes, MAX_AGG_BYTES
            ),
        });
    }
    g.ret_label = g.new_label();
    g.assign_homes();
    // Apply middle-end optimization passes (STATUS from middle_end.t27)
    let opt_f = optimize_func(f);
    g.stmts(&opt_f.body);
    if f.ret.is_some() && may_fall_through(&f.body) {
        // Falling off the end of a non-void fn.
        let l = g.stub_site(f.noreturn_site);
        g.jump(l);
    }
    let code = g.finish(id);
    if let Some(e) = g.error.take() {
        return Err(CodegenError {
            func: f.name.clone(),
            line: f.line,
            construct: if e.starts_with(GLOBAL_IN_OBJECT) {
                "VarDecl(module, object file)"
            } else if e.starts_with(ip::REFUSED) {
                ip::REFUSED
            } else {
                "FnDecl(frame or branch range)"
            },
            detail: e,
        });
    }
    Ok(code)
}
impl<'a> Gen<'a> {
    // ----------------------------------------------------------- emission
    fn emit(&mut self, w: u32) {
        self.code.push(w);
    }

    /// A select-shaped callee (inline.t27 `select_shape_ok`): each argument once, then cmp + cset/csel, no `bl`.
    fn try_inline(&mut self, func: FuncId, args: &[Expr], dst: Option<Reg>) -> Option<V> {
        let f = &self.prog.funcs[func as usize];
        let [Stmt::If { cond, then, els }, Stmt::Return(Some(Expr { kind: ExprKind::Const(b), .. }))] = f.body.as_slice() else { return None };
        let ([Stmt::Return(Some(Expr { kind: ExprKind::Const(a), .. }))], true, ExprKind::Cmp { op, lhs, rhs }) = (then.as_slice(), els.is_empty(), &cond.kind) else { return None };
        let k = |e: &Expr| match e.kind { ExprKind::Var(i) => (inline_decision::SK_PARAM, i as u64), ExprKind::Const(c) => (inline_decision::SK_IMM, c as u64), _ => (inline_decision::SK_OTHER, 0) };
        let (l, r, w64) = (k(lhs), k(rhs), |t: Option<Ty>| matches!(t, Some(Ty::I64 | Ty::U64)));
        let cf = inline_decision::CalleeFacts {
            is_test: f.is_test,
            is_invariant: f.is_invariant,
            ret_is_none: f.ret.is_none(),
            body_stmts: f.body.len() as u32,
            has_nested_call: f.body.iter().any(|s| matches!(s, Stmt::Eval(e) if matches!(e.kind, ExprKind::Call { .. }))),
            has_store: f.body.iter().any(|s| matches!(s, Stmt::Store { .. })),
            has_copy: f.body.iter().any(|s| matches!(s, Stmt::Copy { .. })),
            has_assert: f.body.iter().any(|s| matches!(s, Stmt::Assert { .. } | Stmt::AssertEq { .. })),
        };
        let sf = inline_decision::CallSiteFacts {
            hot_loop: self.loops.last().is_some(),
            constant_args: args.iter().all(|a| matches!(a.kind, ExprKind::Const(_))),
            call_depth: self.loops.len() as u8,
            caller_size: self.code.len() as u32,
            result_used: true,
        };
        if !(inline_decision::should_inline_call(cf, sf) && inline_decision::select_shape_ok(true, l.0, l.1, r.0, r.1, f.nparams as u32, f.vars[..f.nparams].iter().all(|v| w64(Some(v.ty))), w64(f.ret), w64(Some(lhs.ty)))) { pass_event("inline_verdict_fn", false, "should_inline_call or select_shape_ok false"); return None; }
        pass_event("inline_verdict_fn", true, "select-shaped callee inlined");
        let vals: Vec<V> = args.iter().map(|x| self.eval(x)).collect();
        let (mut x, mut y, mut op2) = (if l.0 == inline_decision::SK_PARAM { vals[l.1 as usize] } else { V::Const(l.1 as i128) }, if r.0 == inline_decision::SK_PARAM { vals[r.1 as usize] } else { V::Const(r.1 as i128) }, *op);
        if matches!(x, V::Const(_)) && !matches!(y, V::Const(_)) { (x, y, op2) = (y, x, op2.swap()); }
        let rx = self.use_nz(x, X16, lhs.ty); // not ZR: reg 31 in cmp_imm is SP
        match y { V::Const(c) if (0..4096).contains(&c) => self.emit(a64::cmp_imm(true, rx, c as u32)), _ => { let ry = self.use_(y, X17, lhs.ty); self.emit(a64::cmp(true, rx, ry)) } }
        for v in vals.into_iter().rev() { self.release(v); }
        let (c, (d, t)) = (cond_for(op2, lhs.ty), self.dest(dst));
        match inline_decision::select_form(*a as u64, *b as u64) {
            inline_decision::SF_CSET => self.emit(a64::cset(true, d, c)),
            inline_decision::SF_CSET_INV => self.emit(a64::cset(true, d, Cond::from_bits(a64::invert_bits(c as u32)))),
            _ => { let (p, q) = (self.use_(V::Const(*a), X16, Ty::U64), self.use_(V::Const(*b), X17, Ty::U64)); self.emit(a64::csel(true, d, p, q, c)) }
        }
        Some(self.done(d, t))
    }
    fn new_label(&mut self) -> Label {
        self.labels.push(None);
        self.labels.len() - 1
    }
    fn bind(&mut self, l: Label) {
        self.labels[l] = Some(self.code.len());
    }
    fn jump(&mut self, l: Label) {
        self.fixes.push((self.code.len(), l));
        self.emit(a64::b(0));
    }
    fn bcond(&mut self, c: Cond, l: Label) {
        // A compare against zero and the branch that follows it are one word: a64.t27's `zero_test`.
        let z = if let Some(&p) = self.code.last() { a64::zero_test(p, c as u32) } else { 0 };
        if z != 0 { let n = self.code.len(); self.code.pop(); for x in self.labels.iter_mut() { if *x == Some(n) { *x = Some(n - 1); } } }
        self.fixes.push((self.code.len(), l));
        self.emit(if z != 0 { z } else { a64::b_cond(c, 0) });
    }
    fn cbz(&mut self, sf: bool, r: Reg, nz: bool, l: Label) {
        self.fixes.push((self.code.len(), l));
        self.emit(if nz { a64::cbnz(sf, r, 0) } else { a64::cbz(sf, r, 0) });
    }
    fn mov_imm(&mut self, sf: bool, rd: Reg, v: u64) {
        let mut buf = Vec::with_capacity(4);
        a64::mov_imm(sf, rd, v, &mut buf);
        self.code.extend_from_slice(&buf);
    }
    fn fail(&mut self, msg: String) {
        if self.error.is_none() {
            self.error = Some(msg);
        }
    }
    // ------------------------------------------------------- trap stubs
    fn stub_site(&mut self, site: SiteId) -> Label {
        if !trap_plan::stub_records_site(self.style == TrapStyle::Jit) {
            return self.stub_brk(self.prog.sites[site as usize].kind);
        }
        if let Some(&l) = self.stub_by_site.get(&site) {
            return l;
        }
        let l = self.new_label();
        self.stubs.push((l, Stub::Site(site)));
        self.stub_by_site.insert(site, l);
        l
    }
    fn stub_brk(&mut self, kind: TrapKind) -> Label {
        let k = kind as u32;
        if let Some(&l) = self.brk_by_kind.get(&k) {
            return l;
        }
        let l = self.new_label();
        self.stubs.push((l, Stub::Brk(kind)));
        self.brk_by_kind.insert(k, l);
        l
    }
    // --------------------------------------------------- homes and frame
    fn assign_homes(&mut self) {
        let f = self.f;
        // w counts reads, wr writes; a variable that is never read gets no
        // home at all (its assignments are evaluated for effect only).
        let mut w = vec![0u64; f.vars.len()];
        let mut wr = vec![0u64; f.vars.len()];
        let mut has_call = false;
        weigh_stmts(&f.body, 0, &mut w, &mut wr, &mut has_call);
        for (r, x) in w.iter_mut().zip(&wr) {
            if *r > 0 {
                *r += x;
            }
        }
        self.has_call = has_call;
        let regs = Program::arg_regs(f);
        self.stack_params = Program::stack_args(&regs).1 > 0;
        let mut order: Vec<usize> = (0..f.vars.len()).collect();
        order.sort_by(|&a, &b| w[b].cmp(&w[a]).then(a.cmp(&b)));
        let mut slots = 0u32;
        for &v in order.iter().filter(|&&v| f.vars[v].ty == Ty::I128) { // i128_plan.t27: 16 frame bytes, laid out first (16-aligned)
            if w[v] > 0 { (self.homes[v], w[v], slots) = (Home::Slot(8 * slots), 0, slots + ip::HOME_WORDS); }
        }
        // The home pools are home_plan.t27's: a leaf's free argument registers
        // (nint..8) first, then the callee-saved registers, then the slots.
        let nint = if has_call { 8 } else { regs.iter().zip(&f.vars).filter(|(r, _)| !r.0).map(|(r, v)| ip::arg_next(r.1 as u32, v.ty == Ty::I128)).max().unwrap_or(0) };
        let mut taken_caller = 0u32;
        let mut taken_callee = 0usize;
        for (p, &(fp, k)) in regs.iter().enumerate() {
            if home_plan::param_keeps_arg_reg(fp, k as u64, f.vars[p].ty == Ty::I128) {
                self.homes[p] = Home::Reg(k as Reg); // a pair parameter is homed in the frame
            }
        }
        for &v in &order {
            if w[v] == 0 || (!has_call && v < f.nparams && !regs[v].0 && regs[v].1 < 8) {
                continue; // never read, or already homed in its argument register
            }
            let home = home_plan::next_home(
                !has_call && home_plan::caller_pool_has(nint as u64, taken_caller as u64),
                home_plan::callee_pool_has(frame_layout::HOME_COUNT as u64, taken_callee as u64),
                slots as u64,
            );
            match home >> 32 {
                home_plan::HOME_CALLER => { self.homes[v] = Home::Reg((nint + taken_caller) as Reg); taken_caller += 1; }
                home_plan::HOME_CALLEE => { let r = frame_layout::home_reg(taken_callee as u32) as Reg; taken_callee += 1; self.used_callee.push(r); self.homes[v] = Home::Reg(r); }
                _ => { self.homes[v] = Home::Slot(8 * (home & 0xFFFFFFFF) as u32); slots += 1; }
            }
        }
        self.nvar_slots = slots;
        if !frame_layout::slot_ok(8 * slots) {
            self.fail(format!("more than {} variables spill to the frame", MAX_SLOT_BYTES / 8));
        }
        let mut lim = Vec::new(); // middle_end.t27 licm_hoist_const: the pools are the homes', after the homes
        loop_limits(&f.body, &mut lim);
        let framed = frame_layout::needs_frame(frame_layout::FrameFacts { has_call, saves_callee: taken_callee > 0, has_var_slots: slots > 0, has_temp_slots: false, has_agg: self.agg_bytes > 0, uses_lr: false, has_stack_params: self.stack_params });
        for (c, sf) in lim {
            if a64::canon(c as u64, sf) == 0 { continue; } // ZR is free; a hoisted 0 wastes a bound slot (#14012)
            let (v, mut words) = (a64::canon(c as u64, sf), Vec::new());
            a64::mov_imm(sf, X16, v, &mut words);
            if self.hoist.iter().any(|h| (h.0, h.1) == (v, sf)) { continue; }
            match me::licm_loop_imm(words.len() as u32, !has_call && home_plan::caller_pool_has(nint as u64, taken_caller as u64), home_plan::callee_pool_has(frame_layout::HOME_COUNT as u64, taken_callee as u64), framed, self.hoist.len() as u32, true) { // #14012: lim consts live in loop bodies, rebuilt per iteration
                me::LICM_CALLER => { pass_event("licm_body_const", true, "loop const hoisted to caller-saved reg"); self.hoist.push((v, sf, (nint + taken_caller) as Reg)); taken_caller += 1; }
                me::LICM_CALLEE => { pass_event("licm_body_const", true, "loop const hoisted to callee-saved reg"); let r = frame_layout::home_reg(taken_callee as u32) as Reg; taken_callee += 1; self.used_callee.push(r); self.hoist.push((v, sf, r)); }
                _ => pass_event("licm_body_const", false, "LICM_NONE (needs >= 1 insn in loop, no free reg, or bound)"),
            }
        }
        self.temp_base = frame_layout::temp_base_of(slots, self.used_callee.len() as u32);
    }
    fn slot_of_temp(&mut self, i: usize) -> u32 {
        if i + 1 > self.max_slot {
            self.max_slot = i + 1;
        }
        let off = frame_layout::slot_of_temp(self.temp_base, i as u32);
        if !frame_layout::slot_ok(off) {
            self.fail(format!("frame larger than {} bytes", MAX_SLOT_BYTES));
            return 0;
        }
        off
    }
    fn ldr_slot(&mut self, rt: Reg, off: u32) {
        self.emit(a64::ldr_x(rt, SP, off));
    }
    fn str_slot(&mut self, rt: Reg, off: u32) {
        self.emit(a64::str_x(rt, SP, off));
    }
    /// Assemble prologue + body + epilogue + stubs, and resolve local branches.
    fn finish(&mut self, id: FuncId) -> FuncCode {
        let f = self.f;
        // frame_layout.t27: a frame iff one of its facts holds; else `b ret` becomes `ret`.
        let frame = frame_layout::needs_frame(frame_layout::FrameFacts {
            has_call: self.has_call,
            saves_callee: !self.used_callee.is_empty(),
            has_var_slots: self.nvar_slots > 0,
            has_temp_slots: self.max_slot > 0,
            has_agg: self.agg_bytes > 0,
            uses_lr: self.uses_lr,
            has_stack_params: self.stack_params,
        });
        // Drop a trailing `b ret` that would jump to the very next word.
        if let Some(&last) = self.ret_jumps.last() {
            if last + 1 == self.code.len() {
                let old_len = self.code.len();
                self.code.pop();
                self.ret_jumps.pop();
                self.fixes.retain(|&(p, _)| p != last);
                for l in self.labels.iter_mut() {
                    if *l == Some(old_len) {
                        *l = Some(old_len - 1);
                    }
                }
            }
        }
        // Epilogue.
        self.bind(self.ret_label);
        let ncallee = self.used_callee.len();
        let sizes = frame_layout::frame_bytes_of(self.nvar_slots, ncallee as u32, self.max_slot as u32, self.agg_bytes);
        let frame_bytes = sizes.frame_bytes as usize;
        if frame {
            let (base, mut k) = (8 * self.nvar_slots, 0); // the callee-saved registers back: a64.t27's `save_word`
            while k < ncallee { let u = &self.used_callee; let w = a64::save_word(true, ncallee, base, k, u[k], u[(k + 1) % ncallee]); self.emit(w); k = a64::save_next(ncallee, base, k); }
            self.emit(a64::mov_sp(SP, 29));
            self.emit(a64::ldp_x_post(29, 30, SP, 16));
            self.emit(a64::ret());
        } else {
            // Frameless: every `b ret` becomes `ret` itself.
            let jumps = std::mem::take(&mut self.ret_jumps);
            for p in jumps {
                self.code[p] = a64::ret();
                self.fixes.retain(|&(q, _)| q != p);
            }
            self.emit(a64::ret());
        }
        // Trap stubs.
        let stubs = std::mem::take(&mut self.stubs);
        for (l, stub) in stubs {
            self.bind(l);
            let site = match stub {
                Stub::Site(site) => site,
                Stub::AssertEq(site, ra, rb) => {
                    for (i, src) in [rb, ra, X8].into_iter().enumerate() {
                        self.emit(a64::mov(true, trap_plan::assert_eq_dst(i as u64) as Reg, src));
                    }
                    site
                }
                Stub::Brk(kind) => { self.emit(a64::brk(kind as u32)); continue; }
            };
            self.mov_imm(false, 1, site as u64);
            self.trap_jumps.push(self.code.len());
            self.emit(a64::b(0));
        }
        // Resolve local branches.
        let fixes = std::mem::take(&mut self.fixes);
        for (pos, l) in fixes {
            let target = match self.labels[l] {
                Some(t) => t,
                None => {
                    self.fail("internal: unbound label".into());
                    continue;
                }
            };
            let off = target as i64 - pos as i64;
            let w = self.code[pos];
            if w & 0x7C00_0000 == 0x1400_0000 {
                if !trap_plan::branch_reaches(off) {
                    self.fail("branch out of range".into());
                }
                self.code[pos] = a64::b(off as i32);
            } else {
                if !(-(1 << 18)..(1 << 18)).contains(&off) {
                    self.fail("conditional branch out of range (function too large)".into());
                }
                self.code[pos] = (w & !(0x7ffff << 5)) | ((off as u32 & 0x7ffff) << 5);
            }
        }
        // Prologue.
        let mut pro: Vec<u32> = Vec::new();
        if frame {
            pro.push(a64::stp_x_pre(29, 30, SP, -16));
            pro.push(a64::mov_sp(29, SP));
            if frame_bytes > MAX_UNPROBED_FRAME {
                // Stack probing, frame_layout.t27 (#7367): touch each new page top down.
                let whole = frame_layout::probe_pages(frame_bytes as u32) as usize * PROBE_STEP;
                let rest = frame_layout::probe_rest(frame_bytes as u32) as usize;
                a64::mov_imm(true, X16, whole as u64, &mut pro);
                pro.push(a64::addsub_imm(true, true, false, SP, SP, (PROBE_STEP >> 12) as u32, true));
                pro.push(a64::str_x(ZR, SP, 0));
                pro.push(a64::addsub_imm(true, true, true, X16, X16, (PROBE_STEP >> 12) as u32, true));
                pro.push(a64::b_cond(Cond::Ne, -3));
                if rest > 0 {
                    pro.push(a64::sub_imm(true, SP, SP, rest as u32));
                    pro.push(a64::str_x(ZR, SP, 0));
                }
            } else if frame_bytes > 0 {
                for i in 0..a64::sub_const_len(frame_bytes as u64) {
                    pro.push(a64::sub_const_at(SP, SP, frame_bytes as u64, i));
                }
            }
            let (base, mut k) = (8 * self.nvar_slots, 0); // the callee-saved registers the fn uses: a64.t27's `save_word`
            while k < ncallee { let u = &self.used_callee; pro.push(a64::save_word(false, ncallee, base, k, u[k], u[(k + 1) % ncallee])); k = a64::save_next(ncallee, base, k); }
        }
        // Parameters: normalise narrow ones and move them to their homes.
        let regs = Program::arg_regs(f);
        let (stack, _) = Program::stack_args(&regs);
        for p in 0..f.nparams {
            let ty = f.vars[p].ty;
            let (fp, k) = regs[p];
            if ty == Ty::I128 { // a pair parameter: one stp of x(k), x(k + 1) to its home (i128_plan.t27)
                match (self.homes[p], stack[p]) { (Home::Slot(off), None) if ip::pair_imm(off) => pro.push(ip::pair_word(false, k as Reg, k as Reg + 1, SP, off)), (Home::None, None) => {}, _ => self.fail(format!("{}: a pair parameter on the stack, or homed past stp's reach", ip::REFUSED)) }
                continue;
            }
            if let Some(s) = stack[p] {
                // A stack parameter: one full word above the saved x29/x30
                // (an F64 is its bit pattern, homed in an x register too).
                let at = 16 + 8 * s;
                match self.homes[p] {
                    Home::None => {}
                    Home::Reg(h) => {
                        pro.push(a64::ldr_x(h, FP, at));
                        if let Some(w) = narrow_word(false, h, h, ty).filter(|_| !fp) {
                            pro.push(w);
                        }
                    }
                    Home::Slot(off) => {
                        pro.push(a64::ldr_x(X16, FP, at));
                        if let Some(w) = narrow_word(false, X16, X16, ty).filter(|_| !fp) {
                            pro.push(w);
                        }
                        pro.push(a64::str_x(X16, SP, off));
                    }
                }
                continue;
            }
            if fp {
                // AAPCS64: the k-th float argument is in d_k (an F32 in s_k).
                match self.homes[p] {
                    Home::None => {}
                    Home::Reg(h) => pro.push(fp_out(ty, h, k as Reg)),
                    Home::Slot(off) if ty == Ty::F32 => {
                        pro.push(a64::fmov_w_s(X16, k as Reg));
                        pro.push(a64::str_x(X16, SP, off));
                    }
                    Home::Slot(off) => pro.push(a64::str_d(k as Reg, SP, off)),
                }
                continue;
            }
            let src = k as Reg;
            match self.homes[p] {
                Home::None => {}
                Home::Reg(h) => {
                    if let Some(w) = narrow_word(false, h, src, ty) {
                        pro.push(w);
                    } else if h != src {
                        pro.push(a64::mov(true, h, src));
                    }
                }
                Home::Slot(off) => {
                    if let Some(w) = narrow_word(false, src, src, ty) {
                        pro.push(w);
                    }
                    pro.push(a64::str_x(src, SP, off));
                }
            }
        }
        for &(v, sf, r) in &self.hoist { a64::mov_imm(sf, r, v, &mut pro); } // LICM_CONST: once per call
        let shift = pro.len();
        let mut code = pro;
        code.extend_from_slice(&self.code);
        FuncCode {
            func: id,
            code,
            calls: self.calls.iter().map(|&(p, c)| (p + shift, c)).collect(),
            trap_jumps: self.trap_jumps.iter().map(|&p| p + shift).collect(),
            data_refs: self.data_refs.iter().map(|&(p, k)| (p + shift, k)).collect(),
        }
    }
    // ------------------------------------------------------- temp stack
    fn alloc(&mut self) -> usize {
        self.depth += 1;
        self.depth - 1
    }
    fn release(&mut self, v: V) {
        if let V::Temp(i) = v {
            debug_assert_eq!(i + 1, self.depth, "temp stack is LIFO");
            self.depth -= 1;
        }
    }

    /// The register holding `v`; spilled temps and constants go to `scratch`.
    /// A zero constant is the zero register.
    fn use_(&mut self, v: V, scratch: Reg, ty: Ty) -> Reg {
        if ty == Ty::I128 { self.fail(format!("{}: only literals, calls, variables and comparisons of one are lowered yet", ip::REFUSED)); }
        match v {
            V::Reg(r) => r,
            V::Temp(i) if i < TEMP_REGS => 9 + i as Reg,
            V::Temp(i) => { let off = self.slot_of_temp(i); self.ldr_slot(scratch, off); scratch }
            V::Const(0) => ZR,
            V::Const(c) => {
                let can = a64::canon(c as u64, ty.is64());
                if let Some(r) = self.hoist.iter().find(|h| h.0 == can && h.1 == ty.is64()).map(|h| h.2) { return r; }
                self.mov_imm(ty.is64(), scratch, can);
                scratch
            }
        }
    }

    /// Like `use_` but never the zero register (for forms where 31 is SP).
    fn use_nz(&mut self, v: V, scratch: Reg, ty: Ty) -> Reg {
        if v == V::Const(0) {
            self.emit(a64::movz(true, scratch, 0, 0));
            return scratch;
        }
        self.use_(v, scratch, ty)
    }

    /// Destination register: the requested one, or a new temp.
    fn dest(&mut self, dst: Option<Reg>) -> (Reg, Option<usize>) {
        match dst {
            Some(r) => (r, None),
            None => {
                let i = self.alloc();
                if i < TEMP_REGS {
                    (9 + i as Reg, Some(i))
                } else {
                    (X16, Some(i))
                }
            }
        }
    }

    fn done(&mut self, d: Reg, t: Option<usize>) -> V {
        match t {
            None => V::Reg(d),
            Some(i) => {
                if i >= TEMP_REGS {
                    let off = self.slot_of_temp(i);
                    self.str_slot(X16, off);
                }
                V::Temp(i)
            }
        }
    }

    // ------------------------------------------------------- statements

    fn stmts(&mut self, ss: &[Stmt]) {
        for s in ss {
            self.stmt(s);
            debug_assert_eq!(self.depth, 0);
        }
    }

    fn stmt(&mut self, s: &Stmt) {
        match s {
            Stmt::Assign { var, value } => match self.homes[*var as usize] {
                Home::Reg(h) => self.eval_into(value, h),
                Home::Slot(off) if value.ty == Ty::I128 => self.pair_each(value, |g, k, r| g.str_slot(r, off + ip::HI_OFF * k)),
                Home::Slot(off) => {
                    let v = self.eval(value);
                    let r = self.use_(v, X16, value.ty);
                    self.str_slot(r, off);
                    self.release(v);
                }
                Home::None => {
                    let v = self.eval(value);
                    self.release(v);
                }
            },
            Stmt::If { cond, then, els } if { let ic = self.ifconv(cond, then, els); pass_event("ifconv", ic, if ic { "if converted to csel" } else { "shape mismatch (var/const/reg/srcs guard)" }); ic } => {}
            Stmt::If { cond, then, els } => {
                let l_else = self.new_label();
                self.branch(cond, l_else, false);
                self.stmts(then);
                if els.is_empty() {
                    self.bind(l_else);
                } else {
                    let l_end = self.new_label();
                    if !ends_in_jump(then) {
                        self.jump(l_end);
                    }
                    self.bind(l_else);
                    self.stmts(els);
                    self.bind(l_end);
                }
            }
            Stmt::While { cond, body, step } => {
                let l_body = self.new_label();
                let l_step = self.new_label();
                let l_cond = self.new_label();
                let l_end = self.new_label();
                self.jump(l_cond);
                self.bind(l_body);
                self.loops.push((l_step, l_end));
                self.stmts(body);
                self.bind(l_step);
                self.stmts(step);
                self.loops.pop();
                self.bind(l_cond);
                self.branch(cond, l_body, true);
                self.bind(l_end);
            }
            Stmt::Break => {
                let (_, l_end) = *self.loops.last().expect("break outside a loop is rejected by lowering");
                self.jump(l_end);
            }
            Stmt::Continue => {
                let (l_step, _) = *self.loops.last().expect("continue outside a loop is rejected by lowering");
                self.jump(l_step);
            }
            Stmt::Return(e) => {
                if let Some(e) = e.as_ref().filter(|e| e.ty == Ty::I128) {
                    self.pair_each(e, |g, k, r| g.emit(a64::mov(true, [ip::RET_LO, ip::RET_HI][k as usize], r)));
                } else if let Some(e) = e {
                    self.eval_into(e, X0);
                    if e.ty.is_float() {
                        // AAPCS64 returns an F64 in d0, an F32 in s0.
                        self.emit(fp_in(e.ty, 0, X0));
                    }
                }
                self.ret_jumps.push(self.code.len());
                let l = self.ret_label;
                self.jump(l);
            }
            Stmt::Eval(e) => {
                if let ExprKind::Call { func, args } = &e.kind {
                    self.call(*func, args, None, false);
                } else {
                    let v = self.eval(e);
                    self.release(v);
                }
            }
            Stmt::Assert { cond, site } => {
                let l = self.stub_site(*site);
                self.branch(cond, l, false);
            }
            Stmt::AssertEq { lhs, rhs, site } => {
                let ty = lhs.ty;
                let a = self.eval(lhs);
                let b = self.eval(rhs);
                let ra = self.use_(a, X16, ty);
                let rb = self.use_(b, X17, ty);
                if ty.is_float() {
                    // IEEE equality: NaN is unequal to itself, -0.0 == 0.0.
                    self.emit(fp_in(ty, D16, ra));
                    self.emit(fp_in(ty, D17, rb));
                    self.emit(fp_op(ty, a64::fcmp(D16, D17)));
                } else {
                    self.emit(a64::cmp(ty.is64(), ra, rb));
                }
                self.release(b);
                self.release(a);
                let l = match self.style {
                    TrapStyle::Jit => {
                        let l = self.new_label();
                        self.stubs.push((l, Stub::AssertEq(*site, ra, rb)));
                        l
                    }
                    TrapStyle::Brk | TrapStyle::Elf => self.stub_brk(TrapKind::AssertEq),
                };
                self.bcond(Cond::Ne, l);
            }
            Stmt::Store { addr, off, value } if value.ty == Ty::I128 => {
                let (a, p) = (self.eval(addr), self.pair(value));
                let (r, lo, hi) = (self.use_nz(a, X16, Ty::Ptr), self.use_(p[0], X17, Ty::U64), self.use_(p[1], X8, Ty::U64));
                self.pair_mem(false, lo, hi, r, *off);
                for v in [p[1], p[0], a] { self.release(v); }
            }
            Stmt::Store { addr, off, value } => {
                let ty = value.ty;
                if let ExprKind::Slot(k) = addr.kind {
                    if let Some(disp) = self.fp_disp(k, *off) {
                        let v = self.eval(value);
                        let rv = self.use_(v, X17, ty);
                        let (size, opc) = ldst_op(ty, false);
                        self.emit(a64::ldst_unscaled(size, opc, rv, FP, disp));
                        self.release(v);
                        return;
                    }
                }
                let a = self.eval(addr);
                let v = self.eval(value);
                let ra = self.use_nz(a, X16, Ty::Ptr);
                let rv = self.use_(v, X17, ty);
                self.ldst(ty, false, rv, ra, *off);
                self.release(v);
                self.release(a);
            }
            Stmt::Copy { dst, src, size } => {
                let d = self.eval(dst);
                let s = self.eval(src);
                let rd = self.use_nz(d, X16, Ty::Ptr);
                let rs = self.use_nz(s, X17, Ty::Ptr);
                self.release(s);
                self.release(d);
                // rd is never x17 and rs never x16 (homes and temps are
                // neither), so these two moves cannot clobber each other.
                if rd != X16 {
                    self.emit(a64::mov(true, X16, rd));
                }
                if rs != X17 {
                    self.emit(a64::mov(true, X17, rs));
                }
                self.copy_x16_x17(*size);
            }
        }
    }

    // ----------------------------------------------------------- memory

    /// x29-relative displacement of `off` bytes into slot `k`, when it fits
    /// the unscaled form.
    fn fp_disp(&self, k: u32, off: u32) -> Option<i32> {
        let disp = self.agg_off[k as usize] as i64 + off as i64 - self.agg_bytes as i64;
        if (-256..256).contains(&disp) {
            Some(disp as i32)
        } else {
            None
        }
    }

    /// `d = address of slot k` (x29 minus its distance below the frame pointer).
    fn slot_addr(&mut self, d: Reg, k: u32) {
        let n = (self.agg_bytes - self.agg_off[k as usize]) as u64;
        for i in 0..a64::sub_const_len(n) {
            self.emit(a64::sub_const_at(d, FP, n, i));
        }
    }

    /// One load into, or store from, `rt` of a `ty` at `base + off`.
    fn ldst(&mut self, ty: Ty, load: bool, rt: Reg, base: Reg, off: u32) {
        let (size, opc) = ldst_op(ty, load);
        if a64::uimm_fits(size, off) {
            self.emit(a64::ldst_uimm(size, opc, rt, base, off));
        } else if off < 256 {
            self.emit(a64::ldst_unscaled(size, opc, rt, base, off as i32));
        } else {
            self.mov_imm(true, X8, off as u64);
            self.emit(a64::ldst_reg(size, opc, rt, base, X8, false));
        }
    }

    /// Copy `size` bytes from [x17] to [x16]; clobbers x8, x16, x17 (and x30
    /// for a loop).
    fn copy_x16_x17(&mut self, size: u32) {
        let mut rem = size;
        if size > 64 {
            let n8 = size & !7;
            if n8 < 4096 {
                self.emit(a64::add_imm(true, LR, X16, n8));
            } else {
                self.mov_imm(true, LR, n8 as u64);
                self.emit(a64::add(true, LR, X16, LR));
            }
            let top = self.new_label();
            self.bind(top);
            self.emit(a64::ldst_post(3, a64::LD, X8, X17, 8));
            self.emit(a64::ldst_post(3, a64::ST, X8, X16, 8));
            self.emit(a64::cmp(true, X16, LR));
            self.bcond(Cond::Ne, top);
            self.uses_lr = true;
            rem = size - n8;
        }
        let mut o = 0u32;
        for chunk in [8u32, 4, 2, 1] {
            while rem >= chunk {
                let sz = a64::size_log2(chunk);
                self.emit(a64::ldst_uimm(sz, a64::LD, X8, X17, o));
                self.emit(a64::ldst_uimm(sz, a64::ST, X8, X16, o));
                o += chunk;
                rem -= chunk;
            }
        }
    }

    // ------------------------------------------------------ expressions

    fn eval(&mut self, e: &Expr) -> V {
        match &e.kind {
            ExprKind::Const(c) => V::Const(*c),
            ExprKind::Var(v) => match self.homes[*v as usize] {
                Home::Reg(r) => V::Reg(r),
                Home::Slot(off) => {
                    let (d, t) = self.dest(None);
                    self.ldr_slot(d, off);
                    self.done(d, t)
                }
                Home::None => V::Const(0),
            },
            _ => self.compute(e, None),
        }
    }

    fn eval_into(&mut self, e: &Expr, r: Reg) {
        match &e.kind {
            ExprKind::Const(c) => { let hc = a64::canon(*c as u64, e.ty.is64()); if self.hoist.iter().any(|h| h.0 == hc && h.1 == e.ty.is64() && h.2 == r) { return; } self.mov_imm(e.ty.is64(), r, hc); } // #14012: already lives in a hoisted reg since the prologue
            ExprKind::Var(v) => match self.homes[*v as usize] {
                Home::Reg(h) => {
                    if h != r {
                        self.emit(a64::mov(true, r, h));
                    }
                }
                Home::Slot(off) => self.ldr_slot(r, off),
                Home::None => self.emit(a64::movz(true, r, 0, 0)),
            },
            _ => {
                let v = self.compute(e, Some(r));
                debug_assert_eq!(v, V::Reg(r));
            }
        }
    }

    fn compute(&mut self, e: &Expr, dst: Option<Reg>) -> V {
        let ty = e.ty;
        if ty == Ty::I128 && !matches!(e.kind, ExprKind::Call { .. }) { self.use_(V::Const(0), X16, ty); return V::Const(0); } // a pair goes by `pair`
        match &e.kind {
            ExprKind::Const(_) | ExprKind::Var(_) => {
                let v = self.eval(e);
                match dst {
                    None => v,
                    Some(r) => {
                        let ra = self.use_(v, X16, ty);
                        self.release(v);
                        if ra != r {
                            self.emit(a64::mov(true, r, ra));
                        }
                        V::Reg(r)
                    }
                }
            }
            ExprKind::Arith { op, lhs, rhs, site } => self.arith(ty, *op, lhs, rhs, *site, dst),
            ExprKind::Cmp { op, lhs, rhs } => {
                let c = self.compare(*op, lhs, rhs);
                let (d, t) = self.dest(dst);
                self.emit(a64::cset(false, d, c));
                self.done(d, t)
            }
            ExprKind::And(..) | ExprKind::Or(..) => {
                let l_false = self.new_label();
                let l_end = self.new_label();
                self.branch(e, l_false, false);
                let (d, t) = self.dest(dst);
                self.emit(a64::movz(false, d, 1, 0));
                if t.map_or(false, |i| i >= TEMP_REGS) {
                    let off = self.slot_of_temp(t.unwrap());
                    self.str_slot(X16, off);
                }
                self.jump(l_end);
                self.bind(l_false);
                self.emit(a64::movz(false, d, 0, 0));
                let v = self.done(d, t);
                self.bind(l_end);
                v
            }
            ExprKind::Not(x) => {
                let v = self.eval(x);
                let ra = self.use_(v, X16, Ty::Bool);
                self.release(v);
                let (d, t) = self.dest(dst);
                self.emit(a64::logic_imm(false, LogOp::Eor, d, ra, 1).expect("1 is a bitmask immediate"));
                self.done(d, t)
            }
            ExprKind::BitNot(x) => {
                let v = self.eval(x);
                let ra = self.use_(v, X16, ty);
                self.release(v);
                let (d, t) = self.dest(dst);
                match ty {
                    Ty::U8 => self.emit(a64::logic_imm(false, LogOp::Eor, d, ra, 0xff).unwrap()),
                    Ty::U16 => self.emit(a64::logic_imm(false, LogOp::Eor, d, ra, 0xffff).unwrap()),
                    // Low-bit masks are bitmask immediates for every width.
                    Ty::UN(b) => self.emit(a64::logic_imm(false, LogOp::Eor, d, ra, (1u64 << b) - 1).unwrap()),
                    _ => self.emit(a64::mvn(ty.is64(), d, ra)),
                }
                self.done(d, t)
            }
            ExprKind::Call { func, args } => {
                if let Some(v) = self.try_inline(*func, args, dst) { return v; }
                self.call(*func, args, dst, true)
            }
            ExprKind::FArith { op, lhs, rhs } => {
                let a = self.eval(lhs);
                let b = self.eval(rhs);
                let ra = self.use_(a, X16, ty);
                let rb = self.use_(b, X17, ty);
                self.emit(fp_in(ty, D16, ra));
                self.emit(fp_in(ty, D17, rb));
                self.emit(fp_op(
                    ty,
                    match op {
                        FOp::Add => a64::fadd(D16, D16, D17),
                        FOp::Sub => a64::fsub(D16, D16, D17),
                        FOp::Mul => a64::fmul(D16, D16, D17),
                        FOp::Div => a64::fdiv(D16, D16, D17),
                    },
                ));
                self.release(b);
                self.release(a);
                let (d, t) = self.dest(dst);
                self.emit(fp_out(ty, d, D16));
                self.done(d, t)
            }
            ExprKind::FNeg(x) => {
                let v = self.eval(x);
                let ra = self.use_(v, X16, ty);
                self.emit(fp_in(ty, D16, ra));
                self.emit(fp_op(ty, a64::fneg(D16, D16)));
                self.release(v);
                let (d, t) = self.dest(dst);
                self.emit(fp_out(ty, d, D16));
                self.done(d, t)
            }
            ExprKind::FSqrt(x) => {
                let v = self.eval(x);
                let ra = self.use_(v, X16, ty);
                self.emit(fp_in(ty, D16, ra));
                self.emit(fp_op(ty, a64::fsqrt(D16, D16)));
                self.release(v);
                let (d, t) = self.dest(dst);
                self.emit(fp_out(ty, d, D16));
                self.done(d, t)
            }
            ExprKind::FloatCast(x) => {
                // F32 -> F64 is exact; F64 -> F32 rounds to nearest, ties to
                // even (FPCR.RMode is RN), an overflow giving an infinity.
                let from = x.ty;
                let v = self.eval(x);
                let ra = self.use_(v, X16, from);
                self.emit(fp_in(from, D16, ra));
                self.emit(if ty == Ty::F32 { a64::fcvt_s_d(D16, D16) } else { a64::fcvt_d_s(D16, D16) });
                self.release(v);
                let (d, t) = self.dest(dst);
                self.emit(fp_out(ty, d, D16));
                self.done(d, t)
            }
            ExprKind::IntToFloat(x) => {
                // A narrow integer is canonical in its W register (sign- or
                // zero-extended to 32 bits), so the W form converts it.
                let from = x.ty;
                let v = self.eval(x);
                let ra = self.use_(v, X16, from);
                // An F32 result converts straight from the integer: one
                // rounding, as Zig's @floatFromInt.
                if from.signed() {
                    self.emit(fp_op(ty, a64::scvtf(from.is64(), D16, ra)));
                } else {
                    self.emit(fp_op(ty, a64::ucvtf(from.is64(), D16, ra)));
                }
                self.release(v);
                let (d, t) = self.dest(dst);
                self.emit(fp_out(ty, d, D16));
                self.done(d, t)
            }
            ExprKind::FloatToInt { arg, site } => {
                // Traps when x <= lo (x < lo for i64, whose lower bound
                // -2^63 is itself a double) or x >= hi; both bounds are exact
                // doubles. Each trap condition (MI, LS, GE) is false after an
                // unordered FCMP (NZCV = 0011), so a NaN does not trap and
                // FCVTZ* turns it into 0 -- what Zig 0.16 Debug does. FCVTZ*
                // truncates toward zero, giving the canonical W form.
                // An F32 operand is widened to F64 first, exactly, so the
                // bounds and the truncation below are the same.
                let v = self.eval(arg);
                let ra = self.use_(v, X16, arg.ty);
                self.emit(fp_in(arg.ty, D16, ra));
                if arg.ty == Ty::F32 {
                    self.emit(a64::fcvt_d_s(D16, D16));
                }
                self.release(v);
                let l = self.stub_site(*site);
                let (lo, lo_incl) = if ty == Ty::I64 {
                    (-9223372036854775808.0f64, true)
                } else {
                    (ty.min() as f64 - 1.0, false)
                };
                let hi = (ty.max() + 1) as f64;
                self.mov_imm(true, X17, lo.to_bits());
                self.emit(a64::fmov_d_x(D17, X17));
                self.emit(a64::fcmp(D16, D17));
                let below = if lo_incl { Cond::Mi } else { Cond::Ls };
                self.bcond(below, l);
                self.mov_imm(true, X17, hi.to_bits());
                self.emit(a64::fmov_d_x(D17, X17));
                self.emit(a64::fcmp(D16, D17));
                self.bcond(Cond::Ge, l);
                let (d, t) = self.dest(dst);
                if ty.signed() {
                    self.emit(a64::fcvtzs(ty.is64(), d, D16));
                } else {
                    self.emit(a64::fcvtzu(ty.is64(), d, D16));
                }
                self.done(d, t)
            }
            ExprKind::Widen(x) => {
                let from = x.ty;
                let v = self.eval(x);
                if ty.is64() && !from.is64() {
                    let ra = self.use_(v, X16, from);
                    self.release(v);
                    let (d, t) = self.dest(dst);
                    if from.signed() {
                        self.emit(a64::sxtw(d, ra));
                    } else {
                        self.emit(a64::mov(false, d, ra));
                    }
                    self.done(d, t)
                } else {
                    match dst {
                        None => v,
                        Some(r) => {
                            let ra = self.use_(v, X16, from);
                            self.release(v);
                            if ra != r {
                                self.emit(a64::mov(true, r, ra));
                            }
                            V::Reg(r)
                        }
                    }
                }
            }
            ExprKind::Cast { arg, site } => {
                // An i128 operand: i128_plan.t27's check of its high word, then its low word cast as a u64 or an i64.
                let (from, v) = if arg.ty == Ty::I128 { let p = self.pair_arith(ip::cast_program(ty.signed(), *site != 0), arg, &Expr { ty: Ty::I128, kind: ExprKind::Const(0) }, *site); self.release(p[1]); ([Ty::U64, Ty::I64][ty.signed() as usize], p[0]) } else { (arg.ty, self.eval(arg)) };
                let wide = from.is64();
                let ra = self.use_nz(v, X16, from);
                if *site != 0 && !ty.can_widen_from(from) {
                    // The operand is canonical in a W register (32 bits or
                    // less) or an X register; it fits in `ty` when extending
                    // its low `ty.bits()` bits gives it back, and, if `ty` is
                    // signed and the operand a full-register unsigned value
                    // (or the widths match, so only the sign differs), when it
                    // is not negative read as signed.
                    let l = self.stub_site(*site);
                    let reg_bits = if wide { 64 } else { 32 };
                    if ty.is_odd() {
                        // Extract the low bits the same way in the source's
                        // register width and compare.
                        self.emit(narrow_word(wide, X8, ra, ty).expect("odd width"));
                        self.emit(a64::cmp(wide, ra, X8));
                        self.bcond(Cond::Ne, l);
                        if !from.signed() && ty.signed() && from.bits() == reg_bits {
                            self.emit(a64::cmp_imm(wide, ra, 0));
                            self.bcond(Cond::Lt, l);
                        }
                    } else if ty.bits() < reg_bits {
                        let ext = match ty {
                            Ty::U8 => Ext::Uxtb,
                            Ty::U16 => Ext::Uxth,
                            Ty::U32 => Ext::Uxtw,
                            Ty::I8 => Ext::Sxtb,
                            Ty::I16 => Ext::Sxth,
                            Ty::I32 => Ext::Sxtw,
                            _ => unreachable!("cast to {}", ty.name()),
                        };
                        self.emit(a64::cmp_ext(wide, ra, ra, ext));
                        self.bcond(Cond::Ne, l);
                        if !from.signed() && ty.signed() && from.bits() == reg_bits {
                            self.emit(a64::cmp_imm(wide, ra, 0));
                            self.bcond(Cond::Lt, l);
                        }
                    } else {
                        self.emit(a64::cmp_imm(wide, ra, 0));
                        self.bcond(Cond::Lt, l);
                    }
                }
                self.release(v);
                let (d, t) = self.dest(dst);
                if ty.is64() {
                    if wide {
                        self.emit(a64::mov(true, d, ra));
                    } else if from.signed() {
                        self.emit(a64::sxtw(d, ra));
                    } else {
                        self.emit(a64::mov(false, d, ra));
                    }
                } else if let Some(w) = narrow_word(false, d, ra, ty) {
                    self.emit(w);
                } else {
                    self.emit(a64::mov(false, d, ra));
                }
                self.done(d, t)
            }
            ExprKind::Slot(k) => {
                let (d, t) = self.dest(dst);
                self.slot_addr(d, *k);
                self.done(d, t)
            }
            ExprKind::Data(k) => {
                let (d, t) = self.dest(dst);
                self.data_refs.push((self.code.len(), *k));
                self.emit(a64::adrp(d, 0));
                self.emit(a64::add_imm(true, d, d, 0));
                self.done(d, t)
            }
            ExprKind::Global(k) => {
                // The JIT appends one more blob after `Program::data`: a
                // table of the absolute address of every global, which live
                // in writable memory outside the executable image. An ELF object
                // carries it in .data; a Mach-O object has none (no __DATA section yet).
                if self.style == TrapStyle::Brk {
                    self.fail(format!("{} (no writable data section)", GLOBAL_IN_OBJECT));
                }
                if *k >= 4096 {
                    self.fail("more than 4096 module-level vars".into());
                }
                let (d, t) = self.dest(dst);
                self.data_refs.push((self.code.len(), self.prog.data.len() as u32));
                self.emit(a64::adrp(d, 0));
                self.emit(a64::add_imm(true, d, d, 0));
                self.emit(a64::ldr_x(d, d, (*k).min(4095) * 8));
                self.done(d, t)
            }
            ExprKind::Load { addr, off } => {
                if let ExprKind::Slot(k) = addr.kind {
                    if let Some(disp) = self.fp_disp(k, *off) {
                        let (d, t) = self.dest(dst);
                        let (size, opc) = ldst_op(ty, true);
                        self.emit(a64::ldst_unscaled(size, opc, d, FP, disp));
                        return self.done(d, t);
                    }
                }
                let a = self.eval(addr);
                let ra = self.use_nz(a, X16, Ty::Ptr);
                self.release(a);
                let (d, t) = self.dest(dst);
                self.ldst(ty, true, d, ra, *off);
                self.done(d, t)
            }
            ExprKind::Offset { base, idx, scale } => {
                let b = self.eval(base);
                if let ExprKind::Const(c) = idx.kind {
                    let bytes = (c as u64).wrapping_mul(*scale as u64);
                    let rb = self.use_nz(b, X16, Ty::Ptr);
                    self.release(b);
                    let (d, t) = self.dest(dst);
                    if bytes < 4096 {
                        if bytes != 0 || d != rb {
                            self.emit(a64::add_imm(true, d, rb, bytes as u32));
                        }
                    } else {
                        self.mov_imm(true, X17, bytes);
                        self.emit(a64::add(true, d, rb, X17));
                    }
                    return self.done(d, t);
                }
                let i = self.eval(idx);
                let rb = self.use_(b, X16, Ty::Ptr);
                let ri = self.use_(i, X17, Ty::U64);
                self.release(i);
                self.release(b);
                let (d, t) = self.dest(dst);
                if scale.is_power_of_two() {
                    self.emit(a64::addsub_reg(true, false, false, d, rb, ri, Shift::Lsl, scale.trailing_zeros()));
                } else {
                    self.mov_imm(true, X8, *scale as u64);
                    self.emit(a64::madd(true, d, ri, X8, rb));
                }
                self.done(d, t)
            }
            ExprKind::Bounds { idx, len, site } => {
                let a = self.eval(idx);
                let b = self.eval(len);
                let ra = self.use_(a, X16, Ty::U64);
                match b {
                    V::Const(c) if (0..4096).contains(&c) && ra != ZR => self.emit(a64::cmp_imm(true, ra, c as u32)),
                    _ => {
                        let rb = self.use_(b, X17, Ty::U64);
                        self.emit(a64::cmp(true, ra, rb));
                    }
                }
                let l = self.stub_site(*site);
                self.bcond(Cond::Hs, l);
                self.release(b);
                self.release(a);
                let (d, t) = self.dest(dst);
                if d != ra {
                    self.emit(a64::mov(true, d, ra));
                }
                self.done(d, t)
            }
            ExprKind::Seq { stmts, value } => {
                // Store, Copy and Eval only use x8/x16/x17/x30 as scratch and
                // allocate temps above the live ones; a call saves those.
                for s in stmts {
                    self.stmt(s);
                }
                match dst {
                    Some(r) => {
                        self.eval_into(value, r);
                        V::Reg(r)
                    }
                    None => self.eval(value),
                }
            }
            ExprKind::Select { cond, then, els } => {
                // Like And/Or: the destination is taken after the condition,
                // and each arm is evaluated aside (its temps sit above the
                // destination), then moved in; a spilled destination (x16)
                // is stored on both paths.
                let l_else = self.new_label();
                let l_end = self.new_label();
                self.branch(cond, l_else, false);
                let (d, t) = self.dest(dst);
                let spilled = t.map_or(false, |i| i >= TEMP_REGS);
                self.select_arm(then, d, ty);
                if spilled {
                    let off = self.slot_of_temp(t.unwrap());
                    self.str_slot(X16, off);
                }
                self.jump(l_end);
                self.bind(l_else);
                self.select_arm(els, d, ty);
                let v = self.done(d, t);
                self.bind(l_end);
                v
            }
        }
    }

    fn ifconv(&mut self, cond: &Expr, then: &[Stmt], els: &[Stmt]) -> bool {
        let ExprKind::Cmp { op, lhs, rhs } = &cond.kind else { return false };
        let (ExprKind::Var(g), ExprKind::Const(c)) = (&lhs.kind, &rhs.kind) else { return false };
        if lhs.ty != Ty::U64 || !(0..4096).contains(c) || !matches!(self.homes[*g as usize], Home::Reg(_)) { return false; }
        fn asg(ss: &[Stmt]) -> Option<Vec<(VarId, &Expr)>> { ss.iter().map(|s| if let Stmt::Assign { var, value } = s { Some((*var, value)) } else { None }).collect() }
        let (Some(t), Some(e)) = (asg(then), asg(els)) else { return false };
        let mut vars: Vec<VarId> = t.iter().chain(&e).map(|a| a.0).collect();
        vars.sort(); vars.dedup();
        if vars.len() > 2 || [&t, &e].iter().any(|a| a.iter().enumerate().any(|(i, x)| a[..i].iter().any(|y| y.0 == x.0))) { return false; }
        let (mut regs, mut srcs, mut sel_reads) = (vec![], vec![], vec![]); for vi in 0..vars.len() { let v = vars[vi]; // #14012: vi tracks the reader for ordered emission
            let Home::Reg(h) = self.homes[v as usize] else { return false };
            let mut side = [(0, 0, h); 2];
            for (n, a) in [&t, &e].iter().enumerate() {
                let p = a.iter().position(|x| x.0 == v);
                let own: Vec<VarId> = a[..p.unwrap_or(0)].iter().map(|x| x.0).collect();
                let reg = |y: &Expr| match (y.ty, &y.kind) { (Ty::U64, ExprKind::Var(w)) if !own.contains(w) => match self.homes[*w as usize] { Home::Reg(r) => Some(r), _ => None }, _ => None };
                side[n] = match p.map(|i| a[i].1).map(|y| (y, &y.kind)) {
                    None => (ifc::AK_NONE, 0, h),
                    Some((y, _)) if y.ty != Ty::U64 => { return false },
                    Some((_, ExprKind::Const(0))) => (ifc::AK_CONST, 0, ZR),
                    Some((y, ExprKind::Const(k))) if *k > 0 => { let hc = a64::canon(*k as u64, true); let hr = self.hoist.iter().find(|h| h.0 == hc && h.1).map(|h| h.2); let r = hr.unwrap_or(X17); srcs.push((r, y)); (ifc::AK_CONST, *k as u64, r) } // #14012: prefer a hoisted reg, X17 rebuild only as fallback
                    Some((y, ExprKind::Var(w))) => { let sel = vars.contains(w); if sel { sel_reads.push((vi, *w)); } match reg(y) { Some(r) if ifc::arm_reads_ok_ordered(ifc::AK_VAR, false, sel, true) => (ifc::AK_VAR, 0, r), _ => { return false } } } // #14012: only when this select emits before the read local's
                    Some((y, ExprKind::Arith { op: o @ (ArithOp::Add | ArithOp::AddW | ArithOp::Sub | ArithOp::SubW), lhs: l, rhs: r, .. })) => match (reg(l), &r.kind) {
                        (Some(_), ExprKind::Const(k)) if (0..4096).contains(k) && ifc::arm_reads_ok(ifc::AK_SUB_IMM, matches!(&l.kind, ExprKind::Var(w) if w == g), false) => { srcs.push((X16, y)); (if matches!(o, ArithOp::Sub | ArithOp::SubW) { ifc::AK_SUB_IMM } else { ifc::AK_ADD_IMM }, *k as u64, X16) }
                        _ => { return false } },
                    _ => { return false } };
            }
            if !ifc::may_if_convert(ifc::guard_of_cmp(*op as u8), *c as u64, side[0].0, side[0].1, side[1].0, side[1].1, vars.len() as u32, srcs.iter().filter(|s| s.0 == X16).count() as u32, true, true) { return false; } regs.push((h, side[0].2, side[1].2));
        }
        // #14012 ordered emission: a select that another arm READS emits first, so the reader lands on the
        // pre-select home (ifconv_plan.t27 select_may_emit). At most one read edge exists (<= 2 vars, no
        // self-reads here); a mutual pair never frees either side and must bail.
        let order: Vec<usize> = if sel_reads.is_empty() { (0..vars.len()).collect() } else {
            if sel_reads.len() != 1 { return false; }
            let (ri, target) = sel_reads[0];
            let Some(ti) = vars.iter().position(|&x| x == target) else { return false };
            if ti == ri || !ifc::select_may_emit(0) { return false; }
            let mut o: Vec<usize> = (0..vars.len()).filter(|&x| x != ti).collect(); // the reader first
            o.push(ti); // the read local emits last, after every reader
            o
        };
        srcs.sort_by_key(|s| s.0);
        if srcs.windows(2).any(|w| w[0].0 == w[1].0) { return false; }
        for (r, y) in srcs { self.eval_into(y, r); } let cc = self.compare(*op, lhs, rhs);
        for vi in order { let (h, tr, er) = regs[vi]; self.emit(a64::csel(true, h, tr, er, cc)); }
        true
    }

    /// One arm of a `Select`, evaluated and moved into `d`.
    fn select_arm(&mut self, e: &Expr, d: Reg, ty: Ty) {
        let v = self.eval(e);
        let r = self.use_(v, X16, ty);
        self.release(v);
        if r != d {
            self.emit(a64::mov(true, d, r));
        }
    }

    /// Emit the flag-setting compare of `lhs op rhs` and return the condition
    /// that holds when the comparison is true.
    fn compare(&mut self, op: CmpOp, lhs: &Expr, rhs: &Expr) -> Cond {
        let ty = lhs.ty;
        let s = ty.is64();
        if ty == Ty::I128 {
            // Two steps, one per word, low first, and the condition: all specs/tri/t27b/i128_plan.t27's.
            let (a, b) = (self.pair(lhs), self.pair(rhs));
            let (x, y) = if ip::cmp_swaps(op as u8) { (b, a) } else { (a, b) };
            for k in 0..2 {
                let (p, q) = (self.use_(x[k], X16, Ty::U64), self.use_(y[k], X17, Ty::U64));
                self.emit(match ip::cmp_step(op as u8, k as u32) { ip::STEP_CMP => a64::cmp(true, p, q), ip::STEP_CCMP => a64::ccmp(true, p, q, ip::CCMP_NZCV, Cond::Eq), _ => a64::sbcs(true, ZR, p, q) });
            }
            for v in [b[1], b[0], a[1], a[0]] { self.release(v); }
            return Cond::from_bits(ip::cmp_cond(op as u8));
        }
        let a = self.eval(lhs);
        let b = self.eval(rhs);
        if ty.is_float() {
            let rx = self.use_(a, X16, ty);
            let ry = self.use_(b, X17, ty);
            self.emit(fp_in(ty, D16, rx));
            self.emit(fp_in(ty, D17, ry));
            self.emit(fp_op(ty, a64::fcmp(D16, D17)));
            self.release(b);
            self.release(a);
            return cond_for(op, ty);
        }
        let (mut x, mut y, mut op2) = (a, b, op);
        if matches!(x, V::Const(_)) && !matches!(y, V::Const(_)) {
            std::mem::swap(&mut x, &mut y);
            op2 = op2.swap();
        }
        match y {
            V::Const(c) if !matches!(x, V::Const(_)) && (0..4096).contains(&c) => {
                let rx = self.use_(x, X16, ty);
                self.emit(a64::cmp_imm(s, rx, c as u32));
            }
            V::Const(c) if !matches!(x, V::Const(_)) && (-4095..0).contains(&c) => {
                let rx = self.use_(x, X16, ty);
                self.emit(a64::cmn_imm(s, rx, (-c) as u32));
            }
            _ => {
                let rx = self.use_(x, X16, ty);
                let h = if let V::Const(c) = y { self.hoist.iter().find(|h| (h.0, h.1) == (a64::canon(c as u64, s), s)).map(|h| h.2) } else { None };
                let ry = match h { Some(r) => r, None => self.use_(y, X17, ty) };
                self.emit(a64::cmp(s, rx, ry));
            }
        }
        self.release(b);
        self.release(a);
        cond_for(op2, ty)
    }

    /// An i128's low and high word (specs/tri/t27b/i128_plan.t27): a literal's two words, a variable's two frame
    /// words, a call's x0 and x1, a field's ldp or an operator's program (a narrower operand extended); else refused.
    fn pair(&mut self, e: &Expr) -> [V; 2] {
        match &e.kind {
            _ if e.ty != Ty::I128 => self.pair(&Expr { ty: Ty::I128, kind: ExprKind::Widen(Box::new(e.clone())) }), // a shift's amount
            ExprKind::Load { addr, off } => { let a = self.eval(addr); let r = self.use_nz(a, X17, Ty::Ptr); self.release(a); let b = self.depth; self.depth = b + 2; self.pair_mem(true, 9 + b as Reg, 10 + b as Reg, r, *off); [V::Temp(b), V::Temp(b + 1)] }
            ExprKind::Const(c) => { let m = c.unsigned_abs(); [ip::lit_lo(*c < 0, m as u64), ip::lit_hi(*c < 0, m as u64, (m >> 64) as u64)].map(|w| V::Const(w as i128)) }
            ExprKind::Var(v) => { let off = if let Home::Slot(o) = self.homes[*v as usize] { o } else { 0 }; [0, ip::HI_OFF].map(|k| { let (d, t) = self.dest(None); self.ldr_slot(d, off + k); self.done(d, t) }) }
            ExprKind::Call { func, args } => { let lo = self.call(*func, args, None, true); let (d, t) = self.dest(None); self.emit(a64::mov(true, d, ip::RET_HI)); [lo, self.done(d, t)] }
            ExprKind::Widen(x) => { let lo = self.eval(&Expr { ty: if x.ty.signed() { Ty::I64 } else { Ty::U64 }, kind: ExprKind::Widen(x.clone()) }); if !x.ty.signed() { return [lo, V::Const(0)]; } let r = self.use_(lo, X16, Ty::I64); let (d, t) = self.dest(None); self.emit(a64::asr_imm(true, d, r, 63)); [lo, self.done(d, t)] }
            ExprKind::Arith { op, lhs, rhs, site } => self.pair_arith(ip::program(*op as u8), lhs, rhs, *site),
            _ => { self.use_(V::Const(0), X16, e.ty); [V::Const(0); 2] }
        }
    }

    /// An operator on two i128s, or a cast's check: i128_plan.t27's program on the four words, copied into temps
    /// x(9 + base) up, the last first (a word sits at or below its temp); the result is in the first two.
    fn pair_arith(&mut self, prog: u8, lhs: &Expr, rhs: &Expr, site: SiteId) -> [V; 2] {
        let (base, div) = (self.depth, self.prog.func_index(ip::routine(prog)));
        let w = [self.pair(lhs), self.pair(rhs)].concat();
        for v in w.iter().rev() { self.release(*v); }
        if prog == ip::PROG_NONE || base + ip::TEMPS as usize > TEMP_REGS || (ip::calls(prog) && div.is_none()) {
            self.fail(format!("{}: this operator, or this deep, is not lowered yet", ip::REFUSED));
            return [V::Const(0); 2];
        }
        let r0 = 9 + base as Reg;
        for k in (0..4).rev() { let r = self.use_(w[k], r0 + k as Reg, Ty::U64); if r != r0 + k as Reg { self.emit(a64::mov(true, r0 + k as Reg, r)); } }
        self.depth = base + ip::TEMPS as usize;
        for k in 0..ip::steps(prog) {
            let (x, saved) = (ip::step_word(prog, k, r0), 0..base as u32);
            match ip::step_kind(prog, k) {
                ip::K_WORD => self.emit(x),
                ip::K_TRAP => { let l = self.stub_site(site + ip::trap_site(prog, k)); self.bcond(Cond::from_bits(x), l) }
                _ => { for i in saved.clone() { let o = self.slot_of_temp(i as usize); self.str_slot(9 + i as Reg, o); } self.calls.push((self.code.len(), div.unwrap() as FuncId)); self.emit(a64::bl(0)); for i in saved { let o = self.slot_of_temp(i as usize); self.ldr_slot(9 + i as Reg, o); } }
            }
        }
        self.depth = base + 2;
        [V::Temp(base), V::Temp(base + 1)]
    }

    /// An i128's words in lo and hi to or from [base + off]: one ldp or stp (i128_plan.t27's `pair_word`). A load's
    /// lo and hi are temps, so a pair past x15 is refused, as one past the instruction's reach is.
    fn pair_mem(&mut self, load: bool, lo: Reg, hi: Reg, base: Reg, off: u32) {
        if !ip::pair_imm(off) || (load && hi > 15) { self.fail(format!("{}: a pair this deep or this far into memory is not lowered yet", ip::REFUSED)); }
        self.emit(ip::pair_word(load, lo, hi, base, off));
    }

    /// Evaluate an i128 and hand `put` each word in a register, the low one (k = 0) first.
    fn pair_each(&mut self, e: &Expr, put: impl Fn(&mut Self, u32, Reg)) {
        let p = self.pair(e);
        for k in 0..2 { let r = self.use_(p[k], X16, Ty::U64); put(self, k as u32, r); }
        for v in [p[1], p[0]] { self.release(v); }
    }

    /// Jump to `target` when `e` evaluates to `when`.
    fn branch(&mut self, e: &Expr, target: Label, when: bool) {
        match &e.kind {
            ExprKind::Const(c) => {
                if (*c != 0) == when {
                    self.jump(target);
                }
            }
            ExprKind::Not(x) => self.branch(x, target, !when),
            ExprKind::And(x, y) => {
                if !when {
                    self.branch(x, target, false);
                    self.branch(y, target, false);
                } else {
                    let skip = self.new_label();
                    self.branch(x, skip, false);
                    self.branch(y, target, true);
                    self.bind(skip);
                }
            }
            ExprKind::Or(x, y) => {
                if when {
                    self.branch(x, target, true);
                    self.branch(y, target, true);
                } else {
                    let skip = self.new_label();
                    self.branch(x, skip, true);
                    self.branch(y, target, false);
                    self.bind(skip);
                }
            }
            ExprKind::Cmp { op, lhs, rhs } => {
                let c = self.compare(*op, lhs, rhs);
                self.bcond(if when { c } else { c.invert() }, target);
            }
            _ => {
                let v = self.eval(e);
                let r = self.use_(v, X16, Ty::Bool);
                self.release(v);
                self.cbz(false, r, when, target);
            }
        }
    }

    /// Call `func`; result into `dst` (or a temp) when `want`.
    fn call(&mut self, func: FuncId, args: &[Expr], dst: Option<Reg>, want: bool) -> V {
        let base = self.depth;
        let mut vals: Vec<(V, Ty)> = Vec::with_capacity(args.len());
        for a in args {
            if a.ty == Ty::I128 { let p = self.pair(a); vals.extend([(p[0], Ty::U64), (p[1], Ty::U64)]); continue; }
            let v = self.eval(a);
            vals.push((v, a.ty));
        }
        let nsave = base.min(TEMP_REGS);
        for i in 0..nsave {
            let off = self.slot_of_temp(i);
            self.str_slot(9 + i as Reg, off);
        }
        let callee = &self.prog.funcs[func as usize];
        let regs: Vec<(bool, usize)> = Program::arg_regs(callee).into_iter().zip(&callee.vars).flat_map(|((fp, k), v)| (0..1 + (v.ty == Ty::I128) as usize).map(move |i| (fp, k + i))).collect(); // a pair: two words
        let (stack, nstack) = Program::stack_args(&regs);
        let ret_fp = callee.ret.filter(|t| t.is_float());
        // Register arguments first (they touch only x0-x7, d0-d7 and x16),
        // then the stack ones, below sp: x9-x15 still hold the temps.
        for (j, &(v, ty)) in vals.iter().enumerate() {
            let (fp, k) = regs[j];
            if stack[j].is_some() {
                continue;
            }
            if fp {
                // AAPCS64: the k-th float argument goes in d_k (an F32 in s_k).
                let r = self.use_(v, X16, ty);
                self.emit(fp_in(ty, k as Reg, r));
                continue;
            }
            let rj = k as Reg;
            match v {
                V::Temp(i) if i < TEMP_REGS => self.emit(a64::mov(true, rj, 9 + i as Reg)),
                V::Temp(i) => {
                    let off = self.slot_of_temp(i);
                    self.ldr_slot(rj, off);
                }
                V::Reg(r) => self.emit(a64::mov(true, rj, r)),
                V::Const(c) => self.mov_imm(ty.is64(), rj, a64::canon(c as u64, ty.is64())),
            }
        }
        // Outgoing stack words, 16-byte aligned at the `bl`.
        let out_bytes = (8 * nstack + 15) & !15;
        if out_bytes > 0 {
            if out_bytes >= 4096 {
                self.fail(format!("{} stack argument words; at most 510", nstack));
            }
            self.emit(a64::sub_imm(true, SP, SP, out_bytes));
            for (j, &(v, ty)) in vals.iter().enumerate() {
                let Some(s) = stack[j] else { continue };
                let r = match v {
                    V::Temp(i) if i < TEMP_REGS => 9 + i as Reg,
                    V::Temp(i) => {
                        // A spilled temp's slot is sp-relative: sp moved.
                        let off = self.slot_of_temp(i) + out_bytes;
                        if off > MAX_SLOT_BYTES {
                            self.fail(format!("frame larger than {} bytes", MAX_SLOT_BYTES));
                        }
                        self.ldr_slot(X16, off);
                        X16
                    }
                    V::Reg(r) => r,
                    V::Const(c) => {
                        self.mov_imm(ty.is64(), X16, a64::canon(c as u64, ty.is64()));
                        X16
                    }
                };
                self.str_slot(r, 8 * s);
            }
        }
        for &(v, _) in vals.iter().rev() {
            self.release(v);
        }
        match (self.prog.funcs[func as usize].name.starts_with('@'), self.style) { // a call to an import: its `bl` is a data ref with bit 31 set, which only macho.t27 resolves (#8946)
            (true, TrapStyle::Brk) => self.data_refs.push((self.code.len(), 1 << 31 | func)),
            (true, TrapStyle::Elf) => self.fail(format!("call to the import `{}` outside a Mach-O object", &self.prog.funcs[func as usize].name[1..])),
            _ => self.calls.push((self.code.len(), func)), // the JIT runs an import as its empty body, which traps: eval refuses the call
        }
        self.emit(a64::bl(0));
        if out_bytes > 0 {
            self.emit(a64::add_imm(true, SP, SP, out_bytes));
        }
        let out = if want {
            let (d, t) = self.dest(dst);
            if let Some(rt) = ret_fp {
                self.emit(fp_out(rt, d, 0));
            } else if d != X0 {
                self.emit(a64::mov(true, d, X0));
            }
            self.done(d, t)
        } else {
            V::Const(0)
        };
        for i in 0..nsave {
            let off = self.slot_of_temp(i);
            self.ldr_slot(9 + i as Reg, off);
        }
        out
    }

    fn normalize(&mut self, d: Reg, ty: Ty) {
        if let Some(w) = narrow_word(false, d, d, ty) {
            self.emit(w);
        }
    }

    /// Trap unless the 32-bit value in `d` is a canonical value of narrow `ty`.
    fn check_narrow(&mut self, d: Reg, ty: Ty, site: SiteId) {
        self.check_narrow_in(false, d, ty, site);
    }

    /// `check_narrow` on the whole X register when `sf` (a 64-bit product).
    fn check_narrow_in(&mut self, sf: bool, d: Reg, ty: Ty, site: SiteId) {
        match narrow_ext(ty) {
            Some(e) if !sf => self.emit(a64::cmp_ext(false, d, d, e)),
            _ => {
                // x8 is the operation scratch; no caller holds a value in it here.
                self.emit(narrow_word(sf, X8, d, ty).expect("narrow type"));
                self.emit(a64::cmp(sf, d, X8));
            }
        }
        let l = self.stub_site(site);
        self.bcond(Cond::Ne, l);
    }

    fn arith(&mut self, ty: Ty, op: ArithOp, lhs: &Expr, rhs: &Expr, site: SiteId, dst: Option<Reg>) -> V {
        let s = ty.is64();
        let narrow = ty.bits() < 32;
        let a = self.eval(lhs);
        let b = self.eval(rhs);
        let (mut x, mut y) = (a, b);
        if op.commutative() && matches!(x, V::Const(_)) && !matches!(y, V::Const(_)) {
            std::mem::swap(&mut x, &mut y);
        }
        let xc = matches!(x, V::Const(_));
        match (op, y) {
            // ---------------------------------------------- add/sub immediate
            (ArithOp::Add | ArithOp::AddW | ArithOp::Sub | ArithOp::SubW, V::Const(c)) if !xc && (0..4096).contains(&c) => {
                let rx = self.use_(x, X16, ty);
                self.release(b);
                self.release(a);
                let (d, t) = self.dest(dst);
                let sub = matches!(op, ArithOp::Sub | ArithOp::SubW);
                let checked = matches!(op, ArithOp::Add | ArithOp::Sub);
                if checked && !narrow {
                    self.emit(a64::addsub_imm(s, sub, true, d, rx, c as u32, false));
                    let l = self.stub_site(site);
                    self.bcond(overflow_cond(ty, sub), l);
                } else {
                    self.emit(a64::addsub_imm(s, sub, false, d, rx, c as u32, false));
                    if narrow {
                        if checked {
                            self.check_narrow(d, ty, site);
                        } else {
                            self.normalize(d, ty);
                        }
                    }
                }
                return self.done(d, t);
            }
            // ---------------------------------------------- logical immediate
            (ArithOp::And | ArithOp::Or | ArithOp::Xor, V::Const(c))
                if !xc && a64::bitmask_imm(a64::canon(c as u64, ty.is64()), s).is_some() =>
            {
                let rx = self.use_(x, X16, ty);
                self.release(b);
                self.release(a);
                let (d, t) = self.dest(dst);
                let lop = match op {
                    ArithOp::And => LogOp::And,
                    ArithOp::Or => LogOp::Orr,
                    _ => LogOp::Eor,
                };
                self.emit(a64::logic_imm(s, lop, d, rx, a64::canon(c as u64, ty.is64())).unwrap());
                return self.done(d, t);
            }
            // ---------------------------------------------- constant shift amount
            (ArithOp::Shl | ArithOp::Shr | ArithOp::ShlW | ArithOp::ShrW, V::Const(c)) => {
                let bits = ty.bits() as i128;
                let checked = matches!(op, ArithOp::Shl | ArithOp::Shr);
                let rx = self.use_(x, X16, ty);
                self.release(b);
                self.release(a);
                let (d, t) = self.dest(dst);
                if checked && !(0..bits).contains(&c) {
                    let l = self.stub_site(site);
                    self.jump(l);
                    self.emit(a64::movz(true, d, 0, 0));
                    return self.done(d, t);
                }
                // An in-range amount as is; out of range (wrap mode only), the
                // low bits, as `eval::arith` does.
                let amt = if (0..bits).contains(&c) { c } else { c & (bits - 1) } as u32;
                let left = matches!(op, ArithOp::Shl | ArithOp::ShlW);
                if left {
                    self.emit(a64::lsl_imm(s, d, rx, amt));
                    if narrow {
                        self.normalize(d, ty);
                    }
                } else if ty.signed() {
                    self.emit(a64::asr_imm(s, d, rx, amt));
                } else {
                    self.emit(a64::lsr_imm(s, d, rx, amt));
                }
                return self.done(d, t);
            }
            // ---------------------------------------------- constant divisor
            (ArithOp::Div | ArithOp::DivW | ArithOp::Rem, V::Const(0)) => {
                let _ = self.use_(x, X16, ty);
                self.release(b);
                self.release(a);
                let (d, t) = self.dest(dst);
                let l = self.stub_site(site);
                self.jump(l);
                self.emit(a64::movz(true, d, 0, 0));
                return self.done(d, t);
            }
            _ => {}
        }

        // -------------------------------------------------- register forms
        let rty = if op.is_shift() { rhs.ty } else { ty };
        let (xty, yty) = if op.is_shift() { (ty, rty) } else { (ty, ty) };
        let rx = self.use_(x, X16, xty);
        let ry = if op.is_shift() || matches!(op, ArithOp::Div | ArithOp::DivW | ArithOp::Rem) {
            self.use_nz(y, X17, yty)
        } else {
            self.use_(y, X17, yty)
        };
        self.release(b);
        self.release(a);
        let yc = match y {
            V::Const(c) => Some(c),
            _ => None,
        };
        let (d, t) = self.dest(dst);
        match op {
            ArithOp::AddW | ArithOp::SubW | ArithOp::Add | ArithOp::Sub => {
                let sub = matches!(op, ArithOp::Sub | ArithOp::SubW);
                let checked = matches!(op, ArithOp::Add | ArithOp::Sub);
                if checked && !narrow {
                    self.emit(a64::addsub_reg(s, sub, true, d, rx, ry, Shift::Lsl, 0));
                    let l = self.stub_site(site);
                    self.bcond(overflow_cond(ty, sub), l);
                } else {
                    if !sub && !checked && d == rx && (ry as u32) != (d as u32) && ry < 31 {
                        if let Some(&last) = self.code.last() {
                            if (last & 0xFFFF_0FE0) == 0x9A9F_07E0 && (last & 31) == ry as u32 {
                                let (si, csf) = ((last >> 12) & 0xf, (last >> 31) != 0);
                                if cp::cinc_ok(s, true, true, true, csf, true) {
                                    pass_event("cinc", true, "cset+add folded to csinc");
                                    let ol = self.code.len();
                                    self.code.pop();
                                    for xl in self.labels.iter_mut() {
                                        if *xl == Some(ol) { *xl = Some(ol - 1); }
                                    }
                                    self.emit(a64::csinc(true, d, rx, rx,
                                        Cond::from_bits(si)));
                                    return self.done(d, t);
                                }
                            }
                        }
                    }
                    self.emit(a64::addsub_reg(s, sub, false, d, rx, ry, Shift::Lsl, 0));
                    if narrow {
                        if checked {
                            self.check_narrow(d, ty, site);
                        } else {
                            self.normalize(d, ty);
                        }
                    }
                }
            }
            ArithOp::MulW => {
                self.emit(a64::mul(s, d, rx, ry));
                if narrow {
                    self.normalize(d, ty);
                }
            }
            ArithOp::Mul => {
                if ty.is_odd() && ty.bits() > 16 {
                    // The product of two 17..31-bit values can pass 2^32:
                    // take all 64 bits and check them.
                    if ty.signed() {
                        self.emit(a64::smull(d, rx, ry));
                    } else {
                        self.emit(a64::umull(d, rx, ry));
                    }
                    self.check_narrow_in(true, d, ty, site);
                } else if narrow {
                    self.emit(a64::mul(false, d, rx, ry));
                    self.check_narrow(d, ty, site);
                } else {
                    match ty {
                        Ty::U32 => {
                            self.emit(a64::umull(d, rx, ry));
                            self.emit(a64::cmp_ext(true, d, d, Ext::Uxtw));
                            let l = self.stub_site(site);
                            self.bcond(Cond::Ne, l);
                        }
                        Ty::I32 => {
                            self.emit(a64::smull(d, rx, ry));
                            self.emit(a64::cmp_ext(true, d, d, Ext::Sxtw));
                            let l = self.stub_site(site);
                            self.bcond(Cond::Ne, l);
                        }
                        Ty::U64 => {
                            self.emit(a64::umulh(X8, rx, ry));
                            self.emit(a64::mul(true, d, rx, ry));
                            let l = self.stub_site(site);
                            self.cbz(true, X8, true, l);
                        }
                        _ => {
                            // I64
                            self.emit(a64::smulh(X8, rx, ry));
                            self.emit(a64::mul(true, d, rx, ry));
                            self.emit(a64::cmp_shifted(true, X8, d, Shift::Asr, 63));
                            let l = self.stub_site(site);
                            self.bcond(Cond::Ne, l);
                        }
                    }
                }
            }
            ArithOp::Div | ArithOp::DivW | ArithOp::Rem => {
                if yc.is_none() {
                    let l = self.stub_site(site);
                    self.cbz(s, ry, false, l);
                }
                if op == ArithOp::Rem {
                    if ty.signed() {
                        self.emit(a64::sdiv(s, X8, rx, ry));
                    } else {
                        self.emit(a64::udiv(s, X8, rx, ry));
                    }
                    self.emit(a64::msub(s, d, X8, ry, rx));
                } else if !ty.signed() {
                    self.emit(a64::udiv(s, d, rx, ry));
                } else if narrow {
                    self.emit(a64::sdiv(false, d, rx, ry));
                    if op == ArithOp::Div {
                        self.check_narrow(d, ty, site + 1);
                    } else {
                        self.normalize(d, ty);
                    }
                } else {
                    if op == ArithOp::Div && yc.map_or(true, |c| c == -1) {
                        // MIN / -1 overflows.
                        let ok = self.new_label();
                        if yc.is_none() {
                            self.emit(a64::cmn_imm(s, ry, 1));
                            self.bcond(Cond::Ne, ok);
                        }
                        self.emit(a64::subs(s, ZR, ZR, rx));
                        let l = self.stub_site(site + 1);
                        self.bcond(Cond::Vs, l);
                        self.bind(ok);
                    }
                    self.emit(a64::sdiv(s, d, rx, ry));
                }
            }
            ArithOp::And => self.emit(a64::logic_reg(s, LogOp::And, false, d, rx, ry)),
            ArithOp::Or => self.emit(a64::logic_reg(s, LogOp::Orr, false, d, rx, ry)),
            ArithOp::Xor => self.emit(a64::logic_reg(s, LogOp::Eor, false, d, rx, ry)),
            ArithOp::Shl | ArithOp::Shr | ArithOp::ShlW | ArithOp::ShrW => {
                let bits = ty.bits();
                let checked = matches!(op, ArithOp::Shl | ArithOp::Shr);
                let mut amt = ry;
                if checked {
                    self.emit(a64::cmp_imm(rty.is64(), ry, bits));
                    let l = self.stub_site(site);
                    self.bcond(Cond::Hs, l);
                } else if narrow {
                    // Lowering refuses a runtime wrap-mode shift of an odd
                    // width, whose `bits - 1` is not a mask.
                    let mask = a64::logic_imm(false, LogOp::And, X8, ry, (bits - 1) as u64)
                        .expect("wrap-mode shift amount of a power-of-two width");
                    self.emit(mask);
                    amt = X8;
                }
                let left = matches!(op, ArithOp::Shl | ArithOp::ShlW);
                if left {
                    self.emit(a64::lslv(s, d, rx, amt));
                    if narrow {
                        self.normalize(d, ty);
                    }
                } else if ty.signed() {
                    self.emit(a64::asrv(s, d, rx, amt));
                } else {
                    self.emit(a64::lsrv(s, d, rx, amt));
                }
            }
        }
        self.done(d, t)
    }
}

/// (size, opc) of the load or store of one `ty`: loads sign-extend i8/i16
/// to 32 bits and zero-extend u8/u16/bool, which is the canonical form.
fn ldst_op(ty: Ty, load: bool) -> (u32, u32) {
    let size = a64::size_log2(ty.bytes());
    (size, a64::ldst_opc(load, ty.signed(), size)) // a64.t27 ldst_opc
}

fn overflow_cond(ty: Ty, sub: bool) -> Cond { Cond::from_bits(ip::overflow_cond(ty.signed(), sub)) }

fn last_kind(ss: &[Stmt]) -> u8 { match ss.last() { Some(Stmt::Return(_)) => fp::SK_RETURN, Some(Stmt::Break) => fp::SK_BREAK,
    Some(Stmt::Continue) => fp::SK_CONTINUE, Some(Stmt::If { .. }) => fp::SK_IF, Some(_) => fp::SK_OTHER, None => fp::SK_NONE } }
/// flow_plan.t27 falls_through; the walk only recurses into the arms of a trailing `if`.
fn may_fall_through(ss: &[Stmt]) -> bool {
    let (tf, ee, ef) = match ss.last() { Some(Stmt::If { then, els, .. }) => (may_fall_through(then), els.is_empty(), may_fall_through(els)), _ => (false, false, false) };
    fp::falls_through(last_kind(ss), tf, ee, ef)
}
fn ends_in_jump(ss: &[Stmt]) -> bool { fp::ends_in_jump_kind(last_kind(ss)) }

/// middle_end.t27 LICM_CONST: the constant side of each `while` condition's integer compare, as `compare` sees it.
fn loop_limits(ss: &[Stmt], out: &mut Vec<(i128, bool)>) {
    for s in ss {
        match s {
            Stmt::While { cond, body, step } => {
                if let ExprKind::Cmp { lhs, rhs, .. } = &cond.kind {
                    let c = match (&lhs.kind, &rhs.kind) { (ExprKind::Const(_), ExprKind::Const(_)) => None, (ExprKind::Const(c), _) | (_, ExprKind::Const(c)) => Some(*c), _ => None };
                    if let Some(c) = c.filter(|_| !lhs.ty.is_float() && lhs.ty != Ty::I128) { out.push((c, lhs.ty.is64())); }
                }
                for b in [body, step] { loop_limits(b, out); }
            }
            Stmt::Assign { value, .. } => { if let ExprKind::Const(c) = &value.kind { if !value.ty.is_float() && value.ty != Ty::I128 { out.push((*c, value.ty.is64())); } } }
            Stmt::If { then, els, .. } => { loop_limits(then, out); loop_limits(els, out); }
            _ => {}
        }
    }
}

fn weigh_stmts(ss: &[Stmt], depth: u32, w: &mut [u64], wr: &mut [u64], has_call: &mut bool) {
    let unit = 1u64 << (3 * depth.min(6));
    for s in ss {
        match s {
            Stmt::Assign { var, value } => {
                wr[*var as usize] += unit;
                weigh_expr(value, unit, w, has_call);
            }
            Stmt::If { cond, then, els } => {
                weigh_expr(cond, unit, w, has_call);
                weigh_stmts(then, depth, w, wr, has_call);
                weigh_stmts(els, depth, w, wr, has_call);
            }
            Stmt::While { cond, body, step } => {
                weigh_expr(cond, unit << 3, w, has_call);
                weigh_stmts(body, depth + 1, w, wr, has_call);
                weigh_stmts(step, depth + 1, w, wr, has_call);
            }
            Stmt::Break | Stmt::Continue | Stmt::Return(None) => {}
            Stmt::Return(Some(e)) | Stmt::Eval(e) | Stmt::Assert { cond: e, .. } => weigh_expr(e, unit, w, has_call),
            Stmt::AssertEq { lhs, rhs, .. } => {
                weigh_expr(lhs, unit, w, has_call);
                weigh_expr(rhs, unit, w, has_call);
            }
            Stmt::Store { addr, value, .. } => {
                weigh_expr(addr, unit, w, has_call);
                weigh_expr(value, unit, w, has_call);
            }
            Stmt::Copy { dst, src, .. } => {
                weigh_expr(dst, unit, w, has_call);
                weigh_expr(src, unit, w, has_call);
            }
        }
    }
}

fn weigh_expr(e: &Expr, unit: u64, w: &mut [u64], has_call: &mut bool) {
    *has_call |= matches!(e.kind, ExprKind::Arith { op, .. } if e.ty == Ty::I128 && ip::calls(ip::program(op as u8)));
    match &e.kind {
        ExprKind::Const(_) => {}
        ExprKind::Var(v) => w[*v as usize] += unit,
        ExprKind::Arith { lhs, rhs, .. } | ExprKind::Cmp { lhs, rhs, .. } => {
            weigh_expr(lhs, unit, w, has_call);
            weigh_expr(rhs, unit, w, has_call);
        }
        ExprKind::And(a, b) | ExprKind::Or(a, b) => {
            weigh_expr(a, unit, w, has_call);
            weigh_expr(b, unit, w, has_call);
        }
        ExprKind::Not(a) | ExprKind::BitNot(a) | ExprKind::Widen(a) => weigh_expr(a, unit, w, has_call),
        ExprKind::FNeg(a) | ExprKind::FSqrt(a) | ExprKind::IntToFloat(a) | ExprKind::FloatCast(a) => weigh_expr(a, unit, w, has_call),
        ExprKind::FArith { lhs, rhs, .. } => {
            weigh_expr(lhs, unit, w, has_call);
            weigh_expr(rhs, unit, w, has_call);
        }
        ExprKind::Cast { arg, .. } | ExprKind::FloatToInt { arg, .. } => weigh_expr(arg, unit, w, has_call),
        ExprKind::Call { args, .. } => {
            *has_call = true;
            for a in args {
                weigh_expr(a, unit, w, has_call);
            }
        }
        ExprKind::Slot(_) | ExprKind::Data(_) | ExprKind::Global(_) => {}
        ExprKind::Load { addr, .. } => weigh_expr(addr, unit, w, has_call),
        ExprKind::Offset { base: a, idx: b, .. } | ExprKind::Bounds { idx: a, len: b, .. } => {
            weigh_expr(a, unit, w, has_call);
            weigh_expr(b, unit, w, has_call);
        }
        ExprKind::Seq { stmts, value } => {
            for s in stmts {
                match s {
                    Stmt::Store { addr: a, value: b, .. } | Stmt::Copy { dst: a, src: b, .. } => {
                        weigh_expr(a, unit, w, has_call);
                        weigh_expr(b, unit, w, has_call);
                    }
                    Stmt::Eval(a) => weigh_expr(a, unit, w, has_call),
                    _ => {}
                }
            }
            weigh_expr(value, unit, w, has_call);
        }
        ExprKind::Select { cond, then, els } => {
            weigh_expr(cond, unit, w, has_call);
            weigh_expr(then, unit, w, has_call);
            weigh_expr(els, unit, w, has_call);
        }
    }
}

// ------------------------------------------------------------------ linking

/// Linked machine code: `prefix` followed by the functions.
pub struct Linked {
    pub code: Vec<u32>,
    /// Word offset of each function in `code`, indexed by FuncId.
    pub offsets: Vec<Option<usize>>,
    /// Size in words of each function.
    pub sizes: Vec<usize>,
    /// Word index in `code` of every `adrp` + `add` pair, with its blob.
    pub data_refs: Vec<(usize, u32)>,
}

/// Lay the functions out after `prefix`, resolve every `bl` and every
/// `b trap_common` (`trap_common` is a word index into `prefix`).
pub fn link(prefix: Vec<u32>, trap_common: Option<usize>, funcs: &[FuncCode], nfuncs: usize) -> Result<Linked, String> {
    let mut code = prefix;
    let mut offsets = vec![None; nfuncs];
    let mut sizes = vec![0; nfuncs];
    let mut starts = Vec::with_capacity(funcs.len());
    let mut data_refs = Vec::new();
    for fc in funcs {
        // Keep function starts 16-byte aligned, like the system toolchain.
        while code.len() % 4 != 0 {
            code.push(a64::nop());
        }
        starts.push(code.len());
        offsets[fc.func as usize] = Some(code.len());
        sizes[fc.func as usize] = fc.code.len();
        code.extend_from_slice(&fc.code);
    }
    for (fc, &start) in funcs.iter().zip(&starts) {
        for &(p, callee) in &fc.calls {
            let at = start + p;
            let target = offsets[callee as usize].ok_or_else(|| format!("call to function #{} that was not emitted", callee))?;
            let off = target as i64 - at as i64;
            if !trap_plan::branch_reaches(off) {
                return Err("bl out of range (module larger than 128 MiB)".into());
            }
            code[at] = a64::bl(off as i32);
        }
        data_refs.extend(fc.data_refs.iter().map(|&(p, k)| (start + p, k)));
        for &p in &fc.trap_jumps {
            let at = start + p;
            let tc = trap_common.ok_or("trap stub without trap_common")?;
            let off = tc as i64 - at as i64;
            if !trap_plan::branch_reaches(off) {
                return Err("trap branch out of range".into());
            }
            code[at] = a64::b(off as i32);
        }
    }
    Ok(Linked { code, offsets, sizes, data_refs })
}

/// Byte offset of each blob of `data` when laid out from offset 0, each
/// 8-byte aligned (the interpreter's layout too), and the total size.
pub fn data_layout(data: &[Vec<u8>]) -> (Vec<usize>, usize) {
    let mut offs = Vec::with_capacity(data.len());
    let mut at = 0usize;
    for b in data {
        at = frame_layout::data_blob_at(at as u64) as usize;
        offs.push(at);
        at += b.len();
    }
    (offs, at)
}

/// Point every `adrp` + `add` pair of `code` at its blob, for an image whose
/// first word sits on a 4 KiB boundary and whose data starts at byte
/// `data_at` of the image.
pub fn resolve_data(code: &mut [u32], refs: &[(usize, u32)], blob_offs: &[usize], data_at: usize) -> Result<(), String> {
    for &(p, k) in refs {
        let target = data_at + *blob_offs.get(k as usize).ok_or_else(|| format!("reference to missing data blob #{}", k))?;
        let pages = (target >> 12) as i64 - ((p * 4) >> 12) as i64;
        if !(-(1 << 20)..(1 << 20)).contains(&pages) {
            return Err("data out of adrp range (image larger than 4 GiB)".into());
        }
        code[p] = a64::adrp_patch(code[p], pages as i32);
        code[p + 1] = a64::add_imm_patch(code[p + 1], (target & 0xfff) as u32);
    }
    Ok(())
}

// === Middle-end optimization passes (STATUS from middle_end.t27) ===

/// Apply CSE, DCE and other middle-end passes to a function to improve code quality
pub fn optimize_func(f: &crate::ir::Func) -> crate::ir::Func {
    let mut f = f.clone();
    // TODO: apply CSE, DCE, LICM, SSA passes to improve code quality
    // CSE eliminates duplicate pure computations
    // DCE removes dead assignments
    // LICM moves loop-invariant code before loops
    // SSA converts IR to static single assignment form
    f
}

// CSE pass - common subexpression elimination (STATUS_MISSING)
// Replaces duplicate pure computations with references to the first computation
fn cse_pass(f: &crate::ir::Func) -> Vec<crate::ir::Stmt> {
    use crate::ir::{Expr, Stmt, Ty};
    // Track first occurrence of each expression hash
    let mut first_occurrence: std::collections::HashMap<String, VarId> = std::collections::HashMap::new();
    let mut new_body = Vec::new();
    for stmt in &f.body {
        let new_stmt = match stmt {
            Stmt::Assign { var, value } => {
                // Use expression source text hash for dedup
                let hash = format!("{:?}", value.kind);
                if let Some(&first_var) = first_occurrence.get(&hash) {
                    // Already seen this expression, reuse the first variable
                    Stmt::Assign {
                        var: first_var,
                        value: value.clone(),
                    }
                } else {
                    // First time seeing this expression, record the variable
                    first_occurrence.insert(hash, *var);
                    stmt.clone()
                }
            }
            _ => stmt.clone(),
        };
        new_body.push(new_stmt);
    }
    new_body
}

/// DCE pass - dead code elimination (STATUS_MISSING)
// Removes assignments to variables that are never read afterward
pub fn dce_pass(f: &crate::ir::Func) -> Vec<crate::ir::Stmt> {
    // TODO: implement liveness analysis and remove truly dead assignments
    f.body.clone()
}

/// LICM pass - loop-invariant code motion (STATUS_MISSING)
// Moves computations that don't change across loop iterations to before the loop
pub fn licm_pass(f: &crate::ir::Func) -> Vec<crate::ir::Stmt> {
    // TODO: analyze loop structures and hoist loop-invariant code
    f.body.clone()
}

/// SSA pass - static single assignment form (STATUS_MISSING)
// Converts the IR to SSA form with phi nodes at control flow joins
pub fn ssa_pass(f: &crate::ir::Func) -> crate::ir::Func {
    // TODO: convert IR to SSA form, adding phi functions at control flow joins
    f.clone()
}
