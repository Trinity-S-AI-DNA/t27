use super::*;

// ============================================================================
// Rust Code Generator
// ============================================================================

pub struct RustCodegen {
    pub(crate) output: String,
    pub(crate) indent: usize,
    /// Names of locals that are reassigned in the current function body
    /// (via simple assignment `x = ...` or index assignment `arr[i] = ...`).
    /// Used to infer `let mut` for locals declared with `let`.
    pub(crate) mut_names: std::collections::HashSet<String>,
    /// Rust return type of the function currently being emitted. Used to
    /// coerce t27's integer-valued booleans into the declared return type.
    pub(crate) fn_ret_type: String,
    /// Functions in this module whose declared return type is `bool`.
    pub(crate) bool_fns: std::collections::HashSet<String>,
    /// Per function, the `[]T` parameters written through -- directly or by
    /// being threaded into a callee that writes them. Emitted as `&mut [T]`.
    pub(crate) written_slice_params:
        std::collections::HashMap<String, std::collections::HashSet<String>>,
    /// Every struct field name this file declares. Guards the `.len` lowering:
    /// 6 corpus specs give a struct a field actually named `len`, and rewriting
    /// that field access into a method call would be wrong there.
    pub(crate) field_names: std::collections::HashSet<String>,
    /// Parameter names by position, per function. Pairs with the map above so a
    /// call site can ask "is argument 2 a `&mut [T]` slot?".
    pub(crate) param_names: std::collections::HashMap<String, Vec<String>>,
    /// The slice parameters of the function currently being emitted that are
    /// themselves `&mut [T]`. Passing one of those on is a reborrow and must
    /// NOT get another `&mut`.
    pub(crate) current_mut_slice_params: std::collections::HashSet<String>,
    /// True while the initialiser of a `pub const` is being emitted. Rust's
    /// float methods are not `const fn`, so a builtin rewrite is invalid there
    /// in any spelling: `(x).sqrt()` is E0015 where the bare `sqrt(x)` was
    /// E0425. Both fail, but only the first is a NEW failure introduced here.
    pub(crate) in_const_init: bool,
    /// Every function name this file declares, whatever its return type.
    /// Guards the bare math-builtin lowering: a spec's own `fn abs` must keep
    /// its call, not become `(x).abs()`.
    pub(crate) declared_fns: std::collections::HashSet<String>,
    /// Parameters and locals of the current function declared `bool`.
    pub(crate) bool_vars: std::collections::HashSet<String>,
    /// Module-level `var x : bool`. `bool_vars` is cleared per function and
    /// refilled from parameters and locals, so a bool declared beside the
    /// functions rather than inside one was never in it.
    pub(crate) bool_module_vars: std::collections::HashSet<String>,
    /// Field names this FILE declares as `bool`.
    ///
    /// `expr_is_bool` had no arm for `ExprFieldAccess`, so a condition on a
    /// bool field fell to the integer default: `!debouncer.enabled` was emitted
    /// as `((debouncer.enabled) == 0)`, which rustc rejects with E0308. The
    /// emitter prints `pub enabled: bool,` into the same file and never
    /// consulted it.
    ///
    /// Keyed by NAME, not by (struct, field): measured over the corpus, zero
    /// of the 650 specs declare one field name as `bool` in one struct and as
    /// something else in another, so within a single generated file the name
    /// is unambiguous. 35 names collide ACROSS files, which is why this is
    /// cleared per file and never shared.
    pub(crate) bool_fields: std::collections::HashSet<String>,
    /// Rust type of every explicitly typed parameter/local of the current
    /// function. Feeds `infer_int_type`.
    pub(crate) var_types: std::collections::HashMap<String, String>,
    /// Rust type of every explicitly typed constant in this module.
    pub(crate) const_types: std::collections::HashMap<String, String>,
    /// Declared Rust return type of every function in this module.
    pub(crate) fn_ret_types: std::collections::HashMap<String, String>,
    /// Names of enums declared in this module.
    ///
    /// t27 writes an enum member as `Verdict.escalate`, which is Zig's
    /// spelling and what the parser produces. Rust spells it
    /// `Verdict::escalate`. Without knowing which identifiers name enums the
    /// emitter cannot tell that access apart from a struct field.
    /// Declared types that qualify for `#[derive(Copy)]`, as a fixed point over
    /// struct fields. See `copy_qualified_types`.
    pub(crate) copy_types: std::collections::HashSet<String>,
    pub(crate) enum_names: std::collections::HashSet<String>,
    /// Type-parameter names the module declares, from `ArrayView(T)`. Module
    /// level in a spec, so a free function may use one without declaring it;
    /// Rust has no module-scoped type parameter and needs it on the function.
    pub(crate) type_params: std::collections::HashSet<String>,
    /// Module-level names declared `var`, i.e. MUTABLE.
    ///
    /// Rust has no safe mutable global. gen-verilog lowers this to a `reg`,
    /// gen-c to a `static`, Zig to a `var` -- all three mean SHARED mutable
    /// state, so Rust's answer has to be `static mut`, and every access to one
    /// needs `unsafe`. Collected in a pre-pass because a function may be
    /// emitted before the declaration it reads.
    pub(crate) static_mut_names: std::collections::HashSet<String>,
}

#[allow(dead_code)]
impl RustCodegen {
    pub fn new() -> Self {
        RustCodegen {
            output: String::new(),
            indent: 0,
            mut_names: std::collections::HashSet::new(),
            fn_ret_type: String::new(),
            bool_fns: std::collections::HashSet::new(),
            declared_fns: std::collections::HashSet::new(),
            in_const_init: false,
            written_slice_params: std::collections::HashMap::new(),
            param_names: std::collections::HashMap::new(),
            field_names: std::collections::HashSet::new(),
            current_mut_slice_params: std::collections::HashSet::new(),
            bool_vars: std::collections::HashSet::new(),
            bool_module_vars: std::collections::HashSet::new(),
            bool_fields: std::collections::HashSet::new(),
            var_types: std::collections::HashMap::new(),
            const_types: std::collections::HashMap::new(),
            fn_ret_types: std::collections::HashMap::new(),
            copy_types: std::collections::HashSet::new(),
            enum_names: std::collections::HashSet::new(),
            type_params: std::collections::HashSet::new(),
            static_mut_names: std::collections::HashSet::new(),
        }
    }

    pub fn into_string(self) -> String {
        self.output
    }

    pub(crate) fn indent_str(&self) -> String {
        "    ".repeat(self.indent)
    }

    pub(crate) fn write(&mut self, s: &str) {
        self.output.push_str(s);
    }

    pub(crate) fn write_line(&mut self, s: &str) {
        self.output.push_str(&self.indent_str());
        self.output.push_str(s);
        self.output.push('\n');
    }

    pub(crate) fn blank_line(&mut self) {
        self.output.push('\n');
    }

    pub(crate) fn write_indent(&mut self) {
        self.output.push_str(&self.indent_str());
    }

    pub(crate) fn indent(&mut self) {
        self.indent += 1;
    }

    pub(crate) fn dedent(&mut self) {
        if self.indent > 0 {
            self.indent -= 1;
        }
    }

    /// W638: how many `test` / `invariant` blocks this backend will not lower,
    /// counted over the whole tree so the header can declare the omission.
    /// Does this function declaration carry a body this backend can lower?
    ///
    /// Extracted so the BANNER and the emitter cannot drift: the banner counts
    /// what will become `unimplemented!()`, and it must count it with the same
    /// rule that produces it. Two copies of this list is how `StmtAssign` went
    /// missing from one of them (#2875).
    pub(crate) fn fn_has_body(node: &Node) -> bool {
        node.children.iter().any(|c| {
            matches!(
                c.kind,
                NodeKind::ExprReturn
                    | NodeKind::StmtExpr
                    | NodeKind::StmtLocal
                    | NodeKind::StmtAssign
                    | NodeKind::StmtIf
                    | NodeKind::StmtWhile
                    | NodeKind::StmtFor
                    | NodeKind::StmtForRange
            )
        })
    }

    /// Functions this backend will emit as `unimplemented!()`.
    ///
    /// The banner declared the tests and invariants it drops and said nothing
    /// about these, so a file holding 24 stubs read as complete. A declared
    /// omission is not a hidden one, and this category was not declared.
    pub(crate) fn count_stub_fns(ast: &Node) -> usize {
        fn walk(n: &Node, acc: &mut usize) {
            if n.kind == NodeKind::FnDecl && !RustCodegen::fn_has_body(n) {
                *acc += 1;
            }
            for c in &n.children {
                walk(c, acc);
            }
        }
        let mut acc = 0;
        walk(ast, &mut acc);
        acc
    }

    pub(crate) fn count_unlowered(ast: &Node) -> (usize, usize) {
        fn walk(n: &Node, t: &mut usize, i: &mut usize) {
            match n.kind {
                NodeKind::TestBlock => *t += 1,
                NodeKind::InvariantBlock => *i += 1,
                _ => {}
            }
            for c in &n.children {
                walk(c, t, i);
            }
        }
        let (mut t, mut i) = (0, 0);
        walk(ast, &mut t, &mut i);
        (t, i)
    }

    pub fn gen_rust(&mut self, ast: &Node) {
        // Pre-pass over the whole tree: functions declared `-> bool` return a
        // real Rust bool, so a call to one must not get a `!= 0` guard added in
        // condition position. Declarations may sit at file level or inside a
        // module node, so the scan is recursive.
        self.bool_fns.clear();
        collect_bool_fns(ast, &mut self.bool_fns);

        // Same pre-pass, for the bare math-builtin guard below.
        self.declared_fns.clear();
        collect_declared_fns(ast, &mut self.declared_fns);

        // Whole-tree, because the fixpoint below follows calls across functions.
        self.written_slice_params = collect_written_slice_params(ast);
        self.param_names.clear();
        collect_param_names(ast, &mut self.param_names);
        self.field_names.clear();
        collect_field_names(ast, &mut self.field_names);

        // Whole-tree, because the `Copy` fixpoint follows struct fields across
        // declarations that may appear in any order.
        {
            let mut structs = std::collections::HashMap::new();
            let mut enums = std::collections::HashSet::new();
            collect_type_decls(ast, &mut structs, &mut enums);
            self.copy_types = copy_qualified_types(&structs, &enums);
        }

        // Same pre-pass, for the integer widths used by `infer_int_type`:
        // callee return types and module-level constants are both visible from
        // any function body, so they are collected once over the whole tree.
        self.fn_ret_types.clear();
        collect_fn_ret_types(ast, &mut self.fn_ret_types);
        self.const_types.clear();
        collect_const_types(ast, &mut self.const_types);

        // And once more for module-level bools. A spec may write
        //
        //     var full : bool = false;
        //
        // beside its functions rather than inside one; it arrives as a ConstDecl
        // whose type is `bool`. `bool_vars` is cleared at the top of every
        // function and refilled from that function's parameters and locals, so a
        // module-level bool was never in it, and `if full` came out as
        // `if (full) != 0` with `full = !full` as `full = ((full) == 0)`.
        // Isolated on a six-line pair: the same declaration inside a function
        // lowers correctly, and only the scope differs.
        self.bool_module_vars.clear();
        collect_bool_module_vars(ast, &mut self.bool_module_vars);

        // Same shape again, for type parameters. `ArrayView(T)` declares `T` at
        // MODULE level in a spec, and the free functions below it use `T` in
        // their signatures without declaring anything. Rust has no module-scoped
        // type parameter, so each function that mentions one must carry it. The
        // names come from the AST -- `params` on the struct -- and not from a
        // guess about single capital letters.
        self.type_params.clear();
        collect_type_params(ast, &mut self.type_params);

        // Header
        self.write_line("// Generated from .t27 spec");
        self.write_line("// DO NOT EDIT — generated by t27c");
        // W638: this backend lowers declarations only. Over 80 corpus specs
        // that declare tests, the Rust output contained `#[test]` ZERO times,
        // and nothing in the artefact said so -- a reader comparing backends
        // saw a file with no tests and no way to tell "by design" from
        // "dropped". Emitting library code without tests is a defensible
        // policy; emitting it silently is the defect (T44/T48).
        let (n_tests, n_invariants) = Self::count_unlowered(ast);
        let n_stubs = Self::count_stub_fns(ast);
        if n_tests > 0 || n_invariants > 0 || n_stubs > 0 {
            self.write_line(&format!(
                "// NOT LOWERED BY THIS BACKEND: {} test(s), {} invariant(s), {} \
                 function(s) with no body.",
                n_tests, n_invariants, n_stubs
            ));
            self.write_line(
                "// This backend emits declarations only. The spec's checks live in",
            );
            self.write_line("// the Zig and Verilog outputs; do not read this file as verified.");
        }
        self.blank_line();

        // Find module node
        for child in &ast.children {
            match child.kind {
                NodeKind::Module => {
                    let module_name = &child.name;
                    self.write_line(&format!("// Module: {}", module_name));
                    self.blank_line();
                    self.gen_module(child);
                }
                NodeKind::StructDecl => self.gen_struct(child),
                NodeKind::EnumDecl => self.gen_enum(child),
                NodeKind::ConstDecl => self.gen_const(child),
                NodeKind::FnDecl => self.gen_fn(child),
                _ => {}
            }
        }
    }

    pub(crate) fn gen_module(&mut self, node: &Node) {
        for child in &node.children {
            match child.kind {
                NodeKind::UseDecl => {
                    // Skip use declarations for now
                }
                NodeKind::StructDecl => self.gen_struct(child),
                NodeKind::EnumDecl => self.gen_enum(child),
                NodeKind::ConstDecl => self.gen_const(child),
                NodeKind::FnDecl => self.gen_fn(child),
                _ => {}
            }
        }
    }

    pub(crate) fn gen_struct(&mut self, node: &Node) {
        // The serde derives were unconditional, and the corpus compiles this
        // output as a standalone `--crate-type lib` with no `--extern`. Every
        // struct-bearing spec therefore failed with
        //
        //     error[E0433]: cannot find module or crate `serde`
        //
        // measured as the first error in 23 of 38 sampled specs -- the largest
        // single cause in the Rust column. Behind a cfg the default output
        // compiles against std alone, and anyone who wants serialisation turns
        // the feature on and gets exactly what was emitted before.
        // `Copy` when every field is Copy, and not otherwise.
        //
        // WHY. A struct parameter is passed BY VALUE, so an expression that names the same
        // parameter twice moves it twice. Six corpus specs fail exactly there, and they
        // read like ordinary arithmetic:
        //
        //     return (region_width(r) * region_height(r));
        //     return (est_dynamic_power_mw(u, t) + est_static_power_mw(u, t));
        //
        // `Clone` alone does not help -- rustc will not insert a clone. `Copy` does, and
        // it is what the spec's own value semantics mean.
        //
        // The guard is the whole design. `Copy` on a struct holding a `Vec` or a `String`
        // does not compile, so the derive is emitted only when EVERY field maps to a type
        // that is Copy in Rust, with no transitivity: a field whose type is another struct
        // is not assumed, because this emitter cannot see whether that one qualified.
        let all_fields_copy = node
            .children
            .iter()
            .filter(|c| c.kind == NodeKind::ExprIdentifier && !c.name.is_empty())
            .all(|c| self.rust_type_is_copy(&Self::t27_type_to_rust(&c.extra_type)));
        if all_fields_copy {
            self.write_line("#[derive(Debug, Clone, Copy)]");
        } else {
            self.write_line("#[derive(Debug, Clone)]");
        }
        self.write_line(
            "#[cfg_attr(feature = \"serde\", derive(serde::Serialize, serde::Deserialize))]",
        );
        // The parser keeps the type-parameter list -- `ArrayView(T)` arrives as
        // `params: ["T: "]` -- and this emitter dropped it while keeping every
        // USE of the parameter, so 19 specs generated a struct whose fields
        // name a type nothing declares: `cannot find type `T` in this scope`.
        //
        // No sibling backend answers this one: C has no generics and writes
        // `struct ArrayView`, and the Zig emitter drops the parameter too. The
        // mapping is nonetheless forced -- the spec declares a type parameter
        // and `<T>` is how Rust spells one.
        let generics = if node.params.is_empty() {
            String::new()
        } else {
            let names: Vec<&str> = node
                .params
                .iter()
                .map(|(n, _)| n.trim())
                .filter(|n| !n.is_empty())
                .collect();
            if names.is_empty() {
                String::new()
            } else {
                format!("<{}>", names.join(", "))
            }
        };
        self.write_line(&format!("pub struct {}{} {{", node.name, generics));
        self.indent += 1;
        for child in &node.children {
            // Struct fields are stored as ExprIdentifier with name and extra_type
            if child.kind == NodeKind::ExprIdentifier && !child.name.is_empty() {
                let field_name = &child.name;
                let field_type = Self::t27_type_to_rust(&child.extra_type);
                // A struct that holds an OPTIONAL of itself is infinitely sized in Rust:
                //
                //     pub left: Option<KDNode>            error[E0072]
                //     pub children: [Option<OctNode>; 8]  the same, once per element
                //
                // Zig writes `?KDNode` and stores it inline because its optional of a
                // struct is a tagged union of known size; Rust needs the indirection
                // spelled out. rustc says exactly this and names the repair.
                //
                // Only `Option<ThisStruct>` is rewritten, and only on an exact name match.
                // `Vec<ThisStruct>` is already indirect and is left alone; a bare
                // `ThisStruct` would still be infinite but does not occur in the corpus,
                // and guessing at a shape nothing exhibits is how a rule outgrows its
                // evidence.
                let field_type = field_type.replace(
                    &format!("Option<{}>", node.name),
                    &format!("Option<Box<{}>>", node.name),
                );
                if field_type.trim() == "bool" {
                    self.bool_fields.insert(field_name.clone());
                }
                self.write_line(&format!(
                    "pub {}: {},",
                    rust_ident(field_name),
                    field_type
                ));
            }
        }
        self.indent -= 1;
        self.write_line("}");
        self.blank_line();
    }

    /// Record every module-level `var` before anything is emitted.
    pub(crate) fn collect_static_muts(&mut self, node: &Node) {
        if node.kind == NodeKind::ConstDecl && node.extra_mutable && !node.name.is_empty() {
            self.static_mut_names.insert(node.name.clone());
        }
        for c in &node.children {
            self.collect_static_muts(c);
        }
    }

    /// Does this subtree name a module-level mutable? Then its enclosing
    /// function body has to be `unsafe` in Rust.
    pub(crate) fn touches_static_mut(&self, node: &Node) -> bool {
        if self.static_mut_names.contains(&node.name) {
            return true;
        }
        node.children.iter().any(|c| self.touches_static_mut(c))
    }

    pub(crate) fn gen_enum(&mut self, node: &Node) {
        // Recorded before the body is written, so a member referenced inside
        // the same module resolves however the declarations are ordered.
        self.enum_names.insert(node.name.clone());
        // W-: the gate `gen_struct` puts on serde 43 lines above never reached
        // this path. `--crate-type lib` with no `--extern serde` cannot resolve
        // the crate, so every spec declaring an enum failed at
        //     error[E0433]: failed to resolve: use of undeclared crate `serde`
        // before any of its own code was read. Same remedy, same words: behind
        // the feature the default output compiles against std alone.
        self.write_line("#[derive(Debug, Clone, Copy, PartialEq, Eq)]");
        self.write_line(
            "#[cfg_attr(feature = \"serde\", derive(serde::Serialize, serde::Deserialize))]",
        );
        self.write_line(&format!("pub enum {} {{", node.name));
        self.indent += 1;
        for child in &node.children {
            if child.kind == NodeKind::EnumVariant {
                // The Zig emitter escapes variant names and says why, one comment above
                // its own call to `zig_ident`. The rule did not travel here, so a variant
                // named with a Rust keyword reached rustc bare: `enum = 12,` and
                // `continue = 5,` are what two corpus specs produced.
                let variant_name = rust_ident(&child.name);
                if child.value.is_empty() {
                    self.write_line(&format!("{},", variant_name));
                } else {
                    self.write_line(&format!("{} = {},", variant_name, child.value));
                }
            }
        }
        self.indent -= 1;
        self.write_line("}");
        self.blank_line();
    }

    /// A `const X = fn(A) R;` is a TYPE ALIAS, and Rust spells it `type X = fn(A) -> R;`.
    ///
    /// The parser has no production for a function type: it swallows the whole text into
    /// one `ExprIdentifier` whose name is `"fn ( MiddlewareContext ) bool"`, and this
    /// emitter printed it as the VALUE of an `i32` constant --
    ///
    ///     pub const Middleware: i32 = fn ( MiddlewareContext ) bool;
    ///
    /// which rustc reads as `expected expression, found keyword `fn``. C emits the same
    /// shape (`static const int Middleware = fn ( MiddlewareContext ) bool;`) and Zig does
    /// not generate at all, so no neighbour answers this one -- but there is nothing to
    /// decide either: a function type has exactly one Rust spelling, and the current
    /// output is not a defensible alternative to it.
    ///
    /// Returns None unless the text really is `fn` followed by a parenthesised list.
    pub(crate) fn fn_type_alias(text: &str) -> Option<String> {
        let t = text.trim();
        let rest = t.strip_prefix("fn")?.trim_start();
        let rest = rest.strip_prefix('(')?;
        let (args, ret) = rest.split_once(')')?;
        let args: Vec<String> = args
            .split(',')
            .map(str::trim)
            .filter(|a| !a.is_empty())
            // A named parameter (`e: SSEEvent`) keeps only its type; a bare type stays.
            .map(|a| Self::t27_type_to_rust(a.rsplit(':').next().unwrap_or(a).trim()))
            .collect();
        let ret = ret.trim();
        // `void` and an absent return are the same thing, and Rust writes neither.
        let tail = if ret.is_empty() || ret == "void" {
            String::new()
        } else {
            format!(" -> {}", Self::t27_type_to_rust(ret))
        };
        Some(format!("fn({}){}", args.join(", "), tail))
    }

    pub(crate) fn gen_const(&mut self, node: &Node) {
        let const_type = if node.extra_type.is_empty() {
            "i32".to_string()
        } else {
            Self::t27_type_to_rust(node.extra_type.as_str())
        };
        // A function TYPE is not a value, so it cannot be the initialiser of a const.
        if let Some(child) = node.children.first() {
            if child.kind == NodeKind::ExprIdentifier {
                if let Some(sig) = Self::fn_type_alias(&child.name) {
                    self.write_line(&format!("pub type {} = {};", node.name, sig));
                    self.blank_line();
                    return;
                }
            }
        }
        let value = if node.children.is_empty() {
            "()".to_string()
        } else {
            self.in_const_init = !node.extra_mutable;
            let v = self.expr_to_rust(&node.children[0]);
            self.in_const_init = false;
            v
        };
        // A module-level `var` is MUTABLE. gen-verilog lowers it to a `reg`,
        // gen-c to a `static`, Zig to a `var` -- all three mean shared mutable
        // state, so Rust's answer is `static mut`, and accesses need `unsafe`
        // (added around the body of any function that touches one).
        let kw = if node.extra_mutable {
            "pub static mut"
        } else {
            "pub const"
        };
        self.write_line(&format!(
            "{} {}: {} = {};",
            kw, node.name, const_type, value
        ));
        self.blank_line();
    }

    pub(crate) fn gen_fn(&mut self, node: &Node) {
        // A function named with a Rust keyword reached rustc bare: `pub fn match<T>(` and
        // `pub fn await<T>(` are what two corpus specs produced. `rust_ident` already
        // escapes struct fields, parameters, struct-literal fields and field access; the
        // name of the function itself was the position it had not reached.
        let fn_name = rust_ident(&node.name);
        let params: Vec<(String, String)> = node.params.clone();

        // A `[]T` parameter that the body ASSIGNS INTO is an out-parameter, and
        // `t27_type_to_rust` renders it `Vec<T>` -- taken BY VALUE and without
        // `mut`. The emitted body then does `trits[i] = ...`, which rustc
        // rejects (E0382 use of moved value, E0596 cannot borrow as mutable),
        // and even if it compiled the caller would see nothing: the writes
        // would land in a moved copy. Both the Verilog backend (`output reg`)
        // and the C backend (a pointer) give the caller the writes, so the Rust
        // column was the one disagreeing with the other three.
        //
        // Measured over the corpus before this change: 189 specs declare a
        // slice parameter, 174 parse, and 23 emit Rust that index-assigns into
        // one. **Zero of those 23 compiled.** The path is uniformly broken, so
        // this cannot regress a working case -- there are none.
        //
        // Deliberately narrow: only the written-into slices move to `&mut [T]`.
        // A read-only `Vec<T>` parameter is valid Rust that compiles today, and
        // rewriting it to `&[T]` would change call sites for no defect.
        let mut mut_slices: Vec<String> = Vec::new();
        let empty = std::collections::HashSet::new();
        let written = self
            .written_slice_params
            .get(&node.name)
            .unwrap_or(&empty)
            .clone();
        let params_str = params
            .iter()
            .map(|(n, t)| {
                let rust_ty = Self::t27_type_to_rust(t);
                let is_slice = t.trim_start().starts_with("[]");
                // The element type must come from a `Vec<T>` the mapping
                // actually produced. `[]const u8` is a Zig-ism that
                // `t27_type_to_rust` does not translate, and taking the whole
                // rendered string as the element wrote
                // `shards: &[const], u8: )` -- the one genuinely INTRODUCED
                // error in a corpus-wide before/after over 193 changed files.
                // If the mapping did not give a Vec, the type is not understood
                // here and is left exactly as it was.
                let elem = rust_ty
                    .strip_prefix("Vec<")
                    .and_then(|r| r.strip_suffix('>'))
                    .filter(|e| {
                        // `[]const u8` renders as `Vec<const>` -- the type was
                        // split on the space by an earlier stage, and `const`
                        // is a keyword, not an element type. Rewriting that to
                        // `&[const]` was the single genuinely INTRODUCED error
                        // in a before/after over 193 changed files. Where the
                        // element is not a plausible type name, the parameter
                        // is left exactly as master rendered it: the line is
                        // already broken and this is not the change that
                        // should be blamed for it.
                        !e.is_empty()
                            && e.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                            && !matches!(*e, "const" | "mut" | "ref" | "dyn" | "impl" | "fn")
                    });
                // THREE outcomes, not two. An experiment that made every
                // slice parameter a reference was measured and reverted: `[]T`
                // then meant `&[T]` in parameter position and `Vec<T>` in
                // return, field and local position, so
                //   fn join(base: []u8, name: []u8) []u8 { var r : []u8 = base; }
                // emitted `base: &[u8]` beside `let mut r: Vec<u8> = base;`
                // and E0308. Zig renders `[]u8` in every position and C renders
                // `uint8_t*` in every position; only Rust would have disagreed
                // with itself. A parameter the fixpoint does not mark is left
                // EXACTLY as it was, which is the no-op this comment promises.
                if let (true, true, Some(elem)) = (is_slice, written.contains(n), elem) {
                    mut_slices.push(n.clone());
                    format!("{}: &mut [{}]", rust_ident(n), elem)
                } else if rust_ty.starts_with("*mut ") && t.trim_start().starts_with('*')
                    && !t.trim_start()[1..].trim_start().starts_with("const ")
                    && !t.trim_start()[1..].trim_start().starts_with("mut ")
                {
                    // A bare `*T` parameter is an out-parameter: the corpus
                    // writes through it as `p.* = v`, and the C backend renders
                    // it `T*`. `*mut T` cannot work in the emitted Rust because
                    // every dereference of a raw pointer needs an `unsafe`
                    // block and this emitter writes none. `&mut T` is the
                    // rendering under which the emitted `*p = v` compiles, and
                    // it is what rings/ring-099-rust uses for the very same
                    // parameter -- the one difference that made that pair read
                    // DRIFTED.
                    //
                    // Parameter position ONLY. A struct field cannot take
                    // `&mut T` without a lifetime, and doing it everywhere
                    // introduced 9 errors across 3 specs against 1 revealed.
                    format!("{}: &mut {}", rust_ident(n), &rust_ty[5..])
                } else {
                    format!("{}: {}", rust_ident(n), rust_ty)
                }
            })
            .collect::<Vec<_>>()
            .join(", ");
        let ret_type = if node.extra_return_type.is_empty() {
            "()".to_string()
        } else {
            Self::t27_type_to_rust(node.extra_return_type.as_str())
        };

        self.fn_ret_type = ret_type.clone();
        // A free function using a module-level type parameter must declare it.
        // Whole-word match against the RENDERED signature, so a struct named
        // `Trit` cannot be matched by a parameter named `T`.
        let mut used: Vec<&String> = self
            .type_params
            .iter()
            .filter(|p| {
                mentions_type(&params_str, p) || mentions_type(&ret_type, p)
            })
            .collect();
        used.sort();
        let generics = if used.is_empty() {
            String::new()
        } else {
            format!(
                "<{}>",
                used.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
            )
        };
        self.current_mut_slice_params = mut_slices.into_iter().collect();
        self.write(&format!(
            "pub fn {}{}({}) -> {} {{",
            fn_name, generics, params_str, ret_type
        ));

        // Check if there's a body
        let has_body = Self::fn_has_body(node);

        // Infer which locals need `let mut`: scan body for any assignment.
        self.mut_names.clear();
        collect_mutable_names(&node.children, &mut self.mut_names);

        // Same reason as bool_fns, for parameters and locals declared `bool`.
        self.bool_vars.clear();
        for (pname, ptype) in &params {
            if ptype.trim() == "bool" {
                self.bool_vars.insert(pname.clone());
            }
        }
        collect_bool_locals(&node.children, &mut self.bool_vars);
        // The per-function clear above drops the module-level ones every time,
        // so put them back rather than teaching every lookup about two sets.
        for name in &self.bool_module_vars {
            self.bool_vars.insert(name.clone());
        }

        // Declared widths of this function's parameters and locals, so a
        // `return` of a narrower/wider value can be cast to the return type.
        self.var_types.clear();
        for (pname, ptype) in &params {
            if !ptype.trim().is_empty() {
                self.var_types
                    .insert(pname.clone(), Self::t27_type_to_rust(ptype));
            }
        }
        collect_typed_locals(&node.children, &mut self.var_types);
        // A local declared without a type still has one — `let n = x as u16`
        // is a u16. Recorded after the explicit types above, so a declared
        // type always wins over an inferred one.
        self.record_inferred_locals(&node.children);

        // Any access to a `static mut` is unsafe in Rust. Wrapping the whole
        // body is the smallest correct answer: the alternative is an `unsafe`
        // block around every read and write, which needs the expression
        // emitter to know the set at each site.
        let body_unsafe = node.children.iter().any(|c| self.touches_static_mut(c));
        if has_body {
            self.output.push('\n');
            self.indent += 1;
            if body_unsafe {
                self.write_line("unsafe {");
                self.indent += 1;
            }
            for child in &node.children {
                match child.kind {
                    NodeKind::ExprReturn => {
                        let val = if child.children.is_empty() {
                            "()".to_string()
                        } else {
                            { let rt = self.fn_ret_type.clone(); self.expr_to_rust_as(&child.children[0], &rt) }
                        };
                        self.write_line(&format!("return {};", val));
                    }
                    NodeKind::StmtExpr => {
                        if child.children.len() == 1 {
                            let expr = self.expr_to_rust(&child.children[0]);
                            self.write_line(&format!("{};", expr));
                        }
                    }
                    NodeKind::StmtLocal
                        if child.name.is_empty() && !child.extra_field.is_empty() =>
                    {
                        // Tuple-destructuring binding: `let (a, b) = init`.
                        let val = if child.children.is_empty() {
                            "()".to_string()
                        } else {
                            self.expr_to_rust(&child.children[0])
                        };
                        self.write_line(&format!("let ({}) = {};", child.extra_field, val));
                    }
                    NodeKind::StmtLocal => {
                        let mutable = child.extra_mutable || self.mut_names.contains(&child.name);
                        let kw = if mutable { "let mut" } else { "let" };
                        let var_name = &child.name;
                        let typ = Self::t27_type_to_rust(&child.extra_type);
                        // The same question `gen_rust_stmt` asks. This function carries its
                        // own copy of the local-emission logic, and a fix applied to only
                        // one of the two is not applied: the first attempt at this patched
                        // `gen_rust_stmt` alone and changed no output at all.
                        if child.children.is_empty() || Self::is_undefined_init(&child.children) {
                            if child.extra_type.is_empty() {
                                self.write_line(&format!("{} {};", kw, var_name));
                            } else {
                                self.write_line(&format!("{} {}: {};", kw, var_name, typ));
                            }
                        } else {
                            let val = self.expr_to_rust(&child.children[0]);
                            // Same question, second copy of the same logic. See
                            // `is_undefined_init`: a fix applied to one of these two is
                            // not applied.
                            let val = if Self::is_vec_from_array_literal(&typ, &child.children) {
                                format!("vec!{val}")
                            } else {
                                val
                            };
                            if child.extra_type.is_empty() {
                                self.write_line(&format!("{} {} = {};", kw, var_name, val));
                            } else {
                                self.write_line(&format!(
                                    "{} {}: {} = {};",
                                    kw, var_name, typ, val
                                ));
                            }
                        }
                    }
                    NodeKind::StmtAssign => {
                        let target = if child.children.is_empty() {
                            child.name.clone()
                        } else {
                            self.expr_to_rust(&child.children[0])
                        };
                        if child.children.len() >= 2 {
                            let val = self.expr_to_rust(&child.children[1]);
                            // Both Rust arms hardcoded " = " and never read `extra_op`,
                            // so EVERY compound assignment became a plain store. Zig and C
                            // emit 33 across the corpus; Rust emitted 0.
                            self.write_line(&format!(
                                "{}{}{};",
                                target,
                                assign_op_text(&child.extra_op),
                                val
                            ));
                        } else {
                            self.write_line(&format!("{};", target));
                        }
                    }
                    NodeKind::StmtIf => {
                        self.write_indent();
                        self.write("if ");
                        if !child.children.is_empty() {
                            self.write(&self.expr_to_rust_cond(&child.children[0]));
                        }
                        self.write(" {\n");
                        self.indent += 1;
                        if child.children.len() > 1 {
                            for stmt in &child.children[1].children {
                                self.gen_rust_stmt(stmt);
                            }
                        }
                        self.indent -= 1;
                        if child.children.len() > 2 {
                            self.write_indent();
                            self.write("} else {\n");
                            self.indent += 1;
                            for stmt in &child.children[2].children {
                                self.gen_rust_stmt(stmt);
                            }
                            self.indent -= 1;
                        }
                        self.write_line("}");
                    }
                    NodeKind::StmtWhile => {
                        self.write_indent();
                        self.write("while ");
                        if !child.children.is_empty() {
                            self.write(&self.expr_to_rust_cond(&child.children[0]));
                        }
                        self.write(" {\n");
                        self.indent += 1;
                        if child.children.len() > 1 {
                            for stmt in &child.children[child.children.len() - 1].children {
                                self.gen_rust_stmt(stmt);
                            }
                            // body is the LAST child; `while (c) : (step)` puts the step at [1],
                            // and Rust has no continue expression, so it becomes the last statement.
                            if child.children.len() > 2 {
                                self.gen_rust_stmt(unwrap_single(&child.children[1]));
                            }
                        }
                        self.indent -= 1;
                        self.write_line("}");
                    }
                    NodeKind::StmtFor => {
                        self.write_indent();
                        self.write("for ");
                        // The capture lives in `params` in BOTH shapes the parser builds:
                        // `for (xs) |x| { }` pushes it there and so does the bare
                        // `for x in xs { }` collection form. This read `children[1].name`,
                        // and for the bare form children[1] is the BODY BLOCK, whose name is
                        // the literal "body" -- so every range loop emitted `for body in ..`.
                        let capture = child
                            .params
                            .first()
                            .map(|(n, _)| n.clone())
                            .unwrap_or_else(|| {
                                if child.children.len() > 1 {
                                    child.children[1].name.clone()
                                } else {
                                    String::new()
                                }
                            });
                        self.write(&capture);
                        self.write(" in ");
                        if !child.children.is_empty() {
                            self.write(&self.expr_to_rust(&child.children[0]));
                        }
                        self.write(" {\n");
                        self.indent += 1;
                        // The body is the LAST child, not children[2]. The bare form builds
                        // two children -- iterable, body -- so the body was dropped entirely
                        // and the loop emitted empty, with exit code 0.
                        if child.children.len() > 1 {
                            if let Some(body) = child.children.last() {
                                for stmt in &body.children {
                                    self.gen_rust_stmt(stmt);
                                }
                            }
                        }
                        self.indent -= 1;
                        self.write_line("}");
                    }
                    NodeKind::StmtForRange => {
                        self.write_indent();
                        self.write(&format!("for {} in ", child.name));
                        if child.children.len() >= 2 {
                            self.write(&self.expr_to_rust(&child.children[0]));
                            self.write("..");
                            self.write(&self.expr_to_rust(&child.children[1]));
                        }
                        self.write(" {\n");
                        self.indent += 1;
                        if child.children.len() > 2 {
                            for stmt in &child.children[2].children {
                                self.gen_rust_stmt(stmt);
                            }
                        }
                        self.indent -= 1;
                        self.write_line("}");
                    }
                    _ => {}
                }
            }
            if body_unsafe {
                self.indent -= 1;
                self.write_line("}");
            }
            self.indent -= 1;
            self.write_line("}");
        } else {
            self.write_line(" unimplemented!() }");
        }
        self.blank_line();
    }

    /// Does this local declare a `Vec` and initialise it with an array literal?
    ///
    /// `var xs : []u32 = [];` maps its TYPE to `Vec<u32>` and emits its VALUE as `[]`,
    /// so rustc reads `expected `Vec<u32>`, found `[_; 0]``. Nine of the twenty
    /// `mismatched types` first-errors in the corpus are this pair, and `[]` where a
    /// `Vec` is declared is the only one of them with a single unambiguous answer.
    ///
    /// `expr_to_rust` already renders the literal as `[a, b]`, so the whole repair is the
    /// three characters in front of it. Only the LOCAL is touched here: `return []` in a
    /// `Vec`-returning function and `pub const N: Vec<u32> = [...]` are the same pair in
    /// two other positions, and the const one has no answer at all -- a `Vec` cannot be a
    /// constant in Rust, which makes it a question about the type mapping rather than
    /// about this line.
    pub(crate) fn is_vec_from_array_literal(rust_type: &str, children: &[Node]) -> bool {
        rust_type.starts_with("Vec<")
            && children.len() == 1
            && children[0].kind == NodeKind::ExprArrayLiteral
    }

    /// Is this local's initialiser the single word `undefined`?
    ///
    /// Zig's word for "not initialised yet". It reached rustc as an identifier --
    /// `let mut info: EncodingInfo = undefined;` -- and `cannot find value` was the
    /// largest single name in the corpus's first-error census, 14 of 21 in its class.
    ///
    /// The answer is a DECLARATION, not a value. An earlier attempt mapped it to
    /// `Default::default()` and was withdrawn (#3223) because `[usize; 256]` has no
    /// `Default`; the blocker was the mapping, not the defect. Deferred initialisation
    /// needs no bound and is the exact semantics -- and rustc refuses a read before the
    /// assignment, which surfaces a real defect instead of defaulting it away.
    ///
    /// Distinct from `CCodegen::mentions_undefined`, which asks whether the word appears
    /// ANYWHERE in an expression (`result != undefined`). This asks whether it IS the
    /// whole initialiser, the only shape a declaration can absorb.
    pub(crate) fn is_undefined_init(children: &[Node]) -> bool {
        children.len() == 1
            && children[0].kind == NodeKind::ExprIdentifier
            && children[0].name == "undefined"
    }

    pub(crate) fn gen_rust_stmt(&mut self, stmt: &Node) {
        match stmt.kind {
            NodeKind::ExprReturn => {
                let val = if stmt.children.is_empty() {
                    "()".to_string()
                } else {
                    { let rt = self.fn_ret_type.clone(); self.expr_to_rust_as(&stmt.children[0], &rt) }
                };
                self.write_line(&format!("return {};", val));
            }
            NodeKind::StmtExpr => {
                if stmt.children.len() == 1 {
                    self.write_line(&format!("{};", self.expr_to_rust(&stmt.children[0])));
                }
            }
            NodeKind::StmtLocal => {
                // Tuple-destructuring binding: `let (a, b) = init` (name empty,
                // pattern stored in extra_field by parse_local_decl).
                if stmt.name.is_empty() && !stmt.extra_field.is_empty() {
                    let val = if stmt.children.is_empty() {
                        "()".to_string()
                    } else {
                        self.expr_to_rust(&stmt.children[0])
                    };
                    self.write_line(&format!("let ({}) = {};", stmt.extra_field, val));
                    return;
                }
                let kw = if stmt.extra_mutable || self.mut_names.contains(&stmt.name) { "let mut" } else { "let" };
                let typ = Self::t27_type_to_rust(&stmt.extra_type);
                if stmt.children.is_empty() || Self::is_undefined_init(&stmt.children) {
                    if stmt.extra_type.is_empty() {
                        self.write_line(&format!("{} {};", kw, stmt.name));
                    } else {
                        self.write_line(&format!("{} {}: {};", kw, stmt.name, typ));
                    }
                } else {
                    let val = self.expr_to_rust(&stmt.children[0]);
                    let val = if Self::is_vec_from_array_literal(&typ, &stmt.children) {
                        format!("vec!{val}")
                    } else {
                        val
                    };
                    if stmt.extra_type.is_empty() {
                        self.write_line(&format!("{} {} = {};", kw, stmt.name, val));
                    } else {
                        self.write_line(&format!("{} {}: {} = {};", kw, stmt.name, typ, val));
                    }
                }
            }
            NodeKind::StmtAssign => {
                if stmt.children.len() >= 2 {
                    let target = self.expr_to_rust(&stmt.children[0]);
                    let val = self.expr_to_rust(&stmt.children[1]);
                    self.write_line(&format!(
                        "{}{}{};",
                        target,
                        assign_op_text(&stmt.extra_op),
                        val
                    ));
                }
            }
            NodeKind::StmtIf => {
                self.write_indent();
                self.write("if ");
                if !stmt.children.is_empty() {
                    self.write(&self.expr_to_rust_cond(&stmt.children[0]));
                }
                self.write(" {\n");
                self.indent += 1;
                if stmt.children.len() > 1 {
                    for s in &stmt.children[1].children {
                        self.gen_rust_stmt(s);
                    }
                }
                self.indent -= 1;
                if stmt.children.len() > 2 {
                    self.write_indent();
                    self.write("} else {\n");
                    self.indent += 1;
                    for s in &stmt.children[2].children {
                        self.gen_rust_stmt(s);
                    }
                    self.indent -= 1;
                }
                self.write_line("}");
            }
            NodeKind::StmtWhile => {
                self.write_indent();
                self.write("while ");
                if !stmt.children.is_empty() {
                    self.write(&self.expr_to_rust_cond(&stmt.children[0]));
                }
                self.write(" {\n");
                self.indent += 1;
                if stmt.children.len() > 1 {
                    for s in &stmt.children[stmt.children.len() - 1].children {
                        self.gen_rust_stmt(s);
                    }
                    // body is the LAST child; `while (c) : (step)` puts the step at [1],
                    // and Rust has no continue expression, so it becomes the last statement.
                    if stmt.children.len() > 2 {
                        self.gen_rust_stmt(unwrap_single(&stmt.children[1]));
                    }
                }
                self.indent -= 1;
                self.write_line("}");
            }
            NodeKind::StmtBreak => {
                self.write_line("break;");
            }
            NodeKind::StmtContinue => {
                self.write_line("continue;");
            }
            NodeKind::StmtFor => {
                self.write_indent();
                self.write("for ");
                // The capture lives in `params` in BOTH shapes the parser builds:
                // `for (xs) |x| { }` pushes it there and so does the bare
                // `for x in xs { }` collection form. This read `children[1].name`,
                // and for the bare form children[1] is the BODY BLOCK, whose name is
                // the literal "body" -- so every range loop emitted `for body in ..`.
                let capture = stmt
                    .params
                    .first()
                    .map(|(n, _)| n.clone())
                    .unwrap_or_else(|| {
                        if stmt.children.len() > 1 {
                            stmt.children[1].name.clone()
                        } else {
                            String::new()
                        }
                    });
                self.write(&capture);
                self.write(" in ");
                if !stmt.children.is_empty() {
                    self.write(&self.expr_to_rust(&stmt.children[0]));
                }
                self.write(" {\n");
                self.indent += 1;
                // The body is the LAST child, not children[2]. The bare form builds
                // two children -- iterable, body -- so the body was dropped entirely
                // and the loop emitted empty, with exit code 0.
                if stmt.children.len() > 1 {
                    if let Some(body) = stmt.children.last() {
                        for s in &body.children {
                            self.gen_rust_stmt(s);
                        }
                    }
                }
                self.indent -= 1;
                self.write_line("}");
            }
            NodeKind::StmtForRange => {
                self.write_indent();
                self.write(&format!("for {} in ", stmt.name));
                if stmt.children.len() >= 2 {
                    self.write(&self.expr_to_rust(&stmt.children[0]));
                    self.write("..");
                    self.write(&self.expr_to_rust(&stmt.children[1]));
                }
                self.write(" {\n");
                self.indent += 1;
                if stmt.children.len() > 2 {
                    for s in &stmt.children[2].children {
                        self.gen_rust_stmt(s);
                    }
                }
                self.indent -= 1;
                self.write_line("}");
            }
            _ => {}
        }
    }

    /// Zig builtins, in Rust.
    ///
    /// t27's surface is Zig-shaped, so `@as`, `@intCast`, `@min` and friends
    /// appear in specs. The Rust emitter passed them through verbatim -- 27
    /// distinct builtins, ~250 occurrences across 43 specs -- and `@as(u32, x)`
    /// is not Rust, so every one of those files failed to compile. Nothing
    /// reported it, because `corpus` did not measure the Rust backend at all.
    ///
    /// Two groups, and the difference matters. Where Zig names the target type
    /// the translation is exact. Where Zig INFERS it from context (`@intCast`,
    /// `@floatFromInt`) the honest Rust is `as _`, which asks rustc to infer
    /// from the same context -- a `let` with a declared type, or a `return` in
    /// a typed fn. Guessing a concrete width instead would be a silent wrong
    /// answer, which is the defect class this backend has just been cleared of.
    pub(crate) fn zig_builtin_to_rust(name: &str, args: &[String]) -> Option<String> {
        if !name.starts_with('@') {
            return None;
        }
        let a = |i: usize| args.get(i).cloned().unwrap_or_default();
        let two = args.len() == 2;
        let one = args.len() == 1;
        Some(match name {
            // Target named by the source: exact.
            "@as" if two => format!("({} as {})", a(1), Self::t27_type_to_rust(&a(0))),
            "@intCast" | "@floatCast" | "@truncate" if two => {
                format!("({} as {})", a(1), Self::t27_type_to_rust(&a(0)))
            }
            "@intFromFloat" | "@floatFromInt" if two => {
                format!("({} as {})", a(1), Self::t27_type_to_rust(&a(0)))
            }
            // Target inferred from context, exactly as in Zig.
            "@intCast" | "@floatCast" | "@truncate" | "@intFromFloat" | "@floatFromInt"
                if one =>
            {
                format!("({} as _)", a(0))
            }
            // A fieldless enum casts to its discriminant in both languages.
            "@intFromEnum" if one => format!("({} as i32)", a(0)),
            // Method calls in Rust.
            "@min" if two => format!("({}).min({})", a(0), a(1)),
            "@max" if two => format!("({}).max({})", a(0), a(1)),
            "@sqrt" | "@abs" | "@round" | "@floor" | "@ceil" | "@trunc" | "@exp" | "@log"
            | "@sin" | "@cos" | "@tan"
                if one =>
            {
                format!("({}).{}()", a(0), &name[1..])
            }
            // Operators in Rust.
            "@rem" if two => format!("({} % {})", a(0), a(1)),
            "@mod" if two => format!("({}).rem_euclid({})", a(0), a(1)),
            "@divTrunc" if two => format!("({} / {})", a(0), a(1)),
            "@divFloor" if two => format!("({}).div_euclid({})", a(0), a(1)),
            // Anything else keeps its spelling: a wrong translation is worse
            // than an untranslated one, because the first compiles.
            _ => return None,
        })
    }

    /// Split a comma-separated type list, honouring nesting.
    ///
    /// A naive `split(',')` cuts `Map<K, V>, T` into `Map<K`, ` V>` and ` T`, which is
    /// worse than the input. Shared by the tuple arm and the map arm so the two cannot
    /// disagree about what a comma means.
    pub(crate) fn split_type_list(inner: &str) -> Option<Vec<String>> {
        let mut parts: Vec<String> = Vec::new();
        let (mut depth, mut start) = (0i32, 0usize);
        for (i, c) in inner.char_indices() {
            match c {
                '<' | '[' | '(' => depth += 1,
                // `->` is a `-` then a `>`, and counting that `>` as a close drove depth
                // NEGATIVE on `fn(A) -> B`, making the split silently wrong rather than
                // absent. A list that does not balance is not one this function can answer
                // about, and None is the honest reply.
                '>' | ']' | ')' => {
                    depth -= 1;
                    if depth < 0 {
                        return None;
                    }
                }
                ',' if depth == 0 => {
                    parts.push(inner[start..i].to_string());
                    start = i + c.len_utf8();
                }
                _ => {}
            }
        }
        if depth != 0 {
            return None;
        }
        parts.push(inner[start..].to_string());
        // An EMPTY argument is not an argument. `std.StringHashMap()` split to one empty
        // string, passed a `len() == 1` guard and emitted `HashMap<&'static str, >`,
        // which is not Rust: the guard counted commas where it meant to count types.
        if parts.iter().any(|q| q.trim().is_empty()) {
            return None;
        }
        Some(parts)
    }

    /// Is this emitted Rust type `Copy`?
    ///
    /// Deliberately a CLOSED list of primitives plus `&'static str` and fixed-size arrays
    /// of them. No transitivity: another struct's name answers false even when that struct
    /// did qualify, because getting it wrong in the other direction emits a `Copy` that
    /// does not compile, and a missing `Copy` only leaves the status quo.
    /// `is_copy_rust_type`, plus the declared types this module can emit `Copy`.
    ///
    /// The static form knows the scalars and `[T; N]`; it cannot know that
    /// `MemPort` was itself emitted `Copy`, so `[MemPort; 8]` disqualified its
    /// owner. `copy_types` closes exactly that gap and nothing else.
    pub(crate) fn rust_type_is_copy(&self, t: &str) -> bool {
        let t = t.trim();
        if Self::is_copy_rust_type(t) {
            return true;
        }
        if let Some(inner) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            if let Some((elem, _len)) = inner.rsplit_once(';') {
                return self.rust_type_is_copy(elem);
            }
        }
        self.copy_types.contains(t)
    }

    pub(crate) fn is_copy_rust_type(t: &str) -> bool {
        let t = t.trim();
        if matches!(
            t,
            "u8" | "u16" | "u32" | "u64" | "u128" | "usize"
                | "i8" | "i16" | "i32" | "i64" | "i128" | "isize"
                | "f32" | "f64" | "bool" | "char" | "&'static str"
        ) {
            return true;
        }
        // `[T; N]` is Copy exactly when T is.
        if let Some(inner) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            if let Some((elem, _len)) = inner.rsplit_once(';') {
                return Self::is_copy_rust_type(elem);
            }
        }
        false
    }

    pub(crate) fn t27_type_to_rust(t27_type: &str) -> String {
        let t = t27_type.trim();
        // Handle optional types. t27 writes the Zig spelling -- a LEADING `?`
        // (`?u64`, `?[]u8`) -- and only the trailing form was recognised, so
        // W581's newly-visible optionals fell through to the default and Rust
        // received `?[]u8`, which does not compile.
        let (base_type, is_optional) = if let Some(rest) = t.strip_prefix('?') {
            (rest.trim(), true)
        } else if t.ends_with('?') {
            (&t[..t.len() - 1], true)
        } else {
            (t, false)
        };

        // A Zig standard-library MAP, which eight corpus fields declare as their type:
        //
        //     "std.StringHashMap([]const u8)"      5 fields
        //     "std.HashMap(K, V)"                  3 fields
        //
        // The type is written as a QUOTED STRING in the spec; the compiler strips the
        // quotes and emits the content, so rustc received `std.StringHashMap(...)`, which
        // is not Rust. `StringHashMap` keys by string, so its Rust equivalent names the
        // key type the Zig form leaves implicit.
        //
        // Anchored on the WHOLE type string. `std.math.`, `std.mem.` and the rest appear
        // only in expression position and never reach this function, but an unanchored
        // match would be a rule about a prefix rather than about a type.
        if let Some(rest) = base_type.strip_prefix("std.StringHashMap(") {
            if let Some(v) = rest.strip_suffix(')') {
                // ARITY. `StringHashMap` takes exactly one argument; without this guard
                // `std.StringHashMap(K, V)` emitted `HashMap<String, K, V>` -- three type
                // arguments, which is not Rust. A wrong arity now falls through to the
                // default and rustc says so loudly, which is the honest outcome.
                let args = Self::split_type_list(v).unwrap_or_default();
                if args.len() == 1 {
                    // The KEY type is whatever this emitter maps `[]const u8` to, not a
                    // hardcoded `String`. Zig's `StringHashMap` keys by `[]const u8`, and
                    // writing `String` here made two spellings of the same intent produce
                    // incompatible Rust: `std.StringHashMap(u32)` gave
                    // `HashMap<String, u32>` while `std.HashMap([]const u8, u32)` gave
                    // `HashMap<&'static str, u32>`. One emitter, one answer.
                    let key = Self::t27_type_to_rust("[]const u8");
                    let out = format!(
                        "std::collections::HashMap<{key}, {}>",
                        Self::t27_type_to_rust(args[0].trim())
                    );
                    return if is_optional { format!("Option<{out}>") } else { out };
                }
            }
        }
        if let Some(rest) = base_type.strip_prefix("std.HashMap(") {
            if let Some(kv) = rest.strip_suffix(')') {
                let parts = Self::split_type_list(kv).unwrap_or_default();
                if parts.len() == 2 {
                    let out = format!(
                        "std::collections::HashMap<{}, {}>",
                        Self::t27_type_to_rust(parts[0].trim()),
                        Self::t27_type_to_rust(parts[1].trim())
                    );
                    return if is_optional { format!("Option<{out}>") } else { out };
                }
            }
        }

        // A TUPLE maps element by element. Without this arm `(A, B)` fell through to
        // the default and was emitted verbatim, so an inner `[]f32` -- which every other
        // position maps to `Vec<f32>` -- reached rustc as `[]f32`. The rule existed and
        // did not travel into this position. Measured on the corpus: 6 specs.
        //
        // The split is DEPTH-AWARE. A naive `split(',')` would cut `(Map<K, V>, T)` into
        // `Map<K` and ` V>` and produce something worse than the input.
        if base_type.starts_with('(') && base_type.ends_with(')') && base_type.len() > 2 {
            let inner = &base_type[1..base_type.len() - 1];
            let parts = match Self::split_type_list(inner) {
                Some(p) => p,
                // Malformed inside a tuple: leave it exactly as written, which is what
                // this position did before the arm existed. rustc then says so loudly.
                None => {
                    return if is_optional {
                        format!("Option<{base_type}>")
                    } else {
                        base_type.to_string()
                    }
                }
            };
            // A one-element "tuple" is a parenthesised type, not a tuple, and Rust writes
            // it without the comma. Emitting `(T,)` there would change the type.
            let mapped: Vec<String> = parts
                .iter()
                .map(|q| Self::t27_type_to_rust(q.trim()))
                .collect();
            let joined = format!("({})", mapped.join(", "));
            return if is_optional { format!("Option<{joined}>") } else { joined };
        }

        let rust_type = match base_type {
            "u8" | "u16" | "u32" | "u64" | "u128" => base_type.to_string(),
            "i8" | "i16" | "i32" | "i64" | "i128" => base_type.to_string(),
            "f32" | "f64" => base_type.to_string(),
            // The generic spellings, which every neighbour already answers and this
            // mapper never learned. `t27_array_type_to_zig` (compiler.rs:8349) carries
            // them with a comment naming the same defect one backend over:
            //
            //   "float" => "f64", "double" => "f64", "int" => "i32", "uint" => "u32",
            //   // W591: `float` is not a Zig type. Same family as the f32/f64 gap
            //   // W583 found on the C side -- a scalar the corpus spells and the
            //   // mapper never learned, so it passed through the `other` arm and
            //   // reached the backend verbatim.
            //
            // and the C emitter matches on `"f16" | "f32" | "f64" | "float" | "double"`
            // in three places. Here they fell to the default and reached rustc as
            // `int` and `float`, which are not Rust types -- `cannot find type` was
            // the largest first-error class in the corpus.
            "int" => "i32".to_string(),
            "uint" => "u32".to_string(),
            "float" | "double" => "f64".to_string(),
            "GF16" | "gf16" => "u16".to_string(),
            "bool" => "bool".to_string(),
            // The Zig mapper spells this `"str" | "string" => "[]const u8"`
            // (compiler.rs:8322) and the C emitter writes `const char**` for
            // `[string]`; only this mapper knew the short spelling, so 34 specs
            // using the long one received the bare word `string` as a Rust type.
            // Both siblings map this to a BORROWED form -- the Zig mapper writes
            // `[]const u8` at compiler.rs:8322 and the C emitter writes
            // `const char*` -- and only this one made it owned. `String` is not
            // constructible in a `const` item, which is where the corpus mostly
            // uses it, so 48 of the 75 specs whose first error was E0308 carried
            //     pub const X: String = "literal";
            //     expected `String`, found `&str`
            // `&'static str` narrows what a field may hold, and that narrowing is
            // what both siblings already chose: neither `[]const u8` nor
            // `const char*` owns its bytes.
            "str" | "string" => "&'static str".to_string(),
            "void" => "()".to_string(),
            // `[]const u8` is the source language's own spelling of a BORROWED
            // string, and the argument for treating it that way is already
            // written thirty lines above, on the `str` arm: "neither `[]const u8`
            // nor `const char*` owns its bytes". That arm was given the borrowed
            // form and this spelling was left going down the owned path, so a
            // const declared with it came out as
            //
            //     pub const SPDX_HEADER: Vec<u8> = "// SPDX-...";
            //
            // which is `expected Vec<u8>, found &str` -- and a `Vec` cannot be
            // built in a const at all.
            //
            // Keyed on the `const` QUALIFIER, not on the element type. A plain
            // `[]u8` is a mutable byte buffer and stays a `Vec<u8>`: measured,
            // mapping both spellings regressed `specs/igla/race/opcodes.t27`,
            // whose `chain: []u8` is indexed as `chain[(idx) as usize]` and
            // cannot be a `str`. The regression is what located the boundary.
            //
            // The Zig backend already writes `const SPDX_HEADER: []const u8` and
            // `zig build-obj` accepts it.
            "[]const u8" => "&'static str".to_string(),
            t if t.starts_with("[]") => {
                // `[]const u8` is the Zig spelling of a slice of const u8, and
                // the `const` qualifies the POINTEE. Rust's `Vec<T>` has no
                // such qualifier, and carrying it through produced
                //
                //     pub reason: Option<Vec<const u8>>,
                //
                // which rustc cannot even parse. 84 of 559 generated files
                // contained one; they were not among the specs any first-error
                // histogram named, because rustc gives up before it reaches a
                // diagnosable error code.
                let inner = t[2..].trim_start();
                let inner = inner.strip_prefix("const ").unwrap_or(inner);
                format!("Vec<{}>", Self::t27_type_to_rust(inner))
            }
            // [T; N] form (Rust-style fixed array). Must stay a real array:
            // dropping the element type produced `Vec<>`, which does not compile.
            t if t.starts_with('[') && t.ends_with(']') && t[1..].contains(';') => {
                let body = &t[1..t.len() - 1];
                match body.split_once(';') {
                    Some((elem, len)) => {
                        let elem_rust = Self::t27_type_to_rust(elem.trim());
                        let len = len.trim();
                        if len.chars().all(|c| c.is_ascii_digit()) {
                            format!("[{}; {}]", elem_rust, len)
                        } else {
                            // Named constants are emitted as u32; array lengths must be usize.
                            format!("[{}; {} as usize]", elem_rust, len)
                        }
                    }
                    None => t.to_string(),
                }
            }
            t if t.starts_with('[') && t.contains(']') => {
                let end = t.rfind(']').unwrap();
                let inside = &t[1..end];
                if let Some(semi) = inside.find(';') {
                    // Rust-style fixed-size array `[T; N]`: element before `;`,
                    // size after. (Previously only the Zig-style `[N]T` form was
                    // handled; `[T; N]` took the empty suffix after `]` and emitted
                    // `Vec<>` -> E0107. #1457.) Array lengths must be `usize`, and
                    // spec size consts are u32, so cast in the const-expr position.
                    let elem = inside[..semi].trim();
                    let size = inside[semi + 1..].trim();
                    format!("[{}; {} as usize]", Self::t27_type_to_rust(elem), size)
                } else {
                    // Two spellings share this shape and the element type sits on
                    // opposite sides of the bracket.
                    //
                    // Zig-style `[N]T` puts the SIZE in the brackets and the element
                    // after them. t27's own `[T]` -- the spelling the corpus actually
                    // uses, as in `proof_steps: [ProofStep]` -- puts the ELEMENT in
                    // the brackets and leaves nothing after. Reading only the tail
                    // gave the empty string, so 52 specs received `Vec<>`, which
                    // rustc cannot parse; everything behind it in the file was
                    // invisible to any first-error histogram.
                    //
                    // The C emitter already reads the second form correctly -- the
                    // same field comes out as `ProofStep* proof_steps;` -- so the
                    // target is set by a sibling backend, not inferred here.
                    let after = &t[end + 1..];
                    if after.trim().is_empty() {
                        // t27's own `[T]`: the element is inside and there is no
                        // size, so a growable Vec is the honest lowering.
                        format!("Vec<{}>", Self::t27_type_to_rust(inside))
                    } else if inside.trim().is_empty() {
                        // `[]T` -- a slice. Also unsized.
                        format!("Vec<{}>", Self::t27_type_to_rust(after))
                    } else {
                        // Zig-style `[N]T`: the SIZE is in the brackets. It was
                        // discarded here and the type came out `Vec<T>`, which
                        // loses the length and cannot stand in a `const` at all.
                        // The right answer was already in this same mapper: the
                        // `[T; N]` branch forty lines above writes a real array,
                        // and its comment records that only the Zig spelling used
                        // to be handled. The two swapped places and one was left
                        // behind.
                        //
                        // Array lengths are `usize` and spec size consts are u32,
                        // so a named size is cast in the const-expr position,
                        // exactly as the sibling branch does.
                        // Not everything inside the brackets is a size. `[*]T` is
                        // the source language's many-item POINTER, and reading its
                        // `*` as a length produced `[T; * as usize]`, which does
                        // not parse -- a regression this change caused and the
                        // measurement caught. Anything that is not a digit string
                        // or a plain identifier keeps the previous unsized
                        // lowering.
                        let size = inside.trim();
                        let sized = !size.is_empty()
                            && (size.chars().all(|c| c.is_ascii_digit())
                                || size
                                    .chars()
                                    .all(|c| c.is_ascii_alphanumeric() || c == '_'));
                        if !sized {
                            return_unsized(Self::t27_type_to_rust(after))
                        } else {
                        let elem = Self::t27_type_to_rust(after);
                        if size.chars().all(|c| c.is_ascii_digit()) {
                            format!("[{}; {}]", elem, size)
                        } else {
                            format!("[{}; {} as usize]", elem, size)
                        }
                        }
                    }
                }
            }
            t if t.starts_with('*') => {
                // Three spellings arrive here and only one needs a keyword
                // supplied. `param_type_to_c` has carried the C half of this
                // since it found the same text passing through verbatim in 52
                // generated files; the Rust half was never written, and Rust
                // is stricter -- a raw pointer without `const` or `mut` does
                // not parse at all, so everything behind it was invisible.
                //
                // `*const T` and `*mut T` are already Rust and must pass
                // through untouched: blindly prefixing `*mut` produced
                // `*mut const BezierCurve`, which regressed a spec that had
                // been accepted. Only the bare `*T` needs a qualifier, and
                // bare means MUTABLE in the source language.
                let rest = t[1..].trim_start();
                if let Some(inner) = rest.strip_prefix("const ") {
                    format!("*const {}", Self::t27_type_to_rust(inner))
                } else if let Some(inner) = rest.strip_prefix("mut ") {
                    format!("*mut {}", Self::t27_type_to_rust(inner))
                } else {
                    // Stays `*mut` HERE. A bare `*T` is an out-parameter and
                    // `&mut T` is the only rendering under which the emitted
                    // `*p = v` compiles -- but that rewrite belongs in
                    // PARAMETER position only. Applied to every position it
                    // reached struct fields, and `pub fail: &mut ACTrieNode`
                    // needs a lifetime: 9 introduced E0106/E0308 across 3
                    // specs, against 1 revealed. See `gen_fn`.
                    format!("*mut {}", Self::t27_type_to_rust(rest))
                }
            }
            // A dotted foreign type has no Rust spelling either.
            // `param_type_to_c` has answered this since it found
            // `std.mem.Allocator x;` reaching a C header: "`void*` is the
            // honest lowering and what a hand-written binding uses". Rust's
            // `void*` is `*mut ()`, and it needs no import.
            //
            // Without the arm the path arrived verbatim and rustc stopped at
            // the first dot -- `pub allocator: std.mem.Allocator,` -- so the
            // rest of the file was never read. One field accounted for 15 of
            // the 24 specs in this class.
            //
            // Bracket forms are matched by the arms above, exactly as the C
            // rule excludes a leading `[` from its own dotted check.
            // A generic USE keeps the declaration's call-style spelling:
            // `List(T)` where Rust wants `List<T>`. Fixing only the declaration
            // left this behind, and rustc says so precisely -- "parenthesized
            // type parameters may only be used with a `Fn` trait" -- in 12 of
            // the 19 specs of this class.
            t if t.ends_with(')') && t.find('(').is_some_and(|i| i > 0) => {
                let open = t.find('(').unwrap();
                let head = t[..open].trim();
                let args = &t[open + 1..t.len() - 1];
                if head.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !head.is_empty() {
                    let mapped: Vec<String> = args
                        .split(',')
                        .map(|a| Self::t27_type_to_rust(a.trim()))
                        .collect();
                    format!("{}<{}>", head, mapped.join(", "))
                } else {
                    t.to_string()
                }
            }
            t if t.contains('.') => "*mut ()".to_string(),
            t => t.to_string(), // Custom type name
        };

        if is_optional {
            format!("Option<{}>", rust_type)
        } else {
            rust_type
        }
    }

    /// Syntactic test: does this expression already evaluate to a Rust `bool`?
    /// t27 treats comparisons as integers; Rust does not, so every crossing
    /// between the two has to be made explicit.
    pub(crate) fn expr_is_bool(&self, node: &Node) -> bool {
        match node.kind {
            NodeKind::ExprBinary => matches!(
                node.extra_op.as_str(),
                "==" | "!=" | "<" | "<=" | ">" | ">=" | "and" | "or" | "&&" | "||"
            ),
            NodeKind::ExprUnary => node.extra_op == "!" || node.extra_op == "not",
            NodeKind::ExprLiteral => node.value == "true" || node.value == "false",
            NodeKind::ExprIdentifier => self.bool_vars.contains(&node.name),
            NodeKind::ExprCall => self.bool_fns.contains(&node.name),
            NodeKind::ExprFieldAccess => self.bool_fields.contains(&node.name),
            _ => false,
        }
    }

    /// Emit an expression in a condition position (`if`, `while`).
    pub(crate) fn expr_to_rust_cond(&self, node: &Node) -> String {
        let s = self.expr_to_rust(node);
        if self.expr_is_bool(node) {
            s
        } else {
            format!("({}) != 0", s)
        }
    }

    pub(crate) fn is_int_type(ty: &str) -> bool {
        matches!(
            ty.trim(),
            "u8" | "u16" | "u32" | "u64" | "u128" | "i8" | "i16" | "i32" | "i64" | "i128" | "usize" | "isize"
        )
    }

    /// Best-effort width inference for an integer-valued expression, in Rust
    /// type names. `None` means "no declared width to go on" — either the
    /// expression is an unsuffixed literal (which Rust infers at the use site)
    /// or its type was never declared — and callers must not force a cast on
    /// that, since the inference is what makes the existing output compile.
    pub(crate) fn infer_int_type(&self, node: &Node) -> Option<String> {
        let known = |t: &String| {
            if Self::is_int_type(t) {
                Some(t.clone())
            } else {
                None
            }
        };
        match node.kind {
            NodeKind::ExprIdentifier => self
                .var_types
                .get(&node.name)
                .or_else(|| self.const_types.get(&node.name))
                .and_then(known),
            NodeKind::ExprCall => self
                .fn_ret_types
                .get(&node.name)
                .and_then(known)
                // `.len()` is emitted verbatim and Rust's is always `usize`, but
                // nothing declared it, so the inference returned None and
                // `coerce_binary_operands` bailed before it could bridge the
                // widths. The bridge itself already exists and is already applied
                // -- one file carries seventeen `as usize` casts in INDEX position
                // while the comparison three lines away has none.
                //
                // A module function genuinely named `len` arrives as `len`, not
                // `x.len`, so requiring the receiver keeps this off user code.
                .or_else(|| {
                    if node.name.ends_with(".len") && node.name.len() > 4 {
                        Some("usize".to_string())
                    } else {
                        None
                    }
                }),
            NodeKind::ExprCast => {
                let target = node.extra_type.split('[').next().unwrap_or("").trim();
                if Self::is_int_type(target) {
                    Some(target.to_string())
                } else {
                    None
                }
            }
            NodeKind::ExprUnary if node.children.len() == 1 => {
                self.infer_int_type(&node.children[0])
            }
            NodeKind::ExprBinary if node.children.len() >= 2 => {
                // Comparisons and logical ops are `bool`, not integers.
                if self.expr_is_bool(node) {
                    return None;
                }
                // A shift takes the width of its left operand.
                let left = self.infer_int_type(&node.children[0]);
                if node.extra_op == "<<" || node.extra_op == ">>" {
                    return left;
                }
                // Otherwise the result is whatever `coerce_binary_operands`
                // widened both sides to; the two must stay in agreement.
                match (left, self.infer_int_type(&node.children[1])) {
                    (Some(a), Some(b)) => Some(Self::join_int_types(&a, &b)),
                    (Some(a), None) => Some(a),
                    (None, right) => right,
                }
            }
            _ => None,
        }
    }

    /// Record the width of every untyped local whose initialiser has one, in
    /// source order so a local may be inferred from an earlier local. Locals
    /// initialised from a bare literal are deliberately left unknown — Rust
    /// infers those at the use site, and pinning a width here could conflict.
    pub(crate) fn record_inferred_locals(&mut self, nodes: &[Node]) {
        for n in nodes {
            if n.kind == NodeKind::StmtLocal
                && !n.name.is_empty()
                && n.extra_type.trim().is_empty()
                && !n.children.is_empty()
                && !self.var_types.contains_key(&n.name)
            {
                if let Some(t) = self.infer_int_type(&n.children[0]) {
                    self.var_types.insert(n.name.clone(), t);
                }
            }
            self.record_inferred_locals(&n.children);
        }
    }

    /// Bit width of a Rust integer type name. `usize`/`isize` are treated as
    /// 64-bit, matching every target this repo builds for.
    pub(crate) fn int_rank(ty: &str) -> u32 {
        match ty.trim() {
            "u8" | "i8" => 8,
            "u16" | "i16" => 16,
            "u32" | "i32" => 32,
            "u64" | "i64" | "usize" | "isize" => 64,
            "u128" | "i128" => 128,
            _ => 0,
        }
    }

    /// Common type for a mixed-width binary operation: the wider operand wins.
    /// Equal ranks that still differ (`u32`/`i32`, `u64`/`usize`) resolve to
    /// the left operand, matching the left-biased inference above.
    pub(crate) fn join_int_types(a: &str, b: &str) -> String {
        if Self::int_rank(a) >= Self::int_rank(b) {
            a.to_string()
        } else {
            b.to_string()
        }
    }

    /// Rust requires both operands of an arithmetic/bitwise/comparison operator
    /// to have the *same* integer type; t27 does not. Cast the narrower side up
    /// so the emitted operator compiles. Shifts are exempt — Rust already
    /// accepts any integer type as the shift amount.
    pub(crate) fn coerce_binary_operands(&self, node: &Node, left: &mut String, right: &mut String) {
        if matches!(node.extra_op.as_str(), "<<" | ">>") {
            return;
        }
        let (lt, rt) = match (
            self.infer_int_type(&node.children[0]),
            self.infer_int_type(&node.children[1]),
        ) {
            (Some(lt), Some(rt)) => (lt, rt),
            _ => return,
        };
        if lt == rt {
            return;
        }
        let common = Self::join_int_types(&lt, &rt);
        if lt != common {
            *left = format!("({} as {})", left, common);
        }
        if rt != common {
            *right = format!("({} as {})", right, common);
        }
    }

    /// Emit an expression in an integer position (return value, typed local).
    pub(crate) fn expr_to_rust_as(&self, node: &Node, ty: &str) -> String {
        let s = self.expr_to_rust(node);
        let ty = ty.trim();
        if !Self::is_int_type(ty) {
            return s;
        }
        if self.expr_is_bool(node) {
            return format!("({}) as {}", s, ty);
        }
        // Rust has no implicit integer widening: returning a `u8` parameter or
        // a `u64` expression from a `-> u32` function is E0308. t27 accepts the
        // mixed widths, so the cast has to be materialised here.
        match self.infer_int_type(node) {
            Some(actual) if actual != ty => format!("({}) as {}", s, ty),
            _ => s,
        }
    }

    pub(crate) fn expr_to_rust(&self, node: &Node) -> String {
        match node.kind {
            // Same hole as the C emitter had, in the same place: the lexer's
            // `extra_kind == "string"` tag is on the node and this arm returned
            // the raw value, so `let s = "hello world"` became
            // `let s = hello world;` and `const NAME : str = "trinity"` became
            // `pub const NAME: String = trinity;`.
            NodeKind::ExprLiteral if node.extra_kind == "string" => {
                format!("\"{}\"", Codegen::zig_escape(&node.value))
            }
            NodeKind::ExprLiteral => node.value.clone(),
            // The source language spells the empty optional `null`; Rust spells
            // it `None`. It arrived as a bare identifier and rustc answered
            // `cannot find value `null` in this scope`. A comparison against it
            // is the common shape -- `if (base != null)` -- and `Option<T>`
            // compares fine, so the direct translation needs no idiom choice.
            //
            // Anchored inside `expr_to_rust`: `expr_to_string` carries the same
            // arm and is not a backend, so it must keep returning the name.
            NodeKind::ExprIdentifier if node.name == "null" => "None".to_string(),
            NodeKind::ExprIdentifier => node.name.clone(),
            NodeKind::ExprBinary => {
                if node.children.len() >= 2 {
                    let mut left = self.expr_to_rust(&node.children[0]);
                    let mut right = self.expr_to_rust(&node.children[1]);
                    self.coerce_binary_operands(node, &mut left, &mut right);
                    // Zig-style wrapping operators (+% -% *%) have no infix form
                    // in Rust; lower them to the wrapping_* methods. Emitting the
                    // literal operator produced uncompilable Rust. Checked +/-/*
                    // stay infix so the Rust backend keeps the same overflow-panic
                    // semantics as the Zig backend.
                    if let Some(method) = match node.extra_op.as_str() {
                        "+%" => Some("wrapping_add"),
                        "-%" => Some("wrapping_sub"),
                        "*%" => Some("wrapping_mul"),
                        _ => None,
                    } {
                        return format!("({}).{}({})", left, method, right);
                    }
                    let op = match node.extra_op.as_str() {
                        "and" => "&&",
                        "or" => "||",
                        op => op,
                    };
                    format!("({} {} {})", left, op, right)
                } else {
                    "()".to_string()
                }
            }
            NodeKind::ExprCall => {
                let mut args: Vec<String> = node
                    .children
                    .iter()
                    .map(|c| self.expr_to_rust(c))
                    .collect();
                // A parameter that became `&mut [T]` needs its ARGUMENT
                // borrowed. Rewriting the parameter and not the argument left
                // `tritwise_and(a, b, temp, len)` reading
                // "expected `&mut [i32]`, found `[i32; 27]`" -- the signature
                // was right and the call was not.
                //
                // A caller passing on its OWN `&mut [T]` parameter is
                // reborrowing and must not get a second `&mut`; that is what
                // `current_mut_slice_params` is for. It is also why this cannot
                // be done by looking at the argument text alone.
                // The FREE-call spelling of the same thing. Zig exposes a
                // slice length as a field, so specs write both `x.len` and
                // `len(x)`; the second reached rustc as a call to a function
                // that does not exist -- 38 of the corpus's E0425 diagnostics.
                // Two guards, and the code checks both: `declared_fns` because
                // 3 specs declare their own `fn len`, and `field_names` because
                // 6 declare a struct field named `len`. The second is stricter
                // than this form strictly needs -- a free `len(x)` is a length
                // call even in a file that also has a `len` field -- and it is
                // kept deliberately so both spellings answer to one condition
                // rather than drifting apart.
                if node.name == "len"
                    && args.len() == 1
                    && !self.declared_fns.contains("len")
                    && !self.field_names.contains("len")
                {
                    return format!("({}).len()", args[0]);
                }
                if let Some(callee_params) = self.param_names.get(&node.name) {
                    if let Some(callee_written) = self.written_slice_params.get(&node.name) {
                        for (i, a) in args.iter_mut().enumerate() {
                            let Some(pname) = callee_params.get(i) else {
                                continue;
                            };
                            if !callee_written.contains(pname) {
                                continue;
                            }
                            if self.current_mut_slice_params.contains(a.as_str()) {
                                continue;
                            }
                            *a = format!("&mut {}", a);
                        }
                    }
                }
                let args = args;
                if let Some(built) = Self::zig_builtin_to_rust(&node.name, &args) {
                    return built;
                }
                // Specs write the math builtins BARE -- `abs(x)`, `min(a, b)` --
                // and the table above answers only to Zig's `@abs`, because its
                // first line returns None for any name without the sigil. Rust
                // has none of these as free functions, so the bare call was
                // emitted verbatim and rustc replied "cannot find function `abs`
                // in this scope". Measured: 118 of the 650 specs contain such a
                // call and 99 of those parse.
                //
                // The repair routes the bare name through the SAME table rather
                // than restating it, so the two spellings cannot drift apart.
                // The Zig backend closed this identical class at `gen_expr`.
                //
                // Guarded by `declared_fns`: 30 declarations across the corpus
                // give one of these names to a spec's own function (`fn floor` in
                // 10 specs, `fn abs` in 9). Rewriting those into a Rust method
                // would be a wrong translation that COMPILES, which is strictly
                // worse than a bare name that does not.
                // The receiver must carry a type. Rust cannot call a method on
                // an unsuffixed float literal -- `(5.0).sqrt()` is E0689, "can't
                // call method `sqrt` on ambiguous numeric type `{float}`" --
                // whereas the bare `sqrt(5.0)` merely fails with E0425 as it
                // always did. Measured over the corpus: without this guard the
                // rewrite swapped one error for another in 4 files and added
                // E0689 where none existed, which is a regression even though
                // neither form compiled. `sqrt` is also not a `const fn`, so a
                // literal receiver inside a `const` initialiser could not work
                // in any spelling.
                // The test is for an IDENTIFIER, not for a single literal token.
                // `(5.0).sqrt()` and `((2.0 / 3.141592653589793)).sqrt()` are
                // both `{float}` to rustc; only a typed name rules the ambiguity
                // out. Measured: the single-token form of this test still
                // admitted the compound one and left E0689 in 2 files.
                let receiver_is_typed = args
                    .first()
                    .map(|a| a.chars().any(|c| c.is_ascii_alphabetic()))
                    .unwrap_or(false);
                if receiver_is_typed
                    && !self.in_const_init
                    && !self.declared_fns.contains(&node.name)
                    && matches!(
                        node.name.as_str(),
                        "abs"
                            | "sqrt"
                            | "round"
                            | "floor"
                            | "ceil"
                            | "trunc"
                            | "exp"
                            // `log` is deliberately absent. Rust's `f64::log`
                            // takes a BASE argument, so `(x).log()` is E0061,
                            // "this method takes 1 argument but 0 were
                            // supplied"; the natural log is `ln`. The existing
                            // `@log` arm in `zig_builtin_to_rust` carries the
                            // same defect. It is filed rather than changed
                            // under an unrelated title.
                            | "sin"
                            | "cos"
                            | "tan"
                            | "min"
                            | "max"
                    )
                {
                    if let Some(built) =
                        Self::zig_builtin_to_rust(&format!("@{}", node.name), &args)
                    {
                        return built;
                    }
                }
                format!("{}({})", node.name, args.join(", "))
            }
            NodeKind::ExprArrayLiteral => {
                if node.children.is_empty() && !node.extra_size.trim().is_empty() {
                    // The parser stores the literal's ELEMENT TEXT in
                    // extra_size ("a,b,c" for a list, "v;n" for a repeat)
                    // with no children; emitting from children alone
                    // produced an empty (and Vec-typed) literal for a
                    // [T; N] return. Element text is valid Rust as-is.
                    let txt = node.extra_size.trim();
                    if let Some((val, count)) = txt.rsplit_once(';') {
                        format!("[{}; {}]", val.trim(), count.trim())
                    } else {
                        format!("[{}]", txt)
                    }
                } else {
                    let elems: Vec<String> = node
                        .children
                        .iter()
                        .map(|c| self.expr_to_rust(c))
                        .collect();
                    format!("[{}]", elems.join(", "))
                }
            }
            NodeKind::ExprTuple => {
                let elems: Vec<String> = node
                    .children
                    .iter()
                    .map(|c| self.expr_to_rust(c))
                    .collect();
                format!("({})", elems.join(", "))
            }
            NodeKind::ExprStructLit => {
                let fields: Vec<String> = node
                    .children
                    .iter()
                    .map(|c| {
                        let val = if c.children.is_empty() {
                            "{}".to_string()
                        } else {
                            self.expr_to_rust(&c.children[0])
                        };
                        format!("{}: {}", rust_ident(&c.name), val)
                    })
                    .collect();
                format!("{} {{ {} }}", node.name, fields.join(", "))
            }
            NodeKind::ExprEnumValue => {
                if node.extra_field.is_empty() {
                    // Shorthand `.variant`. t27 takes the enum from context the
                    // way Zig does; Rust has no such rule, so the emitter must
                    // supply it. The context available here is the declared
                    // return type of the function being emitted - exactly the
                    // case the shorthand is written for. Without it the variant
                    // was printed on the LEFT of the separator: `escalate::`.
                    if self.enum_names.contains(&self.fn_ret_type) {
                        format!("{}::{}", self.fn_ret_type, node.name)
                    } else {
                        node.name.clone()
                    }
                } else {
                    format!("{}::{}", node.name, node.extra_field)
                }
            }
            NodeKind::ExprUnary => {
                if !node.children.is_empty() {
                    let operand = &node.children[0];
                    // `!x` on an integer is logical negation in t27 but bitwise
                    // negation in Rust; emit an explicit zero test instead.
                    // On an operand that is already a Rust `bool` (comparison,
                    // `bool` parameter/local, or call to a `-> bool` function)
                    // the zero test is itself uncompilable — `bool == {integer}`
                    // is E0308 — so `!` has to stay `!`.
                    if (node.extra_op == "!" || node.extra_op == "not")
                        && !self.expr_is_bool(operand)
                    {
                        format!("(({}) == 0)", self.expr_to_rust(operand))
                    } else {
                        format!("{}({})", node.extra_op, self.expr_to_rust(operand))
                    }
                } else {
                    node.extra_op.clone()
                }
            }
            NodeKind::ExprFieldAccess => {
                if !node.children.is_empty() {
                    let base = self.expr_to_rust(&node.children[0]);
                    // An enum member is a path in Rust and a field access in
                    // t27's Zig-shaped syntax. Only the base tells them apart.
                    if self.enum_names.contains(&base) {
                        format!("{}::{}", base, node.name)
                    } else {
                        // `.?` is the source language's optional unwrap and reached
                        // Rust verbatim, where `?` is postfix try and only legal in a
                        // function returning Result or Option. `.unwrap()` is the
                        // direct equivalent of what the spec wrote, and the spec has
                        // already guarded it: every occurrence measured sits behind
                        // an `if x != null`.
                        if node.name == "*" {
                            // Zig spells a dereference postfix, `count.*`, and
                            // the corpus is written that way -- 70 sites across
                            // 6 specs. Rust spells it prefix. The postfix form
                            // reached rustc verbatim and did not even tokenise:
                            // "error: unexpected token: `*`".
                            format!("(*{})", base)
                        } else if node.name == "?" {
                            format!("{}.unwrap()", base)
                        } else if node.name == "len" && !self.field_names.contains("len") {
                            // Zig exposes a slice length as the FIELD `.len` and
                            // specs are written in that shape, so `data.len`
                            // reached rustc verbatim: "attempted to take value
                            // of method `len`" (E0615, 26 diagnostics). Rust
                            // spells it as a method. The Zig backend documents
                            // the mirror image of this at its own `.len` site.
                            //
                            // Guarded by the whole-file field census: 6 corpus
                            // specs declare a struct field genuinely named
                            // `len`, and in those files the access is a field
                            // and must stay one.
                            format!("{}.len()", base)
                        } else {
                            format!("{}.{}", base, rust_ident(&node.name))
                        }
                    }
                } else {
                    node.name.clone()
                }
            }
            NodeKind::ExprIndex => {
                if node.children.len() >= 2 {
                    let base = self.expr_to_rust(&node.children[0]);
                    let idx = &node.children[1];
                    let idx_str = self.expr_to_rust(idx);
                    // Array/Vec indices must be usize. t27 index expressions are
                    // u32, so cast non-literal indices. Integer literals infer
                    // usize in index position, so casting them would trip clippy.
                    if idx.kind == NodeKind::ExprLiteral {
                        format!("{}[{}]", base, idx_str)
                    } else {
                        format!("{}[({}) as usize]", base, idx_str)
                    }
                } else {
                    "()".to_string()
                }
            }
            NodeKind::ExprIf => {
                let mut s = format!("if {} {{ ", self.expr_to_rust(&node.children[0]));
                if node.children.len() > 1 {
                    s.push_str(&self.expr_to_rust(&node.children[1]));
                }
                s.push_str(" }");
                if node.children.len() > 2 {
                    s.push_str(&format!(
                        " else {{ {} }}",
                        self.expr_to_rust(&node.children[2])
                    ));
                }
                s
            }
            NodeKind::ExprSwitch => {
                if node.children.is_empty() {
                    return "/* switch */".to_string();
                }
                let scrutinee = self.expr_to_rust(&node.children[0]);
                // The arms carry Zig-shaped `.variant` shorthand, and Rust has
                // no rule that resolves it from context. The scrutinee's
                // declared type IS the enum, and `var_types` already holds
                // every parameter and local with its Rust type, so a
                // bare-identifier scrutinee resolves exactly. Anything else
                // falls back to the function's return type -- the same rule
                // ExprEnumValue uses for the shorthand a few arms above.
                let arm_enum = self
                    .var_types
                    .get(&scrutinee)
                    .filter(|t| self.enum_names.contains(*t))
                    .cloned()
                    .or_else(|| {
                        if self.enum_names.contains(&self.fn_ret_type) {
                            Some(self.fn_ret_type.clone())
                        } else {
                            None
                        }
                    });
                let mut s = format!("match {} {{\n", scrutinee);
                for i in 1..node.children.len() {
                    let arm = &node.children[i];
                    // The parser builds EVERY arm as ConstDecl. This tested for
                    // Module, which no arm is ever built as, so the loop
                    // matched nothing and the emitter printed `match x { }` --
                    // an empty match, with exit code 0, for a construct the
                    // other three backends lower correctly. Leaving the pattern
                    // unqualified would have been worse than the empty match:
                    // `match a { neg => .. }` is a BINDING in Rust, it compiles
                    // and it matches everything.
                    if arm.kind != NodeKind::ConstDecl {
                        continue;
                    }
                    // `else` is t27's catch-all; numbers and char literals are
                    // patterns in their own right and must not be qualified.
                    let names_a_variant = arm
                        .name
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_alphabetic() || c == '_');
                    let pattern = if arm.name.is_empty() || arm.name == "else" {
                        "_".to_string()
                    } else if names_a_variant {
                        match &arm_enum {
                            Some(e) => format!("{}::{}", e, arm.name),
                            None => arm.name.clone(),
                        }
                    } else {
                        arm.name.clone()
                    };
                    let body = if !arm.children.is_empty() {
                        self.expr_to_rust(&arm.children[0])
                    } else {
                        "()".to_string()
                    };
                    s.push_str(&format!("{} => {},\n", pattern, body));
                }
                s.push('}');
                s
            }
            NodeKind::ExprCast => {
                if node.children.is_empty() {
                    "()".to_string()
                } else {
                    let operand = self.expr_to_rust(&node.children[0]);
                    let target = node
                        .extra_type
                        .split('[')
                        .next()
                        .unwrap_or("")
                        .trim();
                    if target.is_empty() {
                        operand
                    } else {
                        format!("({} as {})", operand, target)
                    }
                }
            }
            _ => "()".to_string(),
        }
    }
}
