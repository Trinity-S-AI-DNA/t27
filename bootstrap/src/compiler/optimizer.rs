use super::*;

// ============================================================================
// AST Optimizer
// ============================================================================

pub struct OptConfig {
    pub enable_folding: bool,
    pub enable_dce: bool,
    pub opt_level: u32,
}

impl Default for OptConfig {
    fn default() -> Self {
        OptConfig {
            enable_folding: true,
            enable_dce: true,
            opt_level: 1,
        }
    }
}

pub struct OptStats {
    pub folds: u32,
    pub dead_removed: u32,
    pub copies_propagated: u32,
    pub strengths_reduced: u32,
    pub cse_eliminated: u32,
    pub dead_stores: u32,
    pub loops_unrolled: u32,
    pub passes: u32,
}

pub fn optimize(ast: &mut Node, config: &OptConfig) -> OptStats {
    let mut stats = OptStats {
        folds: 0,
        dead_removed: 0,
        copies_propagated: 0,
        strengths_reduced: 0,
        cse_eliminated: 0,
        dead_stores: 0,
        loops_unrolled: 0,
        passes: 0,
    };
    if config.opt_level == 0 {
        return stats;
    }
    for _ in 0..config.opt_level {
        optimize_module(ast, config, &mut stats);
        stats.passes += 1;
    }
    stats
}

/// t27#2363: names of MODULE-level state (`var`/`const` declarations and
/// module-level `StmtLocal` regs). A function body that writes one of these is
/// writing state that OUTLIVES the call and is observable outside it -- in the
/// Verilog backend such a `var` is emitted as an `output reg` port. The
/// dead-store analysis is per-function-body, so without this set it sees the
/// write as having no reader and deletes it.
pub(crate) fn collect_module_state_names(node: &Node) -> std::collections::HashSet<String> {
    let mut out = std::collections::HashSet::new();
    for decl in &node.children {
        if matches!(decl.kind, NodeKind::ConstDecl | NodeKind::StmtLocal) && !decl.name.is_empty() {
            out.insert(decl.name.clone());
        }
    }
    out
}

pub(crate) fn optimize_module(node: &mut Node, config: &OptConfig, stats: &mut OptStats) {
    let module_state = collect_module_state_names(node);
    let mut i = 0;
    while i < node.children.len() {
        if node.children[i].kind == NodeKind::FnDecl {
            optimize_fn_body(&mut node.children[i], config, stats, &module_state);
        }
        i += 1;
    }
}

pub(crate) fn optimize_fn_body(
    fn_node: &mut Node,
    config: &OptConfig,
    stats: &mut OptStats,
    module_state: &std::collections::HashSet<String>,
) {
    for child in &mut fn_node.children {
        if child.kind == NodeKind::Module && child.name == "body" {
            optimize_stmts(&mut child.children, config, stats, module_state);
        }
    }
    optimize_stmts(&mut fn_node.children, config, stats, module_state);
}

pub(crate) fn optimize_stmts(
    stmts: &mut Vec<Node>,
    config: &OptConfig,
    stats: &mut OptStats,
    module_state: &std::collections::HashSet<String>,
) {
    if config.enable_dce {
        // W74 (#950): only remove an uninitialized StmtLocal if no later
        // statement assigns to it AND no later statement reads it. Without
        // this check the optimizer silently drops `var x: i32;` even when a
        // subsequent `x = 5; print(x);` needs the declaration.
        let referenced = collect_local_references(stmts);
        let before = stmts.len();
        stmts.retain(|s| !is_dead_local(s, &referenced));
        stats.dead_removed += (before - stmts.len()) as u32;
    }
    if config.enable_folding {
        const_propagate(stmts, stats);
        for stmt in stmts.iter_mut() {
            fold_stmt(stmt, stats);
        }
    }
    copy_propagate(stmts, stats);
    strength_reduce(stmts, stats);
    common_subexpr_elim(stmts, stats);
    dead_store_elim(stmts, stats, module_state);
    loop_unroll(stmts, stats);
}

pub(crate) fn is_dead_local(node: &Node, referenced: &std::collections::HashSet<String>) -> bool {
    if node.kind == NodeKind::StmtLocal
        && node.children.is_empty()
        && !node.extra_type.is_empty()
        && !referenced.contains(&node.name)
    {
        return true;
    }
    false
}

// W74 (#950): collect every identifier name that is either assigned-to or
// read by any statement in this block. Used by is_dead_local to keep
// uninitialized declarations whose name is needed later.
pub(crate) fn collect_local_references(stmts: &[Node]) -> std::collections::HashSet<String> {
    let mut refs: std::collections::HashSet<String> = std::collections::HashSet::new();
    for stmt in stmts {
        collect_refs_in(stmt, &mut refs);
    }
    refs
}

pub(crate) fn collect_refs_in(node: &Node, refs: &mut std::collections::HashSet<String>) {
    // Do not treat a StmtLocal's own declared name as a reference to itself;
    // walk only its initializer expression (if any).
    if node.kind == NodeKind::StmtLocal {
        for child in &node.children {
            collect_refs_in(child, refs);
        }
        return;
    }
    if node.kind == NodeKind::StmtAssign && !node.children.is_empty() {
        // LHS counts as a reference: if a later statement assigns to x, the
        // declaration of x must survive.
        if node.children[0].kind == NodeKind::ExprIdentifier {
            refs.insert(node.children[0].name.clone());
        }
        // RHS and any LHS sub-expressions are walked normally.
        for child in &node.children {
            collect_refs_in(child, refs);
        }
        return;
    }
    if node.kind == NodeKind::ExprIdentifier {
        refs.insert(node.name.clone());
    }
    for child in &node.children {
        collect_refs_in(child, refs);
    }
}

pub(crate) fn fold_stmt(node: &mut Node, stats: &mut OptStats) {
    if node.kind == NodeKind::StmtLocal && !node.children.is_empty() {
        fold_expr(&mut node.children[0], stats);
    }
    if node.kind == NodeKind::StmtAssign && node.children.len() >= 2 {
        fold_expr(&mut node.children[1], stats);
    }
    if node.kind == NodeKind::ExprReturn && !node.children.is_empty() {
        fold_expr(&mut node.children[0], stats);
    }
    if node.kind == NodeKind::StmtExpr && !node.children.is_empty() {
        fold_expr(&mut node.children[0], stats);
    }
    if node.kind == NodeKind::StmtIf {
        if !node.children.is_empty() {
            fold_expr(&mut node.children[0], stats);
        }
        for child in &mut node.children {
            if child.kind == NodeKind::Module {
                for stmt in &mut child.children {
                    fold_stmt(stmt, stats);
                }
            }
        }
    }
    if node.kind == NodeKind::StmtWhile {
        if !node.children.is_empty() {
            fold_expr(&mut node.children[0], stats);
        }
        if node.children.len() > 1 {
            for stmt in &mut node.children[1].children {
                fold_stmt(stmt, stats);
            }
        }
    }
    if node.kind == NodeKind::StmtFor {
        let body_idx = node.children.len().saturating_sub(1);
        if body_idx > 0 {
            fold_expr(&mut node.children[0], stats);
        }
        if !node.children.is_empty() {
            for stmt in &mut node.children[body_idx].children {
                fold_stmt(stmt, stats);
            }
        }
    }
}

pub(crate) fn fold_expr(node: &mut Node, stats: &mut OptStats) {
    if node.kind == NodeKind::ExprBinary && node.children.len() >= 2 {
        fold_expr(&mut node.children[0], stats);
        fold_expr(&mut node.children[1], stats);
        if is_literal(&node.children[0]) && is_literal(&node.children[1]) {
            if let Some(val) = eval_binary(
                &node.children[0].value,
                &node.extra_op,
                &node.children[1].value,
            ) {
                node.kind = NodeKind::ExprLiteral;
                node.value = val;
                node.children.clear();
                stats.folds += 1;
            }
        }
    }
    if node.kind == NodeKind::ExprUnary && !node.children.is_empty() {
        fold_expr(&mut node.children[0], stats);
        if is_literal(&node.children[0]) {
            if let Some(val) = eval_unary(&node.extra_op, &node.children[0].value) {
                node.kind = NodeKind::ExprLiteral;
                node.value = val;
                node.children.clear();
                stats.folds += 1;
            }
        }
    }
}

pub(crate) fn is_literal(node: &Node) -> bool {
    if node.kind != NodeKind::ExprLiteral {
        return false;
    }
    let v = node.value.trim();
    if v.starts_with("0x") || v.starts_with("0X") {
        i64::from_str_radix(&v[2..], 16).is_ok()
    } else {
        v.parse::<i64>().is_ok()
    }
}

pub(crate) fn parse_int_value(s: &str) -> Option<i64> {
    let v = s.trim();
    if v.starts_with("0x") || v.starts_with("0X") {
        i64::from_str_radix(&v[2..], 16).ok()
    } else {
        v.parse().ok()
    }
}

/// Collect all local names that are reassigned anywhere in a statement list.
/// This includes:
/// - Simple assignments: `x = expr` → x is mutable
/// - Index assignments: `arr[i] = expr` → arr is mutable (Rust requires `let mut`)
/// - Field assignments: `s.f = expr` → s is mutable
/// Recurses into if/while/for bodies.
/// Collect names of functions declared with a `bool` return type, at any depth.
/// Which `[]T` parameter of each function is written through, to a fixpoint.
///
/// A direct `buf[i] = x` is the base case. The inductive case is what a
/// per-function scan cannot see: `char_to_trits` never assigns into its own
/// `trits`, it hands it to `byte_to_trits`, which does. Marking only the direct
/// writers gives the caller a `Vec<i32>` and the callee a `&mut [i32]`, and the
/// call between them is E0308. Iterating to a fixpoint marks the whole chain.
///
/// The argument must be a bare identifier naming a slice parameter of the
/// caller. Anything else -- a literal, an index, a call -- is not a parameter
/// being threaded through and is left alone rather than guessed at.
/// Every struct field name this file declares, at any depth.
///
/// `bool_fields` is filled DURING emission, from inside `gen_struct`, so it is
/// only complete once the structs have been written. A guard consulted from an
/// expression must not depend on emission order, so this is a pre-pass like its
/// neighbours.
pub(crate) fn collect_field_names(node: &Node, out: &mut std::collections::HashSet<String>) {
    if node.kind == NodeKind::StructDecl {
        for f in &node.children {
            if f.kind == NodeKind::ExprIdentifier && !f.name.is_empty() {
                out.insert(f.name.clone());
            }
        }
    }
    for c in &node.children {
        collect_field_names(c, out);
    }
}

/// Each function's parameter names, in order. A call site knows argument
/// POSITIONS; `written_slice_params` is keyed by parameter NAME, and this is
/// the map between them.
pub(crate) fn collect_param_names(
    node: &Node,
    out: &mut std::collections::HashMap<String, Vec<String>>,
) {
    if node.kind == NodeKind::FnDecl {
        out.insert(
            node.name.clone(),
            node.params.iter().map(|(n, _)| n.clone()).collect(),
        );
    }
    for c in &node.children {
        collect_param_names(c, out);
    }
}

pub(crate) fn collect_written_slice_params(
    ast: &Node,
) -> std::collections::HashMap<String, std::collections::HashSet<String>> {
    fn fns<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
        if n.kind == NodeKind::FnDecl {
            out.push(n);
        }
        for c in &n.children {
            fns(c, out);
        }
    }
    fn calls<'a>(n: &'a Node, out: &mut Vec<&'a Node>) {
        if n.kind == NodeKind::ExprCall {
            out.push(n);
        }
        for c in &n.children {
            calls(c, out);
        }
    }
    let is_slice = |t: &str| t.trim_start().starts_with("[]");

    let mut all: Vec<&Node> = Vec::new();
    fns(ast, &mut all);

    let mut written: std::collections::HashMap<String, std::collections::HashSet<String>> =
        std::collections::HashMap::new();
    for f in &all {
        let slice_params: std::collections::HashSet<String> = f
            .params
            .iter()
            .filter(|(_, t)| is_slice(t))
            .map(|(n, _)| n.clone())
            .collect();
        let mut direct = std::collections::HashSet::new();
        collect_mutable_names(&f.children, &mut direct);
        written.insert(
            f.name.clone(),
            direct.intersection(&slice_params).cloned().collect(),
        );
    }

    // A chain is at most as long as the number of functions, so the loop
    // terminates; the counter is a backstop against a cycle in a malformed AST
    // rather than an expected exit.
    for _ in 0..=all.len() {
        let mut changed = false;
        for f in &all {
            let slice_params: std::collections::HashSet<String> = f
                .params
                .iter()
                .filter(|(_, t)| is_slice(t))
                .map(|(n, _)| n.clone())
                .collect();
            if slice_params.is_empty() {
                continue;
            }
            let mut sites: Vec<&Node> = Vec::new();
            calls(f, &mut sites);
            let mut add: Vec<String> = Vec::new();
            for site in &sites {
                let Some(callee) = all.iter().find(|g| g.name == site.name) else {
                    continue;
                };
                let Some(callee_written) = written.get(&callee.name) else {
                    continue;
                };
                for (i, arg) in site.children.iter().enumerate() {
                    if arg.kind != NodeKind::ExprIdentifier {
                        continue;
                    }
                    let Some((pname, _)) = callee.params.get(i) else {
                        continue;
                    };
                    if callee_written.contains(pname) && slice_params.contains(&arg.name) {
                        add.push(arg.name.clone());
                    }
                }
            }
            if let Some(set) = written.get_mut(&f.name) {
                for a in add {
                    if set.insert(a) {
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }
    written
}

/// Every `struct` declared anywhere in the tree, with its field types, and the
/// name of every `enum`.
///
/// Feeds the `Copy` fixpoint below. A single pass is not enough on its own:
/// declarations may appear in any order, and a struct's qualification depends
/// on structs that may be declared after it.
pub(crate) fn collect_type_decls(
    node: &Node,
    structs: &mut std::collections::HashMap<String, Vec<String>>,
    enums: &mut std::collections::HashSet<String>,
) {
    match node.kind {
        NodeKind::StructDecl => {
            let fields: Vec<String> = node
                .children
                .iter()
                .filter(|c| c.kind == NodeKind::ExprIdentifier && !c.name.is_empty())
                .map(|c| RustCodegen::t27_type_to_rust(&c.extra_type))
                .collect();
            structs.insert(node.name.clone(), fields);
        }
        NodeKind::EnumDecl => {
            enums.insert(node.name.clone());
        }
        _ => {}
    }
    for child in &node.children {
        collect_type_decls(child, structs, enums);
    }
}

/// The declared types that can derive `Copy`, as a least fixed point.
///
/// The derive used to ask `is_copy_rust_type` alone, which knows the scalars
/// and `[T; N]` but nothing about declared types -- so a field whose type was
/// another struct disqualified its owner even when that struct had itself been
/// emitted `Copy`. The consequence is not cosmetic: a non-`Copy` struct passed
/// by value is MOVED, so a caller reading the same value twice does not
/// compile.
///
///     struct Inner { a : i32 }        // all scalars   -> Copy
///     struct Outer { i : Inner }      // a struct field -> was NOT Copy
///     fn probe(o: Outer) -> (i32, i32) { (first(o), second(o)) }
///         error[E0382]: use of moved value: `o`
///
/// Every `enum` is emitted `#[derive(Debug, Clone, Copy, PartialEq, Eq)]`
/// unconditionally, so an enum-typed field qualifies its owner too; that was
/// the second half of the same blind spot.
///
/// A struct with no fields is NOT admitted: the emitter's existing rule is
/// `all_fields_copy` over a non-empty list, and widening it here would change
/// a case this fixpoint was not measured against.
pub(crate) fn copy_qualified_types(
    structs: &std::collections::HashMap<String, Vec<String>>,
    enums: &std::collections::HashSet<String>,
) -> std::collections::HashSet<String> {
    fn is_copy(t: &str, ok: &std::collections::HashSet<String>) -> bool {
        let t = t.trim();
        if RustCodegen::is_copy_rust_type(t) {
            return true;
        }
        // `[T; N]` is Copy exactly when T is -- including when T is a declared
        // type, which is the case `is_copy_rust_type` cannot answer.
        if let Some(inner) = t.strip_prefix('[').and_then(|r| r.strip_suffix(']')) {
            if let Some((elem, _len)) = inner.rsplit_once(';') {
                return is_copy(elem, ok);
            }
        }
        ok.contains(t)
    }
    let mut ok: std::collections::HashSet<String> = enums.clone();
    loop {
        let mut grew = false;
        for (name, fields) in structs {
            if ok.contains(name) || fields.is_empty() {
                continue;
            }
            if fields.iter().all(|f| is_copy(f, &ok)) {
                ok.insert(name.clone());
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    ok
}

pub(crate) fn collect_bool_fns(node: &Node, out: &mut std::collections::HashSet<String>) {
    if node.kind == NodeKind::FnDecl && node.extra_return_type.trim() == "bool" {
        out.insert(node.name.clone());
    }
    for child in &node.children {
        collect_bool_fns(child, out);
    }
}

/// Collect the name of EVERY function declared anywhere in the tree.
///
/// Deliberately not keyed on the return type. `collect_fn_ret_types` skips a
/// declaration whose `extra_return_type` is empty, and 3 of the 30 corpus
/// declarations that shadow a math builtin use the Zig-style return syntax
/// (`pub fn min(a: usize, b: usize) usize`) rather than `->`. A guard built on
/// that map would therefore be narrower than its subject exactly where it is
/// needed, so this walks `FnDecl` unconditionally.
pub(crate) fn collect_declared_fns(node: &Node, out: &mut std::collections::HashSet<String>) {
    if node.kind == NodeKind::FnDecl {
        out.insert(node.name.clone());
    }
    for child in &node.children {
        collect_declared_fns(child, out);
    }
}

/// Collect names of locals declared with an explicit `bool` type.
/// Is this expression bool-valued from its SHAPE alone?
///
/// The syntactic half of `expr_is_bool`, split out because `collect_bool_locals`
/// runs before `bool_vars` and `bool_fns` exist, so the half that consults them
/// cannot be asked yet. A local whose initialiser is a comparison is bool no
/// matter what those sets end up holding.
pub(crate) fn expr_is_bool_syntactically(n: &Node) -> bool {
    match n.kind {
        NodeKind::ExprBinary => matches!(
            n.extra_op.as_str(),
            "==" | "!=" | "<" | "<=" | ">" | ">=" | "and" | "or" | "&&" | "||"
        ),
        NodeKind::ExprUnary => n.extra_op == "!" || n.extra_op == "not",
        NodeKind::ExprLiteral => n.value == "true" || n.value == "false",
        _ => false,
    }
}

pub(crate) fn collect_bool_locals(nodes: &[Node], out: &mut std::collections::HashSet<String>) {
    for n in nodes {
        if n.kind == NodeKind::StmtLocal {
            // An ANNOTATED bool, which is all this used to admit...
            let annotated = n.extra_type.trim() == "bool";
            // ...and a local with no annotation at all whose initialiser is a
            // comparison. Without this, `const ok = (x > 1);` was not a bool to
            // the emitter and `if ok` came out as `if (ok) != 0`, while the
            // annotated form one line above came out correctly. Only the
            // annotation differed.
            //
            // Requires the type to be EMPTY, not merely non-bool: a local
            // annotated `u32` and initialised from a comparison is a spec defect
            // and must keep failing visibly rather than being silently reclassified.
            let inferred = n.extra_type.trim().is_empty()
                && n.children.first().is_some_and(expr_is_bool_syntactically);
            if annotated || inferred {
                out.insert(n.name.clone());
            }
        }
        collect_bool_locals(&n.children, out);
    }
}

/// Collect the declared return type of every function, at any depth, keyed by
/// name. Used by the Rust backend to widen/narrow a returned call to the
/// return type of the function doing the returning.
pub(crate) fn collect_fn_ret_types(node: &Node, out: &mut std::collections::HashMap<String, String>) {
    if node.kind == NodeKind::FnDecl && !node.extra_return_type.trim().is_empty() {
        out.insert(
            node.name.clone(),
            RustCodegen::t27_type_to_rust(&node.extra_return_type),
        );
    }
    for child in &node.children {
        collect_fn_ret_types(child, out);
    }
}

/// Collect the Rust type of every explicitly typed constant, at any depth.
/// Constants are module-scoped, so this runs once per module.
/// Every type-parameter name declared by a struct anywhere in the tree.
///
/// Declarations sit at file level or inside a module node, so the scan is
/// recursive, exactly like its neighbours above.
/// A spec field may be named `type`, `ref` or `match`; those are Rust keywords and
/// the emitter wrote them bare, so the struct did not parse. Rust's raw-identifier
/// syntax `r#type` is the exact spelling for this and needs no judgement.
///
/// `crate`, `self`, `Self` and `super` are deliberately NOT escaped: `r#` is invalid
/// for them, so escaping would replace one parse error with another. They do not
/// occur as field names in this corpus; if one appears, it stays bare and fails
/// visibly rather than failing in a way that looks like this fix worked.
pub(crate) fn rust_ident(name: &str) -> String {
    const KEYWORDS: &[&str] = &[
        "as", "async", "await", "box", "break", "const", "continue", "dyn", "else",
        "enum", "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop",
        "match", "mod", "move", "mut", "pub", "ref", "return", "static", "struct",
        "trait", "true", "type", "union", "unsafe", "use", "where", "while", "yield",
    ];
    if KEYWORDS.contains(&name) {
        format!("r#{}", name)
    } else {
        name.to_string()
    }
}

/// The lowering for a bracketed type whose brackets do not hold a size.
pub(crate) fn return_unsized(elem: String) -> String {
    format!("Vec<{}>", elem)
}

/// Does `hay` use `name` as a whole identifier?
///
/// Substring matching is wrong here and cheaply so: `T` occurs inside `Trit`,
/// `TritCell` and `Vec<Trit>`, and adding `<T>` to every function mentioning any
/// of those would break signatures that were already correct.
pub(crate) fn mentions_type(hay: &str, name: &str) -> bool {
    let bytes = hay.as_bytes();
    let mut from = 0usize;
    while let Some(rel) = hay[from..].find(name) {
        let at = from + rel;
        let before_ok = at == 0 || !is_ident_byte(bytes[at - 1]);
        let end = at + name.len();
        let after_ok = end >= bytes.len() || !is_ident_byte(bytes[end]);
        if before_ok && after_ok {
            return true;
        }
        from = at + 1;
    }
    false
}

pub(crate) fn is_ident_byte(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b == b'_'
}

/// Structs declared with type parameters, in source order, each once.
///
/// The parser records `pub const Map(K, V) = struct { ... }` as a StructDecl
/// whose `params` are the type parameters, and `collect_type_params` feeds
/// them to the unknown-type check so that `K` and `V` are not reported as
/// undeclared. That tolerance is correct and it silences the only reader that
/// might have noticed the rest.
///
/// Because the backends do NOT agree about what happens next, and the split
/// was measured rather than assumed:
///
///   gen-rust   `pub struct Box<T>` and `pub fn get<T>(b: Box<T>)`. Compiles.
///   gen-c      `struct Box { ... }` -- the parameter DROPPED from the
///              declaration -- and `int32_t get(Box(T) b)` at the use site:
///              "unknown type name 'T'".
///   gen-zig    `pub const Box = struct` and `fn get(b: Box(T))`:
///              "use of undeclared identifier 'T'".
///   gen-verilog  per-field regs, marked UNSUPPORTED_ICARUS.
///
/// So this is not "no backend lowers generics". One does. Two drop the
/// parameter in one place and keep it in another, which is the inconsistency
/// worth reporting.
pub(crate) fn generic_struct_decls(node: &Node, out: &mut Vec<(String, Vec<String>)>) {
    if node.kind == NodeKind::StructDecl && !node.name.is_empty() {
        let ps: Vec<String> = node
            .params
            .iter()
            .map(|(n, _)| n.trim().to_string())
            .filter(|n| !n.is_empty())
            .collect();
        if !ps.is_empty() {
            out.push((node.name.clone(), ps));
        }
    }
    for child in &node.children {
        generic_struct_decls(child, out);
    }
}

pub(crate) fn collect_type_params(node: &Node, out: &mut std::collections::HashSet<String>) {
    if node.kind == NodeKind::StructDecl {
        for (name, _) in &node.params {
            let n = name.trim();
            if !n.is_empty() {
                out.insert(n.to_string());
            }
        }
    }
    for child in &node.children {
        collect_type_params(child, out);
    }
}

/// Every module-level `var x : bool`, which the parser delivers as a ConstDecl.
///
/// Recursive, like its neighbours: declarations sit at file level or inside a
/// module node.
pub(crate) fn collect_bool_module_vars(node: &Node, out: &mut std::collections::HashSet<String>) {
    if node.kind == NodeKind::ConstDecl && node.extra_type.trim() == "bool" {
        out.insert(node.name.clone());
    }
    for child in &node.children {
        collect_bool_module_vars(child, out);
    }
}

pub(crate) fn collect_const_types(node: &Node, out: &mut std::collections::HashMap<String, String>) {
    if node.kind == NodeKind::ConstDecl
        && !node.name.is_empty()
        && !node.extra_type.trim().is_empty()
    {
        out.insert(
            node.name.clone(),
            RustCodegen::t27_type_to_rust(&node.extra_type),
        );
    }
    for child in &node.children {
        collect_const_types(child, out);
    }
}

/// Collect the Rust type of every explicitly typed local in a function body.
pub(crate) fn collect_typed_locals(nodes: &[Node], out: &mut std::collections::HashMap<String, String>) {
    for n in nodes {
        if n.kind == NodeKind::StmtLocal && !n.name.is_empty() && !n.extra_type.trim().is_empty() {
            out.insert(n.name.clone(), RustCodegen::t27_type_to_rust(&n.extra_type));
        }
        collect_typed_locals(&n.children, out);
    }
}

// Recursive count of plain-identifier assignment targets, used by the Zig
// test-block emitter to decide const vs var for the first binding of a name.
// Recursive occurrence count of a value identifier (ExprIdentifier nodes plus
// array-literal element text). A tuple-destructure element whose count is 1
// appears only as its own binding -- i.e. it is never read afterwards.
pub(crate) fn count_ident_refs(nodes: &[Node], name: &str) -> u32 {
    let mut c = 0u32;
    for n in nodes {
        if n.kind == NodeKind::ExprIdentifier && n.name == name {
            c += 1;
        }
        if n.kind == NodeKind::ExprArrayLiteral && n.extra_size.contains(name) {
            c += 1;
        }
        c += count_ident_refs(&n.children, name);
    }
    c
}

pub(crate) fn count_ident_assigns(nodes: &[Node], counts: &mut std::collections::HashMap<String, u32>) {
    for n in nodes {
        if n.kind == NodeKind::StmtAssign
            && !n.children.is_empty()
            && n.children[0].kind == NodeKind::ExprIdentifier
            && !n.children[0].name.is_empty()
        {
            *counts.entry(n.children[0].name.clone()).or_insert(0) += 1;
        }
        count_ident_assigns(&n.children, counts);
    }
}

pub(crate) fn collect_mutable_names(stmts: &[Node], set: &mut std::collections::HashSet<String>) {
    for stmt in stmts {
        collect_mutable_names_one(stmt, set);
    }
}

pub(crate) fn collect_mutable_names_one(stmt: &Node, set: &mut std::collections::HashSet<String>) {
    match stmt.kind {
        NodeKind::StmtAssign if !stmt.children.is_empty() => {
            let lhs = &stmt.children[0];
            // Simple identifier: `x = expr`
            if lhs.kind == NodeKind::ExprIdentifier {
                set.insert(lhs.name.clone());
            }
            // Index assignment: `arr[i] = expr` → arr needs mut
            // The LHS is ExprIndex with children[0] = base identifier
            if lhs.kind == NodeKind::ExprIndex && !lhs.children.is_empty() {
                let base = &lhs.children[0];
                if base.kind == NodeKind::ExprIdentifier {
                    set.insert(base.name.clone());
                }
            }
            // Field assignment: `s.f = expr` → s needs mut
            if lhs.kind == NodeKind::ExprFieldAccess && !lhs.children.is_empty() {
                let base = &lhs.children[0];
                if base.kind == NodeKind::ExprIdentifier {
                    set.insert(base.name.clone());
                }
            }
        }
        NodeKind::StmtIf | NodeKind::StmtWhile | NodeKind::StmtFor | NodeKind::StmtForRange => {
            // Recurse into condition + body blocks
            for c in &stmt.children {
                if c.kind == NodeKind::Module {
                    collect_mutable_names(&c.children, set);
                } else {
                    collect_mutable_names_one(c, set);
                }
            }
        }
        _ => {}
    }
}

pub(crate) fn copy_propagate(stmts: &mut Vec<Node>, stats: &mut OptStats) {
    // Recursive reassignment check: a `let X = Y` where X is reassigned later
    // (including inside if/while/for bodies) must NOT be copy-propagated —
    // doing so leaves dangling `X = ...` reassignments in the emitted Rust
    // with no declaration of X.
    let mut reassigned_set = std::collections::HashSet::new();
    collect_mutable_names(stmts, &mut reassigned_set);

    let mut replacements: Vec<(String, String)> = Vec::new();
    for stmt in stmts.iter() {
        if stmt.kind == NodeKind::StmtLocal
            && stmt.children.len() == 1
            && stmt.children[0].kind == NodeKind::ExprIdentifier
            && stmt.name != stmt.children[0].name
            && !reassigned_set.contains(&stmt.name)
            // A local with an explicit type annotation is the t27 widening
            // idiom (`let lo: u16 = byte_param;`). Propagating the bare
            // source identifier into its uses silently narrows the
            // arithmetic back to the source's type (u8 + (u8 << 8) instead
            // of u16 math) -- so typed aliases must stay materialized.
            && stmt.extra_type.is_empty()
        {
            replacements.push((stmt.name.clone(), stmt.children[0].name.clone()));
        }
    }
    if replacements.is_empty() {
        return;
    }
    for stmt in stmts.iter_mut() {
        for (from, to) in &replacements {
            propagate_ident(stmt, from, to);
        }
    }
    stats.copies_propagated += replacements.len() as u32;
}

pub(crate) fn const_propagate(stmts: &mut Vec<Node>, stats: &mut OptStats) {
    let mut consts: Vec<(String, String)> = Vec::new();
    for stmt in stmts.iter() {
        if stmt.kind == NodeKind::StmtLocal
            && !stmt.extra_mutable
            && stmt.children.len() == 1
            && stmt.children[0].kind == NodeKind::ExprLiteral
            && is_literal(&stmt.children[0])
        {
            let name = stmt.name.clone();
            // Recursive reassignment check: scan into if/while/for/for-range bodies
            // so a `let X = <literal>` that's reassigned INSIDE a control-flow block
            // is not incorrectly inlined (which would leave dangling `X = ...` without
            // a declaration in the emitted Rust).
            let mut reassigned_set = std::collections::HashSet::new();
            collect_mutable_names(stmts, &mut reassigned_set);
            if !reassigned_set.contains(&name) {
                consts.push((name, stmt.children[0].value.clone()));
            }
        }
    }
    if consts.is_empty() {
        return;
    }
    for stmt in stmts.iter_mut() {
        for (name, val) in &consts {
            replace_ident_with_literal(stmt, name, val, stats);
        }
    }
}

pub(crate) fn replace_ident_with_literal(node: &mut Node, name: &str, val: &str, stats: &mut OptStats) {
    if node.kind == NodeKind::ExprIdentifier && node.name == *name {
        node.kind = NodeKind::ExprLiteral;
        node.value = val.to_string();
        node.children.clear();
        stats.copies_propagated += 1;
        return;
    }
    for (i, child) in node.children.iter_mut().enumerate() {
        if node.kind == NodeKind::StmtAssign && i == 0 {
            continue;
        }
        replace_ident_with_literal(child, name, val, stats);
    }
}

pub(crate) fn propagate_ident(node: &mut Node, from: &str, to: &str) {
    if node.kind == NodeKind::ExprIdentifier && node.name == *from {
        node.name = to.to_string();
    }
    for (i, child) in node.children.iter_mut().enumerate() {
        if node.kind == NodeKind::StmtAssign && i == 0 {
            continue;
        }
        propagate_ident(child, from, to);
    }
}

pub(crate) fn strength_reduce(stmts: &mut Vec<Node>, stats: &mut OptStats) {
    for stmt in stmts.iter_mut() {
        if stmt.kind == NodeKind::StmtAssign && stmt.children.len() >= 2 {
            reduce_expr(&mut stmt.children[1], stats);
        }
        if stmt.kind == NodeKind::StmtLocal && !stmt.children.is_empty() {
            reduce_expr(&mut stmt.children[0], stats);
        }
        if stmt.kind == NodeKind::ExprReturn && !stmt.children.is_empty() {
            reduce_expr(&mut stmt.children[0], stats);
        }
    }
}

pub(crate) fn reduce_expr(node: &mut Node, stats: &mut OptStats) {
    if node.kind == NodeKind::ExprBinary && node.children.len() >= 2 {
        reduce_expr(&mut node.children[0], stats);
        reduce_expr(&mut node.children[1], stats);
        // W73 (CRITICAL): strength reduction is only safe in general for
        // `*` against a power-of-two literal -- `x * 2^k == x << k` holds
        // for both signed and unsigned 2's-complement modulo 2^n. Signed
        // DIVISION by a power of two MUST NOT be lowered to an arithmetic
        // right shift: signed `/` rounds toward zero (C, Rust, Zig), but
        // `>>` rounds toward negative infinity. Example with i32:
        //     -7 /  4  == -1
        //     -7 >> 2  == -2
        // The optimizer cannot prove signedness from the AST at this
        // stage (no per-node TypeInfo is attached during the optimizer
        // pass; see `Node` in this file -- it has no type field), so the
        // only safe rule is to skip the `/` -> `>>` rewrite entirely.
        // Backends are free to perform the same rewrite later, after
        // type-checking, where signedness is known and an unsigned-only
        // path can be selected. `*` -> `<<` remains.
        let is_mul = node.extra_op == "*";
        if is_mul && is_power_of_two_literal(&node.children[1]) {
            let shift_val = get_power_of_two(&node.children[1]);
            node.extra_op = "<<".to_string();
            node.children[1].value = shift_val.to_string();
            stats.strengths_reduced += 1;
        }
    }
}

pub(crate) fn is_power_of_two_literal(node: &Node) -> bool {
    if node.kind != NodeKind::ExprLiteral {
        return false;
    }
    if let Ok(v) = node.value.parse::<i64>() {
        v > 1 && (v & (v - 1)) == 0
    } else {
        false
    }
}

pub(crate) fn get_power_of_two(node: &Node) -> u32 {
    let v: i64 = node.value.parse().unwrap_or(1);
    (v as u64).trailing_zeros()
}

pub(crate) fn expr_key(node: &Node) -> Option<String> {
    if node.kind == NodeKind::ExprBinary && node.children.len() >= 2 {
        let lk = child_key(&node.children[0]);
        let rk = child_key(&node.children[1]);
        Some(format!("{} {} {}", lk, node.extra_op, rk))
    } else {
        None
    }
}

pub(crate) fn child_key(node: &Node) -> String {
    // R-OPT-2 fix (#919, W47): a previous version of this function fell
    // through to `format!("{:?}", node.kind)` for every non-binary,
    // non-leaf node. All `ExprCall` nodes therefore produced the literal
    // key `"ExprCall"`, so two distinct calls like `foo() + 1` and
    // `bar() + 1` collided in the CSE table and the second call was
    // silently rewritten as the first one's cached temporary. For calls
    // with side effects (IO, state mutation), that is a wrong-code bug.
    //
    // The safe rule: any node we cannot prove to be a pure, syntactically
    // identical re-occurrence of an earlier expression MUST get a key
    // that is unique per occurrence, so CSE never matches it against
    // anything (including another instance of itself). Pure leaves
    // (literals, identifiers) and pure binary expressions over those
    // remain CSE-able; everything else opts out.
    match node.kind {
        NodeKind::ExprLiteral => format!("LIT:{}", node.value),
        NodeKind::ExprIdentifier => format!("ID:{}", node.name),
        NodeKind::ExprBinary => expr_key(node).unwrap_or_else(unique_uncseable_key),
        // ExprCall and any other unsupported kind are conservatively
        // tagged with a fresh unique key on every call so they never
        // participate in CSE matching.
        _ => unique_uncseable_key(),
    }
}

/// Monotonic counter used to produce keys that are guaranteed unique
/// per call site -- used so impure / unsupported expressions never
/// collide in the CSE seen-table.
pub(crate) fn unique_uncseable_key() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static COUNTER: AtomicU64 = AtomicU64::new(0);
    let n = COUNTER.fetch_add(1, Ordering::Relaxed);
    format!("UNCSE:{}", n)
}

pub(crate) fn common_subexpr_elim(stmts: &mut Vec<Node>, stats: &mut OptStats) {
    let mut seen: std::collections::HashMap<String, String> = std::collections::HashMap::new();
    let mut counter: u32 = 0;
    let mut new_stmts: Vec<Node> = Vec::new();
    for stmt in stmts.iter_mut() {
        let mut replacements: Vec<(String, String)> = Vec::new();
        collect_cse_replacements(stmt, &seen, &mut replacements);
        if !replacements.is_empty() {
            for (key, _) in &replacements {
                let var_name = format!("_cse{}", counter);
                counter += 1;
                seen.insert(key.clone(), var_name.clone());
                new_stmts.push(make_cse_local(&var_name, key));
                stats.cse_eliminated += 1;
            }
            apply_cse_replacements(stmt, &seen);
        }
        if let Some(key) = stmt_cse_key(stmt) {
            if !seen.contains_key(&key) {
                let var_name = format!("_cse{}", counter);
                counter += 1;
                seen.insert(key.clone(), var_name);
            }
        }
    }
    let insert_pos = find_first_non_local(stmts);
    for (i, local) in new_stmts.into_iter().enumerate() {
        stmts.insert(insert_pos + i, local);
    }
}

pub(crate) fn stmt_cse_key(stmt: &Node) -> Option<String> {
    let expr = match stmt.kind {
        NodeKind::StmtLocal if !stmt.children.is_empty() => &stmt.children[0],
        NodeKind::StmtAssign if stmt.children.len() >= 2 => &stmt.children[1],
        NodeKind::ExprReturn if !stmt.children.is_empty() => &stmt.children[0],
        _ => return None,
    };
    expr_key(expr)
}

pub(crate) fn collect_cse_replacements(
    node: &Node,
    seen: &std::collections::HashMap<String, String>,
    replacements: &mut Vec<(String, String)>,
) {
    if let Some(key) = expr_key(node) {
        if seen.contains_key(&key) {
            replacements.push((key.clone(), seen.get(&key).unwrap().clone()));
        }
    }
    for child in &node.children {
        collect_cse_replacements(child, seen, replacements);
    }
}

pub(crate) fn apply_cse_replacements(node: &mut Node, seen: &std::collections::HashMap<String, String>) {
    if let Some(key) = expr_key(node) {
        if let Some(var_name) = seen.get(&key) {
            node.kind = NodeKind::ExprIdentifier;
            node.name = var_name.clone();
            node.extra_op.clear();
            node.children.clear();
            return;
        }
    }
    for child in &mut node.children {
        apply_cse_replacements(child, seen);
    }
}

pub(crate) fn make_cse_local(var_name: &str, key: &str) -> Node {
    let parts: Vec<&str> = key.splitn(3, ' ').collect();
    let (op_str, left_str, right_str) = if parts.len() == 3 {
        (parts[1], parts[0], parts[2])
    } else {
        return Node::new(NodeKind::StmtLocal);
    };
    let mut local = Node::new(NodeKind::StmtLocal);
    local.name = var_name.to_string();
    local.extra_mutable = false;
    let mut bin = Node::new(NodeKind::ExprBinary);
    bin.extra_op = op_str.to_string();
    if left_str.starts_with("ID:") {
        let mut lid = Node::new(NodeKind::ExprIdentifier);
        lid.name = left_str[3..].to_string();
        bin.children.push(lid);
    } else if left_str.starts_with("LIT:") {
        let mut lit = Node::new(NodeKind::ExprLiteral);
        lit.value = left_str[4..].to_string();
        bin.children.push(lit);
    }
    if right_str.starts_with("ID:") {
        let mut rid = Node::new(NodeKind::ExprIdentifier);
        rid.name = right_str[3..].to_string();
        bin.children.push(rid);
    } else if right_str.starts_with("LIT:") {
        let mut lit = Node::new(NodeKind::ExprLiteral);
        lit.value = right_str[4..].to_string();
        bin.children.push(lit);
    }
    local.children.push(bin);
    local
}

pub(crate) fn find_first_non_local(stmts: &[Node]) -> usize {
    for (i, s) in stmts.iter().enumerate() {
        if s.kind != NodeKind::StmtLocal {
            return i;
        }
    }
    stmts.len()
}

pub(crate) fn collect_reads_in_stmts(stmts: &[Node], reads: &mut std::collections::HashSet<String>) {
    // Walk each statement and collect every identifier that is READ (RHS of
    // assignment/local, return expression, standalone expression, and any
    // subexpression inside if/while/for/for-range condition + body). Without
    // recursing into control-flow bodies, a `let i = 0;` at the top of a
    // function that is only read inside `while` would be seen as dead and
    // eliminated, leaving `i` reassigned but never declared in the emit.
    for stmt in stmts.iter() {
        match stmt.kind {
            NodeKind::StmtLocal if !stmt.children.is_empty() => {
                collect_reads(&stmt.children[0], reads);
            }
            NodeKind::StmtAssign if stmt.children.len() >= 2 => {
                // LHS may itself contain reads (arr[i] = ..., s.f = ...) but a
                // *simple* identifier LHS is a pure write — counting it as a
                // read would prevent legitimate dead-store elimination.
                let lhs = &stmt.children[0];
                if lhs.kind != NodeKind::ExprIdentifier {
                    collect_reads(lhs, reads);
                }
                collect_reads(&stmt.children[1], reads);
            }
            NodeKind::ExprReturn if !stmt.children.is_empty() => {
                collect_reads(&stmt.children[0], reads);
            }
            NodeKind::StmtExpr if !stmt.children.is_empty() => {
                collect_reads(&stmt.children[0], reads);
            }
            NodeKind::StmtIf | NodeKind::StmtWhile | NodeKind::StmtFor | NodeKind::StmtForRange => {
                for c in &stmt.children {
                    if c.kind == NodeKind::Module {
                        collect_reads_in_stmts(&c.children, reads);
                    } else {
                        // Condition / range expressions live directly as child
                        // nodes (not wrapped in Module) — read them fully.
                        collect_reads(c, reads);
                    }
                }
            }
            _ => {}
        }
    }
}

pub(crate) fn dead_store_elim(
    stmts: &mut Vec<Node>,
    stats: &mut OptStats,
    module_state: &std::collections::HashSet<String>,
) {
    let mut reads: std::collections::HashSet<String> = std::collections::HashSet::new();
    collect_reads_in_stmts(stmts, &mut reads);
    let before = stmts.len();
    stmts.retain(|s| {
        // R-OPT-1 (#918, W46): the target of StmtAssign is the LHS
        // expression stored in `s.children[0]` and `s.name` is the empty
        // string. The previous code tested `reads.contains(&s.name)` on
        // StmtAssign, so the test was `reads.contains("")`, which is always
        // false, and the assignment was unconditionally dropped. This removed
        // every assignment from every optimised program.
        //
        // We must only eliminate an assignment whose LHS is a *simple
        // identifier*: `arr[i] = x` and `s.field = x` write through a base
        // that may be live, and dropping them is unsound. We therefore guard on
        // the LHS kind before consulting `reads`.
        //
        // Initialized local bindings (`let y = x`) are kept even when their
        // only use is inlined by copy-propagation, because the backends emit
        // the declaration as a named register. Tuple-destructuring locals have
        // no name and are still eliminated if they are never read.
        if s.kind == NodeKind::StmtLocal
            && !s.children.is_empty()
            && s.name.is_empty()
            && s.extra_field.is_empty() // keep tuple-destructuring locals (pattern in extra_field)
            && !reads.contains(&s.name)
        {
            return false;
        }
        //
        // t27#2363: a write to MODULE-level state is never dead, whatever this
        // body does afterwards -- the value outlives the call and is read from
        // outside it. `fn on_clock { acc = acc + x }` survived only because its
        // RHS mentions `acc`, which put `acc` in `reads` by accident; the plain
        // register load `fn on_clock { acc = x }` -- `reg <= input`, the
        // commonest sequential idiom there is -- was deleted outright, leaving
        // an `always` block with an EMPTY `en` arm while the input port and the
        // reset value stayed, so the module looked right and did nothing.
        if s.kind == NodeKind::StmtAssign && s.children.len() >= 2 {
            let lhs = &s.children[0];
            if lhs.kind == NodeKind::ExprIdentifier
                && !lhs.name.is_empty()
                && !reads.contains(&lhs.name)
                && !module_state.contains(&lhs.name)
            {
                return false;
            }
        }
        true
    });
    stats.dead_stores += (before - stmts.len()) as u32;
}

pub(crate) fn loop_unroll(stmts: &mut Vec<Node>, stats: &mut OptStats) {
    let mut insertions: Vec<(usize, Vec<Node>)> = Vec::new();
    for (i, stmt) in stmts.iter_mut().enumerate() {
        if stmt.kind == NodeKind::StmtForRange && stmt.children.len() >= 3 {
            let start_val = parse_int_value(&stmt.children[0].value);
            let end_val = parse_int_value(&stmt.children[1].value);
            if let (Some(s), Some(e)) = (start_val, end_val) {
                let count = e.saturating_sub(s);
                if count > 0 && count <= 4 {
                    let body = &stmt.children[2];
                    let iter_var = stmt.name.clone();
                    let mut unrolled = Vec::new();
                    for v in s..e {
                        let mut body_clone = body.clone();
                        replace_iter_var(&mut body_clone, &iter_var, v);
                        for child in body_clone.children.drain(..) {
                            unrolled.push(child);
                        }
                    }
                    insertions.push((i, unrolled));
                    stats.loops_unrolled += 1;
                }
            }
        }
        if stmt.kind == NodeKind::StmtFor && stmt.children.len() >= 3 {
            let iter_expr = &stmt.children[0];
            if iter_expr.kind == NodeKind::ExprBinary && iter_expr.extra_op == ".."
                && iter_expr.children.len() >= 2 {
                    let start = parse_int_value(&iter_expr.children[0].value);
                    let end = parse_int_value(&iter_expr.children[1].value);
                    if let (Some(s), Some(e)) = (start, end) {
                        let count = e - s;
                        if count > 0 && count <= 4 {
                            let body = &stmt.children[2];
                            let iter_var = if stmt.children.len() > 1 {
                                stmt.children[1].name.clone()
                            } else {
                                "_i".to_string()
                            };
                            let mut unrolled = Vec::new();
                            for v in s..e {
                                let mut body_clone = body.clone();
                                replace_iter_var(&mut body_clone, &iter_var, v);
                                for child in body_clone.children.drain(..) {
                                    unrolled.push(child);
                                }
                            }
                            insertions.push((i, unrolled));
                            stats.loops_unrolled += 1;
                        }
                    }
                }
        }
    }
    for (idx, unrolled) in insertions.into_iter().rev() {
        stmts.remove(idx);
        for (j, s) in unrolled.into_iter().enumerate() {
            stmts.insert(idx + j, s);
        }
    }
}

pub(crate) fn replace_iter_var(node: &mut Node, var: &str, val: i64) {
    if node.kind == NodeKind::ExprIdentifier && node.name == var {
        node.kind = NodeKind::ExprLiteral;
        node.value = val.to_string();
        node.name.clear();
        return;
    }
    for child in &mut node.children {
        replace_iter_var(child, var, val);
    }
}

pub(crate) fn collect_reads(node: &Node, reads: &mut std::collections::HashSet<String>) {
    if node.kind == NodeKind::ExprIdentifier {
        reads.insert(node.name.clone());
    }
    for child in &node.children {
        collect_reads(child, reads);
    }
}

pub(crate) fn eval_binary(left: &str, op: &str, right: &str) -> Option<String> {
    let l: i64 = parse_int_value(left)?;
    let r: i64 = parse_int_value(right)?;
    let result = match op {
        "+" => Some(l + r),
        "-" => Some(l - r),
        "*" => Some(l * r),
        "/" if r != 0 => Some(l / r),
        "%" if r != 0 => Some(l % r),
        "&" => Some(l & r),
        "|" => Some(l | r),
        "^" => Some(l ^ r),
        "<<" if (0..64).contains(&r) => Some(l << r),
        ">>" if (0..64).contains(&r) => Some(l >> r),
        "==" => Some(if l == r { 1 } else { 0 }),
        "!=" => Some(if l != r { 1 } else { 0 }),
        "<" => Some(if l < r { 1 } else { 0 }),
        ">" => Some(if l > r { 1 } else { 0 }),
        "<=" => Some(if l <= r { 1 } else { 0 }),
        ">=" => Some(if l >= r { 1 } else { 0 }),
        _ => None,
    };
    result.map(|v| v.to_string())
}

pub(crate) fn eval_unary(op: &str, operand: &str) -> Option<String> {
    let v: i64 = parse_int_value(operand)?;
    match op {
        "-" => Some((-v).to_string()),
        "!" => Some((if v == 0 { 1 } else { 0 }).to_string()),
        "~" => Some((!v).to_string()),
        _ => None,
    }
}
