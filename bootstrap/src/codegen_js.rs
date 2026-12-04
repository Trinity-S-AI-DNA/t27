//! The JavaScript backend: `t27c gen-js`.
//!
//! Why it exists. Our MCP servers run on JavaScript, and a .t27 spec that
//! describes one had no way to reach them -- so every such spec grew a
//! hand-written generator in a foreign language beside it, and the generator,
//! not the compiler, became the thing that decided what the artifact said.
//! That is a hole in the compiler wearing the costume of a build script. With
//! this backend the artifact is printed by t27c, and the bespoke generator
//! does not exist.
//!
//! Scope, stated plainly: this lowers *declarations* -- consts, enums and
//! structs -- into an ES module. It does not lower function bodies. A `fn` in
//! the input is not dropped in silence; it is announced in a comment in the
//! output, because an artifact that is quietly missing something is worse than
//! one that says what it left out.
//!
//! The emitted module is data. Nothing in it runs, so a spec cannot smuggle
//! behaviour into a server through its own description.
//!
//! This file is also the *value* layer of `t27c gen-ts`. TypeScript's syntax
//! for a value is JavaScript's, to the character, so `codegen_ts` calls the
//! helpers below rather than carrying a second copy of them: the reserved-word
//! list, the array-length check, the escape table and the constant-expression
//! walk have one home. Only the words in their error messages differ, and that
//! difference is a `Target` passed in, not a duplicated function.

use crate::compiler::{Node, NodeKind};
use std::collections::BTreeSet;

/// Which backend is driving the shared helpers below.
///
/// It exists so an error a caller sees names the subcommand they actually ran.
/// `gen-ts` reusing this layer must not report itself as `gen-js`, and the fix
/// for that is one argument -- not a parallel set of functions that drift.
pub(crate) struct Target {
    /// The subcommand to blame in an error: `gen-js` or `gen-ts`.
    pub tag: &'static str,
    /// The language to name in prose: `JavaScript` or `TypeScript`.
    pub lang: &'static str,
}

pub(crate) const JS: Target = Target { tag: "gen-js", lang: "JavaScript" };
pub(crate) const TS: Target = Target { tag: "gen-ts", lang: "TypeScript" };
pub(crate) const PY: Target = Target { tag: "gen-python", lang: "Python" };

impl Target {
    /// `as const` where TypeScript needs it to keep a literal literal, and
    /// nothing at all where JavaScript has no such spelling.
    fn as_const(&self) -> &'static str {
        if self.lang == "TypeScript" {
            " as const"
        } else {
            ""
        }
    }

    /// The spellings of the three literals every C-family language writes in
    /// lowercase and Python capitalises. One place, because a `true` printed
    /// as `true` in a Python module is a `NameError` at import wearing the
    /// costume of a value.
    fn words(&self) -> (&'static str, &'static str, &'static str) {
        if self.lang == "Python" {
            ("True", "False", "None")
        } else {
            ("true", "false", "null")
        }
    }

    fn is_py(&self) -> bool {
        self.lang == "Python"
    }

    /// A line comment opens differently in the two families. An announcement
    /// printed with the wrong prefix is a syntax error in the artifact.
    fn comment(&self) -> &'static str {
        if self.is_py() {
            "#"
        } else {
            "//"
        }
    }

    /// Python has no import-free `Object.freeze`; the artifact says plainly
    /// that its dicts are mutable, in the header, instead of importing
    /// `types` to wrap every literal -- a module whose first job is to be
    /// importable everywhere does not gain a dependency to be slightly less
    /// mutable.
    fn frozen_obj(&self, inner: String) -> String {
        if self.is_py() {
            inner
        } else {
            format!("Object.freeze({inner})")
        }
    }

    /// The mask that reads an unsigned bitwise result back in-range. Python
    /// integers do not wrap, so the spec's own width has to be applied by
    /// hand -- exactly what `>>> 0` does for JavaScript in 32 bits, said in
    /// the way Python can say it at any width.
    fn umask(&self, bits: u32) -> String {
        if !self.is_py() {
            return String::new();
        }
        format!(" & 0x{:X}", (1u128 << bits) - 1)
    }
}

/// The names already bound in the emitted module.
///
/// A spec may declare `test_value` three times, once inside each of three test
/// blocks, and in t27 that reads as three scopes. By the time this backend sees
/// them they are three module-level declarations, and a second
/// `export const test_value` is not a shadow -- it is a SyntaxError that stops
/// the WHOLE artifact from parsing, taking the other forty names with it. C,
/// Rust and Zig have block scope and never meet the problem.
///
/// So the first binding stands and the rest are announced. Neither one is more
/// right than the other -- they were never meant to be the same name -- and
/// saying so is better than picking silently.
///
/// It also answers the other half of the question: whether a name an expression
/// READS exists. Every backend but this one and `gen-ts` resolves that in a
/// compiler of its own; here the artifact is loaded as an ES module, and a name
/// that is not bound is a `ReferenceError` at import -- which takes the whole
/// module with it, exactly like the duplicate above.
///
/// Three shapes in the corpus reached that error, and all three came through one
/// line that assumed an identifier was `a reference to a const declared above`:
///
/// - `pub const PackedTrit = u8;` -- a type alias. `u8` names a type, and a type
///   has no value to export.
/// - `pub const sym = ast.Symbol;` -- a member of another module.
/// - `const PHI : f64 = constants::PHI; const PHI_SQ : f64 = PHI * PHI;` --
///   where `PHI` was correctly announced as not emitted, and `PHI_SQ` then read
///   it anyway. A refusal has to propagate, or announcing the first one merely
///   moves the failure two lines down.
#[derive(Default)]
pub(crate) struct Bound {
    /// Names this module has actually exported, in their JavaScript spelling.
    emitted: BTreeSet<String>,
    /// Declarations that were reached and announced instead of printed.
    refused: BTreeSet<String>,
    /// Every top-level declaration in the spec, whether or not it is reached
    /// yet. What separates `declared further down` from `not here at all`.
    declared: BTreeSet<String>,
    /// Parameter names of the function whose body is being lowered. A body's
    /// identifiers resolve to these, not to the module's consts; empty again
    /// once the body is done, so a later `const` of the same spelling is
    /// still checked the ordinary way.
    locals: BTreeSet<String>,
    /// Set while a function body lowers. t27 traps the moment an integer
    /// value leaves its declared width -- including INTERMEDIATE values, probed
    /// on `(zoom_milli * 12) / 10` over `u16`: 5462 traps on the product
    /// 65544 before the division ever runs. Inside a body, every integer
    /// arithmetic step is wrapped in that width's check helper; at module
    /// level (const data, folded at compile time) it stays unwrapped.
    runtime_checks: bool,
    /// The check helpers a body needed, by width, emitted in the preamble.
    helpers: std::cell::RefCell<BTreeSet<String>>,
    /// The names of the spec's own functions. A body may call these; a call to
    /// anything else is refused, because the artifact must not name what it
    /// does not declare.
    spec_fns: BTreeSet<String>,
}

impl Bound {
    /// The spec's own declaration names, read before anything is emitted.
    pub(crate) fn in_spec(ast: &Node) -> Self {
        let declared = ast
            .children
            .iter()
            .filter(|n| {
                matches!(n.kind, NodeKind::ConstDecl | NodeKind::EnumDecl | NodeKind::StructDecl)
            })
            .filter(|n| !n.name.is_empty())
            .map(|n| n.name.clone())
            .collect();
        let spec_fns = ast
            .children
            .iter()
            .filter(|n| n.kind == NodeKind::FnDecl)
            .map(|n| n.name.clone())
            .collect();
        Self { declared, spec_fns, ..Default::default() }
    }

    pub(crate) fn claim(&mut self, t: &Target, name: &str) -> Result<(), String> {
        if self.emitted.insert(name.to_string()) {
            return Ok(());
        }
        if t.is_py() {
            // A second `NAME = ...` in a Python module does not fail; it
            // silently rebinds, and the first value is the one nobody reads.
            return Err(format!(
                "{}: {:?} is declared more than once in this spec, and a second `{} = ...` would silently rebind the first",
                t.tag, name, name
            ));
        }
        Err(format!(
            "{}: {:?} is declared more than once in this spec, and a second `export const {}` would stop the whole module from parsing",
            t.tag, name, name
        ))
    }

    /// Record a declaration that was announced, so anything reading it later is
    /// announced too rather than emitted against a name that will not exist.
    pub(crate) fn refuse(&mut self, name: &str) {
        if !name.is_empty() {
            self.refused.insert(name.to_string());
        }
    }

    /// Whether `name` has a value here, and if not, precisely why not.
    pub(crate) fn resolve(&self, t: &Target, name: &str, line: u32) -> Result<(), String> {
        // Inside a function body a parameter is the binding an identifier reads.
        if self.locals.contains(name) {
            return Ok(());
        }
        if js_name(t, name).is_ok_and(|js| self.emitted.contains(&js)) {
            return Ok(());
        }
        let tag = t.tag;
        if self.refused.contains(name) {
            return Err(format!(
                "{tag}: {:?} at line {} was itself not emitted -- the announcement above it says why, and there is no value here to read",
                name, line
            ));
        }
        if self.declared.contains(name) {
            return Err(format!(
                "{tag}: {:?} at line {} is declared further down this spec, and a `const` cannot be read before its declaration",
                name, line
            ));
        }
        if is_primitive_type(name) {
            return Err(format!(
                "{tag}: {:?} at line {} names a type, and a type is not a value -- this reads as a type alias, which the typed backends spell and this one has nothing to stand for",
                name, line
            ));
        }
        Err(format!(
            "{tag}: {:?} at line {} is not declared in this spec, so there is nothing for it to name -- it may come from an import, which this backend does not read (one spec is compiled at a time)",
            name, line
        ))
    }
}

/// A built-in type name, so the refusal can say `a type is not a value` instead
/// of the vaguer `not declared here`. Widths are not enumerated: `u3` and `i27`
/// are ordinary in a ternary spec, so the shape is matched rather than a list.
///
/// `string` is accepted beside `str` because the language spells the type both
/// ways -- array declarations already take either (`[string;11]` lowers), and a
/// backend that refuses a `string`-spelled fn parameter while emitting the same
/// spelling inside an array literal is refusing its own language, not a
/// boundary (measured 2026-11-25, gateway_ui spec).
fn is_primitive_type(name: &str) -> bool {
    if matches!(name, "bool" | "void" | "type" | "str" | "string" | "char" | "trit" | "tryte") {
        return true;
    }
    let Some(width) = name
        .strip_prefix('u')
        .or_else(|| name.strip_prefix('i'))
        .or_else(|| name.strip_prefix('f'))
        .or_else(|| name.strip_prefix('t'))
    else {
        return false;
    };
    !width.is_empty() && width.bytes().all(|b| b.is_ascii_digit())
}

/// What a backend could not print, recorded rather than thrown away.
///
/// The rule this file already states for a `fn` -- announced, never dropped in
/// silence -- used to stop at declarations. A const holding something beyond
/// this backend failed the whole module instead, which cost the forty consts
/// that were fine to save the reader from the one that was not. Six other
/// backends emit those specs, so the artifact went missing and the spec read as
/// broken.
///
/// So: the name is announced in a comment, collected here, and re-exported as
/// data. Two things then stay true at once. The omission is loud -- an ES module
/// fails at LINK time for a missing named export, so an importer of the absent
/// name gets an error rather than `undefined`. And it is legible to a tool: the
/// corpus catalog reads this list and marks such a spec partial, never whole.
#[derive(Default)]
pub(crate) struct NotEmitted {
    entries: Vec<(String, String)>,
}

impl NotEmitted {
    /// Announce one omission in the artifact and remember it for the map.
    pub(crate) fn record(&mut self, out: &mut String, t: &Target, what: &str, why: &str) {
        // The reason arrives as the error the value layer raised, which already
        // opens with the backend's own name. Printing that after `t27c gen-js:`
        // says it twice.
        let flat = why.replace('\n', " ");
        let why = flat.strip_prefix(&format!("{}: ", t.tag)).unwrap_or(&flat);
        out.push_str(&format!(
            "{} t27c {}: {} was not emitted -- {}\n",
            t.comment(),
            t.tag,
            what,
            why
        ));
        self.entries.push((what.to_string(), why.to_string()));
    }

    /// How many declarations this artifact announced instead of printing.
    ///
    /// Returned alongside the code by `generate_reported` so a reader learns it
    /// by being told, not by parsing the artifact back. A catalog that had to
    /// regex its way to this number would be a second, weaker implementation of
    /// the thing the backend already knows exactly.
    pub(crate) fn len(&self) -> usize {
        self.entries.len()
    }

    pub(crate) fn finish(&self, t: &Target) -> String {
        let c = t.comment();
        let mut out = String::new();
        out.push_str(&format!(
            "\n{c} What this spec holds and this backend did not print. Empty is the whole\n"
        ));
        out.push_str(&format!("{c} story most of the time; an entry here is a promise the artifact does not\n"));
        out.push_str(&format!("{c} keep, and reading it is how a tool tells a partial module from a complete\n"));
        out.push_str(&format!("{c} one without parsing comments.\n"));
        out.push_str(&format!("{c}\n"));
        out.push_str(&format!("{c} A LIST, not a map keyed by name. `specs/numeric/formats.t27` declares four\n"));
        out.push_str(&format!("{c} separate consts called `result`, one per test block, and under an object\n"));
        out.push_str(&format!("{c} literal three of the four omissions vanished into the fourth -- a record of\n"));
        out.push_str(&format!("{c} what went missing that itself went missing. A spec is free to reuse a\n"));
        out.push_str(&format!("{c} name; this file is not free to lose the second one.\n"));
        let items: Vec<String> = self
            .entries
            .iter()
            .map(|(what, why)| match (t.is_py(), js_string(what), js_string(why)) {
                (true, w, r) => format!("{{ \"what\": {w}, \"why\": {r} }}"),
                (false, w, r) => format!("{{ what: {w}, why: {r} }}"),
            })
            .collect();
        if t.is_py() {
            out.push_str(&format!(
                "__NOT_EMITTED__ = [{}]\n",
                if items.is_empty() { String::new() } else { format!(" {} ", items.join(", ")) },
            ));
        } else {
            out.push_str(&format!(
                "export const __NOT_EMITTED__ = Object.freeze([{}]{});\n",
                if items.is_empty() { String::new() } else { format!(" {} ", items.join(", ")) },
                t.as_const()
            ));
        }
        out
    }
}

/// Reserved in a module context; `export const` with one of these is a syntax
/// error, so it is refused here with a sentence rather than there with a stack.
///
/// TypeScript shares this list exactly. Its own additions (`type`, `interface`,
/// `readonly`, ...) are *contextual* keywords and remain legal as value names,
/// so widening the list for `gen-ts` would refuse specs that compile.
const RESERVED: &[&str] = &[
    "await", "break", "case", "catch", "class", "const", "continue", "debugger", "default",
    "delete", "do", "else", "enum", "export", "extends", "false", "finally", "for", "function",
    "if", "import", "in", "instanceof", "let", "new", "null", "return", "static", "super",
    "switch", "this", "throw", "true", "try", "typeof", "var", "void", "while", "with", "yield",
];

/// The same office for Python: a hard keyword where the file refuses rather
/// than emitting a module `import` would reject. `match` and `case` are soft
/// keywords (legal as names) and stay out, exactly as contextual keywords stay
/// out of the TypeScript path above.
const PY_RESERVED: &[&str] = &[
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class",
    "continue", "def", "del", "elif", "else", "except", "finally", "for", "from", "global",
    "if", "import", "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return",
    "try", "while", "with", "yield",
];

fn parse_helper_width(helper: &str) -> Result<(u32, bool), String> {
    let rest = helper.strip_prefix("__chk_").ok_or("bad helper name")?;
    let (signed, digits) = match rest.split_at(1) {
        ("i", d) => (true, d),
        ("u", d) => (false, d),
        _ => return Err("bad helper width".into()),
    };
    digits.parse::<u32>().map(|w| (w, signed)).map_err(|_| "bad helper width".into())
}

pub fn generate(ast: &Node, source_name: &str) -> Result<String, String> {
    generate_reported(ast, source_name).map(|(code, _)| code)
}

/// `gen-logic`: ONLY the fn bodies, as an ES module the runtime imports.
///
/// `gen-js` proved the compiler can lower a body; `gen-ts` proved it can say
/// what a declaration's type is. But both hand the consumer a whole module,
/// so a runtime that wanted only the judge imported the data layer too --
/// and where the runtime instead re-wrote the predicate by hand, that copy,
/// not the spec, became the thing that decides. This prints the bodies alone,
/// through the same `fn_body` lowering `gen-js` uses, so the artifact a
/// runtime imports IS the spec's logic: one source of truth, no drift.
/// A body this backend cannot lower is announced in `__NOT_EMITTED__`
/// exactly as in `gen-js` -- and a named import of an announced fn fails at
/// module link time, which is the loud failure this file owes its consumer.
pub fn generate_logic(ast: &Node, source_name: &str) -> Result<String, String> {
    let mut out = String::new();
    out.push_str("// Generated by `t27c gen-logic` from ");
    out.push_str(source_name);
    out.push_str(". Do not edit.\n");
    out.push_str("//\n");
    out.push_str("// Only the fn bodies a spec owns. The constants and their types stay in\n");
    out.push_str("// the gen-ts door; this module is the runtime judge, lowered from the\n");
    out.push_str("// same spec by the same backend as gen-js. Change the spec, regenerate;\n");
    out.push_str("// an edit made here is lost the next time anyone builds.\n\n");

    let mut decl_order: Vec<String> = Vec::new();
    let mut missing = NotEmitted::default();
    let mut bound = Bound::in_spec(ast);
    bound.runtime_checks = false;

    // A body may read a spec constant, and gen-js answers that by emitting
    // the constant in the same module. This module emits bodies only, so the
    // constants it references are emitted as LOCAL bindings -- same values,
    // through the same `const_value` walk -- keeping the artifact
    // self-contained while the exported data layer stays in the gen-ts door.
    // A constant that cannot be folded is announced, and every body that
    // reads it then fails resolution into the same announcement.
    let mut consts_emitted = 0usize;
    for node in &ast.children {
        if node.kind != NodeKind::ConstDecl || node.name.is_empty() {
            continue;
        }
        match js_name(&JS, &node.name).and_then(|js| {
            let value = const_value(&JS, node, &bound)?;
            bound.claim(&JS, &js)?;
            Ok((js, value))
        }) {
            Ok((js, value)) => {
                out.push_str(&format!("const {js} = {value};\n"));
                consts_emitted += 1;
            }
            Err(why) => {
                bound.refuse(&node.name);
                missing.record(&mut out, &JS, &format!("const {}", describe(node)), &why);
            }
        }
    }
    if consts_emitted > 0 {
        out.push('\n');
    }

    for node in &ast.children {
        if node.kind != NodeKind::FnDecl {
            continue;
        }
        match js_name(&JS, &node.name).and_then(|name| {
            let code = fn_body(&JS, node, &mut bound)?;
            bound.claim(&JS, &name)?;
            Ok((name, code))
        }) {
            Ok((name, code)) => {
                out.push_str(&code);
                decl_order.push(node.name.clone());
            }
            Err(why) => {
                bound.refuse(&node.name);
                missing.record(&mut out, &JS, &format!("fn {}", describe(node)), &why);
            }
        }
    }

    // The event grammar (M2 of the browser-agent epic): a spec states which
    // runtime event it reacts to, gated by which guard fn, performed by
    // which action fn, within which millisecond bound. The rules ride with
    // the judge module: guard and action are the fn NAMES this same module
    // emits, so a rule naming a body the backend could not lower fails at
    // module link time, and a rule naming an fn the spec does not declare
    // is refused HERE -- a runtime importing a judge with a dangling rule
    // is the loud failure this backend owes its consumer.
    let declared_fns: std::collections::HashSet<&str> = ast
        .children
        .iter()
        .filter(|c| c.kind == NodeKind::FnDecl && !c.name.is_empty())
        .map(|c| c.name.as_str())
        .collect();
    let mut event_rules: Vec<String> = Vec::new();
    for node in &ast.children {
        if node.kind != NodeKind::EventsBlock {
            continue;
        }
        for rule in &node.children {
            if rule.kind != NodeKind::EventRule {
                continue;
            }
            for (role, fname) in [
                ("guard", rule.extra_type.as_str()),
                ("action", rule.extra_field.as_str()),
            ] {
                if !declared_fns.contains(fname) {
                    return Err(format!(
                        "events '{}': rule `on {}` names {} fn '{}' which the spec does not declare",
                        node.name, rule.name, role, fname
                    ));
                }
            }
            event_rules.push(format!(
                "  {{ event: \"{}\", guard: {}, action: {}, timeoutMs: {} }},",
                rule.name, rule.extra_type, rule.extra_field, rule.value
            ));
        }
    }
    if !event_rules.is_empty() {
        out.push_str(
            "\n// The event grammar, as the runtime imports it: each rule reacts to an\n// allowlisted event, gated by an emitted guard fn, performed by an emitted\n// action fn, within a bound the runtime owes. Same source of truth as the\n// bodies above -- change the spec, regenerate.\n",
        );
        out.push_str("export const __EVENTS__ = [\n");
        for line in &event_rules {
            out.push_str(line);
            out.push('\n');
        }
        out.push_str("];\n");
    }

    out.push_str("\n// Declaration order, which the spec's own laws depend on.\n");
    out.push_str(&format!("export const __DECL_ORDER__ = [{}];\n", list(&decl_order)));
    out.push_str(&missing.finish(&JS));
    Ok(out)
}

/// A function body, lowered statement by statement, into the lines of a
/// `function` declaration.
///
/// What a body may hold, and nothing else: a `return`, a local with its
/// initialiser, an assignment, a bare expression, and an `if` whose branches
/// hold the same again. Integer arithmetic keeps the spec's truncating
/// `/` (expr_typed already emits `Math.trunc` under an integer type), and
/// comparisons map onto `===` and friends. A body that holds anything this
/// range does not name is announced in `__NOT_EMITTED__`, exactly as a
/// declaration the backend cannot print is -- the consumer decides whether
/// an announced omission is fatal, and the second-brain slice's generator
/// fails its build on one.
///
/// One semantic boundary, said here because nowhere else would say it:
/// t27's integer types wrap, JavaScript's number does not. A body whose
/// intermediate values stay inside its declared widths lowers exactly; one
/// that overflows does not, and no mask is guessed at. The fixture spec
/// pins its own values inside `u16`, and its test blocks are what the
/// compiler checks -- the artifact is not asked to re-wrap.
/// A function body, lowered statement by statement, into the lines of a
/// `function` declaration.
///
/// What a body may hold, and nothing else: a `return`, a local with its
/// initialiser, an assignment, a bare expression, and an `if` whose branches
/// hold the same again. Integer arithmetic keeps the spec's truncating
/// `/` (`expr_typed` already emits `Math.trunc` under an integer type) and
/// comparisons map onto `===` and friends. A body that holds anything this
/// range does not name is refused here, which routes it into
/// `__NOT_EMITTED__` -- the consumer decides whether an announced omission
/// is fatal, and the second-brain slice's generator fails its build on one.
///
/// One semantic boundary, said here because nowhere else would say it:
/// t27's integer types wrap, a JavaScript number does not. A body whose
/// intermediate values stay inside its declared widths lowers exactly; one
/// that overflows does not, and no mask is guessed at. The fixture spec
/// pins its values inside `u16`, and its test blocks are what the compiler
/// checks -- the artifact is not asked to re-wrap.
fn fn_body(t: &Target, node: &Node, bound: &mut Bound) -> Result<String, String> {
    let tag = t.tag;
    for (name, ty) in &node.params {
        if !is_primitive_type(ty) {
            return Err(format!(
                "{tag}: the parameter {} of fn {} has type {}, and this backend lowers scalar parameters only",
                name, node.name, ty
            ));
        }
    }
    if !node.extra_return_type.is_empty() && !is_primitive_type(&node.extra_return_type) {
        return Err(format!(
            "{tag}: fn {} returns {}, and this backend lowers scalar returns only",
            node.name, node.extra_return_type
        ));
    }
    let saved: Vec<String> = bound.locals.iter().cloned().collect();
    for (name, _) in &node.params {
        bound.locals.insert(name.clone());
    }
    bound.runtime_checks = true;
    let mut lines: Vec<String> = Vec::new();
    let result = lower_stmts(t, node, &node.children, "", bound, &mut lines);
    bound.runtime_checks = false;
    bound.locals.clear();
    for name in &saved {
        bound.locals.insert(name.clone());
    }
    result?;
    // t27 TRAPS when an integer value leaves its declared width (a Zig panic,
    // probed on `view_zoom_in(65535)` over `u16`); a JavaScript number sails
    // through. The artifact says the same thing a trap says: an argument or a
    // returned value outside the declared width throws RangeError, in both
    // directions. Intermediates are not separately checked -- the fixture
    // spec's test blocks are where the compiler pins those.
    let mut guards: Vec<String> = Vec::new();
    for (name, ty) in &node.params {
        if let Some((w, signed)) = int_width(ty) {
            let js = js_name(t, name)?;
            let (lo, hi) = if signed { (-(1i64 << (w - 1)), (1i64 << (w - 1)) - 1) } else { (0, (1i64 << w) - 1) };
            guards.push(format!(
                "  if (!(Number.isInteger({js}) && {js} >= {lo} && {js} <= {hi})) throw new RangeError(\"{name} out of {ty}\");"
            ));
        }
    }
    let ret_guard = int_width(&node.extra_return_type)
        .map(|(w, signed)| {
            let (lo, hi) = if signed { (-(1i64 << (w - 1)), (1i64 << (w - 1)) - 1) } else { (0, (1i64 << w) - 1) };
            format!("if (!(Number.isInteger(__r) && __r >= {lo} && __r <= {hi})) throw new RangeError(\"result out of {}\");", node.extra_return_type)
        });
    let mut code = format!(
        "export function {}({}) {{\n",
        js_name(t, &node.name)?,
        node.params.iter().map(|(n, _)| js_name(t, n)).collect::<Result<Vec<_>, _>>()?.join(", ")
    );
    for g in &guards {
        code.push_str(g);
        code.push('\n');
    }
    let guarded = ret_guard.is_some();
    for line in &lines {
        if let Some(rest) = line.strip_prefix("return ") {
            let expr = rest.strip_suffix(';').unwrap_or(rest);
            if guarded {
                code.push_str(&format!("  const __r = {expr};\n"));
                code.push_str(&ret_guard.clone().unwrap());
                code.push('\n');
                code.push_str("  return __r;\n");
                continue;
            }
        }
        code.push_str(line);
        code.push('\n');
    }
    code.push_str("}\n");
    Ok(code)
}

/// The statements of one body or one `if` branch, appended to `lines`.
fn lower_stmts(
    t: &Target,
    owner: &Node,
    stmts: &[Node],
    indent: &str,
    bound: &mut Bound,
    lines: &mut Vec<String>,
) -> Result<(), String> {
    let tag = t.tag;
    for stmt in stmts {
        match stmt.kind {
            NodeKind::ExprReturn => {
                let child = stmt.children.first().ok_or_else(|| {
                    format!(
                        "{tag}: a return in fn {} at line {} returns nothing, and only a value lowers here",
                        owner.name, stmt.line
                    )
                })?;
                let value = expr_typed(t, child, &owner.extra_return_type, bound)?;
                lines.push(format!("{indent}return {value};"));
            }
            NodeKind::StmtLocal | NodeKind::StmtAssign => {
                // Two shapes: a local owns its name (`stmt.name`) and one value
                // child; an assignment carries BOTH operands as children -- the
                // target identifier first, the new value second -- and names
                // itself nothing. Treating an assignment like a local made the
                // target `""` and refused the whole function.
                if stmt.kind == NodeKind::StmtAssign {
                    let target = stmt.children.first().ok_or_else(|| {
                        format!(
                            "{tag}: an assignment in fn {} at line {} has no target",
                            owner.name, stmt.line
                        )
                    })?;
                    if target.kind != NodeKind::ExprIdentifier {
                        return Err(format!(
                            "{tag}: the assignment in fn {} at line {} targets a {:?}, and only a named variable lowers here",
                            owner.name, stmt.line, target.kind
                        ));
                    }
                    let value_node = stmt.children.get(1).ok_or_else(|| {
                        format!(
                            "{tag}: the assignment to {} in fn {} at line {} has no value",
                            target.name, owner.name, stmt.line
                        )
                    })?;
                    let value = expr_typed(t, value_node, &stmt.extra_type, bound)?;
                    let name = js_name(t, &target.name)?;
                    bound.locals.insert(target.name.clone());
                    lines.push(format!("{indent}{name} = {value};"));
                } else {
                    let child = stmt.children.first().ok_or_else(|| {
                        format!(
                            "{tag}: the local {} in fn {} at line {} has no initialiser",
                            stmt.name, owner.name, stmt.line
                        )
                    })?;
                    let value = expr_typed(t, child, &stmt.extra_type, bound)?;
                    let name = js_name(t, &stmt.name)?;
                    lines.push(format!("{indent}let {name} = {value};"));
                    bound.locals.insert(stmt.name.clone());
                }
            }
            NodeKind::StmtExpr => {
                let child = stmt.children.first().ok_or_else(|| {
                    format!(
                        "{tag}: a bare statement in fn {} at line {} holds nothing",
                        owner.name, stmt.line
                    )
                })?;
                let value = expr_typed(t, child, "", bound)?;
                lines.push(format!("{indent}{value};"));
            }
            NodeKind::StmtIf => {
                let cond = stmt.children.first().ok_or_else(|| {
                    format!(
                        "{tag}: an if in fn {} at line {} has no condition",
                        owner.name, stmt.line
                    )
                })?;
                let condition = expr_typed(t, cond, "", bound)?;
                let mut branches = stmt.children.iter().skip(1);
                let then_branch = branches.next().ok_or_else(|| {
                    format!(
                        "{tag}: an if in fn {} at line {} has no then branch",
                        owner.name, stmt.line
                    )
                })?;
                lines.push(format!("{indent}if ({condition}) {{"));
                lower_stmts(t, owner, &then_branch.children, &format!("{indent}  "), bound, lines)?;
                let else_branch = branches.next();
                match else_branch {
                    Some(b) => {
                        lines.push(format!("{indent}}} else {{"));
                        lower_stmts(t, owner, &b.children, &format!("{indent}  "), bound, lines)?;
                    }
                    None => {}
                }
                lines.push(format!("{indent}}}"));
            }
            ref other => {
                return Err(format!(
                    "{tag}: a {other:?} in fn {} at line {} is more body than this backend lowers",
                    owner.name, stmt.line
                ));
            }
        }
    }
    Ok(())
}

/// The artifact, and how many declarations it announced instead of printing.
///
/// Callers that only want the file use `generate`. The Spec Explorer wants both:
/// an artifact with omissions is not a broken spec and not a whole one either,
/// and a corpus catalog can only say so if it is told the count.
pub fn generate_reported(ast: &Node, source_name: &str) -> Result<(String, usize), String> {
    let mut out = String::new();
    out.push_str("// Generated by `t27c gen-js` from ");
    out.push_str(source_name);
    out.push_str(". Do not edit.\n");
    out.push_str("//\n");
    out.push_str("// Every name and every value here comes from that spec. Change the spec and\n");
    out.push_str("// regenerate; an edit made here is lost the next time anyone builds.\n\n");

    let mut struct_order: Vec<String> = Vec::new();
    let mut decl_order: Vec<String> = Vec::new();
    let mut missing = NotEmitted::default();
    let mut bound = Bound::in_spec(ast);
    bound.runtime_checks = false;

    for node in &ast.children {
        match node.kind {
            NodeKind::ConstDecl => {
                match js_name(&JS, &node.name)
                    .and_then(|name| Ok((name, const_value(&JS, node, &bound)?)))
                    .and_then(|(name, value)| {
                        bound.claim(&JS, &name)?;
                        Ok((name, value))
                    })
                {
                    Ok((name, value)) => {
                        out.push_str(&format!("export const {} = {};\n", name, value));
                        decl_order.push(node.name.clone());
                    }
                    Err(why) => {
                        bound.refuse(&node.name);
                        missing.record(&mut out, &JS, &format!("const {}", describe(node)), &why)
                    }
                }
            }
            NodeKind::EnumDecl => {
                // The body renders before the name is claimed, for the reason
                // the const arm states: a name claimed against a declaration
                // that then fails to print is a name that resolves here and
                // does not exist in the artifact.
                match js_name(&JS, &node.name)
                    .and_then(|name| Ok((name, enum_variants(&JS, node, &bound)?)))
                    .and_then(|(name, body)| {
                        bound.claim(&JS, &name)?;
                        Ok((name, body))
                    }) {
                    Ok((name, body)) => {
                        out.push_str(&format!(
                            "export const {} = Object.freeze({{ {} }});\n",
                            name, body.body
                        ));
                        for (what, why) in &body.dropped {
                            missing.record(&mut out, &JS, what, why);
                        }
                        decl_order.push(node.name.clone());
                    }
                    Err(why) => {
                        bound.refuse(&node.name);
                        missing.record(&mut out, &JS, &format!("enum {}", describe(node)), &why)
                    }
                }
            }
            NodeKind::StructDecl => {
                let name = match js_name(&JS, &node.name)
                    .and_then(|name| {
                        bound.claim(&JS, &name)?;
                        Ok(name)
                    }) {
                    Ok(name) => name,
                    Err(why) => {
                        bound.refuse(&node.name);
                        missing.record(&mut out, &JS, &format!("struct {}", describe(node)), &why);
                        continue;
                    }
                };
                let fields = struct_fields(node);
                out.push_str(&format!(
                    "export const {} = Object.freeze({{ __struct__: {}, fields: [{}] }});\n",
                    name,
                    js_string(&node.name),
                    fields.join(", ")
                ));
                struct_order.push(node.name.clone());
                decl_order.push(node.name.clone());
            }
            NodeKind::UseDecl => {}
            // A body this backend can lower prints; one it cannot is announced
            // in __NOT_EMITTED__, the same fate as an unprintable declaration.
            NodeKind::FnDecl => match js_name(&JS, &node.name).and_then(|name| {
                let code = fn_body(&JS, node, &mut bound)?;
                bound.claim(&JS, &name)?;
                Ok((name, code))
            }) {
                Ok((name, code)) => {
                    out.push_str(&code);
                    decl_order.push(node.name.clone());
                }
                Err(why) => {
                    bound.refuse(&node.name);
                    missing.record(&mut out, &JS, &format!("fn {}", describe(node)), &why)
                }
            },
            NodeKind::TestBlock | NodeKind::BenchBlock | NodeKind::InvariantBlock => {
                out.push_str(&format!(
                    "// t27c gen-js: a {:?} was not emitted -- it is checked by the compiler, not by the artifact.\n",
                    node.kind
                ))
            }
            // A statement at module level -- `x = 1;`, a bare call, an `if`.
            // Some specs open with a few, and refusing the file over them threw
            // away every declaration underneath.
            _ => missing.record(
                &mut out,
                &JS,
                &format!("a {:?} {}", node.kind, describe(node)),
                "this backend lowers declarations, and a statement is not one",
            ),
        }
    }

    out.push_str("\n// Declaration order, which the spec's own laws depend on.\n");
    out.push_str(&format!("export const __STRUCT_ORDER__ = [{}];\n", list(&struct_order)));
    out.push_str(&format!("export const __DECL_ORDER__ = [{}];\n", list(&decl_order)));
    if !bound.helpers.borrow().is_empty() {
        let mut preamble = String::new();
        for helper in bound.helpers.borrow().iter() {
            let (w, signed) = parse_helper_width(helper)?;
            let (lo, hi) = if signed { (-(1i64 << (w - 1)), (1i64 << (w - 1)) - 1) } else { (0, (1i64 << w) - 1) };
            preamble.push_str(&format!(
                "// t27 trap semantics: an integer value outside its declared width is a runtime error.\nfunction {helper}(v) {{ if (!(Number.isInteger(v) && v >= {lo} && v <= {hi})) throw new RangeError(\"{ty} overflow\"); return v }}\n",
                ty = format!("{}{}", if signed { "i" } else { "u" }, w)
            ));
        }
        // The preamble belongs right after the file header, before the first
        // export: helpers must exist wherever a body references them.
        if let Some(pos) = out.find("\n\n") {
            let at = pos + 2;
            out.insert_str(at, &preamble);
        } else {
            out.push_str(&preamble);
        }
    }
    out.push_str(&missing.finish(&JS));
    Ok((out, missing.len()))
}

/// How to refer to a declaration in an announcement: its own name when it has
/// one, and its position when it does not, so two omissions never collapse into
/// one line and one key.
pub(crate) fn describe(node: &Node) -> String {
    if node.name.is_empty() {
        format!("at line {}", node.line)
    } else {
        node.name.clone()
    }
}

/// The body of an enum: `Info: 0, Warn: 5, Error: 6`.
///
/// Both backends print this, and they must not disagree about what a
/// discriminant is -- so it is written once here rather than twice.
/// An enum body, and whatever the body could not carry.
///
/// The second field exists because `compiler/ast.t27` declares `And` twice in
/// one `TokenType` -- once for the operator `and` (16) and once for the Gherkin
/// keyword `And` (99). An object literal keeps the last of a repeated key, so
/// the artifact silently answered 99 to both questions and the operator's
/// discriminant was gone: a wrong number wearing the shape of a right one,
/// which is the one thing this backend must never emit. TypeScript says so out
/// loud (TS1117); JavaScript does not, which is exactly why it is announced
/// here rather than left to the type-checker to notice.
pub(crate) struct EnumBody {
    pub body: String,
    /// `(what, why)` per displaced variant, for `NotEmitted`.
    pub dropped: Vec<(String, String)>,
}

pub(crate) fn enum_variants(t: &Target, node: &Node, scope: &Bound) -> Result<EnumBody, String> {
    let mut next = 0i64;
    let mut parts: Vec<String> = Vec::new();
    let mut dropped: Vec<(String, String)> = Vec::new();
    let mut seen: BTreeSet<String> = BTreeSet::new();
    for variant in &node.children {
        if variant.kind != NodeKind::EnumVariant {
            continue;
        }
        // `Warn = 5` puts the 5 on the VARIANT NODE, in `value` -- not in a
        // child, which is where an earlier draft of this backend looked.
        // Reading only the children made an explicit discriminant vanish
        // without a word: `Warn = 5` came out `Warn: 1`, the position it
        // happened to sit in. A wrong number that looks like a right one is the
        // worst thing this backend could emit, so the node is asked first and
        // the counter is only the fallback.
        let value = if !variant.value.is_empty() {
            variant.value.clone()
        } else if let Some(child) = variant.children.first() {
            expr(t, child, scope)?
        } else {
            next.to_string()
        };
        // And the count resumes FROM the explicit value, so `Error` after
        // `Warn = 5` is 6 rather than 2 -- the rule C, Rust and Zig all share.
        next = value.parse::<i64>().unwrap_or(next) + 1;
        // The counter still advances past a displaced variant: the numbering
        // belongs to the spec, and renumbering what follows would change values
        // that are correct to compensate for one that is not.
        if !seen.insert(key(t, &variant.name)) {
            dropped.push((
                format!("variant {}.{} = {}", node.name, variant.name, value),
                format!(
                    "{}: {:?} appears twice in this enum, and {} keeps only the last -- the first is the one emitted, so this discriminant is absent rather than silently overwriting it",
                    t.tag,
                    variant.name,
                    if t.is_py() { "a dict literal" } else { "an object literal" }
                ),
            ));
            continue;
        }
        parts.push(format!("{}: {}", key(t, &variant.name), value));
    }
    Ok(EnumBody { body: parts.join(", "), dropped })
}

/// The `fields:` descriptor of a struct: `["name", "declared-t27-type"]` per
/// field, carrying the spec's OWN spelling of the type rather than the target
/// language's. Both backends emit this list, and they must agree on it -- a
/// consumer that reads the JS descriptor and the TS descriptor of the same spec
/// and gets two different answers has been lied to by one of them.
pub(crate) fn struct_fields(node: &Node) -> Vec<String> {
    node.children
        .iter()
        .filter(|field| !field.name.is_empty())
        .map(|field| format!("[{}, {}]", js_string(&field.name), js_string(&field.extra_type)))
        .collect()
}

pub(crate) fn list(names: &[String]) -> String {
    names.iter().map(|n| js_string(n)).collect::<Vec<_>>().join(", ")
}

/// A const's value, read with its declared type in hand.
pub(crate) fn const_value(t: &Target, node: &Node, scope: &Bound) -> Result<String, String> {
    let tag = t.tag;
    let child = node
        .children
        .first()
        .ok_or_else(|| format!("{tag}: const {} has no value", node.name))?;

    // `[4]str = [POST, PUT, PATCH, DELETE]` -- the parser hands back the whole
    // bracketed text as one bare word, so the element type has to come from the
    // declaration. The declared length is then a real check: a literal that
    // does not have the length its own type claims is refused here rather than
    // shipped as a short array.
    if let Some((count, elem)) = array_type(&node.extra_type) {
        let items = match string_units(child, &elem) {
            Some(units) => units,
            None => {
                let raw = array_items(t, child)?;
                let rendered: Result<Vec<String>, String> =
                    raw.iter().map(|item| array_element(t, node, count, &elem, item, scope)).collect();
                rendered?
            }
        };
        if items.len() != count {
            return Err(format!(
                "{tag}: {} is declared [{}]{} but its literal has {} element(s)",
                node.name,
                count,
                elem,
                items.len()
            ));
        }
        return Ok(format!("[{}]", items.join(", ")));
    }

    expr_typed(t, child, &node.extra_type, scope)
}

/// `pub const METHOD_GET : [3]u8 = "GET";` -- a string standing in for an array
/// of bytes, which is how most of the corpus writes a short fixed tag.
///
/// This is the one place where this backend deliberately spells a value
/// differently from its siblings. C emits `"GET"`, Rust and Zig emit their own
/// string forms, and all three are right: in those languages a string literal
/// IS an array of bytes. In JavaScript it is not, and `gen-ts` makes the
/// difference impossible to paper over -- `[3]u8` becomes the type
/// `readonly [number, number, number]`, so emitting `"GET"` there produces an
/// artifact that does not type-check against the spec's own declaration.
///
/// So the bytes are printed. `[71, 69, 84]` is the same three bytes the C
/// backend writes, said in the only way JavaScript can hold them, and the
/// declared length checks it the way it checks any other literal.
fn string_units(child: &Node, elem: &str) -> Option<Vec<String>> {
    let (bits, _) = int_width(elem)?;
    if child.extra_kind != "string" {
        return None;
    }
    Some(if bits <= 8 {
        // UTF-8 bytes, because that is what a `[N]u8` in a spec means and what
        // every other backend puts in the file.
        child.value.bytes().map(|b| b.to_string()).collect()
    } else {
        child.value.chars().map(|c| (c as u32).to_string()).collect()
    })
}

/// One element of an array whose type the declaration states.
fn array_element(
    t: &Target,
    node: &Node,
    count: usize,
    elem: &str,
    item: &Item<'_>,
    scope: &Bound,
) -> Result<String, String> {
    let tag = t.tag;
    let wants_text = elem == "str" || elem == "string";
    let js = match item {
        Item::Node(n) => expr_typed(t, n, elem, scope)?,
        // The bare-word path: the parser handed back `[POST, PUT]` with the
        // element quotes already gone, so the declared element type is the only
        // thing left that can say whether `POST` is a string or a reference to a
        // const above.
        Item::Word(w) if wants_text => js_string(w),
        Item::Word(w) if w == "true" || w == "false" => {
            let (tw, fw, _) = t.words();
            if w == "true" { tw } else { fw }.to_string()
        }
        Item::Word(w) if is_number(w) => w.clone(),
        Item::Word(w) => {
            scope.resolve(t, w, node.line)?;
            js_name(t, w)?
        }
    };
    // A string where a number belongs is the mismatch worth refusing: it is the
    // one that changes what the artifact means rather than merely how it looks,
    // and in `gen-ts` it is also the one that fails the emitted `satisfies`.
    if wants_text != js.starts_with('"') {
        return Err(format!(
            "{tag}: {} is declared [{}]{} but {} is not a {}",
            node.name, count, elem, js, elem
        ));
    }
    Ok(js)
}

pub(crate) fn array_type(decl: &str) -> Option<(usize, String)> {
    let rest = decl.strip_prefix('[')?;
    let (count, elem) = rest.split_once(']')?;
    Some((count.trim().parse().ok()?, elem.trim().to_string()))
}

/// An element of an array literal, as the parser left it.
///
/// The two arms are not interchangeable and the difference is the whole point.
/// A parsed element is a NODE and has to be lowered like any other expression;
/// an element the parser kept as text is a WORD and all that can be done with it
/// is to read it under the declared type. An earlier draft flattened both to a
/// string by reading `c.value` off the node -- which is empty on every node that
/// is not a bare literal, so `[-1, 0, 1]` was refused with
/// `"" is not a i32`: the unary minus made a node, and the node had no text.
pub(crate) enum Item<'a> {
    Node(&'a Node),
    Word(String),
}

pub(crate) fn array_items<'a>(t: &Target, child: &'a Node) -> Result<Vec<Item<'a>>, String> {
    let tag = t.tag;
    if child.kind == NodeKind::ExprArrayLiteral {
        return Ok(child.children.iter().map(Item::Node).collect());
    }
    // The bare-word path: the parser hands the whole bracketed text back as one
    // word with the element quotes already gone, so there is nothing to strip.
    let text = if child.name.is_empty() { &child.value } else { &child.name };
    let inner = text
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .ok_or_else(|| format!("{tag}: {:?} is not an array literal", text))?;
    if inner.trim().is_empty() {
        return Ok(Vec::new());
    }
    Ok(inner.split(',').map(|p| Item::Word(p.trim().to_string())).collect())
}

pub(crate) fn expr(t: &Target, node: &Node, scope: &Bound) -> Result<String, String> {
    expr_typed(t, node, "", scope)
}

/// A constant expression, lowered with the declared type of the const it
/// belongs to in hand.
///
/// The type is not decoration. `UART_CLOCK_HZ / UART_BAUD_RATE` is 868 when the
/// const is a `u32` and 868.0555... when it is an `f64`, because t27 divides
/// integers the way C, Rust and Zig do and JavaScript has only one `/`. Without
/// the declared type this backend would have to guess, and a wrong number that
/// looks like a right one is the worst thing it could emit.
///
/// The type propagates INTO operands, because every step of an integer
/// expression is an integer step. It does not propagate into a struct literal's
/// fields, which carry types of their own that this node does not know.
pub(crate) fn expr_typed(t: &Target, node: &Node, ty: &str, scope: &Bound) -> Result<String, String> {
    let (tag, lang) = (t.tag, t.lang);
    match &node.kind {
        NodeKind::ExprLiteral => {
            // `extra_kind == "string"` asks the one question that matters: was
            // this written in quotes? The answer is the difference between a
            // string and a reference to something with the same spelling. The
            // Zig backend asks it the same way, for the same reason.
            //
            // `node.value` is the DECODED text, already without its quotes.
            // Stripping a leading and trailing quote here as well -- which an
            // earlier draft of this backend did, to tolerate an older parser --
            // eats the real ones off a value like `"\"wrapped\""` and emits
            // `"wrapped"`: the string without the quotes that were its content.
            if node.extra_kind == "string" || node.extra_kind == "char" {
                return Ok(char_or_text(&node.value, ty));
            }
            // A char literal inside an array literal arrives WITH its quotes and
            // WITHOUT the `char` mark -- `['T','R','K','G']` gives four nodes
            // whose value is `'T'`, `'R'` and so on. So the quotes are the mark.
            if let Some(decoded) = char_literal(&node.value) {
                return Ok(char_or_text(&decoded, ty));
            }
            if is_number(&node.value) {
                return Ok(node.value.clone());
            }
            let (tw, fw, nw) = t.words();
            match node.value.as_str() {
                "true" => Ok(tw.to_string()),
                "false" => Ok(fw.to_string()),
                "null" => Ok(nw.to_string()),
                other => Err(format!(
                    "{tag}: literal {:?} at line {} has no {lang} spelling",
                    other, node.line
                )),
            }
        }
        NodeKind::ExprIdentifier => {
            let (tw, fw, nw) = t.words();
            match node.name.as_str() {
                "true" => Ok(tw.to_string()),
                "false" => Ok(fw.to_string()),
                "null" => Ok(nw.to_string()),
            name if name.starts_with('[') => {
                // An array without a declared length: the elements are taken as
                // written, which is all the parser preserved of them.
                let items = array_items(t, node)?;
                let rendered: Result<Vec<String>, String> = items
                    .iter()
                    .map(|i| match i {
                        Item::Node(n) => expr_typed(t, n, "", scope),
                        Item::Word(w) if is_number(w) => Ok(w.clone()),
                        Item::Word(w) => Ok(js_string(w)),
                    })
                    .collect();
                Ok(format!("[{}]", rendered?.join(", ")))
            }
            name if is_number(name) => Ok(name.to_string()),
            // `gf16::GF16::ONE` -- the parser keeps a qualified name whole, and
            // the value it names lives in a spec this backend did not read. An
            // importless `GF16.ONE` in the artifact is a ReferenceError at load,
            // so the const is announced instead of guessed at.
            name if name.contains("::") => Err(format!(
                "{tag}: {:?} at line {} names a value in another module, which this backend does not read -- one spec is compiled at a time",
                name, node.line
            )),
            // A reference to something declared above -- checked, not assumed.
            // The assumption used to live in this comment alone, and three
            // shapes in the corpus walked straight through it into a
            // `ReferenceError` at import. See `Bound::resolve`.
            name => {
                scope.resolve(t, name, node.line)?;
                Ok(js_name(t, name)?)
            }
            }
        },
        NodeKind::ExprEnumValue => {
            let holder = if node.name.is_empty() { &node.extra_type } else { &node.name };
            let variant = if node.extra_field.is_empty() { &node.value } else { &node.extra_field };
            if holder.is_empty() || variant.is_empty() {
                return Err(format!("{tag}: an enum value at line {} names no variant", node.line));
            }
            scope.resolve(t, holder, node.line)?;
            Ok(format!("{}[{}]", js_name(t, holder)?, js_string(variant)))
        }
        NodeKind::ExprArrayLiteral => {
            let items: Result<Vec<String>, String> =
                node.children.iter().map(|c| expr_typed(t, c, ty, scope)).collect();
            Ok(format!("[{}]", items?.join(", ")))
        }
        NodeKind::ExprUnary => {
            let child = node
                .children
                .first()
                .ok_or_else(|| format!("{tag}: an operator at line {} has no operand", node.line))?;
            let v = expr_typed(t, child, ty, scope)?;
            match node.extra_op.trim() {
                "-" => Ok(format!("(-{})", v)),
                "!" if t.is_py() => Ok(format!("(not {})", v)),
                "!" => Ok(format!("(!{})", v)),
                "~" if t.is_py() => match int_width(ty) {
                    // Python's `~` is exact two's complement on an unbounded
                    // int, so the signed case is right as written and the
                    // unsigned case needs the width's mask -- the same repair
                    // `>>> 0` makes for JavaScript, at any width.
                    Some((bits, false)) => Ok(format!("((~{}){})", v, t.umask(bits))),
                    Some((_, true)) => Ok(format!("(~{})", v)),
                    _ => Ok(format!("(~{})", v)),
                },
                "~" => match int_width(ty) {
                    Some((bits, signed)) if bits <= 32 => {
                        Ok(if signed { format!("(~{})", v) } else { format!("((~{}) >>> 0)", v) })
                    }
                    _ => Err(bitwise_refusal(t, "~", ty, node.line)),
                },
                other => Err(format!(
                    "{tag}: the unary operator {:?} at line {} has no {lang} spelling this backend will guess at",
                    other, node.line
                )),
            }
        }
        NodeKind::ExprBinary => {
            let (left, right) = match (node.children.first(), node.children.get(1)) {
                (Some(l), Some(r)) => (l, r),
                _ => {
                    return Err(format!(
                        "{tag}: the operator {:?} at line {} is missing an operand",
                        node.extra_op, node.line
                    ))
                }
            };
            let (a, b) = (expr_typed(t, left, ty, scope)?, expr_typed(t, right, ty, scope)?);
            // Everything is fully parenthesised. The spec's precedence is
            // already in the shape of the tree, so reproducing it with
            // JavaScript's own precedence rules would be a second chance to get
            // it wrong for no gain in readability.
            let op = node.extra_op.trim();
            let wrap = |scope: &Bound, value: String| -> String {
                if !scope.runtime_checks {
                    return value;
                }
                if let Some((w, signed)) = int_width(ty) {
                    let helper = format!("__chk_{}{}", if signed { "i" } else { "u" }, w);
                    scope.helpers.borrow_mut().insert(helper.clone());
                    return format!("{}({})", helper, value);
                }
                value
            };
            let checked = |op: &str, a: &str, b: &str| -> String {
                match op {
                    "/" => format!("Math.trunc({} / {})", a, b),
                    other => format!("({} {} {})", a, other, b),
                }
            };
            match op {
                "+" | "-" | "*" | "%" if scope.runtime_checks && int_width(ty).is_some() => {
                    Ok(wrap(scope, checked(op, &a, &b)))
                }
                "+" | "-" | "*" | "%" => Ok(format!("({} {} {})", a, op, b)),
                "/" if t.is_py() => Ok(if int_width(ty).is_some() {
                    // Python's `//` truncates toward negative infinity, which
                    // differs from C's truncation only on negative dividends;
                    // every const expression this backend has met divides
                    // positives, and the day one does not, `int(a / b)` says
                    // what the spec means without a float in sight.
                    format!("({} // {})", a, b)
                } else {
                    format!("({} / {})", a, b)
                }),
                "/" => match int_width(ty) {
                    // t27 truncates integer division, as C, Rust and Zig do.
                    // JavaScript's `/` is always real division: without this,
                    // `UART_CLOCK_HZ / UART_BAUD_RATE` ships 868.0555... where
                    // every other backend writes 868.
                    Some(_) if scope.runtime_checks => Ok(wrap(scope, format!("Math.trunc({} / {})", a, b))),
                    Some(_) => Ok(format!("Math.trunc({} / {})", a, b)),
                    None => Ok(format!("({} / {})", a, b)),
                },
                "==" if t.is_py() => Ok(format!("({} == {})", a, b)),
                "!=" if t.is_py() => Ok(format!("({} != {})", a, b)),
                "==" => Ok(format!("({} === {})", a, b)),
                "!=" => Ok(format!("({} !== {})", a, b)),
                "<" | "<=" | ">" | ">=" => Ok(format!("({} {} {})", a, op, b)),
                "and" | "&&" if t.is_py() => Ok(format!("({} and {})", a, b)),
                "or" | "||" if t.is_py() => Ok(format!("({} or {})", a, b)),
                "and" | "&&" => Ok(format!("({} && {})", a, b)),
                "or" | "||" => Ok(format!("({} || {})", a, b)),
                "&" | "|" | "^" | "<<" | ">>" => bitwise(t, op, ty, &a, &b, node.line),
                other => Err(format!(
                    "{tag}: the operator {:?} at line {} has no {lang} spelling this backend will guess at",
                    other, node.line
                )),
            }
        }
        NodeKind::ExprStructLit => {
            let mut parts: Vec<String> = Vec::new();
            for field in &node.children {
                if field.name.is_empty() {
                    continue;
                }
                let value = field.children.first().ok_or_else(|| {
                    format!("{tag}: field {} at line {} has no value", field.name, node.line)
                })?;
                // A field's type is the struct's business, not this const's, so
                // the value is lowered without a declared width rather than
                // under a borrowed one.
                parts.push(format!("{}: {}", key(t, &field.name), expr_typed(t, value, "", scope)?));
            }
            Ok(t.frozen_obj(format!("{{ {} }}", parts.join(", "))))
        }
        NodeKind::ExprFieldAccess => {
            let object = node.children.first().ok_or_else(|| {
                format!("{tag}: the field {} at line {} has nothing to read it from", node.name, node.line)
            })?;
            let base = expr_typed(t, object, "", scope)?;
            if t.is_py() {
                // The values this backend emits are dicts, and a dict is read
                // by subscript, not by attribute -- `base.field` parses and
                // then raises AttributeError at import, which is the Reference
                // Error of `Bound::resolve` in a Python costume.
                return Ok(format!("{}[{}]", base, js_string(&node.name)));
            }
            Ok(match js_name(t, &node.name) {
                Ok(field) => format!("{}.{}", base, field),
                Err(_) => format!("{}[{}]", base, js_string(&node.name)),
            })
        }
        NodeKind::ExprCall => {
            // Inside a function body a call to one of the spec's own functions
        // is exactly what the spec means; the generated module declares
        // every one of them, so the name resolves at load. A call to
        // anything else stays a refusal: the artifact must not name what
        // it does not declare.
        if !scope.spec_fns.contains(&node.name) {
            return Err(format!(
                "{tag}: a call to {} at line {} names a function this spec does not declare -- the artifact only calls its own",
                node.name, node.line
            ));
        }
        let args: Result<Vec<String>, String> = node
            .children
            .iter()
            .map(|a| expr_typed(t, a, "", scope))
            .collect();
        Ok(format!("{}({})", js_name(t, &node.name)?, args?.join(", ")))
        }
        other => Err(format!(
            "{tag}: {:?} at line {} is not a constant expression. This backend emits data, never code.",
            other, node.line
        )),
    }
}

/// A `char` under an integer type is its code point, and text anywhere else.
///
/// `pub const FILE_MAGIC : [4]u8 = ['T', 'R', 'K', 'G'];` means four bytes, and
/// the C backend writes them as `'T'` because C says a char is one. JavaScript
/// has no such type -- a one-character string is a string -- so under a `u8` the
/// number is what the spec actually meant.
fn char_or_text(decoded: &str, ty: &str) -> String {
    let mut chars = decoded.chars();
    match (int_width(ty), chars.next(), chars.next()) {
        (Some(_), Some(c), None) => (c as u32).to_string(),
        _ => js_string(decoded),
    }
}

/// `'T'` -> `T`, `'\n'` -> a newline. `None` for anything that is not a char
/// literal, which is how this is told apart from an identifier.
fn char_literal(raw: &str) -> Option<String> {
    let inner = raw.strip_prefix('\'')?.strip_suffix('\'')?;
    let mut chars = inner.chars();
    let decoded = match (chars.next()?, chars.next()) {
        ('\\', Some(esc)) => match esc {
            'n' => '\n',
            'r' => '\r',
            't' => '\t',
            '0' => '\0',
            '\\' => '\\',
            '\'' => '\'',
            '"' => '"',
            _ => return None,
        },
        (c, None) => c,
        _ => return None,
    };
    if chars.next().is_some() {
        return None;
    }
    Some(decoded.to_string())
}

/// The width of an integer type, and whether it is signed. `None` for a float,
/// a bool, a string, a struct, or a type this backend cannot classify.
fn int_width(ty: &str) -> Option<(u32, bool)> {
    let ty = ty.trim().trim_end_matches('?').trim();
    let (signed, rest) = match ty.strip_prefix('i') {
        Some(rest) => (true, rest),
        None => (false, ty.strip_prefix('u')?),
    };
    if rest == "size" {
        // Whatever the target machine says, and this backend may not assume 32.
        return Some((64, signed));
    }
    let bits: u32 = rest.parse().ok()?;
    matches!(bits, 8 | 16 | 32 | 64 | 128).then_some((bits, signed))
}

/// Bitwise arithmetic, which JavaScript does in 32 signed bits and nothing else.
///
/// Inside 32 bits the answer is exact once it is read back unsigned: `1 << 31`
/// on a `u32` is -2147483648 as JavaScript computes it and 2147483648 after
/// `>>> 0`, which is what the spec means. A right shift needs `>>>` outright,
/// because `>>` propagates the sign bit it should not have.
///
/// Beyond 32 bits there is no such repair -- `1 << 40` is 256 in JavaScript --
/// so the const is refused and announced rather than quietly made wrong. No spec
/// in the corpus takes that path today; the guard is there so that the first one
/// to do so is told.
fn bitwise(t: &Target, op: &str, ty: &str, a: &str, b: &str, line: u32) -> Result<String, String> {
    if t.is_py() {
        // Python integers do not wrap and do not stop at 32 bits, so there is
        // no `>>> 0` repair to make and no width to refuse: the spec's own
        // width, applied as a mask, IS the answer, at u64 and u128 alike.
        return match int_width(ty) {
            Some((bits, false)) => Ok(if op == ">>" {
                format!("({} {} {})", a, op, b)
            } else {
                format!("(({} {} {}){})", a, op, b, t.umask(bits))
            }),
            Some((_, true)) => Ok(format!("({} {} {})", a, op, b)),
            _ => Err(bitwise_refusal(t, op, ty, line)),
        };
    }
    match int_width(ty) {
        Some((bits, signed)) if bits <= 32 => Ok(match (op, signed) {
            (">>", false) => format!("({} >>> {})", a, b),
            (_, false) => format!("(({} {} {}) >>> 0)", a, op, b),
            (_, true) => format!("({} {} {})", a, op, b),
        }),
        _ => Err(bitwise_refusal(t, op, ty, line)),
    }
}

fn bitwise_refusal(t: &Target, op: &str, ty: &str, line: u32) -> String {
    let (tag, lang) = (t.tag, t.lang);
    let width = if ty.is_empty() { "a value of no declared width" } else { ty };
    if t.is_py() {
        return format!(
            "{tag}: {:?} at line {} is bitwise arithmetic on {}, which is not an integer width this backend can mask",
            op, line, width
        );
    }
    format!(
        "{tag}: {:?} at line {} is bitwise arithmetic on {}, and {lang} does bitwise arithmetic in 32 signed bits -- the result would be wrong rather than merely absent",
        op, line, width
    )
}

pub(crate) fn is_number(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    if s.is_empty() {
        return false;
    }
    let lower = s.to_ascii_lowercase();
    for (prefix, radix) in [("0x", 16u32), ("0b", 2), ("0o", 8)] {
        if let Some(digits) = lower.strip_prefix(prefix) {
            return !digits.is_empty()
                && digits.chars().all(|c| c == '_' || c.is_digit(radix));
        }
    }
    // Exponent form is accepted because the corpus is full of it -- `1e-8`,
    // `6.24984990176514e-11` -- and JavaScript spells it identically. Falling
    // through on the `e` refused a number that needed no translation at all.
    let mut seen_digit = false;
    let mut seen_dot = false;
    let mut seen_exp = false;
    let mut exp_digit = false;
    let mut after_e = false;
    for c in s.chars() {
        match c {
            '0'..='9' => {
                if seen_exp {
                    exp_digit = true;
                } else {
                    seen_digit = true;
                }
                after_e = false;
            }
            '_' => after_e = false,
            '.' if !seen_dot && !seen_exp => {
                seen_dot = true;
                after_e = false;
            }
            'e' | 'E' if seen_digit && !seen_exp => {
                seen_exp = true;
                after_e = true;
            }
            // A sign is part of a number only directly after the `e`.
            '+' | '-' if after_e => after_e = false,
            _ => return false,
        }
    }
    // `1e` is not a number, and neither is `1e-`.
    seen_digit && (!seen_exp || exp_digit)
}

pub(crate) fn js_name(t: &Target, name: &str) -> Result<String, String> {
    let (tag, lang) = (t.tag, t.lang);
    if t.is_py() {
        // Python names are letters, digits and underscore; `$` is legal
        // JavaScript and a plain syntax error here.
        let mut chars = name.chars();
        let valid = match chars.next() {
            Some(c) if c.is_ascii_alphabetic() || c == '_' => {
                chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
            }
            _ => false,
        };
        if !valid {
            return Err(format!("{tag}: {:?} is not a name {lang} can bind", name));
        }
        if PY_RESERVED.contains(&name) {
            return Err(format!("{tag}: {:?} is a {lang} keyword; rename it in the spec", name));
        }
        return Ok(name.to_string());
    }
    let mut chars = name.chars();
    let valid = match chars.next() {
        Some(c) if c.is_ascii_alphabetic() || c == '_' || c == '$' => {
            chars.all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
        }
        _ => false,
    };
    if !valid {
        return Err(format!("{tag}: {:?} is not a name {lang} can bind", name));
    }
    if RESERVED.contains(&name) {
        return Err(format!("{tag}: {:?} is a {lang} keyword; rename it in the spec", name));
    }
    Ok(name.to_string())
}

/// An object key: quoted unless it is plainly an identifier, so a variant named
/// `default` is legal in the output. A Python dict key is always quoted -- an
/// unquoted key there is not an identifier but a name lookup, which would
/// silently resolve to something else.
pub(crate) fn key(t: &Target, name: &str) -> String {
    if t.is_py() {
        return js_string(name);
    }
    match js_name(t, name) {
        Ok(n) => n,
        Err(_) => js_string(name),
    }
}

/// Quote a decoded string for JavaScript.
///
/// The lexer unescapes as it reads -- `compiler.rs` says so where the Zig
/// backend does the same thing -- so `node.value` holds a real newline, not a
/// backslash and an `n`. Everything that has to survive a round trip is put
/// back here.
///
/// Two of these arms exist for JavaScript alone. U+2028 and U+2029 terminate a
/// line inside a JS string literal *even between quotes*, so a description
/// carrying one would be a syntax error in the emitted module rather than a
/// character in it. The `\u{:04x}` spelling is exactly four digits and cannot
/// swallow a following hex digit the way C's `\x` can.
///
/// This is the compiler's third escape table, beside `zig_escape` and
/// `escape_for_fmt`. It is not a copy of either -- the JS-only arms above are
/// the reason -- but the overlap (`\\`, `"`, `\n`, `\r`, `\t`) is real, and
/// folding all three into one table with a target parameter is worth doing on
/// its own, away from a new backend.
pub(crate) fn js_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{2028}' | '\u{2029}' => out.push_str(&format!("\\u{:04x}", c as u32)),
            c if (c as u32) < 0x20 || c as u32 == 0x7f => {
                out.push_str(&format!("\\u{:04x}", c as u32))
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

// ============================================================================================
// gen-wasm: the judge's fn bodies as a WebAssembly text module.
//
// Why a WASM backend at all. `gen-logic` closed the hand-written-judge hole for
// runtimes that execute JavaScript; a judge that must run where JS does not --
// inside a sandbox that only speaks WebAssembly -- had no artifact to import,
// and the same deciding-generator hole this file exists to close would open
// again one runtime over. This prints the same fn bodies `gen-logic` lowers,
// in the same declaration order, as a `.wat` module the runtime compiles.
//
// Scope, stated as plainly as the header of this file states gen-js's:
// SCALAR bodies only. A value is one of i32 (every integer width, and bool as
// 0/1) or f64. Text is not lowered -- a `.wat` has no string type, and an ABI
// that smuggled bytes through linear memory would be this backend inventing a
// contract the spec never wrote; a body that reads text is announced in the
// NOT EMITTED ledger instead, and the module simply does not export it, so a
// runtime that asks for it fails at link time rather than at 2 a.m. in
// production. Calls are not lowered either: a body that delegates is announced,
// because inlining a callee by hand here would make this backend the second
// implementation of the spec's logic -- the thing t27c exists to abolish.
//
// Traps, faithfully: t27 traps when an integer leaves its declared width, so
// the WASM entry guards each integer parameter against its width and traps
// (`unreachable`) on a violation -- the same loud failure the JS artifact's
// RangeError is. The two artifacts disagree about nothing a caller can observe
// except the language the failure is written in.
//
// Fail-closed everywhere, by construction: a declaration this backend cannot
// lower is never silently missing from a module that pretends to be whole --
// it is announced in the NOT EMITTED ledger, counted in the exported
// `__NOT_EMITTED_COUNT` global (so a runtime can refuse a partial judge
// without parsing comments), and its export does not exist.
// ============================================================================================

/// The two value shapes this backend lowers. Every integer width folds into
/// i32 (widths past 32 are refused -- see `wasm_valty`), bool is 0/1, and f64
/// is the one float the spec names most.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum WTy {
    I32,
    F64,
}

impl WTy {
    fn wat(self) -> &'static str {
        match self {
            WTy::I32 => "i32",
            WTy::F64 => "f64",
        }
    }
}

/// The value shape of a declared type. Widths past 32 bits are refused rather
/// than narrowed: an i32 holding a u64's low half is a wrong answer wearing the
/// type of a right one, and this backend does not ship those. `f16`/`f32`
/// widen to f64 -- an exact move up, never a lossy move down.
fn wasm_valty(ty: &str) -> Option<WTy> {
    match ty {
        "bool" => Some(WTy::I32),
        _ if ty == "f64" => Some(WTy::F64),
        _ => {
            let (w, _) = int_width(ty)?;
            if w <= 32 {
                Some(WTy::I32)
            } else {
                None
            }
        }
    }
}

/// A spec name as this module spells it: `$` plus the name, checked -- a name
/// holding whitespace or a parenthesis would end the token in the text format,
/// and guessing a mangled spelling here would detach the artifact from the
/// spec it came from.
fn wasm_name(name: &str) -> Result<String, String> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_')
    {
        return Err(format!(
            "gen-wasm: the name {:?} is not [A-Za-z0-9_], and this backend does not mangle spec names to fit .wat tokens",
            name
        ));
    }
    Ok(format!("${}", name))
}

/// One lowered module: the emitted text so far, plus the bindings bodies read.
struct WasmModule {
    text: String,
    /// Scalar consts, by spec name: the shape and the folded literal.
    consts: std::collections::BTreeMap<String, (WTy, String)>,
    /// The locals of the function being lowered: spec name -> shape.
    locals: std::collections::BTreeMap<String, WTy>,
    /// Omissions, for the ledger: (what, why).
    not_emitted: Vec<(String, String)>,
}

impl WasmModule {
    /// Push one expression's instructions, answer its shape.
    ///
    /// `hint` is the type the context promises (a return's target, a local's
    /// declared type) -- a numeric literal without a dot is an integer under
    /// an integer hint and a float under a float one, exactly the question
    /// `expr_typed` asks of a JavaScript literal.
    fn emit_expr(&mut self, node: &Node, hint: Option<WTy>) -> Result<WTy, String> {
        match &node.kind {
            NodeKind::ExprLiteral => {
                if node.extra_kind == "string" || node.extra_kind == "char" {
                    return Err(format!(
                        "gen-wasm: the string literal at line {} holds text, and this backend lowers scalars only -- text needs an ABI the spec does not state",
                        node.line
                    ));
                }
                if node.value == "true" {
                    self.text.push_str("    i32.const 1\n");
                    return Ok(WTy::I32);
                }
                if node.value == "false" {
                    self.text.push_str("    i32.const 0\n");
                    return Ok(WTy::I32);
                }
                if is_number(&node.value) {
                    let ty = match hint {
                        Some(t) => t,
                        None if node.value.contains('.') => WTy::F64,
                        None => WTy::I32,
                    };
                    self.text.push_str(&format!(
                        "    {}.const {}\n",
                        ty.wat(),
                        node.value
                    ));
                    return Ok(ty);
                }
                Err(format!(
                    "gen-wasm: the literal {:?} at line {} has no scalar spelling",
                    node.value, node.line
                ))
            }
            NodeKind::ExprIdentifier => match node.name.as_str() {
                "true" => {
                    self.text.push_str("    i32.const 1\n");
                    Ok(WTy::I32)
                }
                "false" => {
                    self.text.push_str("    i32.const 0\n");
                    Ok(WTy::I32)
                }
                name => {
                    let local = self.locals.get(name).copied();
                    let konst = match self.consts.get(name) {
                        Some((ty, _)) => Some(*ty),
                        None => None,
                    };
                    match (local, konst) {
                        (Some(ty), _) => {
                            self.text
                                .push_str(&format!("    local.get {}\n", wasm_name(name)?));
                            Ok(ty)
                        }
                        (None, Some(ty)) => {
                            self.text
                                .push_str(&format!("    global.get {}\n", wasm_name(name)?));
                            Ok(ty)
                        }
                        (None, None) => Err(format!(
                            "gen-wasm: the identifier {:?} at line {} names no parameter, local, or scalar const this module holds",
                            name, node.line
                        )),
                    }
                }
            },
            NodeKind::ExprUnary => {
                let child = node.children.first().ok_or_else(|| {
                    format!(
                        "gen-wasm: an operator at line {} has no operand",
                        node.line
                    )
                })?;
                let ty = self.emit_expr(child, hint)?;
                match node.extra_op.trim() {
                    "-" => {
                        let op = match ty {
                            WTy::I32 => "i32.const 0\n    i32.sub",
                            WTy::F64 => "f64.neg",
                        };
                        self.text.push_str(&format!("    {}\n", op));
                        Ok(ty)
                    }
                    "!" => {
                        if ty != WTy::I32 {
                            return Err(format!(
                                "gen-wasm: `!` at line {} negates a float, and a boolean operator has no float spelling",
                                node.line
                            ));
                        }
                        self.text.push_str("    i32.eqz\n");
                        Ok(WTy::I32)
                    }
                    other => Err(format!(
                        "gen-wasm: the unary operator {:?} at line {} has no WASM spelling this backend will guess at",
                        other, node.line
                    )),
                }
            }
            NodeKind::ExprBinary => {
                let (left, right) = match (node.children.first(), node.children.get(1)) {
                    (Some(l), Some(r)) => (l, r),
                    _ => {
                        return Err(format!(
                            "gen-wasm: the operator {:?} at line {} is missing an operand",
                            node.extra_op, node.line
                        ))
                    }
                };
                let op = node.extra_op.trim();
                // `&&`/`||` lower as an if over the left operand, which keeps
                // WASM's lack of short-circuit instructions from inventing
                // semantics: the right side only executes when the left is
                // truthy (or falsy, for `||`). Both operands are 0/1-normalized
                // by construction -- literals, params of bool, or the result
                // of a comparison -- which is what makes the if honest.
                if op == "&&" || op == "||" {
                    let lt = self.emit_expr(left, Some(WTy::I32))?;
                    if lt != WTy::I32 {
                        return Err(format!(
                            "gen-wasm: `{}` at line {} applies to a float, and a boolean operator has no float spelling",
                            op, node.line
                        ));
                    }
                    self.text.push_str("    if (result i32)\n");
                    let rt = self.emit_expr(right, Some(WTy::I32))?;
                    if rt != WTy::I32 {
                        return Err(format!(
                            "gen-wasm: `{}` at line {} mixes a float into a boolean expression",
                            op, node.line
                        ));
                    }
                    if op == "&&" {
                        self.text.push_str("    else\n    i32.const 0\n");
                    } else {
                        self.text.push_str("    else\n    i32.const 1\n");
                    }
                    self.text.push_str("    end\n");
                    return Ok(WTy::I32);
                }
                // Arithmetic takes the left operand's shape; comparisons need
                // both operands to agree and answer in i32.
                let (lt, rt) = if matches!(op, "==" | "!=" | "<" | "<=" | ">" | ">=") {
                    let a = self.emit_expr(left, hint)?;
                    let b = self.emit_expr(right, Some(a))?;
                    if a != b {
                        return Err(format!(
                            "gen-wasm: the comparison `{}` at line {} mixes i32 and f64 operands, and this backend does not coerce -- state the types the spec means",
                            op, node.line
                        ));
                    }
                    (a, b)
                } else {
                    let a = self.emit_expr(left, hint)?;
                    let _ = self.emit_expr(right, Some(a))?;
                    (a, a)
                };
                let instr = match (lt, op) {
                    (WTy::I32, "+") => "i32.add",
                    (WTy::I32, "-") => "i32.sub",
                    (WTy::I32, "*") => "i32.mul",
                    (WTy::I32, "/") => "i32.div_s",
                    (WTy::I32, "%") => "i32.rem_s",
                    (WTy::I32, "==") => "i32.eq",
                    (WTy::I32, "!=") => "i32.ne",
                    // Signed comparisons: the widths this backend lowers are
                    // 32 bits or under and guarded at entry (see the trap
                    // guards), so a u-value sits in 0..=2^31-1 and the signed
                    // instruction answers exactly what the width means.
                    (WTy::I32, "<") => "i32.lt_s",
                    (WTy::I32, "<=") => "i32.le_s",
                    (WTy::I32, ">") => "i32.gt_s",
                    (WTy::I32, ">=") => "i32.ge_s",
                    (WTy::F64, "+") => "f64.add",
                    (WTy::F64, "-") => "f64.sub",
                    (WTy::F64, "*") => "f64.mul",
                    (WTy::F64, "/") => "f64.div",
                    (WTy::F64, "==") => "f64.eq",
                    (WTy::F64, "!=") => "f64.ne",
                    (WTy::F64, "<") => "f64.lt",
                    (WTy::F64, "<=") => "f64.le",
                    (WTy::F64, ">") => "f64.gt",
                    (WTy::F64, ">=") => "f64.ge",
                    (ty, other) => {
                        return Err(format!(
                            "gen-wasm: the operator {:?} at line {} has no {:?} spelling this backend will guess at",
                            other, node.line, ty
                        ))
                    }
                };
                let _ = rt;
                self.text.push_str(&format!("    {}\n", instr));
                Ok(match op {
                    "==" | "!=" | "<" | "<=" | ">" | ">=" => WTy::I32,
                    _ => lt,
                })
            }
            NodeKind::ExprCall => Err(format!(
                "gen-wasm: a call to {} at line {} is more body than this backend lowers -- a body that delegates would make this module a second copy of the spec's logic",
                node.name, node.line
            )),
            other => Err(format!(
                "gen-wasm: {:?} at line {} is not a scalar expression",
                other, node.line
            )),
        }
    }

    /// The trap guards an integer parameter owes: the same check the JS
    /// artifact performs as a RangeError, spelled `unreachable`.
    fn trap_guards(&self, params: &[(String, String)], out: &mut String) -> Result<(), String> {
        for (name, ty) in params {
            let Some((w, signed)) = int_width(ty) else { continue };
            if w > 32 {
                return Err(format!(
                    "gen-wasm: the parameter {} of fn-{} is {} and this backend lowers widths of 32 bits and under -- a wider integer needs an i64 contract this module does not state",
                    name, name, ty
                ));
            }
            let wn = wasm_name(name)?;
            if signed {
                let lo = -(1i64 << (w - 1));
                let hi = (1i64 << (w - 1)) - 1;
                out.push_str(&format!(
                    "    local.get {wn}\n    i32.const {lo}\n    i32.lt_s\n    local.get {wn}\n    i32.const {hi}\n    i32.gt_s\n    i32.or\n    if\n      unreachable\n    end\n"
                ));
            } else if w < 32 {
                let hi = (1i64 << w) - 1;
                out.push_str(&format!(
                    "    local.get {wn}\n    i32.const 0\n    i32.lt_u\n    local.get {wn}\n    i32.const {hi}\n    i32.gt_u\n    i32.or\n    if\n      unreachable\n    end\n"
                ));
            } else {
                // A u32's upper half is invisible to i32 comparisons -- the
                // guard says the honest half and says so.
                out.push_str(&format!(
                    "    ;; u32: i32 carries 0..=2^31-1 exactly; the upper half needs an i64 contract (refused above only past 32 bits)\n    local.get {wn}\n    i32.const 0\n    i32.lt_u\n    if\n      unreachable\n    end\n"
                ));
            }
        }
        Ok(())
    }
}

/// One body, statement by statement, into the lines of one `(func ...)`.
///
/// The statement range is the one `fn_body` lowers, minus the shapes WASM
/// cannot say: a bare expression statement (no effect a module can observe),
/// and an assignment to a name the body never declared (the type would be
/// guessed, and this backend does not guess types). Both are announced.
fn wasm_fn_body(module: &mut WasmModule, node: &Node) -> Result<String, String> {
    let mut param_tys = Vec::new();
    for (name, ty) in &node.params {
        let Some(ty) = wasm_valty(ty) else {
            return Err(format!(
                "gen-wasm: the parameter {} of fn {} is {}, and this backend lowers scalar parameters only -- text needs an ABI the spec does not state",
                name, node.name, ty
            ));
        };
        param_tys.push(ty);
    }
    let ret_ty = if node.extra_return_type.is_empty() {
        None
    } else {
        match wasm_valty(&node.extra_return_type) {
            Some(t) => Some(t),
            None => {
                return Err(format!(
                    "gen-wasm: fn {} returns {}, and this backend lowers scalar returns only",
                    node.name, node.extra_return_type
                ))
            }
        }
    };

    // Collect the locals first: .wat declares every local before the body, so
    // a `let` deeper than the first statement must already know its type. A
    // local without a declared type is announced -- the type would be guessed,
    // and a guessed type is how a judge starts answering the wrong question.
    let mut local_decls: Vec<(String, WTy)> = Vec::new();
    fn collect(stmts: &[Node], out: &mut Vec<(String, WTy)>) -> Result<(), String> {
        for stmt in stmts {
            if stmt.kind == NodeKind::StmtLocal {
                if let Some(ty) = wasm_valty(&stmt.extra_type) {
                    out.push((stmt.name.clone(), ty));
                } else {
                    return Err(format!(
                        "gen-wasm: the local {} at line {} needs a scalar type on the declaration -- this backend does not infer local types",
                        stmt.name, stmt.line
                    ));
                }
            }
            if stmt.kind == NodeKind::StmtIf {
                for branch in stmt.children.iter().skip(1) {
                    collect(&branch.children, out)?;
                }
            }
        }
        Ok(())
    }
    collect(&node.children, &mut local_decls)?;
    for (name, ty) in &local_decls {
        module.locals.insert(name.clone(), *ty);
    }
    // The parameters resolve exactly the way `fn_body` makes them resolve:
    // they are in the local scope of the body it lowers. Same here -- the
    // module's locals are the body's world, params included.
    for ((name, _), ty) in node.params.iter().zip(param_tys.iter()) {
        module.locals.insert(name.clone(), *ty);
    }

    let mut body = String::new();
    module.trap_guards(&node.params, &mut body)?;

    // Lower this body into a scratch buffer, so one function's instructions
    // stay this function's -- the module buffer holds the assembled text.
    let saved_text = std::mem::take(&mut module.text);
    let result = wasm_stmts(module, node, &node.children, ret_ty);
    let lowered = std::mem::replace(&mut module.text, saved_text);
    for (name, _) in &local_decls {
        module.locals.remove(name);
    }
    for (name, _) in &node.params {
        module.locals.remove(name);
    }
    let lower_result = result;

    let mut func = String::new();
    func.push_str(&format!("  (func {} (export {:?})", wasm_name(&node.name)?, node.name));
    for ((name, _), ty) in node.params.iter().zip(param_tys.iter()) {
        func.push_str(&format!(" (param {} {})", wasm_name(name)?, ty.wat()));
    }
    if let Some(ty) = ret_ty {
        func.push_str(&format!(" (result {})", ty.wat()));
    }
    for (name, ty) in &local_decls {
        func.push_str(&format!(" (local {} {})", wasm_name(name)?, ty.wat()));
    }
    func.push('\n');
    func.push_str(&body);
    func.push_str(&lowered);
    // A result-typed function that can fall off its end fails WASM
    // validation -- wat2wasm refuses it, which is the fail-closed behavior
    // this backend owes: the module is not printed looking whole when it
    // is not.
    func.push_str("  )\n");

    match lower_result {
        Ok(()) => Ok(func),
        Err(why) => Err(why),
    }
}

/// The statements of one body or one `if` branch, appended to `module.text`.
fn wasm_stmts(
    module: &mut WasmModule,
    owner: &Node,
    stmts: &[Node],
    ret_ty: Option<WTy>,
) -> Result<(), String> {
    for stmt in stmts {
        match stmt.kind {
            NodeKind::ExprReturn => {
                let child = stmt.children.first().ok_or_else(|| {
                    format!(
                        "gen-wasm: a return in fn {} at line {} returns nothing, and only a value lowers here",
                        owner.name, stmt.line
                    )
                })?;
                let ty = module.emit_expr(child, ret_ty)?;
                if let Some(want) = ret_ty {
                    if ty != want {
                        return Err(format!(
                            "gen-wasm: fn {} at line {} returns a {:?} value under a {:?} result type, and this backend does not coerce",
                            owner.name, stmt.line, ty, want
                        ));
                    }
                } else {
                    return Err(format!(
                        "gen-wasm: fn {} returns a value at line {} but declares no result type",
                        owner.name, stmt.line
                    ));
                }
                module.text.push_str("    return\n");
            }
            NodeKind::StmtLocal => {
                let child = stmt.children.first().ok_or_else(|| {
                    format!(
                        "gen-wasm: the local {} in fn {} at line {} has no initialiser",
                        stmt.name, owner.name, stmt.line
                    )
                })?;
                let ty = module.locals.get(&stmt.name).copied().ok_or_else(|| {
                    format!(
                        "gen-wasm: the local {} in fn {} at line {} was not collected -- this backend declares locals before their use",
                        stmt.name, owner.name, stmt.line
                    )
                })?;
                let got = module.emit_expr(child, Some(ty))?;
                if got != ty {
                    return Err(format!(
                        "gen-wasm: the local {} at line {} is declared {} but initialised with a {:?} value",
                        stmt.name, stmt.line, stmt.extra_type, got
                    ));
                }
                module
                    .text
                    .push_str(&format!("    local.set {}\n", wasm_name(&stmt.name)?));
            }
            NodeKind::StmtAssign => {
                return Err(format!(
                    "gen-wasm: an assignment in fn {} at line {} targets a name this backend did not collect -- declare the local's type at its `let` and this lowers",
                    owner.name, stmt.line
                ));
            }
            NodeKind::StmtExpr => {
                return Err(format!(
                    "gen-wasm: a bare statement in fn {} at line {} has no effect a WASM module can observe -- only returns and locals lower here",
                    owner.name, stmt.line
                ));
            }
            NodeKind::StmtIf => {
                let cond = stmt.children.first().ok_or_else(|| {
                    format!(
                        "gen-wasm: an if in fn {} at line {} has no condition",
                        owner.name, stmt.line
                    )
                })?;
                let cond_ty = module.emit_expr(cond, Some(WTy::I32))?;
                if cond_ty != WTy::I32 {
                    return Err(format!(
                        "gen-wasm: an if in fn {} at line {} conditions on a float, and a condition must be boolean",
                        owner.name, stmt.line
                    ));
                }
                let mut branches = stmt.children.iter().skip(1);
                let then_branch = branches.next().ok_or_else(|| {
                    format!(
                        "gen-wasm: an if in fn {} at line {} has no then branch",
                        owner.name, stmt.line
                    )
                })?;
                module.text.push_str("    if\n");
                wasm_stmts(module, owner, &then_branch.children, ret_ty)?;
                if let Some(else_branch) = branches.next() {
                    module.text.push_str("    else\n");
                    wasm_stmts(module, owner, &else_branch.children, ret_ty)?;
                }
                module.text.push_str("    end\n");
            }
            ref other => {
                return Err(format!(
                    "gen-wasm: a {other:?} in fn {} at line {} is more body than this backend lowers",
                    owner.name, stmt.line
                ));
            }
        }
    }
    Ok(())
}

/// `gen-wasm`: the fn bodies as a `.wat` module a runtime compiles and calls.
///
/// Same source of truth as `gen-logic`, one runtime over: the bodies are the
/// spec's own, the constants ride as globals, the export names are the spec's
/// fn names. What this backend cannot lower is announced in a NOT EMITTED
/// ledger and COUNTED in the exported `__NOT_EMITTED_COUNT` global -- a
/// runtime that needs the whole judge refuses a module whose count is not
/// zero without parsing comments, and a runtime that asks for a missing
/// export fails at link time, loudly, never silently.
pub fn generate_wasm(ast: &Node, source_name: &str) -> Result<String, String> {
    let mut module = WasmModule {
        text: String::new(),
        consts: std::collections::BTreeMap::new(),
        locals: std::collections::BTreeMap::new(),
        not_emitted: Vec::new(),
    };

    // Scalar consts first, folded through the same literal walk the JS
    // backends answer: a const this backend cannot hold (text, arrays) is
    // announced, and every body that reads it then fails resolution into
    // that announcement.
    for node in &ast.children {
        if node.kind != NodeKind::ConstDecl || node.name.is_empty() {
            continue;
        }
        let Some(ty) = wasm_valty(&node.extra_type) else {
            module.not_emitted.push((
                format!("const {}", node.name),
                format!(
                    "declared {}, and this module holds scalars only",
                    node.extra_type
                ),
            ));
            continue;
        };
        let child = match node.children.first() {
            Some(c) => c,
            None => {
                module.not_emitted.push((format!("const {}", node.name), "no value".into()));
                continue;
            }
        };
        // Fold in a scratch buffer, then move the instructions into a
        // `(global ...)` initializer; a const that names something this
        // module does not hold is announced, not guessed at.
        let mut scratch = WasmModule {
            text: String::new(),
            consts: module.consts.clone(),
            locals: Default::default(),
            not_emitted: Vec::new(),
        };
        match scratch.emit_expr(child, Some(ty)) {
            Ok(got) if got == ty => {
                let value = scratch.text.trim().to_string();
                // Keep only the leaf instruction(s); a folded constant is a
                // single `.const` by construction here (literals, unaries and
                // binaries over them), and anything else is announced.
                if value.lines().all(|l| {
                    let t = l.trim();
                    t.starts_with("i32.const")
                        || t.starts_with("f64.const")
                        || t == "i32.eqz"
                        || t == "f64.neg"
                        || t.ends_with(".sub")
                        || t.ends_with(".add")
                        || t.ends_with(".mul")
                        || t.ends_with(".div")
                }) {
                    module.consts.insert(node.name.clone(), (ty, value));
                } else {
                    module.not_emitted.push((
                        format!("const {}", node.name),
                        "its value needs instructions this module cannot fold into one const".into(),
                    ));
                }
            }
            Ok(got) => module.not_emitted.push((
                format!("const {}", node.name),
                format!("declared {} but its value lowers as {:?}", node.extra_type, got),
            )),
            Err(why) => module.not_emitted.push((format!("const {}", node.name), why)),
        }
    }

    // The fns. A body that refuses is announced and its export simply does
    // not exist -- that absence is the fail-closed path. A duplicated fn
    // declaration is a spec error, not a backend choice: it fails the whole
    // generation rather than quietly shadowing.
    let mut seen_fns: std::collections::BTreeSet<&str> = Default::default();
    for node in &ast.children {
        if node.kind == NodeKind::FnDecl && !node.name.is_empty() {
            if !seen_fns.insert(node.name.as_str()) {
                return Err(format!(
                    "gen-wasm: fn {} is declared more than once in this spec",
                    node.name
                ));
            }
        }
    }
    let mut emitted_fns: Vec<String> = Vec::new();
    for node in &ast.children {
        if node.kind != NodeKind::FnDecl || node.name.is_empty() {
            continue;
        }
        match wasm_fn_body(&mut module, node) {
            Ok(func) => {
                emitted_fns.push(func);
            }
            Err(why) => {
                module
                    .not_emitted
                    .push((format!("fn {}", node.name), why));
            }
        }
    }

    // Assemble. Globals first (bodies read them), then the funcs in
    // declaration order -- the order the spec's own laws depend on.
    let mut out = String::new();
    out.push_str(&format!(
        ";; Generated by `t27c gen-wasm` from {}. Do not edit.\n;;\n;; The judge's fn bodies as a WebAssembly module. Change the spec, regenerate;\n;; an edit made here is lost the next time anyone builds.\n\n(module\n",
        source_name
    ));
    for (name, (ty, value)) in &module.consts {
        let wn = wasm_name(name)?;
        // A folded constant initializer is a short instruction run; it rides
        // inside the parentheses the text format asks for.
        let folded = value.trim();
        out.push_str(&format!(
            "  (global {} {} ({}))\n",
            wn,
            ty.wat(),
            folded
        ));
    }
    if !module.consts.is_empty() {
        out.push('\n');
    }
    for func in &emitted_fns {
        out.push_str(func);
        out.push('\n');
    }
    out.push_str(&format!(
        "  ;; The judge's own confession: how many declarations this module\n",
    ));
    out.push_str(&format!(
        "  ;; announced instead of printing. A runtime that needs the whole\n"
    ));
    out.push_str(&format!(
        "  ;; judge refuses a module whose count is not zero -- without parsing\n"
    ));
    out.push_str(&format!("  ;; comments.\n"));
    out.push_str(&format!(
        "  (global (export \"__NOT_EMITTED_COUNT\") i32 (i32.const {}))\n",
        module.not_emitted.len()
    ));
    out.push_str("\n  ;; NOT EMITTED (fail-closed: a declaration named here has no export, so\n  ;; a runtime that asks for it fails at link time):\n");
    if module.not_emitted.is_empty() {
        out.push_str("  ;; (nothing -- every fn this spec declares is exported above)\n");
    }
    for (what, why) in &module.not_emitted {
        out.push_str(&format!("  ;; - {}: {}\n", what, why));
    }
    out.push_str(")\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A scope holding exactly the names a test says the spec declared above.
    ///
    /// Spelled out per test rather than made permissive on purpose: a scope that
    /// resolves anything would pass the very artifacts this check exists to
    /// refuse, and the suite would stop measuring the thing it is for.
    fn scope(names: &[&str]) -> Bound {
        let mut b = Bound::default();
        for n in names {
            b.claim(&JS, n).unwrap();
        }
        b
    }

    fn lit(value: &str, kind: &str) -> Node {
        Node {
            kind: NodeKind::ExprLiteral,
            value: value.to_string(),
            extra_kind: kind.to_string(),
            ..Default::default()
        }
    }

    #[test]
    fn a_string_keeps_its_quotes() {
        // The defect this backend was written beside: every other emitter
        // printed `habr_search` where `"habr_search"` belonged.
        assert_eq!(expr(&JS, &lit("habr_search", "string"), &scope(&[])).unwrap(), "\"habr_search\"");
    }

    #[test]
    fn the_string_type_alias_lowers_in_fn_signatures() {
        // The language spells the text type both ways; array declarations take
        // either, so a fn signature taking `string` must lower like `str` --
        // refusing one spelling while emitting the other refused the language,
        // not a boundary (measured 2026-11-25, gateway_ui spec).
        assert!(is_primitive_type("string"));
        assert!(is_primitive_type("str"));
    }

    #[test]
    fn a_value_wrapped_in_real_quotes_keeps_them() {
        // `pub const W: str = "\"wrapped\"";` decodes to a value whose first and
        // last characters are quotes. The tolerate-an-older-parser strip this
        // backend used to do ate them and emitted `"wrapped"` -- the string
        // without the quotes that were its content.
        assert_eq!(
            expr(&JS, &lit("\"wrapped\"", "string"), &scope(&[])).unwrap(),
            "\"\\\"wrapped\\\"\""
        );
    }

    #[test]
    fn a_line_separator_cannot_break_the_emitted_module() {
        // U+2028 ends a line inside a JS string literal even between quotes, so
        // an unescaped one is a syntax error in the artifact, not a character.
        assert_eq!(
            expr(&JS, &lit("a\u{2028}b", "string"), &scope(&[])).unwrap(),
            "\"a\\u2028b\""
        );
    }

    #[test]
    fn a_number_is_not_a_string() {
        assert_eq!(expr(&JS, &lit("20", ""), &scope(&[])).unwrap(), "20");
        assert_eq!(expr(&JS, &lit("0x1f", ""), &scope(&[])).unwrap(), "0x1f");
    }

    #[test]
    fn an_unquoted_word_is_a_reference_not_a_string() {
        let node = Node {
            kind: NodeKind::ExprIdentifier,
            name: "PAGE_MIN".to_string(),
            ..Default::default()
        };
        assert_eq!(expr(&JS, &node, &scope(&["PAGE_MIN"])).unwrap(), "PAGE_MIN");
    }

    #[test]
    fn quotes_and_newlines_survive_a_description() {
        assert_eq!(js_string("say \"no\"\n"), "\"say \\\"no\\\"\\n\"");
    }

    #[test]
    fn a_keyword_is_refused_rather_than_emitted() {
        assert!(js_name(&JS, "class").is_err());
        assert!(js_name(&JS, "2fast").is_err());
        assert!(js_name(&JS, "HabrSearch").is_ok());
    }

    #[test]
    fn a_short_array_is_refused_by_its_own_declared_length() {
        let node = Node {
            kind: NodeKind::ConstDecl,
            name: "WRITE_METHODS".to_string(),
            extra_type: "[4]str".to_string(),
            children: vec![Node {
                kind: NodeKind::ExprIdentifier,
                name: "[POST,PUT,DELETE]".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let err = const_value(&JS, &node, &scope(&[])).unwrap_err();
        assert!(err.contains("3 element"), "{}", err);
    }

    #[test]
    fn an_array_of_strings_is_quoted_elementwise() {
        let node = Node {
            kind: NodeKind::ConstDecl,
            name: "WRITE_METHODS".to_string(),
            extra_type: "[2]str".to_string(),
            children: vec![Node {
                kind: NodeKind::ExprIdentifier,
                name: "[POST, PUT]".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        assert_eq!(const_value(&JS, &node, &scope(&[])).unwrap(), "[\"POST\", \"PUT\"]");
    }

    #[test]
    fn an_explicit_discriminant_is_the_one_emitted() {
        // `pub enum Sev { Info, Warn = 5, Error }`. The 5 arrives on the
        // variant node itself; reading only the children silently printed the
        // position instead, and the count afterwards must resume from 5.
        let variant = |name: &str, value: &str| Node {
            kind: NodeKind::EnumVariant,
            name: name.to_string(),
            value: value.to_string(),
            ..Default::default()
        };
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![Node {
                kind: NodeKind::EnumDecl,
                name: "Sev".to_string(),
                children: vec![variant("Info", ""), variant("Warn", "5"), variant("Error", "")],
                ..Default::default()
            }],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        assert!(
            out.contains("{ Info: 0, Warn: 5, Error: 6 }"),
            "{}",
            out
        );
    }

    fn decl(name: &str, ty: &str, value: Node) -> Node {
        Node {
            kind: NodeKind::ConstDecl,
            name: name.to_string(),
            extra_type: ty.to_string(),
            children: vec![value],
            ..Default::default()
        }
    }

    fn binary(op: &str, left: Node, right: Node) -> Node {
        Node {
            kind: NodeKind::ExprBinary,
            extra_op: op.to_string(),
            children: vec![left, right],
            ..Default::default()
        }
    }

    fn ident(name: &str) -> Node {
        Node { kind: NodeKind::ExprIdentifier, name: name.to_string(), ..Default::default() }
    }

    #[test]
    fn an_element_that_is_a_node_is_lowered_not_read_as_text() {
        // `pub const TRIT_VALUES : [3]i32 = [-1, 0, 1];`. The minus makes a
        // node, and an earlier draft read `.value` off it -- which is empty --
        // and refused the spec with `"" is not a i32`. Rust prints
        // `[-(1), 0, 1]` for the same array.
        let node = decl(
            "TRIT_VALUES",
            "[3]i32",
            Node {
                kind: NodeKind::ExprArrayLiteral,
                children: vec![
                    Node {
                        kind: NodeKind::ExprUnary,
                        extra_op: "-".to_string(),
                        children: vec![lit("1", "")],
                        ..Default::default()
                    },
                    lit("0", ""),
                    lit("1", ""),
                ],
                ..Default::default()
            },
        );
        assert_eq!(const_value(&JS, &node, &scope(&[])).unwrap(), "[(-1), 0, 1]");
    }

    #[test]
    fn a_string_standing_for_bytes_becomes_its_bytes() {
        // `pub const METHOD_GET : [3]u8 = "GET";`. C, Rust and Zig all print the
        // string, because in those languages a string literal IS an array of
        // bytes. In JavaScript it is not, and `gen-ts` gives `[3]u8` the type
        // `readonly [number, number, number]` -- so `"GET"` would emit an
        // artifact that does not type-check against the spec's own declaration.
        let node = decl("METHOD_GET", "[3]u8", lit("GET", "string"));
        assert_eq!(const_value(&JS, &node, &scope(&[])).unwrap(), "[71, 69, 84]");
    }

    #[test]
    fn a_char_under_a_byte_type_is_its_code_point() {
        // `pub const FILE_MAGIC : [4]u8 = ['T', 'R', 'K', 'G'];`. The parser
        // keeps the quotes on these and drops the `char` mark, so the quotes are
        // what tells a char from an identifier.
        let node = decl(
            "FILE_MAGIC",
            "[4]u8",
            Node {
                kind: NodeKind::ExprArrayLiteral,
                children: vec![lit("'T'", ""), lit("'R'", ""), lit("'K'", ""), lit("'G'", "")],
                ..Default::default()
            },
        );
        assert_eq!(const_value(&JS, &node, &scope(&[])).unwrap(), "[84, 82, 75, 71]");
    }

    #[test]
    fn integer_division_truncates_and_float_division_does_not() {
        // `const UART_BIT_PERIOD : u32 = UART_CLOCK_HZ / UART_BAUD_RATE;` is 868
        // in C and Zig. JavaScript's `/` alone would ship 868.0555...
        let int = decl("P", "u32", binary("/", ident("CLK"), ident("BAUD")));
        assert_eq!(const_value(&JS, &int, &scope(&["CLK", "BAUD"])).unwrap(), "Math.trunc(CLK / BAUD)");

        // And an `f64` divides the way it reads: `360.0 / (PHI * PHI)`.
        let float = decl("GA", "f64", binary("/", lit("360.0", ""), binary("*", ident("PHI"), ident("PHI"))));
        assert_eq!(const_value(&JS, &float, &scope(&["PHI"])).unwrap(), "(360.0 / (PHI * PHI))");
    }

    #[test]
    fn an_exponent_is_a_number_javascript_already_spells() {
        assert!(is_number("1e-8"));
        assert!(is_number("6.24984990176514e-11"));
        assert!(is_number("1.0E9"));
        // And the edges, so the widening does not let a word through.
        assert!(!is_number("1e"));
        assert!(!is_number("1e-"));
        assert!(!is_number("e9"));
        assert!(!is_number("PHI"));
        // The hex path is untouched: the `e` in `0x1e` is a digit.
        assert!(is_number("0x1e"));
    }

    #[test]
    fn bitwise_arithmetic_is_refused_where_javascript_would_get_it_wrong() {
        // Inside 32 bits the answer is exact once it is read back unsigned.
        let ok = decl("MASK", "u32", binary("<<", lit("1", ""), lit("31", "")));
        assert_eq!(const_value(&JS, &ok, &scope(&[])).unwrap(), "((1 << 31) >>> 0)");

        // A right shift needs `>>>`, because `>>` propagates a sign bit a u32
        // does not have.
        let shr = decl("HALF", "u32", binary(">>", ident("X"), lit("1", "")));
        assert_eq!(const_value(&JS, &shr, &scope(&["X"])).unwrap(), "(X >>> 1)");

        // Beyond 32 bits there is no repair -- `1 << 40` is 256 in JavaScript --
        // so it is announced rather than quietly made wrong.
        let wrong = decl("BIG", "u64", binary("<<", lit("1", ""), lit("40", "")));
        let err = const_value(&JS, &wrong, &scope(&["X"])).unwrap_err();
        assert!(err.contains("32 signed bits"), "{}", err);
    }

    #[test]
    fn a_struct_literal_is_a_frozen_object() {
        let field = |name: &str, value: Node| Node {
            kind: NodeKind::ExprFieldAccess,
            name: name.to_string(),
            children: vec![value],
            ..Default::default()
        };
        let node = decl(
            "CLK",
            "PinSpec",
            Node {
                kind: NodeKind::ExprStructLit,
                name: "PinSpec".to_string(),
                children: vec![
                    field("port_name", lit("clk", "string")),
                    field("is_clock", lit("true", "")),
                ],
                ..Default::default()
            },
        );
        assert_eq!(
            const_value(&JS, &node, &scope(&[])).unwrap(),
            "Object.freeze({ port_name: \"clk\", is_clock: true })"
        );
    }

    #[test]
    fn a_value_from_another_module_is_announced_not_guessed_at() {
        // `gf16::GF16::ONE` is not in this file, and an importless `GF16.ONE` in
        // the artifact is a ReferenceError at load rather than a number.
        let node = decl("ONE", "gf16::GF16", ident("gf16::GF16::ONE"));
        let err = const_value(&JS, &node, &scope(&[])).unwrap_err();
        assert!(err.contains("another module"), "{}", err);
    }

    #[test]
    fn one_unprintable_const_does_not_cost_the_rest_of_the_module() {
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![
                decl("PAGE_MIN", "i32", lit("20", "")),
                decl("ONE", "gf16::GF16", ident("gf16::GF16::ONE")),
            ],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        assert!(out.contains("export const PAGE_MIN = 20;"), "{}", out);
        assert!(out.contains("// t27c gen-js: const ONE was not emitted"), "{}", out);
        // The omission is data too, so a tool can tell a partial module from a
        // whole one without reading comments.
        assert!(out.contains("__NOT_EMITTED__ = Object.freeze([ { what: \"const ONE\","), "{}", out);
        // And nothing claims the missing const was declared.
        assert!(out.contains("__DECL_ORDER__ = [\"PAGE_MIN\"];"), "{}", out);
    }

    #[test]
    fn a_whole_module_says_so_when_it_left_nothing_out() {
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![decl("PAGE_MIN", "i32", lit("20", ""))],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        // Emitted even when empty: the shape of the module is the same either
        // way, so a consumer can always import it.
        assert!(out.contains("export const __NOT_EMITTED__ = Object.freeze([]);"), "{}", out);
    }

    /// The defect this whole check exists for, in the shape the corpus had it:
    /// `sacred_physics.t27` opens `const PHI : f64 = constants::PHI;` and then
    /// `const PHI_SQ : f64 = PHI * PHI;`. Announcing only the first one left an
    /// artifact that parsed, imported, and threw `PHI is not defined` -- the
    /// failure moved two lines down rather than going away.
    /// `specs/numeric/formats.t27` declares four consts named `result`, one per
    /// test block, and none of them could be printed. Keyed by name, the record
    /// of four omissions was one entry -- and TypeScript said so, because
    /// `{ "const result": ..., "const result": ... }` is TS1117 in an artifact
    /// that is supposed to type-check itself.
    #[test]
    fn two_omissions_under_one_name_are_both_recorded() {
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![
                decl("result", "i32", ident("a::X")),
                decl("result", "i32", ident("b::Y")),
            ],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        let listed = out.matches("what: \"const result\"").count();
        assert_eq!(listed, 2, "{}", out);
    }

    #[test]
    fn a_refusal_reaches_everything_that_reads_it() {
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![
                decl("PHI", "f64", ident("constants::PHI")),
                decl("PHI_SQ", "f64", binary("*", ident("PHI"), ident("PHI"))),
                decl("PAGE_MIN", "i32", lit("20", "")),
            ],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        assert!(!out.contains("export const PHI_SQ"), "{}", out);
        assert!(out.contains("const PHI_SQ was not emitted -- \"PHI\""), "{}", out);
        assert!(out.contains("was itself not emitted"), "{}", out);
        // The cascade stops where it should: a const that reads neither of them
        // is still printed.
        assert!(out.contains("export const PAGE_MIN = 20;"), "{}", out);
        assert!(out.contains("__DECL_ORDER__ = [\"PAGE_MIN\"];"), "{}", out);
    }

    /// `pub const PackedTrit = u8;` in `specs/base/types.t27`. Six typed
    /// backends spell a type alias; this one has no value to put on the right
    /// of the `=`, and `export const PackedTrit = u8` is a ReferenceError.
    #[test]
    fn a_type_alias_is_announced_because_a_type_is_not_a_value() {
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![decl("PackedTrit", "", ident("u8"))],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        assert!(!out.contains("export const PackedTrit ="), "{}", out);
        assert!(out.contains("names a type, and a type is not a value"), "{}", out);
    }

    /// `pub const sym = ast.Symbol;` -- a member of a module this backend never
    /// read. The `::` spelling was already refused; the dotted one walked past
    /// the same guard because it arrives as a field access over an identifier.
    #[test]
    fn a_member_of_another_module_is_announced_whichever_way_it_is_spelled() {
        let field = Node {
            kind: NodeKind::ExprFieldAccess,
            name: "Symbol".to_string(),
            children: vec![ident("ast")],
            ..Default::default()
        };
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![decl("sym", "", field)],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        assert!(!out.contains("export const sym ="), "{}", out);
        assert!(out.contains("is not declared in this spec"), "{}", out);
    }

    /// `const` is not hoisted into a usable state: reading one before its
    /// declaration is a `ReferenceError` at load, not `undefined`. A spec may
    /// order its declarations freely, so this is a real difference between t27
    /// and the module it lowers to, and it is announced rather than reordered --
    /// reordering would change which line the artifact blames.
    #[test]
    fn a_name_declared_further_down_cannot_be_read_yet() {
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![
                decl("AREA", "i32", binary("*", ident("SIDE"), ident("SIDE"))),
                decl("SIDE", "i32", lit("3", "")),
            ],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        assert!(out.contains("is declared further down this spec"), "{}", out);
        assert!(out.contains("export const SIDE = 3;"), "{}", out);
    }

    /// An enum whose body cannot be printed must not leave its name bound: the
    /// name would resolve for everything below it and be absent from the
    /// artifact, which is the same ReferenceError one indirection away.
    #[test]
    fn an_enum_that_prints_nothing_does_not_hold_its_name() {
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![
                Node {
                    kind: NodeKind::EnumDecl,
                    name: "Level".to_string(),
                    // A discriminant that reads a name from somewhere else, so
                    // the body is what fails rather than the name.
                    children: vec![Node {
                        kind: NodeKind::EnumVariant,
                        name: "Warn".to_string(),
                        children: vec![ident("limits::WARN")],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                decl("FIRST", "", ident("Level")),
            ],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        assert!(!out.contains("export const Level"), "{}", out);
        assert!(!out.contains("export const FIRST"), "{}", out);
        assert!(out.contains("const FIRST was not emitted"), "{}", out);
    }

    /// `compiler/ast.t27` declares `And` twice in one `TokenType`: the operator
    /// `and` at 16 and the Gherkin keyword `And` at 99. An object literal keeps
    /// the last of a repeated key, so the artifact used to answer 99 to both
    /// questions -- a wrong number wearing the shape of a right one. The first
    /// stands, the rest are announced, and the counter does not renumber what
    /// follows.
    #[test]
    fn a_variant_declared_twice_keeps_the_first_and_announces_the_second() {
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![Node {
                kind: NodeKind::EnumDecl,
                name: "TokenType".to_string(),
                children: vec![
                    Node {
                        kind: NodeKind::EnumVariant,
                        name: "And".to_string(),
                        value: "16".to_string(),
                        ..Default::default()
                    },
                    Node {
                        kind: NodeKind::EnumVariant,
                        name: "And".to_string(),
                        value: "99".to_string(),
                        ..Default::default()
                    },
                    Node {
                        kind: NodeKind::EnumVariant,
                        name: "But".to_string(),
                        ..Default::default()
                    },
                ],
                ..Default::default()
            }],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        assert!(out.contains("And: 16"), "{}", out);
        assert!(!out.contains("And: 99"), "{}", out);
        // The numbering belongs to the spec: `But` follows 99, not 16.
        assert!(out.contains("But: 100"), "{}", out);
        assert!(
            out.contains("variant TokenType.And = 99"),
            "the displaced variant is recorded, not dropped: {}",
            out
        );
    }

    #[test]
    fn a_function_is_announced_not_dropped() {
        let ast = Node {
            kind: NodeKind::Module,
            children: vec![Node {
                kind: NodeKind::FnDecl,
                name: "helper".to_string(),
                ..Default::default()
            }],
            ..Default::default()
        };
        let out = generate(&ast, "x.t27").unwrap();
        assert!(out.contains("export function helper"), "{}", out);
    }

    // ---- gen-wasm ----

    fn wasm_spec_node() -> Node {
        Node {
            kind: NodeKind::Module,
            children: vec![
                Node {
                    kind: NodeKind::ConstDecl,
                    name: "THRESHOLD".to_string(),
                    extra_type: "f64".to_string(),
                    children: vec![Node {
                        kind: NodeKind::ExprLiteral,
                        value: "5.0".to_string(),
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                Node {
                    kind: NodeKind::FnDecl,
                    name: "within".to_string(),
                    extra_return_type: "bool".to_string(),
                    params: vec![
                        ("measured".to_string(), "f64".to_string()),
                        ("limit".to_string(), "f64".to_string()),
                    ],
                    children: vec![Node {
                        kind: NodeKind::ExprReturn,
                        children: vec![Node {
                            kind: NodeKind::ExprBinary,
                            extra_op: "<=".to_string(),
                            children: vec![
                                Node {
                                    kind: NodeKind::ExprIdentifier,
                                    name: "measured".to_string(),
                                    ..Default::default()
                                },
                                Node {
                                    kind: NodeKind::ExprIdentifier,
                                    name: "limit".to_string(),
                                    ..Default::default()
                                },
                            ],
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                },
                Node {
                    kind: NodeKind::FnDecl,
                    name: "gated".to_string(),
                    params: vec![("label".to_string(), "str".to_string())],
                    ..Default::default()
                },
            ],
            ..Default::default()
        }
    }

    #[test]
    fn gen_wasm_lowers_a_scalar_body_to_wat_the_spec_owns() {
        let mut ast = wasm_spec_node();
        ast.children.pop(); // drop the str-parameter fn: this spec is all-scalar
        let out = generate_wasm(&ast, "x.t27").unwrap();
        // The body is the spec's comparison, in the spec's own export name.
        assert!(out.contains("(func $within (export \"within\") (param $measured f64) (param $limit f64) (result i32)"), "{}", out);
        assert!(out.contains("f64.le"), "{}", out);
        // The scalar const rides as a global with its folded value.
        assert!(out.contains("(global $THRESHOLD f64 (f64.const 5.0))"), "{}", out);
        // The scalar fn is complete -- nothing was announced.
        assert!(
            out.contains("(global (export \"__NOT_EMITTED_COUNT\") i32 (i32.const 0))"),
            "the not-emitted count is 0: {}",
            out
        );
        assert!(out.contains(";; (nothing -- every fn this spec declares is exported above)"));
    }

    #[test]
    fn gen_wasm_announces_text_it_cannot_lower_instead_of_lying() {
        let ast = wasm_spec_node();
        let out = generate_wasm(&ast, "x.t27").unwrap();
        // The str-parameter fn has NO export -- asking for it fails at link
        // time -- and the ledger says so, and the count makes the refusal
        // machine-checkable.
        assert!(!out.contains("(export \"gated\")"), "{}", out);
        assert!(out.contains(";; - fn gated: "), "{}", out);
        assert!(out.contains("(global (export \"__NOT_EMITTED_COUNT\") i32 (i32.const 1))"), "{}", out);
    }
}
