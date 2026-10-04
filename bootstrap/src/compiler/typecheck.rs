use super::*;

// ============================================================================
// Type Checker
// ============================================================================

#[derive(Debug, Clone, PartialEq)]
#[allow(dead_code)]
pub enum TypeInfo {
    Void,
    Bool,
    I8,
    I16,
    I32,
    I64,
    U8,
    U16,
    U32,
    U64,
    F32,
    F64,
    GF16,
    Str,
    Array(Box<TypeInfo>),
    Pointer(Box<TypeInfo>),
    Optional(Box<TypeInfo>),
    Custom(String),
    Unknown,
    Error,
}

pub struct TypeCheckResult {
    pub ok: bool,
    pub error_count: u32,
    pub warnings: u32,
    pub errors: Vec<String>,
}

#[derive(Clone)]
#[allow(dead_code)]
pub(crate) struct SymbolEntry {
    pub(crate) name: String,
    pub(crate) type_info: TypeInfo,
    pub(crate) is_mutable: bool,
    /// True only for module-level `const` declarations (ROM); fn-local lets
    /// follow t27's inferred-mutability convention.
    pub(crate) is_const: bool,
}

pub(crate) struct FnEntry {
    pub(crate) name: String,
    pub(crate) return_type: TypeInfo,
    pub(crate) params: Vec<(String, TypeInfo)>,
}

/// The identifier a type annotation ultimately names, with the wrappers the
/// language spells around it stripped.
///
/// `resolve_type_str` only matches whole strings, so `[]Trit` and `[3]Trit`
/// both fall through to `Custom("[]Trit")` -- the wrapper, not the type. A
/// check that consulted `Custom(..)` directly would therefore compare a name
/// nothing ever declares and report every array as unresolved.
pub(crate) fn type_base_name(t: &str) -> Option<String> {
    let mut t = t.trim();
    loop {
        let before = t;
        t = t.trim_start_matches('*').trim_start_matches('&');
        t = t.trim_end_matches('?');
        t = t.trim();
        if let Some(rest) = t.strip_prefix("const ") {
            t = rest.trim();
        }
        if let Some(rest) = t.strip_prefix('[') {
            // `[]T` and `[N]T` alike: everything up to the first `]`.
            if let Some(i) = rest.find(']') {
                t = rest[i + 1..].trim();
            }
        }
        if t == before {
            break;
        }
    }
    let ok = !t.is_empty()
        && t.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
        && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_');
    if ok {
        Some(t.to_string())
    } else {
        None
    }
}

/// Every type name this tree declares: structs, enums, and the Zig-shaped
/// `pub const Trit = enum(i8) { .. }`, which the parser records as a ConstDecl.
/// Every top-level declaration in the tree, as (name, kind), in source order.
///
/// The population is the one the BACKENDS emit from, which is why this walks
/// the AST rather than the text. A line-based matcher written while scoping
/// this reported 8 specs and 35 names; five of those specs were its own false
/// positives -- methods inside `impl` blocks in files written in Rust rather
/// than t27, which do not parse at all and emit nothing. Scope is not visible
/// to a regex.
pub(crate) fn collect_top_level_decls(node: &Node, out: &mut Vec<(String, &'static str)>) {
    for child in &node.children {
        let kind = match child.kind {
            NodeKind::StructDecl => Some("struct"),
            NodeKind::EnumDecl => Some("enum"),
            NodeKind::FnDecl => Some("fn"),
            // A test block is a DECLARATION in every backend: gen-c emits
            // `void test_{name}(void)`, gen-rust a `#[test] fn`. 29 specs
            // declare the same test name twice -- 314 names, 373 extra
            // definitions -- and the corpus reads them as 317 `redefinition
            // of 'test_...'`. `check` was silent because this collector only
            // looked at the three kinds a t27 program can CALL.
            NodeKind::TestBlock => Some("test"),
            NodeKind::BenchBlock => Some("bench"),
            _ => None,
        };
        if let Some(k) = kind {
            if !child.name.is_empty() {
                out.push((child.name.clone(), k));
            }
        }
        // Declarations may sit at file level or inside a `module` node, so the
        // scan recurses -- the same shape as `collect_declared_types`.
        collect_top_level_decls(child, out);
    }
}

/// Names declared more than once, each reported once, in first-seen order.
///
/// Two findings, because they are not the same claim and one message for both
/// would be false. Measured against the real compilers rather than assumed:
///
///   SAME NAMESPACE -- `struct A` twice, or `struct A` and `enum A`. Every
///   backend rejects it: C `redefinition of 'S'` and `tag type that does not
///   match`, rustc `error[E0428]`, zig `duplicate ...`, iverilog `has already
///   been declared in this scope`.
///
///   ACROSS NAMESPACES -- `struct A` and `fn A`. Rust and C ACCEPT this; types
///   and values live in separate namespaces there. Zig does not, because a
///   container has one namespace, and it says `duplicate struct member name`.
///   So this is a real finding and a WEAKER one, and it says so.
///
/// The corpus carries 25 of the first kind and none of the second, which is a
/// reason to state the second rule carefully rather than to leave it out: a
/// zero that nothing could have produced is not evidence.
pub(crate) fn duplicate_top_level_decls(ast: &Node) -> Vec<DuplicateDecl> {
    let mut decls: Vec<(String, &'static str)> = Vec::new();
    collect_top_level_decls(ast, &mut decls);
    // Four namespaces, not two. A test name collides only with another test
    // name: `struct deque_clear` beside `test deque_clear` is not a conflict
    // in any backend, and 138 names across 54 specs are exactly that shape.
    // Folding tests into "type" would report every one of them.
    let ns = |k: &str| match k {
        "fn" => "value",
        "test" => "test",
        "bench" => "bench",
        _ => "type",
    };

    let mut per_ns: std::collections::HashMap<(&str, &str), usize> =
        std::collections::HashMap::new();
    let mut namespaces: std::collections::HashMap<&str, std::collections::HashSet<&str>> =
        std::collections::HashMap::new();
    for (n, k) in &decls {
        *per_ns.entry((n.as_str(), ns(k))).or_insert(0) += 1;
        namespaces.entry(n.as_str()).or_default().insert(ns(k));
    }

    // A collision that exists only AFTER lowering. `fn test_booth_encode_zero`
    // and `test booth_encode_zero` are different namespaces in t27 and the same
    // identifier in C, where a test block becomes `void test_{name}(void)`.
    // Measured per backend rather than assumed:
    //   gen-c        `void test_X(void)` / `void bench_X(void)`  -- COLLIDES
    //   gen (zig)    `test "X"` is a STRING, no identifier       -- no collision
    //                `fn bench_X()`                              -- COLLIDES
    //   gen-rust     tests are not lowered at all                -- no collision
    //   gen-verilog  a test is emitted as a comment              -- no collision
    // Corpus: 66 functions are named `test_*` and 4 of them meet a test block
    // of the matching name; 0 functions are named `bench_*`, so that half is
    // stated and tested rather than left out -- a zero nothing could have
    // produced is not evidence.
    let blocks = |want: &str| {
        decls
            .iter()
            .filter(|(_, k)| *k == want)
            .map(|(n, _)| n.as_str())
            .collect::<std::collections::HashSet<&str>>()
    };
    let tests = blocks("test");
    let benches = blocks("bench");

    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for (n, k) in &decls {
        if *k == "fn" {
            if let Some(rest) = n.strip_prefix("test_") {
                if tests.contains(rest) {
                    out.push(DuplicateDecl::LoweredCollision(n.clone(), "test", "gen-c"));
                }
            }
            if let Some(rest) = n.strip_prefix("bench_") {
                if benches.contains(rest) {
                    out.push(DuplicateDecl::LoweredCollision(
                        n.clone(),
                        "bench",
                        "gen-c and gen (zig)",
                    ));
                }
            }
        }
        if !seen.insert(n.clone()) {
            continue;
        }
        let same = per_ns[&(n.as_str(), ns(k))];
        if same > 1 {
            out.push(DuplicateDecl::SameNamespace(n.clone(), k, same));
        } else if namespaces[n.as_str()].contains("type")
            && namespaces[n.as_str()].contains("value")
        {
            // Named as the PAIR it is about, not as "more than one namespace":
            // that message is only true of a type sharing a name with a
            // function, and tests now occupy namespaces of their own.
            out.push(DuplicateDecl::AcrossNamespaces(n.clone()));
        }
    }
    out
}

pub(crate) enum DuplicateDecl {
    /// The same name declared twice where one namespace holds both.
    SameNamespace(String, &'static str, usize),
    /// A type and a function sharing a name: legal in Rust and C, not in Zig.
    AcrossNamespaces(String),
    /// Two declarations that do NOT collide in t27 and DO collide once a
    /// backend has added its prefix: `fn test_x` beside `test x`.
    /// (function name, block kind, the backends that collide)
    LoweredCollision(String, &'static str, &'static str),
}

pub(crate) fn collect_declared_types(node: &Node, out: &mut std::collections::HashSet<String>) {
    match node.kind {
        NodeKind::StructDecl | NodeKind::EnumDecl => {
            out.insert(node.name.clone());
        }
        // `pub const PackedTrit = u8;  // Type alias` and
        // `pub const Trit = enum(i8) { .. }` are both type declarations spelled
        // as constants, and neither carries a type ANNOTATION -- that is what
        // separates them from `pub const ONE : i8 = 1`. Missing the alias form
        // produced 33 false warnings on specs/base/types.t27 alone.
        //
        // The test is deliberately loose. A name wrongly added here only
        // SUPPRESSES a warning; a name wrongly left out invents one. Of the two
        // failure directions only the second is loud and wrong.
        NodeKind::ConstDecl if node.extra_type.trim().is_empty() => {
            out.insert(node.name.clone());
        }
        _ => {}
    }
    for c in &node.children {
        collect_declared_types(c, out);
    }
}

/// Type annotations naming something this tree never declares.
///
/// The typechecker resolved a type name to `TypeInfo::Custom(..)` and asked no
/// further question, so `struct S { a: NoSuchType }` produced
/// "Typecheck OK (0 errors, 0 warnings)" and the first reader to notice was
/// rustc, downstream, in a different language. Measured over the corpus: **62
/// distinct undefined type names across 61 of 651 specs**, headed by `List`,
/// `Float`, `Trit`, `Int` and `Bool` -- and of those, `Float`, `Int` and `Bool`
/// are declared by NO spec at all, while `Trit` is declared by four and simply
/// not imported by the files that use it.
///
/// Reported as warnings, not errors. Making 61 specs fail is a decision about
/// what `check` means and belongs to the owner; making the omission visible
/// does not.
pub(crate) fn collect_unresolved_types(
    node: &Node,
    declared: &std::collections::HashSet<String>,
    type_params: &std::collections::HashSet<String>,
    out: &mut Vec<(String, String)>,
) {
    let mut note = |ty: &str, where_: String, out: &mut Vec<(String, String)>| {
        if let Some(base) = type_base_name(ty) {
            // TWO resolvers, and they do not agree. `resolve_type_str` knows
            // 15 spellings (`i32`, `f64`, `str`, ...); the emitter's
            // `t27_type_to_rust` also knows the language's OWN keyword
            // spellings -- `int` -> `i32`, `float` -> `f64`,
            // `string` -> `&'static str`. Asking only the first reported
            // `int`, `string` and `float` as unknown types in
            // specs/ar/coa_planning.t27, which the emitter lowers correctly.
            //
            // A name the emitter rewrites is a name the language knows. A name
            // it hands back unchanged, and that nothing declares, is the one
            // rustc will later fail to find. That disagreement between the two
            // resolvers is worth its own repair; this check works around it
            // rather than pretending it is not there.
            // The emitter answers for the spellings it REWRITES (`int` ->
            // `i32`) and passes through the ones already valid in Rust -- so
            // `usize`, `isize` and `char` came back unchanged and read as
            // undeclared types. That was 565 of the 1045 remaining warnings,
            // every one of them on `usize`, every one false.
            //
            // `int_value_bits(&base).is_some()` was tried here as a second
            // oracle and REMOVED: it answers for `usize` and `isize` and not
            // for `char`, so the explicit list below is needed anyway, and with
            // the list present dropping `int_value_bits` changes nothing --
            // measured, the test still passes and the corpus count is
            // unchanged. Three names is the whole gap.
            let emitter_knows = RustCodegen::t27_type_to_rust(&base) != base
                || matches!(base.as_str(), "char" | "usize" | "isize");
            if !declared.contains(&base)
                && !type_params.contains(&base)
                && !emitter_knows
                && matches!(resolve_type_str(&base), TypeInfo::Custom(_))
            {
                out.push((base, where_));
            }
        }
    };
    match node.kind {
        NodeKind::FnDecl => {
            note(&node.extra_return_type, format!("return type of `{}`", node.name), out);
            for (pname, ptype) in &node.params {
                note(ptype, format!("parameter `{}` of `{}`", pname, node.name), out);
            }
        }
        NodeKind::StructDecl => {
            for f in &node.children {
                note(&f.extra_type, format!("field `{}` of `{}`", f.name, node.name), out);
            }
        }
        _ => {}
    }
    for c in &node.children {
        collect_unresolved_types(c, declared, type_params, out);
    }
}

pub fn typecheck_ast(ast: &Node) -> TypeCheckResult {
    let mut result = TypeCheckResult {
        ok: true,
        error_count: 0,
        warnings: 0,
        errors: Vec::new(),
    };
    let mut symbols: Vec<SymbolEntry> = Vec::new();
    let mut fns: Vec<FnEntry> = Vec::new();

    // A type name that resolves to nothing was silently accepted, and rustc was
    // the first reader to say so. See `collect_unresolved_types`.
    {
        let mut declared = std::collections::HashSet::new();
        collect_declared_types(ast, &mut declared);
        let mut tparams = std::collections::HashSet::new();
        collect_type_params(ast, &mut tparams);
        let mut unresolved: Vec<(String, String)> = Vec::new();
        collect_unresolved_types(ast, &declared, &tparams, &mut unresolved);
        let mut seen = std::collections::HashSet::new();
        for (name, wher) in unresolved {
            if seen.insert(format!("{name}|{wher}")) {
                result
                    .errors
                    .push(format!("warning: unknown type `{name}` in {wher}"));
                result.warnings += 1;
            }
        }
    }

    // A name declared twice reaches every backend as a redeclaration, and all
    // four of them reject it -- yet `check` was silent. See
    // `duplicate_top_level_decls`.
    // A generic struct: Rust lowers it, C and Zig do not, and nothing said so.
    {
        let mut generics = Vec::new();
        generic_struct_decls(ast, &mut generics);
        let mut seen = std::collections::HashSet::new();
        for (name, ps) in generics {
            if !seen.insert(name.clone()) {
                continue;
            }
            result.errors.push(format!(
                "warning: `{name}({})` is generic -- gen-rust lowers it, but gen-c and gen-zig \
drop the parameter from the declaration and keep it at each use, where it is undeclared",
                ps.join(", ")
            ));
            result.warnings += 1;
        }
    }

    for d in duplicate_top_level_decls(ast) {
        let msg = match d {
            DuplicateDecl::SameNamespace(name, kind, n) => format!(
                "warning: `{kind} {name}` is declared {n} times -- every backend rejects a redeclaration"
            ),
            DuplicateDecl::AcrossNamespaces(name) => format!(
                "warning: `{name}` is declared as both a type and a function -- zig rejects this; rust and C do not"
            ),
            DuplicateDecl::LoweredCollision(name, block, backends) => format!(
                "warning: `fn {name}` and `{block} {}` are different names in t27 and the SAME identifier in {backends}, which emits `{name}` for the {block} block",
                name.trim_start_matches(if block == "test" { "test_" } else { "bench_" })
            ),
        };
        result.errors.push(msg);
        result.warnings += 1;
    }

    for child in &ast.children {
        match child.kind {
            NodeKind::ConstDecl => {
                let t = resolve_type_str(&child.extra_type);
                // A module-level `var` parses to ConstDecl as well, with extra_mutable
                // set (parse_var_decl). Registered as const, every write into a module
                // var array was rejected by W456 as a write into ROM -- the rule for
                // `const`, not for `var` (specs/tri/graph/disjoint_set.t27's backing
                // buffers, 2026-10-02).
                symbols.push(SymbolEntry {
                    name: child.name.clone(),
                    type_info: t,
                    is_mutable: child.extra_mutable,
                    is_const: !child.extra_mutable,
                });
            }
            NodeKind::StructDecl | NodeKind::EnumDecl => {
                symbols.push(SymbolEntry {
                    name: child.name.clone(),
                    type_info: TypeInfo::Custom(child.name.clone()),
                    is_mutable: false,
                    is_const: false,
                });
            }
            NodeKind::FnDecl => {
                let ret = resolve_type_str(&child.extra_return_type);
                let mut params = Vec::new();
                for (pname, ptype) in &child.params {
                    params.push((pname.clone(), resolve_type_str(ptype)));
                }
                fns.push(FnEntry {
                    name: child.name.clone(),
                    return_type: ret,
                    params,
                });
            }
            _ => {}
        }
    }

    {
        let struct_fields: std::collections::HashMap<String, Vec<String>> = ast
            .children
            .iter()
            .filter(|c| c.kind == NodeKind::StructDecl)
            .map(|c| {
                (
                    c.name.clone(),
                    c.children.iter().map(|f| f.extra_type.clone()).collect(),
                )
            })
            .collect();
        for sname in struct_fields.keys() {
            let mut visited = std::collections::HashSet::new();
            fn has_cycle(
                name: &str,
                structs: &std::collections::HashMap<String, Vec<String>>,
                visited: &mut std::collections::HashSet<String>,
            ) -> bool {
                if visited.contains(name) {
                    return true;
                }
                visited.insert(name.to_string());
                if let Some(fs) = structs.get(name) {
                    for ft in fs {
                        let base = ft
                            .trim()
                            .trim_end_matches('*')
                            .trim()
                            .trim_start_matches("[]")
                            .trim();
                        if structs.contains_key(base) && has_cycle(base, structs, visited) {
                            return true;
                        }
                    }
                }
                visited.take(name).unwrap();
                false
            }
            if has_cycle(sname, &struct_fields, &mut visited) {
                result.warnings += 1;
                result.errors.push(format!(
                    "warning: recursive struct '{}' detected — consider using a pointer/optional field",
                    sname
                ));
            }
        }
    }

    for child in &ast.children {
        if child.kind == NodeKind::FnDecl {
            if child.params.len() > 8 {
                result.warnings += 1;
                let line = if child.line > 0 {
                    format!(":{}", child.line)
                } else {
                    String::new()
                };
                result.errors.push(format!(
                    "warning: function '{}' has {} parameters{} — consider refactoring",
                    child.name,
                    child.params.len(),
                    line
                ));
            }
            let mut fn_symbols = symbols.clone();
            for (pname, ptype) in &child.params {
                fn_symbols.push(SymbolEntry {
                    name: pname.clone(),
                    type_info: resolve_type_str(ptype),
                    is_mutable: true,
                    is_const: false,
                });
            }
            // #920 bug 2: thread an accumulating scope so a StmtLocal declared in
            // the body is visible to subsequent sibling statements (it was being
            // discarded, causing later references to resolve to Unknown).
            let declared_ret = if child.extra_return_type.is_empty() {
                TypeInfo::Unknown
            } else {
                resolve_type_str(&child.extra_return_type)
            };
            for body_child in &child.children {
                check_stmt(body_child, &mut fn_symbols, &fns, &mut result, &declared_ret);
            }

            let mut found_return = false;
            for body_child in &child.children {
                if found_return {
                    result.warnings += 1;
                    let line = if body_child.line > 0 {
                        format!(":{}", body_child.line)
                    } else {
                        String::new()
                    };
                    result.errors.push(format!(
                        "warning: unreachable code in function '{}'{}",
                        child.name, line
                    ));
                    break;
                }
                if body_child.kind == NodeKind::ExprReturn {
                    found_return = true;
                }
            }

            let mut reads: std::collections::HashSet<String> = std::collections::HashSet::new();
            fn collect_reads(node: &Node, reads: &mut std::collections::HashSet<String>) {
                if node.kind == NodeKind::ExprIdentifier {
                    reads.insert(node.name.clone());
                }
                // A BARE bracket literal (`[a0, 99]`, no `[N]Type{...}` prefix)
                // never becomes child nodes: the parser captures the whole
                // bracket body as element TEXT in extra_size. Reading only
                // children therefore missed every identifier used that way and
                // reported it as an unused variable -- a false positive on the
                // idiomatic "bind the elements to locals, then rebuild the
                // array" pattern (health_monitoring::update_health_check,
                // key_management::set_key_slot, and others). Scan the text too.
                // This can only ADD reads, so it removes false warnings and can
                // never introduce one.
                if node.kind == NodeKind::ExprArrayLiteral && !node.extra_size.is_empty() {
                    let mut ident = String::new();
                    for ch in node.extra_size.chars() {
                        if ch.is_alphanumeric() || ch == '_' {
                            ident.push(ch);
                        } else {
                            if !ident.is_empty() && !ident.starts_with(|c: char| c.is_ascii_digit()) {
                                reads.insert(std::mem::take(&mut ident));
                            } else {
                                ident.clear();
                            }
                        }
                    }
                    if !ident.is_empty() && !ident.starts_with(|c: char| c.is_ascii_digit()) {
                        reads.insert(ident);
                    }
                }
                for child in &node.children {
                    collect_reads(child, reads);
                }
            }
            for body_child in &child.children {
                collect_reads(body_child, &mut reads);
            }
            for body_child in &child.children {
                if body_child.kind == NodeKind::StmtLocal && !body_child.name.is_empty()
                    && !reads.contains(&body_child.name) && !body_child.extra_mutable {
                        result.warnings += 1;
                        let line = if body_child.line > 0 {
                            format!(":{}", body_child.line)
                        } else {
                            String::new()
                        };
                        result.errors.push(format!(
                            "warning: unused variable '{}' in function '{}'{}",
                            body_child.name, child.name, line
                        ));
                    }
            }

            fn is_tail_call(fn_body: &[Node], fn_name: &str) -> bool {
                let last = match fn_body.last() {
                    Some(s) => s,
                    None => return false,
                };
                if last.kind == NodeKind::ExprReturn && !last.children.is_empty()
                    && last.children[0].kind == NodeKind::ExprCall
                        && last.children[0].name == fn_name
                    {
                        return true;
                    }
                false
            }

            if is_tail_call(&child.children, &child.name) {
                let line = if child.line > 0 {
                    format!(":{}", child.line)
                } else {
                    String::new()
                };
                result.errors.push(format!(
                    "info: tail call detected in '{}'{} — candidate for optimization",
                    child.name, line
                ));
            }
        }
    }

    let mut enum_variants: std::collections::HashMap<String, Vec<String>> =
        std::collections::HashMap::new();
    for child in &ast.children {
        if child.kind == NodeKind::EnumDecl {
            let variants: Vec<String> = child
                .children
                .iter()
                .filter(|c| c.kind == NodeKind::EnumVariant)
                .map(|c| format!("{}::{}", child.name, c.name))
                .collect();
            enum_variants.insert(child.name.clone(), variants);
        }
    }

    let mut used_variants: std::collections::HashSet<String> = std::collections::HashSet::new();
    fn collect_enum_values(node: &Node, used: &mut std::collections::HashSet<String>) {
        if node.kind == NodeKind::ExprEnumValue {
            used.insert(format!("{}::{}", node.name, node.extra_field));
        }
        for child in &node.children {
            collect_enum_values(child, used);
        }
    }
    collect_enum_values(ast, &mut used_variants);

    for (enum_name, variants) in &enum_variants {
        let unused: Vec<&String> = variants
            .iter()
            .filter(|v| !used_variants.contains(*v))
            .collect();
        if !unused.is_empty() && unused.len() < variants.len() {
            for v in &unused {
                result.warnings += 1;
                result.errors.push(format!(
                    "info: unused enum variant '{}' in enum '{}'",
                    v, enum_name
                ));
            }
        }
    }

    // A constant must fit the type it declares.
    //
    // `const EXP_OFFSET: u32 = 1792...173` (185 digits) typechecked clean, and
    // every backend emitted the digits verbatim: Rust as `pub const
    // EXP_OFFSET: u32`, Verilog as `localparam [31:0]`. Only `cc` said anything
    // -- "integer literal is too large to be represented in any integer type" --
    // and it is the fourth backend, so three of the four carried a value 590
    // bits wide in a 32-bit box without a word.
    //
    // Ten constants across five specs. The declared width is the claim; the
    // literal is the value; nothing compared them.
    check_const_widths(ast, &mut result);

    if result.error_count > 0 {
        result.ok = false;
    }
    result
}

/// The number of value bits a t27 integer type holds, or `None` if the type is
/// not a fixed-width integer.
///
/// Signed types report one bit fewer: `i32` holds 2^31 - 1, not 2^32 - 1. A
/// check that used the full width would accept `const X: i32 = 3000000000`,
/// which is the same defect with a smaller number.
pub fn int_value_bits(ty: &str) -> Option<u32> {
    match ty.trim() {
        "u8" => Some(8),
        "u16" => Some(16),
        "u32" => Some(32),
        "u64" => Some(64),
        "usize" => Some(64),
        "i8" => Some(7),
        "i16" => Some(15),
        "i32" => Some(31),
        "i64" => Some(63),
        "isize" => Some(63),
        _ => None,
    }
}

/// Whether a decimal literal fits a type of `bits` value bits.
///
/// The `Err` arm is the load-bearing one, not a fallback. The values that
/// provoked this are 185 digits long, so `parse::<u128>` returns `Err` rather
/// than a wrong number -- too wide to parse and too wide to fit are the same
/// answer here. A first draft carried an explicit `len() > 20` guard above this
/// and a comment explaining why it was needed; deleting the guard changed no
/// test, because it never ran.
pub fn literal_fits(digits: &str, bits: u32) -> bool {
    let d = digits.trim_start_matches('0');
    if d.is_empty() {
        return true;
    }
    match d.parse::<u128>() {
        Ok(v) => v < (1u128 << bits),
        Err(_) => false,
    }
}

pub(crate) fn check_const_widths(node: &Node, result: &mut TypeCheckResult) {
    if node.kind == NodeKind::ConstDecl {
        // The literal is the first child, not `value`: `decl.value` carries only
        // the verbatim text of a tagged union. Reading the wrong field is why the
        // first version of this check fired on nothing and reported clean.
        let lit = node
            .children
            .first()
            .filter(|c| c.kind == NodeKind::ExprLiteral)
            .map(|c| if c.value.is_empty() { c.name.clone() } else { c.value.clone() })
            .unwrap_or_default();
        if let Some(bits) = int_value_bits(&node.extra_type) {
            // The lexer strips digit separators, so the literal arrives without
            // them. A filter here changed no test either -- verified by removing
            // it -- and `const A: u32 = 4_294_967_295` is checked end to end in
            // tests/const_width.rs, where the lexer's behaviour is what the
            // assertion actually rests on.
            let raw: String = lit.clone();
            if !raw.is_empty() && raw.chars().all(|c| c.is_ascii_digit()) && !literal_fits(&raw, bits)
            {
                result.error_count += 1;
                let line = if node.line > 0 {
                    format!(":{}", node.line)
                } else {
                    String::new()
                };
                result.errors.push(format!(
                    "error: constant '{}'{} declares {} but its value has {} digits, \
                     which no {} can hold",
                    node.name, line, node.extra_type, raw.len(), node.extra_type
                ));
            }
        }
    }
    for c in &node.children {
        check_const_widths(c, result);
    }
}

/// `ret` is the enclosing function's declared return type, threaded so the
/// RETURN position can be compared like the other three.
///
/// #920 rejects narrowing F64 -> F32. It applied at an assignment (error) and
/// at a call argument (warning); a declaration was added in #2897 and this is
/// the fourth and last position. `TypeInfo::Unknown` means "no annotation", and
/// nothing is claimed for it.
pub(crate) fn check_stmt(
    node: &Node,
    symbols: &mut Vec<SymbolEntry>,
    fns: &[FnEntry],
    result: &mut TypeCheckResult,
    ret: &TypeInfo,
) {
    match node.kind {
        NodeKind::StmtLocal => {
            let t = if node.extra_type.is_empty() {
                if node.children.is_empty() {
                    TypeInfo::Unknown
                } else {
                    infer_expr(&node.children[0], symbols, fns)
                }
            } else {
                resolve_type_str(&node.extra_type)
            };
            // Check the initializer expression against the scope as it stands
            // BEFORE this local is registered (a local cannot reference itself).
            for child in &node.children {
                check_expr(child, symbols, fns, result);
            }
            // #920 rejects narrowing F64 -> F32 in an ASSIGNMENT and nowhere
            // else. Measured: `x = d` is an error, `p(d)` is a warning, and a
            // DECLARATION with an annotation was not compared at all --
            // `var x: f32 = d;` passed in silence. Three treatments of one
            // rule, two of them silent.
            //
            // Reported at the same severity the argument position uses. Making
            // it an error would be the consistent choice and would also fail
            // specs that pass today; that is the owner's call, and a warning
            // makes the hole countable without moving any ratchet.
            if !node.extra_type.is_empty() && !node.children.is_empty() {
                let declared = resolve_type_str(&node.extra_type);
                let init = infer_expr(&node.children[0], symbols, fns);
                if !types_compatible(&declared, &init)
                    && declared != TypeInfo::Unknown
                    && init != TypeInfo::Unknown
                {
                    result.warnings += 1;
                    let line = if node.line > 0 {
                        format!(":{}", node.line)
                    } else {
                        String::new()
                    };
                    result.errors.push(format!(
                        "warning: '{}' is declared {:?} and initialised from {:?}{}",
                        node.name, declared, init, line
                    ));
                }
            }
            // #920 bug 2: register the local in the CURRENT scope so subsequent
            // sibling statements can resolve it (was previously discarded).
            symbols.push(SymbolEntry {
                name: node.name.clone(),
                type_info: t,
                is_mutable: node.extra_mutable,
                is_const: false,
                });
        }
        NodeKind::ExprReturn => {
            for child in &node.children {
                check_expr(child, symbols, fns, result);
            }
            if !node.children.is_empty() && *ret != TypeInfo::Unknown {
                let got = infer_expr(&node.children[0], symbols, fns);
                if !types_compatible(ret, &got) && got != TypeInfo::Unknown {
                    result.warnings += 1;
                    let line = if node.line > 0 {
                        format!(":{}", node.line)
                    } else {
                        String::new()
                    };
                    result.errors.push(format!(
                        "warning: returns {:?} where {:?} is declared{}",
                        got, ret, line
                    ));
                }
            }
        }
        NodeKind::StmtAssign => {
            if !node.children.is_empty() {
                if let Some(sym) = symbols.iter().find(|s| {
                    node.children[0].kind == NodeKind::ExprIdentifier
                        && s.name == node.children[0].name
                }) {
                    if !sym.is_mutable {
                        let name = &node.children[0].name;
                        let line = if node.line > 0 {
                            format!(":{}", node.line)
                        } else {
                            String::new()
                        };
                        result.warnings += 1;
                        result.errors.push(format!(
                            "warning: cannot assign to immutable '{}'{}",
                            name, line
                        ));
                    }
                }
                // W456: assignments into an element of an immutable array (const
                // ROM) are also illegal, even though the LHS is an ExprIndex rather
                // than a bare ExprIdentifier.
                if node.children[0].kind == NodeKind::ExprIndex
                    && !node.children[0].children.is_empty()
                    && node.children[0].children[0].kind == NodeKind::ExprIdentifier
                {
                    let base_name = &node.children[0].children[0].name;
                    if let Some(sym) = symbols.iter().find(|s| s.name == *base_name) {
                        if !sym.is_mutable {
                            let line = if node.line > 0 {
                                format!(":{}", node.line)
                            } else {
                                String::new()
                            };
                            if sym.is_const {
                                // W456: a module-level const array is ROM.
                                result.error_count += 1;
                                result.errors.push(format!(
                                    "error: cannot assign to immutable array element '{}[...]'{}",
                                    base_name, line
                                ));
                            } else {
                                // A fn-local let-array follows the same
                                // inferred-mutability convention as scalars:
                                // the backends promote it to var/mut, so this
                                // is a style warning, not an error.
                                result.warnings += 1;
                                result.errors.push(format!(
                                    "warning: element assignment promotes '{}' to mutable{}",
                                    base_name, line
                                ));
                            }
                        }
                    }
                }
                let target_type = infer_expr(&node.children[0], symbols, fns);
                if node.children.len() > 1 {
                    let value_type = infer_expr(&node.children[1], symbols, fns);
                    if !types_compatible(&target_type, &value_type)
                        && target_type != TypeInfo::Unknown
                        && value_type != TypeInfo::Unknown
                    {
                        result.error_count += 1;
                        result.errors.push(format!(
                            "type mismatch at line {}: cannot assign {:?} to {:?}",
                            if node.line > 0 {
                                node.line.to_string()
                            } else {
                                "?".to_string()
                            },
                            value_type,
                            target_type
                        ));
                    }
                }
            }
        }
        NodeKind::StmtIf | NodeKind::StmtWhile => {
            // Block-scoped: locals declared inside do not leak to outer siblings.
            let mut inner = symbols.clone();
            for child in &node.children {
                check_stmt(child, &mut inner, fns, result, ret);
            }
        }
        NodeKind::StmtFor => {
            let mut inner = symbols.clone();
            for child in &node.children {
                check_stmt(child, &mut inner, fns, result, ret);
            }
        }
        NodeKind::StmtForRange => {
            let mut inner = symbols.clone();
            for child in &node.children {
                check_stmt(child, &mut inner, fns, result, ret);
            }
        }
        NodeKind::Module => {
            let mut inner = symbols.clone();
            for child in &node.children {
                check_stmt(child, &mut inner, fns, result, ret);
            }
        }
        NodeKind::ExprReturn => {
            if !node.children.is_empty() {
                check_expr(&node.children[0], symbols, fns, result);
            }
        }
        NodeKind::StmtExpr => {
            for child in &node.children {
                check_expr(child, symbols, fns, result);
            }
        }
        _ => {}
    }
}

pub(crate) fn check_expr(node: &Node, symbols: &[SymbolEntry], fns: &[FnEntry], result: &mut TypeCheckResult) {
    match node.kind {
        NodeKind::ExprCall => {
            if let Some(fn_entry) = fns.iter().find(|f| f.name == node.name) {
                let call_args: Vec<&Node> = node
                    .children
                    .iter()
                    .filter(|c| c.kind != NodeKind::Module)
                    .collect();
                if call_args.len() != fn_entry.params.len() {
                    // Arity mismatch is a HARD error: two tri-net specs shipped
                    // mismatched calls for months because this only warned and
                    // nothing reads warnings (tri-net#323). Wrong-arity calls
                    // mangle in every backend.
                    result.error_count += 1;
                    result.ok = false;
                    result.errors.push(format!(
                        "function '{}' expects {} args, got {} at line {}",
                        node.name,
                        fn_entry.params.len(),
                        call_args.len(),
                        if node.line > 0 {
                            node.line.to_string()
                        } else {
                            "?".to_string()
                        }
                    ));
                } else {
                    for (i, arg) in call_args.iter().enumerate() {
                        let arg_type = infer_expr(arg, symbols, fns);
                        let param_type = &fn_entry.params[i].1;
                        if !types_compatible(param_type, &arg_type)
                            && *param_type != TypeInfo::Unknown
                            && arg_type != TypeInfo::Unknown
                        {
                            result.warnings += 1;
                            result.errors.push(format!(
                                "arg {} of '{}': expected {:?}, got {:?}",
                                i, node.name, param_type, arg_type
                            ));
                        }
                    }
                }
            }
            for child in &node.children {
                check_expr(child, symbols, fns, result);
            }
        }
        NodeKind::ExprBinary => {
            for child in &node.children {
                check_expr(child, symbols, fns, result);
            }
        }
        NodeKind::ExprUnary => {
            for child in &node.children {
                check_expr(child, symbols, fns, result);
            }
        }
        NodeKind::ExprFieldAccess | NodeKind::ExprIndex => {
            for child in &node.children {
                check_expr(child, symbols, fns, result);
            }
        }
        NodeKind::ExprStructLit => {
            if let Some(_sym) = symbols.iter().find(|s| {
                if let TypeInfo::Custom(ref name) = s.type_info {
                    name == &node.name
                } else {
                    false
                }
            }) {
                // We found the struct type — field validation happens at gen time
            }
            for child in &node.children {
                check_expr(child, symbols, fns, result);
            }
        }
        _ => {}
    }
}

pub(crate) fn infer_expr(node: &Node, symbols: &[SymbolEntry], fns: &[FnEntry]) -> TypeInfo {
    match node.kind {
        NodeKind::ExprLiteral => {
            if node.value == "true" || node.value == "false" {
                return TypeInfo::Bool;
            }
            // The parser marks a string literal with `extra_kind: "string"`.
            // This tested the VALUE for a leading quote instead, and the lexeme
            // does not always carry one -- so `var period_str : &str = "83.333";`
            // fell through to the float branch below and the declaration was
            // typed F64. Measured across the corpus: two such strings, both in
            // specs/pins/emitter_xdc.t27, and neither was reported by anything
            // because the declaration position was not compared at all.
            if node.extra_kind == "string" || node.value.starts_with('"') {
                return TypeInfo::Str;
            }
            if node.value.parse::<i64>().is_ok() {
                // A bare NON-NEGATIVE integer literal is context-polymorphic:
                // t27 specs are u32-dominant, and pinning literals to I32 made
                // every `let x = 0; ... x = u32_expr;` a false type error
                // (27 tri-net specs failed typecheck on exactly this). Only an
                // explicitly negative literal commits to a signed type.
                if node.value.trim_start().starts_with('-') {
                    return TypeInfo::I32;
                }
                return TypeInfo::Unknown;
            }
            // An integer literal ABOVE i64::MAX still an integer. Without this
            // it fails the i64 parse above, reaches the float branch below and
            // becomes F64 -- so `var cleared : u64 = z & 18446744073709551552;`
            // reads as a float initialising an integer. Eight sites across five
            // ternary specs, all of them bit masks: 2^64 - 64 and 2^64 - 16.
            //
            // Unknown, not U64, to match the branch above: a non-negative
            // integer literal is context-polymorphic here, and pinning it would
            // reintroduce the false errors that comment describes.
            if node.value.parse::<u64>().is_ok() || node.value.parse::<u128>().is_ok() {
                return TypeInfo::Unknown;
            }
            // A float literal is CONTEXT-POLYMORPHIC, exactly as the
            // non-negative integer literal above already is. Pinning it to F64
            // made `var x: f32 = 1.0;` a narrowing and `return 1.0` from an f32
            // function a warning -- 255 of them across 31 specs, all noise.
            //
            // #920's rule survives where it was aimed: a COMPUTED F64 assigned
            // to an F32 is still an error, because a binary expression is not a
            // literal. What stops being an error is `x = 2.0`, where the value
            // is known exactly and the narrowing is not a narrowing.
            if node.value.parse::<f64>().is_ok() {
                return TypeInfo::Unknown;
            }
            TypeInfo::Unknown
        }
        NodeKind::ExprIdentifier => symbols
            .iter()
            .rev()
            .find(|s| s.name == node.name)
            .map(|s| s.type_info.clone())
            .unwrap_or(TypeInfo::Unknown),
        NodeKind::ExprCall => fns
            .iter()
            .rev()
            .find(|f| f.name == node.name)
            .map(|f| f.return_type.clone())
            .unwrap_or(TypeInfo::Unknown),
        NodeKind::ExprBinary => {
            if node.children.len() >= 2 {
                let lt = infer_expr(&node.children[0], symbols, fns);
                let rt = infer_expr(&node.children[1], symbols, fns);
                if node.extra_op == "=="
                    || node.extra_op == "!="
                    || node.extra_op == "<"
                    || node.extra_op == ">"
                    || node.extra_op == "<="
                    || node.extra_op == ">="
                    || node.extra_op == "and"
                    || node.extra_op == "or"
                {
                    return TypeInfo::Bool;
                }
                if node.extra_op == "+" && (lt == TypeInfo::Str || rt == TypeInfo::Str) {
                    return TypeInfo::Str;
                }
                // A SHIFT is not a symmetric operation: its result has the type
                // of the value being shifted, and the shift AMOUNT is just a
                // count. `promote_types` treated it like `+` and let the count's
                // type win, so `y >> shift` with `y: i16, shift: u32` was U32.
                //
                // Eight of the eleven remaining narrowing warnings were that --
                // `return x - (y >> shift);` in cordic_fixed and cordic_top --
                // and every one of them read as a defect in the spec when the
                // defect was here. C, Rust and Zig all take the left type.
                if node.extra_op == "<<" || node.extra_op == ">>" {
                    return lt;
                }
                promote_types(&lt, &rt)
            } else {
                TypeInfo::Unknown
            }
        }
        NodeKind::ExprUnary => {
            if !node.children.is_empty() {
                infer_expr(&node.children[0], symbols, fns)
            } else {
                TypeInfo::Unknown
            }
        }
        _ => TypeInfo::Unknown,
    }
}

pub(crate) fn promote_types(a: &TypeInfo, b: &TypeInfo) -> TypeInfo {
    if a == b {
        return a.clone();
    }
    // The KNOWN operand determines the type: `100 - value` where value: u32
    // is a u32 expression, not an unknown one.
    if *a == TypeInfo::Unknown {
        return b.clone();
    }
    if *b == TypeInfo::Unknown {
        return a.clone();
    }
    let a_rank = type_rank(a);
    let b_rank = type_rank(b);
    if a_rank >= b_rank {
        a.clone()
    } else {
        b.clone()
    }
}

pub(crate) fn type_rank(t: &TypeInfo) -> u8 {
    match t {
        TypeInfo::Bool => 0,
        TypeInfo::I8 | TypeInfo::U8 => 1,
        TypeInfo::I16 | TypeInfo::U16 => 2,
        TypeInfo::I32 | TypeInfo::U32 => 3,
        TypeInfo::I64 | TypeInfo::U64 => 4,
        TypeInfo::F32 => 5,
        TypeInfo::GF16 => 5,
        TypeInfo::F64 => 6,
        _ => 0,
    }
}

pub(crate) fn types_compatible(target: &TypeInfo, value: &TypeInfo) -> bool {
    if *target == TypeInfo::Unknown || *value == TypeInfo::Unknown {
        return true;
    }
    if target == value {
        return true;
    }
    // Reject narrowing f64 -> f32 (precision loss). Widening f32 -> f64 is still
    // permitted by the rank check below. Fixes #920 (typechecker unsoundness, bug 1).
    if *target == TypeInfo::GF16 && (*value == TypeInfo::F32 || *value == TypeInfo::F64) {
        return true;
    }
    // Reject implicit cross-sign integer assignment of equal rank (e.g. i32 <-> u32):
    // 0xFFFFFFFF would silently become -1. Fixes #920 (typechecker unsoundness, bug 3).
    if is_integer_type(target) && is_integer_type(value)
        && type_rank(target) == type_rank(value)
        && is_signed_int(target) != is_signed_int(value)
    {
        return false;
    }
    type_rank(target) >= type_rank(value)
}

pub(crate) fn is_integer_type(t: &TypeInfo) -> bool {
    matches!(
        t,
        TypeInfo::I8 | TypeInfo::I16 | TypeInfo::I32 | TypeInfo::I64
            | TypeInfo::U8 | TypeInfo::U16 | TypeInfo::U32 | TypeInfo::U64
    )
}

pub(crate) fn is_signed_int(t: &TypeInfo) -> bool {
    matches!(t, TypeInfo::I8 | TypeInfo::I16 | TypeInfo::I32 | TypeInfo::I64)
}

pub(crate) fn resolve_type_str(s: &str) -> TypeInfo {
    let t = s.trim().trim_end_matches('?');
    let is_opt = s.trim().ends_with('?');
    let base = match t {
        "void" => TypeInfo::Void,
        "bool" => TypeInfo::Bool,
        "i8" => TypeInfo::I8,
        "i16" => TypeInfo::I16,
        "i32" => TypeInfo::I32,
        "i64" => TypeInfo::I64,
        "u8" => TypeInfo::U8,
        "u16" => TypeInfo::U16,
        "u32" => TypeInfo::U32,
        "u64" => TypeInfo::U64,
        "f32" => TypeInfo::F32,
        "f64" => TypeInfo::F64,
        "GF16" | "gf16" => TypeInfo::GF16,
        "str" => TypeInfo::Str,
        "" => TypeInfo::Unknown,
        other => TypeInfo::Custom(other.to_string()),
    };
    if is_opt {
        TypeInfo::Optional(Box::new(base))
    } else {
        base
    }
}
