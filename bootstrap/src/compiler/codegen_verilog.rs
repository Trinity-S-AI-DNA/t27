use super::*;

// ============================================================================
// Verilog Code Generator
// ============================================================================

/// #2988: the guard flags ONE loop owns.
///
/// Verilog has no `break` and no `continue`. The classic translation for a
/// target without a jump is a flag: set it where the jump was, test it
/// everywhere the jump would have skipped. `disable` is the other candidate and
/// this is deliberately NOT it -- `disable <block>` unwinds a named block, and
/// it cannot express `continue` at all without wrapping every iteration in a
/// block of its own.
///
/// A flag is only allocated when the body actually contains the statement that
/// sets it, so a loop with no jump emits byte for byte what it emitted before.
///
/// #2989, the `return` half, IS here now. `__t27_ret` already exists at
/// function scope (`gen_verilog_fn`) and is already set by every lowered
/// `return`; what was missing is that no loop tested it.
///
/// WHY THE SAME TERM DOES TWO DIFFERENT THINGS. `loop_cond()` feeds the slot
/// each shape uses as its real termination test, and the emitter has already
/// decided per shape which slot that is:
///
///   * a `while` the emitter could NOT bound (`while_literal_bound` returned
///     `None`) has no trip count, so the term goes in the Verilog `while (...)`
///     condition and STOPS THE LOOP. Without it a `return` on the branch that
///     advances neither bound means the loop cannot end at all.
///   * every other shape carries a bound this emitter wrote itself -- W700's
///     `__t27_fuel_N < <literal>`, `for`/`for_range`'s induction step -- so the
///     term rides the BODY and stops only the writes. Those loops terminate by
///     construction and their headers must stay static, which is what
///     `gen_verilog_for_stmt`'s own comment exists to protect.
///
/// Measured over the corpus: 61 sites take the condition, 23 take a body gate.
/// A commit saying this "stops the loop" is true of the 61 and false of the 23.
#[derive(Clone, Copy)]
pub(crate) struct LoopGuard {
    /// Drawn from `while_fuel_counter`, the same counter W700's `__t27_fuel_N`
    /// uses, so two loops in one module never declare the same name.
    pub(crate) id: u32,
    /// The body contains a `break` that binds to THIS loop.
    pub(crate) brk: bool,
    /// ... a `continue`.
    pub(crate) cnt: bool,
    /// #2989: the body contains a `return`. Unlike `brk`/`cnt` a `return`
    /// binds to EVERY enclosing loop, so this is decided with
    /// `subtree_has_return` -- which does NOT stop at a nested loop -- and not
    /// with `subtree_has_loop_exit`, which does. False in a clocked body and
    /// outside a function, the two places `__t27_ret` is never declared.
    pub(crate) ret: bool,
}

impl LoopGuard {
    /// The terms that stop the LOOP. `continue` is not one of them: it ends an
    /// iteration, not the loop.
    pub(crate) fn loop_cond(&self) -> String {
        let mut t: Vec<String> = Vec::new();
        if self.brk {
            t.push(format!("!__t27_brk_{}", self.id));
        }
        // #2989: a taken `return` ends the loop as well as the function. `brk`
        // is pushed first so a loop that only breaks keeps its exact bytes.
        //
        // NOT TESTED BY THE CORPUS: no loop today carries both a `brk`/`cnt`
        // term and this one, so a mutant swapping the two survives all 643
        // generated files. The unit test below is the only thing that pins it.
        if self.ret {
            t.push("!__t27_ret".to_string());
        }
        t.join(" && ")
    }

    /// True when this loop needs a `reg` of its own -- and therefore a NAMED
    /// block to declare it in, because Verilog-2001 allows a declaration only
    /// at the top of one.
    ///
    /// `ret` is deliberately NOT here and must never be. `__t27_ret` is
    /// declared once per function body (`gen_verilog_fn`) and is already in
    /// scope at every loop inside it, so a return-carrying loop needs no
    /// register. Adding `ret` would open a `begin : __t27_loop_N` that declares
    /// nothing AND draw an id from `while_fuel_counter`, renumbering every
    /// later `__t27_fuel_N` in the module -- exactly the churn `preset_id`
    /// exists to prevent.
    pub(crate) fn needs_block(&self) -> bool {
        self.brk || self.cnt
    }
}

pub struct VerilogCodegen {
    pub(crate) output: String,
    pub(crate) indent: u32,
    /// W700: makes each unrolled `while`'s fuel variable unique within a module.
    /// Two loops in one function would otherwise both declare `__t27_fuel`, and
    /// Verilog rejects the redeclaration -- turning a synthesis repair into a
    /// compile failure.
    pub(crate) while_fuel_counter: u32,
    /// #2988: the enclosing loops that own a guard flag, innermost LAST.
    /// A `break` needs to know which loop it binds to, and nothing else in this
    /// emitter carries that; the stack is the only new state the repair adds.
    pub(crate) loop_guards: Vec<LoopGuard>,
    pub(crate) module_name: String,
    pub(crate) current_fn_name: String,
    pub(crate) current_fn_return_type: String,
    // When true, top-level function-body local declarations have already been
    // hoisted to the top of the body block, so a direct-child StmtLocal must
    // emit only its assignment (Init phase), not a fresh `reg` declaration.
    pub(crate) hoist_fn_locals: bool,
    // When true, `StmtAssign` inside a function body emits a nonblocking
    // assignment (`<=`) instead of a blocking one, so a clocked `fn on_clock`
    // body lowers to correct sequential logic inside an `always @(posedge clk)`.
    pub(crate) clocked_nonblocking: bool,
    // Scalar module-level `var`s exposed as `output reg` data ports (only in a
    // clocked module -- one with an `on_clock` fn). Their body `reg` declaration
    // is suppressed because the ANSI port header already declares them.
    pub(crate) exposed_output_vars: std::collections::HashSet<String>,
    // Width of the parameters of the function currently being lowered, keyed by
    // parameter name. Populated in `gen_verilog_fn`. Used by `ExprCast` lowering
    // to skip a redundant truncation mask when the operand is a parameter that is
    // no wider than the cast target (a widening or same-width cast).
    pub(crate) param_widths: std::collections::HashMap<String, usize>,
    // W527: top-level struct declarations -> field names and types, for
    // packed-vector scalar-struct array lowering.
    pub(crate) struct_decls: std::collections::HashMap<String, Vec<(String, String)>>,
    // W527: function-local variable names -> declared type string, used to
    // resolve multi-dimensional array-of-struct indexing and field access.
    pub(crate) local_types: std::collections::HashMap<String, String>,
    // W528: module-level const/var names -> declared type string.
    pub(crate) module_types: std::collections::HashMap<String, String>,
    // W528: function parameter names -> declared type string.
    pub(crate) param_types: std::collections::HashMap<String, String>,
    // W533: top-level function names -> declared return type string, used to
    // resolve field access on scalar-struct function-call results.
    pub(crate) fn_return_types: std::collections::HashMap<String, String>,
    // W545: module-level const/var primitive scalar arrays that are stored as
    // packed vectors (key: name, value: (dims, elem_type)).  These are created
    // when the initializer is a function call returning the array; indexing is
    // lowered as bit-slices instead of unpacked array access.
    pub(crate) module_packed_primitive_arrays: std::collections::HashMap<String, (Vec<usize>, String)>,
    // W546: function-local primitive scalar arrays that are stored as packed
    // vectors.  The same bit-slice access path applies inside the function scope.
    pub(crate) local_packed_primitive_arrays: std::collections::HashMap<String, (Vec<usize>, String)>,
    // W530: when true, emit active test assertions for Icarus simulation
    // instead of commented-out placeholders.
    pub(crate) emit_test_assertions: bool,
    /// W653 (T74): how many failure checks the CURRENT test block actually
    /// emitted. The block's final verdict must depend on this, not on a flag
    /// set once at construction -- a block can hold statements and still lower
    /// zero checks, which is T45's shape reached by a different route.
    pub(crate) verilog_checks_emitted: usize,
    // W538: monotonic probe index for assert_eq VCD probes inside test blocks.
    pub(crate) probe_counter: usize,
    // W539: per-test-block probe metadata: (probe_name, width_bits, is_signed).
    // W540: extended to include an optional slice offset for multi-signal probes.
    pub(crate) probe_specs: Vec<(String, u32, bool, Option<u32>)>,
    // W553: pre-declared packed-vector temporaries for function calls that return
    // primitive scalar arrays. Key is the call expression text; value is the
    // generated temporary name. The associated packed width/signedness and array
    // info are stored in call_array_tmp_info.
    pub(crate) call_array_tmp_names: std::collections::HashMap<String, String>,
    pub(crate) call_array_tmp_info: std::collections::HashMap<String, (Vec<usize>, String, u32, bool)>,
    // W553: set of call-array temporaries already assigned in the current block.
    pub(crate) call_array_tmp_materialized: std::collections::HashSet<String>,
    // W557: while true, gen_verilog_expr substitutes pre-declared call temporaries
    // for raw ExprCall nodes. This is set only while emitting test/bench blocks.
    pub(crate) use_call_array_temps: bool,
    // W586: true while emitting the left-hand side of an assignment. Signed packed
    // slice expressions must not be wrapped with `$signed(...)` in lvalue position.
    pub(crate) in_lvalue: bool,
    // Restored from Wave Loop 455/458 (batch merge w420-w459 kept the call
    // sites but dropped these declarations, leaving master uncompilable).
    pub(crate) current_fn_name_original: String,
    pub(crate) let_tmp_counter: u32,
    pub(crate) local_arrays: std::collections::HashSet<String>,
    pub(crate) array_param_bindings: std::collections::HashMap<String, std::collections::HashMap<String, String>>,
    pub(crate) array_param_indices: std::collections::HashMap<String, std::collections::HashSet<usize>>,
    pub(crate) array_param_errors: std::collections::HashMap<String, String>,
    // Enums declared by a spec this one `use`s, as (enum, [(variant, value)]).
    // `Enum.variant` has always lowered to the identifier `Enum_variant`, and a
    // `localparam` was declared for it only when the enum was declared in the
    // SAME spec -- so an imported enum produced a reference with no
    // declaration, which no Verilog standard accepts. Populated only through
    // `Compiler::compile_verilog_at`, since resolving `use base::ops;` needs
    // the path of the spec being compiled and a source string does not carry
    // one. Empty everywhere else, which is exactly the old behaviour.
    pub(crate) imported_enums: Vec<(String, Vec<(String, String)>)>,
    pub(crate) imported_structs: Vec<(String, Vec<(String, String)>)>,
}

#[derive(Clone, Copy, PartialEq)]
pub(crate) enum LocalEmitPhase {
    Decl,
    Init,
    Full,
}

impl VerilogCodegen {
    pub fn new() -> Self {
        Self::with_options(false)
    }

    pub fn with_options(emit_test_assertions: bool) -> Self {
        Self {
            while_fuel_counter: 0,
            loop_guards: Vec::new(),
            output: String::new(),
            indent: 0,
            module_name: String::new(),
            current_fn_name: String::new(),
            current_fn_return_type: String::new(),
            hoist_fn_locals: false,
            clocked_nonblocking: false,
            exposed_output_vars: std::collections::HashSet::new(),
            param_widths: std::collections::HashMap::new(),
            struct_decls: std::collections::HashMap::new(),
            local_types: std::collections::HashMap::new(),
            module_types: std::collections::HashMap::new(),
            param_types: std::collections::HashMap::new(),
            fn_return_types: std::collections::HashMap::new(),
            module_packed_primitive_arrays: std::collections::HashMap::new(),
            local_packed_primitive_arrays: std::collections::HashMap::new(),
            emit_test_assertions,
            verilog_checks_emitted: 0,
            probe_counter: 0,
            probe_specs: Vec::new(),
            call_array_tmp_names: std::collections::HashMap::new(),
            call_array_tmp_info: std::collections::HashMap::new(),
            call_array_tmp_materialized: std::collections::HashSet::new(),
            use_call_array_temps: false,
            in_lvalue: false,
            current_fn_name_original: String::new(),
            let_tmp_counter: 0,
            local_arrays: std::collections::HashSet::new(),
            array_param_bindings: std::collections::HashMap::new(),
            array_param_indices: std::collections::HashMap::new(),
            array_param_errors: std::collections::HashMap::new(),
            imported_enums: Vec::new(),
            imported_structs: Vec::new(),
        }
    }

    /// Hand the backend the enums it reaches through `use`.
    ///
    /// Nothing is emitted for an enum the module never names; see
    /// `imported_enum_nodes`.
    /// #2275: imported structs join `struct_decls` so a `param.field` on an
    /// imported struct type resolves to a part-select instead of flattening to
    /// an unbound identifier. Local declarations always win: entries are only
    /// added for names the module does not declare itself.
    pub fn set_imported_structs(&mut self, structs: Vec<(String, Vec<(String, String)>)>) {
        self.imported_structs = structs;
    }

    pub fn set_imported_enums(&mut self, enums: Vec<(String, Vec<(String, String)>)>) {
        self.imported_enums = enums;
    }

    // Restored from Wave Loop 455 (same botched merge).
    pub(crate) fn is_simple_tuple_type(ty: &str) -> bool {
        ty.starts_with('(')
            && ty.ends_with(')')
            && !ty.contains(':')
            && !ty.is_empty()
    }

    // Restored from Wave Loop 455 (same botched merge).
    pub(crate) fn tuple_element_widths(ty: &str) -> Vec<u32> {
        if Self::is_simple_tuple_type(ty) {
            let inner = &ty[1..ty.len() - 1];
            if inner.is_empty() {
                return Vec::new();
            }
            inner
                .split(',')
                .map(|t| Self::type_to_width(t.trim()))
                .collect()
        } else {
            Vec::new()
        }
    }

    // Restored from Wave Loop 458 (batch merge w420-w459 dropped the definition
    // while keeping its call sites).
    pub(crate) fn type_is_float(ty: &str) -> bool {
        matches!(ty, "f32" | "f64")
    }

    /// Does this expression denote a Verilog `real` value?
    ///
    /// The multiply site in `gen_verilog_expr` routes EVERY `*` through
    /// `__mul_noop`, the shift-and-add ladder introduced by #741 so that
    /// synthesizable RTL carries no `*` operator (rule R-SI-1). The ladder is
    /// declared `function [63:0] __mul_noop; input [63:0] a; input [63:0] b;`
    /// -- integer ports -- so a float operand is ROUNDED before it is used:
    /// `__mul_noop(0.3, 10.0)` is 0 * 10 = 0, and `ewma_step` returns 5.0 where
    /// C, Rust, Zig and hand arithmetic all say 6.5.
    ///
    /// R-SI-1 governs synthesizable RTL. Verilog `real` is a simulation-only
    /// type that no synthesis flow accepts in the first place, so a real
    /// multiply is outside the rule's subject and may use the operator.
    ///
    /// Deliberately conservative: it answers from DECLARED types
    /// (`local_types` / `param_types`, the maps every other width-aware site in
    /// this backend already consults) and from float literals. An expression it
    /// cannot resolve is reported as not-real, which keeps the integer ladder --
    /// the behaviour that has shipped since #741.
    pub(crate) fn verilog_expr_is_real(&self, node: &Node) -> bool {
        match node.kind {
            // The decimal point is the whole signal. An earlier version of this
            // arm also tested `extra_kind == "float"`; nothing in the compiler
            // ever sets that string, so the disjunct could not fire -- a
            // condition invented rather than read, found by mutating the arm.
            NodeKind::ExprLiteral => {
                node.value.contains('.')
                    && node
                        .value
                        .trim_start_matches('-')
                        .starts_with(|c: char| c.is_ascii_digit())
            }
            NodeKind::ExprIdentifier => self
                .local_types
                .get(&node.name)
                .or_else(|| self.param_types.get(&node.name))
                .map(|t| Self::type_is_float(t.trim()))
                .unwrap_or(false),
            NodeKind::ExprCast => Self::type_is_float(node.extra_type.trim()),
            NodeKind::ExprCall => self
                .fn_return_types
                .get(&node.name)
                .map(|t| Self::type_is_float(t.trim()))
                .unwrap_or(false),
            NodeKind::ExprBinary | NodeKind::ExprUnary => {
                node.children.iter().any(|c| self.verilog_expr_is_real(c))
            }
            _ => false,
        }
    }

    // Restored from Wave Loop 455 (same botched merge).
    pub(crate) fn gen_verilog_let_destructuring(
        &mut self,
        lhs_tuple: &Node,
        rhs: &Node,
    ) {
        // W379: infer binding count and per-binding width from the LHS pattern.
        // W380: when a binding has no explicit type, try to infer its width from
        // the callee's tuple return type so mixed-width tuples lower correctly.
        let mut callee_return_type: Option<String> = None;
        if rhs.kind == NodeKind::ExprCall && !rhs.name.is_empty() {
            callee_return_type = self.fn_return_types.get(&rhs.name).cloned();
        }
        let tuple_widths: Vec<u32> = if let Some(ref rt) = callee_return_type {
            Self::tuple_element_widths(rt)
        } else {
            Vec::new()
        };

        let bindings: Vec<(String, u32)> = lhs_tuple
            .children
            .iter()
            .enumerate()
            .map(|(i, c)| {
                let name = Self::verilog_safe_identifier(&c.name,
                );
                let width = if !c.extra_type.is_empty() {
                    Self::type_to_width(&c.extra_type)
                } else if let Some(w) = tuple_widths.get(i).copied() {
                    w
                } else {
                    32u32
                };
                (name, width)
            })
            .collect();
        let tmp = Self::verilog_safe_identifier(
            &format!("_let_tmp_{}", self.let_tmp_counter),
        );
        self.let_tmp_counter += 1;
        let total_width: u32 = bindings.iter().map(|(_, w)| w).sum();

        // Declare the packed temporary and evaluate the RHS call into it.
        self.write_indent();
        self.write_line(&format!(
            "reg [{}:0] {}; // packed temporary for let destructuring",
            total_width.saturating_sub(1),
            tmp
        ));
        self.write_indent();
        self.write(&format!("{} = ", tmp));
        self.gen_verilog_expr(rhs);
        self.write_line(";");

        // Declare scalar regs and assign slices for each binding.
        let mut cursor = total_width;
        for (name, width) in bindings.iter() {
            let high = cursor.saturating_sub(1);
            let low = cursor.saturating_sub(*width);
            self.write_indent();
            self.write_line(&format!(
                "reg [{}:0] {};",
                width.saturating_sub(1),
                name
            ));
            self.write_indent();
            self.write_line(&format!("{} = {}[{}:{}];", name, tmp, high, low));
            cursor = low;
        }
    }

    pub(crate) fn sanitize_identifier(name: &str) -> String {
        name.replace('-', "_")
            .replace(|c: char| !c.is_alphanumeric() && c != '_', "_")
    }

    /// Verilog-2001 reserved keywords. If a user identifier collides with one,
    /// escape it with the \\identifier<space> form so it is treated as an
    /// ordinary identifier and not parsed as a keyword.
    pub(crate) fn verilog_keywords() -> &'static [&'static str] {
        &[
            "always", "and", "assign", "automatic", "begin", "buf", "bufif0", "bufif1",
            "case", "casex", "casez", "cell", "cmos", "config", "deassign", "default",
            "defparam", "design", "disable", "edge", "else", "end", "endcase", "endconfig",
            "endfunction", "endgenerate", "endmodule", "endprimitive", "endspecify",
            "endtable", "endtask", "event", "for", "force", "forever", "fork", "function",
            "generate", "genvar", "highz0", "highz1", "if", "ifnone", "incdir", "include",
            "initial", "inout", "input", "instance", "integer", "join", "large", "liblist",
            "library", "localparam", "macromodule", "medium", "module", "nand", "negedge",
            "nmos", "nor", "noshowcancelled", "not", "notif0", "notif1", "or", "output",
            "parameter", "pmos", "posedge", "primitive", "pull0", "pull1", "pulldown",
            "pullup", "pulsestyle_onevent", "pulsestyle_ondetect", "rcmos", "real", "realtime",
            "reg", "release", "repeat", "rnmos", "rpmos", "rtran", "rtranif0", "rtranif1",
            "scalared", "showcancelled", "signed", "small", "specify", "specparam", "strong0",
            "strong1", "supply0", "supply1", "table", "task", "time", "tran", "tranif0",
            "tranif1", "tri", "tri0", "tri1", "triand", "trior", "trireg", "unsigned", "use",
            "vectored", "wait", "wand", "weak0", "weak1", "while", "wire", "wor", "xnor", "xor",
            // W650: the list above is Verilog-2001, but every Icarus invocation
            // in this repository passes `-g2012`, where these are ALSO reserved.
            // 8 corpus specs declare identifiers named `priority`, `logic`,
            // `string` and friends, and iverilog rejects them with a bare
            // "syntax error". The keyword table was for the wrong language
            // VERSION -- a totality claim (T55) about the wrong universe. T63.
            "alias", "always_comb", "always_ff", "always_latch", "assert", "assume", "before",
            "bind", "bins", "binsof", "bit", "break", "byte", "chandle", "class", "clocking",
            "const", "constraint", "context", "continue", "cover", "covergroup", "coverpoint",
            "cross", "dist", "do", "endclass", "endclocking", "endgroup", "endinterface",
            "endpackage", "endprogram", "endproperty", "endsequence", "enum", "expect",
            "export", "extends", "extern", "final", "first_match", "foreach", "forkjoin",
            "iff", "ignore_bins", "illegal_bins", "import", "inside", "int", "interface",
            "intersect", "join_any", "join_none", "local", "logic", "longint", "matches",
            "modport", "new", "null", "package", "packed", "priority", "program", "property",
            "protected", "pure", "rand", "randc", "randcase", "randsequence", "ref", "restrict", "return",
            "sequence", "shortint", "shortreal", "solve", "static", "string", "struct",
            "super", "tagged", "this", "throughout", "timeprecision", "timeunit", "type",
            "typedef", "union", "unique", "var", "virtual", "void", "wait_order", "wildcard",
            "with", "within",
        ]
    }

    /// Escape identifiers that collide with Verilog keywords. Returns the
    /// escaped form \\name<space> when the name is a keyword, otherwise the
    /// original name. The trailing space is part of the escaped identifier
    /// syntax and must be preserved wherever the identifier is emitted.
    /// Normalize Rust/t27 integer literals embedded in element TEXT (the
    /// array-literal concat path works on raw source text, not AST nodes) to
    /// plain Verilog decimal: `0x20`/`0b1010` and `_` separators are illegal
    /// Verilog (t27#1948). Non-literal text (calls, idents) passes through.
    pub(crate) fn verilog_normalize_literal_text(txt: &str) -> String {
        let t = txt.trim();
        let clean: String = t.chars().filter(|&c| c != '_').collect();
        if let Some(hex) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
            if !hex.is_empty() && hex.chars().all(|c| c.is_ascii_hexdigit()) {
                if let Ok(n) = u128::from_str_radix(hex, 16) {
                    return n.to_string();
                }
            }
        } else if let Some(bin) = clean.strip_prefix("0b").or_else(|| clean.strip_prefix("0B")) {
            if !bin.is_empty() && bin.chars().all(|c| c == '0' || c == '1') {
                if let Ok(n) = u128::from_str_radix(bin, 2) {
                    return n.to_string();
                }
            }
        } else if !clean.is_empty() && clean.chars().all(|c| c.is_ascii_digit()) {
            return clean;
        }
        t.to_string()
    }

    pub(crate) fn verilog_safe_identifier(name: &str) -> String {
        // W664: a namespaced path reaches here as ONE identifier -- the parser
        // stores `Severity::Error` as a single `ExprIdentifier` whose name
        // contains `::`. The enum DECLARATION is already lowered correctly:
        //
        //     localparam ErrorCode_ParseError = 1000;
        //
        // but every USE site emitted `ErrorCode::ParseError`, which is not
        // Verilog and produced `syntax error` in 23 of the 444 specs that
        // generate. Declaration and use only ever disagreed on the separator.
        //
        // Done here rather than at the expression emitter because this is the
        // single chokepoint every identifier passes through -- the same reason
        // T118 moved keyword escaping to the final name. `::` cannot occur in a
        // legal Verilog identifier, so the substitution can never collide with
        // something that was already correct.
        let name = if name.contains("::") {
            std::borrow::Cow::Owned(name.replace("::", "_"))
        } else {
            std::borrow::Cow::Borrowed(name)
        };
        if Self::verilog_keywords().contains(&name.as_ref()) {
            format!("\\{} ", name)
        } else {
            name.into_owned()
        }
    }

    pub(crate) fn write(&mut self, s: &str) {
        self.output.push_str(s);
    }

    pub(crate) fn write_line(&mut self, s: &str) {
        self.write(s);
        self.write("\n");
    }

    pub(crate) fn indent(&mut self) {
        self.indent += 1;
    }

    pub(crate) fn dedent(&mut self) {
        if self.indent > 0 {
            self.indent -= 1;
        }
    }

    pub(crate) fn write_indent(&mut self) {
        for _ in 0..self.indent {
            self.write("    ");
        }
    }

    pub fn into_string(self) -> String {
        self.output
    }

    /// Map t27 type to Verilog type width. Returns bit width.
    pub(crate) fn type_to_width(ty: &str) -> u32 {
        // A type written through its module -- `gf16::GF16` -- matched no arm
        // and took the 32-bit default, so the SAME type was 16 bits bare and 32
        // bits qualified. Eight corpus specs spell it that way. Stripping the
        // qualifier can only turn the unknown-type default into a known width;
        // it cannot change an answer this table already gives.
        if let Some((_, last)) = ty.rsplit_once("::") {
            return Self::type_to_width(last.trim());
        }
        match ty {
            "bool" => 1,
            "u8" | "i8" => 8,
            "u16" | "i16" => 16,
            "u32" | "i32" => 32,
            "u64" | "i64" => 64,
            "usize" => 32,
            // W655 (T85): `f64` fell through to the 32-bit default and silently
            // narrowed to half its width. Named explicitly so the width is a
            // decision rather than a fallthrough.
            "f32" => 32,
            "f64" => 64,
            // The same fallthrough the `f64` line above was added to stop, and
            // this file already knew the answer: `HwType::GF16.hw_width()` is
            // 16 and `HwType::GF16.verilog_range()` is `[15:0]`, both with
            // passing tests -- while a GF16 function parameter reaching THIS
            // reader took `_ => 32` and was declared twice as wide.
            //
            // Two readers of one type, one of them green. Measured: `u16`
            // gives `input [15:0] x;`, `GF16` gave `input [31:0] x;`, and so
            // did `NoSuchTypeXY` -- the width was the unknown-type default,
            // not a decision about GF16.
            "GF16" | "gf16" => 16,
            _ => 32, // default width
        }
    }

    /// W703: one place that knows how a t27 integer literal spells its radix.
    ///
    /// `0x`/`0X` hex, `0b`/`0B` binary, `_` separators, plain decimal. Returns
    /// `None` for anything else -- including a malformed literal such as
    /// `0xT27B007`, whose `T` is not a hex digit.
    ///
    /// It exists because the conversion had been written twice and only one copy
    /// was complete: `gen_verilog_expr` converted, and the sized-literal path
    /// used by struct and array initializers emitted the raw text, producing
    /// `32'd0x8000`. Two emitters, one of them wrong, and nothing in the corpus
    /// distinguished them until a synthesis sweep did.
    pub(crate) fn literal_value(v: &str) -> Option<u128> {
        let clean: String = v.chars().filter(|&c| c != '_').collect();
        if let Some(hex) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
            return u128::from_str_radix(hex, 16).ok();
        }
        if let Some(bin) = clean.strip_prefix("0b").or_else(|| clean.strip_prefix("0B")) {
            return u128::from_str_radix(bin, 2).ok();
        }
        if !clean.is_empty() && clean.chars().all(|c| c.is_ascii_digit()) {
            return clean.parse::<u128>().ok();
        }
        None
    }

    /// W699: the width of an entry-point port, or `None` -- never a default.
    ///
    /// `type_to_width` ends in `_ => 32`, which is right for a local register
    /// whose declared type the rest of the lowering also treats as 32 bits, and
    /// WRONG for a module boundary, where the number becomes a contract with
    /// whatever is on the other side. A 512-bit value entering through a 32-bit
    /// port loses 15/16 of itself, and no stage downstream can tell.
    ///
    /// `[N]T` is accepted because N*width(T) is arithmetic. A slice is refused
    /// because its length is not in the type. `f64` is refused because 64 bits is
    /// its SIZE, not its ENCODING -- whether a float port carries raw IEEE bits
    /// or fixed point is a design decision this function does not get to make.
    pub(crate) fn entry_port_width(ty: &str) -> Option<u32> {
        let t = ty.trim();
        match t {
            "bool" => return Some(1),
            "u8" | "i8" => return Some(8),
            "u16" | "i16" => return Some(16),
            "u32" | "i32" | "usize" | "isize" => return Some(32),
            "u64" | "i64" => return Some(64),
            "trit" | "tri" => return Some(2),
            _ => {}
        }
        // `[N]T`
        if let Some(rest) = t.strip_prefix('[') {
            if let Some(close) = rest.find(']') {
                let count = rest[..close].trim();
                if !count.is_empty() && count.chars().all(|c| c.is_ascii_digit()) {
                    let n: u32 = count.parse().ok()?;
                    let inner = Self::entry_port_width(&rest[close + 1..])?;
                    return n.checked_mul(inner);
                }
            }
        }
        None
    }

    /// Map t27 type to Verilog signedness
    pub(crate) fn type_is_signed(ty: &str) -> bool {
        // W655 (T85): `f32`/`f64` were absent here, so a float lowered to an
        // UNSIGNED vector and every comparison against zero inverted. Measured:
        //   f(-1.0)      = 4294967295      the real -1.0 narrowed to [31:0]
        //   (-1.0 < 0.0) = 1               the real comparison is correct
        //   f(-1.0)<0.0  = 0               after narrowing, the sign is GONE
        // A float is signed; saying so removes the inversion. It does NOT make
        // the lowering float arithmetic -- see `f32` in `type_to_width`.
        matches!(ty, "i8" | "i16" | "i32" | "i64" | "f32" | "f64")
    }

    /// W532: total bit width of a scalar-struct field that may be a bare scalar
    /// or a fixed-size array of scalars (e.g. `[3]i16` -> 48).
    pub(crate) fn scalar_field_width(ty: &str) -> u32 {
        let trimmed = ty.trim();
        if let Some(close) = trimmed.find(']') {
            let inner = trimmed[1..close].trim();
            // W670: sound ONLY because `is_lowerable_scalar_struct` rejects a
            // field with EMPTY brackets, so no unsized slice reaches this
            // arithmetic. Verified: `struct Bad { data: []u8, n: u8 }` and a
            // holder containing `[4]Bad` are both UNSUPPORTED_ICARUS.
            // Widen that predicate and this line silently sizes an unsized
            // array as ONE element, moving every later field (T134). The
            // property is stated here because a soundness argument that
            // lives only in another function is a refactor away from being
            // wrong (T115).
            let count: u32 = inner.parse().unwrap_or(1);
            let base = trimmed[close + 1..].trim();
            count * Self::type_to_width(base)
        } else {
            Self::type_to_width(trimmed)
        }
    }

    /// W532: true if a scalar-struct field is signed (bare signed scalar or fixed-
    /// size array of signed scalars).
    pub(crate) fn scalar_field_is_signed(ty: &str) -> bool {
        let trimmed = ty.trim();
        let base = if let Some(close) = trimmed.find(']') {
            trimmed[close + 1..].trim()
        } else {
            trimmed
        };
        Self::type_is_signed(base)
    }

    /// W532: if `ty` is a fixed-size array of primitive scalars, return
    /// (count, element_width, signed).
    pub(crate) fn scalar_array_info(ty: &str) -> Option<(usize, u32, bool)> {
        let trimmed = ty.trim();
        let close = trimmed.find(']')?;
        let inner = trimmed[1..close].trim();
        let count: usize = inner.parse().ok()?;
        let base = trimmed[close + 1..].trim();
        if !Self::is_primitive_scalar_type(base) {
            return None;
        }
        Some((count, Self::type_to_width(base), Self::type_is_signed(base)))
    }

    /// W532: emit a single scalar value (literal or expression) as a Verilog
    /// expression string of the given width and signedness.
    pub(crate) fn emit_packed_scalar_value(&self,
        val: &Node,
        width: u32,
        signed: bool,
    ) -> String {
        // Helper: signed negative literal as a sized expression accepted by
        // Icarus (e.g. -16'sd2) so the result occupies exactly `width` bits.
        let signed_negative = |n: i128| {
            let abs = (-n) as u128;
            format!("-{}'sd{}", width, abs)
        };

        if val.kind == NodeKind::ExprLiteral {
            match val.value.as_str() {
                "true" => return "1'b1".to_string(),
                "false" => return "1'b0".to_string(),
                v => {
                    if signed {
                        if let Ok(n) = v.parse::<i128>() {
                            if n < 0 {
                                return signed_negative(n);
                            } else {
                                return format!("{}'sd{}", width, n.to_string());
                            }
                        }
                        if let Some(n) = Self::literal_value(v) {
                            return format!("{}'sd{}", width, n);
                        }
                        return format!("{}'sd{}", width, v);
                    }
                    // W703: normalise the RADIX here too.
                    //
                    // This site wrote the literal verbatim, so a spec constant
                    // `0x8000` inside a struct initializer became
                    //
                    //     localparam [127:0] SYS_CONFIG = {32'd8, 32'd0x8000, ...}
                    //
                    // and yosys answered `Invalid use of [a-fxz?] in decimal
                    // constant`. The main literal path (`gen_verilog_expr`) has
                    // converted hex and binary since it was written; this one --
                    // reached only from sized contexts such as struct and array
                    // initializers -- never did. One emitter fixed, its sibling
                    // missed: the T53 shape, which is why the repair is a SHARED
                    // helper rather than a second copy of the conversion.
                    if let Some(n) = Self::literal_value(v) {
                        return format!("{}'d{}", width, n);
                    }
                    return format!("{}'d{}", width, v);
                }
            }
        }

        // Unary minus on a numeric literal is common for negative initializers
        // and is not parsed as a single ExprLiteral in t27.
        if signed
            && val.kind == NodeKind::ExprUnary
            && val.extra_op.trim() == "-"
            && val.children.len() == 1
            && val.children[0].kind == NodeKind::ExprLiteral
        {
            let v = val.children[0].value.as_str();
            if let Ok(n) = v.parse::<i128>() {
                return signed_negative(-n);
            }
        }

        let mut buf = String::new();
        self.collect_expr_text(val, &mut buf);
        // W583: non-literal expressions inside packed concatenations need an
        // explicit width context. SystemVerilog `width'(expr)` gives the
        // expression a self-determined size of exactly `width` bits, which
        // prevents Icarus/Yosys from reporting "indefinite width" in a
        // concatenation. For signed fields the result is then reinterpreted with
        // $signed so the packed bits represent a two's-complement value.
        if signed {
            format!("$signed({}'({}))", width, buf)
        } else {
            format!("{}'({})", width, buf)
        }
    }

    /// W532: emit the value for one scalar-struct field (bare scalar or fixed-
    /// size scalar array) as a Verilog expression string suitable for a packed
    /// concatenation.
    pub(crate) fn emit_packed_struct_field_value(&self,
        val: &Node,
        ftype: &str,
    ) -> String {
        if let Some((count, elem_w, signed)) = Self::scalar_array_info(ftype) {
            if val.kind == NodeKind::ExprArrayLiteral {
                let mut parts = Vec::new();
                for elem in val.children.iter().take(count) {
                    parts.push(
                        self.emit_packed_scalar_value(elem, elem_w, signed),
                    );
                }
                while parts.len() < count {
                    parts.push(format!("{}'d0", elem_w));
                }
                // Verilog concatenation is MSB-first; t27 element [0] is LSB.
                parts.reverse();
                return format!("{{{}}}", parts.join(", "));
            }
            return format!("{}'d0", count as u32 * elem_w);
        }
        let fwidth = Self::scalar_field_width(ftype);
        let signed = Self::scalar_field_is_signed(ftype);
        self.emit_packed_scalar_value(val, fwidth, signed)
    }

    /// W532: emit a scalar array-literal element (primitive scalar or scalar
    /// struct) as a Verilog expression string for a packed concatenation.
    pub(crate) fn emit_packed_array_element_value(&self,
        val: &Node,
        elem_type: &str,
    ) -> String {
        if self.struct_decls.contains_key(elem_type) {
            let mut buf = String::new();
            self.collect_expr_text(val, &mut buf);
            return buf;
        }
        let width = Self::type_to_width(elem_type.trim());
        let signed = Self::type_is_signed(elem_type.trim());
        self.emit_packed_scalar_value(val, width, signed)
    }

    /// W459: recursively collect `ExprCall` nodes under `node` whose callee name
    /// matches `name`. Used to discover array-parameter call sites inside
    /// test/invariant/bench blocks as well as module-level statements.
    pub(crate) fn collect_expr_calls<'n>(node: &'n Node, name: &str, out: &mut Vec<&'n Node>) {
        if node.kind == NodeKind::ExprCall && node.name == name {
            out.push(node);
        }
        for child in &node.children {
            Self::collect_expr_calls(child, name, out);
        }
    }

    /// Format a Verilog range declaration like [31:0]
    pub(crate) fn range_decl(width: u32) -> String {
        // A width of 0 is not a narrow signal; it is `field_type_width`'s poison
        // value arriving here, and `width - 1` has no case for it. What that
        // produced depended on a build flag, and CI builds the quiet one:
        //
        //   debug   (overflow-checks on)   panic, "subtract with overflow"
        //   release (overflow-checks off)  `[4294967295:0]`, exit 0, no stderr
        //
        // Ten specs emitted a four-billion-bit range past every green gate
        // (#2566). `struct CoverPoint { name: &str, condition: &str, clock:
        // &str, description: &str }` is the shape: a string field contributes 0
        // by design -- correct in a MIXED struct, where the other fields carry
        // the width -- and there is no other field.
        //
        // Clamped rather than refused. Making such a struct non-lowerable was
        // tried first and cost 17 new elaboration errors in `hir`: the
        // non-lowerable path declares per-field registers at some sites and not
        // at function locals, so `result.assign_count` emitted a reference to a
        // `result_assign_count` that nothing declares. Elaboration errors
        // measured, not guessed: 176 before, 193 after, on the same iverilog.
        //
        // A 1-bit placeholder for a type that occupies no bits keeps every
        // packing and slicing path exactly as it was -- there are no field
        // offsets to disturb, since every field is zero-width -- and emits a
        // legal declaration instead of an impossible one.
        if width <= 1 {
            String::new()
        } else {
            format!("[{}:0]", width - 1)
        }
    }

    /// W528/W533: total packed bit width of any t27 type. Multi-dimensional
    /// arrays of scalar structs and bare scalar structs are expanded into a
    /// packed-vector width; primitive arrays (and all other types) preserve the
    /// legacy scalar width so existing parameter/return signatures stay stable.
    pub(crate) fn packed_width(&self, ty: &str) -> u32 {
        let t = ty.trim();
        if t.starts_with('(') && t.ends_with(')') && t.contains(',') {
            // Tuple type `(T, U, ...)`: packed width is the sum of element widths.
            let inner = &t[1..t.len() - 1];
            return inner.split(',').map(|e| self.packed_width(e.trim())).sum();
        }
        if let Some((dims, elem_type)) = Self::parse_array_type(ty) {
            if self.is_lowerable_scalar_struct_type(&elem_type) {
                let elem_w = self.element_width(&elem_type) as u32;
                return dims.iter().fold(elem_w, |acc, d| acc * (*d as u32));
            }
            // W545: primitive scalar arrays (e.g. [3]u8) are lowered as a single
            // packed vector whose width is the product of dimensions and element
            // width.  This aligns function return declarations with the packed
            // concatenation emitted for array literals.
            if Self::is_primitive_scalar_type(&elem_type) {
                let elem_w = Self::type_to_width(&elem_type);
                return dims.iter().fold(elem_w, |acc, d| acc * (*d as u32));
            }
        }
        if self.is_lowerable_scalar_struct_type(ty) {
            return self.element_width(&Self::base_type_name(ty));
        }
        Self::type_to_width(ty)
    }

    /// W528/W533: signedness of the packed representation of a t27 type. Scalar
    /// structs and scalar-struct arrays are emitted as unsigned packed vectors;
    /// primitive arrays keep the scalar signedness of their element type;
    /// non-array types keep their original signedness.
    pub(crate) fn packed_signed(&self, ty: &str) -> bool {
        if let Some((_dims, elem_type)) = Self::parse_array_type(ty) {
            if self.is_lowerable_scalar_struct_type(&elem_type) {
                return false;
            }
            return Self::type_is_signed(&elem_type);
        }
        if self.is_lowerable_scalar_struct_type(ty) {
            return false;
        }
        Self::type_is_signed(ty)
    }

    /// W553/W557: if `node` is a function call whose return type is a primitive
    /// scalar (including fixed-size scalar arrays), return a temporary descriptor
    /// and a stable textual key for the call.
    pub(crate) fn call_returning_cse_value_info(
        &self,
        node: &Node,
    ) -> Option<(String, Vec<usize>, String, u32, bool)> {
        if node.kind != NodeKind::ExprCall {
            return None;
        }
        let ret_ty = self.fn_return_types.get(&node.name)?;
        let mut key = String::new();
        self.collect_expr_text(node, &mut key);
        if Self::is_primitive_scalar_type(ret_ty) {
            let width = Self::type_to_width(ret_ty);
            let signed = Self::type_is_signed(ret_ty);
            return Some((key, Vec::new(), ret_ty.to_string(), width, signed));
        }
        // W560: packed scalar-struct returns are also lowerable to a single packed
        // vector and can be shared across sites via the call-CSE temporary.
        if self.is_lowerable_scalar_struct_type(ret_ty)
            && Self::parse_array_type(ret_ty).is_none()
        {
            let width = self.packed_width(ret_ty);
            let signed = self.packed_signed(ret_ty);
            return Some((
                key,
                Vec::new(),
                Self::base_type_name(ret_ty),
                width,
                signed,
            ));
        }
        // W563: arrays of lowerable packed scalar structs are treated like packed
        // primitive scalar arrays: one temporary per call, indexed by element/field.
        let (dims, elem_type) = Self::parse_array_type(ret_ty)?;
        if Self::is_primitive_scalar_type(&elem_type)
            || self.is_lowerable_scalar_struct_type(&elem_type)
        {
            let width = self.packed_width(ret_ty);
            let signed = self.packed_signed(ret_ty);
            return Some((key, dims, elem_type, width, signed));
        }
        None
    }

    /// W553/W556: recursively scan an expression subtree and pre-declare
    /// packed-vector temporaries for any primitive-scalar-array value returned by a
    /// function call, whether indexed or used as a whole-array value.
    /// Declarations are emitted in `probe_prelude` before any procedural statement.
    pub(crate) fn predeclare_call_array_tmps(
        &mut self,
        node: &Node,
        block_name: &str,
    ) {
        // If this is an index expression rooted at a function call, register a
        // temporary for the call's packed return value.
        if node.kind == NodeKind::ExprIndex {
            let mut base = node;
            while base.kind == NodeKind::ExprIndex {
                base = match base.children.first() {
                    Some(c) => c,
                    None => break,
                };
            }
            if base.kind == NodeKind::ExprCall {
                if let Some((key, dims, elem_type, width, signed)) =
                    self.call_returning_cse_value_info(base)
                {
                    if !self.call_array_tmp_names.contains_key(&key) {
                        let tmp_name = format!(
                            "_t27_call_tmp_{}_{}",
                            Self::sanitize_identifier(block_name),
                            self.call_array_tmp_names.len()
                        );
                        self.call_array_tmp_names.insert(key.clone(), tmp_name.clone());
                        self.call_array_tmp_info
                            .insert(tmp_name, (dims, elem_type, width, signed));
                    }
                }
            }
        }
        // W556/W557: a bare function call whose return type is a primitive scalar
        // or scalar array also needs a packed-vector / scalar temporary so the
        // same value can be used at multiple sites in one block.
        if node.kind == NodeKind::ExprCall {
            if let Some((key, dims, elem_type, width, signed)) =
                self.call_returning_cse_value_info(node)
            {
                if !self.call_array_tmp_names.contains_key(&key) {
                    let tmp_name = format!(
                        "_t27_call_tmp_{}_{}",
                        Self::sanitize_identifier(block_name),
                        self.call_array_tmp_names.len()
                    );
                    self.call_array_tmp_names.insert(key.clone(), tmp_name.clone());
                    self.call_array_tmp_info
                        .insert(tmp_name, (dims, elem_type, width, signed));
                }
            }
        }
        // Do NOT recurse into loop bodies: a call there runs per iteration and
        // may depend on the loop variable, so it must be emitted inline each
        // pass, never hoisted into one loop-invariant temporary (t27#1948).
        if matches!(
            node.kind,
            NodeKind::StmtForRange | NodeKind::StmtWhile | NodeKind::StmtFor
        ) {
            return;
        }
        for child in &node.children {
            self.predeclare_call_array_tmps(child, block_name);
        }
    }

    /// W553/W557: emit the temporary assignment for a call returning a primitive
    /// scalar or scalar array if it has not already been materialized in this
    /// block.
    pub(crate) fn materialize_call_array_tmp(
        &mut self,
        call_node: &Node,
    ) {
        let Some((key, _dims, _elem_type, _width, _signed)) =
            self.call_returning_cse_value_info(call_node)
        else {
            return;
        };
        let Some(tmp_name) = self.call_array_tmp_names.get(&key).cloned() else {
            return;
        };
        if self.call_array_tmp_materialized.contains(&tmp_name) {
            return;
        }
        let mut call_text = String::new();
        self.collect_expr_text(call_node, &mut call_text);
        self.write_indent();
        self.write_line(&format!("{} = {};", tmp_name, call_text),
        );
        self.call_array_tmp_materialized.insert(tmp_name);
    }

    /// W557: enable call-temporary substitution while emitting a test/bench
    /// block, then disable it again so synthesizable code paths keep raw calls.
    pub(crate) fn with_call_array_temps_enabled<F, R>(&mut self,
        f: F,
    ) -> R
    where
        F: FnOnce(&mut Self) -> R,
    {
        self.use_call_array_temps = true;
        let result = f(self);
        self.use_call_array_temps = false;
        result
    }

    /// W553/W556: recursively scan an expression and materialize every
    /// packed-vector temporary that backs a function-call-return array value,
    /// whether indexed or used as a whole-array value.
    pub(crate) fn materialize_call_array_tmps_in_expr(
        &mut self,
        node: &Node,
    ) {
        if node.kind == NodeKind::ExprIndex {
            let mut base = node;
            while base.kind == NodeKind::ExprIndex {
                base = match base.children.first() {
                    Some(c) => c,
                    None => break,
                };
            }
            if base.kind == NodeKind::ExprCall {
                self.materialize_call_array_tmp(base);
            }
        }
        // W556: materialize the temporary for a bare call returning a primitive
        // scalar array before the statement that uses it.
        if node.kind == NodeKind::ExprCall {
            self.materialize_call_array_tmp(node);
        }
        for child in &node.children {
            self.materialize_call_array_tmps_in_expr(child);
        }
    }

    /// W539: infer the scalar bit width and signedness of an expression in the
    /// Icarus-lowerable subset. Returns None for non-scalar or unresolvable
    /// expressions (structs, arrays, strings, etc.).
    /// W565: emit one operand of a signed-aware ordered comparison. A signed
    /// operand is wrapped in `$signed(...)` (Verilog sign-extends it into the
    /// wider signed comparison context); an unsigned operand is zero-extended by
    /// one bit and reinterpreted as signed, `$signed({1'b0, ...})`, so its value
    /// stays non-negative and the comparison follows C integer-promotion rules.
    pub(crate) fn emit_verilog_signed_rel_operand(&mut self, node: &Node, is_signed: bool) {
        if is_signed {
            self.write("$signed(");
            self.gen_verilog_expr(node);
            self.write(")");
        } else {
            self.write("$signed({1'b0, ");
            self.gen_verilog_expr(node);
            self.write("})");
        }
    }

    pub(crate) fn expr_width_signed(&self, node: &Node) -> Option<(u32, bool)> {
        match node.kind {
            NodeKind::ExprLiteral => {
                // Booleans are scalar; numeric literals default to the width of
                // their inferred type when the literal carries an explicit type
                // annotation, otherwise to the platform int width.
                let lit = node.value.as_str();
                if lit == "true" || lit == "false" {
                    return Some((1, false));
                }
                let ty = node.extra_type.as_str();
                if !ty.is_empty() {
                    return Some((Self::type_to_width(ty), Self::type_is_signed(ty)));
                }
                // Untyped integer literal: default to 32-bit signed (matches
                // the Verilog expression context).
                Some((32, true))
            }
            NodeKind::ExprIdentifier => {
                let ty = self.local_types.get(&node.name)
                    .or_else(|| self.param_types.get(&node.name))
                    .or_else(|| self.module_types.get(&node.name))?;
                // Primitive scalar identifiers are probe-able as before.
                if Self::is_primitive_scalar_type(ty) {
                    Some((Self::type_to_width(ty), Self::type_is_signed(ty)))
                } else if self.is_lowerable_scalar_struct_type(ty)
                    || Self::is_primitive_array_type(ty)
                {
                    // W541/W555/W564: lowerable packed scalar structs, arrays of
                    // scalar structs, and primitive scalar arrays all lower to a
                    // single packed vector that can be probed / compared directly.
                    Some((self.packed_width(ty), self.packed_signed(ty)))
                } else {
                    None
                }
            }
            NodeKind::ExprCall => {
                // Parameterless function calls whose return type is scalar, a
                // lowerable packed scalar struct (W540 wide probe path), or a
                // primitive scalar array (W555 whole-array bench assert_eq), or
                // a packed 1-D array of lowerable scalar structs (W564).
                let ret_ty = self.fn_return_types.get(&node.name)?;
                if Self::is_primitive_scalar_type(ret_ty) {
                    Some((Self::type_to_width(ret_ty), Self::type_is_signed(ret_ty)))
                } else if self.is_lowerable_scalar_struct_type(ret_ty) {
                    // W564: this also covers arrays of scalar structs because
                    // packed_width folds array dimensions into the total width.
                    Some((self.packed_width(ret_ty), self.packed_signed(ret_ty)))
                } else if Self::is_primitive_array_type(ret_ty) {
                    Some((self.packed_width(ret_ty), self.packed_signed(ret_ty)))
                } else {
                    None
                }
            }
            NodeKind::ExprFieldAccess => {
                if node.children.is_empty() {
                    return None;
                }
                let child = &node.children[0];
                // W527/W533/W586: field access on packed scalar struct or array
                // element. The base may be a bare identifier or a chain of
                // ExprIndex nodes for multi-dimensional array access.
                let base_name = match child.kind {
                    NodeKind::ExprIdentifier => child.name.clone(),
                    NodeKind::ExprIndex => {
                        let mut current = child;
                        while current.kind == NodeKind::ExprIndex {
                            current = match current.children.first() {
                                Some(c) => c,
                                None => return None,
                            };
                        }
                        if current.kind == NodeKind::ExprIdentifier {
                            current.name.clone()
                        } else {
                            return None;
                        }
                    }
                    _ => return None,
                };
                let local_ty = self.local_types.get(&base_name)
                    .or_else(|| self.param_types.get(&base_name))
                    .or_else(|| self.module_types.get(&base_name))?;
                let base_ty = Self::base_type_name(local_ty);
                let struct_name = if self.is_lowerable_scalar_struct_type(local_ty) {
                    base_ty
                } else if Self::parse_array_type(local_ty).is_some()
                    && self.is_lowerable_scalar_struct_type(&base_ty)
                {
                    base_ty
                } else {
                    return None;
                };
                let fields = self.struct_decls.get(&struct_name)?;
                let ftype = fields.iter()
                    .find(|(n, _)| n == &node.name)
                    .map(|(_, t)| t.clone())?;
                if Self::is_primitive_scalar_type(&ftype) {
                    Some((Self::type_to_width(&ftype), Self::type_is_signed(&ftype)))
                } else {
                    Self::scalar_array_info(&ftype)
                        .map(|(count, w, signed)| (count as u32 * w, signed))
                }
            }
            NodeKind::ExprIndex => {
                if node.children.len() < 2 {
                    return None;
                }
                // Try to resolve the base as a primitive scalar array.
                let mut current = &node.children[0];
                while current.kind == NodeKind::ExprIndex {
                    current = current.children.first()?;
                }
                if current.kind == NodeKind::ExprCall {
                    // W553: indexing the packed primitive scalar array returned by a
                    // function call (e.g. seq()[0]).
                    if let Some((_key, _dims, elem_type, _width, _signed)) =
                        self.call_returning_cse_value_info(current)
                    {
                        return Some((
                            Self::type_to_width(&elem_type),
                            Self::type_is_signed(&elem_type),
                        ));
                    }
                    return None;
                }
                if current.kind != NodeKind::ExprIdentifier {
                    return None;
                }
                let local_ty = self.local_types.get(&current.name)
                    .or_else(|| self.param_types.get(&current.name))
                    .or_else(|| self.module_types.get(&current.name))?;
                if let Some((_, elem_type)) = Self::parse_array_type(local_ty) {
                    if Self::is_primitive_scalar_type(&elem_type) {
                        return Some((
                            Self::type_to_width(&elem_type),
                            Self::type_is_signed(&elem_type),
                        ));
                    }
                }
                // Scalar-struct array field element access: base is a field
                // access, the field is a fixed-size scalar array.
                if node.children[0].kind == NodeKind::ExprFieldAccess {
                    if let Some(info) = self.field_scalar_array_info(&node.children[0]
                    ) {
                        return Some((info.1, info.2));
                    }
                }
                None
            }
            NodeKind::ExprBinary => {
                if node.children.len() < 2 {
                    return None;
                }
                let op = node.extra_op.as_str();
                // Logical operators return bool (1 bit unsigned).
                if matches!(op, "&&" | "||" | "and" | "or") {
                    return Some((1, false));
                }
                if matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=") {
                    return Some((1, false));
                }
                // Arithmetic / bitwise operators inherit width/sign from the
                // left operand when both operands are scalar; otherwise fall back.
                let left = self.expr_width_signed(&node.children[0])?;
                let right = self.expr_width_signed(&node.children[1])?;
                // Result width is the max operand width for non-shift ops.
                if matches!(op, "<<" | ">>") {
                    // Shift result width equals the left operand width.
                    return Some(left);
                }
                let width = left.0.max(right.0);
                let signed = left.1 || right.1;
                Some((width, signed))
            }
            NodeKind::ExprUnary => {
                if node.children.is_empty() {
                    return None;
                }
                let op = node.extra_op.as_str();
                let child = self.expr_width_signed(&node.children[0])?;
                // Logical negation returns bool.
                if op == "!" || op == "not" {
                    return Some((1, false));
                }
                // Bitwise/arithmetic negation preserves width/sign.
                Some(child)
            }
            NodeKind::ExprCast => {
                if node.children.is_empty() {
                    return None;
                }
                let base_ty = node
                    .extra_type
                    .split('[')
                    .next()
                    .unwrap_or("")
                    .to_string();
                let width = Self::type_to_width(&base_ty);
                let signed = Self::type_is_signed(&base_ty);
                Some((width, signed))
            }
            NodeKind::ExprArrayLiteral => {
                // W555/W564: a primitive scalar array literal or a lowerable packed
                // scalar-struct array literal has the packed width of its element
                // type times all dimensions.
                let elem = node.extra_type.trim();
                let dims: Vec<usize> = node.extra_size.split("][")
                    .filter_map(|s| s.parse().ok())
                    .collect();
                let dims_count = node.extra_size.split("][").count();
                if !dims.is_empty()
                    && dims.len() == dims_count
                    && (Self::is_primitive_scalar_type(elem)
                        || self.is_lowerable_scalar_struct_type(elem))
                {
                    let ty = format!("[{}]{}", node.extra_size, elem);
                    Some((self.packed_width(&ty), self.packed_signed(&ty)))
                } else {
                    None
                }
            }
            NodeKind::ExprSwitch => {
                // Result type is the type of any case result; use the first one.
                node.children.get(1)
                    .and_then(|c| self.expr_width_signed(c))
            }
            NodeKind::ExprStructLit => {
                // A literal of a lowerable packed scalar struct has the packed
                // vector width of that struct (W540 wide probe path).
                let ty = node.extra_type.as_str();
                let struct_name = if !ty.is_empty() {
                    ty.to_string()
                } else {
                    node.name.clone()
                };
                if self.is_lowerable_scalar_struct_type(&struct_name) {
                    Some((self.element_width(&struct_name), false))
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    /// W539: helper to extract (count, element_width, signed) for a scalar-array
    /// field inside a scalar struct, given a field-access expression node.
    pub(crate) fn field_scalar_array_info(
        &self,
        field_access: &Node,
    ) -> Option<(usize, u32, bool)> {
        if field_access.kind != NodeKind::ExprFieldAccess || field_access.children.is_empty() {
            return None;
        }
        let child = &field_access.children[0];
        let base_name = match child.kind {
            NodeKind::ExprIdentifier => child.name.clone(),
            NodeKind::ExprIndex => {
                let mut current = child;
                while current.kind == NodeKind::ExprIndex {
                    current = match current.children.first() {
                        Some(c) => c,
                        None => return None,
                    };
                }
                if current.kind == NodeKind::ExprIdentifier {
                    current.name.clone()
                } else {
                    return None;
                }
            }
            _ => return None,
        };
        let local_ty = self.local_types.get(&base_name)
            .or_else(|| self.param_types.get(&base_name))
            .or_else(|| self.module_types.get(&base_name))?;
        let base_ty = Self::base_type_name(local_ty);
        let struct_name = if self.is_lowerable_scalar_struct_type(local_ty) {
            base_ty
        } else if Self::parse_array_type(local_ty).is_some()
            && self.is_lowerable_scalar_struct_type(&base_ty)
        {
            base_ty
        } else {
            return None;
        };
        let fields = self.struct_decls.get(&struct_name)?;
        let ftype = fields.iter()
            .find(|(n, _)| n == &field_access.name)
            .map(|(_, t)| t.clone())?;
        Self::scalar_array_info(&ftype)
    }

    /// W527: parse a t27 array type string like "[2][3]Pt" into a list of
    /// dimension sizes and the element type name. Returns None for malformed or
    /// non-array types.
    pub(crate) fn parse_array_type(ty: &str) -> Option<(Vec<usize>, String)> {
        let trimmed = ty.trim();
        // Rust-style `[T; N]`: the whole packed-array machinery (widths,
        // literals, indexing) keys off this parser, and it only understood
        // the legacy `[N]T` spelling -- every `[u32; 4]` fn param lowered as
        // a single 32-bit input (t27#1948 tail).
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            let inner = &trimmed[1..trimmed.len() - 1];
            if let Some(semi) = inner.rfind(';') {
                let elem = inner[..semi].trim();
                let size_txt = inner[semi + 1..].trim();
                if let Ok(size) = size_txt.parse::<usize>() {
                    if !elem.is_empty() && !elem.contains(';') {
                        return Some((vec![size], elem.to_string()));
                    }
                }
            }
        }
        let mut rest = trimmed;
        let mut dims = Vec::new();
        while rest.starts_with('[') {
            let close = rest.find(']')?;
            let inner = rest[1..close].trim();
            let size: usize = inner.parse().ok()?;
            dims.push(size);
            rest = rest[close + 1..].trim();
        }
        if dims.is_empty() || rest.is_empty() {
            return None;
        }
        Some((dims, rest.to_string()))
    }

    /// W533: strip array brackets from a type string, returning the base type
    /// name. For non-array types the input is returned unchanged.
    pub(crate) fn base_type_name(ty: &str) -> String {
        let trimmed = ty.trim();
        if let Some((_, elem)) = Self::parse_array_type(trimmed) {
            return elem;
        }
        trimmed.to_string()
    }

    /// W681: the single depth bound shared by the lowerability predicate and the
    /// width computation. `field_type_width` and `packed_struct_width` recurse
    /// once EACH per nesting level, so a cap of 8 admits four levels of nesting;
    /// the predicate therefore counts `depth * 2` to stay in step.
    pub(crate) const DEPTH_CAP: u32 = 8;

    /// W671: width of one field's type, consulting `struct_decls` for a nested
    /// struct instead of falling back to `type_to_width`'s default of 32.
    ///
    /// W667 accepted nested structs and the safety test caught the consequence
    /// immediately: `struct Cfg { width: usize, depth: u8, inner: Inner }` was
    /// reported as **72** bits rather than 56, because `Inner` (a real 16 bits)
    /// was sized at the unknown-type default. Every field after the nested one
    /// would then be sliced from the wrong offset. The acceptance was reverted
    /// and the width computation named as the prerequisite (T132).
    ///
    /// This is that prerequisite. `depth` bounds the walk so a struct that
    /// transitively contains itself cannot loop; such a type has no finite
    /// packed width and 0 is returned, which the callers surface as a width of
    /// zero rather than a plausible wrong number.
    /// #2241/#2425: a `&str` field has NO hardware representation. Until now one
    /// such field made the whole struct unlowerable, so every NUMERIC field of it
    /// became unaddressable too -- measured across the corpus: 100 of 438 structs
    /// are blocked this way while all their other fields are primitive scalars.
    ///
    /// Strings are therefore packed at ZERO width and skipped when accumulating
    /// offsets. This cannot shift any existing layout, because a struct with a
    /// string field does not lower today at all; and READING a string field stays
    /// exactly as broken as it is now (it flattens to an unbound name), which is
    /// the honest outcome for a value hardware cannot hold.
    pub(crate) fn is_string_field_type(ty: &str) -> bool {
        let t = ty.trim();
        t == "str" || t == "&str" || t.starts_with("&str") || t.starts_with("[]u8")
    }

    pub(crate) fn field_type_width(&self, ty: &str, depth: u32) -> u32 {
        // W681: 0 is a POISON value, not a width.
        //
        // Measured before this comment existed: a five-level chain of
        // `struct Ln { p: [4]L(n-1), n: u8 }` reported **2,728** bits where the
        // arithmetic gives 10,920. The guard fired, this function returned 0,
        // and `packed_struct_width`'s `sum()` swallowed it -- so the struct was
        // declared at a plausible-looking width that is wrong, and every field
        // after the over-deep one is sliced from the wrong bits.
        //
        // That is the T134 shape again: a default that is never obviously wrong.
        // The repair is not a larger cap; it is that
        // `is_lowerable_scalar_struct_d` must refuse any struct this function
        // cannot size, so the failure is loud. Both guards now use DEPTH_CAP so
        // they cannot drift apart.
        if depth > Self::DEPTH_CAP {
            return 0;
        }
        let t = ty.trim();
        if Self::is_string_field_type(t) {
            return 0;
        }
        if let Some(close) = t.find(']') {
            let inner = t[1..close].trim();
            // Unsized slices are rejected by `is_lowerable_scalar_struct`
            // (T134); if one reaches here the width is genuinely unknown.
            let Ok(count) = inner.parse::<u32>() else {
                return 0;
            };
            let base = t[close + 1..].trim();
            return count * self.field_type_width(base, depth + 1);
        }
        if self.struct_decls.contains_key(t) {
            return self.packed_struct_width(t, depth + 1);
        }
        Self::type_to_width(t)
    }

    /// W671: total packed width of a struct, summing `field_type_width`.
    pub(crate) fn packed_struct_width(&self, name: &str, depth: u32) -> u32 {
        if depth > Self::DEPTH_CAP {
            return 0;
        }
        let Some(fields) = self.struct_decls.get(name) else {
            return 0;
        };
        fields
            .iter()
            .map(|(_, ft)| self.field_type_width(ft, depth))
            .sum()
    }

    /// W527: total bit width of a scalar struct element, or of a primitive
    /// element type. Fixed-size scalar-array fields are counted as
    /// `width * count`.
    pub(crate) fn element_width(&self,
        elem_type: &str,
    ) -> u32 {
        // W671: delegated so a nested struct field is sized by its own packed
        // width rather than type_to_width's default of 32. The inline loop this
        // replaces produced 72 bits for a 56-bit struct (T132).
        if self.struct_decls.contains_key(elem_type) {
            return self.packed_struct_width(elem_type, 0);
        }
        Self::type_to_width(elem_type)
    }

    /// W527: for a scalar struct, return the bit offset (from the LSB of the
    /// element) and width of the named field.
    pub(crate) fn struct_field_offset(&self,
        struct_name: &str,
        field_name: &str,
    ) -> Option<(u32, u32)> {
        // W671: every field is sized by `field_type_width`, which consults
        // `struct_decls` for a nested struct instead of taking type_to_width's
        // default of 32. Before this, a struct containing a 16-bit nested struct
        // reported its successor fields at offsets 16 bits too high (T132).
        let fields = self.struct_decls.get(struct_name)?;
        let mut offset = 0u32;
        for (name, ftype) in fields {
            let fw = self.field_type_width(ftype, 0);
            if name == field_name {
                // A string field has no bits to select. Returning None keeps the
                // old (already broken) flatten-to-unbound-name path for reads of
                // it, instead of inventing a zero-width slice.
                if Self::is_string_field_type(ftype) {
                    return None;
                }
                return Some((offset, fw));
            }
            offset += fw;
        }
        None
    }

    /// W527/W586: emit a Verilog part-select expression for one element of a packed
    /// multi-dimensional array-of-struct local. `linear_expr` is the pre-quoted
    /// textual expression for the linearized element index. If `signed` is true the
    /// resulting slice is reinterpreted with `$signed(...)` so that Icarus treats
    /// the packed bits as two's-complement instead of unsigned.
    pub(crate) fn emit_packed_struct_element_slice(
        &mut self,
        var: &str,
        linear_expr: &str,
        elem_width: u32,
        field_offset: u32,
        field_width: u32,
        signed: bool,
    ) {
        if field_offset == 0 && field_width == elem_width {
            // Whole element: no inner offset needed.
            self.write(&format!(
                "{}[({}) * {} +: {}]",
                var, linear_expr, elem_width, elem_width
            ));
        } else {
            let slice = format!(
                "{}[(({}) * {} + {}) +: {}]",
                var, linear_expr, elem_width, field_offset, field_width
            );
            if signed && !self.in_lvalue {
                self.write(&format!("$signed({})", slice));
            } else {
                self.write(&slice);
            }
        }
    }

    /// W527/W563: walk a chain of ExprIndex nodes rooted at a local
    /// array-of-struct identifier or a call returning an array of scalar structs,
    /// and emit the corresponding packed slice. `trailing_field` is Some("x")
    /// for `m[i][j].x`, None for `m[i][j]`. Returns true if the chain was
    /// recognized and emitted.
    pub(crate) fn try_emit_struct_array_access(
        &mut self,
        node: &Node,
        trailing_field: Option<&str>,
    ) -> bool {
        // Walk down ExprIndex nodes to find the base identifier or call.
        let mut current = node;
        let mut indices: Vec<String> = Vec::new();
        while current.kind == NodeKind::ExprIndex {
            if current.children.len() >= 2 {
                let mut idx_buf = String::new();
                self.collect_expr_text(&current.children[1], &mut idx_buf);
                indices.push(idx_buf);
            }
            current = match current.children.first() {
                Some(c) => c,
                None => return false,
            };
        }

        // Resolve the base expression, dimensions, and element struct type.
        let (base_expr, dims, elem_type) = match current.kind {
            NodeKind::ExprIdentifier if !current.name.is_empty() => {
                let base_name = current.name.clone();
                let local_ty = match self.local_types.get(&base_name)
                    .or_else(|| self.param_types.get(&base_name))
                    .or_else(|| self.module_types.get(&base_name))
                {
                    Some(t) => t.clone(),
                    None => return false,
                };
                let (dims, elem_type) = match Self::parse_array_type(&local_ty) {
                    Some(v) => v,
                    None => return false,
                };
                if !self.struct_decls.contains_key(&elem_type) {
                    return false;
                }
                // T64: `base_name` stops being a lookup key here and becomes
                // emitted TEXT. A parameter named for a Verilog keyword is
                // escaped at its declaration (`\\cross `) and must be escaped
                // at every use too, or the part-select below emits a bare
                // keyword and iverilog reports a plain "syntax error".
                (Self::verilog_safe_identifier(&base_name), dims, elem_type)
            }
            NodeKind::ExprCall if !current.name.is_empty() => {
                let ret_ty = match self.fn_return_types.get(&current.name) {
                    Some(t) => t.clone(),
                    None => return false,
                };
                let (dims, elem_type) = match Self::parse_array_type(&ret_ty) {
                    Some(v) => v,
                    None => return false,
                };
                if !self.struct_decls.contains_key(&elem_type) {
                    return false;
                }
                let mut call_key = String::new();
                self.collect_expr_text(current, &mut call_key);
                let base_expr = if self.use_call_array_temps
                    && !self.call_array_tmp_names.is_empty()
                {
                    self.call_array_tmp_names
                        .get(&call_key)
                        .cloned()
                        .unwrap_or_else(|| format!("({})", call_key))
                } else {
                    format!("({})", call_key)
                };
                (base_expr, dims, elem_type)
            }
            _ => return false,
        };

        // Indices were collected from outermost to innermost; reverse to row-major.
        indices.reverse();
        if indices.len() != dims.len() {
            return false;
        }

        let elem_width = self.element_width(&elem_type);
        let linear = if dims.len() == 1 {
            indices[0].clone()
        } else {
            let mut expr = indices[0].clone();
            for (i, dim) in dims.iter().enumerate().skip(1) {
                expr = format!("(({}) * {} + {})", expr, dim, indices[i]);
            }
            expr
        };

        let (field_offset, field_width, signed) = if let Some(fname) = trailing_field {
            let (off, fw) = match self.struct_field_offset(&elem_type, fname) {
                Some(v) => v,
                None => return false,
            };
            let ftype = self.struct_decls.get(&elem_type)
                .and_then(|fs| fs.iter().find(|(n, _)| n == fname).map(|(_, t)| t.clone()))
                .unwrap_or_default();
            (off, fw, Self::scalar_field_is_signed(&ftype))
        } else {
            (0u32, elem_width, false)
        };

        self.emit_packed_struct_element_slice(
            &base_expr,
            &linear,
            elem_width,
            field_offset,
            field_width,
            signed,
        );
        true
    }

    /// W532/W562: emit a packed slice for `base[outer...].field[inner]` where
    /// `field` is a fixed-size scalar array inside a scalar struct. Handles both
    /// single scalar structs (`p.data[k]`) and arrays of scalar structs
    /// (`grid[i][j].data[k]`). Also handles the case where the base is a call
    /// returning a scalar struct with a scalar-array field, slicing a
    /// pre-declared packed-vector temporary if one exists. Returns true if the
    /// access was recognised.
    pub(crate) fn try_emit_struct_array_field_element_access(
        &mut self,
        node: &Node,
    ) -> bool {
        if node.kind != NodeKind::ExprIndex || node.children.len() < 2 {
            return false;
        }
        let field_access = match node.children.first() {
            Some(fa) if fa.kind == NodeKind::ExprFieldAccess => fa,
            _ => return false,
        };
        let field_name = &field_access.name;
        if field_access.children.is_empty() {
            return false;
        }

        // W562: the base may be a function call returning a scalar struct.
        // Determine the base expression text, optional call temporary, and the
        // struct element type that owns the scalar-array field.
        let base_child = &field_access.children[0];
        let mut base_expr = String::new();
        let mut elem_type = String::new();
        let mut needs_parens = true;
        let mut base_is_array_of_struct = false;
        let mut outer_indices: Vec<String> = Vec::new();

        match base_child.kind {
            NodeKind::ExprCall if !base_child.name.is_empty() => {
                self.collect_expr_text(base_child, &mut base_expr);
                if let Some(ret_ty) = self.fn_return_types.get(&base_child.name) {
                    elem_type = Self::base_type_name(ret_ty);
                    if !self.is_lowerable_scalar_struct_type(&elem_type)
                        || Self::parse_array_type(ret_ty).is_some()
                    {
                        return false;
                    }
                    // W562: if a call temporary exists, slice it directly.
                    if self.use_call_array_temps
                        && !self.call_array_tmp_names.is_empty()
                    {
                        if let Some(tmp_name) =
                            self.call_array_tmp_names.get(&base_expr).cloned()
                        {
                            base_expr = tmp_name;
                            needs_parens = false;
                        }
                    }
                } else {
                    return false;
                }
            }
            _ => {
                // Walk the outer ExprIndex chain inside the field access to find
                // the base identifier (existing W532 path).
                let mut current = base_child;
                while current.kind == NodeKind::ExprIndex {
                    if current.children.len() >= 2 {
                        let mut idx_buf = String::new();
                        self.collect_expr_text(&current.children[1], &mut idx_buf);
                        outer_indices.push(idx_buf);
                    }
                    current = match current.children.first() {
                        Some(c) => c,
                        None => return false,
                    };
                }
                let base_name = match current.kind {
                    NodeKind::ExprIdentifier if !current.name.is_empty() => {
                        current.name.clone()
                    }
                    _ => return false,
                };
                let local_ty = match self.local_types.get(&base_name)
                    .or_else(|| self.param_types.get(&base_name))
                    .or_else(|| self.module_types.get(&base_name))
                {
                    Some(t) => t.clone(),
                    None => return false,
                };

                // Resolve the element type and outer dimensions.
                let (dims, et) = match Self::parse_array_type(&local_ty) {
                    Some((d, et)) => {
                        base_is_array_of_struct = true;
                        (d, et)
                    }
                    None => (Vec::new(), local_ty.clone()),
                };
                if !self.struct_decls.contains_key(&et) {
                    return false;
                }
                elem_type = et;
                outer_indices.reverse();
                if outer_indices.len() != dims.len() {
                    return false;
                }
                base_expr = base_name;
                needs_parens = false;
            }
        }

        if elem_type.is_empty() {
            return false;
        }

        let field_offset = match self.struct_field_offset(&elem_type, field_name,
        ) {
            Some((off, _)) => off,
            None => return false,
        };
        let field_type = match self.struct_decls.get(&elem_type) {
            Some(fields) => match fields.iter().find(|(n, _)| n == field_name) {
                Some((_, ft)) => ft.clone(),
                None => return false,
            },
            None => return false,
        };
        let (_count, inner_w, signed) = match Self::scalar_array_info(&field_type
        ) {
            Some(v) => v,
            None => return false,
        };
        let mut inner_idx = String::new();
        self.collect_expr_text(&node.children[1], &mut inner_idx);

        let slice_expr = if base_is_array_of_struct {
            let elem_width = self.element_width(&elem_type);
            let linear = if outer_indices.is_empty() {
                "0".to_string()
            } else {
                let mut expr = outer_indices[0].clone();
                for (i, dim) in Self::parse_array_type(
                    &format!("[{}]", outer_indices.iter().map(|_| "1").collect::<Vec<_>>().join("]["))).unwrap_or_default().0.iter().enumerate().skip(1)
                {
                    let _ = dim;
                    expr = format!("(({}) * 1 + {})", expr, outer_indices[i]);
                }
                for (i, dim) in Self::parse_array_type(
                    &format!("[{}]dummy", outer_indices.iter().map(|_| "1").collect::<Vec<_>>().join("]["))).unwrap_or_default().0.iter().enumerate().skip(1)
                {
                    let _ = dim;
                    expr = format!("(({}) * 1 + {})", expr, outer_indices[i]);
                }
                // Reconstruct actual dims from the base type for correct stride.
                let (dims, _et) = Self::parse_array_type(
                    &self.local_types.get(&base_expr).or_else(|| self.param_types.get(&base_expr)).or_else(|| self.module_types.get(&base_expr)).cloned().unwrap_or_default()
                ).unwrap_or_default();
                let mut expr = outer_indices[0].clone();
                for (i, dim) in dims.iter().enumerate().skip(1) {
                    expr = format!("(({}) * {} + {})", expr, dim, outer_indices[i]);
                }
                expr
            };
            format!(
                "{}[(({}) * {} + {} + ({} * {})) +: {}]",
                base_expr, linear, elem_width, field_offset, inner_idx, inner_w, inner_w
            )
        } else {
            // Single scalar-struct base (or call temporary): no outer element
            // stride, just field offset + inner index * element width.
            format!(
                "{}[({} + ({} * {})) +: {}]",
                base_expr, field_offset, inner_idx, inner_w, inner_w
            )
        };

        // W560/W562: parenthesize the base expression only if it is a raw
        // function call; identifiers and temporaries do not need parentheses
        // around a part-select.
        let final_expr = if needs_parens {
            format!("({})[({} + ({} * {})) +: {}]", base_expr, field_offset, inner_idx, inner_w, inner_w)
        } else {
            slice_expr
        };

        if signed && !self.in_lvalue {
            self.write(&format!("$signed({})", final_expr));
        } else {
            self.write(&final_expr);
        }
        true
    }

    /// W527: helper that renders an expression subtree into a buffer without
    /// touching `self.output`. Used to build index expressions for dynamic
    /// part-selects and to build stable textual keys for call CSE.
    pub(crate) fn collect_expr_text(&self,
        node: &Node,
        buf: &mut String,
    ) {
        // Dispatch into a temporary codegen instance so we reuse the existing
        // expression emitter without mutating the real output.
        // W557: the temporary instance must never substitute call temporaries,
        // because this function is used both to build deduplication keys and to
        // render the RHS of the temporary assignment itself.
        let mut tmp = VerilogCodegen {
            output: String::new(),
            indent: 0,
            while_fuel_counter: 0,
            loop_guards: Vec::new(),
            module_name: String::new(),
            current_fn_name: String::new(),
            current_fn_return_type: String::new(),
            hoist_fn_locals: false,
            clocked_nonblocking: false,
            exposed_output_vars: std::collections::HashSet::new(),
            param_widths: self.param_widths.clone(),
            struct_decls: self.struct_decls.clone(),
            local_types: self.local_types.clone(),
            module_types: self.module_types.clone(),
            param_types: self.param_types.clone(),
            fn_return_types: self.fn_return_types.clone(),
            module_packed_primitive_arrays: self.module_packed_primitive_arrays.clone(),
            local_packed_primitive_arrays: self.local_packed_primitive_arrays.clone(),
            emit_test_assertions: self.emit_test_assertions,
            verilog_checks_emitted: 0,
            probe_counter: 0,
            probe_specs: Vec::new(),
            call_array_tmp_names: self.call_array_tmp_names.clone(),
            call_array_tmp_info: self.call_array_tmp_info.clone(),
            call_array_tmp_materialized: std::collections::HashSet::new(),
            use_call_array_temps: false,
            in_lvalue: false,
            current_fn_name_original: String::new(),
            let_tmp_counter: 0,
            local_arrays: std::collections::HashSet::new(),
            array_param_bindings: std::collections::HashMap::new(),
            array_param_indices: std::collections::HashMap::new(),
            array_param_errors: std::collections::HashMap::new(),
            imported_enums: Vec::new(),
            imported_structs: Vec::new(),
        };
        tmp.gen_verilog_expr(node);
        buf.push_str(&tmp.output);
    }

    /// W527: emit procedural assignments that initialize a packed multi-
    /// dimensional array-of-struct local from a nested array literal.
    pub(crate) fn emit_packed_struct_array_init(
        &mut self,
        var: &str,
        ty: &str,
        init: &Node,
    ) {
        let (dims, elem_type) = match Self::parse_array_type(ty) {
            Some(v) => v,
            None => return,
        };
        let elem_width = self.element_width(&elem_type) as usize;
        self.emit_packed_struct_array_init_level(var, &dims, 0, elem_width, init, "");
    }

    pub(crate) fn emit_packed_struct_array_init_level(
        &mut self,
        var: &str,
        dims: &[usize],
        depth: usize,
        elem_width: usize,
        node: &Node,
        base_expr: &str,
    ) {
        if depth + 1 == dims.len() {
            // Innermost dimension: `node` should be an array literal of elements.
            if node.kind != NodeKind::ExprArrayLiteral {
                return;
            }
            let current_dim = dims[depth];
            for (i, elem) in node.children.iter().enumerate() {
                if i >= current_dim {
                    break;
                }
                let idx = if base_expr.is_empty() {
                    i.to_string()
                } else {
                    format!("({}) * {} + {}", base_expr, current_dim, i)
                };
                let mut rhs = String::new();
                self.collect_expr_text(elem, &mut rhs);
                self.write_indent();
                self.write_line(&format!(
                    "{}[({}) * {} +: {}] = {};",
                    var, idx, elem_width, elem_width, rhs
                ));
            }
            return;
        }

        // Outer dimension: `node` is an array literal of sub-arrays.
        if node.kind != NodeKind::ExprArrayLiteral {
            return;
        }
        let current_dim = dims[depth];
        for (i, sub) in node.children.iter().enumerate() {
            if i >= current_dim {
                break;
            }
            let idx = if base_expr.is_empty() {
                i.to_string()
            } else {
                format!("({}) * {} + {}", base_expr, current_dim, i)
            };
            self.emit_packed_struct_array_init_level(
                var, dims, depth + 1, elem_width, sub, &idx,
            );
        }
    }

    /// W528: parse an array-literal text fragment (e.g. the ExprIdentifier
    /// stored for a module-level const like `[2][3]Pt{...}`) into an
    /// ExprArrayLiteral on demand. This avoids changing the shared AST for
    /// other backends.
    pub(crate) fn parse_array_literal_text(&self, text: &str) -> Option<Node> {
        let lexer = Lexer::new(text);
        let mut parser = Parser::new(lexer);
        parser.parse_array_literal().ok()
    }

    /// W528: emit a nested array literal as a single packed concatenation,
    /// suitable for a module-level parameter/localparam initializer. Each
    /// innermost element is rendered through `emit_packed_array_element_value`
    /// so primitive scalars are sized correctly and scalar struct literals lower
    /// to their packed concatenation. Missing entries are padded with sized zero.
    pub(crate) fn emit_packed_array_literal_concat(
        &mut self,
        node: &Node,
        ty: &str,
    ) {
        let (dims, elem_type) = match Self::parse_array_type(ty) {
            Some(v) => v,
            None => {
                self.write("0 /* TODO: packed array literal for non-array type */");
                return;
            }
        };
        let elem_w = self.element_width(&elem_type) as usize;
        self.emit_packed_array_literal_concat_level(
            node, &dims, 0, elem_w, &elem_type,
        );
    }

    pub(crate) fn emit_packed_array_literal_concat_level(
        &mut self,
        node: &Node,
        dims: &[usize],
        depth: usize,
        elem_w: usize,
        elem_type: &str,
    ) {
        let current_dim = dims[depth];
        let mut parts = Vec::new();
        if depth + 1 == dims.len() {
            // Innermost dimension: elements are scalar struct literals or
            // primitive expressions. Render each element to a string.
            let inner = if node.kind == NodeKind::ExprArrayLiteral {
                &node.children[..]
            } else {
                &node.children[..0]
            };
            for elem in inner.iter().take(current_dim) {
                parts.push(self.emit_packed_array_element_value(elem, elem_type));
            }
            // The parser stores list-form element text in extra_size with NO
            // children ("m0, m1, m2, m3"): the children-only path rendered a
            // literal of ZEROS for every element built from parameters or
            // calls (t27#1948 tail). Split top-level commas and give each
            // element the width-cast the packed concatenation needs.
            if inner.is_empty()
                && node.kind == NodeKind::ExprArrayLiteral
                && !node.extra_size.trim().is_empty()
                && !node.extra_size.contains("][")
            {
                let txt = node.extra_size.trim();
                if let Some((val, count)) = txt.rsplit_once(';') {
                    if let Ok(n) = count.trim().parse::<usize>() {
                        for _ in 0..n.min(current_dim) {
                            parts.push(format!("{}'({})", elem_w, Self::verilog_normalize_literal_text(val)));
                        }
                    }
                } else {
                    let mut depth_c = 0i32;
                    let mut cur = String::new();
                    let mut elems_txt: Vec<String> = Vec::new();
                    for ch in txt.chars() {
                        match ch {
                            '(' | '[' => {
                                depth_c += 1;
                                cur.push(ch);
                            }
                            ')' | ']' => {
                                depth_c -= 1;
                                cur.push(ch);
                            }
                            ',' if depth_c == 0 => {
                                elems_txt.push(cur.trim().to_string());
                                cur.clear();
                            }
                            _ => cur.push(ch),
                        }
                    }
                    if !cur.trim().is_empty() {
                        elems_txt.push(cur.trim().to_string());
                    }
                    for e in elems_txt.iter().take(current_dim) {
                        parts.push(format!("{}'({})", elem_w, Self::verilog_normalize_literal_text(e)));
                    }
                }
            }
        } else {
            // Outer dimensions: each child is a sub-array literal.
            let outer = if node.kind == NodeKind::ExprArrayLiteral {
                &node.children[..]
            } else {
                &node.children[..0]
            };
            for sub in outer.iter().take(current_dim) {
                let mut tmp = VerilogCodegen {
                    while_fuel_counter: 0,
                    loop_guards: Vec::new(),
                    output: String::new(),
                    indent: 0,
                    module_name: String::new(),
                    current_fn_name: String::new(),
                    current_fn_return_type: String::new(),
                    hoist_fn_locals: false,
                    clocked_nonblocking: false,
                    exposed_output_vars: std::collections::HashSet::new(),
                    param_widths: self.param_widths.clone(),
                    struct_decls: self.struct_decls.clone(),
                    local_types: self.local_types.clone(),
                    module_types: self.module_types.clone(),
                    param_types: self.param_types.clone(),
                    fn_return_types: self.fn_return_types.clone(),
                    module_packed_primitive_arrays: self.module_packed_primitive_arrays.clone(),
                    local_packed_primitive_arrays: self.local_packed_primitive_arrays.clone(),
                    emit_test_assertions: self.emit_test_assertions,
                    verilog_checks_emitted: 0,
                    probe_counter: 0,
                    probe_specs: Vec::new(),
                    call_array_tmp_names: self.call_array_tmp_names.clone(),
                    call_array_tmp_info: self.call_array_tmp_info.clone(),
                    call_array_tmp_materialized: std::collections::HashSet::new(),
                    use_call_array_temps: false,
                    in_lvalue: false,
                    current_fn_name_original: String::new(),
                    let_tmp_counter: 0,
                    local_arrays: std::collections::HashSet::new(),
                    array_param_bindings: std::collections::HashMap::new(),
                    array_param_indices: std::collections::HashMap::new(),
                    array_param_errors: std::collections::HashMap::new(),
                    imported_enums: Vec::new(),
            imported_structs: Vec::new(),
                };
                tmp.emit_packed_array_literal_concat_level(
                    sub, dims, depth + 1, elem_w, elem_type,
                );
                parts.push(tmp.output);
            }
        }
        // Pad missing entries with sized zero.
        while parts.len() < current_dim {
            parts.push(format!("{}'d0", elem_w));
        }
        // Verilog concatenation is MSB-first, but t27 element [0] is stored at
        // the LSB of the packed vector, so emit elements in reverse order.
        parts.reverse();
        self.write(&format!("{{{}}}", parts.join(", ")));
    }

    /// W531: primitive scalar types that can be packed into a bit vector.
    pub(crate) fn is_primitive_scalar_type(ty: &str) -> bool {
        matches!(
            ty.trim(),
            "u8" | "u16" | "u32" | "u64" | "i8" | "i16" | "i32" | "i64" | "bool"
                | "GF16" | "gf16"
        )
    }

    /// W532: a scalar struct is lowerable to a packed vector iff every field is
    /// either a primitive scalar or a fixed-size array of primitive scalars.
    /// Fields of type string, enum, float, or nested aggregate are rejected.
    pub(crate) fn is_lowerable_scalar_struct(
        name: &str,
        structs: &std::collections::HashMap<String, Vec<(String, String)>>,
    ) -> bool {
        Self::is_lowerable_scalar_struct_d(name, structs, 0)
    }

    /// W667: the same predicate with a recursion depth, so a struct may contain
    /// another lowerable struct.
    ///
    /// WHY THIS WIDENED, AND ONLY THIS FAR. T131 traced the corpus' largest
    /// defect class to this `all()`: one field it rejects drops the whole struct
    /// into a per-field fallback that declares `reg <TypeName>_<field>` at module
    /// level while every use emits `<varname>_<field>`, names that can never
    /// agree.
    ///
    /// The blocking field types were then MEASURED across 1,138 structs, because
    /// the example that motivated the work (`BrainState { arousal: ArousalLevel }`)
    /// pointed at enums and enums are the smallest blocker there is:
    ///
    ///     other 2339 | f32/f64 212 | usize/isize 173 | nested struct 133 | enum 46
    ///
    /// Structs that become lowerable, by extension:
    ///
    ///     + usize/isize ............ 25
    ///     + nested lowerable struct  18
    ///     + f32/f64 ................ 55   <- NOT TAKEN
    ///
    /// **Floats are deliberately still rejected.** `type_to_width` would give
    /// them 32 or 64 bits and the packed path would slice them as raw bits, while
    /// the function that reads the field returns Verilog `real`. That is a
    /// silently wrong value in place of a loud failure -- the trade T124 exists
    /// to forbid. Accepting them is worth 55 structs and is not worth that.
    ///
    /// `usize`/`isize` are safe because they are integers of a fixed width that
    /// `type_to_width` already agrees on (32).
    ///
    /// **NESTED STRUCTS ARE ALSO REJECTED, and the reason was found by the test
    /// written before this change was measured.** Accepting them made
    ///
    ///     struct Inner { lo: u8, hi: u8 }              // 16 bits
    ///     struct Cfg { width: usize, depth: u8, inner: Inner }
    ///
    /// lower as **72** bits rather than 56, because `struct_field_offset` and
    /// `element_width` size an unknown field type with `type_to_width`'s default
    /// of 32 and do not consult the nested struct's own packed width. Every field
    /// after the nested one would then be sliced from the wrong offset, and
    /// `a.inner.lo` from the wrong bits entirely.
    ///
    /// That is silent wrongness in place of a loud failure -- the same trade
    /// refused above for floats, and refusing it for floats while accepting it
    /// here would be incoherent. Nested structs are worth 18 more structs and
    /// need the width computation fixed first; they get their own wave.
    pub(crate) fn is_lowerable_scalar_struct_d(
        name: &str,
        structs: &std::collections::HashMap<String, Vec<(String, String)>>,
        depth: u32,
    ) -> bool {
        // W681: the SAME cap the width computation uses. When these two drifted
        // -- the predicate counting struct levels while `field_type_width`
        // counted field-then-struct, twice per level -- a struct the predicate
        // accepted could be one the width function refused to size, and the
        // refusal was a silent 0. They now share DEPTH_CAP, and the predicate
        // is deliberately the STRICTER of the two: it consumes one level per
        // nesting step against the width function's two, so anything it accepts
        // can be sized.
        if depth * 2 > Self::DEPTH_CAP {
            return false;
        }
        let Some(fields) = structs.get(name) else {
            return false;
        };
        !fields.is_empty()
            && fields.iter().all(|(_, t)| {
                let trimmed = t.trim();
                let base = if let Some(end) = trimmed.find(']') {
                    // W669: an UNSIZED slice has no packed width, and accepting
                    // one is worse than rejecting the struct.
                    //
                    // `struct_field_offset` sizes an array as
                    // `inner.parse().unwrap_or(1)`. For `[]u8` the brackets are
                    // empty, the parse fails, and the field silently becomes ONE
                    // element -- so `struct S { data: []u8, n: u8 }` lowered as
                    // 16 bits with `n` at offset 8. Measured against the sized
                    // forms, which are correct:
                    //
                    //     []u8    -> 16 bits,  n at s[8 +: 8]     <- WRONG
                    //     [4]u8   -> 40 bits,  n at s[32 +: 8]    correct
                    //     [16]u8  -> 136 bits, n at s[128 +: 8]   correct
                    //
                    // Every field after an unsized slice is therefore read from
                    // the wrong bits, and the slice itself yields only its first
                    // element. Measured across the tree: 183 structs, 306 such
                    // fields, 344 fields positioned after one, 58 specs.
                    //
                    // This is the silent-wrongness trade that W667 refused for
                    // floats and for nested structs (T132). It was already
                    // shipping here. Rejecting the struct converts a wrong answer
                    // into a loud one, which is the whole of T124.
                    let inner = trimmed[1..end].trim();
                    if inner.is_empty() {
                        return false;
                    }
                    trimmed[end + 1..].trim()
                } else {
                    trimmed
                };
                Self::is_string_field_type(base)
                    || Self::is_primitive_scalar_type(base)
                    || matches!(base, "usize" | "isize")
                    // W671: a nested struct is admissible now that
                    // `field_type_width` sizes it by its own packed width rather
                    // than type_to_width's default of 32. W667 accepted this and
                    // reverted within the wave because the width was wrong --
                    // `Cfg { width: usize, depth: u8, inner: Inner }` reported 72
                    // bits for a 56-bit struct (T132). The prerequisite is now
                    // in place and verified by that same test.
                    //
                    // `base != name` blocks the direct self-reference; the depth
                    // bound in `field_type_width` blocks an indirect cycle, and
                    // returns width 0 rather than a plausible wrong number.
                    || (base != name
                        && Self::is_lowerable_scalar_struct_d(base, structs, depth + 1))
            })
    }

    /// W533: true if `ty` (possibly an array of scalar structs, or a bare scalar
    /// struct) is lowerable to a packed vector.
    pub(crate) fn is_lowerable_scalar_struct_type(
        &self,
        ty: &str,
    ) -> bool {
        let base = Self::base_type_name(ty);
        Self::is_lowerable_scalar_struct(&base, &self.struct_decls)
    }

    /// W531: true if `ty` is an array whose element type is a primitive scalar.
    pub(crate) fn is_primitive_array_type(ty: &str) -> bool {
        let Some((_, elem_type)) = Self::parse_array_type(ty) else {
            return false;
        };
        Self::is_primitive_scalar_type(&elem_type)
    }

    /// W531: return the dimension sizes and element type of a primitive array.
    pub(crate) fn primitive_array_info(ty: &str) -> Option<(Vec<usize>, String)> {
        let (dims, elem_type) = Self::parse_array_type(ty)?;
        if !Self::is_primitive_scalar_type(&elem_type) {
            return None;
        }
        Some((dims, elem_type))
    }

    /// W531: emit an element access expression for an unpacked primitive array
    /// using Verilog multidimensional indexing (e.g. `m[i][j]`).
    pub(crate) fn emit_unpacked_primitive_array_access(
        &mut self,
        var: &str,
        indices: &[String],
    ) {
        // W643: the init path wrote the name raw while every expression path
        // escaped it, so a local array named after a Verilog keyword was
        // declared and initialised unescaped. See T53.
        self.write(&Self::verilog_safe_identifier(var));
        for idx in indices {
            self.write("[");
            self.write(idx);
            self.write("]");
        }
    }

    /// W531: walk a chain of ExprIndex nodes rooted at a primitive array
    /// identifier and emit the corresponding unpacked element access. Returns
    /// true if the chain was recognized and emitted.
    pub(crate) fn try_emit_primitive_array_access(&mut self, node: &Node) -> bool {
        // Walk down ExprIndex nodes to find the base identifier.
        let mut current = node;
        let mut indices: Vec<String> = Vec::new();
        while current.kind == NodeKind::ExprIndex {
            if current.children.len() >= 2 {
                let mut idx_buf = String::new();
                self.collect_expr_text(&current.children[1], &mut idx_buf);
                indices.push(idx_buf);
            }
            current = match current.children.first() {
                Some(c) => c,
                None => return false,
            };
        }
        let (base_name, packed_info) = match current.kind {
            NodeKind::ExprIdentifier if !current.name.is_empty() => {
                let info = self.module_packed_primitive_arrays.get(&current.name)
                    .or_else(|| self.local_packed_primitive_arrays.get(&current.name))
                    .cloned()
                    .or_else(|| {
                        // #1745: an array-typed parameter is lowered to a single
                        // packed vector, so its elements must be indexed by
                        // element-wide slices too -- otherwise `xs[i]` is a
                        // bit-select and reads one bit instead of the element.
                        self.param_types
                            .get(&current.name)
                            .and_then(|ty| Self::primitive_array_info(ty))
                    });
                (current.name.clone(), info)
            }
            NodeKind::ExprCall => {
                // W553: indexing a function call that returns a packed primitive
                // scalar array. A pre-declared packed-vector temporary is used as
                // the indexing base because Verilog does not allow bit-select on a
                // function-call expression directly.
                let mut call_text = String::new();
                self.collect_expr_text(current, &mut call_text);
                match self.call_array_tmp_names.get(&call_text).cloned() {
                    Some(tmp_name) => {
                        let info = self
                            .call_array_tmp_info
                            .get(&tmp_name)
                            .map(|(dims, elem_type, _width, _signed)| {
                                (dims.clone(), elem_type.clone())
                            });
                        (tmp_name, info)
                    }
                    None => return false,
                }
            }
            _ => return false,
        };

        // W458: a parameter bound to a module-level array is a real UNPACKED
        // Verilog array (`reg [W] rom [0:N]`), so index it as `rom[i]` -- not a
        // packed bit-slice on the param name. (The binding lookup is keyed by the
        // original fn name; see the current_fn_name_original restore in
        // gen_verilog_fn.)
        if let Some(bound) = self
            .array_param_bindings
            .get(&self.current_fn_name_original)
            .and_then(|b| b.get(&base_name))
            .cloned()
        {
            let mut ordered = indices.clone();
            ordered.reverse();
            self.write(&Self::verilog_safe_identifier(&bound));
            for idx in &ordered {
                self.write(&format!("[{}]", idx));
            }
            return true;
        }

        // W545/W546/W553: primitive scalar arrays stored as packed vectors are
        // indexed by bit-slices.
        let packed_info = packed_info.as_ref();
        if let Some((dims, elem_type)) = packed_info {
            let elem_w = Self::type_to_width(elem_type).max(1) as usize;
            if indices.len() != dims.len() {
                return false;
            }
            // Multi-dimensional packed layout: row-major linearization in element
            // units.  For [2][3]u8 with element width 8, element [i][j] is at
            // flat element index (i * 3 + j).  The bit offset is that index times
            // elem_w.
            // W554: indices are collected outermost-first; put them in source order
            // before computing the row-major flat index.
            indices.reverse();
            let flat_idx = if indices.len() == 1 {
                indices[0].clone()
            } else {
                // W548: compute the flat element index first.
                let mut stride = 1usize;
                let mut parts = Vec::new();
                for (idx, dim) in indices.iter().zip(dims.iter()).rev() {
                    if stride == 1 {
                        parts.push(idx.clone());
                    } else {
                        parts.push(format!("({} * {})", idx, stride));
                    }
                    stride *= dim;
                }
                parts.reverse();
                parts.join(" + ")
            };
            // W547: a part-select of a signed packed vector is unsigned in
            // Verilog.  Wrap the slice with $signed(...) when the element type is
            // signed so that comparisons, arithmetic, and probes preserve t27's
            // two's-complement semantics.
            let elem_signed = Self::type_is_signed(&elem_type);
            if elem_signed {
                self.write("$signed(");
            }
            let is_literal_idx = flat_idx.parse::<u32>().is_ok();
            if is_literal_idx {
                // Literal flat index: scale by elem_w to get bit offset.
                let i: usize = flat_idx.parse().unwrap_or(0);
                let hi = (i + 1) * elem_w - 1;
                let lo = i * elem_w;
                self.write(&format!(
                    "{}[{}:{}]",
                    Self::verilog_safe_identifier(&base_name),
                    hi,
                    lo
                ));
            } else {
                // W548: scale the flat element index by elem_w to get the bit
                // offset for the variable part-select.
                self.write(&format!(
                    "{}[(({}) * {}) +: {}]",
                    Self::verilog_safe_identifier(&base_name),
                    flat_idx,
                    elem_w,
                    elem_w
                ));
            }
            if elem_signed {
                self.write(")");
            }
            return true;
        }

        let local_ty = match self.local_types.get(&base_name)
            .or_else(|| self.param_types.get(&base_name))
            .or_else(|| self.module_types.get(&base_name))
        {
            Some(t) => t.clone(),
            None => return false,
        };
        let (dims, _elem_type) = match Self::primitive_array_info(&local_ty) {
            Some(v) => v,
            None => return false,
        };

        // Indices were collected from outermost to innermost; reverse to row-major.
        indices.reverse();
        if indices.len() != dims.len() {
            return false;
        }

        self.emit_unpacked_primitive_array_access(&base_name, &indices);
        true
    }

    /// W531: emit procedural assignments that initialize an unpacked primitive
    /// multi-dimensional array from a nested array literal.
    pub(crate) fn emit_unpacked_primitive_array_init(
        &mut self,
        var: &str,
        ty: &str,
        init: &Node,
    ) {
        let (dims, _elem_type) = match Self::primitive_array_info(ty) {
            Some(v) => v,
            None => return,
        };
        let mut indices: Vec<String> = Vec::new();
        self.emit_unpacked_primitive_array_init_level(
            var, &dims, 0, init, &mut indices,
        );
    }

    pub(crate) fn emit_unpacked_primitive_array_init_level(
        &mut self,
        var: &str,
        dims: &[usize],
        depth: usize,
        node: &Node,
        indices: &mut Vec<String>,
    ) {
        if depth + 1 == dims.len() {
            // Innermost dimension: `node` should be an array literal of elements.
            if node.kind != NodeKind::ExprArrayLiteral {
                return;
            }
            let current_dim = dims[depth];
            for (i, elem) in node.children.iter().enumerate() {
                if i >= current_dim {
                    break;
                }
                indices.push(i.to_string());
                let mut rhs = String::new();
                self.collect_expr_text(elem, &mut rhs);
                self.write_indent();
                self.emit_unpacked_primitive_array_access(var, indices);
                self.write_line(&format!(" = {};", rhs));
                indices.pop();
            }
            return;
        }

        // Outer dimension: `node` is an array literal of sub-arrays.
        if node.kind != NodeKind::ExprArrayLiteral {
            return;
        }
        let current_dim = dims[depth];
        for (i, sub) in node.children.iter().enumerate() {
            if i >= current_dim {
                break;
            }
            indices.push(i.to_string());
            self.emit_unpacked_primitive_array_init_level(
                var, dims, depth + 1, sub, indices,
            );
            indices.pop();
        }
    }

    /// Rewrite const-name array sizes to numeric literals in every type
    /// string so the (literal-only) array-type parser lowers `[u32; N]`
    /// consistently for params, returns, locals and fields. Verilog packing
    /// keys off parse_array_type; an unresolved const name (`[u32; HISTORY_SIZE]`)
    /// silently fell back to a 32-bit scalar, desyncing packed callers from
    /// packed locals (t27#1948).
    pub(crate) fn resolve_array_size_consts(
        ty: &str,
        consts: &std::collections::HashMap<String, String>,
    ) -> String {
        let t = ty.trim();
        if let Some(semi) = t.rfind(';') {
            if t.starts_with('[') && t.ends_with(']') {
                let size = t[semi + 1..t.len() - 1].trim();
                if size.parse::<usize>().is_err() {
                    if let Some(v) = consts.get(size) {
                        if v.parse::<usize>().is_ok() {
                            return format!("{}; {}]", &t[..semi], v);
                        }
                    }
                }
            }
        }
        ty.to_string()
    }

    pub(crate) fn rewrite_type_consts(
        node: &mut Node,
        consts: &std::collections::HashMap<String, String>,
    ) {
        if !node.extra_type.is_empty() {
            node.extra_type = Self::resolve_array_size_consts(&node.extra_type, consts);
        }
        if !node.extra_return_type.is_empty() {
            node.extra_return_type =
                Self::resolve_array_size_consts(&node.extra_return_type, consts);
        }
        for p in node.params.iter_mut() {
            p.1 = Self::resolve_array_size_consts(&p.1, consts);
        }
        for child in node.children.iter_mut() {
            Self::rewrite_type_consts(child, consts);
        }
    }

    pub fn gen_verilog(&mut self, ast_in: &Node) {
        // Resolve const-name array sizes up front, then work off the rewritten
        // clone so array packing is uniform (t27#1948).
        let mut size_consts: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        for decl in &ast_in.children {
            if decl.kind == NodeKind::ConstDecl {
                if let Some(v) = decl.children.first() {
                    if v.kind == NodeKind::ExprLiteral && v.value.parse::<usize>().is_ok() {
                        size_consts.insert(decl.name.clone(), v.value.clone());
                    }
                }
            }
        }
        let mut ast_owned = ast_in.clone();
        Self::rewrite_type_consts(&mut ast_owned, &size_consts);
        let ast = &ast_owned;

        self.module_name = if !ast.name.is_empty() {
            Self::sanitize_identifier(&ast.name)
        } else {
            "unknown".to_string()
        };

        // Header
        self.write_line(
            "// ============================================================================",
        );
        self.write_line(&format!("// Generated from t27 spec: {}", self.module_name));
        self.write_line("// DO NOT EDIT - generated by t27c gen-verilog");
        self.write_line("// phi^2 + 1/phi^2 = 3 | TRINITY");
        self.write_line(
            "// ============================================================================",
        );
        self.write_line("");
        self.write_line("`timescale 1ns / 1ps");
        self.write_line("`default_nettype none");
        self.write_line("");

        // Collect declarations by kind for structured emission
        let mut consts: Vec<&Node> = Vec::new();
        let mut enums: Vec<&Node> = Vec::new();
        let mut structs: Vec<&Node> = Vec::new();
        let mut functions: Vec<&Node> = Vec::new();
        let mut tests: Vec<&Node> = Vec::new();
        let mut invariants: Vec<&Node> = Vec::new();
        let mut benches: Vec<&Node> = Vec::new();
        // W458: bare module-level statements (e.g. calls to functions that take
        // array parameters). Emitted inside an always @(*) block.
        let mut module_stmts: Vec<&Node> = Vec::new();
        // W649: module-level `var` names, so the boilerplate port header can
        // avoid colliding with a signal the spec declares and drives.
        let mut module_regs: Vec<String> = Vec::new();

        for decl in &ast.children {
            match decl.kind {
                NodeKind::ConstDecl => consts.push(decl),
                NodeKind::EnumDecl => enums.push(decl),
                NodeKind::StructDecl => structs.push(decl),
                NodeKind::FnDecl => functions.push(decl),
                NodeKind::TestBlock => tests.push(decl),
                NodeKind::InvariantBlock => invariants.push(decl),
                NodeKind::BenchBlock => benches.push(decl),
                NodeKind::StmtLocal => module_regs.push(decl.name.clone()),
                NodeKind::StmtExpr | NodeKind::StmtAssign => module_stmts.push(decl),
                _ => {}
            }
        }

        // W527: cache struct declarations for packed-vector AoS lowering.
        for s in &structs {
            let fields: Vec<(String, String)> = s
                .children
                .iter()
                .map(|f| (f.name.clone(), f.extra_type.clone()))
                .collect();
            self.struct_decls.insert(s.name.clone(), fields);
        }
        // #2275: imported structs fill the gaps -- never shadow a local decl.
        for (name, fields) in &self.imported_structs.clone() {
            self.struct_decls
                .entry(name.clone())
                .or_insert_with(|| fields.clone());
        }

        // W528: cache module-level const/var type annotations so function-local
        // and test-bench code can resolve packed array-of-struct accesses.
        for c in &consts {
            if !c.extra_type.is_empty() {
                self.module_types.insert(c.name.clone(), c.extra_type.clone());
            }
        }

        // W533: cache top-level function return types for field access on call
        // results.
        for f in &functions {
            if !f.extra_return_type.is_empty() {
                self.fn_return_types
                    .insert(f.name.clone(), f.extra_return_type.clone());
            }
        }

        // W458: resolve module-level array parameter bindings. For each
        // function that accepts an array parameter, inspect the single
        // module-level call site (bare StmtExpr -> ExprCall in the module
        // body) to determine which module-level array identifier is passed
        // for that parameter. Multiple call sites or non-identifier
        // arguments are recorded as errors and the function is skipped.
        {
            let mut bindings: std::collections::HashMap<
                String,
                std::collections::HashMap<String, String>,
            > = std::collections::HashMap::new();
            let mut indices: std::collections::HashMap<
                String,
                std::collections::HashSet<usize>,
            > = std::collections::HashMap::new();
            let mut errors: std::collections::HashMap<String, String> =
                std::collections::HashMap::new();

            for f in &functions {
                let array_param_indices: Vec<usize> = f
                    .params
                    .iter()
                    .enumerate()
                    .filter(|(_, (_, ptype))| {
                        // Rust-style primitive [T; N] params are packed-vector
                        // VALUES (declared at packed_width, indexed by
                        // part-select via #1745). The legacy [N]T spelling
                        // keeps the W458 module-array binding contract (ROM
                        // tables bound by name at the call site).
                        let rust_style_primitive = ptype.trim().starts_with('[')
                            && ptype.contains(';')
                            && Self::parse_array_type(ptype)
                                .map_or(false, |(_, elem)| {
                                    Self::is_primitive_scalar_type(&elem)
                                });
                        Self::parse_array_type(ptype).is_some() && !rust_style_primitive
                    })
                    .map(|(i, _)| i)
                    .collect();
                if array_param_indices.is_empty() {
                    continue;
                }

                // W459: collect call sites from module-level statements and from
                // test/invariant/bench blocks. All sites must agree on the same
                // module-level array identifier for each array parameter.
                let mut call_sites: Vec<&Node> = Vec::new();
                for decl in &ast.children {
                    match decl.kind {
                        NodeKind::StmtExpr => {
                            if let Some(expr) = decl.children.first() {
                                if expr.kind == NodeKind::ExprCall && expr.name == f.name {
                                    call_sites.push(expr);
                                }
                            }
                        }
                        NodeKind::TestBlock
                        | NodeKind::InvariantBlock
                        | NodeKind::BenchBlock => {
                            Self::collect_expr_calls(decl, &f.name, &mut call_sites);
                        }
                        _ => {}
                    }
                }

                // NO CALL SITE is not a defect. An array parameter that cannot
                // be bound to a module-level array is simply passed BY VALUE:
                // it stays a real `input [W-1:0]` and the body indexes it by
                // element slice (#1745). Refusing instead skipped the whole
                // function, which is how specs/ternary/bitnet_layer came to
                // print "function on_comb has array parameter(s) but no call
                // site" four lines above `assign result = on_comb(...)` -- the
                // emitter wrote the call and then denied it. t27#2743.
                if call_sites.is_empty() {
                    continue;
                }

                let mut fn_bindings: std::collections::HashMap<String, String> =
                    std::collections::HashMap::new();
                let mut broken = false;
                for idx in &array_param_indices {
                    let (pname, _ptype) = &f.params[*idx];
                    let mut arg_names: Vec<String> = Vec::new();
                    for call in &call_sites {
                        if let Some(arg) = call.children.get(*idx) {
                            if arg.kind == NodeKind::ExprIdentifier && !arg.name.is_empty() {
                                arg_names.push(arg.name.clone());
                            } else {
                                arg_names.push("W458_NON_ID".to_string());
                            }
                        } else {
                            arg_names.push("W458_MISSING".to_string());
                        }
                    }
                    let unique: std::collections::HashSet<String> =
                        arg_names.iter().cloned().collect();
                    // CONFLICTING call sites are not a defect either: one
                    // function used with two different arrays -- `neuronN(acts,
                    // w0, ..)` and `neuronN(acts, w1, ..)` -- cannot be
                    // specialised to one name, so it takes the by-value path
                    // like any other unbindable parameter.
                    if unique.len() != 1 {
                        broken = true;
                        break;
                    }
                    let bound = arg_names.into_iter().next().unwrap();
                    // An argument that is not a plain identifier -- an
                    // expression, or absent -- names no module array to bind
                    // to. Third form of the same situation, and the same
                    // answer: pass the array by value.
                    if bound == "W458_NON_ID" || bound == "W458_MISSING" {
                        broken = true;
                        break;
                    }
                    fn_bindings.insert(pname.clone(), bound);
                }
                if !broken {
                    bindings.insert(f.name.clone(), fn_bindings);
                    indices.insert(
                        f.name.clone(),
                        array_param_indices.into_iter().collect(),
                    );
                }
            }

            self.array_param_bindings = bindings;
            self.array_param_indices = indices;
            self.array_param_errors = errors;
        }

        // Emit top-level module
        let mod_name = self.module_name.clone();
        // #1764: in a clocked module (an `on_clock` fn is present) the registered
        // scalar `var`s ARE the module's observable state. Expose each as an
        // `output reg` data port so the design synthesizes to real flip-flops
        // instead of being dead-code-eliminated (yosys DCEs a port-less design to
        // zero cells). Gated on `on_clock`, so non-clocked specs -- and every
        // existing spec -- keep the byte-identical `(clk,rst_n,en,ready)` header.
        let has_on_clock = functions.iter().any(|f| f.name == "on_clock");
        self.exposed_output_vars.clear();
        let mut exposed_ports: Vec<(String, usize, bool)> = Vec::new();
        if has_on_clock {
            for c in &consts {
                let is_scalar = Self::parse_array_type(&c.extra_type).is_none()
                    && !Self::is_primitive_array_type(&c.extra_type)
                    && !self.struct_decls.contains_key(&c.extra_type);
                if c.extra_mutable && is_scalar {
                    let w = Self::type_to_width(&c.extra_type) as usize;
                    let signed = Self::type_is_signed(&c.extra_type);
                    exposed_ports.push((c.name.clone(), w, signed));
                    self.exposed_output_vars.insert(c.name.clone());
                }
            }
        }
        // #1764: the parameters of `on_clock` (streaming) or `on_comb`
        // (combinational) become INPUT data ports, so a spec can consume data fed
        // in on real ports (`fn on_clock(x: i16) {...}` -> `input signed [15:0] x`).
        // Only present when such a fn takes params -> existing specs unchanged.
        //
        // W699: THE WIDTH IS DERIVED OR THE PORT IS REFUSED. It is never defaulted.
        //
        // This site used `type_to_width`, whose last arm is `_ => 32`. That is
        // correct for every entry signature in the corpus today -- measured: all
        // 74 specs declaring `on_comb`/`on_clock` use only sized primitives, so
        // the default never fires. It is a LATENT defect, and W698 stepped on it:
        // widening the entry-point predicate to accept `[8]u64` produced
        //
        //     input  wire [31:0] acts,       // for a 512-bit parameter
        //
        // and nothing complained -- not the banner, not the census, not the
        // corpus column, not yosys. A silent 16x narrowing.
        //
        // `entry_port_width` returns `None` rather than a plausible number, and a
        // parameter it cannot size makes the whole entry point refuse, loudly, in
        // the generated source. T190b: the accepting side must be the stricter,
        // so anything accepted can be sized.
        let mut input_ports: Vec<(String, u32, bool)> = Vec::new();
        let mut entry_refusal: Option<String> = None;
        if let Some(oc) = functions.iter().find(|f| f.name == "on_clock" || f.name == "on_comb") {
            let mut widths: Vec<(String, u32, bool)> = Vec::new();
            for (pname, ptype) in &oc.params {
                match Self::entry_port_width(ptype) {
                    Some(w) => widths.push((pname.clone(), w, Self::type_is_signed(ptype))),
                    None => {
                        entry_refusal = Some(format!("{pname}: {ptype}"));
                        break;
                    }
                }
            }
            if entry_refusal.is_none() {
                input_ports = widths;
            }
        }
        // `on_comb` is the combinational counterpart of `on_clock`: its return is a
        // continuously-driven `output wire result` (`assign result = on_comb(...)`),
        // so a purely combinational spec (dot27, an adder, a whole MLP) synthesizes
        // to real LUTs instead of being dead-code-eliminated. Only when defined.
        let comb_result: Option<(u32, bool, Vec<String>)> = if entry_refusal.is_some() {
            None
        } else {
            functions.iter().find(|f| f.name == "on_comb").and_then(|f| {
                let w = Self::entry_port_width(&f.extra_return_type)?;
                let signed = Self::type_is_signed(&f.extra_return_type);
                let params: Vec<String> = f.params.iter().map(|(p, _)| p.clone()).collect();
                Some((w, signed, params))
            })
        };
        if comb_result.is_none() && entry_refusal.is_none() {
            if let Some(f) = functions.iter().find(|f| f.name == "on_comb") {
                if Self::entry_port_width(&f.extra_return_type).is_none() {
                    entry_refusal = Some(format!("-> {}", f.extra_return_type));
                }
            }
        }

        // W649: the boilerplate `(clk, rst_n, en)` header was emitted
        // UNCONDITIONALLY, so a spec that declares `var clk : bool = false` --
        // every testbench does, and drives it -- got `clk` as an input PORT and
        // again as `reg clk;` in the same scope. iverilog:
        // "'clk' has already been declared in this scope". 24 corpus specs.
        //
        // The spec's intent is unambiguous: it declares the signal and assigns
        // it, so the `reg` is right and the PORT is wrong. Dropping the reg --
        // the obvious reading of the error -- would have made a driven signal an
        // undrivable input. See T62.
        let declares = |n: &str| {
            consts.iter().any(|c| c.name == n) || module_regs.iter().any(|r| r == n)
        };
        self.write_line(&format!("module {} (", mod_name));
        self.indent();
        for p in ["clk", "rst_n", "en"] {
            if declares(p) {
                continue;
            }
            self.write_indent();
            self.write_line(&format!("input  wire        {},", p));
        }
        for (name, w, signed) in &input_ports {
            let range = Self::range_decl(*w);
            let signed_str = if *signed { "signed " } else { "" };
            // W650: the FOURTH unescaped emit site, and the one T53 predicted.
            // A spec parameter named `priority` produced `input [31:0] priority;`
            // -- reserved under `-g2012`, which is how every Icarus run in this
            // repository invokes iverilog. See T63.
            let name = Self::verilog_safe_identifier(name);
            self.write_indent();
            if range.is_empty() {
                self.write_line(&format!("input  wire {}{},", signed_str, name));
            } else {
                self.write_line(&format!("input  wire {}{} {},", signed_str, range, name));
            }
        }
        self.write_indent();
        let n_extra_out = exposed_ports.len() + if comb_result.is_some() { 1 } else { 0 };
        if n_extra_out == 0 {
            self.write_line("output wire        ready");
        } else {
            self.write_line("output wire        ready,");
            let mut emitted = 0;
            for (name, w, signed) in &exposed_ports {
                let range = Self::range_decl(*w as u32);
                let signed_str = if *signed { "signed " } else { "" };
                emitted += 1;
                let comma = if emitted < n_extra_out { "," } else { "" };
                self.write_indent();
                if range.is_empty() {
                    self.write_line(&format!("output reg {}{}{}", signed_str, name, comma));
                } else {
                    self.write_line(&format!("output reg {}{} {}{}", signed_str, range, name, comma));
                }
            }
            if let Some((w, signed, _)) = &comb_result {
                let range = Self::range_decl(*w);
                let signed_str = if *signed { "signed " } else { "" };
                self.write_indent();
                if range.is_empty() {
                    self.write_line(&format!("output wire {}result", signed_str));
                } else {
                    self.write_line(&format!("output wire {}{} result", signed_str, range));
                }
            }
        }
        self.dedent();
        self.write_line(");");
        // W655 (T96): a module whose header is ONLY the boilerplate
        // `(clk, rst_n, en, ready)` has no way to move a value across its own
        // boundary, so synthesis optimises the entire design away. Measured
        // across the corpus: 800 of 849 generated modules (94.2%) are in this
        // state, and the 49 that are not are all `specs/ternary/gft_*` -- the
        // difference is one naming convention, a function called `on_comb`.
        //
        // We do NOT guess a default. Picking, say, the last `pub fn` would
        // silently promote an internal helper to a public boundary, and a wrong
        // boundary is worse than none. Following T52's remedy, the ABSENCE gets
        // a reserved symbol instead: loud, greppable, and countable.
        if input_ports.is_empty() && exposed_ports.is_empty() && comb_result.is_none() {
            self.write_line(
                "// NO DATA PORTS -- this module cannot move a value across its boundary.",
            );
            self.write_line(
                "// Synthesis will optimise it to nothing. Add `fn on_comb(...) -> T` to give",
            );
            self.write_line(
                "// it a combinational surface: parameters become inputs, the return becomes",
            );
            self.write_line("// `result`. See T81.");
            // W699: and if there IS an entry point but a type has no derivable
            // width, say which one. The alternative -- the `_ => 32` default --
            // produces a port that looks right and carries a fraction of the
            // value, which is the failure T190a measured: a 512-bit parameter
            // became `input wire [31:0]` and nothing downstream noticed.
            if let Some(what) = &entry_refusal {
                self.write_line(
                    "// ENTRY POINT REFUSED -- a parameter or return has no derivable width:",
                );
                self.write_line(&format!("//     {what}"));
                self.write_line(
                    "// `[N]T` is accepted (N*width(T) is arithmetic). A slice has no length in",
                );
                self.write_line(
                    "// the type; `f64` has a size but not an encoding. Neither is guessed here.",
                );
            }
        }
        self.write_line("");

        self.indent();

        // Section: Parameters from const declarations
        if !consts.is_empty() {
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("// Parameters (from const declarations)");
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            for c in &consts {
                self.gen_verilog_const(c);
            }
            self.write_line("");
        }

        // Section: Enum parameters
        //
        // An enum reached through `use` is emitted by the SAME function as a
        // same-spec enum, because the body already spells the reference the
        // same way -- `Enum.variant` lowers to `Enum_variant` whichever spec
        // declared it. Imported ones come first: they are what the local
        // declarations may depend on, never the other way round.
        let imported_enum_nodes = self.imported_enum_nodes(ast, &enums);
        if !enums.is_empty() || !imported_enum_nodes.is_empty() {
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("// Enum constants");
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            for e in &imported_enum_nodes {
                self.gen_verilog_enum(e);
            }
            for e in &enums {
                self.gen_verilog_enum(e);
            }
            self.write_line("");
        }

        // Section: R-SI-1 compliant multiplication helper.
        // OpenLane R-SI-1 forbids the `*` operator in synthesizable RTL.
        // t27c emits `__mul_noop(a, b)` instead of `a * b`; this 64-bit
        // shift-and-add ladder is unconditionally injected so any module is
        // self-contained.
        self.write_indent();
        self.write_line("// -------------------------------------------------------");
        self.write_indent();
        self.write_line("// R-SI-1: multiplication helper (no `*` operator)");
        self.write_indent();
        self.write_line("// -------------------------------------------------------");
        self.write_indent();
        self.write_line("function [63:0] __mul_noop; // t27#1886: 64-bit, u64 products no longer truncate");
        self.write_indent();
        self.write_line("    input [63:0] a;");
        self.write_indent();
        self.write_line("    input [63:0] b;");
        self.write_indent();
        self.write_line("    integer i;");
        self.write_indent();
        self.write_line("    reg [127:0] acc;");
        self.write_indent();
        self.write_line("    begin");
        self.write_indent();
        self.write_line("        acc = 128'd0;");
        self.write_indent();
        self.write_line("        for (i = 0; i < 64; i = i + 1) begin");
        self.write_indent();
        self.write_line("            if (b[i]) acc = acc + ({64'd0, a} << i);");
        self.write_indent();
        self.write_line("        end");
        self.write_indent();
        self.write_line("        __mul_noop = acc[63:0];");
        self.write_indent();
        self.write_line("    end");
        self.write_indent();
        self.write_line("endfunction");
        self.write_line("");

        // Section: Struct → register/signal declarations
        if !structs.is_empty() {
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("// Registers (from struct declarations)");
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            // Declare struct field regs under the module-level `var` name that
            // holds the struct (e.g. `uart_state_status`), matching exactly what
            // gen_verilog_expr emits for field access. Falling back to the struct
            // type name (`uartstate_status`) leaves every field reference an
            // undeclared identifier and breaks iverilog compilation.
            let mut struct_var: std::collections::HashMap<String, String> =
                std::collections::HashMap::new();
            for c in &consts {
                if c.extra_mutable && !c.extra_type.is_empty() {
                    struct_var
                        .entry(c.extra_type.clone())
                        .or_insert_with(|| c.name.clone());
                }
            }
            for s in &structs {
                let prefix = struct_var
                    .get(&s.name)
                    .cloned()
                    .unwrap_or_else(|| s.name.to_lowercase());
                self.gen_verilog_struct(s, &prefix);
            }
            self.write_line("");
        }

        // Ready signal
        self.write_indent();
        self.write_line("assign ready = 1'b1;");
        self.write_line("");

        // Section: Functions → always blocks or sub-modules
        // A function named `on_clock` is the opt-in clocked process: it lowers to
        // an `always @(posedge clk)` that registers module-level `var` state with
        // reset and `en` gating. Every other function stays combinational. Specs
        // without an `on_clock` fn are unaffected (byte-identical output).
        let (clocked, comb): (Vec<&Node>, Vec<&Node>) =
            functions.iter().partition(|f| f.name == "on_clock");
        if !comb.is_empty() {
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("// Combinational logic (from function declarations)");
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            for f in &comb {
                self.gen_verilog_fn(f);
            }
        }
        // Clocked process: register module `var` state on the rising clock edge.
        for f in &clocked {
            self.gen_verilog_clocked_fn(f, &consts);
        }
        // `on_comb`: continuously drive the `result` output port from the
        // combinational function of the input data ports.
        if let Some((_, _, params)) = &comb_result {
            self.write_line("");
            self.write_indent();
            self.write_line(&format!("assign result = on_comb({});", params.join(", ")));
        }

        // Section: Module-level statements (e.g. calls to array-param functions)
        if !module_stmts.is_empty() {
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("// Module-level statements");
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("always @(*) begin");
            self.indent();
            for stmt in &module_stmts {
                self.gen_verilog_stmt(stmt);
            }
            self.dedent();
            self.write_indent();
            self.write_line("end");
            self.write_line("");
        }

        // W694: SAY WHAT THIS BACKEND DOES NOT LOWER.
        //
        // W692 gated the three simulation sections below on
        // `emit_test_assertions` -- correctly, because emitting `$display` into
        // output whose own help calls it synthesizable was the defect (T167).
        // But it made `gen-verilog` DROP every declared `test`, `invariant` and
        // `bench` in silence, and `suite.rs`'s honesty gate exists to catch
        // exactly that: it went from `614 declared, 3 silent` to
        // `242 declared, 375 silent`, +372 failures in the one check whose
        // stated purpose is this (T181).
        //
        // The gate accepts any artefact that NAMES its omission. That is the
        // honest repair and it is also the true statement: synthesis does not
        // lower a test. The cheap alternative -- adding 375 rows to the
        // expectations ledger -- would be adjusting the instrument until the
        // reading is comfortable, which is the failure T178b/T180 name.
        if !self.emit_test_assertions
            && (!tests.is_empty() || !invariants.is_empty() || !benches.is_empty())
        {
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("// NOT LOWERED BY THIS BACKEND");
            self.write_indent();
            self.write_line("//");
            self.write_indent();
            self.write_line("// `gen-verilog` emits synthesizable RTL. A test, an invariant and a");
            self.write_indent();
            self.write_line("// bench are simulation constructs -- yosys turns each `$display` into a");
            self.write_indent();
            self.write_line("// `$print` cell and nextpnr has no BEL to place one. They are carried by");
            self.write_indent();
            self.write_line("// `gen-verilog-for-simulation`, which lowers every declaration below.");
            self.write_indent();
            self.write_line("//");
            for t in &tests {
                self.write_indent();
                self.write_line(&format!("// test      {}", t.name));
            }
            for inv in &invariants {
                self.write_indent();
                self.write_line(&format!("// invariant {}", inv.name));
            }
            for b in &benches {
                self.write_indent();
                self.write_line(&format!("// bench     {}", b.name));
            }
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_line("");
        }

        // Section: Tests → assertions (SystemVerilog-style)
        //
        // W692: GATED ON `emit_test_assertions`, and it should always have been.
        //
        // `t27c gen-verilog --help` says "Generate SYNTHESIZABLE Verilog", and a
        // sibling command `gen-verilog-for-simulation` already exists to carry the
        // testbench. The switch that separates them -- `emit_test_assertions` --
        // has existed since the two entry points were written, and it wrapped
        // only the `$dumpfile`/`$dumpvars` pair. The test blocks below were
        // emitted UNCONDITIONALLY, which is why the two commands differed by
        // exactly four lines.
        //
        // Measured before this change (T167): 387 of 444 generating specs -- 87.2%
        // -- emitted `$display`, 43,053 calls corpus-wide, 124 in the MVP alone.
        // yosys turns each into a `$print` cell and nextpnr cannot place one:
        //
        //     ERROR: Unable to place cell '...$display$...', no BELs remaining
        //            to implement cell type '$print'
        //
        // So the command whose entire purpose is synthesis produced output that
        // could not be placed, for seven specs in eight. `t27c silicon` worked
        // around it with `delete t:$print`; this removes the need.
        if !tests.is_empty() && self.emit_test_assertions {
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("// Test assertions (from test blocks)");
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("`ifndef SIMULATION");
            // W538: enable VCD waveform capture only in simulation mode (when
            // active test assertions are emitted).  Synthesis-mode output must
            // remain unchanged so seals stay stable.
            if self.emit_test_assertions {
                self.write_indent();
                self.write_line("initial begin");
                self.indent();
                self.write_indent();
                self.write_line("$dumpfile(\"dump.vcd\");");
                self.write_indent();
                self.write_line("$dumpvars(0);");
                self.dedent();
                self.write_indent();
                self.write_line("end");
            }
            for t in &tests {
                self.gen_verilog_test(t);
            }
            self.write_indent();
            self.write_line("`endif");
            self.write_line("");
        }

        // Section: Invariants → parameter assertions
        //
        // W692: same gate. An invariant lowers to a procedural assertion, which
        // is a simulation construct exactly as a test is.
        if !invariants.is_empty() && self.emit_test_assertions {
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("// Invariant checks (compile-time assertions)");
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            for inv in &invariants {
                self.gen_verilog_invariant(inv);
            }
            self.write_line("");
        }

        // Section: Bench → initial blocks with timing
        //
        // R-VD-1 (wave-29): variable declarations are NOT allowed inside
        // procedural blocks in Verilog-2005 (Yosys/iverilog reject
        // `integer x = 0;` between `initial begin` and `end`). We therefore
        // hoist each bench's cycle counter to module scope using a unique
        // sanitized name, and reset/increment it inside the initial block.
        // W692: same gate. The section header already called these
        // "simulation only" -- and emitted them into the synthesis output anyway.
        if !benches.is_empty() && self.emit_test_assertions {
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            self.write_indent();
            self.write_line("// Benchmark blocks (simulation only)");
            self.write_indent();
            self.write_line("// -------------------------------------------------------");
            // Module-scope counter declarations (R-VD-1 fix).
            self.write_indent();
            self.write_line("`ifndef SIMULATION");
            for b in &benches {
                let counter = format!(
                    "_bench_{}_cycles",
                    Self::sanitize_identifier(&b.name)
                );
                self.write_indent();
                self.write_line(&format!("integer {} = 0;", counter));
            }
            self.write_indent();
            self.write_line("`endif");
            for b in &benches {
                let counter = format!(
                    "_bench_{}_cycles",
                    Self::sanitize_identifier(&b.name)
                );
                // W458: use standard `ifndef SIMULATION` / `endif` guards instead
                // of the non-standard `// synthesis translate_off` comments.
                // Keep the guards on STANDALONE lines wrapping the full initial
                // block so Yosys does not consume the matching `end` inside the
                // skipped region.
                self.write_indent();
                self.write_line("`ifndef SIMULATION");
                self.write_indent();
                self.write_line(&format!(
                    "initial begin : {}_bench",
                    Self::sanitize_identifier(&b.name)
                ));
                self.indent();
                // W657 (T106): a BENCH block reaches the SAME statement emitter
                // as a test block, and that emitter sets `t27_failed` at every
                // failure site (T74). The test-block emitter declares the flag;
                // this one did not, so every bench carrying an assertion emitted
                //     t27_failed = 1'b1;
                // against a name declared NOWHERE. Measured on a random sample of
                // fifteen specs in the undeclared-identifier class: ELEVEN failed
                // on exactly this -- a regression introduced by T74's own fix.
                self.write_indent();
                self.write_line("reg t27_failed;");
                let block_locals = self.gen_verilog_probe_prelude(b, &b.name);
                self.write_indent();
                self.write_line("t27_failed = 1'b0;");
                self.write_indent();
                self.write_line(&format!("$display(\"[BENCH] {} : starting\");", b.name));
                self.write_indent();
                self.write_line(&format!("{} = 0;", counter));
                self.with_call_array_temps_enabled(|this| {
                    for child in &b.children {
                        this.gen_verilog_test_stmt(child, &b.name, "BENCH");
                        this.write_indent();
                        this.write_line(&format!("{} = {} + 1;", counter, counter));
                    }
                });
                for name in block_locals {
                    self.local_types.remove(&name);
                }
                self.write_indent();
                self.write_line(&format!(
                    // W646: `%%` is not an escape in Rust's `format!` -- only
                    // `{{`/`}}` are -- so `%%0d` reached Verilog verbatim and
                    // `$display` printed the literal text `%0d cycles` followed
                    // by the value in default format. Verified against iverilog:
                    //   "%%0d cycles", n  ->  `%0d cycles         42`
                    //   "%0d cycles",  n  ->  `42 cycles`
                    // Every [BENCH] cycle line in generated Verilog was
                    // malformed. See T57.
                    "$display(\"[BENCH] {} : %0d cycles\", {});",
                    b.name, counter
                ));
                // W657 (T106): the bench verdict was UNCONDITIONAL -- the same
                // defect T74 fixed for test blocks and left here. A bench that
                // printed FAILED then printed PASSED immediately after.
                self.write_indent();
                self.write_line(&format!(
                    "if (t27_failed) $display(\"[BENCH] {} : FAILED\"); else $display(\"[BENCH] {} : PASSED\");",
                    b.name, b.name
                ));
                self.dedent();
                self.write_indent();
                self.write_line("end");
                self.write_indent();
                self.write_line("`endif");
            }
            self.write_line("");
        }

        self.dedent();
        self.write_line("endmodule");
        self.write_line("");
        self.write_line("`default_nettype wire");
    }

    pub(crate) fn gen_verilog_const(&mut self, node: &Node) {
        self.write_indent();

        if node.extra_mutable {
            self.gen_verilog_var(node);
            return;
        }

        // Type alias (e.g. `const GF16 = u16;`, `const TernaryWord = [N]u8;`).
        // Verilog has no typedef and the alias carries no runtime value, so emitting it
        // as `parameter [31:0] GF16 = u16;` is invalid (non-numeric RHS). Emit a comment.
        if node.children.len() == 1 && node.children[0].kind == NodeKind::ExprIdentifier {
            let target = &node.children[0].name;
            // A pure type (alias). NOT a value: array literals like `[32]u16{0x..}` carry
            // a `{...}` initializer and are LUT constants, not type aliases — exclude those.
            let looks_like_type = !target.contains('{')
                && (target.starts_with('[')
                    || target.chars().next().map(|c| c.is_uppercase()).unwrap_or(false)
                    || matches!(target.as_str(),
                        "u8"|"u16"|"u32"|"u64"|"usize"|"i8"|"i16"|"i32"|"i64"|"bool"|"trit"|"f32"|"f64"));
            if looks_like_type {
                self.write_line(&format!("// type alias: {} = {} (no Verilog typedef)", node.name, target));
                return;
            }
        }

        // W533: bare scalar structs are lowered as a single packed
        // parameter/localparam. Arrays of scalar structs keep the W528 path below.
        if Self::parse_array_type(&node.extra_type).is_none()
            && self.is_lowerable_scalar_struct_type(&node.extra_type)
        {
            let base = Self::base_type_name(&node.extra_type);
            let width = self.element_width(&base);
            let range = Self::range_decl(width);
            self.write_indent();
            if node.extra_pub {
                self.write("parameter ");
            } else {
                self.write("localparam ");
            }
            if !range.is_empty() {
                self.write(&format!("{} ", range));
            }
            self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
            if !node.children.is_empty() {
                self.gen_verilog_expr(&node.children[0]);
            } else {
                self.write(&format!("{}'d0", width));
            }
            self.write_line(";");
            return;
        }

        // W589: module-level multi-dimensional arrays of scalar structs
        // initialized by a function call are lowered as a single packed
        // parameter/localparam, assigned directly from the function's packed
        // return value.
        if let Some((_dims, elem_type)) = Self::parse_array_type(&node.extra_type) {
            if self.struct_decls.contains_key(&elem_type)
                && !node.children.is_empty()
                && node.children[0].kind == NodeKind::ExprCall
            {
                let width = self.packed_width(&node.extra_type);
                let signed = self.packed_signed(&node.extra_type);
                let range = Self::range_decl(width);
                self.write_indent();
                if node.extra_pub {
                    self.write("parameter ");
                } else {
                    self.write("localparam ");
                }
                if signed {
                    self.write("signed ");
                }
                if !range.is_empty() {
                    self.write(&format!("{} ", range));
                }
                self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                self.gen_verilog_expr(&node.children[0]);
                self.write_line(";");
                return;
            }
        }

        // W528: multi-dimensional arrays of scalar structs are lowered as a
        // single packed parameter/localparam, matching the function-local
        // packed-vector AoS layout.
        if let Some((_dims, elem_type)) = Self::parse_array_type(&node.extra_type) {
            if self.struct_decls.contains_key(&elem_type) {
                let width = self.packed_width(&node.extra_type);
                let signed = self.packed_signed(&node.extra_type);
                self.write_indent();
                if node.extra_pub {
                    self.write("parameter ");
                } else {
                    self.write("localparam ");
                }
                if signed {
                    self.write("signed ");
                }
                let range = Self::range_decl(width);
                if !range.is_empty() {
                    self.write(&format!("{} ", range));
                }
                self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                let init_node = if !node.children.is_empty() {
                    match node.children[0].kind {
                        NodeKind::ExprArrayLiteral => Some(node.children[0].clone()),
                        NodeKind::ExprIdentifier => {
                            self.parse_array_literal_text(&node.children[0].name)
                        }
                        _ => None,
                    }
                } else {
                    None
                };
                if let Some(init) = init_node {
                    self.emit_packed_array_literal_concat(
                        &init, &node.extra_type);
                } else {
                    self.write(&format!("{}'d0", width));
                }
                self.write_line(";");
                return;
            }
        }

        // W545: module-level primitive scalar arrays initialized by a function
        // call are stored as a packed vector so the function's packed return
        // value can be assigned directly.  Static indexing is lowered as
        // bit-slices in try_emit_primitive_array_access.
        if let Some((dims, elem_type)) = Self::primitive_array_info(&node.extra_type
        ) {
            if !node.children.is_empty()
                && node.children[0].kind == NodeKind::ExprCall
            {
                let width = self.packed_width(&node.extra_type);
                let signed = self.packed_signed(&node.extra_type);
                let range = Self::range_decl(width);
                self.write_indent();
                if node.extra_pub {
                    self.write("parameter ");
                } else {
                    self.write("localparam ");
                }
                if signed {
                    self.write("signed ");
                }
                if !range.is_empty() {
                    self.write(&format!("{} ", range));
                }
                self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                self.gen_verilog_expr(&node.children[0]);
                self.write_line(";");
                self.module_packed_primitive_arrays.insert(
                    node.name.clone(),
                    (dims.clone(), elem_type.clone()),
                );
                return;
            }
        }

        // Determine if this is an array constant (LUT)
        // W382/W383: array type may come from the type annotation (e.g. "[4]u16")
        // in addition to the legacy extra_size path. Restored from Wave Loop 455.
        let type_array = Self::parse_array_type(&node.extra_type);
        let is_array = !node.extra_size.is_empty() || type_array.is_some();

        if is_array {
            // W383: array-constant lowering. If the type annotation is an array
            // type (e.g. "[4]u16") and the initializer is an array literal, emit a
            // synthesizable Verilog memory initialized in an initial block.
            let safe_name = Self::verilog_safe_identifier(&node.name);
            let has_array_literal = !node.children.is_empty()
                && node.children[0].kind == NodeKind::ExprArrayLiteral;

            if let Some((array_dims, elem_type)) = type_array {
                // master's parse_array_type returns every dimension; a flat Verilog
                // memory needs the total element count, so fold the dims.
                let array_size: usize = array_dims.iter().product();
                let elem_width = Self::type_to_width(&elem_type);
                let elem_signed = Self::type_is_signed(&elem_type);
                let elem_signed_str = if elem_signed { "signed " } else { "" };
                let elem_range = Self::range_decl(elem_width);
                let elem_range_str = if elem_range.is_empty() {
                    String::new()
                } else {
                    format!("{} ", elem_range)
                };
                self.write_line(&format!("// LUT: {} [{}] {}", safe_name, array_size, elem_type)
                );
                // W459: emit optional ROM-style attribute (block/distributed).
                if !node.extra_pragma.is_empty() {
                    self.write_indent();
                    self.write_line(&format!("(* {} *)", node.extra_pragma));
                }
                self.write_indent();
                self.write_line(&format!(
                    "reg {}{} {} [0:{}];",
                    elem_signed_str, elem_range_str, safe_name, array_size - 1
                ));
                if has_array_literal {
                    self.write_indent();
                    self.write_line("initial begin");
                    self.indent();
                    let child = &node.children[0];
                    for (i, elem) in child.children.iter().enumerate() {
                        if i >= array_size {
                            break;
                        }
                        self.write_indent();
                        self.write(&format!("{}[{}] = ", safe_name, i));
                        self.gen_verilog_expr(elem);
                        self.write_line(";");
                    }
                    self.dedent();
                    self.write_indent();
                    self.write_line("end");
                }
            } else if !node.children.is_empty() {
                // Legacy extra_size path: emit as individual localparams for each element
                let child = &node.children[0];
                // R-CA-1 (Wave 28): array-of-struct / array-of-array initializers
                // currently degrade into `/* array ... */` block-comments through
                // gen_verilog_expr, producing `localparam ... = /* comment */;`
                // which is not parseable by Yosys ("syntax error, unexpected ';'").
                // Replace the initializer with literal `0` and a TODO comment so
                // the declaration is syntactically valid Verilog. Downstream
                // emitter passes that reference this symbol still resolve; the
                // semantic gap (true per-element initialization) is tracked as a
                // separate emitter follow-up.
                let is_unsupported_aggregate = matches!(
                    child.kind,
                    NodeKind::ExprArrayLiteral | NodeKind::ExprStructLit
                );
                if child.kind == NodeKind::ExprLiteral && child.value.contains(',') {
                    // Multiple values packed into a single literal — just comment
                    self.write_indent();
                    self.write(&format!("// localparam {} = ", node.name));
                    self.gen_verilog_expr(child);
                    self.write_line(";");
                } else {
                    self.write_indent();
                    if node.extra_pub {
                        self.write("parameter ");
                    } else {
                        self.write("localparam ");
                    }
                    // Determine width from type
                    let width = Self::type_to_width(&node.extra_type);
                    let signed = Self::type_is_signed(&node.extra_type);
                    if signed {
                        self.write("signed ");
                    }
                    let range = Self::range_decl(width);
                    if !range.is_empty() {
                        self.write(&format!("{} ", range));
                    }
                    self.write(&format!(
                        "{} = ",
                        Self::verilog_safe_identifier(&node.name)
                    ));
                    if is_unsupported_aggregate {
                        // R-CA-1 fix: emit a synthesizable scalar zero in place
                        // of the unsupported aggregate initializer.
                        self.write("0");
                        let kind_label = match child.kind {
                            NodeKind::ExprArrayLiteral => "array literal",
                            NodeKind::ExprStructLit => "struct literal",
                            _ => "aggregate literal",
                        };
                        self.write(&format!(
                            " /* TODO: {} initializer not yet lowered to Verilog */",
                            kind_label
                        ));
                    } else {
                        self.gen_verilog_expr(&node.children[0]);
                    }
                    self.write_line(";");
                }
            } else {
                self.write_indent();
                self.write_line(&format!("// localparam {} (array — see spec)", node.name));
            }
        } else {
            // Simple scalar constant
            let is_float = Self::type_is_float(&node.extra_type);
            if node.extra_pub {
                self.write("parameter ");
            } else {
                self.write("localparam ");
            }

            if is_float {
                // W458: real-valued constants must use the `real` keyword, not a
                // bit-vector range, or Yosys emits "real-value assignment
                // to non-real variable" warnings.
                self.write("real ");
            } else {
                // Determine width from type
                let width = Self::type_to_width(&node.extra_type);
                let signed = Self::type_is_signed(&node.extra_type);
                if signed {
                    self.write("signed ");
                }
                let range = Self::range_decl(width);
                if !range.is_empty() {
                    self.write(&format!("{} ", range));
                }
            }

            self.write(&format!(
                "{} = ",
                Self::verilog_safe_identifier(&node.name)
            ));
            if !node.children.is_empty() {
                let child = &node.children[0];
                // R-CA-1 (Wave 28): aggregate literals (ExprArrayLiteral /
                // ExprStructLit) emit as `/* ... */` block-comments, which
                // produces `localparam ... = /* ... */;` — invalid Verilog.
                // Replace with synthesizable `0` and a TODO comment.
                if matches!(
                    child.kind,
                    NodeKind::ExprArrayLiteral | NodeKind::ExprStructLit
                ) {
                    let kind_label = match child.kind {
                        NodeKind::ExprArrayLiteral => "array literal",
                        NodeKind::ExprStructLit => "struct literal",
                        _ => "aggregate literal",
                    };
                    self.write(&format!(
                        "0 /* TODO: {} initializer not yet lowered to Verilog */",
                        kind_label
                    ));
                } else {
                    self.gen_verilog_expr(child);
                }
            } else {
                self.write("0");
            }
            self.write_line(";");
        }
    }

    pub(crate) fn gen_verilog_var(&mut self, node: &Node) {
        // W533: bare scalar structs are lowered as a single packed-vector register
        // with procedural whole-struct init.
        if Self::parse_array_type(&node.extra_type).is_none()
            && self.is_lowerable_scalar_struct_type(&node.extra_type)
        {
            let base = Self::base_type_name(&node.extra_type);
            let width = self.element_width(&base);
            self.write_indent();
            self.write_line(&format!("reg [{}:0] {};", width.saturating_sub(1), node.name),
            );
            if !node.children.is_empty() {
                self.write_indent();
                self.write_line("initial begin");
                self.indent();
                self.write_indent();
                self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                self.gen_verilog_expr(&node.children[0]);
                self.write_line(";");
                self.dedent();
                self.write_indent();
                self.write_line("end");
            }
            self.write_line("");
            return;
        }

        // W589: module-level multi-dimensional arrays of scalar structs
        // initialized by a function call are lowered as a single packed-vector
        // register, assigned wholesale from the function's packed return value.
        if let Some((_dims, elem_type)) = Self::parse_array_type(&node.extra_type) {
            if self.struct_decls.contains_key(&elem_type)
                && !node.children.is_empty()
                && node.children[0].kind == NodeKind::ExprCall
            {
                let width = self.packed_width(&node.extra_type);
                let signed = self.packed_signed(&node.extra_type);
                let signed_str = if signed { "signed " } else { "" };
                let range = Self::range_decl(width);
                self.write_indent();
                self.write(&format!("reg {}{}", signed_str, range));
                if !range.is_empty() {
                    self.write(" ");
                }
                self.write_line(&format!("{};", node.name),
                );
                self.write_indent();
                self.write_line("initial begin");
                self.indent();
                self.write_indent();
                self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                self.gen_verilog_expr(&node.children[0]);
                self.write_line(";");
                self.dedent();
                self.write_indent();
                self.write_line("end");
                self.write_line("");
                return;
            }
        }

        // W528: multi-dimensional arrays of scalar structs are lowered as a
        // single packed-vector register with procedural per-element init.
        if let Some((_dims, elem_type)) = Self::parse_array_type(&node.extra_type) {
            if self.struct_decls.contains_key(&elem_type) {
                let width = self.packed_width(&node.extra_type);
                self.write_indent();
                self.write_line(
                    &format!("reg [{}:0] {};", width.saturating_sub(1), node.name),
                );
                if !node.children.is_empty() {
                    self.write_indent();
                    self.write_line("initial begin");
                    self.indent();
                    let init_node = match node.children[0].kind {
                        NodeKind::ExprArrayLiteral => node.children[0].clone(),
                        NodeKind::ExprIdentifier => {
                            self.parse_array_literal_text(&node.children[0].name)
                                .unwrap_or_else(|| node.children[0].clone())
                        }
                        _ => node.children[0].clone(),
                    };
                    self.emit_packed_struct_array_init(
                        &Self::verilog_safe_identifier(&node.name),
                        &node.extra_type,
                        &init_node,
                    );
                    self.dedent();
                    self.write_indent();
                    self.write_line("end");
                }
                self.write_line("");
                return;
            }
        }

        // W545: module-level primitive scalar arrays initialized by a function
        // call are stored as a packed vector so the function's packed return
        // value can be assigned directly in an initial block.
        if let Some((dims, elem_type)) = Self::primitive_array_info(
            &node.extra_type
        ) {
            if !node.children.is_empty()
                && node.children[0].kind == NodeKind::ExprCall
            {
                let width = self.packed_width(&node.extra_type);
                let signed = self.packed_signed(&node.extra_type);
                let signed_str = if signed { "signed " } else { "" };
                let range = Self::range_decl(width);
                self.write_indent();
                self.write(&format!("reg {}{}", signed_str, range));
                if !range.is_empty() {
                    self.write(" ");
                }
                self.write_line(&format!("{};", node.name));
                self.write_indent();
                self.write_line("initial begin");
                self.indent();
                self.write_indent();
                self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                self.gen_verilog_expr(&node.children[0]);
                self.write_line(";");
                self.dedent();
                self.write_indent();
                self.write_line("end");
                self.write_line("");
                self.module_packed_primitive_arrays.insert(
                    node.name.clone(),
                    (dims.clone(), elem_type.clone()),
                );
                return;
            }
        }

        // W531: module-level arrays of primitive scalars are lowered as
        // unpacked Verilog arrays so that signed widths and variable indices
        // are preserved.
        if Self::is_primitive_array_type(&node.extra_type) {
            let (dims, elem_type) = Self::primitive_array_info(&node.extra_type
            ).unwrap_or((Vec::new(), "u32".to_string()));
            let elem_w = Self::type_to_width(&elem_type).max(1) as usize;
            let signed = Self::type_is_signed(
                &Self::parse_array_type(&node.extra_type)
                    .map(|(_, et)| et)
                    .unwrap_or_default(),
            );
            let signed_str = if signed { "signed " } else { "" };
            let dims_str = dims
                .iter()
                .map(|d| format!("[0:{}]", d - 1))
                .collect::<String>();
            self.write_indent();
            // W457: a `pragma ram_style/rom_style` attached to this array `var`
            // is emitted as a Verilog attribute on the memory declaration.
            let pragma = if !node.extra_pragma.is_empty() {
                format!("(* {} *) ", node.extra_pragma)
            } else {
                String::new()
            };
            self.write_line(
                &format!(
                    "{}reg {}{}[{}:0] {}{};",
                    pragma, signed_str, "", elem_w - 1, node.name, dims_str
                ),
            );
            if !node.children.is_empty() {
                self.write_indent();
                self.write_line("initial begin");
                self.indent();
                let init_node = match node.children[0].kind {
                    NodeKind::ExprArrayLiteral => node.children[0].clone(),
                    NodeKind::ExprIdentifier => {
                        self.parse_array_literal_text(&node.children[0].name
                        ).unwrap_or_else(|| node.children[0].clone())
                    }
                    _ => node.children[0].clone(),
                };
                self.emit_unpacked_primitive_array_init(
                    &node.name,
                    &node.extra_type,
                    &init_node,
                );
                self.dedent();
                self.write_indent();
                self.write_line("end");
            }
            self.write_line("");
            return;
        }

        let width = Self::type_to_width(&node.extra_type);
        let signed = Self::type_is_signed(&node.extra_type);
        let signed_str = if signed { "signed " } else { "" };
        let range = Self::range_decl(width);
        let range_str = if range.is_empty() {
            String::new()
        } else {
            format!("{} ", range)
        };
        // W382: array type may come from the type annotation (e.g. "[4]u16") in
        // addition to the legacy extra_size path used by array literals.
        let type_array = Self::parse_array_type(&node.extra_type);
        // W382/W383: array type may come from the type annotation (e.g. "[4]u16")
        // in addition to the legacy extra_size path. Restored from Wave Loop 455.
        let type_array = Self::parse_array_type(&node.extra_type);
        let is_array = !node.extra_size.is_empty() || type_array.is_some();
        let safe_name = Self::verilog_safe_identifier(&node.name);

        if let Some((array_dims, elem_type)) = type_array {
            // master's parse_array_type returns every dimension; a flat Verilog
            // memory needs the total element count, so fold the dims.
            let array_size: usize = array_dims.iter().product();
            // W382: emit a true synthesizable Verilog memory so that indexing
            // expressions like mem[i] resolve to memory access, not bit-select.
            let elem_width = Self::type_to_width(&elem_type);
            let elem_signed = Self::type_is_signed(&elem_type);
            let elem_signed_str = if elem_signed { "signed " } else { "" };
            let elem_range = Self::range_decl(elem_width);
            let elem_range_str = if elem_range.is_empty() {
                String::new()
            } else {
                format!("{} ", elem_range)
            };
            if !node.extra_pragma.is_empty() {
                self.write_line(&format!("(* {} *)", node.extra_pragma));
            }
            self.write_line(&format!(
                "reg {}{} {} [0:{}];",
                elem_signed_str, elem_range_str, safe_name, array_size - 1
            ));
            if !node.children.is_empty() {
                self.write_indent();
                self.write_line("initial begin");
                self.indent();
                let child = &node.children[0];
                if child.kind == NodeKind::ExprArrayLiteral {
                    for (i, elem) in child.children.iter().enumerate() {
                        if i < array_size {
                            self.write_indent();
                            self.write(&format!("{}[{}] = ", safe_name, i));
                            self.gen_verilog_expr(elem);
                            self.write_line(";");
                        }
                    }
                } else {
                    self.write_indent();
                    self.write("// initializer: ");
                    self.gen_verilog_expr(child);
                    self.write_line("");
                }
                self.dedent();
                self.write_indent();
                self.write_line("end");
            }
        } else if is_array {
            self.write_line(&format!("// var: {} [{}]", node.name, node.extra_size));
            let array_size: usize = node.extra_size.parse().unwrap_or(1);
            for i in 0..array_size {
                self.write_indent();
                self.write_line(&format!(
                    "reg {}{}{}_{};",
                    signed_str, range_str, safe_name, i
                ));
            }
            if !node.children.is_empty() {
                self.write_indent();
                self.write_line("initial begin");
                self.indent();
                let child = &node.children[0];
                if child.kind == NodeKind::ExprArrayLiteral {
                    for (i, elem) in child.children.iter().enumerate() {
                        if i < array_size {
                            self.write_indent();
                            self.write(&format!("{}_{} = ", safe_name, i));
                            self.gen_verilog_expr(elem);
                            self.write_line(";");
                        }
                    }
                } else {
                    self.write_indent();
                    self.write(&format!("// initializer: "));
                    self.gen_verilog_expr(child);
                    self.write_line("");
                }
                self.dedent();
                self.write_indent();
                self.write_line("end");
            }
        } else {
            // An exposed output-reg var is already declared in the ANSI port
            // header; emit only its power-on initializer here.
            if self.exposed_output_vars.contains(&node.name) {
                self.write_line(&format!("// {} exposed as output reg port", node.name));
            } else {
                self.write(&format!(
                    "reg {}{}{};",
                    signed_str, range_str, safe_name
                ));
                self.write_line("");
            }
            if !node.children.is_empty() {
                self.write_indent();
                self.write_line("initial begin");
                self.indent();
                self.write_indent();
                self.write(&format!("{} = ", safe_name));
                self.gen_verilog_expr(&node.children[0]);
                self.write_line(";");
                self.dedent();
                self.write_indent();
                self.write_line("end");
            }
        }
        self.write_line("");
    }

    /// The enums this module imports AND actually names, as `EnumDecl` nodes
    /// so they go through the same emitter as a same-spec enum.
    ///
    /// Two filters, both deliberate:
    ///
    /// * **Referenced only.** An unused `localparam` is harmless to a
    ///   simulator, but emitting one per imported enum would rewrite the
    ///   generated Verilog of every spec that merely imports a module with an
    ///   enum in it. Only `Enum.variant` references pull anything in.
    /// * **Never shadow.** If the module already declares that name, or
    ///   already declares the `Enum_variant` identifier by another route, the
    ///   import is dropped. A redeclaration is a compile error, so this pass
    ///   must only ever ADD a declaration that nothing else provides.
    pub(crate) fn imported_enum_nodes(&self, ast: &Node, local_enums: &[&Node]) -> Vec<Node> {
        if self.imported_enums.is_empty() {
            return Vec::new();
        }
        let mut referenced: std::collections::HashSet<String> =
            std::collections::HashSet::new();
        Self::collect_field_access_bases(ast, &mut referenced);
        if referenced.is_empty() {
            return Vec::new();
        }

        let mut taken: std::collections::HashSet<String> = std::collections::HashSet::new();
        for decl in &ast.children {
            if !decl.name.is_empty() {
                taken.insert(decl.name.clone());
            }
        }
        for e in local_enums {
            for v in &e.children {
                taken.insert(format!("{}_{}", e.name, v.name));
            }
        }

        let mut out: Vec<Node> = Vec::new();
        for (name, variants) in &self.imported_enums {
            if !referenced.contains(name) || taken.contains(name) {
                continue;
            }
            if variants
                .iter()
                .any(|(variant, _)| taken.contains(&format!("{}_{}", name, variant)))
            {
                continue;
            }
            let mut node = Node::new(NodeKind::EnumDecl);
            node.name = name.clone();
            for (variant, value) in variants {
                let mut child = Node::new(NodeKind::EnumVariant);
                child.name = variant.clone();
                child.value = value.clone();
                taken.insert(format!("{}_{}", name, variant));
                node.children.push(child);
            }
            out.push(node);
        }
        out
    }

    /// The `Enum` half of every `Enum.variant`-shaped reference in the tree.
    ///
    /// This is the same shape `gen_verilog_expr` lowers to `Enum_variant`, so
    /// asking it what the body names is asking exactly the right question.
    pub(crate) fn collect_field_access_bases(node: &Node, out: &mut std::collections::HashSet<String>) {
        if node.kind == NodeKind::ExprFieldAccess {
            if let Some(base) = node.children.first() {
                if base.kind == NodeKind::ExprIdentifier {
                    out.insert(base.name.clone());
                }
            }
        }
        for child in &node.children {
            Self::collect_field_access_bases(child, out);
        }
    }

    pub(crate) fn gen_verilog_enum(&mut self, node: &Node) {
        self.write_indent();
        self.write_line(&format!("// enum {}", node.name));
        for (i, variant) in node.children.iter().enumerate() {
            self.write_indent();
            if !variant.value.is_empty() {
                self.write_line(&format!(
                    "localparam {}_{} = {};",
                    node.name, variant.name, variant.value
                ));
            } else {
                self.write_line(&format!(
                    "localparam {}_{} = {};",
                    node.name, variant.name, i
                ));
            }
        }
    }

    pub(crate) fn gen_verilog_struct(&mut self, node: &Node, reg_prefix: &str) {
        self.write_indent();
        self.write_line(&format!("// struct {}", node.name));
        if Self::is_lowerable_scalar_struct(&node.name, &self.struct_decls) {
            // W533: lowerable scalar structs are emitted as packed vectors at their
            // use sites (module-level const/var or function-local reg). No per-field
            // registers are needed.
            self.write_indent();
            self.write_line(&format!(
                "// struct {} lowered as packed vector ({} bits)",
                node.name,
                self.element_width(&node.name)
            ));
            return;
        }
        self.write_indent();
        self.write_line(&format!(
                "// UNSUPPORTED_ICARUS: struct {} contains non-lowerable fields",
                node.name
            ));
        for field in &node.children {
            self.write_indent();
            let width = Self::type_to_width(&field.extra_type);
            let signed = Self::type_is_signed(&field.extra_type);

            let signed_str = if signed { "signed " } else { "" };
            let range = Self::range_decl(width);
            let range_str = if range.is_empty() {
                String::new()
            } else {
                format!("{} ", range)
            };

            // Check if field type is an array (has extra_size)
            let array_suffix = if !field.extra_size.is_empty() {
                // For array fields, we can't easily determine the size at this point
                // Use a comment indicating the array dimension
                format!(" /* [{}] */", field.extra_size)
            } else {
                String::new()
            };

            self.write_line(&format!(
                "reg {}{}{}_{}; // {}.{}{}",
                signed_str,
                range_str,
                reg_prefix,
                field.name,
                node.name,
                field.name,
                array_suffix,
            ));
        }
    }

    pub(crate) fn gen_verilog_fn(&mut self, node: &Node) {
        self.current_fn_name = node.name.clone();
        // W458: keyed by the original (unsanitized) fn name -- the
        // array_param_bindings map is keyed by it. Dropped by batch merge #1783,
        // which left the binding lookup consulting an empty key.
        self.current_fn_name_original = node.name.clone();
        self.current_fn_return_type = node.extra_return_type.clone();
        self.param_widths.clear();
        self.local_types.clear();
        self.param_types.clear();
        self.local_packed_primitive_arrays.clear();
        // W657 (T103): register this function's PARAMETER types.
        //
        // `param_types` is read at nine sites to decide whether a `base.field`
        // access can take the PACKED path -- `base[off +: w]` against the
        // `input [W-1:0] base` that is actually declared. It was populated in
        // `gen_verilog_clocked_fn` and NOT here, so every ordinary function
        // cleared the map and left it empty. Every struct-typed parameter then
        // fell through to the flatten fallback and emitted `base_field`, a name
        // declared NOWHERE:
        //
        //     input [31:0] debouncer;            <- declared PACKED
        //     ...
        //     result_last_exec_ms = ...;         <- emitted FLATTENED
        //
        // iverilog: "Could not find variable `result_last_exec_ms'". Measured as
        // 489 of 618 non-compiling specs -- 79.1%, the largest single cause in
        // the corpus (T102).
        //
        // This is T75's and T78's shape a third time: two branches of one
        // feature, one populated and one not, with nothing in the type system
        // constraining the divergence to the concern the branch is named for.
        for (pname, ptype) in &node.params {
            self.param_types.insert(pname.clone(), ptype.clone());
        }
        // W527: cache local variable types for array-of-struct resolution.
        for stmt in &node.children {
            if stmt.kind == NodeKind::StmtLocal && !stmt.name.is_empty() {
                // #2325: an UNANNOTATED local (`var result = make_config(...)`)
                // recorded an empty type, so `result.port_count` fell past the
                // part-select branch and flattened to the unbound
                // `result_port_count` (hir.v, memory.v, timing.v). Recover the
                // type from the callee when the initializer is a call, exactly
                // as the test-block binding path does since #2413. Only walks
                // top-level statements, matching the existing registration.
                let ty = if stmt.extra_type.is_empty() {
                    match stmt.children.first() {
                        // `var x = make_thing(...)` -- the callee's return type.
                        Some(c) if c.kind == NodeKind::ExprCall => self
                            .fn_return_types
                            .get(&c.name)
                            .cloned()
                            .unwrap_or_default(),
                        // `var result = mem;` -- copy of a param or an earlier
                        // local. This is the shape that actually dominates the
                        // corpus (hir.t27's mem_add_port and its siblings): the
                        // call-only version measured ZERO change over the fpga
                        // set before this arm was added.
                        Some(c) if c.kind == NodeKind::ExprIdentifier => self
                            .param_types
                            .get(&c.name)
                            .or_else(|| self.local_types.get(&c.name))
                            .cloned()
                            .unwrap_or_default(),
                        _ => String::new(),
                    }
                } else {
                    stmt.extra_type.clone()
                };
                self.local_types.insert(stmt.name.clone(), ty);
            }
        }
        for (pname, ptype) in &node.params {
            // W528: packed width for array-of-struct parameters; primitive width
            // for scalar parameters.
            self.param_widths
                .insert(pname.clone(), self.packed_width(ptype) as usize);
            self.param_types
                .insert(pname.clone(), ptype.clone());
        }
        self.write_line("");
        self.write_indent();
        self.write_line(&format!("// function: {}", node.name));

        // W458: if this function has array parameter(s) and the binding could
        // not be resolved from the module-level call site, emit an error
        // comment and skip the function entirely.
        let array_param_error = self.array_param_errors.get(&node.name).cloned();
        if let Some(err) = array_param_error {
            self.write_indent();
            self.write_line(&format!("// ERROR: {}", err));
            self.write_indent();
            self.write_line("// (skipping function due to unsupported array parameter binding)");
            self.current_fn_name.clear();
            self.current_fn_name_original.clear();
            self.current_fn_return_type.clear();
            self.param_widths.clear();
            self.local_arrays.clear();
            return;
        }

        // Emit as a Verilog function declaration
        // W380: tuple return types are packed; non-tuple types keep scalar width.
        let ret_width = if !node.extra_return_type.is_empty() {
            self.packed_width(&node.extra_return_type)
        } else {
            32
        };
        let ret_signed = if !node.extra_return_type.is_empty() {
            self.packed_signed(&node.extra_return_type)
        } else {
            false
        };

        // W655 (T95): a float return becomes Verilog `real`, not an integer
        // vector. See `type_is_float`.
        let ret_is_float = Self::type_is_float(&node.extra_return_type);
        let signed_str = if ret_is_float {
            ""
        } else if ret_signed {
            "signed "
        } else {
            ""
        };
        let range_str = if ret_is_float {
            "real ".to_string()
        } else {
            let range = Self::range_decl(ret_width);
            if range.is_empty() {
                String::new()
            } else {
                format!("{} ", range)
            }
        };

        let fn_name = Self::verilog_safe_identifier(&node.name);

        // void functions → task; others → function
        //
        // W705: THERE ARE TWO SPELLINGS OF VOID AND THIS TESTED ONE.
        //
        // `fn f() -> void` sets the field to "void"; `fn f()` with no arrow
        // leaves it EMPTY, and the display path a few lines below prints that
        // empty string as "auto". So a parameterless, returnless `fn tick()`
        // was emitted as
        //
        //     function [31:0] tick;   // -> auto
        //
        // and called in statement position as `tick(1'b0);` -- a task enable
        // naming a function, with an argument invented for a function that
        // takes none.
        //
        // iverilog ACCEPTS this, with a warning:
        //     User function 'tick' is being called as a task.
        // yosys does not:
        //     ERROR: Can't resolve task name `\tick'.
        //
        // That divergence is why it survived: the corpus metric compiles with
        // iverilog, so a construct only yosys rejects is invisible to it. 28
        // specs are in this shape, every one a testbench declaring `fn tick()`.
        if node.extra_return_type == "void" || node.extra_return_type.is_empty() {
            self.write_indent();
            self.write_line(&format!("task {};", fn_name));
        } else {
            self.write_indent();
            self.write_line(&format!(
                "function {}{}{}; // -> {}",
                signed_str,
                range_str,
                fn_name,
                if node.extra_return_type.is_empty() {
                    "auto"
                } else {
                    &node.extra_return_type
                },
            ));
        }

        self.indent();

        // Emit parameters as input declarations. W458: array parameters that
        // are bound to a module-level array are not emitted as scalar inputs;
        // the function body references the module array by name directly.
        for (pname, ptype) in &node.params {
            if Self::parse_array_type(ptype).is_some() {
                if self
                    .array_param_bindings
                    .get(&node.name)
                    .map_or(false, |b| b.contains_key(pname))
                {
                    continue;
                }
            }
            self.write_indent();
            // W655 (T95): a float parameter becomes `real` too, or the
            // argument is narrowed at the boundary and the sign is lost.
            let p_is_float = Self::type_is_float(ptype);
            let pw = self.packed_width(ptype);
            let ps = self.packed_signed(ptype);
            let ps_str = if p_is_float || !ps { "" } else { "signed " };
            let pr_str = if p_is_float {
                "real ".to_string()
            } else {
                let pr = Self::range_decl(pw);
                if pr.is_empty() {
                    String::new()
                } else {
                    format!("{} ", pr)
                }
            };
            let safe_pname = Self::verilog_safe_identifier(pname);
            self.write_line(&format!("input {}{}{};", ps_str, pr_str, safe_pname));
        }
        // Verilog requires a function to have at least one input port. A
        // zero-argument function reads module state and returns a value; give it
        // an unused dummy input so iverilog/Yosys accept the declaration.
        if node.params.is_empty() && node.extra_return_type != "void" {
            self.write_indent();
            self.write_line("input _unused;");
        }

        // Emit body
        if node.children.is_empty() {
            self.write_indent();
            self.write_line("// TODO: implement");
        } else {
            // Name the body block: Verilog-2001 forbids local declarations in an
            // UNNAMED begin/end (a function that declares a local `reg` inside its
            // body would need SystemVerilog otherwise).
            self.write_indent();
            self.write_line(&format!("begin : {}_body", node.name));
            self.indent();
            // #1741: Verilog forbids a declaration after a procedural statement
            // (iverilog rejects it, in the body block AND in nested loop/if
            // blocks), so hoist every local's `reg` declaration -- at any depth
            // -- to the top of the function body block, then emit the body with
            // each StmtLocal reduced to its assignment (Init phase). A reg
            // declared inside a loop is fine to declare once and reassign each
            // iteration.
            let mut decls: Vec<&Node> = Vec::new();
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            Self::collect_fn_local_decls(&node.children, &mut decls, &mut seen);
            for d in decls {
                self.emit_local(d, LocalEmitPhase::Decl);
            }
            // W648: loop variables, hoisted the same way and for the same
            // reason. See T60.
            let mut loop_vars: Vec<String> = Vec::new();
            Self::collect_fn_loop_vars(&node.children, &mut loop_vars);
            for v in &loop_vars {
                self.write_indent();
                self.write_line(&format!("integer {};", v));
            }
            // Early-return guard (t27#1948): a `return` sets it and every
            // remaining statement region is wrapped in `if (!__t27_ret)`.
            self.write_indent();
            self.write_line("reg __t27_ret;");
            self.write_indent();
            self.write_line("__t27_ret = 1'b0;");
            self.hoist_fn_locals = true;
            self.gen_verilog_fn_body(&node.children);
            self.hoist_fn_locals = false;
            self.dedent();
            self.write_indent();
            self.write_line("end");
        }

        self.dedent();

        // W705: the SAME predicate as the header, or the two disagree and the
        // output is `task tick; ... endfunction`. They were written apart and
        // tested apart; one accepted an empty return type and the other did not.
        if node.extra_return_type == "void" || node.extra_return_type.is_empty() {
            self.write_indent();
            self.write_line("endtask");
        } else {
            self.write_indent();
            self.write_line("endfunction");
        }
        self.current_fn_name.clear();
        self.current_fn_name_original.clear();
        self.current_fn_return_type.clear();
        self.param_widths.clear();
        self.local_arrays.clear();
    }

    /// #1764: emit a clocked `always @(posedge clk)` process for a `fn on_clock`.
    /// Module-level `var`s are the registered state: on `!rst_n` they take their
    /// declared init value, and while `en` is asserted the function body runs
    /// with nonblocking (`<=`) assignments. This is the opt-in sequential path;
    /// specs without an `on_clock` fn never reach it, so their output is
    /// byte-identical to before.
    pub(crate) fn gen_verilog_clocked_fn(&mut self, node: &Node, consts: &[&Node]) {
        self.current_fn_name = node.name.clone();
        self.local_types.clear();
        self.param_types.clear();
        self.param_widths.clear();
        // `on_clock` params are streaming input data ports; register their widths
        // and types so body references (casts, width-aware ops) resolve.
        for (pname, ptype) in &node.params {
            self.param_widths
                .insert(pname.clone(), self.packed_width(ptype) as usize);
            self.param_types.insert(pname.clone(), ptype.clone());
        }
        // Mirror gen_verilog_fn: cache any body-local variable types.
        for stmt in &node.children {
            if stmt.kind == NodeKind::StmtLocal && !stmt.name.is_empty() {
                self.local_types
                    .insert(stmt.name.clone(), stmt.extra_type.clone());
            }
        }
        self.write_line("");
        self.write_indent();
        self.write_line("// -------------------------------------------------------");
        self.write_indent();
        self.write_line("// Sequential logic (from clocked function `on_clock`)");
        self.write_indent();
        self.write_line("// -------------------------------------------------------");
        self.write_indent();
        self.write_line("always @(posedge clk or negedge rst_n) begin");
        self.indent();
        self.write_indent();
        self.write_line("if (!rst_n) begin");
        self.indent();
        // Reset each scalar module-level `var` to its declared init value.
        for c in consts {
            let is_scalar = Self::parse_array_type(&c.extra_type).is_none()
                && !Self::is_primitive_array_type(&c.extra_type)
                && !self.struct_decls.contains_key(&c.extra_type);
            if c.extra_mutable && is_scalar && !c.children.is_empty() {
                self.write_indent();
                self.write(&format!("{} <= ", c.name));
                self.gen_verilog_expr(&c.children[0]);
                self.write_line(";");
            }
        }
        self.dedent();
        self.write_indent();
        self.write_line("end else if (en) begin");
        self.indent();
        self.clocked_nonblocking = true;
        self.gen_verilog_fn_body(&node.children);
        self.clocked_nonblocking = false;
        self.dedent();
        self.write_indent();
        self.write_line("end");
        self.dedent();
        self.write_indent();
        self.write_line("end");
        self.current_fn_name.clear();
        self.local_types.clear();
        self.param_types.clear();
        self.param_widths.clear();
    }

    /// Emit a Verilog function body statement list, rewriting the
    /// `if (c) { return A }  <rest>` shape (guarded early return with no
    /// else) into `if (c) begin ... end else begin <rest> end`. Because a
    /// Verilog `return` is lowered to a blocking assignment to the function
    /// name, a bare fall-through would let the trailing statements clobber
    /// the guarded assignment (last write wins). Wrapping the remainder in an
    /// else preserves the early-return semantics.
    /// #1741: recursively collect every `StmtLocal` in a function body (at any
    /// nesting depth) so its `reg` declaration can be hoisted to the top of the
    /// body block. Deduped by binding name (tuple-pattern locals by their
    /// comma-joined field list) so a name declared once is emitted once.
    /// W648: every `for` a function body emits needs its loop variable
    /// declared, and neither `gen_verilog_for_stmt` nor
    /// `gen_verilog_for_range_stmt` did it -- the comment at the first site
    /// even reads "Emit: integer iter_var; for (...)", so the intent was
    /// recorded and only the `for` was written.
    ///
    /// It stayed invisible because a constant-bound loop is UNROLLED and needs
    /// no variable; only a loop over a parameter emits a real `for`. Same
    /// conjunctive shape as T53: the obligation was met on the path that is
    /// usually taken and missed on the one that is not. See T60.
    ///
    /// Verilog forbids a declaration after a procedural statement, so these
    /// hoist to the top of the function body alongside the local `reg`s.
    pub(crate) fn collect_fn_loop_vars(stmts: &[Node], out: &mut Vec<String>) {
        for s in stmts {
            match s.kind {
                NodeKind::StmtFor => {
                    let v = if !s.params.is_empty() {
                        s.params[0].0.clone()
                    } else {
                        "__i".to_string()
                    };
                    let v = Self::verilog_safe_identifier(&v);
                    if !out.contains(&v) {
                        out.push(v);
                    }
                }
                NodeKind::StmtForRange => {
                    let v = Self::verilog_safe_identifier(&s.name);
                    if !out.contains(&v) {
                        out.push(v);
                    }
                }
                _ => {}
            }
            Self::collect_fn_loop_vars(&s.children, out);
        }
    }

    pub(crate) fn collect_fn_local_decls<'a>(
        stmts: &'a [Node],
        out: &mut Vec<&'a Node>,
        seen: &mut std::collections::HashSet<String>,
    ) {
        for s in stmts {
            if s.kind == NodeKind::StmtLocal {
                let key = if s.name.is_empty() {
                    s.extra_field.clone()
                } else {
                    s.name.clone()
                };
                if !key.is_empty() && seen.insert(key) {
                    out.push(s);
                }
            }
            Self::collect_fn_local_decls(&s.children, out, seen);
        }
    }

    pub(crate) fn gen_verilog_fn_body(&mut self, stmts: &[Node]) {
        for (idx, stmt) in stmts.iter().enumerate() {
            let is_guarded_return = stmt.kind == NodeKind::StmtIf
                && stmt.children.len() == 2 // [cond, then]; no else block
                && stmt.children[1]
                    .children
                    .last()
                    .map_or(false, |s| s.kind == NodeKind::ExprReturn);
            if is_guarded_return && idx + 1 < stmts.len() {
                // Emit: if (cond) begin <then> end else begin <rest> end
                self.write_indent();
                self.write("if (");
                self.gen_verilog_expr(&stmt.children[0]);
                self.write_line(") begin");
                self.indent();
                // Recurse so a `return` NESTED inside this then-block (e.g.
                // `if(inner){return 0} return X`) is also lowered as an early
                // return (if/else), not two sequential assigns where the last
                // wins -- the latter silently discards the guarded value.
                self.gen_verilog_fn_body(&stmt.children[1].children);
                self.dedent();
                self.write_indent();
                self.write_line("end else begin");
                self.indent();
                self.gen_verilog_fn_body(&stmts[idx + 1..]);
                self.dedent();
                self.write_indent();
                self.write_line("end");
                return;
            }
            // A final bare expression is a Rust-style tail expression --
            // the function's implicit return value. Verilog has no tail
            // expressions, so it emitted `expr;` (a bare statement iverilog
            // reads as a task-enable). Lower the LAST StmtExpr to an implicit
            // return assignment `<fn> = <expr>;` (t27#1948).
            let is_tail_expr = idx + 1 == stmts.len()
                && stmt.kind == NodeKind::StmtExpr
                && !stmt.children.is_empty()
                && !self.current_fn_name.is_empty()
                && self.current_fn_return_type != "void";
            if is_tail_expr {
                self.write_indent();
                let asn = if self.clocked_nonblocking { " <= " } else { " = " };
                // A Verilog function returns by assigning to its own name; if that name is
                // a keyword the lvalue must be escaped exactly like the declaration.
                self.write(&Self::verilog_safe_identifier(&self.current_fn_name.clone()));
                self.write(asn);
                self.gen_verilog_expr(&stmt.children[0]);
                self.write_line(";");
                continue;
            }
            // #1741: top-level locals had their `reg` declaration hoisted, so
            // emit only the assignment here.
            if self.hoist_fn_locals && stmt.kind == NodeKind::StmtLocal {
                self.emit_local(stmt, LocalEmitPhase::Init);
            } else {
                self.gen_verilog_stmt(stmt);
            }
            // General early-return barrier: if this statement's subtree can
            // return (if/else-if chains, loops with returns -- shapes the
            // pretty if/else rewrite above does not cover), the remaining
            // statements must not run after a taken return.
            if idx + 1 < stmts.len()
                && !self.clocked_nonblocking
                && !self.current_fn_name.is_empty()
                && Self::subtree_has_return(stmt)
            {
                self.write_indent();
                self.write_line("if (!__t27_ret) begin");
                self.indent();
                self.gen_verilog_fn_body(&stmts[idx + 1..]);
                self.dedent();
                self.write_indent();
                self.write_line("end");
                return;
            }
        }
    }

    pub(crate) fn subtree_has_return(node: &Node) -> bool {
        if node.kind == NodeKind::ExprReturn {
            return true;
        }
        node.children.iter().any(Self::subtree_has_return)
    }

    /// #2988: does this subtree contain a `break`/`continue` that binds to the
    /// ENCLOSING loop? A nested loop captures its own, so the scan STOPS at
    /// one -- otherwise an inner `break` would set the outer loop's flag and
    /// the repair would be a second wrong answer.
    pub(crate) fn subtree_has_loop_exit(node: &Node, kind: &NodeKind) -> bool {
        if node.kind == *kind {
            return true;
        }
        if matches!(
            node.kind,
            NodeKind::StmtWhile | NodeKind::StmtFor | NodeKind::StmtForRange
        ) {
            return false;
        }
        node.children
            .iter()
            .any(|c| Self::subtree_has_loop_exit(c, kind))
    }

    pub(crate) fn stmts_have_loop_exit(stmts: &[Node], kind: &NodeKind) -> bool {
        stmts.iter().any(|s| Self::subtree_has_loop_exit(s, kind))
    }

    /// #2988: decide which flags this loop body needs, allocate an id if any,
    /// and push the guard. The CALLER emits the declarations, because only the
    /// caller knows where its named block starts, and the caller must call
    /// `pop_loop_guard` after the body.
    /// `preset_id` is for the W700 branch, which has ALREADY drawn an id for
    /// its `__t27_loop_N` / `__t27_fuel_N` pair. Drawing a second one there
    /// would renumber every later loop in the module and churn generated files
    /// that contain no jump at all.
    pub(crate) fn push_loop_guard(&mut self, body: &[Node], preset_id: Option<u32>) -> LoopGuard {
        // A clocked (`<=`) body cannot carry a blocking control flag -- a
        // nonblocking write does not settle inside the time step that reads it.
        // The early-return machinery refuses there for exactly this reason (see
        // `__t27_ret`), so this refuses too, and the `break` arm SAYS SO in the
        // output instead of emitting something that looks like a lowering.
        let live = !self.clocked_nonblocking;
        let brk = live && Self::stmts_have_loop_exit(body, &NodeKind::StmtBreak);
        let cnt = live && Self::stmts_have_loop_exit(body, &NodeKind::StmtContinue);
        // #2989. Two differences from `brk`/`cnt`, both load-bearing:
        //   * `subtree_has_return` does NOT stop at a nested loop, because a
        //     `return` escapes every enclosing loop, not just the innermost;
        //   * `__t27_ret` only exists inside a function body, so the gate also
        //     asks whether we are in one. Outside -- a `test`/`initial` block --
        //     testing it would emit `register '__t27_ret' unknown`.
        // The body scan is what keeps this to 34 files: gating on function
        // scope alone, as the first draft of this repair did, arms every loop
        // in every non-clocked function and moves 132.
        let ret = live
            && !self.current_fn_name.is_empty()
            && body.iter().any(Self::subtree_has_return);
        let mut g = LoopGuard {
            id: 0,
            brk,
            cnt,
            ret,
        };
        if let Some(id) = preset_id {
            g.id = id;
        } else if g.needs_block() {
            g.id = self.while_fuel_counter;
            self.while_fuel_counter += 1;
        }
        self.loop_guards.push(g);
        g
    }

    pub(crate) fn pop_loop_guard(&mut self) {
        self.loop_guards.pop();
    }

    /// Emit this loop's `reg` declarations and the one initialisation that
    /// belongs OUTSIDE the loop. Legal only at the top of a named block.
    pub(crate) fn emit_loop_guard_decls(&mut self, g: LoopGuard) {
        // Every declaration FIRST. Verilog forbids a declaration after a
        // procedural statement even inside a named block (#1741), so the
        // `= 1'b0` cannot be interleaved with the `reg`s.
        if g.brk {
            self.write_indent();
            self.write_line(&format!("reg __t27_brk_{};", g.id));
        }
        if g.cnt {
            self.write_indent();
            self.write_line(&format!("reg __t27_cnt_{};", g.id));
        }
        if g.brk {
            self.write_indent();
            self.write_line(&format!("__t27_brk_{} = 1'b0;", g.id));
        }
        // `__t27_cnt_N` is cleared at the TOP of each iteration instead: that
        // is what makes it per-iteration and `__t27_brk_N` persistent.
    }

    /// Emit `__t27_cnt_N = 1'b0;` as the first statement of an iteration.
    pub(crate) fn emit_continue_reset(&mut self, g: LoopGuard) {
        if g.cnt {
            self.write_indent();
            self.write_line(&format!("__t27_cnt_{} = 1'b0;", g.id));
        }
    }

    /// The condition under which the REST of this iteration still runs, given
    /// that `stmt` has just been emitted. Empty when `stmt` cannot jump, which
    /// is why a loop body with no jump is unchanged.
    pub(crate) fn iteration_guard_cond(&self, stmt: &Node) -> String {
        let Some(g) = self.loop_guards.last() else {
            return String::new();
        };
        let mut t: Vec<String> = Vec::new();
        if g.brk && Self::subtree_has_loop_exit(stmt, &NodeKind::StmtBreak) {
            t.push(format!("!__t27_brk_{}", g.id));
        }
        if g.cnt && Self::subtree_has_loop_exit(stmt, &NodeKind::StmtContinue) {
            t.push(format!("!__t27_cnt_{}", g.id));
        }
        // #2989: stopping the LOOP is not stopping the rest of the ITERATION.
        // `gen_verilog_fn_body` builds an `if (!__t27_ret)` barrier for exactly
        // this, but it is never called for a loop body -- loop bodies go
        // through `gen_verilog_stmt_seq`, which is this function's caller.
        // Measured: without this term, a lookup that returns 0 on an empty slot
        // returns 111 instead, because the second `if` in the same iteration
        // overwrites it. Shipping the condition term ALONE is a regression.
        if g.ret && Self::subtree_has_return(stmt) {
            t.push("!__t27_ret".to_string());
        }
        t.join(" && ")
    }

    /// Emit a statement sequence that lives inside a loop. After a statement
    /// that can jump, the remainder of the iteration is wrapped in the guard --
    /// the same barrier `gen_verilog_fn_body` already builds for `__t27_ret`,
    /// extended to the two flags a loop owns. With no guard in scope this is
    /// exactly the `for stmt in .. { gen_verilog_stmt }` it replaces, character
    /// for character, which is what keeps the corpus delta down to the loops
    /// that actually jump.
    pub(crate) fn gen_verilog_stmt_seq(&mut self, stmts: &[Node]) {
        for (idx, stmt) in stmts.iter().enumerate() {
            self.gen_verilog_stmt(stmt);
            if idx + 1 >= stmts.len() {
                continue;
            }
            let cond = self.iteration_guard_cond(stmt);
            if cond.is_empty() {
                continue;
            }
            self.write_indent();
            self.write_line(&format!("if ({cond}) begin"));
            self.indent();
            self.gen_verilog_stmt_seq(&stmts[idx + 1..]);
            self.dedent();
            self.write_indent();
            self.write_line("end");
            return;
        }
    }

    // W551: hoist probe registers and block-local variable declarations for
    // any simulation block (test or deterministic bench) that contains
    // assert_eq statements. Returns the names of block-local variables whose
    // types were cached so the caller can clean them up after the block.
    pub(crate) fn gen_verilog_probe_prelude(&mut self, node: &Node, block_name: &str) -> Vec<String> {
        // W538: probe indices are per-block.
        self.probe_counter = 0;
        // W533: cache block-local variable types for packed scalar-struct
        // field access (e.g. `var tmp : Pt = make(...); assert_eq(tmp.x, 1);`).
        let mut block_locals: Vec<String> = Vec::new();
        for child in &node.children {
            if child.kind == NodeKind::StmtLocal
                && !child.name.is_empty()
                && !child.extra_type.is_empty()
            {
                self.local_types
                    .insert(child.name.clone(), child.extra_type.clone());
                block_locals.push(child.name.clone());
            }
        }
        // W533: hoist block-local variable declarations to the top of the
        // initial block. Verilog requires all `reg` declarations before any
        // procedural statements.
        // W538: also hoist scalar assert_eq probe registers for VCD capture.
        // W539: probe width/signedness is inferred from the actual expression.
        self.probe_specs.clear();
        // W553: each test/bench block gets its own set of call-return packed-array
        // temporaries. They are declared here and assigned on first use.
        self.call_array_tmp_names.clear();
        self.call_array_tmp_info.clear();
        self.call_array_tmp_materialized.clear();
        // W653 (T75): this hoist WAS gated on `emit_test_assertions`, which
        // `VerilogCodegen::new()` sets to **false** -- and `main.rs:4858`, the
        // CLI `gen-verilog` path, calls `new()`. So every CLI-generated module
        // emitted the assertion bodies (those come from an ungated path) while
        // emitting NO declarations for the names they read. `given v = f()`
        // produced `v = f();` with `v` undeclared, and iverilog answered
        // "Could not find variable `v'" -- 87 errors on a 29-test spec.
        //
        // The two halves of one feature sat behind different conditions. A reg
        // declaration is harmless when unused, so the declaration half is now
        // unconditional; only the *checks* remain a choice.
        {
            self.predeclare_call_array_tmps(node, block_name);
            // t27#1894: named test-block bindings (`h = f(...);`) parse as
            // StmtAssign, not StmtLocal, so they never got a reg declaration
            // and iverilog could not bind them. Declare every plain-identifier
            // assign target once, width-inferred from its value (64-bit
            // fallback), before any procedural statement.
            {
                let mut declared: std::collections::HashSet<String> =
                    block_locals.iter().cloned().collect();
                // Top-level TYPED locals are declared by the emit_local(Decl)
                // loop below; keep them out of this pass.
                for child in &node.children {
                    if child.kind == NodeKind::StmtLocal
                        && !child.name.is_empty()
                        && !child.extra_type.is_empty()
                    {
                        declared.insert(child.name.clone());
                    }
                }
                fn reg_decl(width: u32, signed: bool) -> String {
                    let signed_kw = if signed { " signed" } else { "" };
                    // A zero width reaches here and `width - 1` underflows: the suite
                    // panics outright in a debug build and emits
                    // `reg [18446744073709551615:0]` in release.
                    if width <= 1 {
                        format!("reg{}", signed_kw)
                    } else {
                        format!("reg{} [{}:0]", signed_kw, width - 1)
                    }
                }
                let mut stack: Vec<&Node> = node.children.iter().collect();
                while let Some(stmt) = stack.pop() {
                    if stmt.kind == NodeKind::StmtAssign && stmt.children.len() >= 2 {
                        let target = &stmt.children[0];
                        if target.kind == NodeKind::ExprIdentifier
                            && !target.name.is_empty()
                            && declared.insert(target.name.clone())
                        {
                            let (width, signed) = self
                                .expr_width_signed(&stmt.children[1])
                                .unwrap_or((64, false));
                            let name = Self::verilog_safe_identifier(&target.name);
                            self.write_indent();
                            self.write_line(&format!(
                                "{} {}; // t27#1894 test-block binding",
                                reg_decl(width, signed),
                                name
                            ));
                            // #2413: the binding declared a reg but recorded no
                            // TYPE, so `r0.raw` on a struct-returning call fell
                            // past the part-select branch and flattened to the
                            // unbound `r0_raw`. Register the callee's return
                            // type; the block-end cleanup removes it with the
                            // other block locals.
                            if let Some(rt) = stmt
                                .children
                                .get(1)
                                .filter(|c| c.kind == NodeKind::ExprCall)
                                .and_then(|c| self.fn_return_types.get(&c.name))
                                .cloned()
                            {
                                if self.is_lowerable_scalar_struct_type(&rt) {
                                    self.local_types.insert(target.name.clone(), rt);
                                    block_locals.push(target.name.clone());
                                }
                            }
                        }
                        // Tuple-destructure binding `(a, b) = call()`: every
                        // element identifier needs a reg at its ELEMENT width.
                        // A 64-bit default made `{d,c,b,a} = call()` slice the
                        // 32-bit packed return wrongly (t27#1948).
                        if target.kind == NodeKind::ExprTuple {
                            // Element types from the callee's tuple return type.
                            let elem_types: Vec<String> = stmt
                                .children
                                .get(1)
                                .filter(|c| c.kind == NodeKind::ExprCall)
                                .and_then(|c| self.fn_return_types.get(&c.name))
                                .map(|rt| {
                                    let t = rt.trim();
                                    if t.starts_with('(') && t.ends_with(')') {
                                        t[1..t.len() - 1]
                                            .split(',')
                                            .map(|e| e.trim().to_string())
                                            .collect()
                                    } else {
                                        Vec::new()
                                    }
                                })
                                .unwrap_or_default();
                            for (idx, e) in target.children.iter().enumerate() {
                                if e.kind != NodeKind::ExprIdentifier || e.name.is_empty() {
                                    continue;
                                }
                                let (w, signed) = elem_types
                                    .get(idx)
                                    .map(|t| (self.packed_width(t).max(1), self.packed_signed(t)))
                                    .unwrap_or((64, false));
                                // A `_` element is a discard: Verilog has no
                                // wildcard, so give the position a throwaway reg
                                // keyed by (line, index) so it is stable across
                                // the decl pass and the assignment (t27#1948).
                                let decl_name = if e.name == "_" {
                                    format!("__t27_disc_{}_{}", target.line, idx)
                                } else {
                                    e.name.clone()
                                };
                                if declared.insert(decl_name.clone()) {
                                    self.write_indent();
                                    self.write_line(&format!(
                                        "{} {}; // t27#1948 tuple binding",
                                        reg_decl(w, signed),
                                        Self::verilog_safe_identifier(&decl_name)
                                    ));
                                }
                            }
                        }
                    }
                    // A `for i in ..` loop variable needs an `integer`
                    // declaration at the block top (t27#1948, TB for-loop
                    // support). The body statements are walked via `stack`.
                    if stmt.kind == NodeKind::StmtForRange
                        && !stmt.name.is_empty()
                        && declared.insert(stmt.name.clone())
                    {
                        self.write_indent();
                        self.write_line(&format!(
                            "integer {}; // t27#1948 loop variable",
                            Self::verilog_safe_identifier(&stmt.name)
                        ));
                    }
                    // Untyped (or nested) `let` locals never reached a reg
                    // declaration either -- iverilog cannot bind them
                    // (t27#1948, the biggest testbench compile class).
                    if stmt.kind == NodeKind::StmtLocal
                        && !stmt.name.is_empty()
                        && declared.insert(stmt.name.clone())
                    {
                        let (width, signed) = stmt
                            .children
                            .first()
                            .and_then(|i| self.expr_width_signed(i))
                            .unwrap_or((64, false));
                        // W644: T53 predicted "a third unescaped emit site is
                        // the way to bet", and the artefact gate found it on its
                        // first corpus run: `let input = …` emitted
                        // `reg [63:0] input;` -- `input` is a Verilog keyword.
                        // 171 specs, against the 4 iverilog had surfaced, because
                        // simulation only sees the specs it reaches (T21) while
                        // the artefact check is total (T54).
                        let name = Self::verilog_safe_identifier(&stmt.name);
                        // A binding whose initializer is real needs the `real`
                        // keyword. `reg [63:0] e; e = ewma_step(0.5,0.5,1.0);`
                        // ROUNDS 0.75 to 1 on assignment, so `e == 0.75` is false
                        // and the test reports FAILED against a correct function.
                        // The sibling `given e = link_etx(0.5,0.5)` passed only
                        // because its expected value, 4.0, survives rounding --
                        // an accident, not a check.
                        let is_real_binding = stmt
                            .children
                            .first()
                            .map(|i| self.verilog_expr_is_real(i))
                            .unwrap_or(false);
                        self.write_indent();
                        if is_real_binding {
                            self.write_line(&format!("real {}; // t27#1948 let binding", name));
                        } else {
                            self.write_line(&format!(
                                "{} {}; // t27#1948 let binding",
                                reg_decl(width, signed),
                                name
                            ));
                        }
                        // #2413: same type registration as the assign-binding
                        // path -- a struct-returning call bound by `given`/`and`
                        // needs its TYPE on record or `r0.raw` flattens to the
                        // unbound `r0_raw`.
                        if let Some(rt) = stmt
                            .children
                            .first()
                            .filter(|c| c.kind == NodeKind::ExprCall)
                            .and_then(|c| self.fn_return_types.get(&c.name))
                            .cloned()
                        {
                            if self.is_lowerable_scalar_struct_type(&rt) {
                                self.local_types.insert(stmt.name.clone(), rt);
                                block_locals.push(stmt.name.clone());
                            }
                        }
                    }
                    stack.extend(stmt.children.iter());
                }
            }
            let mut probe_idx = 0usize;
            for child in &node.children {
                if child.kind == NodeKind::StmtLocal
                    && !child.name.is_empty()
                    && !child.extra_type.is_empty()
                {
                    self.write_indent();
                    self.emit_local(child, LocalEmitPhase::Decl);
                }
                // Tuple-destructure local `let (a, b) = call()`: the packed temp
                // (__tup_l{line}) and the element regs are declared only in the
                // Decl phase, which the TB Init-only path skips -- so the temp
                // was referenced undeclared ("Could not find variable
                // __tup_l242"). Declare them at the top of the block here.
                if child.kind == NodeKind::StmtLocal
                    && child.name.is_empty()
                    && !child.extra_field.is_empty()
                {
                    self.emit_local(child, LocalEmitPhase::Decl);
                }
                // Pre-declare a probe for every assert_eq in the block.
                let stmt = if child.kind == NodeKind::StmtExpr {
                    child.children.first()
                } else {
                    None
                };
                let is_assert = stmt.map_or(false, |s| {
                    s.kind == NodeKind::ExprCall
                        && s.name == "assert_eq"
                        && s.children.len() == 2
                });
                if is_assert {
                    let actual = &stmt.unwrap().children[0];
                    let (width, signed) = self.expr_width_signed(actual)
                        .unwrap_or((64, false));
                    if width <= 64 {
                        let probe_name = format!(
                            "_t27_probe_{}_{}",
                            Self::sanitize_identifier(block_name),
                            probe_idx
                        );
                        let signed_kw = if signed { " signed" } else { "" };
                        let decl = if width == 1 {
                            format!("reg{}", signed_kw)
                        } else {
                            format!("reg{} [{}:0]", signed_kw, width - 1)
                        };
                        self.write_indent();
                        self.write_line(&format!(
                            "{} {}; // W539 typed probe w={} signed={}",
                            decl, probe_name, width, signed
                        ));
                        self.probe_specs.push((probe_name, width, signed, None));
                        probe_idx += 1;
                    } else {
                        // W540: split the wide expression into 64-bit (or final
                        // partial) slice probes.  Declare a temporary packed reg
                        // here so all variable declarations precede procedural
                        // statements in the test block.
                        let tmp_name = format!(
                            "_t27_probe_tmp_{}_{}",
                            Self::sanitize_identifier(block_name),
                            probe_idx
                        );
                        self.write_indent();
                        self.write_line(&format!(
                            "reg [{}:0] {}; // W540 wide probe tmp",
                            width - 1,
                            tmp_name
                        ));
                        let mut offset = 0u32;
                        let mut slice_idx = 0usize;
                        while offset < width {
                            let slice_width = (width - offset).min(64);
                            let slice_name = format!(
                                "_t27_probe_{}_{}_s{}",
                                Self::sanitize_identifier(block_name),
                                probe_idx,
                                slice_idx
                            );
                            let range = Self::range_decl(slice_width);
                            self.write_indent();
                            self.write_line(&format!(
                                "reg {}{} {}; // W540 slice offset={} w={} signed={}",
                                range,
                                if range.is_empty() { "" } else { " " },
                                slice_name,
                                offset,
                                slice_width,
                                signed
                            ));
                            self.probe_specs.push((slice_name, slice_width, signed, Some(offset)));
                            offset += slice_width;
                            slice_idx += 1;
                        }
                        probe_idx += 1;
                    }
                }
            }
            // W553/W557: after probe registers, declare temporaries for any
            // function calls returning primitive scalars or scalar arrays that are
            // used at multiple sites in this block.
            let tmp_decls: Vec<(String, u32, bool)> = self
                .call_array_tmp_info
                .iter()
                .map(|(n, (_, _, w, s))| (n.clone(), *w, *s))
                .collect();
            for (tmp_name, width, signed) in tmp_decls {
                let range = Self::range_decl(width);
                let signed_kw = if signed { " signed" } else { "" };
                self.write_indent();
                if range.is_empty() {
                    self.write_line(&format!(
                        "reg{} {}; // W557 packed/scalar call tmp w={} signed={}",
                        signed_kw, tmp_name, width, signed
                    ));
                } else {
                    self.write_line(&format!(
                        "reg{} [{}:0] {}; // W557 packed/scalar call tmp w={} signed={}",
                        signed_kw, width - 1, tmp_name, width, signed
                    ));
                }
            }
        }
        block_locals
    }

    /// W459: true if the test block contains any bare function-call statement
    /// (other than `assert` / `assert_eq`, which are emitted as SV assertions).
    /// Recursively scans nested statements for calls that need a dummy result
    /// register.
    pub(crate) fn test_block_has_bare_call(node: &Node) -> bool {
        fn scan(n: &Node) -> bool {
            if n.kind == NodeKind::StmtExpr {
                if let Some(expr) = n.children.first() {
                    if expr.kind == NodeKind::ExprCall
                        && expr.name != "assert"
                        && expr.name != "assert_eq"
                    {
                        return true;
                    }
                }
            }
            n.children.iter().any(scan)
        }
        node.children.iter().any(scan)
    }

    pub(crate) fn gen_verilog_test(&mut self, node: &Node) {
        let safe_test_name = Self::sanitize_identifier(&node.name);
        self.write_indent();
        self.write_line(&format!("// test: {}", node.name));
        // W459: declare a module-scope dummy register for consuming the return
        // value of bare function calls in this test block. Verilog-2001 requires
        // function-call results to be used in an expression; assigning to a
        // local reg keeps the call legal while preserving the side effect.
        if Self::test_block_has_bare_call(node) {
            self.write_indent();
            self.write_line(&format!(
                "reg [31:0] {}_w459_tmp;",
                safe_test_name
            ));
        }
        self.write_indent();
        self.write_line(&format!(
            "initial begin : {}_test",
            safe_test_name
        ));
        self.indent();
        // W653 (T74): a test block printed PASSED **unconditionally**, after any
        // number of failing assertions. The emitted shape was
        //     if (!(cond)) begin $display("... FAILED"); end
        //     $display("... PASSED");
        // so a failing test printed FAILED *and* PASSED, and any log scraper
        // counting PASSED counted it as a success. W640 fixed the EMPTY-body
        // case (T45) and left this one -- the third instance of T52's shape in
        // this one emitter. A block-scoped flag makes the final verdict depend
        // on what actually happened.
        self.write_indent();
        self.write_line("reg t27_failed;");
        self.verilog_checks_emitted = 0;
        let block_locals = self.gen_verilog_probe_prelude(node, &node.name);
        self.write_indent();
        self.write_line("t27_failed = 1'b0;");
        self.write_indent();
        self.write_line(&format!("$display(\"[TEST] {} : starting\");", node.name));
        self.with_call_array_temps_enabled(|this| {
            for child in &node.children {
                this.gen_verilog_test_stmt(child, &node.name, "TEST");
                // W560: a call-return temp is CSE'd by call TEXT, but a test
                // block mutates its bindings between statements
                // (`st = on_ack(st);` repeated). Caching the temp across a
                // reassignment reused a STALE value, so the state never
                // advanced. After any statement that rebinds a variable,
                // invalidate the materialized set so the next use re-assigns the
                // temp from the current values. Nested-call temps inside a
                // single (non-mutating) statement are unaffected — they still
                // materialize once, in dependency order.
                if matches!(child.kind, NodeKind::StmtAssign)
                    || (child.kind == NodeKind::StmtLocal && !child.name.is_empty())
                {
                    this.call_array_tmp_materialized.clear();
                }
            }
        });
        for name in block_locals {
            self.local_types.remove(&name);
        }
        self.write_indent();
        // W640 (fixes T45): a test block with no lowered statements printed
        // PASSED unconditionally -- 3,429 of 12,067 blocks (28%), of which 1,792
        // come from authored-empty `test X { /* verify baseline */ }`. The Zig
        // backend emits `test "X" {}` for the same node and claims nothing; the
        // same source was honest in one backend and false in the other. A
        // simulation log must not report a check that never ran.
        if node.children.is_empty() {
            self.write_line(&format!(
                "$display(\"[TEST] {} : NOT CHECKED (empty body)\");",
                node.name
            ));
        } else if self.verilog_checks_emitted == 0 {
            // W653: when assertion emission is off, `gen_verilog_test_stmt`
            // lowers nothing, so the block has statements but checks nothing.
            // That is the T45 case reached by a different route, and it must
            // report the reserved symbol rather than a verdict.
            self.write_line(&format!(
                "$display(\"[TEST] {} : NOT CHECKED (no checks lowered)\");",
                node.name
            ));
        } else {
            self.write_line(&format!(
                "if (t27_failed) $display(\"[TEST] {} : FAILED\"); else $display(\"[TEST] {} : PASSED\");",
                node.name, node.name
            ));
        }
        self.dedent();
        self.write_indent();
        self.write_line("end");
    }

    pub(crate) fn gen_verilog_test_stmt(&mut self, node: &Node, test_name: &str, block_tag: &str) {
        if self.emit_test_assertions {
            match node.kind {
                NodeKind::StmtExpr => {
                    // W553: materialize any call-return packed-array temporaries
                    // before the statement that uses them.
                    self.materialize_call_array_tmps_in_expr(node);
                    if let Some(expr) = node.children.first() {
                        if expr.kind == NodeKind::ExprCall
                            && expr.name == "assert_eq"
                            && expr.children.len() == 2
                        {
                            // W538: assign the scalar probe that captures the
                            // actual expression value for independent VCD cross-check.
                            // W539: probe metadata was recorded during hoisting.
                            // W540: wide expressions are split into slice probes.
                            let probe_idx = self.probe_counter;
                            self.probe_counter += 1;
                            let base_name = format!(
                                "_t27_probe_{}_{}",
                                Self::sanitize_identifier(test_name),
                                probe_idx
                            );
                            let slice_prefix = format!("{}_s", base_name);
                            let specs: Vec<(String, u32, bool, Option<u32>)> = self
                                .probe_specs
                                .iter()
                                .filter(|(n, _, _, _)| {
                                    n == &base_name || n.starts_with(&slice_prefix)
                                })
                                .cloned()
                                .collect();
                            let is_wide = specs.iter().any(|(_, _, _, off)| off.is_some());
                            if is_wide {
                                // W540: multi-slice probe.  Determine the full
                                // packed width from the slice coverage.
                                let full_width = specs
                                    .iter()
                                    .map(|(_, w, _, off)| off.unwrap_or(0) + w)
                                    .max()
                                    .unwrap_or(64);
                                // The packed temporary reg was declared with
                                // the probe slices; just assign it here.
                                let tmp_name = format!(
                                    "_t27_probe_tmp_{}_{}",
                                    Self::sanitize_identifier(test_name),
                                    probe_idx
                                );
                                self.write_indent();
                                self.write(&format!("{} = (", tmp_name));
                                self.gen_verilog_expr(&expr.children[0]);
                                self.write_line(");");
                                for (slice_name, slice_width, _signed, offset) in &specs {
                                    let off = offset.unwrap_or(0);
                                    self.write_indent();
                                    self.write_line(&format!(
                                        "{} = {}[{} +: {}];",
                                        slice_name, tmp_name, off, slice_width
                                    ));
                                    self.write_indent();
                                    self.write_line(&format!(
                                        "$display(\"[PROBE] {} {} = %0d\", {});",
                                        test_name, probe_idx, slice_name
                                    ));
                                }
                            } else {
                                self.write_indent();
                                self.write(&format!("{} = (", base_name));
                                self.gen_verilog_expr(&expr.children[0]);
                                self.write_line(");");
                                self.write_indent();
                                self.write_line(&format!(
                                    "$display(\"[PROBE] {} {} = %0d\", {});",
                                    test_name, probe_idx, base_name
                                ));
                            }
                            self.write_indent();
                            self.write("if (((");
                            self.gen_verilog_expr(&expr.children[0]);
                            self.write(") != (");
                            self.gen_verilog_expr(&expr.children[1]);
                            self.write("))) begin\n");
                            self.indent();
                            self.write_indent();
                            self.write_line(&format!(
                                "$display(\"[{}] {} : FAILED\");",
                                block_tag, test_name
                            ));
                            // W653 (T74): record it, or the block-final verdict
                            // cannot see that this assertion failed.
                            self.write_indent();
                            self.write_line("t27_failed = 1'b1;");
                            self.verilog_checks_emitted += 1;
                            self.write_indent();
                            self.write("$display(\"  expected %0d, got %0d\", (");
                            self.gen_verilog_expr(&expr.children[1]);
                            self.write("), (");
                            self.gen_verilog_expr(&expr.children[0]);
                            self.write_line("));");
                            self.dedent();
                            self.write_indent();
                            self.write_line("end");
                        } else if expr.kind == NodeKind::ExprCall
                            && expr.name == "assert"
                            && !expr.children.is_empty()
                        {
                            // Plain `assert(cond, "msg")`: `assert` is not a
                            // Verilog-2005 keyword and the two-argument form is
                            // not SystemVerilog either, so emitting it verbatim
                            // made iverilog reject the whole testbench. Lower it
                            // to the same if-based check assert_eq gets.
                            let msg = expr
                                .children
                                .get(1)
                                .map(|m| m.value.trim_matches('"').replace('%', "%%"))
                                .unwrap_or_default();
                            self.write_indent();
                            self.write("if (!(");
                            self.gen_verilog_expr(&expr.children[0]);
                            self.write(")) begin\n");
                            self.indent();
                            self.write_indent();
                            self.write_line(&format!(
                                "$display(\"[{}] {} : FAILED\");",
                                block_tag, test_name
                            ));
                            // W653 (T74): record it, or the block-final verdict
                            // cannot see that this assertion failed.
                            self.write_indent();
                            self.write_line("t27_failed = 1'b1;");
                            self.verilog_checks_emitted += 1;
                            self.write_indent();
                            self.write_line(&format!(
                                "$display(\"  assert failed: {}\");",
                                msg
                            ));
                            self.dedent();
                            self.write_indent();
                            self.write_line("end");
                        } else {
                            // #2413(3): a bare call in statement position whose
                            // value was hoisted into a W557 temp would emit the
                            // RESIDUAL temp name as a statement -- and a bare
                            // identifier statement is a task enable in Verilog
                            // ("Enable of unknown task _t27_call_tmp_...").
                            // The materialized assignment above already
                            // performed the call; the residual says nothing.
                            let hoisted_bare_call = self.use_call_array_temps
                                && expr.kind == NodeKind::ExprCall
                                && self
                                    .call_returning_cse_value_info(expr)
                                    .map(|(key, _, _, _, _)| {
                                        self.call_array_tmp_names.contains_key(&key)
                                    })
                                    .unwrap_or(false);
                            if !hoisted_bare_call {
                                self.write_indent();
                                self.gen_verilog_expr(expr);
                                self.write_line(";");
                            }
                        }
                    }
                }
                NodeKind::StmtLocal => {
                    // W553: materialize any call-return packed-array temporaries
                    // before the local initializer that uses them.
                    self.materialize_call_array_tmps_in_expr(node);
                    self.write_indent();
                    self.emit_local(node, LocalEmitPhase::Init);
                }
                NodeKind::StmtAssign => {
                    // W553: materialize any call-return packed-array temporaries
                    // before the assignment that uses them.
                    self.materialize_call_array_tmps_in_expr(node);
                    self.write_indent();
                    self.gen_verilog_stmt(node);
                }
                NodeKind::StmtForRange
                | NodeKind::StmtWhile
                // t27#1948's comment below names `for`/`while`/`if`, and `if`
                // was never in this arm. `if (es_prestandard(8) != 0) { ok =
                // false; }` at the top level of a test block became
                // `// (stmt: StmtIf)`, so `ok` was set true and never set
                // false: the test could not fail and reported PASSED.
                | NodeKind::StmtFor
                | NodeKind::StmtIf => {
                    self.materialize_call_array_tmps_in_expr(node);
                    self.gen_verilog_stmt(node);
                }
                _ => {
                    self.write_indent();
                    self.write_line(&format!("// (stmt: {:?})", node.kind));
                }
            }
        } else {
            match node.kind {
                NodeKind::StmtExpr => {
                    if let Some(expr) = node.children.first() {
                        if expr.kind == NodeKind::ExprCall
                            && expr.name == "assert_eq"
                            && expr.children.len() == 2
                        {
                            // W459: emit assert_eq as a REAL comparison. The whole
                            // test section is `ifndef SIMULATION`-guarded, so it is
                            // excluded from synthesis regardless; keeping the check
                            // real makes the test bench meaningful.
                            self.materialize_call_array_tmps_in_expr(node);
                            self.write_indent();
                            self.write("if (!((");
                            self.gen_verilog_expr(&expr.children[0]);
                            self.write(") == (");
                            self.gen_verilog_expr(&expr.children[1]);
                            self.write_line("))) begin");
                            self.indent();
                            self.write_indent();
                            self.write_line(&format!(
                                "$display(\"[{}] {} : FAILED\");",
                                block_tag, test_name
                            ));
                            // W653 (T74): record it, or the block-final verdict
                            // cannot see that this assertion failed.
                            self.write_indent();
                            self.write_line("t27_failed = 1'b1;");
                            self.verilog_checks_emitted += 1;
                            self.dedent();
                            self.write_indent();
                            self.write_line("end");
                        } else if expr.kind == NodeKind::ExprCall
                            && expr.name == "assert"
                            && !expr.children.is_empty()
                        {
                            // Same lowering as in the assertions path: a verbatim
                            // `assert(cond, "msg")` is not compilable Verilog.
                            let msg = expr
                                .children
                                .get(1)
                                .map(|m| m.value.trim_matches('"').replace('%', "%%"))
                                .unwrap_or_default();
                            self.materialize_call_array_tmps_in_expr(node);
                            self.write_indent();
                            // W653 (T76): `if (!(cond))` is FALSE when cond is
                            // x, so an assertion on an unknown value skipped the
                            // failure branch and the block printed PASSED. Case
                            // inequality `!== 1'b1` treats x as not-true, so an
                            // unknown now FAILS. Unknown is not verified.
                            self.write("if ((");
                            self.gen_verilog_expr(&expr.children[0]);
                            self.write_line(") !== 1'b1) begin");
                            self.indent();
                            self.write_indent();
                            self.write_line(&format!(
                                "$display(\"[{}] {} : FAILED\");",
                                block_tag, test_name
                            ));
                            // W653 (T74): record it, or the block-final verdict
                            // cannot see that this assertion failed.
                            self.write_indent();
                            self.write_line("t27_failed = 1'b1;");
                            self.verilog_checks_emitted += 1;
                            self.write_indent();
                            self.write_line(&format!(
                                "$display(\"  assert failed: {}\");",
                                msg
                            ));
                            self.dedent();
                            self.write_indent();
                            self.write_line("end");
                        } else if expr.kind == NodeKind::ExprCall {
                            // A bare side-effecting call (e.g. `set(1, v)`) is a
                            // real statement.
                            self.materialize_call_array_tmps_in_expr(node);
                            self.write_indent();
                            self.gen_verilog_expr(expr);
                            self.write_line(";");
                        }
                    }
                }
                NodeKind::StmtLocal => {
                    // Regs are declared up front (typed: emit_local(Decl);
                    // untyped: the t27#1948 pass); emit only the assignment.
                    // W653 (T78): materialize first -- see the StmtAssign arm.
                    self.materialize_call_array_tmps_in_expr(node);
                    if !node.children.is_empty() {
                        self.emit_local(node, LocalEmitPhase::Init);
                    }
                }
                NodeKind::StmtAssign => {
                    // t27#1894 declared the target regs; the assignment itself
                    // was still emitted COMMENTED OUT, so every binding built
                    // from a call (`array = create(...)`) stayed X in the TB.
                    //
                    // W653 (T78): and this arm never MATERIALIZED the call
                    // temporary, while the `emit_test_assertions == true` arm
                    // (above) always did. So `given v = two()` emitted
                    //     reg v; reg _t27_call_tmp_..._0;   // declared
                    //     v = _t27_call_tmp_..._0;          // never assigned
                    // and every assertion downstream compared against X. In
                    // Verilog `if (!(x))` is FALSE, so no test could fail --
                    // T76's root cause. The flag is named for assertions and was
                    // silently gating materialization too, exactly as in T75.
                    self.materialize_call_array_tmps_in_expr(node);
                    self.gen_verilog_stmt(node);
                }
                NodeKind::StmtForRange
                | NodeKind::StmtWhile
                | NodeKind::StmtFor
                | NodeKind::StmtIf => {
                    // Control flow in a test block: a `for`/`while`/`if` was
                    // dropped as `// (stmt: StmtForRange)`, silently voiding
                    // loop bodies that accumulate assertions (t27#1948).
                    self.gen_verilog_stmt(node);
                }
                _ => {
                    self.write_indent();
                    self.write_line(&format!("// (stmt: {:?})", node.kind));
                }
            }
        }
    }

    pub(crate) fn gen_verilog_invariant(&mut self, node: &Node) {
        self.write_indent();
        if node.children.is_empty() && node.extra_type.is_empty() {
            self.write_line(&format!("// invariant: {}", node.name));
        } else if !node.children.is_empty() {
            self.write(&format!(
                "// invariant {} : ",
                Self::sanitize_identifier(&node.name)
            ));
            // The predicate arrives wrapped in a statement node, and the
            // expression printer answers `/* unsupported expr: StmtExpr */`.
            // All 4702 invariants in the self-checking testbench rendered that
            // and not one rendered a predicate.
            self.gen_verilog_expr(unwrap_single(&node.children[0]));
            self.write_line("");
        } else {
            self.write_line(&format!("// invariant: {}", node.name));
        }
    }

    /// Resolve the element types of a tuple-destructuring local
    /// `let (a, b) = expr`. The tuple type comes from an explicit annotation
    /// when present, otherwise from the return type of the initializing call.
    pub(crate) fn tuple_local_elem_types(&self, node: &Node) -> Option<Vec<String>> {
        if !node.extra_type.trim().is_empty() {
            let t = node.extra_type.trim();
            if t.starts_with('(') && t.ends_with(')') && t.contains(',') {
                let inner = &t[1..t.len() - 1];
                return Some(inner.split(',').map(|e| e.trim().to_string()).collect());
            }
            return None;
        }
        let init = node.children.first()?;
        // Tuple LITERAL init `let (a, b) = (4, 3)`: infer each element's type
        // from the count of bindings (all default u32). Previously only
        // call-returning inits were handled, so a literal-tuple destructure
        // emitted a nameless `reg [31:0] ;` (t27#1948).
        if init.kind == NodeKind::ExprTuple {
            let n = node
                .extra_field
                .split(',')
                .filter(|s| !s.trim().is_empty())
                .count();
            if n > 0 && n == init.children.len() {
                return Some(vec!["u32".to_string(); n]);
            }
            return None;
        }
        if init.kind != NodeKind::ExprCall {
            return None;
        }
        let ty = self.fn_return_types.get(&init.name)?.clone();
        let t = ty.trim();
        if t.starts_with('(') && t.ends_with(')') && t.contains(',') {
            let inner = &t[1..t.len() - 1];
            Some(inner.split(',').map(|e| e.trim().to_string()).collect())
        } else {
            None
        }
    }

    /// Emit a local variable declaration and/or initialization. `phase` selects
    /// whether to output only the `reg` declaration, only the procedural
    /// assignment, or the full original combined form.
    pub(crate) fn emit_local(&mut self, node: &Node, phase: LocalEmitPhase) {
        // Tuple-destructuring local `let (s, d) = call(...)`: the binding names
        // live in extra_field (comma-joined) with an empty node.name. Lower to a
        // packed temp holding the callee's tuple, then slice each binding out
        // with element 0 in the LSB -- matching the ExprTuple concatenation and
        // the packed_width sum.
        if node.name.is_empty() && !node.extra_field.is_empty() {
            if let Some(elem_types) = self.tuple_local_elem_types(node) {
                let names: Vec<String> = node
                    .extra_field
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                if !names.is_empty() && names.len() == elem_types.len() {
                    let widths: Vec<u32> =
                        elem_types.iter().map(|t| self.packed_width(t).max(1)).collect();
                    let total: u32 = widths.iter().sum();
                    // Deterministic temp name (stable across Decl/Init phases).
                    let tmp = format!("__tup_l{}", node.line);
                    if phase != LocalEmitPhase::Init {
                        self.write_indent();
                        self.write_line(&format!("reg [{}:0] {};", total - 1, tmp));
                        for (nm, w) in names.iter().zip(widths.iter()) {
                            self.write_indent();
                            self.write_line(&format!("reg [{}:0] {};", w - 1, nm));
                        }
                    }
                    if phase != LocalEmitPhase::Decl && !node.children.is_empty() {
                        self.write_indent();
                        self.write(&format!("{} = ", tmp));
                        // A tuple LITERAL RHS `(4, 3, 1)` emits bare unsized
                        // literals in the concatenation ("indefinite width").
                        // Width-cast each element to its binding width; other
                        // RHS forms (calls) keep the plain emission.
                        let init = &node.children[0];
                        if init.kind == NodeKind::ExprTuple
                            && init.children.len() == widths.len()
                        {
                            let parts: Vec<String> = init
                                .children
                                .iter()
                                .zip(widths.iter())
                                .rev()
                                .map(|(c, w)| self.emit_packed_scalar_value(c, *w, false))
                                .collect();
                            self.write(&format!("{{{}}}", parts.join(", ")));
                        } else {
                            self.gen_verilog_expr(init);
                        }
                        self.write_line(";");
                        let mut off = 0u32;
                        for (nm, w) in names.iter().zip(widths.iter()) {
                            self.write_indent();
                            self.write_line(&format!(
                                "{} = {}[{}:{}];",
                                nm,
                                tmp,
                                off + w - 1,
                                off
                            ));
                            off += w;
                        }
                    }
                    return;
                }
            }
        }
        // W533: bare scalar structs are lowered as a single packed-vector
        // register with whole-struct initialization.
        if Self::parse_array_type(&node.extra_type).is_none()
            && self.is_lowerable_scalar_struct_type(&node.extra_type)
        {
            let base = Self::base_type_name(&node.extra_type);
            let width = self.element_width(&base);
            if phase != LocalEmitPhase::Init {
                self.write_indent();
                self.write_line(&format!("reg [{}:0] {};", width - 1, Self::verilog_safe_identifier(&node.name)));
            }
            if phase != LocalEmitPhase::Decl && !node.children.is_empty() {
                if phase == LocalEmitPhase::Full {
                    self.write_line("");
                }
                self.write_indent();
                self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                self.gen_verilog_expr(&node.children[0]);
                self.write_line(";");
            } else if phase == LocalEmitPhase::Full {
                self.write_line("");
            }
            return;
        }

        // W563: one-dimensional arrays of scalar structs are lowered as a single
        // packed-vector register and assigned wholesale (from a call or from a
        // packed array literal).
        if let Some((dims, elem_type)) = Self::parse_array_type(&node.extra_type) {
            if dims.len() == 1 && self.struct_decls.contains_key(&elem_type) {
                let elem_w = self.element_width(&elem_type) as usize;
                let total_width = dims[0] * elem_w;
                if phase != LocalEmitPhase::Init {
                    self.write_indent();
                    // A zero-length array has no bits, and `0 - 1` on a usize is
                    // 18446744073709551615. `[0]Notebook` is a legal spec
                    // construct -- an empty list -- and it emitted
                    // `reg [18446744073709551615:0] notebooks;` at exit 0
                    // (#2566). Clamped the way `range_decl` clamps: a one-bit
                    // placeholder for a type that occupies none, which is a legal
                    // declaration rather than an impossible one.
                    self.write_line(&format!("reg [{}:0] {};", total_width.saturating_sub(1), Self::verilog_safe_identifier(&node.name)));
                }
                if phase != LocalEmitPhase::Decl && !node.children.is_empty() {
                    let child = &node.children[0];
                    self.write_indent();
                    self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                    if child.kind == NodeKind::ExprArrayLiteral {
                        self.emit_packed_array_literal_concat(child, &node.extra_type);
                    } else {
                        self.gen_verilog_expr(child);
                    }
                    self.write_line(";");
                } else if phase == LocalEmitPhase::Full {
                    self.write_line("");
                }
                return;
            }
        }

        // W527: multi-dimensional arrays of scalar structs are lowered as a
        // single packed-vector register with procedural per-element
        // initialization.
        if let Some((dims, elem_type)) = Self::parse_array_type(&node.extra_type) {
            if dims.len() >= 2 && self.struct_decls.contains_key(&elem_type) {
                let elem_w = self.element_width(&elem_type) as usize;
                let total_width: usize = dims.iter().product::<usize>() * elem_w;
                if phase != LocalEmitPhase::Init {
                    self.write_indent();
                    // A zero-length array has no bits, and `0 - 1` on a usize is
                    // 18446744073709551615. `[0]Notebook` is a legal spec
                    // construct -- an empty list -- and it emitted
                    // `reg [18446744073709551615:0] notebooks;` at exit 0
                    // (#2566). Clamped the way `range_decl` clamps: a one-bit
                    // placeholder for a type that occupies none, which is a legal
                    // declaration rather than an impossible one.
                    self.write_line(&format!("reg [{}:0] {};", total_width.saturating_sub(1), Self::verilog_safe_identifier(&node.name)));
                }
                if phase != LocalEmitPhase::Decl && !node.children.is_empty() {
                    let child = &node.children[0];
                    // W566: a 2-D array of scalar structs initialized from a packed-vector
                    // expression (function call or other non-literal) can be assigned
                    // wholesale because the layout matches the packed-vector register.
                    if child.kind != NodeKind::ExprArrayLiteral {
                        self.write_indent();
                        self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                        self.gen_verilog_expr(child);
                        self.write_line(";");
                    } else {
                        self.write_indent();
                        self.write_line("begin");
                        self.indent();
                        self.emit_packed_struct_array_init(
                            &Self::verilog_safe_identifier(&node.name),
                            &node.extra_type,
                            child,
                        );
                        self.dedent();
                        self.write_indent();
                        self.write_line("end");
                    }
                } else if phase == LocalEmitPhase::Full {
                    self.write_line("");
                }
                return;
            }
        }

        // W531/W546: 1-D and multi-D arrays of primitive scalars are lowered as
        // unpacked Verilog arrays when initialized by an array literal, so that
        // variable-index writes are preserved.  When initialized by a function call
        // (or any other packed-vector expression), they are stored as a packed
        // vector and assigned wholesale.
        if Self::is_primitive_array_type(&node.extra_type) {
            let (dims, elem_type) = Self::primitive_array_info(&node.extra_type
            ).unwrap_or((Vec::new(), "u32".to_string()));
            let child = node.children.first();
            // A primitive [T; N] local passed WHOLE to a function must be a
            // packed vector -- fn params lower packed since t27#1952, so an
            // unpacked memory init (the array-literal path) desynced and
            // iverilog reported "Array needs an array index" (t27#1948 tail).
            // Pack the literal init too: the concat text path (t27#1953) and
            // part-select indexing (#1745) both already support it.
            let is_packed_init = child.is_some();
            if is_packed_init {
                let width = self.packed_width(&node.extra_type) as usize;
                let signed = self.packed_signed(&node.extra_type);
                let signed_str = if signed { "signed " } else { "" };
                let range = Self::range_decl(width as u32);
                let range_str = if range.is_empty() {
                    String::new()
                } else {
                    format!("{} ", range)
                };
                if phase != LocalEmitPhase::Init {
                    self.write_indent();
                    self.write_line(&format!(
                        "reg {}{}{};",
                        signed_str, range_str, Self::verilog_safe_identifier(&node.name)
                    ));
                }
                if phase != LocalEmitPhase::Decl && child.is_some() {
                    let c = child.unwrap();
                    self.write_indent();
                    self.write(&format!("{} = ", Self::verilog_safe_identifier(&node.name)));
                    if c.kind == NodeKind::ExprArrayLiteral {
                        self.emit_packed_array_literal_concat(c, &node.extra_type);
                    } else {
                        self.gen_verilog_expr(c);
                    }
                    self.write_line(";");
                } else if phase == LocalEmitPhase::Full {
                    self.write_line("");
                }
                self.local_packed_primitive_arrays.insert(
                    node.name.clone(),
                    (dims.clone(), elem_type.clone()),
                );
                return;
            }
            let elem_w = Self::type_to_width(&elem_type).max(1) as usize;
            let signed = Self::type_is_signed(
                &Self::parse_array_type(&node.extra_type)
                    .map(|(_, et)| et)
                    .unwrap_or_default(),
            );
            let signed_str = if signed { "signed " } else { "" };
            let dims_str = dims
                .iter()
                .map(|d| format!("[0:{}]", d - 1))
                .collect::<String>();
            if phase != LocalEmitPhase::Init {
                self.write_indent();
                // W643: this site emitted `node.name` RAW while every expression
                // path already went through `verilog_safe_identifier`. A local
                // array named `buf` -- a Verilog primitive gate -- produced
                // `reg [15:0] buf[0:3];`, which iverilog rejects with a bare
                // "syntax error". Four of the ten real Icarus rejections are
                // this one unescaped site. See T53.
                self.write_line(&format!(
                    "reg {}{}[{}:0] {}{};",
                    signed_str,
                    "",
                    elem_w - 1,
                    Self::verilog_safe_identifier(&node.name),
                    dims_str
                ));
            }
            if phase != LocalEmitPhase::Decl && child.is_some() {
                let child = child.unwrap();
                self.write_indent();
                self.write_line("begin");
                self.indent();
                self.emit_unpacked_primitive_array_init(
                    &node.name,
                    &node.extra_type,
                    child,
                );
                self.dedent();
                self.write_indent();
                self.write_line("end");
            } else if phase == LocalEmitPhase::Full {
                self.write_line("");
            }
            return;
        }

        if phase != LocalEmitPhase::Init {
            self.write_indent();
            let kw = "reg";
            let width = Self::type_to_width(&node.extra_type);
            let signed = Self::type_is_signed(&node.extra_type);
            let signed_str = if signed { "signed " } else { "" };
            let range = Self::range_decl(width);
            let range_str = if range.is_empty() {
                String::new()
            } else {
                format!("{} ", range)
            };
            // Escape a local name that collides with a Verilog keyword (e.g.
            // `task`) in both declaration and assignment, matching how reference
            // sites are already escaped, so the emitted Verilog is consistent.
            let safe = Self::verilog_safe_identifier(&node.name);
            self.write(&format!("{} {}{}{};", kw, signed_str, range_str, safe));
            if phase != LocalEmitPhase::Init {
                self.write_line("");
            }
        }
        if phase != LocalEmitPhase::Decl && !node.children.is_empty() {
            self.write_indent();
            self.write(&Self::verilog_safe_identifier(&node.name));
            self.write(" = ");
            self.gen_verilog_expr(&node.children[0]);
            self.write_line(";");
        }
    }

    pub(crate) fn gen_verilog_stmt(&mut self, node: &Node) {
        match node.kind {
            NodeKind::ExprReturn => {
                self.write_indent();
                if node.children.is_empty() {
                    // Bare `return;` in a function: set the early-return guard.
                    if !self.current_fn_name.is_empty() && !self.clocked_nonblocking {
                        self.write_line("__t27_ret = 1'b1;");
                    }
                }
                if !node.children.is_empty() {
                    // In Verilog functions, return is done by assigning to function name
                    let fn_name = if self.current_fn_name.is_empty() {
                        "/* return */".to_string()
                    } else {
                        Self::verilog_safe_identifier(&self.current_fn_name)
                    };
                    self.write(&format!("{} = ", fn_name));
                    // W528: when returning a nested array literal of scalar structs,
                    // lower it to a single packed concatenation matching the
                    // function's declared return width.
                    // W545: extend the same treatment to primitive scalar arrays so
                    // that [3]u8{...} is returned as a 24-bit packed vector.
                    let return_type = self.current_fn_return_type.clone();
                    let is_packed_array_return = node.children[0].kind
                        == NodeKind::ExprArrayLiteral
                        && Self::parse_array_type(&return_type)
                            .map(|(_, et)| {
                                self.struct_decls.contains_key(&et)
                                    || Self::is_primitive_scalar_type(&et)
                            })
                            .unwrap_or(false);
                    if is_packed_array_return {
                        self.emit_packed_array_literal_concat(
                            &node.children[0],
                            &return_type,
                        );
                    } else {
                        self.gen_verilog_expr(&node.children[0]);
                    }
                    self.write_line(";");
                    // EARLY RETURN: without this, execution falls through and
                    // later statements OVERWRITE the result -- a fn ending in
                    // `return 0;` returned 0 on every path (t27#1948 runtime
                    // divergence class). A guard register is used instead of
                    // `disable`, which corrupts recursive static functions.
                    if !self.current_fn_name.is_empty() && !self.clocked_nonblocking {
                        self.write_indent();
                        self.write_line("__t27_ret = 1'b1;");
                    }
                }
            }
            NodeKind::StmtLocal => {
                // #1741: inside a function body being hoisted, the declaration
                // was already emitted at the top; emit only the assignment.
                let phase = if self.hoist_fn_locals {
                    LocalEmitPhase::Init
                } else {
                    LocalEmitPhase::Full
                };
                self.emit_local(node, phase);
            }
            NodeKind::StmtAssign => {
                // W378/W379: detect tuple destructuring on the LHS of an
                // assignment: `let (a, b, c) = f(...)` is parsed as a
                // StmtAssign whose LHS is an ExprArrayLiteral with
                // extra_kind == "tuple" containing identifier children.
                if node.children.len() >= 2
                    && node.children[0].kind == NodeKind::ExprArrayLiteral
                    && node.children[0].extra_kind == "tuple"
                    && !node.children[0].children.is_empty()
                {
                    self.gen_verilog_let_destructuring(
                        &node.children[0],
                        &node.children[1],
                    );
                    return;
                }
                self.write_indent();
                if node.children.len() >= 2 {
                    let lhs = &node.children[0];
                    let rhs = &node.children[1];
                    // W546: detect assignment of a packed-vector expression to a
                    // function-local primitive scalar array.  The target identifier
                    // must be tracked as packed, and the RHS must be a call or
                    // array literal that produces a packed vector of the same width.
                    let is_packed_array_assign = lhs.kind == NodeKind::ExprIdentifier
                        && !lhs.name.is_empty()
                        && Self::is_primitive_array_type(&lhs.extra_type)
                        && (rhs.kind == NodeKind::ExprCall
                            || rhs.kind == NodeKind::ExprArrayLiteral);
                    if is_packed_array_assign {
                        let (dims, elem_type) = Self::primitive_array_info(&lhs.extra_type
                        ).unwrap_or((Vec::new(), "u32".to_string()));
                        self.write(&format!("{} = ", lhs.name));
                        if rhs.kind == NodeKind::ExprArrayLiteral {
                            self.emit_packed_array_literal_concat(rhs, &lhs.extra_type);
                        } else {
                            self.gen_verilog_expr(rhs);
                        }
                        self.write_line(";");
                        self.local_packed_primitive_arrays.insert(
                            lhs.name.clone(),
                            (dims.clone(), elem_type.clone()),
                        );
                    } else {
                        // Clocked bodies (`fn on_clock`) assign registered state
                        // with nonblocking `<=`; combinational code keeps `=`.
                        let asn = if self.clocked_nonblocking { " <= " } else { " = " };
                        self.in_lvalue = true;
                        self.gen_verilog_expr(lhs);
                        self.in_lvalue = false;
                        if let Some(op) = compound_binop(&node.extra_op) {
                            self.write(asn);
                            self.gen_verilog_expr(lhs);
                            self.write(&format!(" {} ", op));
                        } else {
                            self.write(asn);
                        }
                        self.gen_verilog_expr(rhs);
                    }
                }
                self.write_line(";");
            }
            NodeKind::StmtIf => {
                self.gen_verilog_if_stmt(node);
            }
            NodeKind::StmtWhile => {
                self.gen_verilog_while_stmt(node);
            }
            NodeKind::StmtFor => {
                self.gen_verilog_for_stmt(node);
            }
            NodeKind::StmtForRange => {
                self.gen_verilog_for_range_stmt(node);
            }
            NodeKind::StmtBreak => {
                // t27#2988: this emitted `disable fork;`. `disable fork` kills
                // processes spawned by a `fork` in the CURRENT SCOPE, and the
                // token `fork` occurred nowhere in the generated corpus except
                // inside that very line -- so every site was a no-op, the loop
                // ran to completion, and later iterations overwrote whatever
                // the break was meant to preserve. `iverilog -g2012` accepts
                // it silently.
                //
                // Two numbers stood here and both were scoped to a reading this
                // fix superseded. The population is 643 generated .v files, not
                // the 581 under specs/. And the sites are 17 in 8 files, not
                // fourteen: `tri jumps census` reads 17 sites sharing 14 guard
                // FLAGS, and fourteen was the count of `disable fork;` lines
                // before the fix. The old wrong number equals a real current
                // number of a different quantity, so checking it against the
                // census confirms it. Quote the census, not this comment.
                //
                // It was also emitted at COLUMN 0: `write_line` without
                // `write_indent`. Both are fixed here.
                let g = self.loop_guards.last().copied();
                match g {
                    Some(g) if g.brk => {
                        self.write_indent();
                        self.write_line(&format!("__t27_brk_{} = 1'b1;", g.id));
                    }
                    _ => {
                        // No flag in scope: a clocked (`<=`) body, where a
                        // blocking guard would not settle. Say it, do not fake
                        // it -- a comment that names the issue is findable; a
                        // `disable fork;` that reads like a lowering is not.
                        self.write_indent();
                        self.write_line(
                            "// t27#2988: `break` NOT LOWERED -- no guard flag in this scope.",
                        );
                    }
                }
            }
            NodeKind::StmtContinue => {
                // t27#2988: this emitted `/* continue */;` -- a comment and an
                // empty statement. Same repair, same reason.
                let g = self.loop_guards.last().copied();
                match g {
                    Some(g) if g.cnt => {
                        self.write_indent();
                        self.write_line(&format!("__t27_cnt_{} = 1'b1;", g.id));
                    }
                    _ => {
                        self.write_indent();
                        self.write_line(
                            "// t27#2988: `continue` NOT LOWERED -- no guard flag in this scope.",
                        );
                    }
                }
            }
            NodeKind::StmtExpr => {
                self.write_indent();
                if !node.children.is_empty() {
                    self.gen_verilog_expr(&node.children[0]);
                }
                self.write_line(";");
            }
            _ => {
                self.write_indent();
                self.gen_verilog_expr(node);
                self.write_line(";");
            }
        }
    }

    pub(crate) fn gen_verilog_if_stmt(&mut self, node: &Node) {
        self.write_indent();
        self.write("if (");
        if !node.children.is_empty() {
            self.gen_verilog_expr(&node.children[0]);
        }
        self.write_line(") begin");

        self.indent();
        if node.children.len() > 1 {
            self.gen_verilog_stmt_seq(&node.children[1].children);
        }
        self.dedent();

        if node.children.len() > 2 {
            let else_block = &node.children[2];
            if else_block.children.len() == 1 && else_block.children[0].kind == NodeKind::StmtIf {
                self.write_indent();
                self.write("end else ");
                // Inline else-if
                self.gen_verilog_if_stmt_inline(&else_block.children[0]);
            } else {
                self.write_indent();
                self.write_line("end else begin");
                self.indent();
                self.gen_verilog_stmt_seq(&else_block.children);
                self.dedent();
                self.write_indent();
                self.write_line("end");
            }
        } else {
            self.write_indent();
            self.write_line("end");
        }
    }

    pub(crate) fn gen_verilog_if_stmt_inline(&mut self, node: &Node) {
        self.write("if (");
        if !node.children.is_empty() {
            self.gen_verilog_expr(&node.children[0]);
        }
        self.write_line(") begin");

        self.indent();
        if node.children.len() > 1 {
            self.gen_verilog_stmt_seq(&node.children[1].children);
        }
        self.dedent();

        if node.children.len() > 2 {
            let else_block = &node.children[2];
            if else_block.children.len() == 1 && else_block.children[0].kind == NodeKind::StmtIf {
                self.write_indent();
                self.write("end else ");
                self.gen_verilog_if_stmt_inline(&else_block.children[0]);
            } else {
                self.write_indent();
                self.write_line("end else begin");
                self.indent();
                self.gen_verilog_stmt_seq(&else_block.children);
                self.dedent();
                self.write_indent();
                self.write_line("end");
            }
        } else {
            self.write_indent();
            self.write_line("end");
        }
    }

    /// W700: a `while` with a LITERAL bound becomes a bounded `for`.
    ///
    /// T192 measured it: a `while` body lowers to ZERO LOGIC, even when its
    /// bound is a compile-time constant.
    ///
    ///     if (a > b) return 1;                    132 LUT
    ///     return a + b;                            96 LUT
    ///     while (i < 4) { acc = acc + a; ... }       0 LUT
    ///
    /// `ternary_mac` reaches 951 LUT and contains no `while` at all. yosys
    /// elaborates a `while` inside a combinational `function` by discarding it:
    /// there is no static trip count, so there is nothing to unroll, and the
    /// whole body disappears without a warning.
    ///
    /// The transform is the standard fuel bound, and it preserves semantics for
    /// any loop that terminates within N iterations:
    ///
    ///     for (fuel = 0; fuel < N; fuel = fuel + 1)
    ///         if (<cond>) begin <body> end
    ///
    /// N is taken from the condition when it is `expr < LITERAL` or
    /// `expr <= LITERAL`. **When the bound is not a literal the loop is left
    /// alone and SAID SO**, because a runtime trip count cannot be unrolled by
    /// anything -- and a silently-vanishing body is what this repair exists to
    /// remove. Same discipline as W699's port width: derive it or refuse it,
    /// never default it.
    pub(crate) fn while_literal_bound(node: &Node) -> Option<u64> {
        let cond = node.children.first()?;
        if cond.kind != NodeKind::ExprBinary {
            return None;
        }
        let op = cond.extra_op.trim();
        if op != "<" && op != "<=" {
            return None;
        }
        let rhs = cond.children.get(1)?;
        if rhs.kind != NodeKind::ExprLiteral {
            return None;
        }
        let n: u64 = rhs.value.trim().parse().ok()?;
        // `<=` runs one more time than `<`.
        Some(if op == "<=" { n.saturating_add(1) } else { n })
    }

    pub(crate) fn gen_verilog_while_stmt(&mut self, node: &Node) {
        if let Some(bound) = Self::while_literal_bound(node) {
            let n = self.while_fuel_counter;
            self.while_fuel_counter += 1;
            let fuel = format!("__t27_fuel_{n}");
            let blk = format!("__t27_loop_{n}");
            self.write_indent();
            self.write_line(&format!(
                "// W700: bounded `while` unrolled to a static trip count of {bound}."
            ));
            // The counter MUST be declared, and Verilog allows a declaration only
            // at the start of a NAMED block -- so the loop gets one. The first
            // version of this transform emitted the `for` with an undeclared
            // variable, which turned a silently-empty module into a hard error:
            //   iverilog: register `__t27_fuel_0' unknown
            //   yosys:    Left hand side of 1st expression of procedural
            //             for-loop is not a register!
            // Louder, and still broken. The named block fixes both.
            // t27#2988: this loop's guard flags. The trip count MUST stay
            // static -- that is the whole point of W700 -- so the guard goes on
            // the inner `if`, never on the `for` header.
            let body: &[Node] = if node.children.len() > 1 {
                &node.children[node.children.len() - 1].children
            } else {
                &[]
            };
            let g = self.push_loop_guard(body, Some(n));
            self.write_indent();
            self.write_line(&format!("begin : {blk}"));
            self.indent();
            self.write_indent();
            self.write_line(&format!("integer {fuel};"));
            self.emit_loop_guard_decls(g);
            self.write_indent();
            self.write_line(&format!("for ({fuel} = 0; {fuel} < {bound}; {fuel} = {fuel} + 1) begin"));
            self.indent();
            self.write_indent();
            self.write("if (");
            let lc = g.loop_cond();
            if !lc.is_empty() {
                self.write(&format!("{lc} && "));
            }
            if !node.children.is_empty() {
                self.gen_verilog_expr(&node.children[0]);
            }
            self.write_line(") begin");
            self.indent();
            if node.children.len() > 1 {
                self.emit_continue_reset(g);
                self.gen_verilog_stmt_seq(body);
                // W-27: body is the LAST child; a `while (c) : (step)` puts the step at [1].
                // t27#2988: the step runs on `continue` (Zig semantics), so it
                // sits OUTSIDE the iteration barrier and is guarded only by the
                // flags that stop the loop.
                if node.children.len() > 2 {
                    if lc.is_empty() {
                        self.gen_verilog_stmt(unwrap_single(&node.children[1]));
                    } else {
                        self.write_indent();
                        self.write_line(&format!("if ({lc}) begin"));
                        self.indent();
                        self.gen_verilog_stmt(unwrap_single(&node.children[1]));
                        self.dedent();
                        self.write_indent();
                        self.write_line("end");
                    }
                }
            }
            self.pop_loop_guard();
            self.dedent();
            self.write_indent();
            self.write_line("end");
            self.dedent();
            self.write_indent();
            self.write_line("end");
            self.dedent();
            self.write_indent();
            self.write_line("end");
            return;
        }

        self.write_indent();
        self.write_line(
            "// W700/W702: NOT UNROLLED -- the bound is not a literal, so there is no",
        );
        self.write_indent();
        self.write_line(
            "// static trip count and nothing can unroll it.",
        );
        self.write_indent();
        self.write_line("//");
        self.write_indent();
        self.write_line(
            "// W702 measured the consequence, which is NOT a silent zero: yosys rejects",
        );
        self.write_indent();
        self.write_line("// the enclosing function outright --");
        self.write_indent();
        self.write_line(
            "//     ERROR: Function \\<name> can only be called with constant arguments.",
        );
        self.write_indent();
        self.write_line(
            "// -- because a Verilog `function` is combinational by definition and a",
        );
        self.write_indent();
        self.write_line(
            "// data-dependent trip count is not. NINE of the thirteen entry-point specs",
        );
        self.write_indent();
        self.write_line("// that fail synthesis fail exactly here.");
        self.write_indent();
        self.write_line("//");
        self.write_indent();
        self.write_line(
            "// The fix is a DESIGN decision this compiler does not make: either give the",
        );
        self.write_indent();
        self.write_line(
            "// loop a compile-time bound, or move the entry point to `fn on_clock` and let",
        );
        self.write_indent();
        self.write_line(
            "// it be the multi-cycle operation it actually is. A loop whose length depends",
        );
        self.write_indent();
        self.write_line("// on data is sequential; naming it combinational is the error.");
        // t27#2988: this loop has NO static trip count, so a `break` guard on
        // the body would stop the writes and not the spinning -- the flag has to
        // be in the CONDITION or the loop never ends. That is also why `disable`
        // cannot serve here: there is nothing to disable until a block exists,
        // and a block per iteration is exactly the cost this shape avoids.
        //
        // The same argument applies to a `return` inside this loop and is NOT
        // acted on here; see #2989 and the note on `LoopGuard`.
        let body: &[Node] = if node.children.len() > 1 {
            &node.children[node.children.len() - 1].children
        } else {
            &[]
        };
        let g = self.push_loop_guard(body, None);
        if g.needs_block() {
            self.write_indent();
            self.write_line(&format!("begin : __t27_loop_{}", g.id));
            self.indent();
            self.emit_loop_guard_decls(g);
        }
        self.write_indent();
        self.write("while (");
        let lc = g.loop_cond();
        if !lc.is_empty() {
            self.write(&format!("{lc} && "));
        }
        if !node.children.is_empty() {
            self.gen_verilog_expr(&node.children[0]);
        }
        self.write_line(") begin");

        self.indent();
        if node.children.len() > 1 {
            self.emit_continue_reset(g);
            self.gen_verilog_stmt_seq(body);
            // W-27: body is the LAST child; a `while (c) : (step)` puts the step at [1].
            if node.children.len() > 2 {
                if lc.is_empty() {
                    self.gen_verilog_stmt(unwrap_single(&node.children[1]));
                } else {
                    self.write_indent();
                    self.write_line(&format!("if ({lc}) begin"));
                    self.indent();
                    self.gen_verilog_stmt(unwrap_single(&node.children[1]));
                    self.dedent();
                    self.write_indent();
                    self.write_line("end");
                }
            }
        }
        self.pop_loop_guard();
        self.dedent();
        self.write_indent();
        self.write_line("end");
        if g.needs_block() {
            self.dedent();
            self.write_indent();
            self.write_line("end");
        }
    }

    pub(crate) fn gen_verilog_for_stmt(&mut self, node: &Node) {
        // Emit as integer for loop: for (i = 0; i < N; i = i + 1)
        let body_idx = node.children.len().saturating_sub(1);
        // t27#2988: allocate this loop's guard flags before anything is
        // written, because a `reg` may only be declared at the top of a NAMED
        // block and that block has to open first.
        let body: &[Node] = if node.children.is_empty() {
            &[]
        } else {
            &node.children[body_idx].children
        };
        let g = self.push_loop_guard(body, None);
        let lc = g.loop_cond();
        if g.needs_block() {
            self.write_indent();
            self.write_line(&format!("begin : __t27_loop_{}", g.id));
            self.indent();
            self.emit_loop_guard_decls(g);
        }

        // Use capture variable name if available, else default to __i
        let iter_var_raw = if !node.params.is_empty() {
            node.params[0].0.clone()
        } else {
            "__i".to_string()
        };
        let iter_var = Self::verilog_safe_identifier(&iter_var_raw);

        // Try to extract the range/iterable from children[0]
        // For range-based: for (iter_var = 0; iter_var < upper; iter_var = iter_var + 1)
        self.write_indent();
        if body_idx > 0 {
            let iterable = &node.children[0];
            // #2997: a RANGE is not a bound. Writing the iterable whole put the
            // range expression where the comparison belongs --
            // `for (i = 0; i < (0 .. 1000); i = i + 1)` -- which `iverilog`
            // answers with `syntax error`. 38 specs carried it in the simulation
            // path and 10 in synthesizable RTL.
            //
            // The range is an `ExprBinary` whose `extra_op` is "..", NOT the
            // `ExprRange` variant: that variant is declared in `NodeKind` and
            // constructed nowhere, so matching on it matches nothing. #2849
            // learned that in the C emitter and this is the same test; the
            // repair did not travel when it was made.
            let is_range = iterable.kind == NodeKind::ExprBinary
                && iterable.extra_op == ".."
                && iterable.children.len() == 2;
            if is_range {
                // The counter keeps whatever `collect_fn_loop_vars` DECLARED for
                // this loop, and nothing else. The C emitter renames a `_`
                // capture to a reserved name (#2849) and can afford to, because
                // it declares the counter in the `for` header. Here the
                // declaration is hoisted to the top of the function body by a
                // different function, so a rename in one place and not the other
                // is `register `__t27_i' unknown in …` -- which is what the
                // first version of this change did, caught by the probe and not
                // by the corpus, because all 36 carriers already failed to
                // elaborate for the very defect being repaired.
                let var = &iter_var;
                self.write(&format!("for ({var} = "));
                self.gen_verilog_expr(&iterable.children[0]);
                self.write(&format!("; {var} < "));
                self.gen_verilog_expr(&iterable.children[1]);
                self.write(&format!("; {var} = {var} + 1)"));
            } else {
                // Emit: integer iter_var; for (iter_var = 0; iter_var < iterable; iter_var = iter_var + 1)
                self.write_line("// for-each over iterable");
                self.write_indent();
                self.write(&format!("for ({} = 0; {} < ", iter_var, iter_var));
                self.gen_verilog_expr(iterable);
                self.write(&format!("; {} = {} + 1)", iter_var, iter_var));
            }
        } else {
            self.write(&format!("for ({0} = 0; {0} < 1; {0} = {0} + 1)", iter_var));
        }
        // t27#2988: the guard rides the loop BODY, not the `for` header. A
        // data-dependent header would cost the static trip count yosys needs to
        // unroll this; `for (..) if (guard) begin` keeps it and adds no nesting
        // level, so the body's indentation -- and its bytes -- do not move.
        if lc.is_empty() {
            self.write_line(" begin");
        } else {
            self.write_line(&format!(" if ({lc}) begin"));
        }

        self.indent();
        if !node.children.is_empty() {
            self.emit_continue_reset(g);
            self.gen_verilog_stmt_seq(&node.children[body_idx].children);
        }
        self.pop_loop_guard();
        self.dedent();
        self.write_indent();
        self.write_line("end");
        if g.needs_block() {
            self.dedent();
            self.write_indent();
            self.write_line("end");
        }
    }

    pub(crate) fn gen_verilog_for_range_stmt(&mut self, node: &Node) {
        let var = Self::verilog_safe_identifier(&node.name);
        // t27#2988: same shape as gen_verilog_for_stmt -- guard the body,
        // keep the header's trip count static.
        let body: &[Node] = if node.children.len() > 2 {
            &node.children[2].children
        } else {
            &[]
        };
        let g = self.push_loop_guard(body, None);
        let lc = g.loop_cond();
        if g.needs_block() {
            self.write_indent();
            self.write_line(&format!("begin : __t27_loop_{}", g.id));
            self.indent();
            self.emit_loop_guard_decls(g);
        }
        self.write_indent();
        if node.children.len() >= 2 {
            self.write(&format!("for ({var} = "));
            self.gen_verilog_expr(&node.children[0]);
            self.write(&format!("; {var} < "));
            self.gen_verilog_expr(&node.children[1]);
            self.write(&format!("; {var} = {var} + 1)"));
        }
        if lc.is_empty() {
            self.write_line(" begin");
        } else {
            self.write_line(&format!(" if ({lc}) begin"));
        }
        self.indent();
        if node.children.len() > 2 {
            self.emit_continue_reset(g);
            self.gen_verilog_stmt_seq(body);
        }
        self.pop_loop_guard();
        self.dedent();
        self.write_indent();
        self.write_line("end");
        if g.needs_block() {
            self.dedent();
            self.write_indent();
            self.write_line("end");
        }
    }

    pub(crate) fn gen_verilog_expr(&mut self, node: &Node) {
        match node.kind {
            NodeKind::ExprLiteral => {
                let val = &node.value;
                // W458: string literals must escape newlines (and tabs / embedded
                // quotes) before they are written into a Verilog string literal,
                // otherwise Yosys emits "unterminated string" / "unknown escape
                // sequence" warnings.
                if node.extra_kind == "string" {
                    let escaped = val
                        .replace('\\', "\\\\")
                        .replace('\n', "\\n")
                        .replace('\t', "\\t")
                        .replace('"', "\\\"");
                    self.write(&format!("\"{}\"", escaped));
                    return;
                }
                // Render integer literals as plain decimal (valid Verilog).
                // Verilog rejects `0x..`/`0b..` and Rust-style `_` separators,
                // so parse the numeric value and print it in base 10.
                let clean: String = val.chars().filter(|&c| c != '_').collect();
                if let Some(hex) = clean.strip_prefix("0x").or_else(|| clean.strip_prefix("0X")) {
                    match u128::from_str_radix(hex, 16) {
                        Ok(n) => self.write(&n.to_string()),
                        Err(_) => self.write(val),
                    }
                } else if let Some(bin) = clean.strip_prefix("0b").or_else(|| clean.strip_prefix("0B")) {
                    match u128::from_str_radix(bin, 2) {
                        Ok(n) => self.write(&n.to_string()),
                        Err(_) => self.write(val),
                    }
                } else if val == "true" {
                    self.write("1'b1");
                } else if val == "false" {
                    self.write("1'b0");
                } else if !clean.is_empty() && clean.chars().all(|c| c.is_ascii_digit()) {
                    // Plain decimal, possibly with `_` separators — normalize.
                    self.write(&clean);
                } else {
                    self.write(val);
                }
            }
            NodeKind::ExprIdentifier => {
                // W458: if this identifier is a function parameter bound to a
                // module-level array, emit the module array name instead.
                if let Some(bindings) = self
                    .array_param_bindings
                    .get(&self.current_fn_name_original)
                {
                    if let Some(bound) = bindings.get(&node.name) {
                        self.write(&Self::verilog_safe_identifier(bound));
                    } else {
                        self.write(&Self::verilog_safe_identifier(&node.name));
                    }
                } else {
                    self.write(&Self::verilog_safe_identifier(&node.name));
                }
            }
            NodeKind::ExprEnumValue => {
                self.write(&Self::verilog_safe_identifier(&node.name));
            }
            NodeKind::ExprCall => {
                // W660: `default_input()` / `valid_input()` are TEMPLATE SCAFFOLD,
                // not functions. 571 generated tests are shaped
                //
                //     test f_basic_case
                //         given input = default_input()
                //         when result = f(input)
                //         then result != undefined
                //
                // and neither helper is defined anywhere. The Zig backend has
                // resolved them since W585 (see collect_scaffold_locals, which
                // recovers the type from the consumer's declared parameter and
                // emits `std.mem.zeroes(T)`). The VERILOG backend never did, so
                // every one of these specs died at
                //
                //     error: No function named `default_input' found
                //
                // Measured before this fix: 141 of the 444 specs that generate
                // Verilog carried a scaffold call -- 32% -- and it was the single
                // largest cause in a 60-spec sample, 15 of 46 failures.
                //
                // Verilog needs no type recovery: the binding is already declared
                // as a `reg` of the right width by the local emitter, so the zero
                // value is the literal 0 and the width follows the declaration.
                // The tests using these bindings assert only `result != undefined`,
                // so a defined default is exactly what they want.
                if matches!(node.name.as_str(), "default_input" | "valid_input")
                    && node.children.is_empty()
                {
                    self.write("0");
                    return;
                }

                // #2413(2): `.len()` on an array folds to its declared length.
                // The Rust backend has resolved this shape since 7172; Verilog
                // emitted the method call VERBATIM (`MAC_LUT.len(1'b0)`) and
                // iverilog rejected it: arrays have no methods in Verilog.
                // Three parse shapes reach here for the same source text:
                // method-kind (assert path), a call whose child is the
                // field-access `RECV.len` (given-binding path), and a call
                // carrying the qualified name itself.
                let len_receiver: Option<String> = if node.name == "len"
                    && node.extra_kind == "method"
                    && node.children.len() == 1
                    && node.children[0].kind == NodeKind::ExprIdentifier
                {
                    Some(node.children[0].name.clone())
                } else if node.name == "len"
                    && !node.children.is_empty()
                    && node.children[0].kind == NodeKind::ExprFieldAccess
                    && node.children[0].name == "len"
                    && node.children[0]
                        .children
                        .first()
                        .map(|b| b.kind == NodeKind::ExprIdentifier)
                        .unwrap_or(false)
                {
                    Some(node.children[0].children[0].name.clone())
                } else if let Some(base) = node.name.strip_suffix(".len") {
                    if !base.is_empty() && !base.contains('.') {
                        Some(base.to_string())
                    } else {
                        None
                    }
                } else {
                    None
                };
                if let Some(recv) = len_receiver {
                    let ty = self
                        .local_types
                        .get(&recv)
                        .or_else(|| self.param_types.get(&recv))
                        .or_else(|| self.module_types.get(&recv))
                        .cloned();
                    if let Some(ty) = ty {
                        if let Some((dims, _)) = Self::parse_array_type(&ty) {
                            let n: usize = dims.iter().product();
                            self.write(&n.to_string());
                            return;
                        }
                    }
                }


                // W663: Zig builtins must not reach Verilog.
                //
                // `CCodegen` has handled these since its own wave (see the
                // `@compileAssert` / `@setEvalBranchQuota` arms around line
                // 14520); the Verilog backend never did, and emitted them raw:
                //
                //     @setEvalBranchQuota(10000);
                //     base = @as(f64, @floatFromInt(timing[0 +: 64]));
                //
                // Measured across the 444 specs that generate Verilog: 21 carry
                // a leaked builtin, 12 of them carry ONLY the quota hint. By
                // occurrence: @setEvalBranchQuota 83, @as 27, @floatFromInt 18,
                // @intFromEnum 14, @enumFromInt 5, @intFromFloat 4, @intCast 4.
                //
                // Two shapes, both mechanical:
                //   * a comptime HINT with no runtime meaning -> a comment, as
                //     the C backend already does;
                //   * an identity-shaped CONVERSION -> its value operand, since
                //     Verilog is untyped at this level and the conversion is a
                //     no-op once the width is fixed by the declaration.
                //
                // Anything else `@`-prefixed is left alone deliberately: it will
                // still fail loudly rather than be silently mistranslated.
                if node.name.starts_with('@') {
                    match node.name.as_str() {
                        // Comptime hint: no value, no runtime effect.
                        "@setEvalBranchQuota" => {
                            self.write("/* ");
                            self.write(&node.name);
                            self.write(" */");
                            return;
                        }
                        // `@as(T, x)` -- the value is the SECOND operand.
                        "@as" if node.children.len() == 2 => {
                            self.gen_verilog_expr(&node.children[1]);
                            return;
                        }
                        // Identity-shaped conversions: pass the value through.
                        "@intCast" | "@intFromEnum" | "@enumFromInt" | "@intFromFloat"
                        | "@floatFromInt" | "@truncate" | "@bitCast"
                            if node.children.len() == 1 =>
                        {
                            self.gen_verilog_expr(&node.children[0]);
                            return;
                        }
                        _ => {}
                    }
                }

                // W557: inside test/bench blocks, reference a pre-declared temporary
                // for pure calls instead of re-invoking them. The temporary was
                // assigned earlier in the block by materialize_call_array_tmp.
                if self.use_call_array_temps && !self.call_array_tmp_names.is_empty() {
                    let mut call_text = String::new();
                    self.collect_expr_text(node, &mut call_text);
                    if let Some(tmp_name) = self.call_array_tmp_names.get(&call_text).cloned() {
                        self.write(&tmp_name);
                        return;
                    }
                }
                // The declaration at gen_verilog_fn already escapes keyword names; the call
                // site must match, or `function \assume ;` is declared and `assume(...)`
                // is called -- two different identifiers. formal.v:187.
                // W664: a namespaced path in CALL position -- `TernaryWeight::minus(x)`
                // -- reaches here as the call's name and never passes through
                // `verilog_safe_identifier`, so the `::` substitution applied
                // there missed it. Two specs, eleven sites, after the identifier
                // path fixed twenty-one specs.
                self.write(&Self::verilog_safe_identifier(&node.name));
                self.write("(");
                // W458: drop module-level array arguments from the emitted
                // Verilog argument list. The function body references the bound
                // module array by name directly, so the array value is not passed
                // through a scalar input port.
                let skip_indices = self
                    .array_param_indices
                    .get(&node.name)
                    .cloned()
                    .unwrap_or_default();
                let mut first = true;
                for (i, arg) in node.children.iter().enumerate() {
                    if skip_indices.contains(&i) {
                        continue;
                    }
                    if !first {
                        self.write(", ");
                    }
                    first = false;
                    self.gen_verilog_expr(arg);
                }
                // W530: zero-argument functions are emitted with a dummy `_unused`
                // input by gen_verilog_fn, so Icarus Verilog needs a placeholder
                // argument at call sites.
                if node.children.is_empty() {
                    self.write("1'b0");
                }
                self.write(")");
            }
            NodeKind::ExprBinary => {
                if node.children.len() >= 2 {
                    // R-SI-1: Multiplication must not appear as `*` operator in
                    // synthesizable RTL. Emit `__mul_noop(a, b)` instead — the
                    // function definition is injected once per module preamble.
                    let real_mul = matches!(node.extra_op.as_str(), "*" | "*%")
                        && (self.verilog_expr_is_real(&node.children[0])
                            || self.verilog_expr_is_real(&node.children[1]));
                    if matches!(node.extra_op.as_str(), "*" | "*%") && !real_mul {
                        self.write("__mul_noop(");
                        self.gen_verilog_expr(&node.children[0]);
                        self.write(", ");
                        self.gen_verilog_expr(&node.children[1]);
                        self.write(")");
                    } else if real_mul {
                        // A `real` multiply: the ladder would round both operands
                        // to integers. R-SI-1 does not reach a simulation-only type.
                        self.write("(");
                        self.gen_verilog_expr(&node.children[0]);
                        self.write(" * ");
                        self.gen_verilog_expr(&node.children[1]);
                        self.write(")");
                    } else {
                        // Map operators. Wrapping operators (+% -%) collapse to the
                        // plain operator: Verilog arithmetic already wraps by width.
                        let op = match node.extra_op.as_str() {
                            "&&" | "and" => "&&",
                            "||" | "or" => "||",
                            "==" => "==",
                            "!=" => "!=",
                            ">=" => ">=",
                            "<=" => "<=",
                            ">" => ">",
                            "<" => "<",
                            "+" | "+%" => "+",
                            "-" | "-%" => "-",
                            "/" => "/",
                            "%" => "%",
                            "&" => "&",
                            "|" => "|",
                            "^" => "^",
                            "<<" => "<<",
                            ">>" => ">>",
                            other => other,
                        };
                        // W565: signed-aware ordered comparison. Verilog makes an
                        // ordered comparison UNSIGNED if either operand is unsigned,
                        // so a signed i8 (e.g. trend = -16 = 8'hF0) meeting an
                        // unsigned const reads as 240 and the test diverges from
                        // Rust/Zig/C (which promote both to a signed int). When at
                        // least one operand is signed, compare in the signed domain
                        // with C-promotion semantics: the signed operand is wrapped
                        // in $signed() (Verilog sign-extends it into the wider signed
                        // context) and the unsigned operand is zero-extended one bit,
                        // $signed({1'b0, x}), so it stays non-negative.
                        // W-27: a RIGHT SHIFT of a signed value needs `>>>`.
                        // Verilog's `>>` fills with zeros whatever the operand
                        // is declared, and the repair below fires only on
                        // ordered relations, so no shift was ever fixed up. On
                        // `specs/igla/race/cordic_fixed.t27:42`, `x - (y >> shift)`
                        // with x=100, y=-64, shift=2 simulates to -16268 where
                        // the spec, C and Zig all say 116: y = 16'hFFC0 = 65472,
                        // 65472 >> 2 = 16368, 100 - 16368 = -16268.
                        //
                        // This project's own hand-written golden CORDIC RTL
                        // writes `y0 >>> 1` for the identical rotation, so the
                        // right operator was known and the expression path
                        // emitted it zero times across 559 generated modules.
                        let shift_signed = node.extra_op == ">>"
                            && matches!(
                                self.expr_width_signed(&node.children[0]),
                                Some((_, true))
                            );
                        let op = if shift_signed { ">>>" } else { op };
                        let ordered_rel = matches!(op, "<" | "<=" | ">" | ">=");
                        let rel_signed = ordered_rel
                            && match (
                                self.expr_width_signed(&node.children[0]),
                                self.expr_width_signed(&node.children[1]),
                            ) {
                                (Some((_, ls)), Some((_, rs))) => ls || rs,
                                _ => false,
                            };
                        if rel_signed {
                            let (_, ls) = self
                                .expr_width_signed(&node.children[0])
                                .unwrap_or((0, false));
                            let (_, rs) = self
                                .expr_width_signed(&node.children[1])
                                .unwrap_or((0, false));
                            self.write("(");
                            self.emit_verilog_signed_rel_operand(&node.children[0], ls);
                            self.write(&format!(" {} ", op));
                            self.emit_verilog_signed_rel_operand(&node.children[1], rs);
                            self.write(")");
                        } else {
                            self.write("(");
                            self.gen_verilog_expr(&node.children[0]);
                            self.write(&format!(" {} ", op));
                            self.gen_verilog_expr(&node.children[1]);
                            self.write(")");
                        }
                    }
                }
            }
            NodeKind::ExprUnary => {
                let op = match node.extra_op.as_str() {
                    "!" | "not" => "!",
                    "-" => "-",
                    "~" => "~",
                    other => other,
                };
                self.write(op);
                if !node.children.is_empty() {
                    self.gen_verilog_expr(&node.children[0]);
                }
            }
            NodeKind::ExprFieldAccess => {
                if !node.children.is_empty() {
                    // W527: packed array-of-struct field access (e.g. m[i][j].x).
                    if self.try_emit_struct_array_access(&node.children[0], Some(&node.name)) {
                        return;
                    }
                    let child = &node.children[0];
                    // #2240: NESTED scalar-struct field access (e.g. state.flags.empty).
                    // The single-level branch below matches only identifier/index/call
                    // bases, so a field-access base fell through to name-flattening and
                    // emitted `state[96 +: 4]_empty` -- an identifier fragment glued onto
                    // a part-select, invalid Verilog (fifo.v, 6 sites). Resolve the whole
                    // chain to ONE cumulative part-select on the base identifier.
                    if child.kind == NodeKind::ExprFieldAccess {
                        let mut names = vec![node.name.clone()];
                        let mut cur = child;
                        while cur.kind == NodeKind::ExprFieldAccess && !cur.children.is_empty() {
                            names.push(cur.name.clone());
                            cur = &cur.children[0];
                        }
                        if cur.kind == NodeKind::ExprIdentifier {
                            names.reverse();
                            let chain_base = cur.name.clone();
                            if let Some(local_ty) = self.local_types
                                .get(&chain_base)
                                .or_else(|| self.param_types.get(&chain_base))
                                .or_else(|| self.module_types.get(&chain_base))
                            {
                                if self.is_lowerable_scalar_struct_type(local_ty)
                                    && Self::parse_array_type(local_ty).is_none()
                                {
                                    let mut cur_ty = Self::base_type_name(local_ty);
                                    let mut total_off = 0u32;
                                    let mut fw = 0u32;
                                    let mut ftype = String::new();
                                    let mut ok = true;
                                    for fname in &names {
                                        match self.struct_field_offset(&cur_ty, fname) {
                                            Some((off, w)) => {
                                                total_off += off;
                                                fw = w;
                                                ftype = self.struct_decls.get(&cur_ty)
                                                    .and_then(|fs| {
                                                        fs.iter()
                                                            .find(|(n, _)| n == fname)
                                                            .map(|(_, t)| t.clone())
                                                    })
                                                    .unwrap_or_default();
                                                cur_ty = Self::base_type_name(&ftype);
                                            }
                                            None => { ok = false; break; }
                                        }
                                    }
                                    if ok && fw > 0 {
                                        let signed = Self::scalar_field_is_signed(&ftype);
                                        let slice = format!("{}[{} +: {}]", Self::verilog_safe_identifier(&chain_base), total_off, fw);
                                        if signed && !self.in_lvalue {
                                            self.write(&format!("$signed({})", slice));
                                        } else {
                                            self.write(&slice);
                                        }
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    // W533: packed single scalar-struct field access (e.g. p.x).
                    let base_name = match child.kind {
                        NodeKind::ExprIdentifier => child.name.clone(),
                        NodeKind::ExprIndex if !child.children.is_empty() => {
                            match child.children[0].kind {
                                NodeKind::ExprIdentifier => child.children[0].name.clone(),
                                _ => String::new(),
                            }
                        }
                        _ => String::new(),
                    };
                    if !base_name.is_empty() {
                        if let Some(local_ty) = self.local_types
                            .get(&base_name)
                            .or_else(|| self.param_types.get(&base_name))
                            .or_else(|| self.module_types.get(&base_name))
                        {
                            let base_ty = Self::base_type_name(local_ty);
                            if self.is_lowerable_scalar_struct_type(local_ty)
                                && Self::parse_array_type(local_ty).is_none()
                            {
                                if let Some((off, fw)) =
                                    self.struct_field_offset(&base_ty, &node.name)
                                {
                                    let ftype = self.struct_decls.get(&base_ty)
                                        .and_then(|fs| {
                                            fs.iter()
                                                .find(|(n, _)| n == &node.name)
                                                .map(|(_, t)| t.clone())
                                        })
                                        .unwrap_or_default();
                                    let signed = Self::scalar_field_is_signed(&ftype);
                                    let slice = format!("{}[{} +: {}]", Self::verilog_safe_identifier(&base_name), off, fw);
                                    if signed && !self.in_lvalue {
                                        self.write(&format!("$signed({})", slice));
                                    } else {
                                        self.write(&slice);
                                    }
                                    return;
                                }
                            }
                        }
                    }
                    // W533: packed scalar-struct field access on a function-call
                    // result (e.g. make().x).
                    if child.kind == NodeKind::ExprCall && !child.name.is_empty() {
                        if let Some(ret_ty) = self.fn_return_types.get(&child.name) {
                            let base_ty = Self::base_type_name(ret_ty);
                            if self.is_lowerable_scalar_struct_type(ret_ty)
                                && Self::parse_array_type(ret_ty).is_none()
                            {
                                if let Some((off, fw)) =
                                    self.struct_field_offset(&base_ty, &node.name)
                                {
                                    let ftype = self.struct_decls.get(&base_ty)
                                        .and_then(|fs| {
                                            fs.iter()
                                                .find(|(n, _)| n == &node.name)
                                                .map(|(_, t)| t.clone())
                                        })
                                        .unwrap_or_default();
                                    let signed = Self::scalar_field_is_signed(&ftype);
                                    let mut call_key = String::new();
                                    self.collect_expr_text(child, &mut call_key);
                                    // W560: if a call temporary has been pre-declared
                                    // for this scalar-struct return, slice the temporary
                                    // instead of re-invoking the function.
                                    let (base_expr, needs_parens) =
                                        if self.use_call_array_temps
                                            && !self.call_array_tmp_names.is_empty()
                                        {
                                            if let Some(tmp_name) =
                                                self.call_array_tmp_names.get(&call_key).cloned()
                                            {
                                                // W560: slice the pre-declared temporary
                                                // directly; parentheses are unnecessary and
                                                // some simulators reject them around a part-
                                                // select of a temporary identifier.
                                                (tmp_name, false)
                                            } else {
                                                (call_key, true)
                                            }
                                        } else {
                                            (call_key, true)
                                        };
                                    let slice = if needs_parens {
                                        format!("({})[{} +: {}]", base_expr, off, fw)
                                    } else {
                                        format!("{}[{} +: {}]", base_expr, off, fw)
                                    };
                                    if signed && !self.in_lvalue {
                                        self.write(&format!("$signed({})", slice));
                                    } else {
                                        self.write(&slice);
                                    }
                                    return;
                                }
                            }
                        }
                    }

                    // W659: FLATTEN FIRST, ESCAPE LAST.  An escaped Verilog
                    // identifier is `\name<space>` and the trailing space is
                    // part of the token -- so escaping a PREFIX and then
                    // concatenating a suffix puts that space in the middle of
                    // the name.  A field access on a parameter called `cross`
                    // (a SystemVerilog keyword) emitted
                    //     \cross _data_width
                    // which iverilog reads as the identifier `\cross` followed
                    // by a stray `_data_width`: "Malformed statement".
                    //
                    // The flattened name is what actually appears in the
                    // netlist, so it is the only string whose keyword-ness
                    // matters -- and `cross_data_width` is not a keyword, so
                    // the correct output carries no escape at all.
                    //
                    // Measured before the fix: 87 broken escapes across 13 of
                    // 617 specs, `systolic_ternary.t27` among them.
                    // #2325: `outer.arr[i].f1.f2...` -- fields of an element of a
                    // struct's ARRAY field -- resolved the base to nothing and
                    // flattened to `_f2`, a name with an empty base that can never
                    // bind (memory.v `_kind`, hir.v `_name`).
                    //
                    // The chain must be resolved WHOLE. A first version handled
                    // exactly one trailing field and emitted `cat[...]_luts` for a
                    // two-field tail: a part-select with an identifier glued to it,
                    // which is the #2240 defect in a new place. yosys caught it as a
                    // syntax error in stdlib.v within one smoke run.
                    {
                        let mut tail: Vec<String> = vec![node.name.clone()];
                        let mut cur = child;
                        while cur.kind == NodeKind::ExprFieldAccess && !cur.children.is_empty() {
                            tail.push(cur.name.clone());
                            cur = &cur.children[0];
                        }
                        tail.reverse();
                        if cur.kind == NodeKind::ExprIndex
                            && cur.children.len() >= 2
                            && cur.children[0].kind == NodeKind::ExprFieldAccess
                            && cur.children[0]
                                .children
                                .first()
                                .map(|b| b.kind == NodeKind::ExprIdentifier)
                                .unwrap_or(false)
                        {
                            let outer = cur.children[0].children[0].name.clone();
                            let arr_field = cur.children[0].name.clone();
                            if let Some(outer_ty) = self
                                .local_types
                                .get(&outer)
                                .or_else(|| self.param_types.get(&outer))
                                .or_else(|| self.module_types.get(&outer))
                                .cloned()
                            {
                                let outer_base = Self::base_type_name(&outer_ty);
                                let arr_ty = self
                                    .struct_decls
                                    .get(&outer_base)
                                    .and_then(|fs| {
                                        fs.iter()
                                            .find(|(n, _)| n == &arr_field)
                                            .map(|(_, t)| t.clone())
                                    })
                                    .unwrap_or_default();
                                if let (Some((arr_off, _)), Some((_, elem_ty))) = (
                                    self.struct_field_offset(&outer_base, &arr_field),
                                    Self::parse_array_type(&arr_ty),
                                ) {
                                    let elem_w = self.field_type_width(&elem_ty, 0);
                                    let mut ty = Self::base_type_name(&elem_ty);
                                    let mut off = 0u32;
                                    let mut w = 0u32;
                                    let mut ok = elem_w > 0;
                                    for f in &tail {
                                        match self.struct_field_offset(&ty, f) {
                                            Some((o, fw)) => {
                                                off += o;
                                                w = fw;
                                                ty = self
                                                    .struct_decls
                                                    .get(&ty)
                                                    .and_then(|fs| {
                                                        fs.iter()
                                                            .find(|(n, _)| n == f)
                                                            .map(|(_, t)| {
                                                                Self::base_type_name(t)
                                                            })
                                                    })
                                                    .unwrap_or_default();
                                            }
                                            None => {
                                                ok = false;
                                                break;
                                            }
                                        }
                                    }
                                    if ok && w > 0 {
                                        let mut idx = String::new();
                                        self.collect_expr_text(&cur.children[1], &mut idx);
                                        let base_id = Self::verilog_safe_identifier(&outer);
                                        self.write(&format!(
                                            "{}[({} + (({}) * {}) + {}) +: {}]",
                                            base_id, arr_off, idx, elem_w, off, w
                                        ));
                                        return;
                                    }
                                }
                            }
                        }
                    }
                    if child.kind == NodeKind::ExprIndex && !child.children.is_empty() {
                        let base_name = match child.children[0].kind {
                            NodeKind::ExprIdentifier => {
                                // Escape AFTER flattening, not before: escaping the base first produced
                                // `\cross _data_width` -- the space that terminates an escaped identifier
                                // split the flattened name in two. clock_domain.v:221.
                                child.children[0].name.clone()
                            }
                            _ => String::new(),
                        };
                        let flat_name = format!("{}_{}", base_name, node.name);
                        self.write(&Self::verilog_safe_identifier(&flat_name));
                    } else if child.kind == NodeKind::ExprIdentifier {
                        let flat_name = format!("{}_{}", child.name, node.name);
                        self.write(&Self::verilog_safe_identifier(&flat_name));
                        // (escape applied to the flattened name; see comment above)
                    } else {
                        self.gen_verilog_expr(child);
                        self.write("_");
                        self.write(&node.name);
                    }
                } else {
                    self.write(&Self::verilog_safe_identifier(&node.name));
                }
            }
            NodeKind::ExprIndex => {
                if node.children.len() >= 2 {
                    // W532: packed scalar-struct field-with-index access
                    // (e.g. p.data[k] or grid[i][j].data[k]).
                    if self.try_emit_struct_array_field_element_access(node) {
                        return;
                    }
                    // W527: packed array-of-struct element access (e.g. m[i][j]).
                    if self.try_emit_struct_array_access(node, None) {
                        return;
                    }
                    // W531: packed primitive array element access (e.g. temps[i]).
                    if self.try_emit_primitive_array_access(node) {
                        return;
                    }
                    let base = &node.children[0];
                    let idx = &node.children[1];
                    // W383: function-local arrays are emitted as per-element regs
                    // (tmp_0, tmp_1, ...). If the index is a numeric literal, rewrite
                    // the access to the flattened reg name so it synthesizes inside a
                    // Verilog function. Restored from Wave Loop 458.
                    if base.kind == NodeKind::ExprIdentifier {
                        let safe_base = Self::verilog_safe_identifier(&base.name);
                        if self.local_arrays.contains(&safe_base) {
                            if let Ok(idx_val) = idx.value.parse::<usize>() {
                                let flat_name = format!("{}_{}", base.name, idx_val);
                                self.write(&Self::verilog_safe_identifier(&flat_name));
                                return;
                            }
                        }
                    }
                    self.gen_verilog_expr(base);
                    self.write("[");
                    self.gen_verilog_expr(idx);
                    self.write("]");
                }
            }
            NodeKind::ExprArrayLiteral => {
                // W544/W555/W564: fixed-size scalar array literals in expression
                // context (e.g. function return values and assert_eq expected
                // values) lower to a packed concatenation when the element type is
                // a primitive scalar or a lowerable packed scalar struct.
                // Multi-dimensional literals are handled by splitting extra_size
                // on "][".
                let elem = node.extra_type.trim();
                let dims: Vec<usize> = node.extra_size.split("][")
                    .filter_map(|s| s.parse().ok())
                    .collect();
                let dims_count = node.extra_size.split("][").count();
                if !dims.is_empty()
                    && dims.len() == dims_count
                    && (Self::is_primitive_scalar_type(elem)
                        || self.is_lowerable_scalar_struct_type(elem))
                {
                    let ty = format!("[{}]{}", node.extra_size, elem);
                    self.emit_packed_array_literal_concat(node, &ty);
                } else {
                    self.write(&format!(
                        "0 /* TODO: array literal [{}]{} not yet lowered to Verilog */",
                        node.extra_size, node.extra_type
                    ));
                }
            }
            NodeKind::ExprTuple => {
                // Tuple literal -> packed concatenation with element 0 in the
                // LSB: `(e0, e1)` -> `{e1, e0}`. Matches the packed_width sum and
                // the destructuring slice order. Each element is WIDTH-CAST to
                // its declared type: a bare literal (`return (1, true)`) is
                // unsized in Verilog and iverilog rejects it in a concatenation
                // ("operand has indefinite width", t27#1948).
                let elem_types: Option<Vec<String>> = {
                    let t = self.current_fn_return_type.trim();
                    if t.starts_with('(') && t.ends_with(')') && t.contains(',') {
                        Some(
                            t[1..t.len() - 1]
                                .split(',')
                                .map(|e| e.trim().to_string())
                                .collect(),
                        )
                    } else {
                        None
                    }
                };
                self.write("{");
                let last = node.children.len().saturating_sub(1);
                for (i, child) in node.children.iter().enumerate().rev() {
                    if i != last {
                        self.write(", ");
                    }
                    // LHS `_` discard: reference the throwaway reg declared for
                    // this (line, index) position (t27#1948).
                    if self.in_lvalue
                        && child.kind == NodeKind::ExprIdentifier
                        && child.name == "_"
                    {
                        self.write(&format!("__t27_disc_{}_{}", node.line, i));
                        continue;
                    }
                    let cast = elem_types
                        .as_ref()
                        .filter(|ts| ts.len() == node.children.len())
                        .map(|ts| {
                            let ty = ts[i].trim();
                            (self.packed_width(ty).max(1), self.packed_signed(ty))
                        });
                    if let Some((w, signed)) = cast {
                        let v = self.emit_packed_scalar_value(child, w, signed);
                        self.write(&v);
                    } else {
                        self.gen_verilog_expr(child);
                    }
                }
                self.write("}");
            }
            NodeKind::ExprStructLit => {
                // W527/W532: scalar struct literals lower to a concatenation of
                // their field values in reverse declaration order (last field
                // becomes MSB), matching the packed-vector AoS layout used for
                // arrays. Fixed-size scalar-array fields are rendered as nested
                // concatenations of their elements.
                if let Some(fields) = self.struct_decls.get(&node.name) {
                    let all_scalar = !fields.is_empty()
                        && fields.iter().all(|(_, ft)| {
                            let trimmed = ft.trim();
                            let base = if let Some(close) = trimmed.find(']') {
                                trimmed[close + 1..].trim()
                            } else {
                                trimmed
                            };
                            Self::is_primitive_scalar_type(base)
                        });
                    if all_scalar {
                        let mut parts = Vec::new();
                        for (fname, ftype) in fields.iter().rev() {
                            let child = node.children.iter().find(|c| {
                                c.kind == NodeKind::ExprFieldAccess
                                    && c.name == *fname
                                    && !c.children.is_empty()
                            });
                            if let Some(c) = child {
                                let val = &c.children[0];
                                parts.push(
                                    self.emit_packed_struct_field_value(val, ftype),
                                );
                            } else {
                                let fwidth = Self::scalar_field_width(ftype);
                                parts.push(format!("{}'d0", fwidth));
                            }
                        }
                        self.write(&format!("{{{}}}", parts.join(", ")));
                        return;
                    }
                }
                // Fallback for non-scalar structs.
                self.write(&format!("0 /* {} {{...}} */", node.name));
            }
            NodeKind::ExprSwitch => {
                // Emit as nested ternary: (expr == val1) ? res1 : (expr == val2) ? res2 : default
                let cases = &node.children[1..];
                if cases.is_empty() {
                    self.write("0 /* empty switch */");
                } else {
                    let last_idx = cases.len() - 1;
                    for (i, case) in cases.iter().enumerate() {
                        if case.kind == NodeKind::ConstDecl {
                            let is_else = case.name.is_empty() || case.name == "else";
                            let is_last = i == last_idx;

                            if is_else {
                                if !case.children.is_empty() {
                                    self.gen_verilog_expr(&case.children[0]);
                                } else {
                                    self.write("0");
                                }
                            } else {
                                self.write("(");
                                self.gen_verilog_expr(&node.children[0]);
                                self.write(" == ");
                                let is_numeric =
                                    case.name.starts_with(|c: char| c.is_ascii_digit())
                                        || (case.name.starts_with('-') && case.name.len() > 1);
                                if is_numeric {
                                    self.write(&case.name);
                                } else {
                                    self.write(&case.name);
                                }
                                self.write(") ? (");
                                if !case.children.is_empty() {
                                    self.gen_verilog_expr(&case.children[0]);
                                } else {
                                    self.write("0");
                                }
                                self.write(")");

                                if !is_last {
                                    self.write(" : ");
                                } else {
                                    self.write(" : 0");
                                }
                            }
                        }
                    }
                }
            }
            NodeKind::ExprIf => {
                // Ternary operator
                self.write("(");
                if !node.children.is_empty() {
                    self.gen_verilog_expr(&node.children[0]);
                }
                self.write(") ? (");
                if node.children.len() > 1 {
                    self.gen_verilog_expr(&node.children[1]);
                }
                self.write(") : (");
                if node.children.len() > 2 {
                    self.gen_verilog_expr(&node.children[2]);
                } else {
                    self.write("0");
                }
                self.write(")");
            }
            NodeKind::ExprCast => {
                // Width-correct cast lowering. `extra_type` holds the target type
                // (possibly with a trailing `[N]` array suffix). We derive the
                // target bit width and signedness and emit a Verilog form that is
                // valid regardless of the operand's source width:
                //   * signed target -> `$signed(op)` so the value sign-extends
                //     when it feeds a wider expression context;
                //   * unsigned scalar target of width W < 64 -> `(op & {W{1'b1}})`
                //     which truncates a wider operand to exactly W bits.  When the
                //     operand is signed and narrower than W, emit an explicit
                //     W-bit concatenation `({(W-N){($signed(op) < 0)}}, op)` that
                //     sign-extends without relying on Icarus' mixed signed/unsigned
                //     expression-context semantics;
                //   * 64-bit / array / unknown -> emit the operand verbatim.
                if node.children.is_empty() {
                    return;
                }
                let base_ty = node
                    .extra_type
                    .split('[')
                    .next()
                    .unwrap_or("")
                    .to_string();
                let signed = Self::type_is_signed(&base_ty);
                let width = Self::type_to_width(&base_ty) as usize;
                let is_array = node.extra_type.contains('[');
                // Infer the operand's scalar width/signedness so we can decide
                // whether to emit a mask, sign-extend, or skip the mask for a
                // widening unsigned cast.
                let operand = &node.children[0];
                let operand_ws = self.expr_width_signed(operand);
                let operand_signed = operand_ws.map(|(_, s)| s).unwrap_or(false);
                let operand_width = operand_ws.map(|(w, _)| w as usize);
                let is_widening_unsigned =
                    operand_width.map(|ow| ow <= width).unwrap_or(false) && !operand_signed;
                let needs_sign_ext =
                    operand_signed && operand_width.map(|ow| ow < width).unwrap_or(false);
                if signed {
                    self.write("$signed(");
                    self.gen_verilog_expr(operand);
                    self.write(")");
                } else if !is_array && width >= 1 && width < 64 && !is_widening_unsigned {
                    if needs_sign_ext {
                        let ext = width - operand_width.unwrap();
                        // Explicit sign-extension: replicate the sign bit (computed
                        // via comparison so it works for any operand expression)
                        // and concatenate with the original operand.
                        self.write("({{");
                        self.write(&ext.to_string());
                        self.write("{($signed(");
                        self.gen_verilog_expr(operand);
                        self.write(") < 0)}}, ");
                        self.gen_verilog_expr(operand);
                        self.write("})");
                    } else {
                        self.write("(");
                        self.gen_verilog_expr(operand);
                        self.write(&format!(" & {{{}{{1'b1}}}})", width));
                    }
                } else {
                    self.gen_verilog_expr(operand);
                }
            }
            _ => {
                self.write(&format!("/* unsupported expr: {:?} */", node.kind));
            }
        }
    }
}
