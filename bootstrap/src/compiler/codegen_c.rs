use super::*;

// ============================================================================
// C Code Generator
// ============================================================================

pub struct CCodegen {
    pub(crate) output: String,
    pub(crate) indent: u32,
    pub(crate) module_name: String,
    /// Function name -> t27 return type, used to resolve tuple element types at
    /// a `let (a, b) = call()` destructuring site.
    pub(crate) fn_return_types: std::collections::HashMap<String, String>,
    /// Function name -> declared t27 parameter types. A scaffold binding has no
    /// type of its own; its consumer's parameter is declared, so the type is
    /// recoverable from the use. Zig has done this since W585.
    pub(crate) fn_param_types: std::collections::HashMap<String, Vec<String>>,
    /// Enums this module declares, each with its variant names UPPER-CASED.
    /// `Trit.pos` and `TokenKind::KwFn` are both ENUM MEMBERS, and C has
    /// neither `Type.member` nor `Type::member`: the constant `gen_c_enum`
    /// emits is `{TYPE}_{MEMBER}`. The variants are kept, not just the type
    /// names, so a member the enum does NOT declare stays loud instead of
    /// being lowered into a constant that was never emitted.
    pub(crate) c_enum_variants: std::collections::HashMap<String, std::collections::HashSet<String>>,
    /// Scaffold binding name -> the C type recovered for it.
    pub(crate) scaffold_locals_c: std::collections::HashMap<String, String>,
    /// t27 tuple return type of the function currently being emitted, so an
    /// `ExprTuple` in a `return` can be cast to the right C compound-literal type.
    pub(crate) current_ret_tuple_type: Option<String>,
    /// C struct typedef name of the current function's [T; N] return type,
    /// so a returned array literal can be cast to the right compound literal.
    pub(crate) current_ret_array_type: Option<String>,
    /// Type names this module actually DECLARES: structs and enums. A lowering
    /// that names a type is only safe if the header carries that type.
    pub(crate) c_declared_type_names: std::collections::HashSet<String>,
    /// (struct, field) -> the field's t27 type. A struct-literal field whose
    /// declared type is a slice takes the compound-literal cast, exactly as a
    /// call argument does; without it a brace list initialises a pointer.
    pub(crate) c_struct_field_types: std::collections::HashMap<(String, String), String>,
    /// Emitting the operand of a `return`. A compound literal there is a
    /// block-scoped object, so the cast is refused (#3445).
    pub(crate) c_in_return: bool,
    /// Identifiers (params + annotated locals) declared `string` in the item
    /// being emitted: `s.len` on one of them is `strlen(s)`, in both spellings.
    pub(crate) string_typed_names: std::collections::HashSet<String>,
    /// Identifiers (params + locals) declared `*T` in the item being emitted:
    /// a field access on them is `->`, not `.`. C is the only backend that
    /// distinguishes the two, and 152 sites reached it with a dot.
    pub(crate) pointer_typed_names: std::collections::HashSet<String>,
    /// Identifiers (params + locals) of [T; N] struct type in the item being
    /// emitted: indexing them must go through the .v member.
    pub(crate) array_typed_names: std::collections::HashSet<String>,
    /// Module const name -> literal value text, used to canonicalize [T; N]
    /// sizes ([u32; MAX_METRICS] and [u32; 16] must be the SAME struct type;
    /// C typing is nominal).
    pub(crate) const_defs: std::collections::HashMap<String, String>,
    pub(crate) local_tuple_counter: u32,
}

/// The integer width suffix of a typed builtin -- `cast_i8`, `abs_i16`.
///
/// A free function rather than a method: `gen-zig` has recognised these since
/// W570 and `gen-c` learned it in #3497, and a second copy is how one backend
/// grows a spelling the other refuses.
pub(crate) fn is_integer_type_suffix(t: &str) -> bool {
    matches!(
        t,
        "i8" | "i16" | "i32" | "i64" | "isize" | "u8" | "u16" | "u32" | "u64" | "usize"
    )
}

impl CCodegen {
    pub fn new() -> Self {
        Self {
            output: String::new(),
            indent: 0,
            module_name: String::new(),
            fn_return_types: std::collections::HashMap::new(),
            fn_param_types: std::collections::HashMap::new(),
            c_enum_variants: std::collections::HashMap::new(),
            scaffold_locals_c: std::collections::HashMap::new(),
            current_ret_tuple_type: None,
            current_ret_array_type: None,
            c_declared_type_names: std::collections::HashSet::new(),
            c_struct_field_types: std::collections::HashMap::new(),
            c_in_return: false,
            string_typed_names: std::collections::HashSet::new(),
            pointer_typed_names: std::collections::HashSet::new(),
            array_typed_names: std::collections::HashSet::new(),
            const_defs: std::collections::HashMap::new(),
            local_tuple_counter: 0,
        }
    }

    /// Map a t27 array type `[T; N]` to (typedef name, element C type, size
    /// text). C cannot return arrays by value, so [T; N] lowers uniformly to
    /// a by-value struct `typedef struct { T v[N]; } t27_arr_T_N;` -- params,
    /// returns, locals, literals and indexing all move together (t27#1944).
    pub(crate) fn c_array_info(ty: &str) -> Option<(String, String, String)> {
        let t = ty.trim();
        if !t.starts_with('[') || !t.contains(';') {
            return None;
        }
        let bracket_end = t.rfind(']')?;
        if bracket_end <= 1 {
            return None;
        }
        let inner = &t[1..bracket_end];
        // W584: split on the semicolon at bracket depth ZERO. `find(';')` took
        // the first one, so a NESTED array `[[u8; 16]; 16]` split as
        // elem=`[u8` / size=`16]; 16` and the typedef came out as
        // `typedef struct { [u8 v[16];16]; } ...` -- not C. 70 headers.
        let mut depth = 0i32;
        let mut semi = None;
        for (i, ch) in inner.char_indices() {
            match ch {
                '[' | '(' => depth += 1,
                ']' | ')' => depth -= 1,
                ';' if depth == 0 => {
                    semi = Some(i);
                    break;
                }
                _ => {}
            }
        }
        let semi = semi?;
        let elem = inner[..semi].trim();
        let size = inner[semi + 1..].trim();
        if elem.is_empty() || size.is_empty() {
            return None;
        }
        let c_elem = if Self::is_primitive(elem) {
            Self::type_to_c(elem).to_string()
        } else if let Some((inner_name, _, _)) = Self::c_array_info(elem) {
            // An array OF arrays: the element is the inner array's hoisted
            // struct, not its t27 spelling.
            inner_name
        } else {
            Self::type_to_c(elem).to_string()
        };
        let sane = |x: &str| x.replace(|c: char| !c.is_alphanumeric(), "_");
        let name = format!("t27_arr_{}_{}", sane(&c_elem), sane(size));
        Some((name, c_elem, size.to_string()))
    }

    /// Const-resolving wrapper: canonicalizes the size (a const name resolves
    /// to its numeric value) so nominally-equal array types share one struct.
    pub(crate) fn c_array_info_r(&self, ty: &str) -> Option<(String, String, String)> {
        let (_, elem, size) = Self::c_array_info(ty)?;
        let resolved = self
            .const_defs
            .get(size.trim())
            .cloned()
            .unwrap_or_else(|| size.clone());
        let sane = |x: &str| x.replace(|c: char| !c.is_alphanumeric(), "_");
        let name = format!("t27_arr_{}_{}", sane(&elem), sane(resolved.trim()));
        Some((name, elem, resolved))
    }

    /// A `[N]T` PARAMETER, spelled so the C compiler can check the caller.
    ///
    /// `[4]u8` reached C as `uint8_t*`: the size was gone, and passing a
    /// two-element array was silent. Rust keeps it (`[u8; 4]`) and Zig keeps
    /// it (`[4]u8`), so C was the one column that dropped it -- 150 such
    /// parameters across 120 functions.
    ///
    /// `T name[static N]` is the spelling that restores the check, and it had
    /// to be MEASURED rather than assumed. A plain `T name[N]` decays to a
    /// pointer and diagnoses nothing (Apple clang 21, `-Wall -Wextra`):
    ///
    ///     void f(uint64_t a[4]);         uint64_t small[2]; f(small);  /* silent */
    ///     void f(uint64_t a[static 4]);  uint64_t small[2]; f(small);
    ///         warning: array argument is too small; contains 2 elements,
    ///         callee requires at least 4  [-Warray-bounds]
    ///
    /// Returns None for anything it cannot render safely, leaving the caller
    /// on the existing pointer lowering:
    ///   * a size that is neither a literal nor a const this file `#define`s
    ///     (an unresolved name would expand to nothing);
    ///   * a size of zero -- `[static 0]` is not valid C;
    ///   * an array of arrays, whose element has no scalar C spelling here.
    ///
    /// PARAMETER POSITION ONLY. `param_type_to_c` also spells struct fields,
    /// where `[static N]` is a syntax error -- the same narrowing the `&mut`
    /// lowering needed.
    pub(crate) fn c_static_array_param(&self, ty: &str, pname: &str) -> Option<String> {
        let t = ty.trim();
        if !t.starts_with('[') || t.contains(';') {
            return None;
        }
        let close = t.find(']')?;
        let size = t[1..close].trim();
        let elem = t[close + 1..].trim();
        if size.is_empty() || elem.is_empty() || elem.starts_with('[') {
            return None;
        }
        let rendered = if size.chars().all(|c| c.is_ascii_digit()) {
            size.to_string()
        } else if let Some(v) = self.const_defs.get(size) {
            // Keep the NAME, not its value: C sees `#define N 4` earlier in
            // this same file, so `[static N]` expands, and the header stays
            // readable. The lookup is only to prove the `#define` exists.
            let _ = v;
            size.to_string()
        } else {
            return None;
        };
        let zero = self
            .const_defs
            .get(&rendered)
            .map(|v| v.trim())
            .unwrap_or(rendered.as_str())
            .parse::<u64>()
            .map(|n| n == 0)
            .unwrap_or(false);
        if zero {
            return None;
        }
        Some(format!(
            "{} {}[static {}]",
            Self::param_type_to_c(elem),
            pname,
            rendered
        ))
    }

    pub(crate) fn param_type_to_c_r(&self, ty: &str) -> String {
        if let Some((name, _, _)) = self.c_array_info_r(ty) {
            return name;
        }
        Self::param_type_to_c(ty)
    }

    pub(crate) fn c_return_type_r(&self, ty: &str) -> String {
        if let Some((name, _)) = Self::c_tuple_info(ty) {
            name
        } else {
            self.param_type_to_c_r(ty)
        }
    }

    /// Map a t27 tuple type `(T, U, ...)` to a deterministic C typedef name and
    /// its element C types. Returns None for non-tuple types.
    pub(crate) fn c_tuple_info(ty: &str) -> Option<(String, Vec<String>)> {
        let t = ty.trim();
        if t.starts_with('(') && t.ends_with(')') && t.contains(',') {
            let inner = &t[1..t.len() - 1];
            // W584: a NAMED tuple element -- `(added: u32, deleted: u32)`. The
            // whole `added: u32` was taken as the type, so C received
            // `typedef struct { added:u32 f0; ... }`. The name is
            // documentation; only the type crosses into C.
            let elems: Vec<String> = inner
                .split(',')
                .map(|e| {
                    let e = e.trim();
                    // W585: the colon must NOT be part of a `::` scope path.
                    // W584's name-stripping split `gf16::GF16` at the first
                    // colon, took `gf16` for a field name, and emitted
                    // `typedef struct { :GF16 f0; ... }`. Found by the C gate
                    // built in this wave, one wave after the fix that caused it.
                    let ty = match e.split_once(':') {
                        Some((name, rest))
                            if !name.trim().is_empty()
                                && !rest.starts_with(':')
                                && name
                                    .trim()
                                    .chars()
                                    .all(|c| c.is_alphanumeric() || c == '_') =>
                        {
                            rest.trim()
                        }
                        _ => e,
                    };
                    Self::param_type_to_c(ty)
                })
                .collect();
            let sanitized: String = elems
                .iter()
                .map(|c| {
                    c.chars()
                        .map(|ch| if ch.is_alphanumeric() { ch } else { '_' })
                        .collect::<String>()
                })
                .collect::<Vec<_>>()
                .join("_");
            Some((format!("t27_tuple_{}", sanitized), elems))
        } else {
            None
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

    /// Map t27 type to C type string
    pub(crate) fn type_to_c(ty: &str) -> &str {
        match ty {
            "bool" => "bool",
            "u8" => "uint8_t",
            "i8" => "int8_t",
            "u16" => "uint16_t",
            "i16" => "int16_t",
            "u32" => "uint32_t",
            "i32" => "int32_t",
            "u64" => "uint64_t",
            "i64" => "int64_t",
            "usize" => "size_t",
            "void" => "void",
            // W583: floats and strings were simply absent from this match, so
            // they took the pass-through arm and reached C as `f32 x;` and
            // `str name;`. Compiling the generated headers for the first time
            // reported 46 `unknown type name 'f32'`, 34 `f64`, 29 `str` and 9
            // `string`.
            "f32" => "float",
            "f64" => "double",
            "str" | "string" => "const char*",
            "GF16" | "gf16" => "uint16_t",
            "isize" => "ptrdiff_t",
            "u128" => "unsigned __int128",
            "i128" => "__int128",
            "char" => "char",
            // W585: a scoped type name (`gf16::GF16`) is not a C identifier.
            // C has no namespaces, and the generated header flattens every
            // module into one scope, so the separator becomes an underscore.
            _ if ty.contains("::") => Box::leak(
                ty.replace("::", "_").into_boxed_str(),
            ),
            _ => ty, // pass through custom types
        }
    }

    /// Check if a type is a primitive (maps to stdint)
    pub(crate) fn is_primitive(ty: &str) -> bool {
        matches!(
            ty,
            "bool" | "u8" | "i8" | "u16" | "i16" | "u32" | "i32" | "u64" | "i64" | "usize" | "void"
        )
    }

    pub fn gen_c(&mut self, ast: &Node) {
        self.module_name = if !ast.name.is_empty() {
            ast.name.clone()
        } else {
            "unknown".to_string()
        };

        // Header
        self.write_line(
            "/* ============================================================================",
        );
        self.write_line(&format!("   Generated from t27 spec: {}", self.module_name));
        self.write_line("   DO NOT EDIT - generated by t27c gen-c");
        let mn = self.module_name.clone();
        self.write_line("   phi^2 + 1/phi^2 = 3 | TRINITY");
        self.write_line(
            "   ============================================================================ */",
        );
        self.write_line("");

        // Includes
        self.write_line("#include <stdint.h>");
        self.write_line("#include <stdbool.h>");
        self.write_line("#include <stddef.h>");

        // `s.len` on a `string` becomes `strlen(s)`. Decided by the SAME two
        // helpers the emitter uses, so the include and the call site cannot
        // disagree -- a missing include is an undeclared function, which is
        // the very family this repair is shrinking.
        if Self::module_uses_strlen(ast) {
            self.write_line("#include <string.h>");
        }

        // `sqrt`, `floor` and `round` ARE the C names. The specs call them
        // 100, 98 and 136 times; Rust lowers them to methods and Zig to
        // builtins, and C passed them through -- not because the spelling was
        // wrong but because nothing declared them. The whole repair is the
        // include. `abs` is deliberately NOT here: C has `abs` for int and
        // `fabs` for double, and picking one without the argument's type is a
        // silent truncation. `min`/`max` are not C functions at all.
        if Self::module_uses_libm(ast) {
            self.write_line("#include <math.h>");
        }

        // `abs` is 389 uses in 43 specs, lowered by Rust as `(v).abs()` and by
        // Zig as `@abs(v)`, and refused here for two passes because C has TWO
        // of them -- `abs` for int, `fabs` for double -- and choosing without
        // the argument's type is a silent truncation.
        //
        // C11 answers it without the type: `_Generic` dispatches on the
        // argument's own type, evaluates it once, and is standard in the
        // `-std=c11` this corpus is compiled with. The macro is named
        // `t27_abs` and the call is rewritten, so a `<stdlib.h>` `abs` in
        // scope is never shadowed.
        if Self::module_uses_abs(ast) {
            self.write_line("#include <math.h>");
            self.write_line("#include <stdlib.h>");
            self.write_line(
                "#define t27_abs(x) _Generic((x), float: fabsf, double: fabs, \
long double: fabsl, default: llabs)(x)",
            );
        }

        // Check if tests exist — add assert.h
        let has_tests = ast.children.iter().any(|d| d.kind == NodeKind::TestBlock);
        if has_tests {
            self.write_line("#include <assert.h>");
            // t27's two-argument assert(cond, "msg") is not C's assert; lower it
            // to a self-contained macro (message kept for readability, unused).
            self.write_line(
                "#define t27_assert(c, m) do { if (!(c)) { __builtin_trap(); } } while (0)",
            );
            // W583: the backend emits calls to `assert_eq` in test bodies (59
            // headers) and never defined it, so the C output could not compile
            // even in principle.
            self.write_line(
                "#define assert_eq(a, b) do { if ((a) != (b)) { __builtin_trap(); } } while (0)",
            );
        }
        self.write_line("");

        // Guard macro
        let guard = mn.replace('-', "_").to_uppercase();
        self.write_line(&format!("#ifndef {}_H", guard));
        self.write_line(&format!("#define {}_H", guard));
        self.write_line("");

        // Collect declarations by kind
        let mut consts: Vec<&Node> = Vec::new();
        let mut enums: Vec<&Node> = Vec::new();
        let mut structs: Vec<&Node> = Vec::new();
        let mut functions: Vec<&Node> = Vec::new();
        let mut tests: Vec<&Node> = Vec::new();
        let mut invariants: Vec<&Node> = Vec::new();
        let mut benches: Vec<&Node> = Vec::new();

        for decl in &ast.children {
            match decl.kind {
                NodeKind::ConstDecl => consts.push(decl),
                NodeKind::EnumDecl => enums.push(decl),
                NodeKind::StructDecl => structs.push(decl),
                NodeKind::FnDecl => functions.push(decl),
                NodeKind::TestBlock => tests.push(decl),
                NodeKind::InvariantBlock => invariants.push(decl),
                NodeKind::BenchBlock => benches.push(decl),
                _ => {}
            }
        }

        // Record function return types so tuple-destructuring sites can resolve
        // the element types of a called function.
        for f in &functions {
            if !f.extra_return_type.is_empty() {
                self.fn_return_types
                    .insert(f.name.clone(), f.extra_return_type.clone());
            }
        }

        for f in &functions {
            self.fn_param_types.insert(
                f.name.clone(),
                f.params.iter().map(|(_, t)| t.clone()).collect(),
            );
        }

        // Hoist a C struct typedef for every distinct tuple shape used as a
        // function return type or produced by a destructured call. C has no
        // anonymous tuples, so `(u32, u32)` becomes a named struct with fields
        // f0, f1, ....
        {
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            let mut typedefs: Vec<(String, Vec<String>)> = Vec::new();
            let mut consider = |ty: &str,
                                seen: &mut std::collections::HashSet<String>,
                                typedefs: &mut Vec<(String, Vec<String>)>| {
                if let Some((name, elems)) = Self::c_tuple_info(ty) {
                    if seen.insert(name.clone()) {
                        typedefs.push((name, elems));
                    }
                }
            };
            // Every position that can now NAME the struct must also be able
            // to cause it to be emitted: parameters, struct fields and locals
            // joined the return type when `param_type_to_c` learned tuples.
            fn walk_locals(
                nodes: &[Node],
                out: &mut Vec<String>,
            ) {
                for n in nodes {
                    if n.kind == NodeKind::StmtLocal && !n.extra_type.is_empty() {
                        out.push(n.extra_type.clone());
                    }
                    walk_locals(&n.children, out);
                }
            }
            let mut extra: Vec<String> = Vec::new();
            for st in &structs {
                for field in &st.children {
                    if !field.extra_type.is_empty() {
                        extra.push(field.extra_type.clone());
                    }
                }
            }
            for f in &functions {
                for (_, ptype) in &f.params {
                    extra.push(ptype.clone());
                }
                walk_locals(&f.children, &mut extra);
            }
            for ty in &extra {
                consider(ty, &mut seen, &mut typedefs);
            }
            for f in &functions {
                consider(&f.extra_return_type, &mut seen, &mut typedefs);
                for stmt in &f.children {
                    if stmt.kind == NodeKind::StmtLocal
                        && stmt.name.is_empty()
                        && !stmt.extra_field.is_empty()
                    {
                        if let Some(init) = stmt.children.first() {
                            if init.kind == NodeKind::ExprCall {
                                if let Some(rt) = self.fn_return_types.get(&init.name) {
                                    consider(&rt.clone(), &mut seen, &mut typedefs);
                                }
                            }
                        }
                    }
                }
            }
            if !typedefs.is_empty() {
                self.write_line("/* -------------------------------------------------------");
                self.write_line("   Tuple types");
                self.write_line("   ------------------------------------------------------- */");
                self.write_line("");
                for (name, elems) in &typedefs {
                    self.write("typedef struct { ");
                    for (i, e) in elems.iter().enumerate() {
                        self.write(&format!("{} f{}; ", e, i));
                    }
                    self.write_line(&format!("}} {};", name));
                }
                self.write_line("");
            }
        }

        // A constant declared with a struct or enum type cannot be emitted here:
        // this section precedes both, and C wants the type first. But the
        // sections cannot simply swap -- a `[T; N]` value struct may size itself
        // with a const name, so constants must also come first.
        //
        // Both are true, and they are true of DIFFERENT constants. Untyped and
        // primitive-typed constants stay here, where the array structs need
        // them; the ones naming a struct or enum move below the Structs section.
        // Measured: 22 specs whose remaining `unknown type name` errors are all
        // struct-typed constants emitted above their own type.
        let declared_types: std::collections::HashSet<&str> = structs
            .iter()
            .chain(enums.iter())
            .map(|d| d.name.as_str())
            .collect();
        let (typed_consts, plain_consts): (Vec<&Node>, Vec<&Node>) =
            consts.iter().partition(|c| {
                Self::referenced_type_name(&c.extra_type)
                    .is_some_and(|n| declared_types.contains(n.as_str()))
            });

        // Section: Constants
        if !plain_consts.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Constants");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            for c in &plain_consts {
                self.gen_c_const(c);
            }
            self.write_line("");
        }

        // Canonical [T; N] sizes: record numeric const values so a size
        // spelled as a const name and its literal value share one struct type.
        self.const_defs.clear();
        for c in &consts {
            if let Some(v) = c.children.first() {
                if v.kind == NodeKind::ExprLiteral {
                    self.const_defs.insert(c.name.clone(), v.value.clone());
                }
            }
        }

        // Section: [T; N] value structs. Emitted AFTER constants because a
        // size can be a const name (v[MAX_METRICS] needs the #define first).
        {
            let mut tys: Vec<String> = Vec::new();
            fn walk(nodes: &[Node], tys: &mut Vec<String>) {
                for n in nodes {
                    if n.kind == NodeKind::StmtLocal && !n.extra_type.is_empty() {
                        tys.push(n.extra_type.clone());
                    }
                    walk(&n.children, tys);
                }
            }
            for f in &functions {
                tys.push(f.extra_return_type.clone());
                for (_, ptype) in &f.params {
                    tys.push(ptype.clone());
                }
                walk(&f.children, &mut tys);
            }
            for t in &tests {
                walk(&t.children, &mut tys);
            }
            for b in &benches {
                walk(&b.children, &mut tys);
            }
            let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
            let mut defs: Vec<(String, String, String)> = Vec::new();
            for ty in &tys {
                if let Some(info) = self.c_array_info_r(ty) {
                    if seen.insert(info.0.clone()) {
                        defs.push(info);
                    }
                }
            }
            if !defs.is_empty() {
                self.write_line("/* -------------------------------------------------------");
                self.write_line("   Array value types ([T; N] lowers to a by-value struct)");
                self.write_line("   ------------------------------------------------------- */");
                self.write_line("");
                for (name, elem, size) in &defs {
                    self.write_line(&format!(
                        "typedef struct {{ {} v[{}]; }} {};",
                        elem, size, name
                    ));
                }
                self.write_line("");
            }
        }

        // Section: Enums
        // Recorded whether or not any enum is emitted here, because the member
        // forms have to be recognised wherever they appear.
        for e in &enums {
            if !e.name.is_empty() {
                self.c_declared_type_names.insert(e.name.clone());
                let vs = e
                    .children
                    .iter()
                    .map(|v| v.name.to_uppercase())
                    .collect::<std::collections::HashSet<String>>();
                self.c_enum_variants.insert(e.name.clone(), vs);
            }
        }
        if !enums.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Enums");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            for e in &enums {
                self.gen_c_enum(e);
            }
            self.write_line("");
        }

        // Section: Structs
        if !structs.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Structs");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            // Forward declarations first, then tagged bodies.
            //
            // A struct that names itself is a cycle of length one, and no
            // ordering can put it before itself:
            //
            //     typedef struct {
            //         BTreeNode** children;      <- BTreeNode is not in scope
            //     } BTreeNode;                   <- until this line closes
            //
            // 24 specs write one. The topological sort above cannot help and is
            // still needed: a forward declaration gives C the NAME, which is
            // enough for a pointer and not enough for a by-value member, so the
            // two changes cover different halves of the same requirement.
            //
            // `typedef struct Name Name;` may repeat under C11, which is what
            // the harness compiles with (`-std=gnu11`), so a name that is also
            // reached another way costs nothing.
            for s in &structs {
                self.write_line(&format!("typedef struct {} {};", s.name, s.name));
            }
            for st in &structs {
                self.c_declared_type_names.insert(st.name.clone());
            }
            // Recorded whether or not the cast is ever needed, because a
            // struct-literal field is written far from its declaration.
            for st in &structs {
                for f in &st.children {
                    if !f.name.is_empty() && !f.extra_type.is_empty() {
                        self.c_struct_field_types
                            .insert((st.name.clone(), f.name.clone()), f.extra_type.clone());
                    }
                }
            }
            self.write_line("");
            for s in Self::structs_in_declaration_order(&structs) {
                self.gen_c_struct(s);
            }
            self.write_line("");
        }

        // Section: constants whose type is one of the above.
        if !typed_consts.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Constants of declared types");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            for c in &typed_consts {
                self.gen_c_const(c);
            }
            self.write_line("");
        }

        // Section: Function prototypes
        if !functions.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Function prototypes");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            for f in &functions {
                self.gen_c_fn_prototype(f);
            }
            self.write_line("");
        }

        // Section: Function implementations
        if !functions.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Function implementations");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            for f in &functions {
                self.gen_c_fn(f);
            }
        }

        // Section: Invariants as _Static_assert
        if !invariants.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Invariants (compile-time assertions)");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            for inv in &invariants {
                self.gen_c_invariant(inv);
            }
            self.write_line("");
        }

        // Section: Tests
        if !tests.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Tests");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            for t in &tests {
                self.gen_c_test(t);
            }
            self.write_line("");
        }

        // Section: Benchmarks
        if !benches.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Benchmarks");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            for b in &benches {
                self.gen_c_bench(b);
            }
            self.write_line("");
        }

        // Section: guarded test runner. The test fns above are emitted but
        // nothing CALLS them -- without a runner the C backend has no
        // execution level (a failed t27_assert can never fire in CI).
        // Guarded behind T27_TEST_MAIN so the header stays includable.
        if !tests.is_empty() {
            self.write_line("/* -------------------------------------------------------");
            self.write_line("   Test runner (compile with -DT27_TEST_MAIN to execute)");
            self.write_line("   ------------------------------------------------------- */");
            self.write_line("");
            self.write_line("#ifdef T27_TEST_MAIN");
            self.write_line("#include <stdio.h>");
            self.write_line("int main(void) {");
            self.indent();
            for t in &tests {
                let fn_name = t.name.replace(|c: char| !c.is_alphanumeric(), "_");
                self.write_indent();
                self.write_line(&format!("test_{}();", fn_name));
            }
            self.write_indent();
            // W640 (fixes T48's inflated count): `tests.len()` counted
            // authored-empty blocks, so the runner reported successes for
            // functions whose body is `/* TODO: implement test */`. The claim
            // itself is sound -- the emitted `assert(...)` traps, so this line
            // is only REACHED when nothing failed -- but the denominator was
            // wrong, which misleads about coverage rather than correctness.
            let checked = tests.iter().filter(|t| !t.children.is_empty()).count();
            let empty = tests.len() - checked;
            if empty > 0 {
                self.write_line(&format!(
                    "printf(\"All %d checked tests passed (%d empty, NOT CHECKED).\\n\", {}, {});",
                    checked, empty
                ));
            } else {
                self.write_line(&format!(
                    "printf(\"All %d tests passed.\\n\", {});",
                    checked
                ));
            }
            self.write_indent();
            self.write_line("return 0;");
            self.dedent();
            self.write_line("}");
            self.write_line("#endif /* T27_TEST_MAIN */");
            self.write_line("");
        }

        // Close guard
        self.write_line(&format!("#endif /* {}_H */", guard));
    }

    /// Check if identifier name looks like a type (for type alias detection)
    pub(crate) fn is_type_name(name: &str) -> bool {
        // Primitive types
        if Self::is_primitive(name) {
            return true;
        }
        // Array types: [SIZE]TYPE
        if name.starts_with('[') {
            return true;
        }
        // Custom types: start with uppercase letter
        name.chars()
            .next()
            .map(|c| c.is_uppercase())
            .unwrap_or(false)
    }

    /// Does this rendered C expression contain a function call?
    ///
    /// A call is what makes an expression unusable in `_Static_assert`; a
    /// parenthesis is not. Spelled as an identifier immediately followed by `(`,
    /// with the C keywords that wear the same shape excluded -- `sizeof` above all,
    /// which is an integer constant expression.
    /// Can this rendered C expression stand inside `_Static_assert`?
    ///
    /// Two things disqualify one, and BOTH are needed. Requiring only the call
    /// test raises the corpus error count by 693 and drops ten specs out of
    /// compiling:
    ///
    /// - A FUNCTION CALL. 1065 of the 2078 discarded invariants have one.
    /// - AN IDENTIFIER THIS FILE DOES NOT DECLARE. A quantified invariant
    ///   renders as `(x <= y)`, and `x` and `y` are its bound variables: no
    ///   call, no parenthesis problem, and no existence in C.
    ///   `_Static_assert((x <= y), ...)` is `use of undeclared identifier 'x'`.
    pub(crate) fn is_c_constant_expr(&self, text: &str) -> bool {
        if Self::contains_call(text) {
            return false;
        }
        // A rendered expression with a missing operand -- `(BOARD_NAME != )`,
        // which is what a string literal that lost its quotes leaves behind
        // (#2846) -- must not be promoted from a comment to code. The comment
        // was hiding it; making it a `_Static_assert` turns one silent defect
        // into a syntax error that cascades through the rest of the file.
        if Self::has_empty_operand(text) {
            return false;
        }
        // `const_defs` alone is too narrow: requiring it rejects 1742
        // invariants that were compiling as `_Static_assert` before, because
        // enum constants and constants emitted through other paths never reach
        // that map. The question is whether the NAME EXISTS IN THIS
        // TRANSLATION UNIT, so the emitted text is what to ask.
        // `const_defs` alone is too narrow in two ways, both measured.
        //
        // C's own words are identifier-shaped: the expression `true` is one
        // token and it is not a constant this file declared. Rejecting it lost
        // `_Static_assert(true, "invariant: bridge_modes_mutable")`, which had
        // been compiling.
        //
        // And enum constants and constants emitted through other paths never
        // reach `const_defs`, so the emitted text is asked as well.
        Self::identifiers_in(text)
            .iter()
            .all(|n| Self::is_c_word(n) || self.declares(n))
    }

    /// Does an operator in this rendered expression have nothing after it?
    ///
    /// `(BOARD_NAME != )` is the shape: the renderer dropped the right-hand
    /// side. Ten specs in `boards/` and `fpga/` carry one.
    pub(crate) fn has_empty_operand(text: &str) -> bool {
        let b = text.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if matches!(b[i], b'+' | b'-' | b'*' | b'/' | b'%' | b'<' | b'>' | b'=' | b'!' | b'&' | b'|' | b'^') {
                let mut j = i + 1;
                while j < b.len()
                    && matches!(b[j], b'=' | b'<' | b'>' | b'&' | b'|' | b' ')
                {
                    j += 1;
                }
                if j >= b.len() || b[j] == b')' {
                    return true;
                }
                i = j;
                continue;
            }
            i += 1;
        }
        false
    }

    /// A literal as C must read it: the `_` separators Zig and Rust allow are
    /// not part of a C numeric constant.
    pub(crate) fn c_literal(v: &str) -> String {
        if Self::is_separated_number(v) {
            v.replace('_', "")
        } else {
            v.to_string()
        }
    }

    /// Is this literal a number written with `_` separators?
    ///
    /// Only digits, separators and the usual radix or exponent letters, so a
    /// string or an identifier holding an underscore is left alone.
    pub(crate) fn is_separated_number(v: &str) -> bool {
        if !v.contains('_') {
            return false;
        }
        if !v.starts_with(|c: char| c.is_ascii_digit()) {
            return false;
        }
        v.chars().all(|c| {
            c.is_ascii_alphanumeric() || c == '_' || c == '.'
        }) && v.chars().filter(|c| c.is_ascii_alphabetic()).all(|c| {
            matches!(c, 'x' | 'X' | 'b' | 'B' | 'o' | 'O' | 'e' | 'E')
                || c.is_ascii_hexdigit()
        })
    }

    /// A word C itself supplies: a literal, a type, or an operator spelled as
    /// a name. None of these needs a declaration in this file.
    pub(crate) fn is_c_word(name: &str) -> bool {
        const WORDS: &[&str] = &[
            "true", "false", "NULL", "sizeof", "_Static_assert",
            "char", "short", "int", "long", "float", "double", "void",
            "signed", "unsigned", "_Bool", "bool", "size_t", "ptrdiff_t",
            "int8_t", "int16_t", "int32_t", "int64_t",
            "uint8_t", "uint16_t", "uint32_t", "uint64_t",
        ];
        WORDS.contains(&name)
    }

    /// Does this translation unit declare this name?
    pub(crate) fn declares(&self, name: &str) -> bool {
        // A `#define` and an enum member are integer constant expressions. A
        // `static const` is NOT one in C, however constant it looks, and
        // `const_defs` holds both -- which is why asking that map promoted
        // `_Static_assert((CLOCK_FREQ_HZ > 0), ...)` into nine specs that then
        // failed on a name C will not accept there.
        self.output.contains(&format!("#define {} ", name))
            || self.output.contains(&format!("    {},", name))
    }

    /// Every identifier-shaped token in a rendered expression.
    pub(crate) fn identifiers_in(text: &str) -> Vec<String> {
        let b = text.as_bytes();
        let mut out = Vec::new();
        let mut i = 0;
        while i < b.len() {
            if !(b[i].is_ascii_alphabetic() || b[i] == b'_') {
                i += 1;
                continue;
            }
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            out.push(text[start..i].to_string());
        }
        out
    }

    pub(crate) fn contains_call(text: &str) -> bool {
        const NOT_CALLS: &[&str] = &[
            "sizeof", "if", "while", "for", "switch", "return", "_Static_assert",
        ];
        let b = text.as_bytes();
        let mut i = 0;
        while i < b.len() {
            if !(b[i].is_ascii_alphabetic() || b[i] == b'_') {
                i += 1;
                continue;
            }
            let start = i;
            while i < b.len() && (b[i].is_ascii_alphanumeric() || b[i] == b'_') {
                i += 1;
            }
            let name = &text[start..i];
            let mut j = i;
            while j < b.len() && b[j] == b' ' {
                j += 1;
            }
            if j < b.len() && b[j] == b'(' && !NOT_CALLS.contains(&name) {
                return true;
            }
        }
        false
    }

    pub(crate) fn gen_c_const(&mut self, node: &Node) {
        // Detect type alias pattern: ConstDecl with single ExprIdentifier child
        // that looks like a type name (e.g., pub const PackedTrit = u8;)
        //
        // #2830: `is_type_name` is "a primitive, or starts with `[`, or STARTS
        // WITH AN UPPERCASE LETTER", so `const ARG0 : u8 = R1;` was read as a
        // type alias and emitted `typedef R1 ARG0;` -- the declared `u8`
        // discarded and a value used as a type name. 23 of those in
        // `specs/isa/registers.t27` alone.
        //
        // A declaration that STATES ITS TYPE is not a type alias. A type alias
        // has no annotation to state: `pub const PackedTrit = u8;` carries
        // none, `const ARG0 : u8 = R1;` carries one, and that single bit
        // separates them without guessing anything about the spelling of the
        // right-hand side.
        if node.extra_type.is_empty()
            && node.children.len() == 1
            && node.children[0].kind == NodeKind::ExprIdentifier
        {
            let target = &node.children[0].name;
            if Self::is_type_name(target) {
                // Check for array type alias: [SIZE]TYPE
                if target.starts_with('[') {
                    // Parse [SIZE]TYPE pattern
                    if let Some(bracket_end) = target.find(']') {
                        let size = &target[1..bracket_end];
                        let elem_type = &target[bracket_end + 1..];
                        let c_elem = Self::type_to_c(elem_type);
                        self.write_line(&format!("typedef {} {}[{}];", c_elem, node.name, size));
                    } else {
                        self.write_line(&format!("/* type alias: {} = {} */", node.name, target));
                    }
                } else if Self::is_primitive(target) {
                    let c_type = Self::type_to_c(target);
                    self.write_line(&format!("typedef {} {};", c_type, node.name));
                } else {
                    self.write_line(&format!("typedef {} {};", target, node.name));
                }
                return;
            }
        }

        // Regular constant with expression value
        // A module-level `var` is MUTABLE, and neither spelling below can hold
        // an assignment: `#define counter 0` turns `counter = counter + 1`
        // into `0 = (0 + 1)`, which is not C at all, and `static const` is
        // rejected by the compiler. The parser records mutability in
        // `extra_mutable`; this path never read it. gen-verilog has always
        // emitted a `reg` here.
        let c_type = if !node.extra_type.is_empty() {
            Self::type_to_c(&node.extra_type).to_string()
        } else {
            "int".to_string()
        };
        if node.extra_mutable {
            // The mutable twin of the `static const` below, and it carried the
            // same defect: `static [4]u8 A = { ... }`. Found by grepping for
            // every site that builds a declarator from a type and a name --
            // fixing only the one the probe happened to use would have left
            // this identical line four lines above it.
            match Self::c_module_array_decl(&node.extra_type, &node.name) {
                Some(decl) => self.write(&format!("static {} = ", decl)),
                None => self.write(&format!("static {} {} = ", c_type, node.name)),
            }
            if let Some(child) = node.children.first() {
                self.gen_c_expr(child);
            } else if !node.value.is_empty() {
                self.write(&node.value);
            } else {
                self.write("0");
            }
            self.write_line(";");
            return;
        }
        if !node.children.is_empty() {
            let child = &node.children[0];
            // Simple literal → #define
            if child.kind == NodeKind::ExprLiteral {
                // `c_literal` takes a &str and so cannot see the lexer's
                // `extra_kind == "string"` tag, which lives on the NODE. A
                // string constant therefore emitted `#define NAME trinity` --
                // and that is worse than a compile error, because a #define of
                // a bare word is valid C. It lands in the output and fails
                // wherever it is used, or expands to something else entirely.
                let text = if child.extra_kind == "string" {
                    format!("\"{}\"", Codegen::zig_escape(&child.value))
                } else {
                    Self::c_literal(&child.value)
                };
                self.write_line(&format!("#define {} {}", node.name, text));
            } else {
                // Complex expression → static const.
                //
                // A `[N]T` const put the brackets before the name --
                // `static const [4]u8 A = { 1, 2, 3, 4 };` -- which clang meets
                // with "brackets are not allowed here; to declare an array,
                // place the brackets after the identifier". The declarator is
                // the same one struct fields already use, so `c_array_field`
                // builds it rather than a fourth copy of the rule: parameters
                // want `T x[static N]` (#3435), fields and now consts want
                // `T name[N]` (#3446), and a local wants it too (#3448).
                match Self::c_module_array_decl(&node.extra_type, &node.name) {
                    Some(decl) => self.write(&format!("static const {} = ", decl)),
                    None => self.write(&format!("static const {} {} = ", c_type, node.name)),
                }
                self.gen_c_expr(child);
                self.write_line(";");
            }
        } else if !node.value.is_empty() {
            // Constant with a direct value (no child node)
            self.write_line(&format!(
                "#define {} {}",
                node.name,
                Self::c_literal(&node.value)
            ));
        }
    }

    /// Names declared `string` in one item: parameters, and locals that carry
    /// an annotation. ONE source of truth, used both by the pre-scan that
    /// decides whether `<string.h>` is included and by the emitter that writes
    /// `strlen` -- if those two ever disagree, the header does not compile.
    pub(crate) fn collect_string_typed(item: &Node) -> std::collections::HashSet<String> {
        let mut out = std::collections::HashSet::new();
        for (pname, ptype) in &item.params {
            if ptype.trim() == "string" {
                out.insert(pname.clone());
            }
        }
        fn walk(nodes: &[Node], out: &mut std::collections::HashSet<String>) {
            for n in nodes {
                if n.kind == NodeKind::StmtLocal && n.extra_type.trim() == "string" {
                    out.insert(n.name.clone());
                }
                walk(&n.children, out);
            }
        }
        walk(&item.children, &mut out);
        out
    }

    /// The base of a `.len` taken on a `string`, in EITHER spelling.
    ///
    /// The specs write both: `s.len()` parses as one `ExprCall` named `s.len`,
    /// and `s.len` as an `ExprFieldAccess`. 1322 of the first and 687 of the
    /// second across the corpus -- the third time in this campaign that one
    /// rule had two spellings and only one was taught.
    ///
    /// `string` lowers to `const char*`, which carries no length, so the C
    /// answer is `strlen`. That is the WHOLE of what is decidable here: on a
    /// slice `[]T` the same expression needs a representation that does not
    /// exist yet (#3464), and this returns None for it.
    pub(crate) fn string_len_base<'a>(
        node: &'a Node,
        strings: &std::collections::HashSet<String>,
    ) -> Option<&'a str> {
        match node.kind {
            NodeKind::ExprCall if node.children.is_empty() => {
                let (base, field) = node.name.rsplit_once('.')?;
                if field == "len" && strings.contains(base) {
                    return Some(base);
                }
                None
            }
            NodeKind::ExprFieldAccess if node.name == "len" => {
                let base = node.children.first()?;
                if base.kind == NodeKind::ExprIdentifier && strings.contains(&base.name) {
                    return Some(base.name.as_str());
                }
                None
            }
            _ => None,
        }
    }

    /// The C-named math functions the specs call: `sqrt`, `floor`, `round`.
    ///
    /// Only names that ARE the C function, so the lowering is the include and
    /// nothing else. A spec that declares its own keeps it, exactly as the cast
    /// builtin does.
    pub(crate) const LIBM: [&'static str; 3] = ["sqrt", "floor", "round"];

    pub(crate) fn module_uses_abs(ast: &Node) -> bool {
        Self::module_calls(ast, &["abs"])
    }

    pub(crate) fn module_uses_libm(ast: &Node) -> bool {
        Self::module_calls(ast, &Self::LIBM)
    }

    /// Does this module CALL any of `names`, none of them being a function it
    /// declares itself? One predicate for both preamble decisions, so a spec
    /// that defines its own `sqrt` or `abs` keeps it in either.
    pub(crate) fn module_calls(ast: &Node, names: &[&str]) -> bool {
        fn declared(node: &Node, out: &mut std::collections::HashSet<String>) {
            for c in &node.children {
                if c.kind == NodeKind::FnDecl && !c.name.is_empty() {
                    out.insert(c.name.clone());
                }
                declared(c, out);
            }
        }
        fn calls(
            node: &Node,
            names: &[&str],
            fns: &std::collections::HashSet<String>,
        ) -> bool {
            node.children.iter().any(|c| {
                (c.kind == NodeKind::ExprCall
                    && names.contains(&c.name.as_str())
                    && !fns.contains(&c.name))
                    || calls(c, names, fns)
            })
        }
        let mut fns = std::collections::HashSet::new();
        declared(ast, &mut fns);
        calls(ast, names, &fns)
    }

    /// Does any item in this module take `.len` on a `string`? Decides the
    /// `<string.h>` include, using the same two helpers the emitter uses.
    pub(crate) fn module_uses_strlen(ast: &Node) -> bool {
        fn any(nodes: &[Node], strings: &std::collections::HashSet<String>) -> bool {
            nodes.iter().any(|n| {
                CCodegen::string_len_base(n, strings).is_some() || any(&n.children, strings)
            })
        }
        fn items(node: &Node) -> bool {
            node.children.iter().any(|c| {
                let is_item = matches!(
                    c.kind,
                    NodeKind::FnDecl | NodeKind::TestBlock | NodeKind::BenchBlock
                );
                (is_item && any(&c.children, &CCodegen::collect_string_typed(c))) || items(c)
            })
        }
        items(ast)
    }

    /// The single enum in this module that declares `member`, if exactly one
    /// does. `None` when none does, and `None` when several do -- an inferred
    /// literal carries no type, so two owners is an ambiguity to leave loud
    /// rather than a coin to flip.
    pub(crate) fn c_unique_enum_owner(&self, member: &str) -> Option<String> {
        let up = member.to_uppercase();
        let mut found: Option<&String> = None;
        for (name, vs) in &self.c_enum_variants {
            if vs.contains(&up) {
                if found.is_some() {
                    return None;
                }
                found = Some(name);
            }
        }
        found.cloned()
    }

    /// The C constant for `base`'s enum member `member`, if this module
    /// declares that enum AND that member.
    ///
    /// Both spellings the specs use -- `Trit.pos` and `TokenKind::KwFn` --
    /// arrive here so that one convention answers them: `gen_c_enum` writes
    /// `{TYPE}_{MEMBER}` upper-cased, and nothing else may be invented.
    ///
    /// The membership test is deliberately on the VARIANT, not just the enum
    /// name. 12 sites in the corpus name a member their enum does not declare
    /// (`Trit::TRUE` against an enum of pos/neg/zero); lowering those would
    /// emit `TRIT_TRUE`, a constant `gen_c_enum` never wrote, and trade a
    /// diagnostic that names the spec's mistake for one that hides it.
    pub(crate) fn c_enum_constant(&self, base: &str, member: &str) -> Option<String> {
        if member.is_empty() {
            return None;
        }
        let up = member.to_uppercase();
        if self.c_enum_variants.get(base)?.contains(&up) {
            Some(format!("{}_{}", base.to_uppercase(), up))
        } else {
            None
        }
    }

    /// The compound-literal cast for an array literal passed where a t27
    /// SLICE is declared: `[]u32` -> `(uint32_t[])`.
    ///
    /// A bare `{ 1, 2 }` is an initialiser, not an operand: C accepts it after
    /// `=` in a declaration and nowhere else, so `f({ 0 })` is
    /// `expected expression`. 170 call sites in the corpus are exactly this.
    ///
    /// The cast is derived from `param_type_to_c` rather than spelled again,
    /// so it AGREES with the parameter's own declaration by construction --
    /// if `acc` is declared `const char** acc`, the cast is `(const char*[])`.
    /// A `[T; N]` parameter is a by-value struct here, not a pointer, and is
    /// refused: that is a different repair.
    pub(crate) fn c_slice_compound_cast(ty: &str) -> Option<String> {
        if !ty.trim().starts_with("[]") {
            return None;
        }
        let c = Self::param_type_to_c(ty);
        let elem = c.strip_suffix('*')?.trim_end();
        if elem.is_empty() {
            return None;
        }
        Some(format!("({}[])", elem))
    }

    pub(crate) fn gen_c_enum(&mut self, node: &Node) {
        // typedef enum { ... } Name;
        self.write_line("typedef enum {");
        self.indent();

        for (i, variant) in node.children.iter().enumerate() {
            self.write_indent();
            let prefix = node.name.to_uppercase();
            if !variant.value.is_empty() {
                self.write(&format!(
                    "{}_{} = {}",
                    prefix,
                    variant.name.to_uppercase(),
                    variant.value
                ));
            } else {
                self.write(&format!("{}_{}", prefix, variant.name.to_uppercase()));
            }
            if i < node.children.len() - 1 {
                self.write(",");
            }
            self.write_line("");
        }

        self.dedent();
        self.write_line(&format!("}} {};", node.name));
        self.write_line("");
    }

    /// The base type name a field refers to, or `None` for a primitive.
    ///
    /// Strips the spellings that wrap a name without changing which type is
    /// named: `*T`, `?T`, `[]T`, `[]const T`, `[N]T`, `[T; N]`.
    pub fn referenced_type_name(ty: &str) -> Option<String> {
        let mut t = ty.trim();
        loop {
            let before = t;
            t = t.trim_start_matches('*').trim_start_matches('?').trim();
            if let Some(r) = t.strip_prefix("[]") {
                t = r.trim();
            } else if t.starts_with('[') {
                match t.find(']') {
                    Some(i) => t = t[i + 1..].trim(),
                    None => break,
                }
            }
            t = t.strip_prefix("const ").unwrap_or(t).trim();
            if t == before {
                break;
            }
        }
        // `[T; N]` -- the element is inside the brackets and the loop above
        // consumed them, leaving `T; N`.
        if let Some((head, _)) = t.split_once(';') {
            t = head.trim();
        }
        let name: String = t
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        if name.is_empty() || name.chars().next().is_some_and(|c| c.is_ascii_digit()) {
            None
        } else {
            Some(name)
        }
    }

    /// Struct declarations reordered so every one is defined before it is used.
    ///
    /// C requires the complete type at the point of a by-value member and the
    /// name at the point of a pointer member; Zig and Rust require neither, so
    /// the corpus writes them in whatever order reads well:
    ///
    ///     typedef struct { ... Reduction reduction; } BinaryCEConfig;   // :30
    ///     typedef struct { ... } Reduction;                             // :34
    ///
    /// `error: unknown type name 'Reduction'`. Measured: 36 specs whose every
    /// unknown-type-name error is a type declared LATER in the same file.
    ///
    /// Kahn's algorithm, stable: among the structs whose dependencies are all
    /// emitted, the earliest in source order goes first, so a file with no
    /// forward references is emitted exactly as before. A cycle -- impossible
    /// by value, possible through pointers -- leaves the remainder in source
    /// order rather than dropping it: reordering is an improvement to attempt,
    /// never a reason to lose a declaration.
    pub fn structs_in_declaration_order<'a>(structs: &[&'a Node]) -> Vec<&'a Node> {
        let names: std::collections::HashSet<&str> =
            structs.iter().map(|s| s.name.as_str()).collect();
        let deps: Vec<std::collections::HashSet<String>> = structs
            .iter()
            .map(|s| {
                s.children
                    .iter()
                    .filter_map(|f| Self::referenced_type_name(&f.extra_type))
                    .filter(|n| names.contains(n.as_str()) && n != &s.name)
                    .collect()
            })
            .collect();

        let mut emitted: std::collections::HashSet<String> = std::collections::HashSet::new();
        let mut out: Vec<&Node> = Vec::new();
        let mut done = vec![false; structs.len()];
        loop {
            let mut progressed = false;
            for i in 0..structs.len() {
                if done[i] || !deps[i].iter().all(|d| emitted.contains(d)) {
                    continue;
                }
                done[i] = true;
                emitted.insert(structs[i].name.clone());
                out.push(structs[i]);
                progressed = true;
            }
            if !progressed {
                break;
            }
        }
        for i in 0..structs.len() {
            if !done[i] {
                out.push(structs[i]);
            }
        }
        out
    }

    /// A `[N]T` STRUCT FIELD, rendered as C storage rather than a pointer.
    ///
    /// `struct Holder { f : [4]u8, g : i32 }` reached C as `uint8_t* f;`, so
    /// the field held no storage at all -- `h.f[0] = 1` wrote through an
    /// uninitialised pointer -- and the same struct measured 16 bytes in C
    /// against 8 in Rust and Zig, which both store the four bytes inline.
    /// 65 fields across 31 specs.
    ///
    /// The array-field path already existed for fields whose size the parser
    /// puts in `extra_size`; this spelling never reached it.
    ///
    /// Returns None for anything it must not rewrite, leaving the pointer:
    /// a slice `[]T`, the Rust spelling `[T; N]` (which has its own by-value
    /// struct), and a zero length, since `uint8_t f[0]` inside a struct is a
    /// GCC extension rather than standard C.
    ///
    /// FIELD POSITION ONLY. In parameter position `T x[static N]` is the
    /// spelling that carries a check (#3435), and in return position C cannot
    /// return an array at all (#3445) -- three positions, three answers.
    /// A module-level `[N]T` or `[]T` declarator: `T name[N]` / `T name[]`.
    ///
    /// `c_array_field` answers the sized case and REFUSES a slice, because a
    /// struct field cannot be an incomplete array. A module constant can:
    /// `T name[] = { ... }` is legal C and takes its size from the initialiser
    /// list, which is the same rule the local position needed (#3448).
    ///
    /// Both call sites are inside a branch that already HAS an initialiser, so
    /// there is no unsized-slice case to guard. A `has_init` parameter was
    /// written and removed: a mutant deleting its check survived every test,
    /// which is what a guard nothing can reach looks like. Add it back with a
    /// caller that needs it, not before.
    pub(crate) fn c_module_array_decl(ty: &str, name: &str) -> Option<String> {
        if let Some(sized) = Self::c_array_field(ty, name) {
            return Some(sized.trim_end_matches(';').to_string());
        }
        let t = ty.trim();
        let rest = t.strip_prefix("[]")?.trim();
        let (qual, elem) = match rest.strip_prefix("const ") {
            Some(r) => ("const ", r.trim()),
            None => ("", rest),
        };
        if elem.is_empty() || elem.starts_with('[') {
            return None;
        }
        Some(format!("{}{} {}[]", qual, Self::type_to_c(elem), name))
    }

    /// How many elements a bare array literal has, when the parser kept them
    /// in `extra_size` rather than in `children`.
    ///
    /// `"1,2,3"` is three; `"0;4"` is the repeat form and is four. Returns None
    /// for anything it cannot count, so the declarator is never given a length
    /// this did not derive.
    pub(crate) fn c_literal_list_len(lit: &Node) -> Option<usize> {
        let text = lit.extra_size.trim();
        if text.is_empty() {
            return None;
        }
        if let Some((_, n)) = text.split_once(';') {
            return n.trim().parse::<usize>().ok().filter(|n| *n > 0);
        }
        let n = text.split(',').filter(|p| !p.trim().is_empty()).count();
        if n == 0 {
            None
        } else {
            Some(n)
        }
    }

    /// The element type of an array literal whose elements are all numeric
    /// literals, or None.
    ///
    /// The last shape of the `__auto_type x = { ... }` class: `[1, 2, 3]` and
    /// `[1.0, 2.0]` carry a type NOWHERE -- not on the array, not on a child --
    /// and C has no inference for a brace list, so it must be named. Rust
    /// writes `let mut x = [1, 2, 3]` and Zig `var x = .{ 1, 2, 3 }`; only C
    /// needs this.
    ///
    /// The choice matches what a SCALAR literal already gets, so the two agree:
    /// `var x = 1` emits `uint32_t x = 1` here and `var x: u32 = 1` in Zig. Any
    /// fractional element makes the whole list `f64`, which is C's own
    /// promotion.
    ///
    /// Returns None for an empty list and for any element that is not a plain
    /// numeric literal -- a call such as `cast_i8(1)` has a return type this
    /// does not read, and guessing one would be worse than `__auto_type`.
    /// The element type of an array literal whose elements are all CALLS to
    /// functions this module declares, when they all return the same thing.
    ///
    /// ~92 of the remaining `__auto_type x = { ... }` errors are lists like
    /// `[cast_i8(1), cast_i8(2)]`. The literal inference refuses them because
    /// it reads literals and not return types -- and the map it needs,
    /// `fn_return_types`, is already built and already consulted a few hundred
    /// lines away. A lookup, not an invention: nothing here guesses a type,
    /// and a call to a function this module does not declare still refuses.
    ///
    /// All elements must agree. A mixed list has no single element type and
    /// `__auto_type` remains the honest answer for it.
    pub(crate) fn c_call_list_elem(&self, lit: &Node) -> Option<String> {
        if lit.kind != NodeKind::ExprArrayLiteral || lit.children.is_empty() {
            return None;
        }
        let mut found: Option<String> = None;
        for e in &lit.children {
            if e.kind != NodeKind::ExprCall {
                return None;
            }
            let rt = self.fn_return_types.get(&e.name)?.trim().to_string();
            if rt.is_empty() || rt == "void" {
                return None;
            }
            // ONLY a scalar return type. The first version took the return
            // type verbatim and emitted `[]Trit structures[2] = { ... }` --
            // t27 syntax in a C declarator, and two errors where there had
            // been one. An array, a slice, an optional or a pointer needs the
            // declarator machinery this branch does not have, and `__auto_type`
            // is the better answer until it does.
            if rt.starts_with('[') || rt.starts_with('?') || rt.starts_with('*')
                || rt.contains('(') || rt.contains("::")
            {
                return None;
            }
            match &found {
                None => found = Some(rt),
                Some(prev) if *prev == rt => {}
                Some(_) => return None,
            }
        }
        found
    }

    pub(crate) fn c_literal_list_elem(lit: &Node) -> Option<String> {
        if lit.kind != NodeKind::ExprArrayLiteral {
            return None;
        }
        // The answer was written on the emitter arm all along: "the parser
        // stores the literal's ELEMENT TEXT in extra_size ("1,2,3" for a list,
        // "0;4" for a repeat) with no children". `children` and `value` were
        // both searched and both empty; the field is `extra_size`, and the
        // comment naming it sits forty lines from the code that reads it.
        //
        // 334 of the remaining class are `{ 0 }` and every one arrives this
        // way.
        if lit.children.is_empty() {
            let text = lit.extra_size.trim();
            if text.is_empty() {
                return None;
            }
            // The repeat form `[v; n]`: the element is the part before `;`.
            let head = text.split(';').next().unwrap_or("").trim();
            let items: Vec<&str> = if text.contains(';') {
                vec![head]
            } else {
                text.split(',').map(str::trim).collect()
            };
            if items.is_empty() {
                return None;
            }
            let mut any_float = false;
            let mut any_negative = false;
            for v in items {
                if v.is_empty() {
                    return None;
                }
                let body = match v.strip_prefix('-') {
                    Some(rest) => {
                        any_negative = true;
                        rest
                    }
                    None => v,
                };
                if body.contains('.') {
                    // A C floating literal: AT MOST ONE dot, and at least one
                    // digit. `a.b` is a field access, `1.2.3` is not a number
                    // at all -- both refused. `1.` and `.5` ARE valid C and are
                    // accepted; requiring digits on both sides of the dot
                    // refused them, which a mutant on this line exposed by
                    // being BETTER than the guard for those two inputs.
                    let mut parts = body.split('.');
                    let head = parts.next().unwrap_or("");
                    let tail = parts.next().unwrap_or("");
                    if parts.next().is_some() {
                        return None;
                    }
                    let digits = |t: &str| t.chars().all(|c| c.is_ascii_digit());
                    if !digits(head) || !digits(tail) || (head.is_empty() && tail.is_empty()) {
                        return None;
                    }
                    any_float = true;
                } else if !body.chars().all(|c| c.is_ascii_digit() || c == '_') {
                    return None;
                }
            }
            return Some(if any_float {
                "f64"
            } else if any_negative {
                "i32"
            } else {
                "u32"
            }
            .to_string());
        }
        let mut any_float = false;
        let mut any_negative = false;
        for e in &lit.children {
            // SUBSUMED TODAY, and kept deliberately. A mutant deleting this
            // survives every test: an identifier, a call and a binary
            // expression all reach the checks below with an empty or
            // non-numeric `value`, so they are refused anyway -- probed, all
            // three still emit `__auto_type`. Unlike the `has_init` parameter
            // removed in the const path, this guard IS reachable; dropping it
            // would make correctness depend on the accident that non-literal
            // nodes carry no numeric text.
            // A NEGATIVE element is a unary expression, not a literal, so the
            // whole list was refused: 193 corpus lists contain one. Look
            // through a `-` to the literal underneath, and only that -- any
            // other unary operator keeps the list unnamed.
            let e: &Node = if e.kind == NodeKind::ExprUnary
                && e.extra_op == "-"
                && e.children.len() == 1
            {
                any_negative = true;
                &e.children[0]
            } else {
                e
            };
            if e.kind != NodeKind::ExprLiteral {
                return None;
            }
            // A STRING literal is an ExprLiteral whose `value` is the text
            // WITHOUT its quotes, so `["12", "34"]` passed the digit test and
            // the list was typed `uint32_t` -- "incompatible pointer to
            // integer conversion initializing 'uint32_t' with an expression of
            // type 'char *'", four of them in one file. The tag lives on the
            // node, exactly as the `#define` path upstream already knows.
            if e.extra_kind == "string" {
                return None;
            }
            let v = e.value.trim();
            if v.is_empty() {
                return None;
            }
            let body = v.strip_prefix('-').unwrap_or(v);
            if body.contains('.') || body.contains('e') || body.contains('E') {
                if body.chars().any(|c| c == '.') {
                    any_float = true;
                } else {
                    return None;
                }
            } else if !body.chars().all(|c| c.is_ascii_digit() || c == '_') {
                return None;
            }
        }
        // A negative element makes the list SIGNED. Emitting
        // `uint32_t x[2] = { 1, -1 }` was the first version of this and is
        // exactly the quiet wrong answer this whole class of repairs is meant
        // to avoid.
        //
        // `any_negative` is NOT reachable on this branch, and that is recorded
        // rather than assumed covered: a mutant forcing "u32" here survives
        // every test. An integer list carrying a negative takes the
        // `extra_size` path instead -- probed with `[1, -1]`, `[-1]` and
        // `[_]i32{1, -1}`; the last has an `extra_type` and never reaches this
        // function at all. The float case DOES arrive here (`[-1.5, 2.0]`) and
        // is answered by `any_float` before the sign matters. Kept for the
        // same reason as the `kind != ExprLiteral` test above: the branch is
        // reachable even though this particular combination has not been
        // produced, and dropping it would make correctness depend on that.
        Some(if any_float {
            "f64"
        } else if any_negative {
            "i32"
        } else {
            "u32"
        }
        .to_string())
    }

    pub(crate) fn c_array_field(ty: &str, fname: &str) -> Option<String> {
        let t = ty.trim();
        // The `;` test is REDUNDANT today and kept as intent: a mutant deleting
        // it survives the whole test file, because `[u8; 4]` reaches the
        // emptiness check below anyway (`find(']')` lands on the last char, so
        // the element comes out empty). Written down rather than left as a
        // guard that looks load-bearing -- and
        // `the_rust_spelling_field_keeps_its_own_by_value_struct` is what
        // actually pins that spelling's behaviour.
        if !t.starts_with('[') || t.contains(';') {
            return None;
        }
        let close = t.find(']')?;
        let size = t[1..close].trim();
        let elem = t[close + 1..].trim();
        if size.is_empty() || elem.is_empty() || size == "0" {
            return None;
        }
        // A nested `[2][3]u8` becomes `uint8_t f[2][3]`, which is ordinary C.
        let mut dims = vec![size.to_string()];
        let mut rest = elem;
        while rest.starts_with('[') && !rest.contains(';') {
            let c = rest.find(']')?;
            let d = rest[1..c].trim();
            if d.is_empty() || d == "0" {
                return None;
            }
            dims.push(d.to_string());
            rest = rest[c + 1..].trim();
        }
        if rest.is_empty() {
            return None;
        }
        let suffix: String = dims.iter().map(|d| format!("[{}]", d)).collect();
        Some(format!("{} {}{};", Self::param_type_to_c(rest), fname, suffix))
    }

    pub(crate) fn gen_c_struct(&mut self, node: &Node) {
        // Tagged, because the forward declaration above names the tag. An
        // anonymous `typedef struct { ... } Name;` cannot be forward-declared
        // at all -- there is no name to declare.
        self.write_line(&format!("struct {} {{", node.name));
        self.indent();

        for field in &node.children {
            self.write_indent();
            // A `[N]T` field is STORAGE, not a pointer: see `c_array_field`.
            // Asked before the mapping below, because that one lowers every
            // array spelling to `T*` and a field is the one position where
            // that is not merely lossy but wrong.
            if field.extra_size.is_empty() {
                if let Some(decl) = Self::c_array_field(&field.extra_type, &field.name) {
                    self.write_line(&decl);
                    continue;
                }
            }
            // W582: struct fields used `type_to_c`, which passes anything it
            // does not recognise through verbatim -- so a slice was `[]u8` and
            // an optional `?[]u8`, neither of which is C. `param_type_to_c`
            // already lowers both.
            let c_type = Self::param_type_to_c(&field.extra_type);
            let c_type = c_type.as_str();
            if !field.extra_size.is_empty() {
                // Array field
                self.write_line(&format!("{} {}[{}];", c_type, field.name, field.extra_size));
            } else {
                self.write_line(&format!("{} {};", c_type, field.name));
            }
        }

        self.dedent();
        self.write_line("};");
        self.write_line("");
    }

    /// C return type for a t27 return type: a tuple lowers to its hoisted
    /// struct typedef name, everything else to the usual C type.
    pub(crate) fn c_return_type(ty: &str) -> String {
        if let Some((name, _)) = Self::c_tuple_info(ty) {
            name
        } else {
            Self::param_type_to_c(ty)
        }
    }

    pub(crate) fn gen_c_fn_prototype(&mut self, node: &Node) {
        let ret_type = self.c_return_type_r(&node.extra_return_type);
        let ret_type = if ret_type.is_empty() {
            "void".to_string()
        } else {
            ret_type
        };

        self.write(&format!("{} {}(", ret_type, node.name));
        for (i, (pname, ptype)) in node.params.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            if let Some(decl) = self.c_static_array_param(ptype, pname) {
                self.write(&decl);
            } else {
                let c_type = self.param_type_to_c_r(ptype);
                self.write(&format!("{} {}", c_type, pname));
            }
        }
        if node.params.is_empty() {
            self.write("void");
        }
        self.write_line(");");
    }

    pub(crate) fn gen_c_fn(&mut self, node: &Node) {
        self.collect_scaffold_locals_c(&node.children);
        let ret_type = self.c_return_type_r(&node.extra_return_type);
        let ret_type = if ret_type.is_empty() {
            "void".to_string()
        } else {
            ret_type
        };
        // Track a tuple return type so an `ExprTuple` in a `return` can be
        // emitted as the matching C compound literal.
        self.current_ret_tuple_type =
            Self::c_tuple_info(&node.extra_return_type).map(|_| node.extra_return_type.clone());
        // Track the [T; N] return struct and every array-struct-typed name
        // (params now; locals join as their declarations are emitted).
        self.current_ret_array_type =
            self.c_array_info_r(&node.extra_return_type).map(|(n, _, _)| n);
        self.array_typed_names.clear();
        self.pointer_typed_names.clear();
        self.string_typed_names = Self::collect_string_typed(node);
        for (pname, ptype) in &node.params {
            if Self::c_array_info(ptype).is_some() {
                self.array_typed_names.insert(pname.clone());
            }
            // `*T` only. A slice `[]T` is also a C pointer, but `xs.len` on a
            // slice is not a struct field at all -- that is the `len` family
            // (#3464), and turning its dot into an arrow would move the error
            // without answering it.
            if ptype.trim_start().starts_with('*') {
                self.pointer_typed_names.insert(pname.clone());
            }
        }

        self.write(&format!("{} {}(", ret_type, node.name));
        for (i, (pname, ptype)) in node.params.iter().enumerate() {
            if i > 0 {
                self.write(", ");
            }
            if let Some(decl) = self.c_static_array_param(ptype, pname) {
                self.write(&decl);
            } else {
                let c_type = self.param_type_to_c_r(ptype);
                self.write(&format!("{} {}", c_type, pname));
            }
        }
        if node.params.is_empty() {
            self.write("void");
        }
        self.write_line(") {");

        self.indent();

        if node.children.is_empty() {
            self.write_indent();
            self.write_line("/* TODO: implement */");
        } else {
            for stmt in &node.children {
                self.gen_c_stmt(stmt);
            }
        }

        self.dedent();
        self.write_line("}");
        self.write_line("");
    }

    pub(crate) fn gen_c_test(&mut self, node: &Node) {
        self.collect_scaffold_locals_c(&node.children);
        // Convert test name to valid C identifier
        let fn_name = node.name.replace(|c: char| !c.is_alphanumeric(), "_");
        let fn_name = format!("test_{}", fn_name);
        self.current_ret_array_type = None;
        self.array_typed_names.clear();
        self.pointer_typed_names.clear();
        self.string_typed_names = Self::collect_string_typed(node);

        self.write_line(&format!("void {}(void) {{", fn_name));
        self.indent();

        // Test-block bindings ('b0 = f(...);') parse as StmtAssign, not
        // StmtLocal -- the same defect fixed for Verilog (#1894) and Zig.
        // Declare the FIRST assignment to each plain identifier (uint64_t holds
        // every t27 scalar); a tuple target binds the struct return once via
        // GNU __auto_type (gcc and clang) and peels .f0/.f1/...
        let mut bound: std::collections::HashSet<String> = std::collections::HashSet::new();
        // #2834: seeded EMPTY, this set did not know about the locals the block
        // already declares, so the FIRST assignment to an existing variable was
        // read as a fresh binding and emitted a SECOND declaration:
        //
        //     var packed: PackedTrit = 0;      ->  PackedTrit packed = 0;
        //     packed = pack_trit(.zero, 0, packed);
        //                                      ->  uint64_t packed = pack_trit(...);
        //     packed = pack_trit(.zero, 1, packed);
        //                                      ->  packed = pack_trit(...);
        //
        // One spurious declaration per variable, and the emitter contradicting
        // itself two lines later. `cc` calls it "redefinition of 'packed' with a
        // different type".
        //
        // The Verilog path has done this correctly since #1894 and says so in a
        // comment above its own seeding loop. Only the C path was missing it.
        for stmt in &node.children {
            if stmt.kind == NodeKind::StmtLocal && !stmt.name.is_empty() {
                bound.insert(stmt.name.clone());
            }
        }
        let mut tuple_ctr = 0u32;
        for stmt in &node.children {
            let fresh = stmt.kind == NodeKind::StmtAssign
                && stmt.children.len() >= 2
                && stmt.children[0].kind == NodeKind::ExprIdentifier
                && !stmt.children[0].name.is_empty()
                && bound.insert(stmt.children[0].name.clone());
            let tuple = stmt.kind == NodeKind::StmtAssign
                && stmt.children.len() >= 2
                && stmt.children[0].kind == NodeKind::ExprTuple
                && stmt.children[0]
                    .children
                    .iter()
                    .all(|e| e.kind == NodeKind::ExprIdentifier && !e.name.is_empty());
            if fresh {
                self.write_indent();
                // A binding whose RHS calls a [T; N]-returning fn is a struct
                // value, not a uint64_t.
                let arr_ty = if stmt.children[1].kind == NodeKind::ExprCall {
                    self.fn_return_types
                        .get(&stmt.children[1].name)
                        .cloned()
                        .and_then(|rt| self.c_array_info_r(&rt))
                        .map(|(n, _, _)| n)
                } else {
                    None
                };
                if let Some(n) = arr_ty {
                    self.array_typed_names.insert(stmt.children[0].name.clone());
                    self.write(&format!("{} {} = ", n, stmt.children[0].name));
                } else {
                    self.write(&format!("uint64_t {} = ", stmt.children[0].name));
                }
                self.gen_c_expr(&stmt.children[1]);
                self.write(";");
                self.write_line("");
                self.write_indent();
                self.write(&format!("(void){};", stmt.children[0].name));
                self.write_line("");
            } else if tuple {
                tuple_ctr += 1;
                let tmp = format!("__t27_tup{}", tuple_ctr);
                self.write_indent();
                self.write(&format!("__auto_type {} = ", tmp));
                self.gen_c_expr(&stmt.children[1]);
                self.write(";");
                self.write_line("");
                for (fi, e) in stmt.children[0].children.iter().enumerate() {
                    if e.name == "_" {
                        continue; // discarded element: never bind (a second `_` would redefine)
                    }
                    bound.insert(e.name.clone());
                    self.write_indent();
                    self.write(&format!("__auto_type {} = {}.f{};", e.name, tmp, fi));
                    self.write_line("");
                    self.write_indent();
                    self.write(&format!("(void){};", e.name));
                    self.write_line("");
                }
            } else {
                self.gen_c_stmt(stmt);
            }
        }

        if node.children.is_empty() {
            self.write_indent();
            self.write_line("/* TODO: implement test */");
        }

        self.dedent();
        self.write_line("}");
        self.write_line("");
    }

    pub(crate) fn gen_c_invariant(&mut self, node: &Node) {
        self.write_line(&format!("/* invariant: {} */", node.name));
        // W699 rung 9: an invariant BODY, not a single predicate.
        //
        // This function emits at MODULE SCOPE, which is right for the
        // `_Static_assert` it is built around and invalid for anything else. It
        // never mattered while braceless bodies were being discarded; once they
        // lower, C got
        //
        //     int32_t vals[3] = {...};        <- redefined by the next invariant
        //     while ((i < 3)) { ... }         <- "while loop outside of a function"
        //
        // A body with any statement that is not a bare expression goes in a
        // function, the way `gen_c_test` already does. The `_Static_assert` path
        // below is untouched: it still serves the single-predicate spelling,
        // which is what it was written for.
        let has_statements = node
            .children
            .iter()
            .any(|c| c.kind != NodeKind::StmtExpr);
        if has_statements {
            let fn_name = format!(
                "invariant_{}",
                node.name.replace(|c: char| !c.is_alphanumeric(), "_")
            );
            self.write_line(&format!("void {}(void) {{", fn_name));
            self.indent();
            for stmt in &node.children {
                self.gen_c_stmt(stmt);
            }
            self.dedent();
            self.write_line("}");
            return;
        }
        if node.children.is_empty() {
            self.write_line(&format!(
                "/* _Static_assert(1, \"invariant: {}\"); */",
                node.name
            ));
        } else {
            for stmt in &node.children {
                // Try to emit as _Static_assert if it's a simple expression
                self.write_indent();
                match stmt.kind {
                    NodeKind::StmtExpr => {
                        if !stmt.children.is_empty() {
                            // W583: `_Static_assert` needs a CONSTANT
                            // expression, and the W567 lowering wraps the
                            // condition in `assert(...)` -- so this emitted
                            // `_Static_assert(assert(f(x) == 3), "...")`, which
                            // is invalid twice over: `assert` is a runtime
                            // macro, and a function call is not constant.
                            //
                            // The condition is unwrapped, and an invariant that
                            // calls anything becomes a comment rather than
                            // invalid code. C cannot check it; saying so is
                            // better than emitting something that does not
                            // compile.
                            let cond = match &stmt.children[0] {
                                c if c.kind == NodeKind::ExprCall
                                    && c.name == "assert"
                                    && !c.children.is_empty() =>
                                {
                                    &c.children[0]
                                }
                                c => c,
                            };
                            let mut probe = CCodegen::new();
                            probe.gen_c_expr(cond);
                            let text = probe.output.clone();
                            // The test used to be "the text contains a
                            // parenthesis", which is not what makes an
                            // expression non-constant -- and `gen_c_expr`
                            // parenthesises its own binary expressions, so the
                            // verdict was largely triggered by the emitter one
                            // line above. `(MAX_STEPS > 0)` and
                            // `(DEBOUNCE_DELAY_MS == 618)` are integer constant
                            // expressions and were thrown away as if they were
                            // not: 1013 of the 2078 discarded invariants
                            // contain no call at all.
                            //
                            // What actually disqualifies an expression here is
                            // a FUNCTION CALL. `sizeof` is spelled like one and
                            // is constant, so it is excluded by name.
                            if !self.is_c_constant_expr(&text) {
                                self.write(&format!(
                                    "/* invariant {} is not a C constant expression: {} */\n",
                                    node.name,
                                    text.replace("/*", "").replace("*/", "")
                                ));
                            } else {
                                self.write("_Static_assert(");
                                self.write(&text);
                                self.write(&format!(", \"invariant: {}\");\n", node.name));
                            }
                        }
                    }
                    _ => {
                        self.gen_c_stmt(stmt);
                    }
                }
            }
        }
        self.write_line("");
    }

    pub(crate) fn gen_c_bench(&mut self, node: &Node) {
        let fn_name = node.name.replace(|c: char| !c.is_alphanumeric(), "_");
        let fn_name = if fn_name.starts_with("bench_") {
            fn_name
        } else {
            format!("bench_{}", fn_name)
        };

        // A bench is an ITEM, like a fn or a test, and cleared NEITHER set
        // before this. The pointer set made that visible: `cell` stayed in it
        // from a `*MemoryCell` parameter, and a test block's own `MemoryCell
        // cell;` was then written `cell->scope`, +38 errors in one file.
        self.pointer_typed_names.clear();
        self.array_typed_names.clear();
        self.string_typed_names = Self::collect_string_typed(node);
        self.write_line(&format!("void {}(void) {{", fn_name));
        self.indent();
        self.write_indent();
        self.write_line(&format!("/* bench: {} */", node.name));

        for stmt in &node.children {
            self.gen_c_stmt(stmt);
        }

        if node.children.is_empty() {
            self.write_indent();
            self.write_line("/* TODO: implement benchmark */");
        }

        self.dedent();
        self.write_line("}");
        self.write_line("");
    }

    pub(crate) fn gen_c_stmt(&mut self, node: &Node) {
        match node.kind {
            NodeKind::ExprReturn => {
                self.write_indent();
                self.write("return ");
                // The STATEMENT return, distinct from the expression one. The
                // first version of the #3445 guard set this flag in only ONE of
                // the two arms, and the returned struct literal took the cast
                // anyway -- the same "all the call sites" defect the guard
                // exists to prevent, one level up.
                let outer_return = self.c_in_return;
                self.c_in_return = true;
                if !node.children.is_empty() {
                    // A returned array literal needs the compound-literal cast
                    // to the fn's [T; N] struct; bare braces are not a C
                    // expression.
                    if node.children[0].kind == NodeKind::ExprArrayLiteral {
                        if let Some(name) = self.current_ret_array_type.clone() {
                            self.write(&format!("({})", name));
                        }
                    }
                    self.gen_c_expr(&node.children[0]);
                }
                self.c_in_return = outer_return;
                self.write_line(";");
            }
            NodeKind::StmtLocal
                if node.name.is_empty() && !node.extra_field.is_empty() =>
            {
                // Tuple-destructuring `let (s, d) = call()`: bind the call result
                // through a temp of the callee's hoisted tuple struct, then copy
                // each field (f0, f1, ...) into a typed local.
                let names: Vec<String> = node
                    .extra_field
                    .split(',')
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .collect();
                let tuple_ty = node.children.first().and_then(|init| {
                    if init.kind == NodeKind::ExprCall {
                        self.fn_return_types.get(&init.name).cloned()
                    } else {
                        None
                    }
                });
                let info = tuple_ty.as_deref().and_then(Self::c_tuple_info);
                match info {
                    Some((tname, elems)) if elems.len() == names.len() => {
                        let tmp = format!("__t_c{}", node.line);
                        self.write_indent();
                        self.write(&format!("{} {} = ", tname, tmp));
                        if let Some(init) = node.children.first() {
                            self.gen_c_expr(init);
                        }
                        self.write_line(";");
                        for (i, (nm, ety)) in names.iter().zip(elems.iter()).enumerate() {
                            self.write_indent();
                            self.write_line(&format!("{} {} = {}.f{};", ety, nm, tmp, i));
                        }
                    }
                    _ => {
                        let names: Vec<String> = node
                            .extra_field
                            .split(',')
                            .map(|n| n.trim().to_string())
                            .filter(|n| !n.is_empty())
                            .collect();
                        let init_is_tuple = node
                            .children
                            .first()
                            .is_some_and(|i| i.kind == NodeKind::ExprTuple);
                        if init_is_tuple {
                            // `let (a, b, c) = (x, y, z);` -- bind element-wise;
                            // discarded `_` elements are skipped.
                            let init = node.children.first().unwrap();
                            for (nm, val) in names.iter().zip(init.children.iter()) {
                                if nm == "_" {
                                    continue;
                                }
                                self.write_indent();
                                self.write(&format!("__auto_type {} = ", nm));
                                self.gen_c_expr(val);
                                self.write_line(";");
                                self.write_indent();
                                self.write_line(&format!("(void){};", nm));
                            }
                        } else {
                            // Unresolvable callee type: bind once via GNU
                            // __auto_type and peel .f0/.f1.
                            self.local_tuple_counter += 1;
                            let tmp = format!("__t27_lt{}", self.local_tuple_counter);
                            self.write_indent();
                            self.write(&format!("__auto_type {} = ", tmp));
                            if let Some(init) = node.children.first() {
                                self.gen_c_expr(init);
                            }
                            self.write_line(";");
                            for (fi, nm) in names.iter().enumerate() {
                                if nm == "_" {
                                    continue;
                                }
                                self.write_indent();
                                self.write_line(&format!(
                                    "__auto_type {} = {}.f{}; (void){};",
                                    nm, tmp, fi, nm
                                ));
                            }
                        }
                    }
                }
            }
            NodeKind::StmtLocal => {
                self.write_indent();
                // Tuple destructure: `let (a, b) = init;` -- C has no
                // destructuring, so bind the tuple struct once via GNU
                // __auto_type and peel .f0/.f1 (discarded `_` elements skipped).
                if node.name.is_empty() && !node.extra_field.is_empty() {
                    self.local_tuple_counter += 1;
                    let tmp = format!("__t27_lt{}", self.local_tuple_counter);
                    self.write(&format!("__auto_type {} = ", tmp));
                    if !node.children.is_empty() {
                        self.gen_c_expr(&node.children[0]);
                    }
                    self.write_line(";");
                    for (fi, ename) in node
                        .extra_field
                        .split(',')
                        .map(|e| e.trim())
                        .filter(|e| !e.is_empty())
                        .enumerate()
                    {
                        if ename == "_" {
                            continue;
                        }
                        self.write_indent();
                        self.write_line(&format!(
                            "__auto_type {} = {}.f{}; (void){};",
                            ename, tmp, fi, ename
                        ));
                    }
                    return;
                }
                let raw_type = &node.extra_type;
                // Rust-style array local: [T; N] name -> by-value struct local.
                if let Some((sname, _, _)) = self.c_array_info_r(raw_type) {
                    self.array_typed_names.insert(node.name.clone());
                    self.write(&format!("{} {}", sname, node.name));
                    if !node.children.is_empty() {
                        self.write(" = ");
                        self.gen_c_expr(&node.children[0]);
                    }
                    self.write_line(";");
                    return;
                }
                // Handle array local vars: [SIZE]TYPE name
                if raw_type.starts_with('[') {
                    if let Some(bracket_end) = raw_type.find(']') {
                        let size = &raw_type[1..bracket_end];
                        let elem = &raw_type[bracket_end + 1..];
                        // W583, again and in the other position. That note is
                        // 200 lines below, on `param_type_to_c`: the gate used
                        // to be `is_primitive`, "which lists only the integer
                        // scalars -- so `f32`, `f64`, `str`, `string` and
                        // `gf16` took the pass-through arm and reached C
                        // unmapped even after `type_to_c` learned them." The
                        // repair did not travel here, so a LOCAL array kept the
                        // pass-through and C received
                        //
                        //     GF16 x[4];   error: use of undeclared identifier 'GF16'
                        //
                        // while the same element is `uint16_t` in both a
                        // parameter (`uint16_t a[static 4]`) and a struct field
                        // (`uint16_t f[4];`). `type_to_c` passes a genuinely
                        // custom type through unchanged, so the gate only ever
                        // suppressed correct mappings -- the same sentence that
                        // retired it downstairs.
                        // `[]const u8` carries the qualifier INSIDE the
                        // element, so the element text is the literal
                        // "const u8" and C received `const u8* x` --
                        // "unknown type name 'u8'". `param_type_to_c` strips
                        // it for a slice parameter; the same strip is needed
                        // here.
                        let elem = elem.trim();
                        let (qual, elem) = match elem.strip_prefix("const ") {
                            Some(rest) => ("const ", rest.trim()),
                            None => ("", elem),
                        };
                        let c_elem = format!("{}{}", qual, Self::type_to_c(elem));
                        if size.is_empty() && node.children.is_empty() {
                            // A slice `[]T` has no compile-time length, and
                            // `uint8_t x[];` is not a definition -- clang says
                            // "definition of variable with array type needs an
                            // explicit size or an initializer".
                            //
                            // ONLY when there is no initialiser. `T x[] = {…}`
                            // is legal C and takes its size from the list, and
                            // rewriting that to `T* x = {…}` made the one
                            // corpus file carrying the shape WORSE -- measured,
                            // +5 errors and nothing better, which is how this
                            // condition got here.
                            self.write(&format!("{}* {}", c_elem, node.name));
                        } else {
                            self.write(&format!("{} {}[{}]", c_elem, node.name, size));
                        }
                    } else {
                        self.write(&format!("int {}", node.name));
                    }
                } else if raw_type.is_empty()
                    && node.children.first().is_some_and(|c| {
                        // An EMPTY slice literal that names its element type.
                        // `var d = []u8{}` reaches C as `__auto_type d = { 0 }`
                        // -- the type thrown away AND the length changed from
                        // zero to one. 478 of these in the specs, the largest
                        // shape left in the `__auto_type` class.
                        c.kind == NodeKind::ExprArrayLiteral
                            && c.children.is_empty()
                            && c.extra_size.trim().is_empty()
                            && !c.extra_type.trim().is_empty()
                            // ...AND the element type is one C will know. The
                            // first version trusted the spec: `[]u1{}` became
                            // `u1* a = NULL` and `[]Port{}` became `Port*`
                            // where no `Port` is declared anywhere -- two files
                            // got WORSE, trading one diagnostic for two. A
                            // lowering that names a type must check the header
                            // carries it.
                            && {
                                let e = c.extra_type.trim();
                                Self::type_to_c(e) != e || self.c_declared_type_names.contains(e)
                            }
                    })
                {
                    // A slice is a pointer everywhere else in this backend, so
                    // an empty one is a null pointer -- which is also the only
                    // honest length. `T x[0]` is not ISO C, and `T x[1] = {0}`
                    // would answer a question about emptiness with a one.
                    let lit = node.children.first().unwrap();
                    let c_ty = Self::param_type_to_c(&format!("[]{}", lit.extra_type.trim()));
                    self.write(&format!("{} {} = NULL", c_ty, node.name));
                    // The initialiser is written HERE and the shared tail is
                    // skipped: the literal it would emit is the `{ 0 }` this
                    // branch exists to replace.
                    self.write_line(";");
                    return;
                } else if raw_type.is_empty()
                    && node
                        .children
                        .first()
                        .is_some_and(|c| {
                            c.kind == NodeKind::ExprArrayLiteral
                                // Not `!children.is_empty()`: the parser keeps
                                // a bare list's elements in `extra_size` and
                                // leaves `children` EMPTY, which is why every
                                // `{ 0 }` was still reaching `__auto_type`.
                                && (!c.children.is_empty() || !c.extra_size.trim().is_empty())
                                // The literal's own element type when it has
                                // one, and otherwise the type of its first
                                // element if that is a struct literal --
                                // `[W{...}, W{...}]` carries `W` on the child,
                                // not on the array. Without this the array fell
                                // to `__auto_type x = { ... }`, which is the
                                // largest single error class in the generated
                                // corpus.
                                && (!c.extra_type.is_empty()
                                    || c.children.first().is_some_and(|e| {
                                        e.kind == NodeKind::ExprStructLit && !e.name.is_empty()
                                    })
                                    // A bare list of NUMERIC LITERALS carries
                                    // its type nowhere -- not on the array, not
                                    // on a child -- and it is what remained of
                                    // the largest error class: 1401 of
                                    // `__auto_type x = { 1, 2, 3 }`. Rust and
                                    // Zig infer it; C cannot, so it has to be
                                    // named. See `c_literal_list_elem`.
                                    || Self::c_literal_list_elem(c).is_some()
                                    // ... and a list of calls, whose element
                                    // type is a LOOKUP in `fn_return_types`.
                                    || self.c_call_list_elem(c).is_some())
                        })
                {
                    // W699 rung 3: `const vals = [_]i32{...}` has no annotation,
                    // so the arm below reached for GNU `__auto_type` -- and
                    // `__auto_type x = { ... }` is not C: "cannot use
                    // '__auto_type' with initializer list". The literal carries
                    // its own element type and its own length; use them.
                    let lit = node.children.first().unwrap();
                    let elem: String = if !lit.extra_type.is_empty() {
                        lit.extra_type.clone()
                    } else if let Some(t) = Self::c_literal_list_elem(lit) {
                        t
                    } else if let Some(t) = self.c_call_list_elem(lit) {
                        t
                    } else {
                        // Recovered from the first element; the condition above
                        // established it is a named struct literal.
                        lit.children.first().map(|e| e.name.clone()).unwrap_or_default()
                    };
                    // W583, third instance. The `is_primitive` gate lists only
                    // the integer scalars, so `f32`, `f64`, `str` and `gf16`
                    // took the pass-through arm; `type_to_c` passes a genuinely
                    // custom type through unchanged, which is what a struct
                    // name needs anyway.
                    let c_elem = Self::type_to_c(&elem).to_string();
                    let n = if lit.children.is_empty() {
                        Self::c_literal_list_len(lit).unwrap_or(0)
                    } else {
                        lit.children.len()
                    };
                    self.write(&format!("{} {}[{}]", c_elem, node.name, n));
                } else {
                    let inferred_arr = if raw_type.is_empty() {
                        node.children
                            .first()
                            .filter(|c| c.kind == NodeKind::ExprCall)
                            .and_then(|c| self.fn_return_types.get(&c.name).cloned())
                            .and_then(|rt| self.c_array_info_r(&rt))
                            .map(|(n, _, _)| n)
                    } else {
                        None
                    };
                    let c_type = if let Some(n) = inferred_arr {
                        self.array_typed_names.insert(node.name.clone());
                        n
                    } else if !raw_type.is_empty() {
                        self.param_type_to_c_r(raw_type)
                    } else if let Some(w) = node
                        .children
                        .first()
                        .and_then(Codegen::zig_int_literal_default_type)
                    {
                        // Untyped integer-literal locals must not default to
                        // C's signed int: 0xFFFFFFFF as int is -1 and every
                        // unsigned comparison against it inverts (the same
                        // class the Zig backend fixed as comptime_int).
                        if w == "u64" { "uint64_t".to_string() } else { "uint32_t".to_string() }
                    } else if self.init_is_void_call(node) {
                        // `when result = f(input)` where `f` returns nothing.
                        // `__auto_type` cannot deduce from `void` -- "variable
                        // has incomplete type 'void'" -- and there is no value
                        // to bind. Emit the CALL and drop the binding; the
                        // clause's effect is the call.
                        //
                        // Only for functions this module declares WITHOUT a
                        // return type. An undeclared callee is a different fact
                        // and keeps its old treatment, or the arm would silently
                        // swallow every unresolved name.
                        if let Some(init) = node.children.first() {
                            self.gen_c_expr(init);
                        }
                        self.write_line(";");
                        return;
                    } else if let Some(t) = self.scaffold_locals_c.get(&node.name).cloned() {
                        // A scaffold binding: typed from its consumer, not from
                        // its initialiser. Same recovery Zig made in W585.
                        //
                        // The ZERO has to be written as a compound literal, not
                        // as `0`. The previous pass recovered the type and left
                        // the initialiser to `gen_c_expr`, which writes `0` for
                        // the scaffold call -- correct for a scalar and not an
                        // initialiser at all for a struct:
                        //
                        //     EmbeddingWeights input = 0;
                        //     error: initializing 'EmbeddingWeights' with an
                        //            expression of incompatible type 'int'
                        //
                        // 15 specs carried that as their ONLY remaining error
                        // family. `(T){0}` is valid for every complete object
                        // type, scalars included, so one spelling serves both.
                        self.write(&format!("{} {} = ({}){{0}};", t, node.name, t));
                        self.write_line("");
                        return;
                    } else if !node.children.is_empty() {
                        // GNU `__auto_type`: the type follows the INITIALISER,
                        // which is what Rust's `let` and Zig's `const` do.
                        // The `int` fallback below caught everything the two
                        // arms above miss -- a CALL among them -- and silently
                        // truncated it: `const v = big()` with `big() -> u64`
                        // made C print 1 where Rust and Zig print 4294967297,
                        // and the C compiled without a diagnostic.
                        //
                        // Same builtin the tuple-destructure paths above
                        // already emit, so it costs no new portability.
                        "__auto_type".to_string()
                    } else {
                        // No initialiser: `__auto_type` has nothing to follow.
                        "int".to_string()
                    };
                    self.write(&format!("{} {}", c_type, node.name));
                }
                if !node.children.is_empty() {
                    self.write(" = ");
                    self.gen_c_expr(&node.children[0]);
                }
                self.write_line(";");
            }
            NodeKind::StmtAssign => {
                self.write_indent();
                if node.children.len() >= 2 {
                    // Check for _ = expr (discard) pattern
                    let is_discard = node.children[0].kind == NodeKind::ExprIdentifier
                        && node.children[0].name == "_";
                    if is_discard {
                        self.write("(void)");
                        self.gen_c_expr(&node.children[1]);
                    } else {
                        self.gen_c_expr(&node.children[0]);
                        self.write(&assign_op_text(&node.extra_op));
                        self.gen_c_expr(&node.children[1]);
                    }
                }
                self.write_line(";");
            }
            NodeKind::StmtIf => {
                self.gen_c_if_stmt(node);
            }
            NodeKind::StmtWhile => {
                self.gen_c_while_stmt(node);
            }
            NodeKind::StmtFor => {
                self.gen_c_for_stmt(node);
            }
            NodeKind::StmtForRange => {
                self.gen_c_for_range_stmt(node);
            }
            NodeKind::StmtBreak => {
                self.write_line("break;");
            }
            NodeKind::StmtContinue => {
                self.write_line("continue;");
            }
            NodeKind::StmtExpr => {
                self.write_indent();
                if !node.children.is_empty() {
                    self.gen_c_expr(&node.children[0]);
                }
                self.write_line(";");
            }
            _ => {
                self.write_indent();
                self.gen_c_expr(node);
                self.write_line(";");
            }
        }
    }

    pub(crate) fn gen_c_if_stmt(&mut self, node: &Node) {
        self.write_indent();
        self.write("if (");
        if !node.children.is_empty() {
            self.gen_c_expr(&node.children[0]);
        }
        self.write_line(") {");

        self.indent();
        if node.children.len() > 1 {
            for stmt in &node.children[1].children {
                self.gen_c_stmt(stmt);
            }
        }
        self.dedent();

        if node.children.len() > 2 {
            let else_block = &node.children[2];
            if else_block.children.len() == 1 && else_block.children[0].kind == NodeKind::StmtIf {
                self.write_indent();
                self.write("} else ");
                self.gen_c_if_stmt_inline(&else_block.children[0]);
            } else {
                self.write_indent();
                self.write_line("} else {");
                self.indent();
                for stmt in &else_block.children {
                    self.gen_c_stmt(stmt);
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

    pub(crate) fn gen_c_if_stmt_inline(&mut self, node: &Node) {
        self.write("if (");
        if !node.children.is_empty() {
            self.gen_c_expr(&node.children[0]);
        }
        self.write_line(") {");

        self.indent();
        if node.children.len() > 1 {
            for stmt in &node.children[1].children {
                self.gen_c_stmt(stmt);
            }
        }
        self.dedent();

        if node.children.len() > 2 {
            let else_block = &node.children[2];
            if else_block.children.len() == 1 && else_block.children[0].kind == NodeKind::StmtIf {
                self.write_indent();
                self.write("} else ");
                self.gen_c_if_stmt_inline(&else_block.children[0]);
            } else {
                self.write_indent();
                self.write_line("} else {");
                self.indent();
                for stmt in &else_block.children {
                    self.gen_c_stmt(stmt);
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

    pub(crate) fn gen_c_while_stmt(&mut self, node: &Node) {
            // `while (cond) : (step) { body }` has THREE children: condition,
            // continue expression, body. Reading children[1] as the body made
            // the step the whole loop and dropped the real one. C has no
            // continue expression, so the step is emitted as the LAST statement
            // of the body -- correct for every site in the corpus, none of
            // which contains a `continue`, and stated here because a `continue`
            // would skip it.
        self.write_indent();
        self.write("while (");
        if !node.children.is_empty() {
            self.gen_c_expr(&node.children[0]);
        }
        self.write_line(") {");

        self.indent();
        let body_idx = node.children.len().saturating_sub(1);
        if node.children.len() > 1 {
            for stmt in &node.children[body_idx].children {
                self.gen_c_stmt(stmt);
            }
            if body_idx > 1 {
                self.gen_c_stmt(unwrap_single(&node.children[1]));
            }
        }
        self.dedent();
        self.write_indent();
        self.write_line("}");
    }

    pub(crate) fn gen_c_for_stmt(&mut self, node: &Node) {
        // The comment here used to say "emit as a for loop with index" and the
        // code emitted `{ body }` -- no induction variable, no bound, no
        // increment. `for (0..1000) |_| { ... }` ran its body ONCE, in output
        // `cc` accepts without a diagnostic. 373 of the 531 `for` statements in
        // the corpus iterate a literal range, so that is the case worth
        // lowering properly.
        let body_idx = node.children.len().saturating_sub(1);
        // The range is an ExprBinary whose extra_op is "..", NOT the ExprRange
        // variant -- that variant is declared in NodeKind and constructed
        // nowhere, so matching on it matched nothing and the block below kept
        // running.
        if body_idx == 1
            && node.children[0].kind == NodeKind::ExprBinary
            && node.children[0].extra_op == ".."
            && node.children[0].children.len() == 2
        {
            // A capture of `_` names nothing the body can read, so the counter
            // gets a reserved name instead; anything else is the body's own
            // variable and must keep its spelling.
            let cap = node
                .params
                .first()
                .map(|(n, _)| n.clone())
                .unwrap_or_default();
            let var = if cap.is_empty() || cap == "_" {
                "__t27_i".to_string()
            } else {
                cap
            };
            self.write_indent();
            self.write(&format!("for (int {var} = "));
            self.gen_c_expr(&node.children[0].children[0]);
            self.write(&format!("; {var} < "));
            self.gen_c_expr(&node.children[0].children[1]);
            self.write_line(&format!("; {var}++) {{"));
            self.indent();
            for stmt in &node.children[body_idx].children {
                self.gen_c_stmt(stmt);
            }
            self.dedent();
            self.write_indent();
            self.write_line("}");
            return;
        }
        // Everything else still becomes a bare block, and the comment now says
        // so rather than describing a loop that is not there.
        self.write_indent();
        self.write_line("/* for-each over a non-range iterable: body emitted ONCE, not looped */");
        self.write_indent();
        self.write_line("{");
        self.indent();

        // Emit body
        let body_idx = node.children.len().saturating_sub(1);
        if !node.children.is_empty() {
            for stmt in &node.children[body_idx].children {
                self.gen_c_stmt(stmt);
            }
        }

        self.dedent();
        self.write_indent();
        self.write_line("}");
    }

    pub(crate) fn gen_c_for_range_stmt(&mut self, node: &Node) {
        let var = &node.name;
        self.write_indent();
        if node.children.len() >= 2 {
            self.write(&format!("for (int {var} = "));
            self.gen_c_expr(&node.children[0]);
            self.write(&format!("; {var} < "));
            self.gen_c_expr(&node.children[1]);
            self.write(&format!("; {var}++)"));
        }
        self.write_line(" {");
        self.indent();
        if node.children.len() > 2 {
            for stmt in &node.children[2].children {
                self.gen_c_stmt(stmt);
            }
        }
        self.dedent();
        self.write_indent();
        self.write_line("}");
    }

    /// Map a t27/Zig type to C for use in parameter/return positions
    /// Bindings made by the scaffold helpers, typed from their consumer.
    ///
    /// Verilog's W660 needed none of this: its bindings are already declared as
    /// a `reg` of the right width, so the literal `0` carries the type. C has no
    /// such declaration, and `__auto_type input = 0` makes an `int`. Measured:
    /// writing a plain `0` moved `call to undeclared function` from 86 to 13 and
    /// raised `incompatible integer to pointer conversion` to 68, with the accept
    /// count unchanged -- one error family traded for another. The type has to
    /// come from the consumer.
    /// Whether an expression mentions the identifier `undefined` anywhere.
    ///
    /// Not just at the top: the clause arrives as `result != undefined`, so the
    /// identifier is a child of the comparison, and a check that looked only at
    /// the node itself would find nothing and change no output.
    pub(crate) fn mentions_undefined(node: Option<&Node>) -> bool {
        let Some(n) = node else { return false };
        if n.kind == NodeKind::ExprIdentifier && n.name == "undefined" {
            return true;
        }
        n.children.iter().any(|c| Self::mentions_undefined(Some(c)))
    }

    /// Whether this local's initialiser is a call to a function this module
    /// declares with no return type.
    ///
    /// `fn_return_types` holds an entry only when `extra_return_type` is
    /// non-empty, so "absent" means either void OR undeclared. Those are
    /// different facts: `fn_param_types` has an entry for every function in the
    /// module, so the pair separates them.
    pub(crate) fn init_is_void_call(&self, node: &Node) -> bool {
        let Some(init) = node.children.first() else {
            return false;
        };
        if init.kind != NodeKind::ExprCall {
            return false;
        }
        if !self.fn_param_types.contains_key(&init.name) {
            return false;
        }
        // Two spellings of the same thing: an omitted return type leaves no
        // entry, and an explicit `-> void` leaves one whose value is "void".
        // Checking only for absence missed 80 specs, all of which say it out
        // loud.
        match self.fn_return_types.get(&init.name) {
            None => true,
            Some(t) => t.trim() == "void",
        }
    }

    pub(crate) fn collect_scaffold_locals_c(&mut self, stmts: &[Node]) {
        self.scaffold_locals_c.clear();
        let mut names: std::collections::HashSet<String> = std::collections::HashSet::new();
        Self::collect_scaffold_names_c(stmts, &mut names);
        if names.is_empty() {
            return;
        }
        let params = self.fn_param_types.clone();
        let mut found: Vec<(String, String)> = Vec::new();
        Self::visit_calls_c(stmts, &mut |call: &Node| {
            let Some(sig) = params.get(&call.name) else {
                return;
            };
            for (i, arg) in call.children.iter().enumerate() {
                if arg.kind != NodeKind::ExprIdentifier || !names.contains(&arg.name) {
                    continue;
                }
                if let Some(ty) = sig.get(i) {
                    let c = Self::param_type_to_c(ty);
                    if !c.is_empty() {
                        found.push((arg.name.clone(), c));
                    }
                }
            }
        });
        for (name, ty) in found {
            self.scaffold_locals_c.insert(name, ty);
        }
    }

    pub(crate) fn collect_scaffold_names_c(stmts: &[Node], out: &mut std::collections::HashSet<String>) {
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
            Self::collect_scaffold_names_c(&stmt.children, out);
        }
    }

    pub(crate) fn visit_calls_c(nodes: &[Node], f: &mut impl FnMut(&Node)) {
        for n in nodes {
            if n.kind == NodeKind::ExprCall {
                f(n);
            }
            Self::visit_calls_c(&n.children, f);
        }
    }

    pub(crate) fn param_type_to_c(ty: &str) -> String {
        // A TUPLE, in any position. The hoisted `t27_tuple_*` struct already
        // existed and was consulted by `c_return_type_r` alone, so a tuple in a
        // parameter, a struct field or a local reached C as the t27 text:
        //
        //     int32_t probe(H h, (u8, i32) t);
        //     struct H { (u8, i32) f; };
        //
        // neither of which is C. Both halves were missing and only one was
        // obvious: the use sites did not consult this, AND the typedef
        // collection considered only a return type and a destructured call's
        // return type. Naming the struct without emitting it is WORSE than the
        // t27 text -- `unknown type name 't27_tuple_uint8_t_int32_t'` -- which
        // is what the first attempt produced.
        //
        // Corpus population is ZERO: no spec puts a tuple in these positions
        // today, and that is said here rather than left implied.
        if let Some((name, _)) = Self::c_tuple_info(ty) {
            return name;
        }
        // A dotted foreign type (`std.mem.Allocator`) has no C spelling at all.
        // It reached the header as `std.mem.Allocator x;`, which is not C;
        // `void*` is the honest lowering and what a hand-written binding uses.
        if ty.contains('.') && !ty.starts_with('[') {
            return "void*".to_string();
        }

        // Optional: C has no such type, and NULL is its conventional encoding.
        // Before W581 the `?` never reached here (the lexer dropped it) and an
        // optional silently became a plain value; now it arrives, and emitting
        // it verbatim produced `?[]u8 field;`, which is not C.
        if let Some(inner) = ty.strip_prefix('?') {
            let base = Self::param_type_to_c(inner.trim());
            return if base.ends_with('*') {
                base
            } else {
                format!("{}*", base)
            };
        }
        // Prefix pointer: t27 spells it `*T`, C spells it `T*`. There was no
        // arm for this, so the text passed through verbatim and the header read
        //
        //     uint64_t set(*Bitmap bitmap);
        //
        // where C parses `Bitmap` as the declared NAME with an implicit-int
        // type, then finds a second identifier: "type specifier missing" and
        // "expected ')'". 52 generated files carried it.
        if let Some(inner) = ty.strip_prefix('*') {
            let base = Self::param_type_to_c(inner.trim());
            return format!("{}*", base);
        }
        // Slice types: []Type → Type*, including the `[]const T` spelling --
        // without stripping `const` the inner type was the literal string
        // "const u8" and C received `[]const u8* positional;`.
        if let Some(inner) = ty.strip_prefix("[]") {
            let inner = inner.trim();
            let inner = inner.strip_prefix("const ").unwrap_or(inner).trim();
            let c_inner = if inner.starts_with("[]") || inner.starts_with('?') {
                // A slice of slices (`[][]const u8`) or of optionals: map the
                // inner type properly instead of passing t27 syntax through.
                Self::param_type_to_c(inner)
            } else {
                Self::type_to_c(inner).to_string()
            };
            return format!("{}*", c_inner);
        }
        // Rust-style array types: [T; N] → by-value struct (t27#1944). The
        // old T* lowering could not survive a return position and split the
        // type system in two.
        if let Some((name, _, _)) = Self::c_array_info(ty) {
            return name;
        }
        // Array types: [SIZE]Type → Type* (pointer in param position)
        if ty.starts_with('[') {
            if let Some(bracket_end) = ty.find(']') {
                let elem = ty[bracket_end + 1..].trim();
                if !elem.is_empty() {
                    return format!("{}*", Self::type_to_c(elem));
                }
                // W584: `[T]` -- the element is INSIDE the brackets, a
                // Rust-style slice spelling. Taking the text after `]` gave an
                // empty type and C received `* resources;`.
                let inner = ty[1..bracket_end].trim();
                if !inner.is_empty() {
                    return format!("{}*", Self::param_type_to_c(inner));
                }
            }
        }
        // W583: this used to be gated on `is_primitive`, which lists only the
        // integer scalars -- so `f32`, `f64`, `str`, `string` and `gf16` took
        // the pass-through arm and reached C unmapped even after `type_to_c`
        // learned them. `type_to_c` already passes genuinely custom types
        // through, so the gate only ever suppressed correct mappings.
        Self::type_to_c(ty).to_string()
    }

    pub(crate) fn gen_c_expr(&mut self, node: &Node) {
        match node.kind {
            NodeKind::ExprLiteral => {
                // The lexer strips the surrounding quotes and stores the raw
                // text, tagging the node `extra_kind == "string"`. Zig reads
                // that tag (W560), Verilog reads it, the typechecker reads it
                // -- and this emitter never did, so every string literal was
                // written back as a bare identifier:
                //
                //     let s = "hello world"      ->  __auto_type s = hello world;
                //     const NAME : str = "trinity" -> #define NAME trinity
                //
                // The second is worse than a compile error: a `#define` of a
                // bare word is valid C, so it lands in the output and fails
                // wherever it is used, or silently expands to something else.
                //
                // The lexer UNESCAPES as it reads, so the value here holds real
                // newlines and quotes; they have to be written back escaped.
                if node.extra_kind == "string" {
                    self.write(&format!("\"{}\"", Codegen::zig_escape(&node.value)));
                    return;
                }
                // Zig and Rust write `100_000_000`; C does not. The separator
                // reached the output verbatim and `cc` reads it as a suffix:
                // `invalid suffix '_000_000' on integer constant`. 97 lines
                // across 35 specs.
                let stripped;
                let val = if Self::is_separated_number(&node.value) {
                    stripped = node.value.replace('_', "");
                    &stripped
                } else {
                    &node.value
                };
                if val == "true" {
                    self.write("true");
                } else if val == "false" {
                    self.write("false");
                } else if val.starts_with("[_]") || val.starts_with("[") && val.contains('{') {
                    // Zig array literal: [_]u8{ 0xFF, 0x55, ... } → { 0xFF, 0x55, ... }
                    if let Some(brace_start) = val.find('{') {
                        self.write(&val[brace_start..]);
                    } else {
                        self.write(val);
                    }
                } else {
                    self.write(val);
                }
            }
            NodeKind::ExprIdentifier => {
                let name = &node.name;
                // `TokenKind::KwFn` is the SAME enum-member reference the field
                // -access arm handles, spelled with a path instead of a dot,
                // and the parser keeps a path in ONE identifier's name. Fixing
                // only the dotted spelling one pass earlier left 917 `X::Y`
                // occurrences in the generated C, of which 538 name an enum
                // this translation unit declares.
                // No guard against a multi-segment path here: a variant name
                // is an identifier, so `c_enum_variants` can never hold
                // `b::c`, and a `!member.contains("::")` test could not change
                // the outcome. It was written, found unreachable, and removed.
                if let Some((base, member)) = name.split_once("::") {
                    if let Some(c) = self.c_enum_constant(base, member) {
                        self.write(&c);
                        return;
                    }
                }
                // Map Zig-specific identifiers to C equivalents
                if name == "undefined" {
                    self.write("{0}");
                } else if name.starts_with("[_]") || (name.starts_with('[') && name.contains(']')) {
                    // Array type used as value (shouldn't happen, but fallback)
                    self.write(&format!("/* {} */", name));
                } else {
                    self.write(name);
                }
            }
            NodeKind::ExprEnumValue => {
                // THE THIRD SPELLING of an enum member. `Trit.pos` and
                // `Trit::pos` are handled elsewhere; this is Zig's INFERRED
                // literal, `.pos`, whose type comes from context:
                //
                //     return switch (a) { .neg => .pos, .zero => .zero, ... };
                //
                // C got `POS`, `NEG`, `ZERO` -- the member upper-cased with no
                // type prefix, which nothing declares. Measured 2026-09-08: 788
                // diagnostics in FOUR files, filed for eight passes as "those
                // bare names appear nowhere in the specs" -- true of the text,
                // false of its origin.
                //
                // The owner is looked up rather than guessed. On 2026-09-08,
                // 775 of the corpus's 798 (unit, variant) pairs were declared
                // by exactly ONE enum in their translation unit; the rest --
                // `ERROR` in two enums, `PTR`, `SRV`, `TXT` -- stay as they
                // were, because choosing between two owners would be a guess
                // and the loud form names the real ambiguity.
                if let Some(owner) = self.c_unique_enum_owner(&node.name) {
                    self.write(&format!("{}_{}", owner.to_uppercase(), node.name.to_uppercase()));
                    return;
                }
                self.write(&node.name.to_uppercase());
            }
            NodeKind::ExprCall => {
                // `cast_i8(x)` is a CAST, not a call. The Zig backend has said
                // so since W570 -- `@as(i8, @intCast(x))` -- and its comment
                // records the same fact this campaign filed as a blocker:
                // "`cast_i8(` alone appears 1,100 times and is defined nowhere
                // in the corpus". Declared nowhere was true; *therefore
                // unfixable* was not. C is the backend that had no answer:
                // `cast_i8` 1079 uses, `cast_i16` 38, `cast_i32` 2.
                //
                // Integers only, exactly as Zig has it: a float cast needs a
                // different conversion and guessing between them would be a
                // silent semantic choice. Guarded by the declared functions, so
                // a spec that defines its own `cast_i8` keeps it.
                // `abs(x)` becomes the type-generic macro; see the preamble.
                if node.name == "abs"
                    && node.children.len() == 1
                    && !self.fn_param_types.contains_key(&node.name)
                {
                    self.write("t27_abs(");
                    self.gen_c_expr(&node.children[0]);
                    self.write(")");
                    return;
                }
                if node.children.len() == 1 && !self.fn_param_types.contains_key(&node.name) {
                    if let Some(target) = node.name.strip_prefix("cast_") {
                        if is_integer_type_suffix(target) {
                            self.write(&format!("(({})(", Self::type_to_c(target)));
                            self.gen_c_expr(&node.children[0]);
                            self.write("))");
                            return;
                        }
                    }
                }
                // `s.len()` -- one of the two spellings; see `string_len_base`.
                if let Some(base) = Self::string_len_base(node, &self.string_typed_names) {
                    self.write(&format!("strlen({})", base));
                    return;
                }
                let fname = &node.name;
                // The third call-site of the scaffold class. `default_input()`
                // and `valid_input()` are TEMPLATE SCAFFOLD, not functions: 571
                // test blocks call them and nothing in the tree defines either.
                // Zig resolved them in W585, Verilog in W660 -- whose comment
                // names its sibling and stops there. Nobody grepped the C path.
                if matches!(fname.as_str(), "default_input" | "valid_input")
                    && node.children.is_empty()
                {
                    self.write("0");
                    return;
                }
                // A `then` clause lowers to `assert(cond)` with ONE child.
                // C has no `undefined`, and `{0}` -- what the identifier arm
                // writes for it -- is a brace initialiser, not an operand, so
                // `assert((result != {0}))` is "expected expression". Writing
                // `0` instead would assert something the spec does not claim,
                // and `(typeof(result)){0}` is still illegal for a struct.
                // The Zig backend's own comment records that these tests
                // "constrain the value not at all"; saying so is honest.
                if fname == "assert"
                    && node.children.len() == 1
                    && Self::mentions_undefined(node.children.first())
                {
                    self.write("/* t27: `!= undefined` constrains nothing (W585) */");
                    return;
                }
                if fname == "assert" && node.children.len() == 2 {
                    // t27 assert(cond, "msg"): C's assert macro takes ONE argument
                    // and the message literal must be re-quoted (the parser stores
                    // string contents unquoted).
                    self.write("t27_assert(");
                    self.gen_c_expr(&node.children[0]);
                    let msg = node.children[1]
                        .value
                        .trim_matches('"')
                        .replace('\\', "\\\\")
                        .replace('"', "\\\"");
                    self.write(", \"");
                    self.write(&msg);
                    self.write("\")");
                } else if fname == "@compileAssert" {
                    self.write("_Static_assert(");
                    if !node.children.is_empty() {
                        self.gen_c_expr(&node.children[0]);
                    }
                    self.write(", \"compile assert\")");
                } else if fname.starts_with("@setEvalBranchQuota") || fname == "@setEvalBranchQuota"
                {
                    // Zig comptime hint — emit as comment
                    self.write("/* @setEvalBranchQuota(");
                    for (i, arg) in node.children.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        self.gen_c_expr(arg);
                    }
                    self.write(") */");
                } else if fname == "std.testing.expectEqual" {
                    // Zig test assert: std.testing.expectEqual(expected, actual) → assert(expected == actual)
                    self.write("assert(");
                    if node.children.len() >= 2 {
                        self.gen_c_expr(&node.children[0]);
                        self.write(" == ");
                        self.gen_c_expr(&node.children[1]);
                    }
                    self.write(")");
                } else if fname == "std.testing.expect" {
                    // Zig test expect: std.testing.expect(cond) → assert(cond)
                    self.write("assert(");
                    if !node.children.is_empty() {
                        self.gen_c_expr(&node.children[0]);
                    }
                    self.write(")");
                } else if fname == "@as" {
                    // Zig @as(Type, value) → (Type)(value) in C
                    //
                    // W699 rung 9: the type argument was emitted as an
                    // EXPRESSION, so `@as(usize, x)` became `(usize)(x)` --
                    // "use of undeclared identifier 'usize'". Every other site
                    // in this backend maps a t27 type name through `type_to_c`;
                    // this one printed the identifier it found. Invisible until
                    // the bodies containing these casts stopped being discarded.
                    if node.children.len() >= 2 {
                        self.write("(");
                        let ty = &node.children[0];
                        if ty.kind == NodeKind::ExprIdentifier && !ty.name.is_empty() {
                            self.write(Self::type_to_c(&ty.name));
                        } else {
                            self.gen_c_expr(ty);
                        }
                        self.write(")(");
                        self.gen_c_expr(&node.children[1]);
                        self.write(")");
                    } else if !node.children.is_empty() {
                        self.gen_c_expr(&node.children[0]);
                    }
                } else if fname == "@intCast" || fname == "@truncate" {
                    // Zig cast builtins → pass through the value argument
                    if !node.children.is_empty() {
                        self.write("(");
                        self.gen_c_expr(&node.children[0]);
                        self.write(")");
                    }
                } else if fname.starts_with("gf16_") {
                    // GF16 builtins — emit as function call
                    self.write(fname);
                    self.write("(");
                    for (i, arg) in node.children.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        self.gen_c_expr(arg);
                    }
                    self.write(")");
                } else {
                    self.write(fname);
                    self.write("(");
                    // An array literal in an argument needs the compound-
                    // literal cast; bare braces are not a C expression. The
                    // element type comes from the CALLEE's declared parameter,
                    // so nothing is inferred from the elements. The literal's
                    // lifetime is this block, which outlives the call -- unlike
                    // the same cast in a `return`, where it would hand back the
                    // address of a local (#3445), and which is why only the
                    // argument position is repaired here.
                    let ptypes = self.fn_param_types.get(fname).cloned();
                    for (i, arg) in node.children.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        if arg.kind == NodeKind::ExprArrayLiteral {
                            if let Some(cast) = ptypes
                                .as_ref()
                                .and_then(|ts| ts.get(i))
                                .and_then(|t| Self::c_slice_compound_cast(t))
                            {
                                self.write(&cast);
                            }
                        }
                        self.gen_c_expr(arg);
                    }
                    self.write(")");
                }
            }
            NodeKind::ExprBinary => {
                if node.children.len() >= 2 {
                    let op = node.extra_op.as_str();
                    if op == "**" {
                        // Zig repeat operator: val ** count → memset-style
                        // Emit as comment since C has no direct equivalent
                        self.write("/* repeat: ");
                        self.gen_c_expr(&node.children[0]);
                        self.write(" ** ");
                        self.gen_c_expr(&node.children[1]);
                        self.write(" */ {0}");
                    } else {
                        let c_op = match op {
                            "and" => "&&",
                            "or" => "||",
                            // Wrapping operators collapse to the plain operator:
                            // C unsigned arithmetic already wraps modulo 2^N.
                            "+%" => "+",
                            "-%" => "-",
                            "*%" => "*",
                            other => other,
                        };
                        self.write("(");
                        self.gen_c_expr(&node.children[0]);
                        self.write(&format!(" {} ", c_op));
                        self.gen_c_expr(&node.children[1]);
                        self.write(")");
                    }
                }
            }
            NodeKind::ExprUnary => {
                let op = node.extra_op.trim();
                if op == "try" {
                    // Zig try — just emit the inner expression in C
                    if !node.children.is_empty() {
                        self.gen_c_expr(&node.children[0]);
                    }
                } else {
                    let c_op = match op {
                        "not" => "!",
                        other => other,
                    };
                    self.write(c_op);
                    if !node.children.is_empty() {
                        self.gen_c_expr(&node.children[0]);
                    }
                }
            }
            NodeKind::ExprFieldAccess => {
                // An ENUM MEMBER, not a field. `Trit.pos` went into C verbatim
                // and C has no `Type.member`: 1373 errors across 12 files,
                // reported as `unexpected type name 'Trit'` and as undeclared
                // `POS`/`NEG`. The constant `gen_c_enum` emits is
                // `{TYPE}_{MEMBER}`, both upper-cased, so the two spellings are
                // brought together here rather than a third one invented.
                //
                // Rust emits `Trit::pos` and Zig `Trit.pos`, both correct for
                // their language; C was the only backend without an answer.
                // The `::` spelling of the SAME member reference is handled in
                // the identifier arm -- one rule, one helper, two spellings.
                // `s.len` -- the other spelling of the same rule.
                if let Some(base) = Self::string_len_base(node, &self.string_typed_names) {
                    self.write(&format!("strlen({})", base));
                    return;
                }
                if let Some(base) = node.children.first() {
                    if base.kind == NodeKind::ExprIdentifier {
                        if let Some(c) = self.c_enum_constant(&base.name, &node.name) {
                            self.write(&c);
                            return;
                        }
                    }
                }
                // A field of a `*T` is reached with `->`. C is the only
                // backend that spells the two accesses differently -- Rust and
                // Zig both auto-dereference -- so the dot travelled through
                // 152 sites in 52 files, every one of them a real field on a
                // real pointer, which clang answers with "did you mean to use
                // '->'?". Only an IDENTIFIER base is considered: in `p.a.b`
                // the outer base is a field access whose type this pass does
                // not track, and `p->a.b` is already right.
                let arrow = node
                    .children
                    .first()
                    .is_some_and(|b| {
                        b.kind == NodeKind::ExprIdentifier
                            && self.pointer_typed_names.contains(&b.name)
                    });
                if !node.children.is_empty() {
                    self.gen_c_expr(&node.children[0]);
                }
                self.write(if arrow { "->" } else { "." });
                if node.name.chars().all(|c| c.is_ascii_digit()) {
                    // Tuple index: the C tuple structs name their fields f0/f1/...
                    self.write(&format!("f{}", node.name));
                } else {
                    self.write(&node.name);
                }
            }
            NodeKind::ExprIndex => {
                if node.children.len() >= 2 {
                    self.gen_c_expr(&node.children[0]);
                    // [T; N] values are by-value structs: index the .v member.
                    if node.children[0].kind == NodeKind::ExprIdentifier
                        && self.array_typed_names.contains(&node.children[0].name)
                    {
                        self.write(".v");
                    }
                    self.write("[");
                    self.gen_c_expr(&node.children[1]);
                    self.write("]");
                }
            }
            NodeKind::ExprSwitch => {
                // C doesn't have switch expressions. Emit as nested ternary.
                if node.children.len() > 1 {
                    let cases = &node.children[1..];
                    self.gen_c_switch_expr(node, cases);
                } else {
                    self.write("0 /* empty switch */");
                }
            }
            NodeKind::ExprIf => {
                // Ternary operator
                self.write("(");
                if !node.children.is_empty() {
                    self.gen_c_expr(&node.children[0]);
                }
                self.write(") ? (");
                if node.children.len() > 1 {
                    self.gen_c_expr(&node.children[1]);
                }
                self.write(") : (");
                if node.children.len() > 2 {
                    self.gen_c_expr(&node.children[2]);
                } else {
                    self.write("0");
                }
                self.write(")");
            }
            NodeKind::ExprArrayLiteral => {
                // The parser stores the literal's ELEMENT TEXT in extra_size
                // ("1,2,3" for a list, "0;4" for a repeat) with no children.
                // Emit a brace initializer; the repeat form uses a GNU
                // designated range (gcc and clang).
                // W699 rung 3: TWO different nodes reach this arm, and only one
                // of them keeps its elements in `extra_size`.
                //
                //   [1, 2, 3]        -> extra_size "1,2,3", no children
                //   [_]i32{1, 2, 3}  -> extra_size "_" (the DIMENSION),
                //                       extra_type "i32", elements in children
                //
                // Reading `extra_size` for the second form printed the dimension
                // as the element list: `int32_t a[3] = { .v = { _ } };` -- "use
                // of undeclared identifier '_'". The elements were parsed, held,
                // and never emitted.
                //
                // The `{ .v = { ... } }` wrapper goes with them. It initialises a
                // struct with a member `v`, and the declaration beside it is a
                // plain C array. Measured before removing it: of the 156 specs
                // whose generated C `cc` accepts, ZERO contain `.v = {` -- the
                // wrapper has never appeared in a single piece of C this compiler
                // produced that a C compiler would take.
                if !node.children.is_empty() {
                    self.write("{ ");
                    for (i, e) in node.children.iter().enumerate() {
                        if i > 0 {
                            self.write(", ");
                        }
                        self.gen_c_expr(e);
                    }
                    self.write(" }");
                    return;
                }
                let txt = node.extra_size.trim().to_string();
                if let Some((val, count)) = txt.rsplit_once(';') {
                    self.write(&format!(
                        "{{ [0 ... ({}) - 1] = {} }}",
                        count.trim(),
                        val.trim()
                    ));
                } else if !txt.is_empty() {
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
                    self.write(&format!("{{ {} }}", elems.join(", ")));
                } else {
                    self.write("{ 0 }");
                }
            }
            NodeKind::ExprStructLit => {
                // C99 compound literal
                self.write(&format!("({}){{ ", node.name));
                for (i, field) in node.children.iter().enumerate() {
                    if i > 0 {
                        self.write(", ");
                    }
                    self.write(&format!(".{} = ", field.name));
                    if let Some(v) = field.children.first() {
                        // A slice field is a POINTER in C, and a brace list is
                        // not a pointer: 199 sites read `incompatible integer
                        // to pointer conversion`. The compound literal that
                        // fixes it lives in the enclosing block, which is fine
                        // for the 197 that initialise a local and wrong for the
                        // 4 inside a `return`, where it would hand back the
                        // address of a local (#3445) -- so the return refuses.
                        if v.kind == NodeKind::ExprArrayLiteral && !self.c_in_return {
                            if let Some(cast) = self
                                .c_struct_field_types
                                .get(&(node.name.clone(), field.name.clone()))
                                .and_then(|t| Self::c_slice_compound_cast(t))
                            {
                                self.write(&cast);
                            }
                        }
                        self.gen_c_expr(v);
                    }
                }
                self.write(" }");
            }
            NodeKind::ExprReturn => {
                self.write("return ");
                let outer_return = self.c_in_return;
                self.c_in_return = true;
                if !node.children.is_empty() {
                    // A returned array literal needs the compound-literal cast
                    // to the fn's [T; N] struct type; bare braces are not an
                    // expression in C.
                    if node.children[0].kind == NodeKind::ExprArrayLiteral {
                        if let Some(name) = self.current_ret_array_type.clone() {
                            self.write(&format!("({})", name));
                        }
                    }
                    self.gen_c_expr(&node.children[0]);
                }
                self.c_in_return = outer_return;
            }
            NodeKind::ExprCast => {
                if !node.children.is_empty() {
                    let target = node
                        .extra_type
                        .split('[')
                        .next()
                        .unwrap_or("")
                        .trim();
                    self.write(&format!("(({})(", Self::type_to_c(target)));
                    self.gen_c_expr(&node.children[0]);
                    self.write("))");
                }
            }
            NodeKind::ExprTuple => {
                // Tuple literal -> C99 compound literal of the current
                // function's hoisted tuple struct: `(T){ e0, e1 }`. The field
                // order matches the typedef (f0, f1, ...).
                if let Some((name, _)) = self
                    .current_ret_tuple_type
                    .as_deref()
                    .and_then(Self::c_tuple_info)
                {
                    self.write(&format!("({}){{ ", name));
                } else {
                    self.write("{ ");
                }
                for (i, elem) in node.children.iter().enumerate() {
                    if i > 0 {
                        self.write(", ");
                    }
                    self.gen_c_expr(elem);
                }
                self.write(" }");
            }
            _ => {
                self.write(&format!("/* unsupported: {:?} */", node.kind));
            }
        }
    }

    /// Generate a switch expression as nested ternary operators
    pub(crate) fn gen_c_switch_expr(&mut self, switch_node: &Node, cases: &[Node]) {
        // For each case: (switch_expr == case_val) ? result : next_case
        // The switch_node.children[0] is the expression being switched on
        if cases.is_empty() {
            self.write("0 /* no cases */");
            return;
        }

        let last_idx = cases.len() - 1;
        for (i, case) in cases.iter().enumerate() {
            if case.kind == NodeKind::ConstDecl {
                let is_else = case.name.is_empty() || case.name == "else";
                let is_last = i == last_idx;

                if is_else {
                    // else/default case - just emit the value
                    if !case.children.is_empty() {
                        self.gen_c_expr(&case.children[0]);
                    } else {
                        self.write("0");
                    }
                } else {
                    // Normal case: (switch_expr == val) ? result : ...
                    self.write("(");
                    self.gen_c_expr(&switch_node.children[0]);
                    self.write(" == ");
                    // The case LABEL is the same inferred enum literal as the
                    // arm's value, and needs the same owner prefix. Fixing the
                    // value alone left `(a == NEG) ? (TRIT_POS)` -- half a
                    // repair, and the half that still does not compile.
                    let is_numeric = case.name.starts_with(|c: char| c.is_ascii_digit())
                        || (case.name.starts_with('-') && case.name.len() > 1);
                    if is_numeric {
                        self.write(&case.name);
                    } else if let Some(owner) = self.c_unique_enum_owner(&case.name) {
                        self.write(&format!(
                            "{}_{}",
                            owner.to_uppercase(),
                            case.name.to_uppercase()
                        ));
                    } else {
                        self.write(&case.name.to_uppercase());
                    }
                    self.write(") ? (");
                    if !case.children.is_empty() {
                        self.gen_c_expr(&case.children[0]);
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
