use super::*;

// ============================================================================
// Import Path Resolution for compile-project
// ============================================================================

/// Resolve a `use X::Y` import to the correct relative .zig path.
///
/// Given:
///   - `use_value`: the full use path, e.g. "base::types"
///   - `use_name`: the short alias, e.g. "types"
///   - `current_rel_path`: relative path of the file being compiled, e.g. "ar/asp_solver"
///   - `module_map`: maps "base::types" → "base/types"
///
/// Returns a relative .zig path like "../base/types.zig"
pub(crate) fn resolve_import_path(
    use_value: &str,
    use_name: &str,
    current_rel_path: &str,
    module_map: &std::collections::HashMap<String, String>,
) -> String {
    // Try to find the target in the module map
    let target_rel = if let Some(rel) = module_map.get(use_value) {
        rel.clone()
    } else if let Some(rel) = module_map.get(use_name) {
        rel.clone()
    } else {
        // Fallback: convert use_value "base::types" → "base/types"
        use_value.replace("::", "/")
    };

    // Compute relative path from current file's directory to the target
    let current_dir = if let Some(pos) = current_rel_path.rfind('/') {
        &current_rel_path[..pos]
    } else {
        ""
    };

    let target_dir = if let Some(pos) = target_rel.rfind('/') {
        &target_rel[..pos]
    } else {
        ""
    };

    let target_file = if let Some(pos) = target_rel.rfind('/') {
        &target_rel[pos + 1..]
    } else {
        &target_rel
    };

    // Split directories into components
    let current_parts: Vec<&str> = if current_dir.is_empty() {
        Vec::new()
    } else {
        current_dir.split('/').collect()
    };

    let target_parts: Vec<&str> = if target_dir.is_empty() {
        Vec::new()
    } else {
        target_dir.split('/').collect()
    };

    // Find common prefix length
    let mut common = 0;
    for (a, b) in current_parts.iter().zip(target_parts.iter()) {
        if a == b {
            common += 1;
        } else {
            break;
        }
    }

    // Build relative path: go up from current, then down to target
    let mut rel_parts: Vec<String> = Vec::new();
    let ups = current_parts.len() - common;
    for _ in 0..ups {
        rel_parts.push("..".to_string());
    }
    for part in &target_parts[common..] {
        rel_parts.push(part.to_string());
    }
    rel_parts.push(format!("{}.zig", target_file));

    rel_parts.join("/")
}

// ============================================================================
// Compiler Interface
// ============================================================================

/// The binary operator inside a compound assignment: "|=" -> "|".
/// All three backends tested `extra_op == "+="` and fell through to " = " otherwise,
/// so accepting a new compound operator without touching them would have emitted
/// `x = rhs` for `x |= rhs` -- a miscompilation rather than an error.
pub(crate) fn compound_binop(extra_op: &str) -> Option<&'static str> {
    match extra_op {
        "+=" => Some("+"),
        "-=" => Some("-"),
        "*=" => Some("*"),
        // `/=` was missing, and the three call sites all fall back to a plain
        // ` = `. So `scaled /= 2.0;` was emitted as `scaled = 2.0;` -- the
        // division dropped and the variable overwritten with the divisor -- by
        // the Zig, C AND Rust backends alike. Five occurrences in three specs
        // (numeric/tf3.t27:139 and :253, ternary/hybrid_bigint.t27:168 and
        // :235, server/sse.t27:265), every one of them valid output in the
        // target language and none of them the stated program.
        //
        // `%=`, `<<=` and `>>=` do not occur in the corpus today. They are
        // here because the failure mode of a missing entry is silence, and the
        // next spec to use one must not pay for that.
        "/=" => Some("/"),
        "%=" => Some("%"),
        "<<=" => Some("<<"),
        ">>=" => Some(">>"),
        "|=" => Some("|"),
        "&=" => Some("&"),
        "^=" => Some("^"),
        _ => None,
    }
}

/// A numeric lexeme split into its digits and its declared width.
///
/// `1u64` -> `("1", "u64")`. The suffix rides in the lexeme so that `value`
/// stays exactly what every emitter already prints, and the declared width
/// becomes available in `extra_type` for the one place that needs it.
pub(crate) fn split_number_suffix(lexeme: &str) -> (String, String) {
    const SUFFIXES: &[&str] = &[
        "usize", "isize", "comptime_int", "u8", "u16", "u32", "u64", "i8", "i16", "i32",
        "i64", "f16", "f32", "f64",
    ];
    for suf in SUFFIXES {
        if let Some(head) = lexeme.strip_suffix(suf) {
            if !head.is_empty() && head.starts_with(|c: char| c.is_ascii_digit()) {
                return (head.to_string(), (*suf).to_string());
            }
        }
    }
    (lexeme.to_string(), String::new())
}

/// The statement inside whatever block node the parser wrapped it in.
///
/// A `while (c) : (step)` puts its continue expression at `children[1]`, but
/// wrapped: emitting that node directly prints `/* unsupported expr: Module */`
/// in C and Verilog alike. Descend through single-child containers until a real
/// statement appears.
pub(crate) fn unwrap_single(node: &Node) -> &Node {
    let mut n = node;
    while n.kind != NodeKind::StmtAssign && n.children.len() == 1 {
        n = &n.children[0];
    }
    n
}

/// The assignment operator to emit for a statement, as source text.
///
/// A compound operator this compiler does not know must not become a plain
/// store. Every spelling in the three targets is the same as t27's, so an
/// unrecognised one is passed through verbatim: it either compiles and means
/// what the spec said, or the target compiler refuses it by name. Both are
/// better than ` = `, which compiles and means something else.
pub(crate) fn assign_op_text(extra_op: &str) -> String {
    if let Some(op) = compound_binop(extra_op) {
        return format!(" {}= ", op);
    }
    let t = extra_op.trim();
    if t.len() >= 2 && t.ends_with('=') && !matches!(t, "==" | "!=" | "<=" | ">=") {
        return format!(" {} ", t);
    }
    " = ".to_string()
}

pub struct Compiler;

#[allow(dead_code)]
impl Compiler {
    /// W644: expose the keyword predicate so a gate can check the ARTEFACT
    /// rather than the emit sites, which T53 showed cannot be enumerated.
    pub fn is_verilog_keyword(name: &str) -> bool {
        VerilogCodegen::verilog_keywords().contains(&name)
    }

    pub fn compile(source: &str) -> Result<String, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let mut ast = parser.parse()?;
        optimize(&mut ast, &OptConfig::default());
        let mut codegen = Codegen::new();
        codegen.gen_zig(&ast);
        Ok(Self::zig_discard_dead_locals(codegen.into_string()))
    }

    /// Zig errors on unused locals AND on pointless discards of used ones, and
    /// whether a binding is used can only be decided on the EMITTED text (the
    /// optimizer const-inlines uses while leaving the declarations behind). So:
    /// post-pass over the generated Zig, per top-level block (fn/test), count
    /// identifier occurrences; a `const NAME = ...;` whose name never occurs
    /// again in its block gets `_ = NAME;` inserted right after it.
    pub(crate) fn zig_discard_dead_locals(src: String) -> String {
        fn ident_count(hay: &str, needle: &str) -> usize {
            let bytes = hay.as_bytes();
            let mut count = 0;
            let mut start = 0;
            while let Some(pos) = hay[start..].find(needle) {
                let at = start + pos;
                let before_ok = at == 0
                    || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'_');
                let end = at + needle.len();
                let after_ok = end >= bytes.len()
                    || !(bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_');
                if before_ok && after_ok {
                    count += 1;
                }
                start = at + needle.len().max(1);
            }
            count
        }
        let lines: Vec<&str> = src.lines().collect();
        // Top-level blocks start at column 0 and end at the next column-0 line.
        let mut block_end = vec![lines.len(); lines.len()];
        let mut next_top = lines.len();
        for i in (0..lines.len()).rev() {
            block_end[i] = next_top;
            let l = lines[i];
            if !l.is_empty() && !l.starts_with(' ') && !l.starts_with('}') {
                next_top = i;
            }
        }
        let mut out: Vec<String> = Vec::with_capacity(lines.len() + 16);
        for (i, line) in lines.iter().enumerate() {
            out.push((*line).to_string());
            let t = line.trim_start();
            let Some(rest) = t.strip_prefix("const ") else {
                continue;
            };
            if !t.contains('=') || !line.starts_with(' ') {
                continue; // module-level consts (column 0) are exempt in Zig
            }
            // One or more bindings on the line: `const a = ...` or the
            // destructuring form `const a, const b = ...`.
            let decl_part = t.split('=').next().unwrap_or("");
            let names: Vec<String> = decl_part
                .split("const ")
                .skip(1)
                .map(|seg| {
                    // Plain `name` or the primitive-shadow form `@"name"` --
                    // keep the wrapper so use-counting matches emitted text.
                    if let Some(rest) = seg.strip_prefix("@\"") {
                        let inner: String = rest.chars().take_while(|c| *c != '"').collect();
                        if inner.is_empty() {
                            String::new()
                        } else {
                            format!("@\"{}\"", inner)
                        }
                    } else {
                        seg.chars()
                            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                            .collect::<String>()
                    }
                })
                // W608: `_` is the discard, never a binding to inline. Without
                // this the pass emitted `_ = _;` -- discarding the discard and
                // losing the statement's actual operand.
                .filter(|n| !n.is_empty() && n != "_")
                .collect();
            let indent: String = line.chars().take_while(|c| *c == ' ').collect();
            for name in names {
                // Scan only until the NAME is redeclared (shadowed) -- a later
                // `const name = ...` line is a new binding, not a use.
                let mut scan_end = block_end[i];
                for (j, later) in lines[i + 1..block_end[i]].iter().enumerate() {
                    let lt = later.trim_start();
                    if lt.strip_prefix("const ").map_or(false, |r| {
                        r.starts_with(&name)
                            && !r[name.len()..]
                                .chars()
                                .next()
                                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                    }) || lt.strip_prefix("var ").map_or(false, |r| {
                        r.starts_with(&name)
                            && !r[name.len()..]
                                .chars()
                                .next()
                                .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_')
                    }) {
                        scan_end = i + 1 + j;
                        break;
                    }
                }
                let block_rest = lines[i + 1..scan_end].join("\n");
                if ident_count(&block_rest, &name) == 0 {
                    out.push(format!("{}_ = {}; // dead after const-inlining", indent, name));
                }
            }
        }
        let mut joined = out.join("\n");
        if src.ends_with('\n') {
            joined.push('\n');
        }
        joined
    }

    /// W526/W527: reject multi-dimensional arrays of aggregate types that the
    /// Verilog backend cannot yet lower cleanly. Scalar-struct arrays with only
    /// primitive scalar fields are allowed through because W527 adds packed-vector
    /// AoS lowering for them. Returns a clear diagnostic the caller can surface.
    pub(crate) fn detect_unsupported_verilog_locals(
        ast: &Node,
        structs: &std::collections::HashMap<String, Vec<(String, String)>>,
    ) -> Result<(), String> {
        static PRIMITIVE_TYPES: &[&str] = &[
            "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64", "f32", "f64",
            "bool", "void", "string",
        ];
        fn is_primitive(t: &str) -> bool {
            PRIMITIVE_TYPES.contains(&t.trim())
        }

        for child in &ast.children {
            if child.kind != NodeKind::StmtLocal {
                continue;
            }
            let ty = &child.extra_type;
            // Only multi-dimensional array types trigger this boundary.
            if !ty.contains("][") {
                continue;
            }
            // Extract element type after the last closing bracket.
            let elem = ty.rsplit_once(']').map(|(_, e)| e).unwrap_or(ty).trim();
            if elem.is_empty() || is_primitive(elem) {
                continue;
            }
            if VerilogCodegen::is_lowerable_scalar_struct(elem, structs) {
                continue;
            }
            return Err(format!(
                "unsupported multi-dimensional array of aggregate type `{}` for local variable `{}` at line {}: 2-D array-of-struct lowering is not yet implemented for non-scalar structs/enums (see docs/reports/W469_2D_STRUCT_ARRAY_DESIGN.md)",
                ty, child.name, child.line
            ));
        }
        // Module-level declarations live directly under the Module node; nested
        // bodies (functions) are also scanned recursively with the same struct map.
        for child in &ast.children {
            Self::detect_unsupported_verilog_locals(child, structs)?;
        }
        Ok(())
    }

    /// #2275: rewrite `[CONST_NAME]` array dimensions to their literal values
    /// in every `extra_type`/`extra_size` string. Only module-level consts whose
    /// initializer is a bare integer literal participate; anything else is left
    /// exactly as written.
    pub(crate) fn resolve_symbolic_dims(ast: &mut Node) {
        let mut consts: std::collections::HashMap<String, String> =
            std::collections::HashMap::new();
        fn literal_value(decl: &Node) -> Option<String> {
            let mut v = decl.value.trim().to_string();
            if v.is_empty() {
                for c in &decl.children {
                    let cv = c.value.trim();
                    if !cv.is_empty() {
                        v = cv.to_string();
                        break;
                    }
                }
            }
            let cleaned: String = v.chars().filter(|c| *c != '_').collect();
            cleaned.parse::<usize>().ok().map(|n| n.to_string())
        }
        fn collect(node: &Node, out: &mut std::collections::HashMap<String, String>) {
            if node.kind == NodeKind::ConstDecl && !node.name.is_empty() {
                if let Some(v) = literal_value(node) {
                    out.entry(node.name.clone()).or_insert(v);
                }
            }
            for c in &node.children {
                collect(c, out);
            }
        }
        collect(ast, &mut consts);
        if consts.is_empty() {
            return;
        }
        fn subst(text: &str, consts: &std::collections::HashMap<String, String>) -> String {
            if !text.contains('[') {
                return text.to_string();
            }
            let mut out = String::with_capacity(text.len());
            let mut rest = text;
            while let Some(open) = rest.find('[') {
                let Some(close_rel) = rest[open..].find(']') else {
                    break;
                };
                let close = open + close_rel;
                let inner = rest[open + 1..close].trim();
                out.push_str(&rest[..open + 1]);
                match consts.get(inner) {
                    Some(v) if !inner.is_empty() => out.push_str(v),
                    _ => out.push_str(&rest[open + 1..close]),
                }
                out.push(']');
                rest = &rest[close + 1..];
            }
            out.push_str(rest);
            out
        }
        fn walk(node: &mut Node, consts: &std::collections::HashMap<String, String>) {
            if node.extra_type.contains('[') {
                node.extra_type = subst(&node.extra_type, consts);
            }
            if !node.extra_size.is_empty() {
                node.extra_size = subst(&format!("[{}]", node.extra_size), consts)
                    .trim_start_matches('[')
                    .trim_end_matches(']')
                    .to_string();
            }
            for c in &mut node.children {
                walk(c, consts);
            }
        }
        walk(ast, &consts);
    }

    pub(crate) fn collect_struct_decls(
        ast: &Node,
    ) -> std::collections::HashMap<String, Vec<(String, String)>> {
        let mut structs = std::collections::HashMap::new();
        fn walk(node: &Node, structs: &mut std::collections::HashMap<String, Vec<(String, String)>>) {
            if node.kind == NodeKind::StructDecl {
                let fields: Vec<(String, String)> = node
                    .children
                    .iter()
                    .map(|f| (f.name.clone(), f.extra_type.clone()))
                    .collect();
                structs.insert(node.name.clone(), fields);
            }
            for child in &node.children {
                walk(child, structs);
            }
        }
        walk(ast, &mut structs);
        structs
    }

    pub fn compile_verilog(source: &str) -> Result<String, String> {
        Self::compile_verilog_with_options(source, false, None)
    }

    /// `compile_verilog`, told where the spec lives.
    ///
    /// Only a caller holding the path can resolve `use base::ops;` to a file,
    /// and until it is resolved the backend cannot know that `Trit.neg` --
    /// which it lowers to the identifier `Trit_neg` -- needs a `localparam`.
    /// Callers holding only a source string keep the old behaviour.
    pub fn compile_verilog_at(
        source: &str,
        spec_path: &std::path::Path,
    ) -> Result<String, String> {
        Self::compile_verilog_with_options(source, false, Some(spec_path))
    }

    pub fn compile_verilog_for_simulation(source: &str) -> Result<String, String> {
        Self::compile_verilog_with_options(source, true, None)
    }

    /// #2241: the simulation path passed `None` as the spec path, so the
    /// import-aware registries (enums, structs) never loaded and every
    /// `Enum.variant` or imported-struct field in a TEST BLOCK emitted an
    /// unbound name -- icarus-simulate failed with 95 elaboration errors on
    /// mac while the plain gen-verilog of the same spec elaborated clean.
    pub fn compile_verilog_for_simulation_at(
        source: &str,
        spec_path: &std::path::Path,
    ) -> Result<String, String> {
        Self::compile_verilog_with_options(source, true, Some(spec_path))
    }

    pub(crate) fn compile_verilog_with_options(
        source: &str,
        emit_test_assertions: bool,
        spec_path: Option<&std::path::Path>,
    ) -> Result<String, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let mut ast = parser.parse()?;
        // W526: catch unsupported multi-dimensional aggregate arrays before the
        // optimizer drops the declaration or before we emit broken placeholders.
        // Build the struct map from the *full* module AST so nested function bodies
        // can still recognize module-level scalar structs as lowerable.
        let structs = Self::collect_struct_decls(&ast);
        // #2275 half two, layer one: array dimensions spelled as CONST NAMES
        // ([NUM_MAC_UNITS]MACUnit) never parsed -- parse_array_type wants
        // digits, so the whole packed-array machinery (decl width, literal
        // lowering, element access) fell through to TODO placeholders and
        // flattened names. Substitute integer-literal module consts into
        // every type/dimension string BEFORE codegen, once, here.
        Self::resolve_symbolic_dims(&mut ast);
        Self::detect_unsupported_verilog_locals(&ast, &structs)?;
        optimize(&mut ast, &OptConfig::default());
        let mut codegen = VerilogCodegen::with_options(emit_test_assertions);
        if let Some(path) = spec_path {
            codegen.set_imported_enums(crate::use_resolve::imported_enums(path, source));
            codegen.set_imported_structs(crate::use_resolve::imported_structs(path, source));
        }
        codegen.gen_verilog(&ast);
        Ok(codegen.into_string())
    }

    pub fn compile_c(source: &str) -> Result<String, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let ast = parser.parse()?;
        // Emit FAITHFUL C from the AST; the C compiler optimizes downstream. See
        // the note on compile_rust: t27c's optimizer drops reassigned locals and
        // const-inlines `let`, corrupting the source-level output. Fixes #1455.
        let mut codegen = CCodegen::new();
        codegen.gen_c(&ast);
        Ok(codegen.into_string())
    }

    pub fn compile_rust(source: &str) -> Result<String, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let ast = parser.parse()?;
        // Emit FAITHFUL Rust from the AST. Do NOT run t27c's own optimizer on the
        // Rust backend: several of its passes (const-propagation and the
        // unconditional copy-propagation / dead-store passes) corrupt a
        // reassigned mutable local -- e.g. `var x = 0; ... x = a;` loses its
        // declaration while its uses remain, producing E0425. rustc/LLVM optimize
        // the emitted code far more reliably, so faithful codegen is both correct
        // and sufficient here. Verilog/Zig/C backends keep their own pipelines.
        // Fixes gHashTag/t27#1455.
        let mut codegen = RustCodegen::new();
        codegen.collect_static_muts(&ast);
        codegen.gen_rust(&ast);
        Ok(codegen.into_string())
    }

    /// Parse, and REQUIRE that the whole input was consumed.
    ///
    /// W577: `parse_ast` returns Ok as soon as the module body loop stops, and
    /// that loop stops on `}` -- so a stray closing brace in a semicolon-form
    /// module silently ends the file. That is how 29 specs, every IGLA CODER
    /// and IGLA RACE spec among them, were truncated for years while reporting
    /// success (W569). An unterminated string does the same thing and discards
    /// the file entirely.
    ///
    /// A parser that stops early and returns Ok is indistinguishable from one
    /// that finished. This is the distinguisher.
    pub fn parse_ast_strict(source: &str) -> Result<Node, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let ast = parser.parse()?;
        if parser.current.kind != TokenKind::Eof {
            return Err(format!(
                "input not fully consumed: stopped at {:?} ('{}') at line {}:{}, after {} top-level declaration(s)",
                parser.current.kind,
                parser.current.lexeme,
                parser.current.line,
                parser.current.col,
                ast.children.len()
            ));
        }
        Ok(ast)
    }

    /// W633: parse, and report how many tokens top-level recovery DISCARDED.
    /// `parse_ast_strict` asks "did the parser reach EOF?", which is satisfied
    /// by a parse that reached EOF by dropping tokens on the way. This asks the
    /// question that one meant to ask. See T42.
    pub fn parse_ast_accounted(source: &str) -> Result<(Node, usize), String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let ast = parser.parse()?;
        Ok((ast, parser.dropped_top_level_tokens()))
    }

    /// W699 rung 9: one record per whole-block fallback, `(line, why, clause)`.
    ///
    /// `bdd-block-fallback` is 93% of everything this parser discards and it is
    /// EIGHT different defects sharing one name. This is the distribution.
    pub fn parse_ast_bdd_fallbacks(
        source: &str,
    ) -> Result<Vec<(u32, &'static str, String)>, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let _ = parser.parse()?;
        Ok(parser.bdd_fallbacks.clone())
    }

    /// W699: the discarded tokens with the recovery that threw each away, as
    /// `(line, lexeme, channel)`.
    ///
    /// The channel vector is pushed in lockstep with the spans. If the two
    /// lengths ever disagree this REFUSES rather than zipping to the shorter --
    /// see the note at the check.
    pub fn parse_ast_dropped_records(source: &str) -> Result<Vec<(u32, String, &'static str)>, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let _ = parser.parse()?;
        // W699: `zip` truncates to the shorter side, and that is exactly how a
        // missed push site hides. Two sites WERE missed on the first pass -- 27
        // tokens across 27 specs -- and the only reason it surfaced was a total
        // that did not match `parse-complete`'s. Refuse instead of truncating.
        if parser.dropped_spans.len() != parser.dropped_channels.len() {
            return Err(format!(
                "drop accounting is inconsistent: {} span(s) but {} channel(s). \
                 A recovery site records a span without naming its channel; find \
                 it rather than reading the shorter list.",
                parser.dropped_spans.len(),
                parser.dropped_channels.len()
            ));
        }
        Ok(parser
            .dropped_spans
            .iter()
            .cloned()
            .zip(parser.dropped_channels.iter().copied())
            .map(|((l, x), c)| (l, x, c))
            .collect())
    }

    /// W634: the discarded tokens themselves, as `(line, lexeme)`.
    pub fn parse_ast_dropped_spans(source: &str) -> Result<Vec<(u32, String)>, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let _ = parser.parse()?;
        Ok(parser.dropped_spans.clone())
    }

    pub fn parse_ast(source: &str) -> Result<Node, String> {
        // [BUG 1 FIX] Do NOT call lexer.tokenize() — let Parser use next_token() directly
        let lexer = Lexer::new(source);

        let mut parser = Parser::new(lexer);
        parser.parse()
    }

    /// Compile a single file as part of a project, resolving imports using the module map.
    /// `current_rel_path` is the relative path of the current file (e.g. "base/types").
    /// `module_map` maps "namespace::module" → "namespace/module" relative paths.
    pub fn compile_project_file(
        source: &str,
        current_rel_path: &str,
        module_map: &std::collections::HashMap<String, String>,
    ) -> Result<String, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let ast = parser.parse()?;

        let mut codegen = Codegen::new();
        codegen.gen_zig_project(&ast, current_rel_path, module_map);
        Ok(codegen.into_string())
    }

    pub fn typecheck(source: &str) -> Result<TypeCheckResult, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let ast = parser.parse()?;
        Ok(typecheck_ast(&ast))
    }

    pub fn compile_verilog_hir(source: &str) -> Result<String, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let ast = parser.parse()?;
        let mut hir = AstToHir::convert(&ast)?;
        let mut opt = HirOptimizer::new();
        opt.optimize(&mut hir);
        let mut emitter = HirVerilogEmitter::new();
        emitter.emit(&hir);
        Ok(emitter.into_string())
    }

    pub fn debug_hir(source: &str) -> Result<String, String> {
        let lexer = Lexer::new(source);
        let mut parser = Parser::new(lexer);
        let ast = parser.parse()?;
        let hir = AstToHir::convert(&ast)?;
        Ok(format!("{:#?}", hir))
    }

    /// W534: structural Icarus-lowerability classifier.
    ///
    /// Returns `Ok(true)` when the source uses only constructs that the Verilog
    /// backend can lower to synthesizable Icarus Verilog.  Returns `Ok(false)`
    /// with a reason string when a non-lowerable construct is found.
    ///
    /// This is the Rust side of the lowerability boundary; it is designed to
    /// align with `Trinity.IcarusLowerable.Module.isLowerable` in Lean 4.
    pub fn is_icarus_lowerable(source: &str) -> Result<bool, String> {
        let ast = Self::parse_ast(source)?;
        let structs = Self::collect_struct_decls(&ast);
        let mut functions = std::collections::HashSet::new();
        Self::collect_function_names(&ast, &mut functions);
        Self::ast_is_icarus_lowerable(&ast, &structs, &functions, false)
    }

    /// W534: reason string version of the structural classifier.
    pub fn icarus_lowerability_reason(source: &str) -> Result<String, String> {
        match Self::is_icarus_lowerable(source) {
            Ok(true) => Ok(String::new()),
            Ok(false) => Err("not lowerable".to_string()),
            Err(e) => Err(e),
        }
    }

    pub(crate) fn collect_function_names(
        node: &Node,
        functions: &mut std::collections::HashSet<String>,
    ) {
        if node.kind == NodeKind::FnDecl && !node.name.is_empty() {
            functions.insert(node.name.clone());
        }
        for child in &node.children {
            Self::collect_function_names(child, functions);
        }
    }

    /// W534: true when `ty` is a scalar primitive or an array of lowerable
    /// scalar primitives / scalar structs.
    pub(crate) fn is_icarus_lowerable_type(
        ty: &str,
        structs: &std::collections::HashMap<String, Vec<(String, String)>>,
    ) -> bool {
        let trimmed = ty.trim();
        if trimmed.is_empty() {
            return true; // untyped / inferred
        }
        if VerilogCodegen::is_primitive_scalar_type(trimmed) {
            return true;
        }
        // Strip array dimensions: "[3][4]Pt" -> "Pt", "[3]i16" -> "i16".
        let mut rest = trimmed;
        while rest.starts_with('[') {
            if let Some(end) = rest.find(']') {
                rest = rest[end + 1..].trim();
            } else {
                return false;
            }
        }
        if rest.is_empty() {
            return false;
        }
        if VerilogCodegen::is_primitive_scalar_type(rest) {
            return true;
        }
        VerilogCodegen::is_lowerable_scalar_struct(rest, structs)
    }

    /// W534: true when `name` refers to a lowerable scalar struct or a primitive
    /// scalar/array type.
    pub(crate) fn is_icarus_lowerable_struct_name(
        name: &str,
        structs: &std::collections::HashMap<String, Vec<(String, String)>>,
    ) -> bool {
        VerilogCodegen::is_lowerable_scalar_struct(name, structs)
    }

    /// W534: structural lowerability check for the whole module AST.
    pub(crate) fn ast_is_icarus_lowerable(
        node: &Node,
        structs: &std::collections::HashMap<String, Vec<(String, String)>>,
        functions: &std::collections::HashSet<String>,
        in_loop: bool,
    ) -> Result<bool, String> {
        match node.kind {
            NodeKind::Module => {
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::UseDecl => Ok(true), // imports themselves are not lowerability blockers
            NodeKind::ConstDecl | NodeKind::EnumDecl | NodeKind::EnumVariant => Ok(true),
            NodeKind::StructDecl => {
                if let Some(fields) = structs.get(&node.name) {
                    for (_, ty) in fields {
                        if !Self::is_icarus_lowerable_type(ty, structs) {
                            return Ok(false);
                        }
                    }
                }
                Ok(true)
            }
            NodeKind::FnDecl => {
                // Return type and parameter types must be lowerable.
                if !node.extra_return_type.is_empty()
                    && !Self::is_icarus_lowerable_type(&node.extra_return_type, structs)
                {
                    return Ok(false);
                }
                for (_, ty) in &node.params {
                    if !ty.is_empty() && !Self::is_icarus_lowerable_type(ty, structs) {
                        return Ok(false);
                    }
                }
                // Function body.
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::TestBlock | NodeKind::BenchBlock | NodeKind::InvariantBlock => {
                // Tests/benches/invariants are host-side harness code and are not
                // part of the synthesizable Icarus model.
                Ok(true)
            }
            NodeKind::StmtLocal | NodeKind::StmtAssign => {
                if !node.extra_type.is_empty()
                    && !Self::is_icarus_lowerable_type(&node.extra_type, structs)
                {
                    return Ok(false);
                }
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::StmtIf => {
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::StmtFor => {
                // Iterator-style `for` is not lowerable; only range-for is.
                return Ok(false);
            }
            NodeKind::StmtForRange => {
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::StmtWhile => {
                // Unbounded `while (true)` cannot be lowered to a fuel-bounded
                // Icarus model.  Bounded while loops (e.g. `while (i < N)`) are
                // accepted structurally; termination is checked by the Lean
                // soundness layer.
                if let Some(cond) = node.children.first() {
                    if cond.kind == NodeKind::ExprLiteral
                        && matches!(cond.value.as_str(), "true" | "1")
                    {
                        return Ok(false);
                    }
                    if !Self::ast_is_icarus_lowerable(cond, structs, functions, false)? {
                        return Ok(false);
                    }
                }
                for child in node.children.iter().skip(1) {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, true)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::StmtBreak | NodeKind::StmtContinue => {
                // Break/continue are lowerable only inside a loop body.
                Ok(in_loop)
            }
            NodeKind::StmtExpr => {
                if let Some(expr) = node.children.first() {
                    if !Self::ast_is_icarus_lowerable(expr, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::ExprReturn => {
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::ExprLiteral | NodeKind::ExprIdentifier | NodeKind::ExprEnumValue => {
                Ok(true)
            }
            NodeKind::ExprBinary | NodeKind::ExprUnary | NodeKind::ExprIndex
            | NodeKind::ExprFieldAccess => {
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::ExprCast => {
                if !node.extra_type.is_empty()
                    && !Self::is_icarus_lowerable_type(&node.extra_type, structs)
                {
                    return Ok(false);
                }
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::ExprCall => {
                let callee = &node.name;
                // Qualified calls (namespace::name) cannot be resolved in the
                // synthesizable Icarus model.
                if callee.contains("::") {
                    return Ok(false);
                }
                // Calls to functions not defined in this module are rejected,
                // except for a small set of builtins that the Verilog backend
                // injects or handles specially.
                if !functions.contains(callee) && !Self::is_icarus_builtin(callee) {
                    return Ok(false);
                }
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::ExprStructLit => {
                // The struct being constructed must itself be lowerable.
                if !Self::is_icarus_lowerable_struct_name(&node.name, structs) {
                    return Ok(false);
                }
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::ExprArrayLiteral => {
                if !node.extra_type.is_empty()
                    && !Self::is_icarus_lowerable_type(&node.extra_type, structs)
                {
                    return Ok(false);
                }
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            NodeKind::ExprSwitch => {
                for child in &node.children {
                    if !Self::ast_is_icarus_lowerable(child, structs, functions, in_loop)? {
                        return Ok(false);
                    }
                }
                Ok(true)
            }
            _ => Ok(true),
        }
    }

    /// W534: built-in functions that the Verilog backend handles without a
    /// source-level definition.
    pub(crate) fn is_icarus_builtin(name: &str) -> bool {
        matches!(
            name,
            "__mul_noop" // injected R-SI-1 multiplication helper
        )
    }
}
