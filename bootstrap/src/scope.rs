//! `t27c scope <spec> --fn NAME [--nth K] [--json]` -- the names a function
//! body may use, typed, as the compiler sees them.
//!
//! A body writer (a person, an agent, or a 9M model decoding under a mask)
//! needs one answer before the first token: what is in scope here? Until now
//! each consumer rebuilt that answer from source text -- the igla-coder-gpu
//! mask rules grep the spec for identifiers, and a regex cannot see through
//! `use`, cannot tell a struct field from a constant, and cannot know that
//! `PHI` imported from two modules that disagree is NOT visible. The compiler
//! already knows all three, so it says them.
//!
//! What is listed:
//! - the function's own signature and parameters;
//! - every top-level declaration of the spec (consts, fns, structs with their
//!   fields, enums with their variants) -- the function itself included,
//!   marked `self`, since recursion is legal;
//! - every declaration `use` makes visible, through the SAME closure and the
//!   SAME ambiguity rule `use_resolve::resolve` applies when it splices
//!   (`use_resolve::importable`), so scope cannot promise a name the build
//!   will refuse;
//! - the bare builtins the Zig backend lowers (`ZIG_BARE_BUILTINS` below,
//!   pinned to the codegen's table by a test), unless a declared fn shadows one;
//! - ambiguous imports, listed as NOT visible with the modules that disagree.
//!
//! Locals declared inside the body are not listed: the body is the hole.
//!
//! Output is t27 declaration syntax (signatures only, `//` prose), so it can
//! be pasted above a hole as-is; `--json` gives the same content for tools.

use crate::compiler::{Compiler, Node, NodeKind};
use crate::use_resolve;
use serde::Serialize;
use std::path::Path;

/// Bare calls the Zig backend (the one `test-report` judges with) spells as
/// builtins: `abs(x)` -> `@abs(x)`. The authoritative table is the match in
/// `compiler.rs` (`"abs" => Some("@abs")`, ...). compiler.rs is FROZEN (seal
/// in stage0/FROZEN_HASH), so it cannot export the table without a freeze
/// ceremony; instead `builtins_match_the_frozen_codegen` below reads the
/// frozen source and fails if the two lists ever differ.
pub const ZIG_BARE_BUILTINS: &[&str] = &["abs", "sqrt", "floor", "ceil", "round", "min", "max"];

#[derive(Serialize, Clone)]
pub struct Name {
    /// const | fn | struct | enum | builtin
    pub kind: &'static str,
    pub name: String,
    /// const: declared type (may be empty); fn: return type; enum: tag type.
    #[serde(rename = "type")]
    pub ty: String,
    /// "self" for the spec itself, else the specs/-relative module path.
    pub origin: String,
    /// fn: parameters; struct: fields; enum: variants with values.
    pub members: Vec<(String, String)>,
    /// const whose initialiser is a literal: the literal.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub value: String,
}

#[derive(Serialize)]
pub struct Ambiguous {
    pub name: String,
    pub origins: Vec<String>,
}

#[derive(Serialize)]
pub struct Scope {
    pub spec: String,
    #[serde(rename = "fn")]
    pub target: String,
    pub line: u32,
    pub params: Vec<(String, String)>,
    #[serde(rename = "return")]
    pub ret: String,
    pub names: Vec<Name>,
    pub ambiguous: Vec<Ambiguous>,
}

fn decl_to_name(d: &Node, origin: &str) -> Option<Name> {
    if d.name.is_empty() {
        return None;
    }
    let (kind, ty, members): (&'static str, String, Vec<(String, String)>) = match d.kind {
        NodeKind::FnDecl => ("fn", d.extra_return_type.clone(), d.params.clone()),
        NodeKind::ConstDecl => ("const", d.extra_type.clone(), Vec::new()),
        NodeKind::StructDecl => (
            "struct",
            String::new(),
            d.children.iter().map(|f| (f.name.clone(), f.extra_type.clone())).collect(),
        ),
        NodeKind::EnumDecl => (
            "enum",
            d.extra_type.clone(),
            d.children
                .iter()
                .filter(|v| v.kind == NodeKind::EnumVariant)
                .map(|v| (v.name.clone(), v.value.clone()))
                .collect(),
        ),
        _ => return None,
    };
    let value = match (d.kind == NodeKind::ConstDecl, d.children.first()) {
        // A string literal keeps its quotes: `CLAIMANT = "435572800"` is a
        // str, and printing it bare would claim an integer.
        (true, Some(c)) if c.kind == NodeKind::ExprLiteral && c.extra_kind == "string" => {
            format!("{:?}", c.value)
        }
        (true, Some(c)) if c.kind == NodeKind::ExprLiteral => c.value.clone(),
        // `const PackedTrit = u8;` -- an alias; the aliased name is the point.
        (true, Some(c)) if c.kind == NodeKind::ExprIdentifier => c.name.clone(),
        _ => String::new(),
    };
    Some(Name { kind, name: d.name.clone(), ty, origin: origin.to_string(), members, value })
}

/// Build the scope of the `nth` (0-based) function named `fn_name` in `path`.
pub fn scope_of(path: &Path, fn_name: &str, nth: usize) -> Result<Scope, String> {
    let source = std::fs::read_to_string(path).map_err(|e| format!("{}: {}", path.display(), e))?;
    let ast = Compiler::parse_ast(&source).map_err(|e| format!("parse: {}", e))?;
    let target = ast
        .children
        .iter()
        .filter(|d| d.kind == NodeKind::FnDecl && d.name == fn_name)
        .nth(nth)
        .ok_or_else(|| format!("no fn `{}` (occurrence {}) in {}", fn_name, nth, path.display()))?;

    let mut names: Vec<Name> = ast.children.iter().filter_map(|d| decl_to_name(d, "self")).collect();
    let mut ambiguous = Vec::new();
    for imp in use_resolve::importable(path, &source) {
        if !imp.ambiguous.is_empty() {
            ambiguous.push(Ambiguous { name: imp.name, origins: imp.ambiguous });
            continue;
        }
        // The chosen declaration's own text, parsed alone: a bare top-level
        // declaration is a valid compilation unit.
        let parsed = match Compiler::parse_ast(&imp.text) {
            Ok(a) => a,
            Err(_) => continue,
        };
        if let Some(n) = parsed
            .children
            .iter()
            .find(|d| d.name == imp.name)
            .and_then(|d| decl_to_name(d, &imp.origin))
        {
            names.push(n);
        }
    }
    // Builtins the Zig backend lowers from a bare call, unless shadowed by a
    // declared fn of the same name (the codegen's own guard).
    for bare in ZIG_BARE_BUILTINS {
        if !names.iter().any(|n| n.kind == "fn" && n.name == *bare) {
            names.push(Name {
                kind: "builtin",
                name: bare.to_string(),
                ty: String::new(),
                origin: "builtin".to_string(),
                members: Vec::new(),
                value: String::new(),
            });
        }
    }
    Ok(Scope {
        spec: path.display().to_string(),
        target: fn_name.to_string(),
        line: target.line,
        params: target.params.clone(),
        ret: target.extra_return_type.clone(),
        names,
        ambiguous,
    })
}

fn sig(params: &[(String, String)]) -> String {
    params.iter().map(|(n, t)| format!("{}: {}", n, t)).collect::<Vec<_>>().join(", ")
}

/// Render as t27 declarations: what a body writer can paste above the hole.
pub fn render(s: &Scope) -> String {
    let mut out = String::new();
    out.push_str(&format!("// scope of `{}` ({}:{})\n", s.target, s.spec, s.line));
    out.push_str(&format!("fn {}({}) {};\n", s.target, sig(&s.params), s.ret));
    let mut origin = String::new();
    for n in &s.names {
        if n.origin != origin {
            origin = n.origin.clone();
            let label = match origin.as_str() {
                "self" => "this module".to_string(),
                "builtin" => "builtins (bare calls the backend lowers)".to_string(),
                o => format!("use {}", o),
            };
            out.push_str(&format!("\n// {}\n", label));
        }
        let line = match n.kind {
            "fn" => {
                let me = if n.origin == "self" && n.name == s.target { "  // self" } else { "" };
                format!("fn {}({}) {};{}", n.name, sig(&n.members), n.ty, me)
            }
            "const" => {
                let ty = if n.ty.is_empty() { String::new() } else { format!(" : {}", n.ty) };
                let v = if n.value.is_empty() { String::new() } else { format!(" = {}", n.value) };
                format!("const {}{}{};", n.name, ty, v)
            }
            "struct" => format!(
                "const {} = struct {{ {} }};",
                n.name,
                n.members.iter().map(|(f, t)| format!("{}: {},", f, t)).collect::<Vec<_>>().join(" ")
            ),
            "enum" => {
                let tag = if n.ty.is_empty() { String::new() } else { format!("({})", n.ty) };
                let vs = n
                    .members
                    .iter()
                    .map(|(v, x)| if x.is_empty() { format!("{},", v) } else { format!("{} = {},", v, x) })
                    .collect::<Vec<_>>()
                    .join(" ");
                format!("const {} = enum{} {{ {} }};", n.name, tag, vs)
            }
            "builtin" => format!("// {}(...)  builtin", n.name),
            _ => continue,
        };
        out.push_str(&line);
        out.push('\n');
    }
    if !s.ambiguous.is_empty() {
        out.push_str("\n// NOT visible -- imported from modules that disagree:\n");
        for a in &s.ambiguous {
            out.push_str(&format!("// {}: {}\n", a.name, a.origins.join(" vs ")));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::ZIG_BARE_BUILTINS;

    /// The codegen's bare-builtin match, read from the frozen source: every
    /// `"x" => Some("@x"),` arm must be in ZIG_BARE_BUILTINS and vice versa.
    #[test]
    fn builtins_match_the_frozen_codegen() {
        let src = include_str!("compiler.rs");
        let start = src
            .find("let builtin = match node.name.as_str() {")
            .expect("the bare-builtin match moved; re-point this test");
        let arms = &src[start..start + src[start..].find("_ => None").unwrap()];
        let mut found: Vec<&str> = arms
            .lines()
            .filter_map(|l| {
                let l = l.trim();
                let name = l.strip_prefix('"')?.split('"').next()?;
                l.contains(&format!("Some(\"@{}\")", name)).then_some(name)
            })
            .collect();
        let mut ours = ZIG_BARE_BUILTINS.to_vec();
        found.sort();
        ours.sort();
        assert_eq!(found, ours, "scope's builtin list drifted from compiler.rs");
    }
}
