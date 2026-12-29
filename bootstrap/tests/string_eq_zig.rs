//! `==` / `!=` on strings is the emitter's job (#5162).
//!
//! Zig has no `==` for `[]const u8`: "operator == not allowed for type
//! '[]const u8'". The Zig emitter already lowered a comparison to
//! `std.mem.eql(u8, a, b)` when one side was a string LITERAL, a parameter
//! declared `str`, or a struct field declared `str`. It missed the shape the
//! automation specs actually write -- two module-level string constants, or a
//! string parameter against a string constant:
//!
//!     if source == SOURCE_MEETING { ... }
//!     assert(DIGEST_DOOR != TOOL)
//!     assert(mail_ball("us") == BALL_OURS)
//!
//! so `t27c test-report` reported every such spec BLOCKED (ball-board,
//! mail-push) and none of their tests ran.
//!
//! What makes a name a string is read off its DECLARATION, never inferred: a
//! module const declared `: str` (or untyped and initialised by a string
//! literal), a parameter or local declared `str`, a call to a function this
//! spec declares `-> str`. A numeric comparison must keep its plain `==`.
//!
//! #14477 adds the Zig 0.17.1 array-repeat leg here: a typed repeat lowers to
//! `@as([N]T, @splat(V))` (not `[_]T{V}** N`, which Zig 0.17.1 rejects in a
//! struct literal, and not `@splat(V) ** N`, which has no result type), an
//! untyped repeat emits `@compileError`, and the compile leg is probed with
//! `zig version` -- `zig --version` exits 1 on 0.17.1 and used to silently
//! skip it.

use std::io::Write;
use std::path::Path;
use std::process::Command;

fn write_spec(src: &str) -> (std::path::PathBuf, std::path::PathBuf) {
    // Keyed by a counter: two tests must not share a directory that each one
    // deletes on the way out.
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("t27-streq-{}-{}", std::process::id(), n));
    std::fs::create_dir_all(&dir).expect("temp dir");
    let path = dir.join("streq.t27");
    let mut f = std::fs::File::create(&path).expect("write spec");
    f.write_all(src.as_bytes()).expect("write spec");
    (dir, path)
}

fn gen_zig(src: &str) -> String {
    let (dir, path) = write_spec(src);
    let out = Command::new(env!("CARGO_BIN_EXE_t27c"))
        .arg("gen")
        .arg(&path)
        .output()
        .expect("run t27c");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "t27c gen failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    String::from_utf8_lossy(&out.stdout).to_string()
}

fn gen_zig_kept(src: &str) -> (std::path::PathBuf, String) {
    let (dir, path) = write_spec(src);
    let out = Command::new(env!("CARGO_BIN_EXE_t27c"))
        .arg("gen")
        .arg(&path)
        .output()
        .expect("run t27c");
    assert!(
        out.status.success(),
        "t27c gen failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    (dir, String::from_utf8_lossy(&out.stdout).to_string())
}

/// Probe the toolchain with `zig version`, NOT `zig --version`: Zig 0.17.1
/// rejects `--version` (exit 1), and the old check treated that as "zig
/// unavailable", silently skipping the compile leg. Return None only when zig
/// is not installed at all; an installed zig whose version probe fails is a
/// hard error so the compile leg can never silently skip.
fn zig_version() -> Option<String> {
    match Command::new("zig").arg("version").output() {
        Ok(out) if out.status.success() => {
            Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
        }
        Ok(out) => panic!(
            "zig is installed but `zig version` failed (not a missing-zig condition): {}",
            String::from_utf8_lossy(&out.stderr)
        ),
        Err(_) => None,
    }
}

fn compile_generated(dir: &std::path::Path, z: &str, name: &str) -> std::process::Output {
    let zig_path = dir.join(name);
    std::fs::write(&zig_path, z).expect("write generated zig");
    Command::new("zig")
        .arg("test")
        .arg(&zig_path)
        .output()
        .expect("run zig test")
}

fn skip_without_zig() -> bool {
    match zig_version() {
        Some(_) => false,
        None => {
            eprintln!("zig not on PATH -- skipping the compile leg");
            true
        }
    }
}

const SPEC: &str = r#"module streq {
    pub const KIND : str = "automation";
    pub const OTHER : str = "mail";
    pub const UNTYPED = "automation";
    pub const LIMIT : u32 = 3;

    fn is_kind(source: str) -> bool {
        return source == KIND;
    }

    fn not_other(source: str) -> bool {
        return source != OTHER;
    }

    fn label() -> str {
        return KIND;
    }

    fn local_match(source: str) -> bool {
        let want: str = "automation";
        return source == want;
    }

    fn at_limit(n: u32) -> bool {
        return n == LIMIT;
    }

    fn not_at_limit(n: u32) -> bool {
        return n != LIMIT;
    }

    test "a literal operand" {
        assert(KIND == "automation");
    }

    test "two string consts" {
        assert(KIND != OTHER);
        assert(KIND == UNTYPED);
    }

    test "a string param against a string const" {
        assert(is_kind("automation"));
        assert(!is_kind("mail"));
        assert(not_other("automation"));
        assert(!not_other("mail"));
    }

    test "a str-returning call against a const" {
        assert(label() == KIND);
    }

    test "a str local" {
        assert(local_match("automation"));
        assert(!local_match("mail"));
    }

    test "numbers keep plain equality" {
        assert(at_limit(3));
        assert(not_at_limit(4));
        assert(LIMIT == 3);
    }
}
"#;

#[test]
fn string_const_and_param_comparisons_lower_to_mem_eql() {
    let z = gen_zig(SPEC);
    for want in [
        // a literal operand (already handled before #5162 -- kept as a guard)
        "std.mem.eql(u8, KIND, \"automation\")",
        // const vs const, both directions of the operator
        "!std.mem.eql(u8, KIND, OTHER)",
        "std.mem.eql(u8, KIND, UNTYPED)",
        // a `str` param against a module const
        "std.mem.eql(u8, source, KIND)",
        "!std.mem.eql(u8, source, OTHER)",
        // a call to a fn declared `-> str`
        "std.mem.eql(u8, label(), KIND)",
        // a local declared `str`
        "std.mem.eql(u8, source, want)",
    ] {
        assert!(z.contains(want), "expected `{want}` in:\n{z}");
    }
}

#[test]
fn numeric_comparisons_keep_plain_operators() {
    let z = gen_zig(SPEC);
    assert!(z.contains("n == LIMIT"), "numeric == must stay plain:\n{z}");
    assert!(z.contains("n != LIMIT"), "numeric != must stay plain:\n{z}");
    assert!(z.contains("LIMIT == 3"), "numeric == must stay plain:\n{z}");
    assert!(
        !z.contains("std.mem.eql(u8, n,") && !z.contains("std.mem.eql(u8, LIMIT"),
        "a numeric operand must never reach std.mem.eql:\n{z}"
    );
}

#[test]
fn a_local_str_does_not_leak_into_the_next_function() {
    // `want` is a string only inside `local_match`; a numeric `want` elsewhere
    // must keep its plain `==`.
    let src = r#"module leak {
    fn a(source: str) -> bool {
        let want: str = "x";
        return source == want;
    }
    fn b(want: u32) -> bool {
        return want == 3;
    }
}
"#;
    let z = gen_zig(src);
    assert!(z.contains("std.mem.eql(u8, source, want)"), "{z}");
    assert!(z.contains("want == 3"), "the numeric param leaked into string_names:\n{z}");
}

/// End to end: the generated tests compile and PASS under `zig test`, through
/// the same `test-report` path that reported the automation specs BLOCKED.
/// Skipped only when zig is not installed; an installed zig whose version
/// probe fails is a hard error (see zig_version).
#[test]
fn test_report_runs_the_string_tests() {
    if skip_without_zig() {
        return;
    }
    let (dir, path) = write_spec(SPEC);
    let out = Command::new(env!("CARGO_BIN_EXE_t27c"))
        .arg("test-report")
        .arg(&path)
        .output()
        .expect("run t27c test-report");
    let _ = std::fs::remove_dir_all(&dir);
    let text = format!(
        "{}{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(!text.contains("BLOCKED"), "the spec must compile:\n{text}");
    let count = |label: &str| -> Option<u32> {
        text.lines()
            .map(str::trim)
            .find(|l| l.starts_with(label))
            .and_then(|l| l[label.len()..].trim().parse().ok())
    };
    assert_eq!(count("tests"), Some(6), "{text}");
    assert_eq!(count("pass"), Some(6), "{text}");
    assert_eq!(count("FAIL"), Some(0), "{text}");
}

// D-1: `id: str` in an imported module must not turn `id: u16` into a slice.
#[test]
fn imported_string_name_does_not_poison_a_numeric_parameter() {
    let d = std::env::temp_dir().join(format!("t27-d1-{}/specs/repro", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let w = |f: &str, s: &str| std::fs::write(d.join(f), s).unwrap();
    w("a.t27", "module d1_a;\npub const ARR : [3]u16 = [1,2,3];\npub fn contains(id: u16) -> bool {\n var i : usize = 0;\n while (i < 3) { if (ARR[i] == id) { return true; } i = i + 1; }\n return false; }");
    w("c.t27", "module d1_c;\npub const id : str = \"s\";\n");
    w("b.t27", "module d1_b;\nuse repro::a;\nuse repro::c;\ntest \"i\" { assert a::contains(2) == true; }\n");
    let o = Command::new(env!("CARGO_BIN_EXE_t27c")).arg("gen").arg(d.join("b.t27")).output().unwrap();
    let z = String::from_utf8_lossy(&o.stdout).to_string();
    let _ = std::fs::remove_dir_all(d.parent().unwrap().parent().unwrap());
    assert!(o.status.success() && !z.contains("std.mem.eql(u8, ARR[i]") && z.contains("ARR[i] == id"), "D-1:\n{z}");
}

#[test]
fn integer_single_element_repeat_uses_typed_literal() { // #14110
    let src = r#"module s {
  struct P { a: [5]u8 }
  fn f() -> u8 {
    var b : [8]u8 = [0] ** 8;
    var p : P = P { a = [0] ** 5 };
    var x : [4]f64 = [0.0] ** 4;
    _ = b; _ = p; _ = x;
    return 0;
  }
  test "f builds the repeats" { try std.testing.expectEqual(@as(u8, 0), f()); }
}
"#;
    let (dir, z) = gen_zig_kept(src);
    // Zig 0.17.1 rejects `@splat(V) ** N` and the spaced `**` operator.
    // @as([N]T, @splat(V)) supplies the result type and compiles in a local
    // and in a struct-literal field.
    assert!(
        z.contains("@as([(8)]u8, @splat(0))")
            && z.contains("@as([(5)]u8, @splat(0))")
            && z.contains("@as([(4)]f64, @splat(0.0))")
            && !z.contains("@splat(0) **")
            && !z.contains("] ** "),
        "{z}"
    );
    if skip_without_zig() {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let out = compile_generated(&dir, &z, "s.zig");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "generated Zig does not compile:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn array_repeat_in_struct_field_and_local_compiles() { // typed repeat
    let src = r#"module rt {
  pub struct W {
    node_kind: [2048]u8,
    node_id: [2048]u64,
  }
  pub fn make() -> W {
    var buf: [70000]u8 = [0] ** 70000;
    return W { node_kind: [0] ** 2048, node_id: [0] ** 2048 };
  }
  test "make builds the typed repeats" {
    const w = make();
    try std.testing.expectEqual(@as(usize, 2048), w.node_kind.len);
    try std.testing.expectEqual(@as(usize, 2048), w.node_id.len);
  }
}
"#;
    let (dir, z) = gen_zig_kept(src);
    assert!(
        z.contains("@as([(2048)]u8, @splat(0))")
            && z.contains("@as([(2048)]u64, @splat(0))")
            && z.contains("@as([(70000)]u8, @splat(0))")
            && !z.contains("@splat(0) **")
            && !z.contains("] ** "),
        "{z}"
    );

    // The synthetic spec has a test block that calls make(), so `zig test`
    // analyzes make() and its local buf -- the old test had no test block and
    // never compiled the shape at all.
    if skip_without_zig() {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let out = compile_generated(&dir, &z, "rt.zig");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "generated Zig does not compile:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn nested_and_save_restore_repeats_keep_element_types() { // #14477
    // A u8 local, an f64 local, another u8 local, then a u16 struct-field
    // repeat: the element type must be saved/restored around every repeat so
    // the second u8 and the struct field do not inherit the f64 type.
    let src = r#"module rt {
  pub struct W { a: [4]u8, b: [8]f64, c: [6]u8, d: [3]u16 }
  pub fn make() -> W {
    var u: [4]u8 = [0] ** 4;
    var d: [8]f64 = [0.0] ** 8;
    var u2: [6]u8 = [7] ** 6;
    return W { a = u, b = d, c = u2, d = [9] ** 3 };
  }
  test "nested and save/restore repeats keep types" {
    const w = make();
    try std.testing.expectEqual(@as(usize, 4), w.a.len);
    try std.testing.expectEqual(@as(usize, 8), w.b.len);
    try std.testing.expectEqual(@as(usize, 6), w.c.len);
    try std.testing.expectEqual(@as(usize, 3), w.d.len);
    try std.testing.expectEqual(@as(u8, 7), w.c[0]);
    try std.testing.expectEqual(@as(u16, 9), w.d[0]);
  }
}
"#;
    let (dir, z) = gen_zig_kept(src);
    assert!(
        z.contains("@as([(4)]u8, @splat(0))")
            && z.contains("@as([(8)]f64, @splat(0.0))")
            && z.contains("@as([(6)]u8, @splat(7))")
            && z.contains("@as([(3)]u16, @splat(9))"),
        "{z}"
    );
    assert!(!z.contains("@splat(0) **"), "old spaced splat repeat:\n{z}");
    if skip_without_zig() {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let out = compile_generated(&dir, &z, "rt.zig");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "nested/save-restore Zig does not compile:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn untyped_repeat_emits_compile_error() { // #14477
    let src = r#"module rt {
  pub fn make() -> u8 {
    var x = [0] ** 4;
    _ = x;
    return 0;
  }
  test "untyped repeat" { try std.testing.expectEqual(@as(u8, 0), make()); }
}
"#;
    let (dir, z) = gen_zig_kept(src);
    assert!(
        z.contains("@compileError(\"array repeat needs a known element type (#13591)\")"),
        "untyped repeat did not refuse with @compileError:\n{z}"
    );
    assert!(!z.contains("@as(["), "untyped repeat emitted a typed repeat:\n{z}");
    if skip_without_zig() {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let out = compile_generated(&dir, &z, "rt.zig");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        !out.status.success(),
        "untyped repeat compiled instead of refusing:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("array repeat needs a known element type"),
        "zig did not surface the @compileError:\n{err}"
    );
}

#[test]
fn multi_element_repeat_emits_compile_error() { // #14477
    let src = r#"module rt {
  pub fn make() -> u8 {
    var x = [0, 1] ** 4;
    _ = x;
    return 0;
  }
  test "multi-element repeat" { try std.testing.expectEqual(@as(u8, 0), make()); }
}
"#;
    let (dir, z) = gen_zig_kept(src);
    assert!(
        z.contains("@compileError(\"multi-element repeat has no Zig lowering (#13591)\")"),
        "multi-element repeat did not refuse with @compileError:\n{z}"
    );
    if skip_without_zig() {
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let out = compile_generated(&dir, &z, "rt.zig");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        !out.status.success(),
        "multi-element repeat compiled instead of refusing:\n{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("multi-element repeat has no Zig lowering"),
        "zig did not surface the @compileError:\n{err}"
    );
}

#[test]
fn work_graph_spec_compiles_end_to_end() { // #14477
    let Some(_) = zig_version() else {
        eprintln!("zig not on PATH -- skipping the end-to-end leg");
        return;
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("repo root")
        .to_path_buf();
    let spec = root.join("specs/t27f/work_graph.t27");
    let src = std::fs::read_to_string(&spec)
        .unwrap_or_else(|e| panic!("read {}: {e}", spec.display()));
    // Generate from the REAL spec path, not a temp copy: cross-module imports
    // (t27f::spec_graph, queen::actors, tri::crypto, the fixture) resolve
    // relative to the spec's directory, and a copy in /tmp loses them.
    let (dir, _path) = write_spec(&src);
    let out = Command::new(env!("CARGO_BIN_EXE_t27c"))
        .arg("gen")
        .arg(&spec)
        .output()
        .expect("run t27c gen work_graph");
    assert!(
        out.status.success(),
        "t27c gen specs/t27f/work_graph.t27 failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let z = String::from_utf8_lossy(&out.stdout).to_string();
    assert!(
        z.contains("@as([(2048)]u8, @splat(0))")
            && z.contains("@as([(8192)]u16, @splat(0))"),
        "work_graph new_graph/edges lack typed repeats:\n{z}"
    );
    assert!(
        !z.contains("@splat(0) **") && !z.contains("] ** "),
        "work_graph still has the old spaced splat repeat:\n{z}"
    );

    // Generate the spec to a temp .t27 (write_spec) and compile the emitted
    // Zig with `zig test`; the spec's own test blocks must pass.
    let zig_path = dir.join("work_graph.zig");
    std::fs::write(&zig_path, &z).expect("write generated zig");
    let out = Command::new("zig")
        .arg("test")
        .arg(&zig_path)
        .current_dir(&dir)
        .output()
        .expect("run zig test work_graph");
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        out.status.success(),
        "actual specs/t27f/work_graph.t27 does not compile/test:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
}