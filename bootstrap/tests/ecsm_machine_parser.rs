//! ECSM machine-block parser gates (owner directive 2026-12-02: parser tests
//! BEFORE the static checker; no blind string patches on compiler.rs).
//!
//! Gate list this file implements:
//!   1. The parser accepts a minimal ECSM (`machine` with `initial`, `state`,
//!      `on/when/do/within/goto`).
//!   2. The parser rejects unknown / broken constructs inside a machine block
//!      with a hard error naming the slot.
//!   3. `machine` requires unique state names.
//!   4. `goto` may only target a state that exists in the same machine.
//!   5. `on/when/within` slots are positional and exact (missing slot = error).
//!   6. `machine` requires exactly one `initial`.
//!   7. Negative control: `machine` and friends are NOT reserved keywords --
//!      a spec that uses them as ordinary identifiers still parses.
//!
//! Every test drives the real `t27c` binary (CARGO_BIN_EXE_t27c) on a scratch
//! spec, mirroring the corpus-facing surface: what lands in specs/ is what
//! these tests exercise.

use std::process::Command;

fn scratch(tag: &str) -> std::path::PathBuf {
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    std::env::temp_dir().join(format!("t27c-ecsm-parse-{tag}-{}-{n}", std::process::id()))
}

fn t27c(cwd: &std::path::Path, args: &[&str]) -> (Option<i32>, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_t27c"))
        .args(args)
        .current_dir(cwd)
        .output()
        .expect("run t27c");
    (
        out.status.code(),
        String::from_utf8_lossy(&out.stdout).to_string() + &String::from_utf8_lossy(&out.stderr),
    )
}

fn write_spec(tag: &str, body: &str) -> std::path::PathBuf {
    let p = scratch(tag);
    std::fs::create_dir_all(p.parent().unwrap()).unwrap();
    std::fs::write(&p, body).unwrap();
    p
}

const MINIMAL: &str = "module m;\n\nmachine kv_control {\n\n  initial Empty;\n\n  state Empty {\n    on token_ready when context_valid\n      do kv_append\n      within 1000\n      goto Appended;\n  }\n\n  state Appended {\n    terminal;\n  }\n}\n";

fn parse_spec(tag: &str, body: &str) -> (Option<i32>, String) {
    let p = write_spec(tag, body);
    let dir = p.parent().unwrap().to_path_buf();
    let (code, out) = t27c(&dir, &["parse", p.to_str().unwrap()]);
    let _ = std::fs::remove_file(&p);
    (code, out)
}

// ---- Gate 1: the parser accepts a minimal ECSM -------------------------------

#[test]
fn parses_minimal_ecsm() {
    let (code, out) = parse_spec("minimal", MINIMAL);
    assert_eq!(code, Some(0), "minimal ECSM must parse; output:\n{out}");
    assert!(
        out.contains("MachineDecl"),
        "AST must contain a MachineDecl node; output:\n{out}"
    );
}

#[test]
fn parses_transition_with_named_deadline_and_terminal() {
    let body = "module m;\n\nmachine m2 {\n  initial A;\n  state A {\n    on e when g\n      do act\n      within DEADLINE_MS\n      goto A;\n  }\n}\n";
    let (code, out) = parse_spec("named_deadline", body);
    assert_eq!(
        code,
        Some(0),
        "named deadline + self-loop must parse:\n{out}"
    );
    assert!(
        out.contains("TransitionDecl"),
        "transition must appear in AST:\n{out}"
    );
}

// ---- Gate 2: unknown / broken constructs are rejected ------------------------

#[test]
fn rejects_unknown_construct_in_machine_block() {
    let body =
        "module m;\n\nmachine bad {\n  initial A;\n  frobnicate B;\n  state A { terminal; }\n}\n";
    let (code, out) = parse_spec("unknown_construct", body);
    assert_ne!(
        code,
        Some(0),
        "unknown machine-body construct must not parse:\n{out}"
    );
    assert!(
        out.contains("expected `initial` or `state`"),
        "error must name the machine-body slot; output:\n{out}"
    );
}

// ---- Gate 5: positional slots are exact --------------------------------------

#[test]
fn rejects_missing_when_slot() {
    let body = "module m;\n\nmachine m3 {\n  initial A;\n  state A {\n    on e do act within 5 goto A;\n  }\n}\n";
    let (code, out) = parse_spec("missing_when", body);
    assert_ne!(
        code,
        Some(0),
        "transition without `when` must not parse:\n{out}"
    );
    assert!(
        out.contains("expected `when`"),
        "error must name the `when` slot; output:\n{out}"
    );
}

#[test]
fn rejects_garbage_deadline() {
    let body = "module m;\n\nmachine m4 {\n  initial A;\n  state A {\n    on e when g do act within [1,2] goto A;\n  }\n}\n";
    let (code, out) = parse_spec("bad_deadline", body);
    assert_ne!(
        code,
        Some(0),
        "non-literal non-name deadline must not parse:\n{out}"
    );
    assert!(
        out.contains("deadline"),
        "error must mention the deadline slot; output:\n{out}"
    );
}

// ---- Gate 6: exactly one initial ----------------------------------------------

#[test]
fn rejects_machine_without_initial() {
    let body = "module m;\n\nmachine m5 {\n  state A { terminal; }\n}\n";
    let (code, out) = parse_spec("no_initial", body);
    assert_ne!(
        code,
        Some(0),
        "machine without `initial` must not parse:\n{out}"
    );
    assert!(
        out.contains("initial"),
        "error must mention `initial`:\n{out}"
    );
}

#[test]
fn rejects_duplicate_initial() {
    let body = "module m;\n\nmachine m6 {\n  initial A;\n  initial B;\n  state A { terminal; }\n  state B { terminal; }\n}\n";
    let (code, out) = parse_spec("dup_initial", body);
    assert_ne!(code, Some(0), "duplicate `initial` must not parse:\n{out}");
    assert!(
        out.contains("duplicate `initial`"),
        "error must name the violation:\n{out}"
    );
}

// ---- Gate 3: unique state names -----------------------------------------------
// RED until the parser validates state-name uniqueness (owner gate 3).

#[test]
fn rejects_duplicate_state_name() {
    let body = "module m;\n\nmachine m7 {\n  initial A;\n  state A { terminal; }\n  state A { terminal; }\n}\n";
    let (code, out) = parse_spec("dup_state", body);
    assert_ne!(code, Some(0), "duplicate state name must not parse:\n{out}");
    assert!(
        out.contains("duplicate state"),
        "error must name the duplicate state; output:\n{out}"
    );
}

// ---- Gate 4: goto targets must exist -------------------------------------------
// RED until the parser validates goto targets against the declared states.

#[test]
fn rejects_goto_to_unknown_state() {
    let body = "module m;\n\nmachine m8 {\n  initial A;\n  state A {\n    on e when g do act within 5 goto Nowhere;\n  }\n}\n";
    let (code, out) = parse_spec("goto_unknown", body);
    assert_ne!(
        code,
        Some(0),
        "goto to an undeclared state must not parse:\n{out}"
    );
    assert!(
        out.contains("Nowhere"),
        "error must name the unknown target; output:\n{out}"
    );
}

// ---- Gate 7: negative control -- keywords stay unreserved ----------------------
// The corpus uses `machine`, `state`, `on`, `when`, `goto` as ordinary
// identifiers. Reserving any of them would break specs that compile today, so
// the recognition must stay contextual: `machine` NOT followed by an Ident is
// an ordinary expression, and this must keep parsing.

#[test]
fn machine_as_ordinary_identifier_still_parses() {
    let body = "module m;\n\nfn f(machine: u64) -> u64 { return machine; }\n\ntest machine_is_just_a_name { assert_eq(f(1), 1); }\n";
    let (code, out) = parse_spec("kw_as_ident", body);
    assert_eq!(
        code,
        Some(0),
        "`machine` as a parameter name must still parse; output:\n{out}"
    );
}

#[test]
fn bare_machine_assignment_does_not_enter_the_ecsm_arm() {
    let body = "module m;\n\nvar machine : u64 = 7;\ntest machine_var { assert_eq(machine, 7); }\n";
    let (code, out) = parse_spec("kw_assign", body);
    assert_eq!(
        code,
        Some(0),
        "`machine = 7` (Ident followed by `:`) must parse as an ordinary declaration; output:\n{out}"
    );
}
