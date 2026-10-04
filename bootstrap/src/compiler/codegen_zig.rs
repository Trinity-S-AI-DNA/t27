use super::*;

// ============================================================================
// Code Generator
// ============================================================================

pub struct Codegen {
    pub(crate) output: String,
    pub(crate) indent: u32,
    /// Locals reassigned somewhere in the current fn/test/bench body: Zig needs
    /// them declared `var`, and it ERRORS both on a mutated `const` and on a
    /// never-mutated `var` -- so the choice must be inferred, exactly like the
    /// Rust backend's collect_mutable_names.
    pub(crate) mut_names: std::collections::HashSet<String>,
    /// Names that already received `_ = &name;`. Zig treats that as a USE, so a
    /// later bare `_ = name;` is a "pointless discard of local variable" and the
    /// file stops compiling. W730 measured 9 of 130 generating specs hitting it.
    pub(crate) discarded_by_ref: std::collections::HashSet<String>,
    /// Names the enclosing Zig CONTAINER declares. A Zig parameter may not
    /// shadow one; t27 permits it (W734: fanout, clock_cfg, slack, diff_text
    /// each name a parameter after a FUNCTION in the same module).
    pub(crate) module_decl_names: std::collections::HashSet<String>,
    /// Parameter renames in force for the function being emitted. The `_arg`
    /// re-binding used for MUTABLE parameters cannot serve the shadow case --
    /// `var fanout = fanout_arg;` recreates the very collision it was meant to
    /// remove ("local variable shadows declaration"). So a shadowing parameter
    /// is renamed all the way through: signature AND every body reference.
    pub(crate) param_renames: std::collections::HashMap<String, String>,
    /// Functions the spec declares itself. Bare `abs(`/`sqrt(`/... are mapped
    /// to Zig builtins ONLY when absent from this set, so a spec that defines
    /// its own `fn max(...)` still calls its own.
    pub(crate) declared_fns: std::collections::HashSet<String>,
    /// How many times each test name has already been emitted. Zig requires
    /// test names to be unique within a file and rejects the whole file
    /// otherwise; four IGLA RACE specs accumulated colliding names across
    /// waves (`cordic_fixed_sin_zero_angle` appears seven times). Suffixing
    /// repeats keeps every test runnable instead of losing the file.
    pub(crate) test_name_counts: std::collections::HashMap<String, u32>,
    /// Declared parameter types, by function name. An anonymous list `.{ … }`
    /// coerces to `[N]T` but NOT to `[]T`, so an array-literal argument passed
    /// where the callee declares a slice needs `&[_]T{ … }` -- and the element
    /// type is only knowable from the callee's signature.
    pub(crate) declared_fn_params: std::collections::HashMap<String, Vec<String>>,
    /// Declared return type by function name, so a positional destructure of a
    /// NAMED-tuple return can be lowered to field accesses (W596).
    pub(crate) declared_fn_returns: std::collections::HashMap<String, String>,
    /// Locals bound to an array literal and later passed where a callee
    /// declares a SLICE, mapped to the element type the callee requires. Such a
    /// local must be a real `[_]T{ … }` array and be passed by reference; an
    /// anonymous `.{ … }` cannot coerce to `[]T`.
    pub(crate) slice_locals: std::collections::HashMap<String, String>,
    /// Locals bound to the undefined scaffold helpers `default_input()` /
    /// `valid_input()`, mapped to the Zig type their consumer declares.
    pub(crate) scaffold_locals: std::collections::HashMap<String, String>,
    /// W625: UNTYPED locals whose initializer is `.len`-tainted, so the binding
    /// is `usize` in Zig. Found by forcing analysis of the 14% of generated
    /// bodies nothing referenced (T21): `estimate_10k_size` in `coder/dataset`
    /// carries a length through FOUR untyped `const`s before returning it under
    /// `-> u32`, and W624's expression-local taint could not see it. A local
    /// with a DECLARED type never enters this set -- the W624 `let` rule
    /// already casts at the binding, so the name really is that type. See T23.
    pub(crate) len_locals: std::collections::HashSet<String>,
    /// Enum types the spec declares. Used to lower `<`/`>` on enum variants to
    /// a tag comparison -- Zig has no ordering on enums.
    pub(crate) declared_enums: std::collections::HashSet<String>,
    /// W609: `(struct, field) -> declared type`. The Zig backend collected
    /// struct field NAMES (for `string_names` / `float_names` / `signed_names`)
    /// but never their types, so a slice-typed field receiving an array literal
    /// got `.{ a, b }` -- which Zig rejects with "type '[]T' does not support
    /// array initialization syntax". 589 sites across 20 specs.
    pub(crate) struct_field_types: std::collections::HashMap<(String, String), String>,
    /// Field and parameter names the spec declares with a string type. Zig has
    /// no `==` for slices, and the literal-operand test cannot see
    /// `a.name == b.name`, where BOTH sides are `[]const u8` expressions.
    pub(crate) string_names: std::collections::HashSet<String>,
    /// Field and parameter names the spec declares with a float type, so a cast
    /// can pick `@floatCast` over `@floatFromInt` (W592).
    pub(crate) float_names: std::collections::HashSet<String>,
    /// Names the spec declares with a SIGNED integer type. Zig refuses `/` on
    /// signed integers -- the rounding mode must be explicit -- so a division
    /// with a known-signed operand is emitted as `@divTrunc` (W593).
    pub(crate) signed_names: std::collections::HashSet<String>,
    /// Declared return type of the function currently being emitted, so a
    /// returned array literal can be given the element type the signature
    /// requires (W593).
    pub(crate) current_return_type: String,
    /// W566: param/typed-local name -> t27 type, scoped to the current fn body.
    /// Lets ExprCast tell a narrowing integer cast (needs `@truncate`) from a
    /// widening one (needs `@intCast`) without a full type checker.
    pub(crate) zig_var_types: std::collections::HashMap<String, String>,
    /// The declared integer type of the declaration whose initializer is being
    /// emitted right now, if it has one.
    ///
    /// A shift with a runtime amount needs its LHS pinned to a width, because
    /// `comptime_int << runtime` is not a thing in Zig. With no other
    /// information the width was inferred from the literal's MAGNITUDE, so `1`
    /// became `u32` -- and `var half: i32 = @as(u32, 1) << @intCast(d);` is a
    /// u32 expression initialising an i32, which Zig rejects.
    ///
    /// Measured: 58 emitted sites carry `@as(u32, 1) <<`, and 33 of them are a
    /// declaration that states its type. The type was in hand two lines above
    /// the expression that had to guess it.
    pub(crate) zig_decl_int_ty: Option<String>,
}

impl Codegen {
    pub fn new() -> Self {
        Self {
            output: String::new(),
            indent: 0,
            mut_names: std::collections::HashSet::new(),
            discarded_by_ref: std::collections::HashSet::new(),
            module_decl_names: std::collections::HashSet::new(),
            param_renames: std::collections::HashMap::new(),
            declared_fns: std::collections::HashSet::new(),
            test_name_counts: std::collections::HashMap::new(),
            declared_fn_params: std::collections::HashMap::new(),
            declared_fn_returns: std::collections::HashMap::new(),
            slice_locals: std::collections::HashMap::new(),
            scaffold_locals: std::collections::HashMap::new(),
            len_locals: std::collections::HashSet::new(),
            declared_enums: std::collections::HashSet::new(),
            struct_field_types: std::collections::HashMap::new(),
            string_names: std::collections::HashSet::new(),
            float_names: std::collections::HashSet::new(),
            signed_names: std::collections::HashSet::new(),
            current_return_type: String::new(),
            zig_var_types: std::collections::HashMap::new(),
            zig_decl_int_ty: None,
        }
    }

    /// W566: bit-width of a t27 UNSIGNED integer type, or None otherwise.
    /// Restricted to unsigned because Zig's `@truncate` only lowers a narrowing
    /// cast cleanly when both sides are unsigned; signed narrowing stays on the
    /// checked `@intCast` path (its previous, working behaviour).
    pub(crate) fn zig_uint_bits(ty: &str) -> Option<u32> {
        match ty.trim() {
            "u8" => Some(8),
            "u16" => Some(16),
            "u32" => Some(32),
            "u64" | "usize" => Some(64),
            _ => None,
        }
    }

    /// W566: best-effort bit-width of an expression that is provably an UNSIGNED
    /// integer, using the param/typed-local map. Returns None when the type is
    /// signed or unknown, so the cast emission falls back to `@intCast`.
    pub(crate) fn zig_expr_uint_bits(&self, node: &Node) -> Option<u32> {
        match node.kind {
            NodeKind::ExprIdentifier => {
                let ty = self.zig_var_types.get(&node.name)?;
                Self::zig_uint_bits(ty)
            }
            NodeKind::ExprCast => {
                let target = node.extra_type.split('[').next().unwrap_or("").trim();
                Self::zig_uint_bits(target)
            }
            NodeKind::ExprLiteral => {
                let ty = node.extra_type.as_str();
                if ty.is_empty() {
                    None
                } else {
                    Self::zig_uint_bits(ty)
                }
            }
            NodeKind::ExprBinary => {
                // Shifts keep the left operand's width; other binary ops take the
                // wider of the two. Both operands must be provably unsigned.
                let op = node.extra_op.as_str();
                let l = node.children.first().and_then(|c| self.zig_expr_uint_bits(c));
                if matches!(op, "<<" | ">>") {
                    return l;
                }
                let r = node.children.get(1).and_then(|c| self.zig_expr_uint_bits(c));
                match (l, r) {
                    (Some(a), Some(b)) => Some(a.max(b)),
                    _ => None,
                }
            }
            _ => None,
        }
    }

    /// Find locals bound to an array literal that are later passed where a
    /// callee declares a slice, and record the element type the callee needs.
    ///
    /// `given inputs = [0, 0, 0, 0]` followed by `adder_tree(inputs)` emitted
    /// `const inputs = .{ 0, 0, 0, 0 };` and then
    /// "expected type '[]i32', found 'struct { comptime T = 0, ... }'". The
    /// element type is not in the literal -- only the callee's signature has
    /// it.
    /// W585: `default_input()` / `valid_input()` -- the template scaffold.
    ///
    /// 571 generated tests are shaped
    ///
    /// ```text
    /// test f_basic_case
    ///     given input = default_input()
    ///     when result = f(input)
    ///     then result != undefined
    /// ```
    ///
    /// and neither helper is defined anywhere. It has been the largest single
    /// blocker in three measurement systems at once -- 47 of 216 Zig compile
    /// failures, 75 of 296 C header failures, 29 of 32 `check-calls` findings
    /// -- since W561.
    ///
    /// The helper is not derivable from its own call: `default_input()` takes
    /// no arguments and returns whatever the NEXT line needs. But the next line
    /// is `f(input)`, and `f`'s parameter type is declared. So the binding's
    /// type is recoverable from the use, and the value the tests want is "a
    /// default one" -- `std.mem.zeroes(T)` exactly.
    ///
    /// Only bindings whose consumer is known are resolved; anything else is
    /// left alone and still fails loudly.
    pub(crate) fn collect_scaffold_locals(&mut self, stmts: &[Node]) {
        let mut scaffold: std::collections::HashSet<String> = std::collections::HashSet::new();
        Self::collect_scaffold_names(stmts, &mut scaffold);
        if scaffold.is_empty() {
            return;
        }
        let params = self.declared_fn_params.clone();
        let mut found: Vec<(String, String)> = Vec::new();
        Self::visit_calls(stmts, &mut |call: &Node| {
            let sig = match params.get(&call.name) {
                Some(s) => s,
                None => return,
            };
            for (i, arg) in call.children.iter().enumerate() {
                if arg.kind != NodeKind::ExprIdentifier || !scaffold.contains(&arg.name) {
                    continue;
                }
                if let Some(ty) = sig.get(i) {
                    let zig = Self::t27_array_type_to_zig(ty);
                    if !zig.is_empty() {
                        found.push((arg.name.clone(), zig));
                    }
                }
            }
        });
        for (name, ty) in found {
            self.scaffold_locals.insert(name, ty);
        }
    }

    pub(crate) fn collect_scaffold_names(stmts: &[Node], out: &mut std::collections::HashSet<String>) {
        for stmt in stmts {
            if matches!(stmt.kind, NodeKind::StmtLocal | NodeKind::StmtAssign)
                && !stmt.name.is_empty()
            {
                if let Some(init) = stmt.children.first() {
                    if init.kind == NodeKind::ExprCall
                        && init.children.is_empty()
                        && matches!(init.name.as_str(), "default_input" | "valid_input")
                    {
                        out.insert(stmt.name.clone());
                    }
                }
            }
            Self::collect_scaffold_names(&stmt.children, out);
        }
    }

    pub(crate) fn collect_slice_locals(&mut self, stmts: &[Node]) {
        let mut array_locals: std::collections::HashSet<String> = std::collections::HashSet::new();
        Self::collect_array_locals(stmts, &mut array_locals);
        if array_locals.is_empty() {
            return;
        }
        let params = self.declared_fn_params.clone();
        let mut found: Vec<(String, String)> = Vec::new();
        Self::visit_calls(stmts, &mut |call: &Node| {
            let sig = match params.get(&call.name) {
                Some(s) => s,
                None => return,
            };
            for (i, arg) in call.children.iter().enumerate() {
                if arg.kind != NodeKind::ExprIdentifier || !array_locals.contains(&arg.name) {
                    continue;
                }
                if let Some(ty) = sig.get(i) {
                    let zig = Self::t27_array_type_to_zig(ty);
                    if let Some(elem) = Self::slice_element_type(&zig) {
                        found.push((arg.name.clone(), elem));
                    }
                }
            }
        });
        for (name, elem) in found {
            self.slice_locals.insert(name, elem);
        }
    }

    pub(crate) fn collect_array_locals(stmts: &[Node], out: &mut std::collections::HashSet<String>) {
        for stmt in stmts {
            if matches!(stmt.kind, NodeKind::StmtLocal | NodeKind::StmtAssign)
                && !stmt.name.is_empty()
                && stmt
                    .children
                    .first()
                    .map(|c| c.kind == NodeKind::ExprArrayLiteral)
                    .unwrap_or(false)
            {
                out.insert(stmt.name.clone());
            }
            Self::collect_array_locals(&stmt.children, out);
        }
    }

    pub(crate) fn visit_calls(nodes: &[Node], f: &mut impl FnMut(&Node)) {
        for n in nodes {
            if n.kind == NodeKind::ExprCall {
                f(n);
            }
            Self::visit_calls(&n.children, f);
        }
    }

    /// Emit an array literal's elements as `{ e0, e1 }` -- the braces that
    /// follow an explicit `[_]T` prefix, where `.{ … }` cannot be used.
    pub(crate) fn gen_array_literal_braces(&mut self, node: &Node) {
        self.write("{ ");
        if !node.children.is_empty() {
            for (i, elem) in node.children.iter().enumerate() {
                if i > 0 {
                    self.write(", ");
                }
                self.gen_expr(elem);
            }
        } else {
            let txt = node.extra_size.trim();
            let mut depth = 0i32;
            let mut cur = String::new();
            let mut parts: Vec<String> = Vec::new();
            for ch in txt.chars() {
                match ch {
                    '(' | '[' | '{' => { depth += 1; cur.push(ch); }
                    ')' | ']' | '}' => { depth -= 1; cur.push(ch); }
                    ',' if depth == 0 => { parts.push(cur.trim().to_string()); cur.clear(); }
                    _ => cur.push(ch),
                }
            }
            if !cur.trim().is_empty() {
                parts.push(cur.trim().to_string());
            }
            self.write(&parts.join(", "));
        }
        self.write(" }");
    }

    /// Locals a block declares with one of the given explicit types.
    pub(crate) fn collect_typed_locals(stmts: &[Node], types: &[&str]) -> Vec<String> {
        let mut out = Vec::new();
        for stmt in stmts {
            if stmt.kind == NodeKind::StmtLocal
                && !stmt.name.is_empty()
                && types.contains(&stmt.extra_type.trim())
            {
                out.push(stmt.name.clone());
            }
            out.extend(Self::collect_typed_locals(&stmt.children, types));
        }
        out
    }

    /// #5162: locals a block declares as strings (see `declares_string`).
    pub(crate) fn collect_string_locals(stmts: &[Node]) -> Vec<String> {
        let mut out = Vec::new();
        for stmt in stmts {
            if stmt.kind == NodeKind::StmtLocal
                && !stmt.name.is_empty()
                && Self::declares_string(&stmt.extra_type, stmt.children.first())
            {
                out.push(stmt.name.clone());
            }
            out.extend(Self::collect_string_locals(&stmt.children));
        }
        out
    }

    /// Locals a block declares with an explicit float type.
    pub(crate) fn collect_float_locals(stmts: &[Node]) -> Vec<String> {
        let mut out = Vec::new();
        for stmt in stmts {
            if stmt.kind == NodeKind::StmtLocal
                && !stmt.name.is_empty()
                && matches!(
                    stmt.extra_type.trim(),
                    "f16" | "f32" | "f64" | "float" | "double"
                )
            {
                out.push(stmt.name.clone());
            }
            out.extend(Self::collect_float_locals(&stmt.children));
        }
        out
    }

    /// The slice element types a return type requires, one per tuple position
    /// (`None` where that position is not a slice). Returns `None` when the
    /// return type is not a slice or a tuple.
    pub(crate) fn return_slice_elements(ret: &str) -> Option<Vec<Option<String>>> {
        let t = ret.trim();
        if t.starts_with('(') && t.ends_with(')') && t.contains(',') {
            let inner = &t[1..t.len() - 1];
            let elems: Vec<Option<String>> = inner
                .split(',')
                .map(|e| Self::slice_element_type(&Self::t27_array_type_to_zig(e.trim())))
                .collect();
            return if elems.iter().any(|e| e.is_some()) {
                Some(elems)
            } else {
                None
            };
        }
        Self::slice_element_type(&Self::t27_array_type_to_zig(t)).map(|e| vec![Some(e)])
    }

    /// `[]T` / `[]const T` -> `T`, for an argument that must be a real slice.
    pub(crate) fn slice_element_type(ty: &str) -> Option<String> {
        let t = ty.trim();
        let rest = t.strip_prefix("[]")?;
        let rest = rest.trim();
        let rest = rest.strip_prefix("const ").unwrap_or(rest).trim();
        // W607: a STRING element is itself a slice, so `[][]const u8` has
        // element type `[]const u8` -- which contains `[` and was rejected by
        // the nested-array guard below. That made every array-of-strings skip
        // the `@constCast(&[_]T{...})` lowering that array-of-numbers gets.
        if rest == "[]const u8" || rest == "[]u8" {
            return Some(rest.to_string());
        }
        if rest.is_empty() || rest.contains('[') || rest.contains('(') {
            return None;
        }
        Some(rest.to_string())
    }

    /// The trailing segment of an identifier / field-access path, i.e. the
    /// field actually being read: `a.b.name` -> `name`.
    pub(crate) fn trailing_name(node: &Node) -> Option<String> {
        match node.kind {
            NodeKind::ExprIdentifier => node
                .name
                .rsplit(['.', ':'])
                .next()
                .filter(|s| !s.is_empty())
                .map(|s| s.to_string()),
            NodeKind::ExprFieldAccess => Some(node.name.clone()).filter(|s| !s.is_empty()),
            _ => None,
        }
    }

    /// Whether an expression is definitely floating-point: a literal with a
    /// decimal point, or a name the spec declared `f32`/`f64`. Used to pick the
    /// right Zig cast builtin; anything undecidable is treated as integer,
    /// which is what the corpus overwhelmingly casts FROM.
    pub(crate) fn is_float_expr(&self, node: &Node) -> bool {
        match node.kind {
            NodeKind::ExprLiteral => {
                node.extra_kind != "string" && node.value.contains('.')
            }
            NodeKind::ExprIdentifier | NodeKind::ExprFieldAccess => {
                Self::trailing_name(node)
                    .map(|n| self.float_names.contains(&n))
                    .unwrap_or(false)
            }
            NodeKind::ExprBinary => node
                .children
                .iter()
                .any(|c| self.is_float_expr(c)),
            _ => false,
        }
    }

    /// Whether an expression is definitely a signed integer: a name the spec
    /// declared `i8`..`isize`, or a cast to one. Undecidable cases are treated
    /// as not-signed, which leaves `/` untouched.
    pub(crate) fn is_signed_int_expr(&self, node: &Node) -> bool {
        match node.kind {
            NodeKind::ExprIdentifier | NodeKind::ExprFieldAccess => {
                Self::trailing_name(node)
                    .map(|n| self.signed_names.contains(&n))
                    .unwrap_or(false)
            }
            NodeKind::ExprCast => matches!(
                node.extra_type.trim(),
                "i8" | "i16" | "i32" | "i64" | "isize"
            ),
            NodeKind::ExprBinary => node
                .children
                .iter()
                .any(|c| self.is_signed_int_expr(c)),
            _ => false,
        }
    }

    pub(crate) fn is_string_typed(&self, node: &Node) -> bool {
        // #5162: a call to a function this spec declares `-> str` yields a
        // string too -- `mail_ball("us") == BALL_OURS`. Read off the
        // signature, not inferred.
        if node.kind == NodeKind::ExprCall {
            return self
                .declared_fn_returns
                .get(&node.name)
                .map(|ret| Self::t27_array_type_to_zig(ret) == "[]const u8")
                .unwrap_or(false);
        }
        Self::trailing_name(node)
            .map(|n| self.string_names.contains(&n))
            .unwrap_or(false)
    }

    /// #5162: whether a declaration (`const`, `let`) makes its name a string:
    /// declared `: str` (anything mapping to `[]const u8`), or untyped and
    /// initialised by a string literal. Decided from the declaration alone.
    pub(crate) fn declares_string(declared_type: &str, init: Option<&Node>) -> bool {
        if !declared_type.trim().is_empty() {
            return Self::t27_array_type_to_zig(declared_type) == "[]const u8";
        }
        init.map(|n| n.kind == NodeKind::ExprLiteral && n.extra_kind == "string")
            .unwrap_or(false)
    }

    /// True for `Enum::Variant` / `Enum.Variant` where `Enum` is declared in
    /// this spec, and for a bare `.Variant` enum-value node.
    pub(crate) fn is_enum_variant(&self, node: &Node) -> bool {
        if node.kind == NodeKind::ExprEnumValue {
            return true;
        }
        // `Enum.Variant` also parses as a field access on the type name.
        if node.kind == NodeKind::ExprFieldAccess {
            return node
                .children
                .first()
                .map(|base| self.is_enum_type_name(base))
                .unwrap_or(false);
        }
        if node.kind != NodeKind::ExprIdentifier {
            return false;
        }
        let root = node.name.split("::").next().unwrap_or("");
        let root = root.split('.').next().unwrap_or("");
        !root.is_empty() && self.declared_enums.contains(root)
    }

    pub(crate) fn is_enum_type_name(&self, node: &Node) -> bool {
        node.kind == NodeKind::ExprIdentifier && self.declared_enums.contains(&node.name)
    }

    /// What the unlowered statement WAS, for the notice that replaces it.
    ///
    /// A notice that says only "not lowered" sends the reader back to the spec
    /// to find out what. The child's kind is what the parser actually kept, and
    /// a childless node is the bench-prose case, which has no child to name.
    pub(crate) fn stmt_expr_label(node: &Node) -> String {
        match node.children.first() {
            None => "empty statement".to_string(),
            Some(c) if !c.name.is_empty() => format!("{:?} `{}`", c.kind, c.name),
            Some(c) => format!("{:?}", c.kind),
        }
    }

    /// W599: render an expression to its generated text WITHOUT emitting it.
    /// Used to label an assertion's operands with the code the author wrote.
    pub(crate) fn render_expr(&mut self, node: &Node) -> String {
        let mark = self.output.len();
        self.gen_expr(node);
        let text = self.output[mark..].to_string();
        self.output.truncate(mark);
        text
    }

    /// W599: the comparisons at the leaves of an assertion condition, in source
    /// order. `a < b && c == d` yields both. A condition with no comparison at
    /// all yields nothing, and the caller falls back to the bare panic.
    pub(crate) fn assert_comparisons<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
        if node.kind != NodeKind::ExprBinary || node.children.len() < 2 {
            return;
        }
        match node.extra_op.as_str() {
            "and" | "or" | "&&" | "||" => {
                for c in &node.children {
                    Self::assert_comparisons(c, out);
                }
            }
            "==" | "!=" | "<" | ">" | "<=" | ">=" => out.push(node),
            _ => {}
        }
    }

    /// Escape generated Zig source so it can sit inside a Zig format string.
    pub(crate) fn escape_for_fmt(s: &str) -> String {
        let mut out = String::with_capacity(s.len() + 8);
        for c in s.chars() {
            match c {
                '{' => out.push_str("{{"),
                '}' => out.push_str("}}"),
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                '\n' | '\r' | '\t' => out.push(' '),
                c => out.push(c),
            }
        }
        out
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

    /// The declarations every generated Zig file needs before a test body.
    ///
    /// This lived in TWO places -- `gen_zig` and `gen_zig_project` -- as
    /// byte-identical copies. That duplication is not cosmetic: it is where the
    /// next defect hides, because a shim added to the emitter `t27c gen` uses
    /// leaves `compile_project_file` emitting the old, broken prelude. One
    /// emitter, two call sites.
    pub(crate) fn write_zig_test_prelude(&mut self) {
        self.write_line("const std = @import(\"std\");");
        // W599: a failing assertion must report the VALUES it saw, not only
        // that it failed. This is a fn rather than an inline block because
        // the assert site is emitted as an expression and a `{ ... };` is
        // not a Zig statement; `noreturn` keeps it usable in that position.
        self.write_line("fn __t27_assert_fail(comptime fmt: []const u8, args: anytype) noreturn {");
        // W599 (second attempt): `std.debug.print` is not callable at
        // comptime, and this corpus DOES fold assertions there -- T4's and
        // T5's disproved invariants are exactly that. The first version
        // turned their clear `encountered @panic at comptime` into an
        // opaque error inside std.Io.Threaded. @inComptime() keeps each
        // context's own diagnostic.
        self.write_line("    if (@inComptime()) {");
        self.write_line("        @compileError(\"assertion failed\");");
        self.write_line("    } else {");
        self.write_line("        std.debug.print(fmt, args);");
        self.write_line("        @panic(\"assertion failed\");");
        self.write_line("    }");
        self.write_line("}");
        // The statement emitter special-cases `assert` and `@compileAssert`
        // and lowers them itself; `assert_eq` is not in that list, so it
        // reaches the generic call path and is emitted verbatim as a call to
        // a function nothing declared. Zig resolves identifiers in AstGen,
        // file-wide and before any Sema, so an undeclared name is a hard
        // error even inside a `test` block that `build-obj` never analyses.
        //
        // The C backend hit this exact defect and fixed it with a macro
        // (W583); Rust does not emit the call at all. Zig was left out.
        // Measured: 60 of 581 generated files call it and all 60 are rejected.
        //
        // Faithful, not a stub: a shim that compared nothing would clear the
        // gate while writing a lie into every test the corpus ships.
        self.write_line("fn assert_eq(a: anytype, b: anytype) void {");
        self.write_line("    if (a != b) __t27_assert_fail(\"\\n  {any}\\n  != {any}\\n\", .{ a, b });");
        self.write_line("}");
        self.write_line("");
    }

    pub fn gen_zig(&mut self, ast: &Node) {
        // Collect the spec's own function names before emitting anything, so
        // the builtin mapping below can never shadow a user-defined function.
        self.declared_fns.clear();
        self.test_name_counts.clear();
        self.declared_enums.clear();
        self.declared_fn_params.clear();
        self.declared_fn_returns.clear();
        self.string_names.clear();
        self.float_names.clear();
        self.signed_names.clear();
        for d in &ast.children {
            match d.kind {
                NodeKind::FnDecl if !d.name.is_empty() => {
                    self.declared_fns.insert(d.name.clone());
                    self.declared_fn_params.insert(
                        d.name.clone(),
                        d.params.iter().map(|(_, ty)| ty.clone()).collect(),
                    );
                    self.declared_fn_returns
                        .insert(d.name.clone(), d.extra_return_type.clone());
                    // W594: parameters are per-FUNCTION facts. Collecting them
                    // corpus-wide meant a parameter `a: i32` in one function
                    // made every `a` signed everywhere -- harmless for
                    // `@divTrunc`, which is valid for unsigned operands too,
                    // but not a property the next predicate can rely on. They
                    // are now collected in `gen_fn_decl` and dropped on exit;
                    // struct FIELDS stay global, because a field name belongs
                    // to a type that is itself global.
                }
                NodeKind::EnumDecl if !d.name.is_empty() => {
                    self.declared_enums.insert(d.name.clone());
                }
                // #5162: a module-level string constant. `source == SOURCE_MEETING`
                // compares two `[]const u8` with neither side a literal, so the
                // literal test missed it and Zig refused the `==`. A const
                // declared `: str`, or untyped but initialised by a string
                // literal, is a string by declaration -- no inference needed.
                // Global like the struct fields: Zig forbids a local or a
                // parameter from shadowing a module-level declaration, so the
                // name cannot mean anything else inside a function.
                NodeKind::ConstDecl if !d.name.is_empty() => {
                    if Self::declares_string(&d.extra_type, d.children.first()) {
                        self.string_names.insert(d.name.clone());
                    }
                }
                NodeKind::StructDecl => {
                    for f in &d.children {
                        // W609: record the field's declared type, keyed by the
                        // OWNING struct -- unlike the name sets beside it, which
                        // are global and therefore cannot tell two structs'
                        // same-named fields apart.
                        if !d.name.is_empty() && !f.name.is_empty() && !f.extra_type.is_empty() {
                            self.struct_field_types
                                .insert((d.name.clone(), f.name.clone()), f.extra_type.clone());
                        }
                        if Self::t27_array_type_to_zig(&f.extra_type) == "[]const u8" {
                            self.string_names.insert(f.name.clone());
                        }
                        if matches!(
                            f.extra_type.trim(),
                            "f16" | "f32" | "f64" | "float" | "double"
                        ) {
                            self.float_names.insert(f.name.clone());
                        }
                        if matches!(f.extra_type.trim(), "i8" | "i16" | "i32" | "i64" | "isize") {
                            self.signed_names.insert(f.name.clone());
                        }
                    }
                }
                _ => {}
            }
        }

        // Header with module name
        let module_name = if !ast.name.is_empty() {
            &ast.name
        } else {
            "unknown"
        };
        self.write_line(&format!(
            "// Generated from t27 spec: {} (module name)",
            module_name
        ));
        self.write_line("// DO NOT EDIT — generated by t27c");
        self.write_line("// phi^2 + 1/phi^2 = 3 | TRINITY");
        self.write_line("");

        // Check if file has test blocks — emit std import if so
        // W601: an INVARIANT block emits assertions too, and a spec may have
        // invariants and no tests -- specs/numeric/gf*.t27 are exactly that.
        // Gating the helper on TestBlock alone left those files referencing an
        // `__t27_assert_fail` that was never emitted. The condition must match
        // "will this file contain an assertion", not "does it have tests".
        let has_tests = ast
            .children
            .iter()
            .any(|d| d.kind == NodeKind::TestBlock || d.kind == NodeKind::InvariantBlock);
        if has_tests {
            self.write_zig_test_prelude();
        }

        // Emit @import for UseDecl nodes first -- but only when the module body
        // actually references `<name>.something`. `use base::types` is semantic
        // noise for the Zig backend, and an import of a file that is never
        // shipped alongside the gen (types.zig) made every generated file fail
        // `zig test` with FileNotFound before a single test ran.
        fn module_referenced(nodes: &[Node], module: &str) -> bool {
            nodes.iter().any(|n| {
                (n.kind == NodeKind::ExprFieldAccess
                    && n.children
                        .first()
                        .is_some_and(|b| b.kind == NodeKind::ExprIdentifier && b.name == module))
                    || (n.kind == NodeKind::ExprCall && n.name.starts_with(&format!("{}.", module)))
                    || module_referenced(&n.children, module)
            })
        }
        let mut has_imports = false;
        for decl in &ast.children {
            if decl.kind == NodeKind::UseDecl {
                if module_referenced(&ast.children, &decl.name) {
                    self.write_line(&format!(
                        "const {} = @import(\"{}.zig\");",
                        decl.name, decl.name
                    ));
                    has_imports = true;
                } else {
                    self.write_line(&format!("// use {}: no references in this module", decl.name));
                }
            }
        }
        if has_imports {
            self.write_line("");
        }

        // W735: know the container's declarations BEFORE emitting any function.
        self.collect_module_decl_names(&ast.children);

        // Emit other declarations
        for decl in &ast.children {
            if decl.kind != NodeKind::UseDecl {
                self.gen_decl(decl);
            }
        }
    }

    /// Generate Zig code with project-aware import resolution.
    /// `current_rel_path` is e.g. "base/types" (the file being generated).
    /// `module_map` maps "namespace::module" → "namespace/module".
    pub fn gen_zig_project(
        &mut self,
        ast: &Node,
        current_rel_path: &str,
        module_map: &std::collections::HashMap<String, String>,
    ) {
        // Header
        let module_name = if !ast.name.is_empty() {
            &ast.name
        } else {
            "unknown"
        };
        self.write_line(&format!(
            "// Generated from t27 spec: {} (module name)",
            module_name
        ));
        self.write_line("// DO NOT EDIT — generated by t27c compile-project");
        self.write_line("// phi^2 + 1/phi^2 = 3 | TRINITY");
        self.write_line("");

        // Check if file has test blocks — emit std import if so
        // W601: an INVARIANT block emits assertions too, and a spec may have
        // invariants and no tests -- specs/numeric/gf*.t27 are exactly that.
        // Gating the helper on TestBlock alone left those files referencing an
        // `__t27_assert_fail` that was never emitted. The condition must match
        // "will this file contain an assertion", not "does it have tests".
        let has_tests = ast
            .children
            .iter()
            .any(|d| d.kind == NodeKind::TestBlock || d.kind == NodeKind::InvariantBlock);
        if has_tests {
            self.write_zig_test_prelude();
        }

        // Emit @import for UseDecl nodes with resolved paths
        let mut has_imports = false;
        for decl in &ast.children {
            if decl.kind == NodeKind::UseDecl {
                let import_path = resolve_import_path(
                    &decl.value, // e.g. "base::types"
                    &decl.name,  // e.g. "types"
                    current_rel_path,
                    module_map,
                );
                self.write_line(&format!(
                    "const {} = @import(\"{}\");",
                    decl.name, import_path
                ));
                has_imports = true;
            }
        }
        if has_imports {
            self.write_line("");
        }

        // Emit other declarations
        for decl in &ast.children {
            if decl.kind != NodeKind::UseDecl {
                self.gen_decl(decl);
            }
        }
    }

    pub fn into_string(self) -> String {
        self.output
    }

    /// Collect the names the Zig container will declare, so a parameter cannot
    /// silently shadow one. Called once per module walk.
    pub(crate) fn collect_module_decl_names(&mut self, decls: &[Node]) {
        self.module_decl_names.clear();
        for d in decls {
            if matches!(
                d.kind,
                NodeKind::FnDecl | NodeKind::ConstDecl | NodeKind::StructDecl | NodeKind::EnumDecl
            ) && !d.name.is_empty()
            {
                self.module_decl_names.insert(d.name.clone());
            }
        }
    }

    /// Apply any rename in force for the function being emitted.
    pub(crate) fn renamed(&self, n: &str) -> String {
        self.param_renames.get(n).cloned().unwrap_or_else(|| n.to_string())
    }

    /// Local declarations in a FN BODY whose name collides with a container
    /// declaration. W736 measured ten specs where Zig answers "local variable
    /// shadows declaration of 'x'". Renaming every occurrence inside the
    /// function is safe precisely BECAUSE Zig forbids the shadow: the spec
    /// cannot also be calling the module-level name from here.
    ///
    /// SCOPE, and it is a real limit: only `StmtLocal` is collected. Inside a
    /// test or bench block the same source line parses as `StmtAssign`, and
    /// extending this to cover that was attempted and REVERTED -- it renamed
    /// references while the binding site kept its old name, turning a shadow
    /// error into "use of undeclared identifier", which is worse. Nine specs
    /// still carry the defect and they are named in T271.
    pub(crate) fn collect_shadowing_locals(
        decls: &[Node],
        module_names: &std::collections::HashSet<String>,
        out: &mut Vec<String>,
    ) {
        for d in decls {
            if matches!(d.kind, NodeKind::StmtLocal)
                && !d.name.is_empty()
                && module_names.contains(d.name.as_str())
                && !out.contains(&d.name)
            {
                out.push(d.name.clone());
            }
            Self::collect_shadowing_locals(&d.children, module_names, out);
        }
    }

    pub(crate) fn gen_decl(&mut self, node: &Node) {
        match node.kind {
            NodeKind::ConstDecl => self.gen_const_decl(node),
            NodeKind::EnumDecl => self.gen_enum_decl(node),
            NodeKind::StructDecl => self.gen_struct_decl(node),
            NodeKind::FnDecl => self.gen_fn_decl(node),
            NodeKind::TestBlock => self.gen_test_block(node),
            NodeKind::InvariantBlock => self.gen_invariant_block(node),
            NodeKind::BenchBlock => self.gen_bench_block(node),
            _ => {}
        }
    }

    pub(crate) fn gen_const_decl(&mut self, node: &Node) {
        if node.extra_pub {
            self.write("pub ");
        }

        // W729: `pub const GFTernary = u8;` is a TYPE ALIAS, and the identifier
        // on the right is the builtin type, not a name to look up. `zig_ident`
        // escapes primitives as `@"u8"` -- correct for something NAMED u8,
        // fatal here: Zig reports `use of undeclared identifier 'u8'` and the
        // whole spec stops compiling, so its 18 test blocks had never run.
        // The C backend has detected this pattern since it was written
        // (`typedef uint8_t GFTernary;`); the Zig backend never did.
        if node.children.len() == 1
            && node.children[0].kind == NodeKind::ExprIdentifier
            && {
                // Same predicate `zig_ident` uses to decide something is a
                // builtin type name -- uN/iN/fN plus the named primitives.
                let n = &node.children[0].name;
                matches!(
                    n.as_str(),
                    "bool" | "void" | "type" | "usize" | "isize"
                        | "comptime_int" | "comptime_float"
                ) || (n.len() >= 2
                    && (n.starts_with('u') || n.starts_with('i') || n.starts_with('f'))
                    && n[1..].chars().all(|c| c.is_ascii_digit()))
            }
        {
            self.write_line(&format!("const {} = {};", node.name, node.children[0].name));
            return;
        }

        // A module-level `var` is MUTABLE. The parser records that in
        // `extra_mutable`, and the Zig local path already branches on it
        // (`var` vs `const`); this path never did, so a spec that assigns to a
        // module-level name emitted `const` and Zig refused the assignment.
        // gen-verilog got this right all along -- it emits a `reg`.
        let kw = if node.extra_mutable { "var" } else { "const" };
        self.write(&format!("{} {}", kw, node.name));

        if !node.extra_type.is_empty() {
            self.write(&format!(": {}", Self::t27_array_type_to_zig(&node.extra_type)));
        }

        if !node.children.is_empty() {
            self.write(" = ");
            self.gen_expr(&node.children[0]);
        }

        self.write_line(";");
    }

    pub(crate) fn gen_enum_decl(&mut self, node: &Node) {
        if node.extra_pub {
            self.write("pub ");
        }

        self.write(&format!("const {} = enum", node.name));

        if !node.extra_type.is_empty() {
            self.write(&format!("({})", node.extra_type));
        } else if node.children.iter().any(|v| !v.value.is_empty()) {
            // Zig requires an integer tag type as soon as ANY variant carries
            // an explicit value ("explicitly valued enum missing integer tag
            // type"). t27 lets the backing type be omitted, so supply the
            // widest safe default rather than dropping the values.
            self.write("(i32)");
        }

        self.write_line(" {");
        self.indent();

        for value_node in node.children.iter() {
            self.write_indent();
            // Enum variant names need the same keyword escaping as any other
            // identifier: a variant literally called `error` emitted
            // `error = 4,` and Zig reported "expected '.', found '='".
            if !value_node.value.is_empty() {
                self.write(&format!(
                    "{} = {},",
                    Self::zig_ident(&value_node.name),
                    value_node.value
                ));
            } else {
                self.write(&format!("{},", Self::zig_ident(&value_node.name)));
            }
            self.write_line("");
        }

        self.dedent();
        self.write_line("};");
    }

    pub(crate) fn gen_struct_decl(&mut self, node: &Node) {
        if node.extra_pub {
            self.write("pub ");
        }

        self.write_line(&format!("const {} = struct {{", node.name));
        self.indent();

        for field in &node.children {
            self.write_indent();
            // Struct field types were emitted RAW, so `str` and `&str` reached
            // Zig unchanged -- the remaining "expected type expression, found
            // '&'" class after the W561 parameter-side fix. Route them through
            // the same mapper.
            let ty = if !field.extra_type.is_empty() {
                Self::t27_array_type_to_zig(&field.extra_type)
            } else {
                "void".to_string()
            };
            self.write(&format!("{}: {}", Self::zig_ident(&field.name), ty));
            // A field default is stored as the field's only child (W568).
            if let Some(default) = field.children.first() {
                self.write(" = ");
                self.gen_expr(default);
            }
            self.write_line(",");
        }

        self.dedent();
        self.write_line("};");
    }

    /// Map a t27 tuple type `(T, U, ...)` to a Zig anonymous tuple-struct type
    /// `struct { T, U, ... }`. Returns None for non-tuple types.
    /// Convert a t27/Rust-style array type `[T; N]` (N a literal or const name)
    /// to Zig's `[N]T`. Nested arrays convert recursively; other types pass
    /// through unchanged.
    // Default integer type for a bare integer literal initializing an untyped
    // mutable local (Zig rejects `var x = <comptime_int>`). u32 is the t27
    // default width; u64 only when the literal does not fit u32. Non-integer
    // literals (bool, string) already carry a concrete Zig type.
    // A spec identifier that collides with a Zig primitive type name (sha
    // round locals like f16/f32/f64) must be emitted as @"name" -- Zig
    // rejects the bare name with "name shadows primitive". Applied at every
    // value-identifier emission site so declarations and uses stay consistent.
    pub(crate) fn is_numeric_type_suffix(t: &str) -> bool {
        is_integer_type_suffix(t) || matches!(t, "f32" | "f64")
    }

    /// Re-escape a string the lexer already unescaped, so it can be written
    /// back between quotes.
    pub(crate) fn zig_escape(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        for c in raw.chars() {
            match c {
                '\\' => out.push_str("\\\\"),
                '"' => out.push_str("\\\""),
                '\n' => out.push_str("\\n"),
                '\r' => out.push_str("\\r"),
                '\t' => out.push_str("\\t"),
                _ => out.push(c),
            }
        }
        out
    }

    pub(crate) fn zig_ident(name: &str) -> String {
        // t27 spells scoped names Rust-style (`Severity::Error`,
        // `base::types`). Zig has no `::`, and emitting it verbatim gave
        // "expected ';' after statement" pointing at the second colon -- the
        // whole remaining `expected ';'` class in W568. Each segment is
        // escaped on its own so `Foo::error` still becomes `Foo.@"error"`.
        if name.contains("::") {
            return name
                .split("::")
                .map(Self::zig_ident)
                .collect::<Vec<_>>()
                .join(".");
        }

        let is_primitive = matches!(
            name,
            "bool"
                | "void"
                | "type"
                | "anyerror"
                | "anyframe"
                | "noreturn"
                | "usize"
                | "isize"
                | "comptime_int"
                | "comptime_float"
        ) || (name.len() >= 2
            && (name.starts_with('u') || name.starts_with('i') || name.starts_with('f'))
            && name[1..].chars().all(|c| c.is_ascii_digit()));
        // Zig KEYWORDS also need escaping, not just primitive type names.
        // `error` is the one that actually appears in these specs -- as an enum
        // variant and as a struct field -- and it produced
        // "expected '.', found '='" / "expected '.', found ':'".
        let is_keyword = matches!(
            name,
            "align" | "allowzero" | "and" | "anyframe" | "anytype" | "asm" | "async"
                | "await" | "break" | "callconv" | "catch" | "comptime" | "const"
                | "continue" | "defer" | "else" | "enum" | "errdefer" | "error"
                | "export" | "extern" | "fn" | "for" | "if" | "inline" | "linksection"
                | "noalias" | "noinline" | "nosuspend" | "opaque" | "or" | "orelse"
                | "packed" | "pub" | "resume" | "return" | "struct" | "suspend"
                | "switch" | "test" | "threadlocal" | "try" | "union"
                | "unreachable" | "usingnamespace" | "var" | "volatile" | "while"
        );
        // W730: primitives are NOT escaped. `@"f64"` and `@"u8"` are lookups of
        // an identifier that does not exist, so `@as(@"f64", ...)` and
        // `pub const X = @"u8";` both stop the file compiling -- measured on 8
        // of 130 generating specs. Escaping would only be right for a spec that
        // NAMES a field or variant after a primitive, and a corpus-wide search
        // found none. Zig KEYWORDS still need it: `error` appears as an enum
        // variant and as a struct field, and produced "expected '.', found '='".
        let _ = is_primitive;
        if is_keyword {
            format!("@\"{}\"", name)
        } else {
            name.to_string()
        }
    }

    /// The t27 type of a declaration, when it names an integer Zig can pin a
    /// literal to. Anything else -- a float, a struct, a slice, an alias this
    /// function cannot resolve -- returns None, so the caller falls back to the
    /// magnitude default rather than emitting `@as(SomeStruct, 1)`.
    pub(crate) fn zig_declared_int_type(t27_type: &str) -> Option<String> {
        let t = t27_type.trim();
        matches!(
            t,
            "u8" | "u16" | "u32" | "u64" | "usize" | "i8" | "i16" | "i32" | "i64" | "isize"
        )
        .then(|| t.to_string())
    }

    pub(crate) fn zig_int_literal_default_type(init: &Node) -> Option<&'static str> {
        if !matches!(init.kind, NodeKind::ExprLiteral) {
            return None;
        }
        if init.extra_kind == "string" {
            return None;
        }
        // A DECLARED width beats an inferred one. `1u64 << mant_bits` was
        // lowered as `@as(u32, 1) << ...` because the suffix was consumed by
        // the lexer and never recorded, so the width was re-invented from the
        // literal's magnitude: `1` fits in u32, therefore u32. Zig accepts the
        // result -- the u32 coerces to the u64 return type -- and `mask(39)`
        // panics with `integer does not fit in destination type` instead of
        // returning 549755813887.
        match init.extra_type.as_str() {
            "u8" => return Some("u8"),
            "u16" => return Some("u16"),
            "u32" => return Some("u32"),
            "u64" => return Some("u64"),
            "usize" => return Some("usize"),
            "i8" => return Some("i8"),
            "i16" => return Some("i16"),
            "i32" => return Some("i32"),
            "i64" => return Some("i64"),
            "isize" => return Some("isize"),
            _ => {}
        }
        let v = init.value.as_str();
        if v == "true" || v == "false" {
            return None;
        }
        let digits = v.replace('_', "");
        let parsed = if let Some(hex) = digits.strip_prefix("0x").or(digits.strip_prefix("0X")) {
            u64::from_str_radix(hex, 16)
        } else if let Some(bin) = digits.strip_prefix("0b").or(digits.strip_prefix("0B")) {
            u64::from_str_radix(bin, 2)
        } else {
            digits.parse::<u64>()
        };
        match parsed {
            Ok(n) if n <= u32::MAX as u64 => Some("u32"),
            Ok(_) => Some("u64"),
            Err(_) => None,
        }
    }

    pub(crate) fn t27_array_type_to_zig(ty: &str) -> String {
        let t = ty.trim();
        // W590: a slice OF a mapped scalar -- `[]string`, `[]str`. The scalar
        // mapping below only ever saw the whole type, so `string` was mapped
        // and `[]string` was not, and Zig received `[]string` -> "use of
        // undeclared identifier 'string'". Found by decomposing the largest
        // failure class: it looked like a missing import and was a mapper gap.
        if let Some(inner) = t.strip_prefix("[]") {
            let inner = inner.trim();
            if !inner.is_empty() && !inner.starts_with('[') {
                let mapped_inner = Self::t27_array_type_to_zig(inner);
                if mapped_inner != inner {
                    return format!("[]{}", mapped_inner);
                }
            }
        }
        // W732: t27 spells a slice `[T]`; Zig spells it `[]T`. The bare form was
        // emitted VERBATIM into parameter and return positions, where Zig
        // answers "expected type expression" -- 11 of the 12 specs in that
        // class, measured by decomposing it rather than guessing: `[string]`,
        // `[u8]`, `[BootStage]`, `[ConnEdge]`, `[TimingArc]`, `[str]`, `[Item]`.
        // `[T; N]` (sized) and `[]T` (already Zig) are handled below and above.
        if t.starts_with('[') && t.ends_with(']') && !t.contains(';') {
            let inner = t[1..t.len() - 1].trim();
            // `[str:str]` is a MAP in t27, not a slice; leave it alone rather
            // than emit a slice of something that does not exist.
            if !inner.is_empty() && !inner.contains(':') {
                return format!("[]{}", Self::t27_array_type_to_zig(inner));
            }
        }
        if t.starts_with('[') && t.ends_with(']') && t.contains(';') {
            let inner = &t[1..t.len() - 1];
            if let Some(semi) = inner.rfind(';') {
                let elem = Self::t27_array_type_to_zig(&inner[..semi]);
                let len = inner[semi + 1..].trim();
                return format!("[{}]{}", len, elem);
            }
        }

        // A Zig-shaped SIZED array -- `[0]str`, `[2]str`, `[SIZE]str` -- which
        // the specs write directly. The slice case above only matches a type
        // that ENDS at its `]`, and the `[T; N]` case only matches t27's own
        // spelling, so this shape reached the scalar mapper as one opaque
        // string and was emitted verbatim: `use of undeclared identifier
        // 'str'`, 285 of the 420 in that class and the single largest gen-zig
        // failure remaining after the two literal fixes.
        //
        // The dimension is copied through untouched -- it is a count or a named
        // constant, not a type -- and only the element is mapped.
        if t.starts_with('[') {
            if let Some(close) = t.find(']') {
                let elem = t[close + 1..].trim();
                if !elem.is_empty() {
                    let mapped = Self::t27_array_type_to_zig(elem);
                    if mapped != elem {
                        return format!("{}{}", &t[..close + 1], mapped);
                    }
                }
            }
        }

        // Scalar mapping. Everything else (u8, i32, bool, []T, user types) is
        // already spelled the same in Zig and passes through unchanged -- but
        // `str` is not a Zig type, and emitting it verbatim produced
        // `use of undeclared identifier 'str'`, the single largest gen-zig
        // defect class measured in Wave 560. The Rust emitter has always mapped
        // it (`str` -> `String`); the Zig emitter never did.
        //
        // `&str` additionally leaked Rust's borrow syntax into Zig output,
        // giving `expected type expression, found '&'`.
        let (prefix, core) = if let Some(rest) = t.strip_prefix('?') {
            ("?", rest.trim())
        } else {
            ("", t)
        };
        let core = core.strip_prefix('&').unwrap_or(core).trim();
        let mapped = match core {
            // `str` and `string` are both spelled in the corpus; neither is a
            // Zig type. `string` alone appears 952 times as a declared type.
            "str" | "string" => "[]const u8",
            // W591: `float` is not a Zig type. Same family as the `f32`/`f64`
            // gap W583 found on the C side -- a scalar the corpus spells and
            // the mapper never learned, so it passed through the `other` arm
            // and reached the backend verbatim.
            "float" => "f64",
            "double" => "f64",
            "int" => "i32",
            "uint" => "u32",
            // W591's family again, and the value is not a guess: the Rust
            // backend maps `GF16` to `u16` and the C backend to `uint16_t`, so
            // Zig was the one column disagreeing. Measured over the emitted
            // corpus: a bare `GF16` reaches 9 Zig files at 95 sites, where it
            // is not a type Zig knows.
            "GF16" | "gf16" => "u16",
            other => other,
        };
        // W588: a SCOPED type name in a type position -- `const PHI: gf16::GF16`.
        // `zig_ident` has mapped `::` to `.` for identifiers since W580, but the
        // type path never went through it, so Zig received `gf16::GF16` and
        // reported "expected ';' after declaration" pointing at the second colon.
        if mapped.contains("::") {
            return format!("{}{}", prefix, mapped.replace("::", "."));
        }
        if mapped == core && prefix.is_empty() && !t.starts_with('&') {
            return t.to_string();
        }
        format!("{}{}", prefix, mapped)
    }

    pub(crate) fn t27_tuple_type_to_zig(ty: &str) -> Option<String> {
        let t = ty.trim();
        if t.starts_with('(') && t.ends_with(')') && t.contains(',') {
            let inner = &t[1..t.len() - 1];
            let elems: Vec<&str> = inner.split(',').map(|e| e.trim()).collect();
            // W596: a NAMED tuple -- `(sin: []f32, cos: []f32)`. t27 has had the
            // syntax since at least W584, and the backend dropped the names, so
            // a spec declaring one and accessing `result.sin` failed with "no
            // field named 'sin' in tuple". Zig spells the named form
            // `struct { sin: []f32, cos: []f32 }`, which is the same
            // declaration with its element types mapped.
            if let Some(fields) = Self::tuple_field_names(t) {
                let decls: Vec<String> = fields
                    .iter()
                    .map(|(n, ty)| {
                        format!("{}: {}", Self::zig_ident(n), Self::t27_array_type_to_zig(ty))
                    })
                    .collect();
                return Some(format!("struct {{ {} }}", decls.join(", ")));
            }
            let mapped: Vec<String> = elems
                .iter()
                .map(|e| Self::t27_array_type_to_zig(e))
                .collect();
            Some(format!("struct {{ {} }}", mapped.join(", ")))
        } else {
            None
        }
    }

    /// `(sin: f32, cos: f32)` -> `[("sin", "f32"), ("cos", "f32")]`.
    /// `None` unless EVERY element carries a name, so a positional tuple and a
    /// half-named one both keep their existing lowering.
    pub(crate) fn tuple_field_names(ty: &str) -> Option<Vec<(String, String)>> {
        let t = ty.trim();
        if !(t.starts_with('(') && t.ends_with(')')) {
            return None;
        }
        let inner = &t[1..t.len() - 1];
        let mut out = Vec::new();
        for e in inner.split(',') {
            let e = e.trim();
            let (name, ty) = e.split_once(':')?;
            let name = name.trim();
            if name.is_empty()
                || ty.trim().is_empty()
                || !name.chars().all(|c| c.is_alphanumeric() || c == '_')
                || name.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(true)
            {
                return None;
            }
            out.push((name.to_string(), ty.trim().to_string()));
        }
        if out.is_empty() {
            None
        } else {
            Some(out)
        }
    }

    // W623: `.len()` is `usize` in Zig, but a t27 signature that consumes or
    // returns a length declares a SIZED integer (`u32` throughout the corpus).
    // The backend emitted `.len` bare, so `return s.len;` under `-> u32` and
    // `f(line, kw_pos + keyword.len)` under `f(_, idx: u32)` both failed with
    // "expected type 'u32', found 'usize'". Nine sites across five specs; each
    // is fixed by a cast the SPEC CANNOT SPELL, which is what makes it a
    // compiler defect rather than a specification decision (refutes P12).
    pub(crate) fn is_len_access(&self, n: &Node) -> bool {
        if n.kind != NodeKind::ExprCall {
            return false;
        }
        // The three spellings gen_expr lowers to a bare `.len` field read.
        (n.extra_kind == "method" && n.name == "len" && n.children.len() == 1)
            || (n.children.is_empty() && n.name.ends_with(".len"))
            || (n.name == "len"
                && n.children.len() == 1
                && !self.declared_fns.contains("len"))
    }

    /// True when `n` reads a `.len` and the whole expression is integer
    /// arithmetic, so wrapping it in `@intCast` is type-correct. Deliberately
    /// narrow: a call or a float operand anywhere makes it false, because
    /// `@intCast` of a non-integer is itself an error.
    pub(crate) fn len_tainted_int_expr(&self, n: &Node) -> bool {
        if self.is_len_access(n) {
            return true;
        }
        // W625: a bare name bound earlier to a len-tainted initializer. Without
        // this, taint dies at the first `const`, and `estimate_10k_size`
        // carries a length through four of them.
        if n.kind == NodeKind::ExprIdentifier && self.len_locals.contains(&n.name) {
            return true;
        }
        if n.kind == NodeKind::ExprBinary
            // W625: `<<`/`>>` join the set because the corpus site shifts
            // twice. Shifts of an integer stay integral, so `@intCast` is as
            // sound here as it is for `+`.
            && matches!(
                n.extra_op.as_str(),
                "+" | "-" | "*" | "/" | "%" | "<<" | ">>"
            )
            && n.children.len() == 2
        {
            let ok = |c: &Node| {
                self.len_tainted_int_expr(c)
                    || c.kind == NodeKind::ExprIdentifier
                    || (c.kind == NodeKind::ExprLiteral && !c.name.contains('.'))
            };
            return (self.len_tainted_int_expr(&n.children[0])
                || self.len_tainted_int_expr(&n.children[1]))
                && ok(&n.children[0])
                && ok(&n.children[1]);
        }
        false
    }

    /// The sized Zig integer a t27 type names, or `None` for `usize`/`isize`
    /// (already the type of `.len`) and for everything non-integral.
    pub(crate) fn sized_int_type(ty: &str) -> Option<String> {
        let t = ty.trim();
        let (head, rest) = t.split_at(if t.starts_with('u') || t.starts_with('i') {
            1
        } else {
            return None;
        });
        if !matches!(head, "u" | "i") || rest.is_empty() {
            return None;
        }
        if !rest.chars().all(|c| c.is_ascii_digit()) {
            return None; // usize / isize / u8x4 / anything else
        }
        Some(t.to_string())
    }

    /// Emit `expr`, cast to `ty` when `ty` is a sized integer and `expr` reads
    /// a `.len`. Returns true when the cast was emitted.
    pub(crate) fn gen_len_cast(&mut self, expr: &Node, ty: &str) -> bool {
        let target = match Self::sized_int_type(ty) {
            Some(t) => t,
            None => return false,
        };
        if !self.len_tainted_int_expr(expr) {
            return false;
        }
        self.write(&format!("@as({}, @intCast(", target));
        self.gen_expr(expr);
        self.write("))");
        true
    }

    pub(crate) fn gen_fn_decl(&mut self, node: &Node) {
        // W566: fresh param/local type scope for this fn body (used by ExprCast
        // to pick @truncate vs @intCast).
        self.zig_var_types.clear();
        for (pname, ptype) in &node.params {
            if pname != "self" {
                self.zig_var_types.insert(pname.clone(), ptype.clone());
            }
        }
        if node.extra_pub {
            self.write("pub ");
        }

        // T27 method syntax: fn foo(self: *Type, ...) -> ReturnType
        // Zig syntax: fn foo(self: *Type, ...) ReturnType
        // For methods, we put return type after ) without arrow

        let return_type = if node.extra_return_type.is_empty() {
            "void".to_string()
        } else {
            // A tuple return type `(T, U)` lowers to a Zig anonymous tuple
            // struct; scalar/other types pass through unchanged.
            Self::t27_tuple_type_to_zig(&node.extra_return_type)
                .unwrap_or_else(|| Self::t27_array_type_to_zig(&node.extra_return_type))
        };

        // Check if this is a method (first param is "self")
        let is_method = node.params.iter().any(|(name, _)| name == "self");

        // Zig parameters are immutable; a spec body that assigns to a
        // parameter needs a mutable shadow. The parameter is renamed to
        // `<name>_arg` and `var <name> = <name>_arg;` opens the body, so
        // every body reference keeps its spec name.
        let mut body_muts: std::collections::HashSet<String> = std::collections::HashSet::new();
        collect_mutable_names(&node.children, &mut body_muts);
        let shadowed: Vec<String> = node
            .params
            .iter()
            .filter(|(pname, _)| pname != "self" && body_muts.contains(pname))
            .map(|(pname, _)| pname.clone())
            .collect();

        // W735: a parameter shadowing a container declaration is renamed all the
        // way -- signature and body -- because the `_arg` RE-BINDING used for
        // mutable parameters would recreate the collision as a local.
        self.param_renames.clear();
        for (pname, _) in node.params.iter() {
            if pname != "self"
                && !shadowed.contains(pname)
                && self.module_decl_names.contains(pname.as_str())
            {
                self.param_renames
                    .insert(pname.clone(), format!("{}_arg", pname));
            }
        }

        // W736: locals shadowing a container declaration are renamed with the
        // same map and the same reference hook the parameters use.
        let mut shadow_locals: Vec<String> = Vec::new();
        Self::collect_shadowing_locals(&node.children, &self.module_decl_names, &mut shadow_locals);
        for l in shadow_locals {
            self.param_renames.entry(l.clone()).or_insert(format!("{}_lv", l));
        }

        self.write(&format!("fn {}(", node.name));
        for (i, (pname, ptype)) in node.params.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            let arg_name = if shadowed.contains(pname) {
                format!("{}_arg", pname)
            } else if let Some(r) = self.param_renames.get(pname) {
                r.clone()
            } else {
                pname.clone()
            };
            self.write(&format!("{}: {}", arg_name, Self::t27_array_type_to_zig(ptype)));
        }
        self.write(")");

        // T27 methods: return type after ) without arrow. Zig REQUIRES a
        // return type on every fn -- a bare `) {` does not parse -- so a
        // spec fn with no declared return emits `void`.
        self.write(&format!(" {}", return_type));

        self.write_line(" {");

        self.indent();

        self.mut_names.clear();
        collect_mutable_names(&node.children, &mut self.mut_names);
        self.slice_locals.clear();
        self.collect_slice_locals(&node.children);
        self.scaffold_locals.clear();
        self.collect_scaffold_locals(&node.children);
        // W625: len-taint is per-function; a name reused in the next function
        // must not inherit it.
        self.len_locals.clear();
        self.current_return_type = node.extra_return_type.clone();
        // W593: float-typed LOCALS. `float_names` held only parameters and
        // struct fields, so a cast of a local declared `let x: f32` took the
        // `@floatFromInt` branch. Collected per function, and removed again on
        // exit so one function's locals cannot leak into the next.
        let local_floats = Self::collect_float_locals(&node.children);
        for n in &local_floats {
            self.float_names.insert(n.clone());
        }
        let local_signed = Self::collect_typed_locals(&node.children, &[
            "i8", "i16", "i32", "i64", "isize",
        ]);
        for n in &local_signed {
            self.signed_names.insert(n.clone());
        }
        // W594: this function's own parameters, scoped to it.
        let mut param_float = Vec::new();
        let mut param_signed = Vec::new();
        let mut param_string = Vec::new();
        // #5162: string LOCALS, the same way -- `let field: str = ...` then
        // `field == other`. Recorded in `param_string` so they leave with the
        // function; a name already known (a field, a module const) is left
        // alone so its removal on exit cannot erase the outer fact.
        for n in Self::collect_string_locals(&node.children) {
            if self.string_names.insert(n.clone()) {
                param_string.push(n);
            }
        }
        for (pname, pty) in &node.params {
            let t = pty.trim();
            if Self::t27_array_type_to_zig(pty) == "[]const u8" {
                if self.string_names.insert(pname.clone()) {
                    param_string.push(pname.clone());
                }
            }
            if matches!(t, "f16" | "f32" | "f64" | "float" | "double") {
                if self.float_names.insert(pname.clone()) {
                    param_float.push(pname.clone());
                }
            }
            if matches!(t, "i8" | "i16" | "i32" | "i64" | "isize") {
                if self.signed_names.insert(pname.clone()) {
                    param_signed.push(pname.clone());
                }
            }
        }

        for pname in &shadowed {
            self.write_indent();
            self.write_line(&format!("var {} = {}_arg;", Self::zig_ident(pname), pname));
        }

        // Zig errors on unused function parameters; a spec is free to keep one
        // for interface symmetry (e.g. a lane the body ignores). Discard any
        // parameter the body never reads so the generated Zig compiles.
        fn param_referenced(nodes: &[Node], name: &str) -> bool {
            // Array literals carry their element text in extra_size with no
            // child nodes, so an identifier used only inside `[a, b, c]`
            // must be found textually (word-boundary match).
            fn text_has_ident(text: &str, name: &str) -> bool {
                let bytes = text.as_bytes();
                let is_ident = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
                text.match_indices(name).any(|(i, _)| {
                    let before_ok = i == 0 || !is_ident(bytes[i - 1]);
                    let end = i + name.len();
                    let after_ok = end >= bytes.len() || !is_ident(bytes[end]);
                    before_ok && after_ok
                })
            }
            // A dotted callee keeps the whole path in `name`, so
            // `model.weights.len()` never matched the parameter `model` and
            // the emitter discarded a parameter the body reads -- Zig then
            // reported "pointless discard of function parameter".
            let root_is = |n: &Node, name: &str| {
                n.name.split('.').next().map(|r| r == name).unwrap_or(false)
            };
            nodes.iter().any(|n| {
                ((n.name == name || (n.kind == NodeKind::ExprCall && root_is(n, name)))
                    && !matches!(
                        n.kind,
                        NodeKind::FnDecl | NodeKind::TestBlock | NodeKind::BenchBlock
                    ))
                    || (n.kind == NodeKind::ExprArrayLiteral
                        && text_has_ident(&n.extra_size, name))
                    || param_referenced(&n.children, name)
            })
        }
        for (pname, _) in &node.params {
            if pname != "self" && !param_referenced(&node.children, pname) {
                self.write_indent();
                // W735: an unused parameter that was RENAMED must be discarded
                // under its new name, or Zig reports "unused function
                // parameter" for the one it actually declared.
                let dn = self
                    .param_renames
                    .get(pname)
                    .cloned()
                    .unwrap_or_else(|| pname.clone());
                self.write_line(&format!("_ = {}; // unused by the spec body", Self::zig_ident(&dn)));
            }
        }

        if node.children.is_empty() {
            self.write_indent();
            self.write_line("@compileError(\"not yet implemented\");");
        } else {
            // The CSE pass can leave its `_cse*` temp declarations AFTER their
            // first use in this backend's statement order (the Rust path hoists
            // them). They are pure expressions over consts/params, so emitting
            // them first is always safe -- and required: Zig resolves locals
            // lexically.
            for stmt in node.children.iter() {
                if stmt.kind == NodeKind::StmtLocal && stmt.name.starts_with("_cse") {
                    self.gen_stmt(stmt);
                }
            }
            for stmt in node.children.iter() {
                if !(stmt.kind == NodeKind::StmtLocal && stmt.name.starts_with("_cse")) {
                    self.gen_stmt(stmt);
                }
            }
        }

        self.dedent();
        self.write_line("}");
        for n in &local_floats {
            self.float_names.remove(n);
        }
        for n in &local_signed {
            self.signed_names.remove(n);
        }
        for n in &param_float {
            self.float_names.remove(n);
        }
        for n in &param_signed {
            self.signed_names.remove(n);
        }
        for n in &param_string {
            self.string_names.remove(n);
        }
    }

    pub(crate) fn gen_test_block(&mut self, node: &Node) {
        // Zig rejects a file that declares the same test name twice. Repeats
        // get a deterministic `__dupN` suffix so the duplication stays VISIBLE
        // in the output while the file still compiles and every test runs.
        let seen = self
            .test_name_counts
            .entry(node.name.clone())
            .or_insert(0);
        *seen += 1;
        let unique = if *seen == 1 {
            node.name.clone()
        } else {
            format!("{}__dup{}", node.name, *seen)
        };
        self.write(&format!("test \"{}\"", unique));
        self.write_line(" {");

        // The parser marks a block it could only lower in part --
        // `extra_field == "partial"` -- and every assertion after the
        // statement it gave up on is gone. `gen_invariant_block` honours that
        // mark and says so; this function never read it, so a truncated test
        // was emitted as an ordinary one. It is valid Zig, `zig test`
        // compiles it and reports OK, and a dropped assertion becomes
        // indistinguishable from a passing one -- in the one backend that
        // actually runs the spec's tests. 17 blocks across 11 specs.
        //
        // `error.SkipZigTest` is Zig's own signal for a test that did not run.
        // Reporting it as SKIPPED rather than passed is the whole point: the
        // surviving prefix still compiles, so the loss stays visible without
        // costing the file.
        let truncated = node.extra_field == "partial";
        self.indent();

        self.mut_names.clear();
        collect_mutable_names(&node.children, &mut self.mut_names);
        self.slice_locals.clear();
        self.collect_slice_locals(&node.children);
        self.scaffold_locals.clear();
        self.collect_scaffold_locals(&node.children);
        // W625: len-taint is per-function; a name reused in the next function
        // must not inherit it.
        self.len_locals.clear();
        // #5162: string locals a test declares, scoped to the test.
        let mut test_string = Vec::new();
        for n in Self::collect_string_locals(&node.children) {
            if self.string_names.insert(n.clone()) {
                test_string.push(n);
            }
        }


        // Test-block bindings (`b0 = f(...);`) parse as StmtAssign, not
        // StmtLocal, so a verbatim assignment referenced an undeclared name in
        // Zig (the same defect the Verilog testbench had, gHashTag/t27#1894).
        // Emit the FIRST assignment to each plain identifier as a `const`
        // binding -- or `var` when the test reassigns the name later (a
        // `const` shadow made every reassignment "cannot assign to constant").
        // Later statements go through the normal path.
        let mut assign_counts: std::collections::HashMap<String, u32> =
            std::collections::HashMap::new();
        count_ident_assigns(&node.children, &mut assign_counts);
        let mut bound: std::collections::HashSet<String> = std::collections::HashSet::new();
        for stmt in &node.children {
            let fresh_binding = stmt.kind == NodeKind::StmtAssign
                && stmt.children.len() >= 2
                && stmt.children[0].kind == NodeKind::ExprIdentifier
                && !stmt.children[0].name.is_empty()
                && bound.insert(stmt.children[0].name.clone());
            let tuple_binding = stmt.kind == NodeKind::StmtAssign
                && stmt.children.len() >= 2
                && stmt.children[0].kind == NodeKind::ExprTuple
                && stmt.children[0]
                    .children
                    .iter()
                    .all(|e| e.kind == NodeKind::ExprIdentifier && !e.name.is_empty());
            if fresh_binding {
                let name = &stmt.children[0].name;
                let kw = if assign_counts.get(name).copied().unwrap_or(0) >= 2 {
                    "var"
                } else {
                    "const"
                };
                self.write_indent();
                self.write(&format!("{} {} = ", kw, Self::zig_ident(name)));
                self.gen_expr(&stmt.children[1]);
                self.write_line(";");
            } else if tuple_binding {
                // Zig destructuring needs a binding keyword per element:
                // `const n, const valid = f(...);` -- a verbatim `.{ n, valid } = ...`
                // is an invalid assignment target.
                let binds: Vec<String> = stmt.children[0]
                    .children
                    .iter()
                    .map(|e| {
                        bound.insert(e.name.clone());
                        if e.name == "_" {
                            "_".to_string()
                        } else if count_ident_refs(&node.children, &e.name) <= 1 {
                            // Bound but never read in this block: a named
                            // binding would be an "unused local constant".
                            "_".to_string()
                        } else {
                            format!("const {}", Self::zig_ident(&e.name))
                        }
                    })
                    .collect();
                self.write_indent();
                self.write(&binds.join(", "));
                self.write(" = ");
                self.gen_expr(&stmt.children[1]);
                self.write_line(";");
            } else {
                self.gen_stmt(stmt);
            }
        }

        // Emitted LAST, not first: Zig rejects `unreachable code` after an
        // early return, so the surviving prefix runs and the test then
        // reports SKIPPED rather than passed.
        if truncated {
            self.write_indent();
            self.write_line(&format!(
                "// test {} was NOT fully lowered -- assertions after the first",
                node.name
            ));
            self.write_indent();
            self.write_line("// unmodelled statement are absent from this body.");
            self.write_indent();
            self.write_line("return error.SkipZigTest;");
        }
        self.dedent();
        self.write_line("}");
        for n in &test_string {
            self.string_names.remove(n);
        }
    }

    pub(crate) fn gen_invariant_block(&mut self, node: &Node) {
        self.write_line("comptime {");

        self.indent();
        self.write_indent();
        self.write_line(&format!("// invariant: {}", node.name));

        for stmt in &node.children {
            self.gen_stmt(stmt);
        }

        if node.children.is_empty() || node.extra_field == "partial" {
            self.write_indent();
            // A comment, not @compileLog: @compileLog is a hard compile error
            // under `zig test` ("found compile log statement"), so the marker
            // must stay out of the compiled program.
            //
            // W635: this used to read "verified (no statements)". It is emitted
            // exactly when the clause BODY was discarded and nothing was
            // lowered -- so `verified` was a predicate on the compiler having
            // reached the end of the clause HEADER, not on the clause. 1,087 of
            // 6,148 invariants (18%) took this path, including
            // `ternary_mul_no_star`, the spec's own statement of the
            // multiplier-free property T2 is about. Skipping an unbounded
            // `forall` is a defensible language decision; reporting it as
            // verification is not. See T43/T44.
            self.write_line(&format!(
                "// invariant: {} NOT CHECKED -- body was not lowered (T43)",
                node.name
            ));
        }

        self.dedent();
        self.write_line("}");
    }

    pub(crate) fn gen_bench_block(&mut self, node: &Node) {
        // Convert bench block name to valid Zig identifier
        let fn_name = node.name.replace('-', "_");
        let fn_name = if fn_name.starts_with("bench_") {
            fn_name
        } else {
            format!("bench_{}", fn_name)
        };

        // W588: a bench block declared twice emits two functions with the same
        // name, and Zig rejects the file with "duplicate struct member name".
        // Same defect and same remedy as the duplicate TEST names in W568:
        // suffix repeats deterministically so the duplication stays visible and
        // every bench still emits.
        let seen = self.test_name_counts.entry(fn_name.clone()).or_insert(0);
        *seen += 1;
        let fn_name = if *seen == 1 {
            fn_name
        } else {
            format!("{}__dup{}", fn_name, *seen)
        };

        self.write_line(&format!("fn {}() void {{", fn_name));

        self.indent();
        self.write_indent();
        self.write_line(&format!("// bench: {}", node.name));

        // Same first-assignment-as-const lowering as gen_test_block: bench
        // bindings parse as StmtAssign and would reference undeclared names.
        let mut bound: std::collections::HashSet<String> = std::collections::HashSet::new();
        for stmt in &node.children {
            let fresh_binding = stmt.kind == NodeKind::StmtAssign
                && stmt.children.len() >= 2
                && stmt.children[0].kind == NodeKind::ExprIdentifier
                && !stmt.children[0].name.is_empty()
                && bound.insert(stmt.children[0].name.clone());
            let tuple_binding = stmt.kind == NodeKind::StmtAssign
                && stmt.children.len() >= 2
                && stmt.children[0].kind == NodeKind::ExprTuple
                && stmt.children[0]
                    .children
                    .iter()
                    .all(|e| e.kind == NodeKind::ExprIdentifier && !e.name.is_empty());
            if fresh_binding {
                self.write_indent();
                // W608: `_` is Zig's DISCARD, not a name. `let _ = f();` was
                // lowered to `const _ = f();`, which Zig rejects outright --
                // 31 sites across 5 specs plus the bare `_ = x;` form. The
                // discard spelling is the whole statement.
                if stmt.children[0].name == "_" {
                    // W730: the SPEC writes `_ = result;` by hand and it is
                    // correct Zig for a var assigned in a loop and never read.
                    // The generator then adds `_ = &result;` at the declaration
                    // (compiler.rs, `as_var` path), and THAT makes the author's
                    // line a "pointless discard of local variable". The spec is
                    // not wrong; the extra discard is. Drop ours by dropping
                    // theirs -- either one alone compiles, both do not.
                    if stmt.children[1].kind == NodeKind::ExprIdentifier
                        && self.discarded_by_ref.contains(&stmt.children[1].name)
                    {
                        continue;
                    }
                    self.write("_ = ");
                } else {
                    self.write(&format!("const {} = ", Self::zig_ident(&stmt.children[0].name)));
                }
                self.gen_expr(&stmt.children[1]);
                self.write_line(";");
            } else if tuple_binding {
                // Zig destructuring needs a binding keyword per element:
                // `const n, const valid = f(...);` -- a verbatim `.{ n, valid } = ...`
                // is an invalid assignment target.
                let binds: Vec<String> = stmt.children[0]
                    .children
                    .iter()
                    .map(|e| {
                        bound.insert(e.name.clone());
                        if e.name == "_" {
                            "_".to_string()
                        } else {
                            format!("const {}", Self::zig_ident(&e.name))
                        }
                    })
                    .collect();
                self.write_indent();
                self.write(&binds.join(", "));
                self.write(" = ");
                self.gen_expr(&stmt.children[1]);
                self.write_line(";");
            } else {
                self.gen_stmt(stmt);
            }
        }

        if node.children.is_empty() {
            self.write_indent();
            self.write_line("// TODO: implement benchmark");
        }

        self.dedent();
        self.write_line("}");
    }

    pub(crate) fn gen_stmt(&mut self, node: &Node) {
        match node.kind {
            NodeKind::ExprReturn => {
                self.write_indent();
                self.write("return ");
                if !node.children.is_empty() {
                    // W593: an array literal in RETURN position. `.{ s }` does
                    // not initialise a `[]f32` ("type '[]f32' does not support
                    // array initialization syntax"); the element type is in the
                    // signature, exactly as it is for a call argument (W571).
                    // A tuple return distributes over its element types.
                    let ret = self.current_return_type.clone();
                    let v = &node.children[0];
                    // W596: under a NAMED tuple return type, a positional tuple
                    // value must be written with its field names.
                    if let Some(fields) = Self::tuple_field_names(&ret) {
                        if v.kind == NodeKind::ExprTuple && v.children.len() == fields.len() {
                            self.write(".{ ");
                            for (i, (c, (n, ft))) in
                                v.children.iter().zip(fields.iter()).enumerate()
                            {
                                if i > 0 {
                                    self.write(", ");
                                }
                                self.write(&format!(".{} = ", Self::zig_ident(n)));
                                let elem = if c.kind == NodeKind::ExprArrayLiteral {
                                    Self::slice_element_type(&Self::t27_array_type_to_zig(ft))
                                } else {
                                    None
                                };
                                match elem {
                                    Some(t) => {
                                        self.write(&format!("@constCast(&[_]{}", t));
                                        self.gen_array_literal_braces(c);
                                        self.write(")");
                                    }
                                    None => self.gen_expr(c),
                                }
                            }
                            self.write(" }");
                            self.write_line(";");
                            return;
                        }
                    }
                    let elem_types = Self::return_slice_elements(&ret);
                    if let Some(elems) = elem_types {
                        if v.kind == NodeKind::ExprTuple
                            && v.children.len() == elems.len()
                        {
                            self.write(".{ ");
                            for (i, (c, t)) in
                                v.children.iter().zip(elems.iter()).enumerate()
                            {
                                if i > 0 {
                                    self.write(", ");
                                }
                                match (c.kind == NodeKind::ExprArrayLiteral, t) {
                                    (true, Some(t)) => {
                                        self.write(&format!("@constCast(&[_]{}", t));
                                        self.gen_array_literal_braces(c);
                                        self.write(")");
                                    }
                                    _ => self.gen_expr(c),
                                }
                            }
                            self.write(" }");
                            self.write_line(";");
                            return;
                        }
                        if v.kind == NodeKind::ExprArrayLiteral && elems.len() == 1 {
                            if let Some(t) = &elems[0] {
                                self.write(&format!("@constCast(&[_]{}", t));
                                self.gen_array_literal_braces(v);
                                self.write(")");
                                self.write_line(";");
                                return;
                            }
                        }
                    }
                    // W623: `return s.len;` under a `-> u32` signature.
                    if !self.gen_len_cast(v, &ret) {
                        self.gen_expr(v);
                    }
                }
                self.write_line(";");
            }
            NodeKind::StmtLocal => {
                self.write_indent();
                if node.name.is_empty() && !node.extra_field.is_empty() {
                    // Tuple-destructuring `let (s, d) = init`. Zig destructuring
                    // needs a binding keyword per element:
                    // `const s, const d = init;`.
                    // W596: destructuring a NAMED-tuple return. Zig cannot
                    // destructure a named struct, and the spec that made the
                    // return type named (because its other consumers access
                    // `.sin` / `.cos`) still destructures it here. The
                    // positional order IS the field order, so the binding
                    // lowers to one field access per name.
                    let named_fields = node
                        .children
                        .first()
                        .filter(|init| init.kind == NodeKind::ExprCall)
                        .and_then(|init| self.declared_fn_returns.get(&init.name))
                        .and_then(|ret| Self::tuple_field_names(ret));
                    if let Some(fields) = named_fields {
                        let names: Vec<&str> = node
                            .extra_field
                            .split(',')
                            .map(|s| s.trim())
                            .filter(|s| !s.is_empty())
                            .collect();
                        if names.len() == fields.len() {
                            let tmp = format!("__t{}", node.line);
                            self.write(&format!("const {} = ", tmp));
                            self.gen_expr(&node.children[0]);
                            self.write_line(";");
                            for (bind, (fname, _)) in names.iter().zip(fields.iter()) {
                                if *bind == "_" {
                                    continue;
                                }
                                self.write_indent();
                                self.write_line(&format!(
                                    "const {} = {}.{};",
                                    Self::zig_ident(bind),
                                    tmp,
                                    Self::zig_ident(fname)
                                ));
                            }
                            return;
                        }
                    }
                    let kw = if node.extra_mutable { "var" } else { "const" };
                    let binds: Vec<String> = node
                        .extra_field
                        .split(',')
                        .map(|s| s.trim())
                        .filter(|s| !s.is_empty())
                        .map(|s| {
                            if s == "_" {
                                // Zig: a discarded destructure element is a bare `_`,
                                // never `const _`.
                                "_".to_string()
                            } else {
                                format!("{} {}", kw, Self::zig_ident(s))
                            }
                        })
                        .collect();
                    self.write(&binds.join(", "));
                    if !node.children.is_empty() {
                        self.write(" = ");
                        self.gen_expr(&node.children[0]);
                    }
                    self.write_line(";");
                } else {
                    // A slice-typed local must be `var`: `&const_array` is
                    // `*const [N]T`, which coerces to `[]const T` but not to
                    // the mutable `[]T` most signatures declare.
                    // W608: `_` is Zig's DISCARD, not a binding name.
                    // `let _ = f();` lowered to `const _ = f();`, which Zig
                    // rejects outright -- 31 sites across 5 specs. The discard
                    // takes no keyword and no type annotation.
                    if node.name == "_" {
                        self.write("_ = ");
                        if let Some(init) = node.children.first() {
                            self.gen_expr(init);
                        }
                        self.write_line(";");
                        return;
                    }
                    let as_var = node.extra_mutable
                        || self.mut_names.contains(&node.name)
                        || self.slice_locals.contains_key(&node.name);
                    if as_var {
                        self.write("var ");
                    } else {
                        self.write("const ");
                    }
                    self.write(&Self::zig_ident(&self.renamed(&node.name)));
                    if !node.extra_type.is_empty() {
                        // W566: record the local's declared type for cast width inference.
                        self.zig_var_types
                            .insert(node.name.clone(), node.extra_type.clone());
                        self.write(&format!(": {}", Self::t27_array_type_to_zig(&node.extra_type)));
                    } else if as_var {
                        // An untyped mutable initialized with a bare integer
                        // literal would be comptime_int, which Zig rejects for
                        // `var`. Pin the default integer width (u64 only when
                        // the literal does not fit u32).
                        if let Some(lit_ty) = node
                            .children
                            .first()
                            .and_then(Self::zig_int_literal_default_type)
                        {
                            self.write(&format!(": {}", lit_ty));
                        }
                    }
                    if !node.children.is_empty() {
                        // The declared type is in hand here and the expression
                        // emitter two thousand lines down had to guess a width
                        // without it. Set for the initializer only, and cleared
                        // below, so nothing outside this declaration sees it.
                        self.zig_decl_int_ty = Self::zig_declared_int_type(&node.extra_type);
                        self.write(" = ");
                        // W572: a local bound to an array literal and later
                        // passed where a callee declares `[]T` must be a real
                        // `[_]T{ … }` array; `.{ … }` does not coerce to a
                        // slice. The element type comes from the callee.
                        // W585: the scaffold helper, resolved to a zero value
                        // of the type its consumer declares.
                        if let Some(ty) = self.scaffold_locals.get(&node.name).cloned() {
                            let is_scaffold = node.children[0].kind == NodeKind::ExprCall
                                && matches!(
                                    node.children[0].name.as_str(),
                                    "default_input" | "valid_input"
                                );
                            if is_scaffold {
                                // A non-optional pointer has no zero value in
                                // Zig ("Only nullable and allowzero pointers
                                // can be set to zero"), and a scaffold input of
                                // pointer type has no meaningful default at
                                // all -- the tests that use it assert only
                                // `result != undefined`.
                                // `std.mem.zeroes(T)` is the better value, but
                                // it is a COMPILE error for any type reachable
                                // from a non-optional pointer -- and a compile
                                // error kills the whole file, which is the
                                // thing this lowering exists to prevent.
                                // `undefined` always compiles, and the tests
                                // that use the scaffold constrain the value not
                                // at all: their assertion is
                                // `result != undefined`, which is trivially
                                // true. The type is still recorded, so the
                                // binding is correctly typed.
                                let _ = &ty;
                                self.write("undefined");
                                self.write_line(";");
                                if as_var {
                                    self.write_indent();
                                    self.write_line(&format!(
                                        "_ = &{};",
                                        Self::zig_ident(&node.name)
                                    ));
                                }
                                return;
                            }
                        }
                        let slice_elem = if node.children[0].kind == NodeKind::ExprArrayLiteral {
                            self.slice_locals.get(&node.name).cloned()
                        } else {
                            None
                        };
                        match slice_elem {
                            Some(t) => {
                                self.write(&format!("[_]{}", t));
                                let lit = node.children[0].clone();
                                self.gen_array_literal_braces(&lit);
                            }
                            None => {
                                // W624: `let n : u32 = s.len();`. Third of the
                                // five positions a length can reach a sized-int
                                // context; W623 closed two. See T20.
                                let lty = node.extra_type.clone();
                                let init = node.children[0].clone();
                                if self.gen_len_cast(&init, &lty) {
                                    // The cast fired, so the binding really is
                                    // `lty`. It must NOT carry taint onward.
                                    self.len_locals.remove(&node.name);
                                } else {
                                    // W625: no cast -- either untyped, or
                                    // declared `usize`. Either way the binding
                                    // is `usize` when its initializer is, and
                                    // the taint has to survive the `const`.
                                    if self.len_tainted_int_expr(&init) {
                                        self.len_locals.insert(node.name.clone());
                                    }
                                    self.gen_expr(&node.children[0]);
                                }
                            }
                        }
                    } else {
                        // Zig has no uninitialized declarations.
                        self.write(" = undefined");
                    }
                    self.zig_decl_int_ty = None;
                    self.write_line(";");
                    if as_var {
                        // Mutability is inferred fn-wide, but the same name may be
                        // declared in several branches and mutated in only one;
                        // Zig then errors "local variable is never mutated" on the
                        // others. `_ = &name;` is the canonical silencer and is a
                        // harmless extra use on genuinely mutated paths.
                        self.write_indent();
                        self.write_line(&format!("_ = &{};", Self::zig_ident(&self.renamed(&node.name))));
                        self.discarded_by_ref.insert(node.name.clone());
                    }
                }
            }
            NodeKind::StmtAssign => {
                // W730: `_ = name;` after `_ = &name;` is a POINTLESS DISCARD and
                // Zig rejects the file. The comment at the `_ = &name;` site called
                // it "a harmless extra use"; it is not. Suppress the second one --
                // the by-reference discard already satisfies the use check, and
                // dropping it instead would resurrect "never mutated" on the
                // branches that motivated it.
                if node.children.len() >= 2
                    && node.children[0].kind == NodeKind::ExprIdentifier
                    && node.children[0].name == "_"
                    && node.children[1].kind == NodeKind::ExprIdentifier
                    && self.discarded_by_ref.contains(&node.children[1].name)
                {
                    return;
                }
                self.write_indent();
                if node.children.len() >= 2 {
                    self.gen_expr(&node.children[0]);
                    self.write(&assign_op_text(&node.extra_op));
                    self.gen_expr(&node.children[1]);
                }
                self.write_line(";");
            }
            NodeKind::StmtIf => {
                self.gen_if_stmt(node);
            }
            NodeKind::StmtWhile => {
                self.gen_while_stmt(node);
            }
            NodeKind::StmtFor => {
                self.gen_for_stmt(node);
            }
            NodeKind::StmtForRange => {
                self.gen_for_range_stmt(node);
            }
            NodeKind::StmtBreak => {
                self.write_line("break;");
            }
            NodeKind::StmtContinue => {
                self.write_line("continue;");
            }
            NodeKind::StmtExpr => {
                // A statement that lowers to NOTHING must not become a bare
                // `;`. Zig has no empty statement -- it answers
                // "expected statement, found ';'" -- so one such line kills the
                // whole file, and every check inside it with it.
                //
                // Two source forms reach this arm rendering to nothing. A
                // `bench` block's prose body (`measure: ...`, `target: < 5000ns`)
                // arrives as a childless StmtExpr through gen_bench_block's
                // fallback. And `defer <call>;` in a test body arrives WITH a
                // child that gen_expr renders as nothing -- the parser keeps it
                // deliberately, because "a dropped `defer` silently removes a
                // release, a close or a free".
                //
                // Measured: 491 bare `;` lines across 81 generating specs.
                //
                // The remedy is the one the invariant path beside this already
                // uses (T43): say the body was not lowered rather than emit
                // something that claims to be a statement. The Verilog backend
                // does the same for benches. Zig was the only backend where a
                // bare `;` is not merely useless but fatal.
                let rendered = node
                    .children
                    .first()
                    .map(|c| self.render_expr(c))
                    .unwrap_or_default();
                if rendered.trim().is_empty() {
                    self.write_indent();
                    self.write_line(&format!(
                        "// NOT LOWERED: {} -- statement rendered to nothing (T43)",
                        Self::stmt_expr_label(node)
                    ));
                    return;
                }
                self.write_indent();
                self.write(&rendered);
                self.write_line(";");
            }
            _ => {
                // Fallback: treat as expression
                self.write_indent();
                self.gen_expr(node);
                self.write_line(";");
            }
        }
    }

    pub(crate) fn gen_if_stmt(&mut self, node: &Node) {
        // children[0] = condition, children[1] = then block, children[2] = optional else block
        self.write_indent();
        self.write("if (");
        if !node.children.is_empty() {
            self.gen_expr(&node.children[0]);
        }
        self.write_line(") {");

        self.indent();
        if node.children.len() > 1 {
            for stmt in &node.children[1].children {
                self.gen_stmt(stmt);
            }
        }
        self.dedent();

        if node.children.len() > 2 {
            let else_block = &node.children[2];
            // Check if this is an else-if chain
            if else_block.children.len() == 1 && else_block.children[0].kind == NodeKind::StmtIf {
                self.write_indent();
                self.write("} else ");
                // Generate inline (no indent prefix for the nested if)
                self.gen_if_stmt_inline(&else_block.children[0]);
            } else {
                self.write_indent();
                self.write_line("} else {");
                self.indent();
                for stmt in &else_block.children {
                    self.gen_stmt(stmt);
                }
                self.dedent();
                self.write_indent();
                self.write_line("}");
            }
        } else {
            self.write_indent();
            self.write_line("}");
        }
    }

    pub(crate) fn gen_if_stmt_inline(&mut self, node: &Node) {
        // Same as gen_if_stmt but without leading indent (for else if)
        self.write("if (");
        if !node.children.is_empty() {
            self.gen_expr(&node.children[0]);
        }
        self.write_line(") {");

        self.indent();
        if node.children.len() > 1 {
            for stmt in &node.children[1].children {
                self.gen_stmt(stmt);
            }
        }
        self.dedent();

        if node.children.len() > 2 {
            let else_block = &node.children[2];
            if else_block.children.len() == 1 && else_block.children[0].kind == NodeKind::StmtIf {
                self.write_indent();
                self.write("} else ");
                self.gen_if_stmt_inline(&else_block.children[0]);
            } else {
                self.write_indent();
                self.write_line("} else {");
                self.indent();
                for stmt in &else_block.children {
                    self.gen_stmt(stmt);
                }
                self.dedent();
                self.write_indent();
                self.write_line("}");
            }
        } else {
            self.write_indent();
            self.write_line("}");
        }
    }

    /// A statement written where Zig expects an expression: the continue
    /// expression of a `while ... : (...)`. Rendered without indent, without a
    /// trailing semicolon and without a newline.
    pub(crate) fn gen_expr_inline_stmt(&mut self, node: &Node) {
        // The continue expression arrives wrapped in whatever block node the
        // parser built for it, so unwrap a single-child container first.
        let n = unwrap_single(node);
        if n.kind == NodeKind::StmtAssign && n.children.len() >= 2 {
            self.gen_expr(&n.children[0]);
            self.write(&assign_op_text(&n.extra_op));
            self.gen_expr(&n.children[1]);
        } else {
            self.gen_expr(n);
        }
    }

    pub(crate) fn gen_while_stmt(&mut self, node: &Node) {
        // `while (cond) : (step) { body }` parses to THREE children -- the
        // condition, the continue expression, and the body -- and this function
        // read children[1] as the body and never looked at children[2]. So the
        // step became the entire loop body and the real body was dropped:
        //
        //     while (i < corpus.len) : (i += 1) {
        //         scores[i] = compute_similarity(...);
        //     }
        //
        // emitted `while (i < corpus.len) { i += 1; }` -- a loop that advances
        // a counter and computes nothing, in Zig that compiles clean.
        //
        // The body is the LAST child, which is the rule `gen_for_stmt` already
        // uses for the same shape.
        self.write_indent();
        self.write("while (");
        if !node.children.is_empty() {
            self.gen_expr(&node.children[0]);
        }
        self.write(")");
        let body_idx = node.children.len().saturating_sub(1);
        if body_idx > 1 {
            self.write(" : (");
            self.gen_expr_inline_stmt(&node.children[1]);
            self.write(")");
        }
        self.write_line(" {");

        self.indent();
        if node.children.len() > 1 {
            for stmt in &node.children[body_idx].children {
                self.gen_stmt(stmt);
            }
        }
        self.dedent();
        self.write_indent();
        self.write_line("}");
    }

    pub(crate) fn gen_for_stmt(&mut self, node: &Node) {
        self.write_indent();
        self.write("for (");

        // Iterables are children[0..n-1], last child is the body block
        let body_idx = node.children.len().saturating_sub(1);
        for (i, child) in node.children.iter().enumerate() {
            if i == body_idx {
                break; // body block
            }
            if i > 0 {
                self.write(", ");
            }
            self.gen_expr(child);
        }
        self.write(")");

        // Capture variables from params
        if !node.params.is_empty() {
            self.write(" |");
            for (i, (name, _)) in node.params.iter().enumerate() {
                if i > 0 {
                    self.write(", ");
                }
                self.write(name);
            }
            self.write("|");
        }

        self.write_line(" {");

        self.indent();
        if !node.children.is_empty() {
            for stmt in &node.children[body_idx].children {
                self.gen_stmt(stmt);
            }
        }
        self.dedent();
        self.write_indent();
        self.write_line("}");
    }

    pub(crate) fn gen_for_range_stmt(&mut self, node: &Node) {
        self.write_indent();
        // children[0] is the range START expression; the old emitter wrote
        // the LOOP VARIABLE there (`for (i..10) |i|`) -- an undeclared
        // identifier in Zig for any range not starting at the variable name.
        self.write("for (");
        if node.children.len() >= 2 {
            self.gen_expr(&node.children[0]);
            self.write("..");
            self.gen_expr(&node.children[1]);
            self.write(") |");
            self.write(&Self::zig_ident(&node.name));
            self.write("|");
        }
        self.write_line(" {");
        self.indent();
        if node.children.len() > 2 {
            for stmt in &node.children[2].children {
                self.gen_stmt(stmt);
            }
        }
        self.dedent();
        self.write_indent();
        self.write_line("}");
    }

    pub(crate) fn gen_expr_maybe_paren(&mut self, node: &Node) {
        if node.kind == NodeKind::ExprBinary {
            self.write("(");
            self.gen_expr(node);
            self.write(")");
        } else {
            self.gen_expr(node);
        }
    }

    pub(crate) fn gen_expr(&mut self, node: &Node) {
        match node.kind {
            NodeKind::ExprLiteral => {
                // The lexer strips the surrounding quotes and stores the raw
                // text, tagging the node `extra_kind == "string"`. Writing the
                // value back unquoted turned every string literal into a bare
                // identifier: `const x = "world"` emitted `const x = world;`,
                // and `name == "Digilent Arty A7-35T"` became a run of
                // identifiers. That is a large share of the
                // `use of undeclared identifier` class measured in W560.
                if node.extra_kind == "string" {
                    // The lexer UNESCAPES as it reads, so `"a\nb"` in a spec
                    // arrives here holding a real newline. Writing that back
                    // between quotes produced "string literal contains invalid
                    // byte: '\n'" -- a Zig string literal cannot span lines.
                    // 154 escape sequences across 19 specs. The W576 lexer
                    // conformance table records the unescaping as a boundary,
                    // which is how this was found.
                    self.write(&format!("\"{}\"", Self::zig_escape(&node.value)));
                } else {
                    self.write(&node.value);
                }
            }
            NodeKind::ExprIdentifier => {
                // W735: a shadowing parameter carries its rename into the body.
                let nm = self
                    .param_renames
                    .get(&node.name)
                    .cloned()
                    .unwrap_or_else(|| node.name.clone());
                self.write(&Self::zig_ident(&nm));
            }
            NodeKind::ExprEnumValue => {
                self.write(".");
                self.write(&node.name);
            }
            NodeKind::ExprCall => {
                // W572: a method call whose receiver could not be folded into
                // the name keeps it as children[0].
                if node.extra_kind == "method" && !node.children.is_empty() {
                    self.gen_expr_maybe_paren(&node.children[0]);
                    if node.name == "len" && node.children.len() == 1 {
                        self.write(".len");
                        return;
                    }
                    self.write(&format!(".{}(", Self::zig_ident(&node.name)));
                    for (i, arg) in node.children.iter().skip(1).enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        self.gen_expr(arg);
                    }
                    self.write(")");
                    return;
                }

                // W570: `x.len()` and `len(x)`. Zig exposes a slice length as
                // the FIELD `.len`, so the call form emitted `a.len()` and
                // failed. 1,356 method calls and 318 free calls across 51
                // specs.
                if node.children.is_empty() && node.name.ends_with(".len") {
                    self.write(&Self::zig_ident(&node.name));
                    return;
                }
                if node.name == "len"
                    && node.children.len() == 1
                    && !self.declared_fns.contains("len")
                {
                    self.gen_expr_maybe_paren(&node.children[0]);
                    self.write(".len");
                    return;
                }

                // W570: the TYPED spellings of the math builtins and of an
                // integer cast. `cast_i8(` alone appears 1,100 times and is
                // defined nowhere in the corpus; `abs_f32`/`abs_f64`/`abs_i16`
                // 39 times. Guarded by declared_fns like the bare forms.
                if !self.declared_fns.contains(&node.name) && node.children.len() == 1 {
                    if let Some(sized) = node.name.strip_prefix("abs_") {
                        if Self::is_numeric_type_suffix(sized) {
                            self.write("@abs(");
                            self.gen_expr(&node.children[0]);
                            self.write(")");
                            return;
                        }
                    }
                    if let Some(target) = node.name.strip_prefix("cast_") {
                        // Integers only: a float cast needs @floatCast or
                        // @intFromFloat, and guessing between them would be a
                        // silent semantic choice.
                        if is_integer_type_suffix(target) {
                            self.write(&format!("@as({}, @intCast(", target));
                            self.gen_expr(&node.children[0]);
                            self.write("))");
                            return;
                        }
                    }
                }

                // Zig spells these as builtins. Specs call them bare -- `abs(`
                // appears 425 times, `sqrt(` 111, `floor(` 99, `round(` 92 --
                // and emitting the bare name gives
                // "use of undeclared identifier 'abs'". Guarded by
                // declared_fns so a spec's own `fn max(...)` still wins.
                if !self.declared_fns.contains(&node.name) {
                    let builtin = match node.name.as_str() {
                        "abs" => Some("@abs"),
                        "sqrt" => Some("@sqrt"),
                        "floor" => Some("@floor"),
                        "ceil" => Some("@ceil"),
                        "round" => Some("@round"),
                        "min" => Some("@min"),
                        "max" => Some("@max"),
                        _ => None,
                    };
                    if let Some(b) = builtin {
                        self.write(b);
                        self.write("(");
                        for (i, arg) in node.children.iter().enumerate() {
                            if i > 0 {
                                self.write(", ");
                            }
                            self.gen_expr(arg);
                        }
                        self.write(")");
                        return;
                    }
                }
                if node.name == "@compileAssert" || node.name == "assert" {
                    if !node.children.is_empty() {
                        // @compileError fires whenever the branch is ANALYZED,
                        // so a runtime-condition assert made every generated
                        // file fail `zig test` at compile time. @panic is the
                        // honest runtime failure and still dies at comptime
                        // when the condition folds to false.
                        let msg = node
                            .children
                            .get(1)
                            .map(|m| m.value.trim_matches('"').replace('\\', "").replace('"', ""))
                            .unwrap_or_else(|| "assertion failed".to_string());
                        // W599: a failing assertion used to say only "assertion
                        // failed". Finding W598's swapped sin/cos took a probe
                        // program written by hand, because the panic reported
                        // the FACT of failure and never the values -- and a
                        // swap is invisible in any report that omits them.
                        // When the condition compares printable operands, print
                        // them. The operands are re-evaluated inside the failure
                        // branch: `then` clauses are pure, and the branch only
                        // runs once, immediately before the process dies.
                        let mut cmps: Vec<&Node> = Vec::new();
                        Self::assert_comparisons(&node.children[0], &mut cmps);
                        // Beyond a handful the output stops being a diagnostic
                        // and starts being a dump; and the rendered text must
                        // not itself be enormous.
                        let cmps: Vec<&Node> = cmps.into_iter().take(4).collect();
                        let mut fmt = String::new();
                        let mut args = String::new();
                        let mut shown: Vec<String> = Vec::new();
                        for c in &cmps {
                            for side in 0..2 {
                                // A literal's text already IS its value, and
                                // `0.01 = 0.01` is noise; so is the same name
                                // twice, which `g > lo && g < hi` would give.
                                if c.children[side].kind == NodeKind::ExprLiteral {
                                    continue;
                                }
                                let t = self.render_expr(&c.children[side]);
                                if t.len() > 120 || shown.contains(&t) {
                                    continue;
                                }
                                // W739: `undefined` has no type, so `{any}` on it
                                // is `unable to format type '@TypeOf(undefined)'`
                                // -- and that error fires BEFORE the
                                // `@compileError("not yet implemented")` in the
                                // body it is testing. 101 unwritten specs were
                                // counted as the corpus's second-largest CODEGEN
                                // defect class because of this one operand
                                // (T274). Printing it says nothing anyway: the
                                // value is the absence of a value.
                                if t.trim() == "undefined" {
                                    continue;
                                }
                                fmt.push_str(&format!(
                                    "\\n    {} = {{any}}",
                                    Self::escape_for_fmt(&t)
                                ));
                                if !args.is_empty() {
                                    args.push_str(", ");
                                }
                                args.push_str(&t);
                                shown.push(t);
                            }
                        }
                        self.write("if (!(");
                        self.gen_expr(&node.children[0]);
                        if args.is_empty() {
                            self.write(&format!(")) @panic(\"{}\")", msg));
                        } else {
                            self.write(&format!(
                                ")) __t27_assert_fail(\"\\n  {}:{}\\n\", .{{ {} }})",
                                Self::escape_for_fmt(&msg),
                                fmt,
                                args
                            ));
                        }
                    }
                } else if node.name == "gf16_encode_f32" {
                    self.write("gf16_encode_f32(");
                    for (i, arg) in node.children.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        self.gen_expr(arg);
                    }
                    self.write(")");
                } else if node.name == "gf16_decode_f32" {
                    self.write("gf16_decode_f32(");
                    for (i, arg) in node.children.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        self.gen_expr(arg);
                    }
                    self.write(")");
                } else if node.name == "gf16_extract_sign"
                    || node.name == "gf16_extract_exponent"
                    || node.name == "gf16_extract_mantissa"
                {
                    self.write(&node.name);
                    self.write("(");
                    for (i, arg) in node.children.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        self.gen_expr(arg);
                    }
                    self.write(")");
                } else {
                    // A scoped callee (`TernaryWeight::minus()`) needs the same
                    // `::` -> `.` rewrite the identifier path gets.
                    self.write(&Self::zig_ident(&node.name));
                    self.write("(");
                    // W571: an array-literal argument where the callee declares
                    // a SLICE. `.{ 0, 0, 0, 0 }` coerces to `[4]i32` but not to
                    // `[]i32` ("expected type '[]i32', found 'struct { comptime
                    // T = 0, ... }'"), and only the callee's signature says what
                    // the element type is.
                    let param_types = self.declared_fn_params.get(&node.name).cloned();
                    for (i, arg) in node.children.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        let elem = if arg.kind == NodeKind::ExprArrayLiteral {
                            param_types
                                .as_ref()
                                .and_then(|ps| ps.get(i))
                                .map(|ty| Self::t27_array_type_to_zig(ty))
                                .and_then(|ty| Self::slice_element_type(&ty))
                        } else {
                            None
                        };
                        // A local materialised as `[_]T{ … }` is passed by
                        // reference; that is what makes it a slice.
                        let by_ref = arg.kind == NodeKind::ExprIdentifier
                            && self.slice_locals.contains_key(&arg.name)
                            && param_types
                                .as_ref()
                                .and_then(|ps| ps.get(i))
                                .map(|ty| {
                                    Self::slice_element_type(&Self::t27_array_type_to_zig(ty))
                                        .is_some()
                                })
                                .unwrap_or(false);
                        match elem {
                            Some(t) => {
                                // `&[_]T{ … }` is `*const [N]T`, which coerces
                                // to `[]const T` but not to the mutable `[]T`
                                // most signatures declare. A literal argument
                                // has no addressable `var` to point at, so the
                                // const-ness is cast away explicitly.
                                self.write(&format!("@constCast(&[_]{}", t));
                                self.gen_array_literal_braces(arg);
                                self.write(")");
                            }
                            None if by_ref => {
                                self.write("&");
                                self.gen_expr(arg);
                            }
                            None => {
                                // W623: `f(line, kw_pos + keyword.len)` where the
                                // callee declares `idx: u32`.
                                let pty = param_types
                                    .as_ref()
                                    .and_then(|ps| ps.get(i))
                                    .cloned()
                                    .unwrap_or_default();
                                if !self.gen_len_cast(arg, &pty) {
                                    self.gen_expr(arg);
                                }
                            }
                        }
                    }
                    self.write(")");
                }
            }
            NodeKind::ExprBinary => {
                if node.children.len() >= 2 {
                    let op = node.extra_op.as_str();
                    // Zig has no `==` for slices. Once W562 started emitting
                    // string literals with their quotes, `name == "clk"` began
                    // failing with "cannot compare strings with ==". When either
                    // side is a string literal the comparison is a string
                    // comparison, so lower it to std.mem.eql.
                    let is_str = |n: &Node| {
                        n.kind == NodeKind::ExprLiteral && n.extra_kind == "string"
                    };
                    // ... and when neither side is a literal but one names a
                    // field the spec DECLARED as a string (`a.name == b.name`),
                    // which the literal test alone could not see.
                    if matches!(op, "==" | "!=")
                        && (is_str(&node.children[0])
                            || is_str(&node.children[1])
                            || self.is_string_typed(&node.children[0])
                            || self.is_string_typed(&node.children[1]))
                    {
                        if op == "!=" {
                            self.write("!");
                        }
                        self.write("std.mem.eql(u8, ");
                        self.gen_expr(&node.children[0]);
                        self.write(", ");
                        self.gen_expr(&node.children[1]);
                        self.write(")");
                        return;
                    }
                    // Zig has no ordering on enums either. When a side is a
                    // variant of an enum this spec declares (`BitWidth::Int4`),
                    // compare the tags.
                    if matches!(op, "<" | ">" | "<=" | ">=")
                        && (self.is_enum_variant(&node.children[0])
                            || self.is_enum_variant(&node.children[1]))
                    {
                        self.write("@intFromEnum(");
                        self.gen_expr(&node.children[0]);
                        self.write(&format!(") {} @intFromEnum(", op));
                        self.gen_expr(&node.children[1]);
                        self.write(")");
                        return;
                    }
                    // W593: Zig refuses `/` on SIGNED integers -- the rounding
                    // mode must be explicit ("signed integers must use
                    // @divTrunc, @divFloor or @divExact"). 218 division sites
                    // in the corpus. `@divTrunc` is C's and Rust's semantics,
                    // which is what the specs assume.
                    if op == "/"
                        && (self.is_signed_int_expr(&node.children[0])
                            || self.is_signed_int_expr(&node.children[1]))
                        && !self.is_float_expr(&node.children[0])
                        && !self.is_float_expr(&node.children[1])
                    {
                        self.write("@divTrunc(");
                        self.gen_expr(&node.children[0]);
                        self.write(", ");
                        self.gen_expr(&node.children[1]);
                        self.write(")");
                        return;
                    }
                    // Zig shift RHS must be Log2(LHS-width)-typed (u5 for u32);
                    // a runtime u32/usize amount needs @intCast, and a bare
                    // integer-literal LHS (comptime_int) needs a pinned width
                    // once the amount is not comptime-known. Literal amounts
                    // are left untouched so existing gens stay byte-identical.
                    let shift_runtime_rhs = matches!(op, "<<" | ">>")
                        && !matches!(node.children[1].kind, NodeKind::ExprLiteral);
                    if shift_runtime_rhs {
                        // The declaration's own type first; the literal's
                        // magnitude only when there is nothing better. A
                        // declared width beats an inferred one -- the same rule
                        // `zig_int_literal_default_type` already applies to a
                        // literal's SUFFIX, applied one level out.
                        let declared = self
                            .zig_decl_int_ty
                            .clone()
                            .filter(|_| matches!(node.children[0].kind, NodeKind::ExprLiteral))
                            .filter(|_| node.children[0].extra_type.is_empty());
                        let pinned = declared
                            .or_else(|| Self::zig_int_literal_default_type(&node.children[0]).map(str::to_string));
                        if let Some(ty) = pinned {
                            self.write(&format!("@as({}, ", ty));
                            self.gen_expr_maybe_paren(&node.children[0]);
                            self.write(")");
                        } else {
                            self.gen_expr_maybe_paren(&node.children[0]);
                        }
                        self.write(&format!(" {} ", op));
                        self.write("@intCast(");
                        self.gen_expr(&node.children[1]);
                        self.write(")");
                    } else {
                        self.gen_expr_maybe_paren(&node.children[0]);
                        self.write(&format!(" {} ", op));
                        self.gen_expr_maybe_paren(&node.children[1]);
                    }
                }
            }
            NodeKind::ExprUnary => {
                self.write(&node.extra_op);
                if !node.children.is_empty() {
                    self.gen_expr(&node.children[0]);
                }
            }
            NodeKind::ExprFieldAccess => {
                // children[0] is the base expression
                if !node.children.is_empty() {
                    self.gen_expr(&node.children[0]);
                }
                self.write(".");
                if node.name.chars().all(|c| c.is_ascii_digit()) {
                    // Tuple index: Zig tuple fields are named "0"/"1"/...,
                    // reachable only through the @"" identifier syntax.
                    self.write(&format!("@\"{}\"", node.name));
                } else {
                    self.write(&node.name);
                }
            }
            NodeKind::ExprIndex => {
                // children[0] = base, children[1] = index
                // W605: a slice carries a third child (the end) and lowers to
                // Zig's `[a..b]` -- the same half-open range the source means.
                if node.extra_op == "slice" && node.children.len() >= 3 {
                    self.gen_expr(&node.children[0]);
                    self.write("[");
                    self.gen_expr(&node.children[1]);
                    self.write("..");
                    self.gen_expr(&node.children[2]);
                    self.write("]");
                } else if node.children.len() >= 2 {
                    self.gen_expr(&node.children[0]);
                    self.write("[");
                    self.gen_expr(&node.children[1]);
                    self.write("]");
                }
            }
            NodeKind::ExprSwitch => {
                self.write("switch (");
                if !node.children.is_empty() {
                    self.gen_expr(&node.children[0]);
                }
                self.write_line(") {");

                self.indent();
                for case_node in &node.children[1..] {
                    if case_node.kind == NodeKind::ConstDecl {
                        self.write_indent();
                        if !case_node.name.is_empty() && case_node.name != "else" {
                            // Don't prefix with '.' if the arm is a numeric literal or negative number
                            let is_numeric = case_node
                                .name
                                .starts_with(|c: char| c.is_ascii_digit())
                                || (case_node.name.starts_with('-') && case_node.name.len() > 1);
                            if is_numeric {
                                self.write(&case_node.name);
                            } else {
                                self.write(&format!(".{}", case_node.name));
                            }
                        } else {
                            self.write("else");
                        }
                        self.write(" => ");
                        if !case_node.children.is_empty() {
                            self.gen_expr(&case_node.children[0]);
                        }
                        self.write_line(",");
                    }
                }
                self.dedent();
                self.write_indent();
                self.write("}");
            }
            NodeKind::ExprIf => {
                // children[0] = cond, children[1] = then, children[2] = else (optional)
                self.write("if (");
                if !node.children.is_empty() {
                    self.gen_expr(&node.children[0]);
                }
                self.write(") ");
                if node.children.len() > 1 {
                    self.gen_expr(&node.children[1]);
                }
                if node.children.len() > 2 {
                    self.write(" else ");
                    self.gen_expr(&node.children[2]);
                }
            }
            NodeKind::ExprArrayLiteral => {
                // Real element CHILDREN win when the parser captured them --
                // `[N]T{ a, b }` and the bare `[a, b]` both carry them, and
                // reading extra_size instead emitted the array's DIMENSION as
                // its only element (`[4]u16{1,2,3}` -> `.{ 4 }`).
                if !node.children.is_empty() {
                    self.write(".{ ");
                    for (i, elem) in node.children.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        self.gen_expr(elem);
                    }
                    self.write(" }");
                    return;
                }

                // Otherwise the parser stored the literal's ELEMENT TEXT in
                // extra_size ("1,2,3" for a list, "0;4" for a repeat).
                // Emit Zig anonymous-list forms, which coerce to the typed
                // array target: `.{ e1, e2, .. }` and `.{ v } ** n`.
                let txt = node.extra_size.trim().to_string();
                // No children and no element text is the EMPTY literal. Left
                // to the comma-splitting path below it emitted `.{  }` with a
                // phantom element.
                if txt.is_empty() {
                    self.write(".{}");
                    return;
                }
                if let Some((val, count)) = txt.rsplit_once(';') {
                    self.write(&format!(".{{ {} }} ** {}", val.trim(), count.trim()));
                } else {
                    // Split on TOP-LEVEL commas only -- elements may be calls
                    // with their own commas.
                    let mut elems: Vec<String> = Vec::new();
                    let mut depth = 0i32;
                    let mut cur = String::new();
                    for ch in txt.chars() {
                        match ch {
                            '(' | '[' => {
                                depth += 1;
                                cur.push(ch);
                            }
                            ')' | ']' => {
                                depth -= 1;
                                cur.push(ch);
                            }
                            ',' if depth == 0 => {
                                elems.push(cur.trim().to_string());
                                cur.clear();
                            }
                            _ => cur.push(ch),
                        }
                    }
                    if !cur.trim().is_empty() {
                        elems.push(cur.trim().to_string());
                    }
                    self.write(&format!(".{{ {} }}", elems.join(", ")));
                }
            }
            NodeKind::ExprStructLit => {
                // An anonymous struct carries no type name and MUST keep the
                // leading dot: `.{ .x = 1 }`. Writing an empty name produced
                // `{ .x = 1 }`, which is a block, not a value.
                if node.name.is_empty() {
                    self.write(".");
                } else {
                    self.write(&node.name);
                }
                self.write("{ ");
                for (i, field) in node.children.iter().enumerate() {
                    if i > 0 {
                        self.write(", ");
                    }
                    self.write(&format!(".{} = ", field.name));
                    if !field.children.is_empty() {
                        // W609: an array literal assigned to a SLICE-typed field
                        // needs the same lowering W607 gave slice RETURNS --
                        // `.{ a, b }` is an anonymous struct and Zig will not
                        // coerce it to `[]T`. `&[_]T{...}` is `*const [N]T`, so
                        // the mutable `[]T` that most fields declare needs
                        // @constCast as well.
                        let slice_elem = self
                            .struct_field_types
                            .get(&(node.name.clone(), field.name.clone()))
                            .map(|t| Self::t27_array_type_to_zig(t))
                            .and_then(|t| Self::slice_element_type(&t));
                        let is_array_lit =
                            field.children[0].kind == NodeKind::ExprArrayLiteral;
                        match (slice_elem, is_array_lit) {
                            (Some(elem), true) => {
                                // W609: the REPEAT form `[v; n]` is stored as
                                // element text `v;n` and `gen_array_literal_braces`
                                // splits on commas only, so it emitted the raw
                                // `{ 0;21 }`. Zig spells it `[_]T{v} ** n`.
                                // Caught by the corpus check, not by reasoning.
                                let lit = &field.children[0];
                                let repeat = if lit.children.is_empty() {
                                    lit.extra_size
                                        .trim()
                                        .rsplit_once(';')
                                        .map(|(v, n)| (v.trim().to_string(), n.trim().to_string()))
                                } else {
                                    None
                                };
                                match repeat {
                                    Some((v, n)) => self.write(&format!(
                                        "@constCast(&[_]{}{{ {} }} ** {})",
                                        elem, v, n
                                    )),
                                    None => {
                                        self.write(&format!("@constCast(&[_]{}", elem));
                                        self.gen_array_literal_braces(lit);
                                        self.write(")");
                                    }
                                }
                            }
                            _ => {
                                // W624: `Box { n: s.len() }` where the field
                                // declares a sized int. The W623 fix covered
                                // return and argument position only, because
                                // those are the two the corpus happened to
                                // exercise -- the same population-selection
                                // trap T16 names. Measured by probe, not by
                                // reading the corpus. See T20.
                                let fty = self
                                    .struct_field_types
                                    .get(&(node.name.clone(), field.name.clone()))
                                    .cloned()
                                    .unwrap_or_default();
                                if !self.gen_len_cast(&field.children[0], &fty) {
                                    self.gen_expr(&field.children[0]);
                                }
                            }
                        }
                    }
                }
                self.write(" }");
            }
            NodeKind::ExprCast => {
                if !node.children.is_empty() {
                    let target = node
                        .extra_type
                        .split('[')
                        .next()
                        .unwrap_or("")
                        .trim()
                        .to_string();
                    // MERGE W592+W566: floats keep their dedicated
                    // builtins; integer narrowing lowers to @truncate.
                    let target_is_float = matches!(target.as_str(), "f16" | "f32" | "f64");
                    let src_is_float = self.is_float_expr(&node.children[0]);
                    let builtin = if target_is_float || src_is_float {
                        match (target_is_float, src_is_float) {
                            (true, true) => "@floatCast",
                            (true, false) => "@floatFromInt",
                            (false, true) => "@intFromFloat",
                            (false, false) => unreachable!(),
                        }
                    } else {
                        let target_bits = Self::zig_uint_bits(&target);
                        let src_bits = self.zig_expr_uint_bits(&node.children[0]);
                        let narrowing = match (src_bits, target_bits) {
                            (Some(s), Some(t)) => s > t,
                            _ => false,
                        };
                        if narrowing { "@truncate" } else { "@intCast" }
                    };
                    self.write(&format!("@as({}, {}(", target, builtin));
                    self.gen_expr(&node.children[0]);
                    self.write("))");
                }
            }
            NodeKind::ExprTuple => {
                // Zig anonymous tuple value: `(e0, e1)` -> `.{ e0, e1 }`.
                self.write(".{ ");
                for (i, elem) in node.children.iter().enumerate() {
                    if i > 0 {
                        self.write(", ");
                    }
                    self.gen_expr(elem);
                }
                self.write(" }");
            }
            _ => {}
        }
    }
}
