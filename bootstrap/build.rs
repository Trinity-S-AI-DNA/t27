//! Hard language guard: fail `cargo build` if Cyrillic appears in specs or unlisted docs.
//! See docs/nona-03-manifest/SOUL.md Law #1, architecture/ADR-004-language-policy.md, docs/T27-CONSTITUTION.md Article LANG-EN.

use sha2::{Digest, Sha256};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const ERR_HEAD: &str = "t27c LANGUAGE POLICY VIOLATION";

fn is_cyrillic(c: char) -> bool {
    matches!(c, '\u{0400}'..='\u{04ff}')
}

fn load_allowlist(root: &Path) -> HashSet<String> {
    let p = root.join("docs/.legacy-non-english-docs");
    let mut set = HashSet::new();
    let Ok(txt) = fs::read_to_string(&p) else {
        return set;
    };
    for line in txt.lines() {
        let line = line.split('#').next().unwrap_or("").trim();
        if !line.is_empty() {
            set.insert(line.replace('\\', "/"));
        }
    }
    set
}

fn collect_files(dir: &Path, ext: &str, out: &mut Vec<PathBuf>) {
    let Ok(rd) = fs::read_dir(dir) else {
        return;
    };
    for ent in rd.flatten() {
        let p = ent.path();
        if p.is_dir() {
            collect_files(&p, ext, out);
        } else if p.extension().and_then(|e| e.to_str()) == Some(ext) {
            out.push(p);
        }
    }
}

fn scan_cyrillic(
    path: &Path,
    rel_posix: &str,
    allow: &HashSet<String>,
) -> Result<(), String> {
    if allow.contains(rel_posix) {
        return Ok(());
    }
    let content = fs::read_to_string(path).map_err(|e| {
        format!("{ERR_HEAD}: cannot read {rel_posix}: {e}\nSee docs/nona-03-manifest/SOUL.md Law #1.")
    })?;
    for (line_no, line) in content.lines().enumerate() {
        for (col, c) in line.chars().enumerate() {
            if is_cyrillic(c) {
                let snippet: String = line.chars().take(120).collect();
                return Err(format!(
                    "{ERR_HEAD}: Cyrillic character U+{:04X} ('{}') in file {}\n\
                     Location: line {}, column {}\n\
                     Snippet: {}\n\
                     Fix: use English only in first-party sources and docs.\n\
                     Docs: docs/nona-03-manifest/SOUL.md Law #1, architecture/ADR-004-language-policy.md, docs/T27-CONSTITUTION.md (LANG-EN).\n\
                     If this file is grandfathered non-English, add its repo-relative path to docs/.legacy-non-english-docs (Architect approval only).",
                    c as u32,
                    c,
                    rel_posix,
                    line_no + 1,
                    col + 1,
                    snippet
                ));
            }
        }
    }
    Ok(())
}

fn rel_from_root(root: &Path, file: &Path) -> String {
    file.strip_prefix(root)
        .unwrap_or(file)
        .to_string_lossy()
        .replace('\\', "/")
}

fn rerun_line(_manifest_dir: &Path, root: &Path, file: &Path) {
    let rel = file.strip_prefix(root).unwrap_or(file);
    let flag = Path::new("..").join(rel);
    let s = flag.to_string_lossy().to_string();
    println!("cargo:rerun-if-changed={}", s);
}

/// The frozen compiler core (FROZEN.md section 4, CANON.md M5): every `*.rs`
/// file under this directory is sealed by bootstrap/stage0/FROZEN_HASH.
const FROZEN_DIR: &str = "bootstrap/src/compiler";
/// The single file seal v1 covered before the core was split into modules for
/// build parallelism. A v1 tree has this file and no FROZEN_DIR; if it exists
/// it is part of the frozen surface, so a v1 seal still checks a v1 tree.
const FROZEN_V1_FILE: &str = "bootstrap/src/compiler.rs";
const FROZEN_SEAL: &str = "bootstrap/stage0/FROZEN_HASH";

/// Repo-relative paths of the frozen surface, sorted.
fn frozen_surface(root: &Path) -> Vec<String> {
    let mut files = Vec::new();
    collect_files(&root.join(FROZEN_DIR), "rs", &mut files);
    let v1 = root.join(FROZEN_V1_FILE);
    if v1.is_file() {
        files.push(v1);
    }
    let mut rels: Vec<String> = files.iter().map(|p| rel_from_root(root, p)).collect();
    rels.sort();
    rels
}

fn sha256_hex(path: &Path) -> Result<String, std::io::Error> {
    Ok(format!("{:x}", Sha256::digest(fs::read(path)?)))
}

/// Seal v2: FROZEN_HASH holds optional `#` comment lines, then one operational
/// line `<64-hex-sha256> <repo-relative-path>` per file of the frozen surface,
/// sorted by path. The build fails unless every line parses, every sealed file
/// exists and hashes to its line, and the sealed set equals the surface: a new
/// unsealed file under FROZEN_DIR fails, and so does a sealed file that was
/// deleted. Every problem found is reported, not only the first.
fn check_frozen_seal(manifest_dir: &Path, root: &Path) {
    let seal_path = root.join(FROZEN_SEAL);
    let seal_text = fs::read_to_string(&seal_path).unwrap_or_else(|e| {
        panic!(
            "t27c FROZEN HASH violation: cannot read {FROZEN_SEAL}: {e}\n\
             See FROZEN.md section 4 and CANON.md M5."
        )
    });
    rerun_line(manifest_dir, root, &seal_path);
    // A directory entry makes cargo rerun this script when a file is added to
    // or removed from the frozen surface, not only when a sealed file changes.
    let dir = root.join(FROZEN_DIR);
    if dir.is_dir() {
        rerun_line(manifest_dir, root, &dir);
    }

    let mut problems: Vec<String> = Vec::new();
    let mut sealed: Vec<(String, String)> = Vec::new(); // (path, digest)
    for (no, raw) in seal_text.lines().enumerate() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = line.split_whitespace().collect();
        let digest_ok = fields.first().is_some_and(|d| {
            d.len() == 64 && d.bytes().all(|b| b.is_ascii_hexdigit())
        });
        if fields.len() != 2 || !digest_ok {
            problems.push(format!(
                "line {} is not `<64-hex-sha256> <repo-relative-path>`: `{line}`",
                no + 1
            ));
            continue;
        }
        sealed.push((fields[1].to_string(), fields[0].to_ascii_lowercase()));
    }
    if sealed.is_empty() && problems.is_empty() {
        problems.push("the seal has no operational line".to_string());
    }
    for pair in sealed.windows(2) {
        if pair[0].0 == pair[1].0 {
            problems.push(format!("{} is sealed twice", pair[0].0));
        } else if pair[0].0 > pair[1].0 {
            problems.push(format!(
                "lines are not sorted by path: {} comes before {}",
                pair[0].0, pair[1].0
            ));
        }
    }

    let surface = frozen_surface(root);
    for (rel, want) in &sealed {
        let path = root.join(rel);
        if !surface.contains(rel) {
            if path.is_file() {
                problems.push(format!(
                    "{rel} is sealed but is not part of the frozen surface \
                     ({FROZEN_DIR}/**/*.rs)"
                ));
            } else {
                problems.push(format!("{rel} is sealed but does not exist (sealed {want})"));
            }
            continue;
        }
        rerun_line(manifest_dir, root, &path);
        match sha256_hex(&path) {
            Ok(live) if &live == want => {}
            Ok(live) => problems.push(format!(
                "{rel} has changed without a seal update.\n      \
                 Expected seal: {want}\n      \
                 Live hash:     {live}"
            )),
            Err(e) => problems.push(format!("cannot read {rel}: {e}")),
        }
    }
    for rel in &surface {
        if !sealed.iter().any(|(p, _)| p == rel) {
            let live = sha256_hex(&root.join(rel)).unwrap_or_else(|e| format!("unreadable: {e}"));
            problems.push(format!(
                "{rel} is part of the frozen surface but has no seal line (live hash {live})"
            ));
        }
    }

    if !problems.is_empty() {
        let list: Vec<String> = problems.iter().map(|p| format!("  - {p}")).collect();
        panic!(
            "t27c FROZEN HASH violation: the compiler core does not match {FROZEN_SEAL}.\n\
             {}\n\
             The seal holds one `<64-hex-sha256> <repo-relative-path>` line per *.rs file\n\
             under {FROZEN_DIR}/, sorted by path (FROZEN.md section 4).\n\
             If the change is deliberate, run the freeze ceremony (M5) from the repo root,\n\
             `cargo run --release -p tri -- reseal write`, which rewrites the seal from\n\
             the live files. The tri crate does not depend on\n\
             t27c, so it builds and runs while this check fails. An already-built t27c\n\
             prints the same lines (`./target/release/t27c frozen-digest`), but\n\
             `cargo run -p t27c -- frozen-digest` cannot: it rebuilds t27c and stops here.\n\
             See FROZEN.md section 5 and CANON.md M5.",
            list.join("\n")
        );
    }
}

/// Facts about the frozen surface that `t27c` itself reports, handed to the
/// crate as compile-time environment so the list of sealed files lives here
/// only: `t27c frozen-digest` reads the paths, `t27c version` the line count.
/// Emitted before the repository check, because the crate needs them to compile
/// outside the repository as well (the core is inside the package).
fn emit_frozen_env(manifest_dir: &Path) {
    println!("cargo:rustc-env=T27C_FROZEN_DIR={FROZEN_DIR}");
    println!("cargo:rustc-env=T27C_FROZEN_V1_FILE={FROZEN_V1_FILE}");
    println!("cargo:rustc-env=T27C_FROZEN_SEAL={FROZEN_SEAL}");
    let in_package = |rel: &str| manifest_dir.join(rel.strip_prefix("bootstrap/").unwrap_or(rel));
    let mut files = Vec::new();
    collect_files(&in_package(FROZEN_DIR), "rs", &mut files);
    let v1 = in_package(FROZEN_V1_FILE);
    if v1.is_file() {
        files.push(v1);
    }
    let loc: usize = files
        .iter()
        .filter_map(|p| fs::read_to_string(p).ok())
        .map(|s| s.lines().count())
        .sum();
    println!("cargo:rustc-env=T27C_COMPILER_LOC={loc}");
}

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let root = manifest_dir
        .parent()
        .expect("bootstrap crate must live one level below repo root")
        .to_path_buf();

    // Everything below enforces REPOSITORY policy -- no Cyrillic in repo-owned
    // Rust, the M5 freeze -- by reading files that live outside this package:
    // ../docs/.legacy-non-english-docs and the like. A published crate is
    // unpacked on its own, so `..` is a build directory and those files are not
    // there. The script then died with a bare "No such file or directory" and
    // took `cargo publish` with it, which is why t27c had never been published.
    //
    // Those checks are about this repository, not about the crate a downstream
    // user is compiling. Outside the repository they are skipped, and said so.
    emit_frozen_env(&manifest_dir);

    let in_repo = root.join("Cargo.toml").is_file() && root.join("specs").is_dir();
    if !in_repo {
        println!(
            "cargo:warning=t27c: built outside the t27 repository; repository policy checks skipped"
        );
        println!("cargo:rerun-if-changed=build.rs");
        return;
    }

    let allow = load_allowlist(&root);

    // --- Bootstrap compiler sources: no Cyrillic in repo-owned Rust ---
    let boot_src = manifest_dir.join("src");
    if boot_src.is_dir() {
        let mut rs_files = Vec::new();
        collect_files(&boot_src, "rs", &mut rs_files);
        for path in &rs_files {
            let rel = rel_from_root(&root, path);
            if let Err(msg) = scan_cyrillic(path, &rel, &HashSet::new()) {
                panic!("{msg}");
            }
            rerun_line(&manifest_dir, &root, path);
        }
    }
    let boot_tests = manifest_dir.join("tests");
    if boot_tests.is_dir() {
        let mut rs_files = Vec::new();
        collect_files(&boot_tests, "rs", &mut rs_files);
        for path in &rs_files {
            let rel = rel_from_root(&root, path);
            if let Err(msg) = scan_cyrillic(path, &rel, &HashSet::new()) {
                panic!("{msg}");
            }
            rerun_line(&manifest_dir, &root, path);
        }
    }

    // --- .t27 / .tri under specs/: no Cyrillic ever (no allowlist) ---
    let specs = root.join("specs");
    if specs.is_dir() {
        let mut spec_files = Vec::new();
        collect_files(&specs, "t27", &mut spec_files);
        collect_files(&specs, "tri", &mut spec_files);
        for path in &spec_files {
            let rel = rel_from_root(&root, path);
            if let Err(msg) = scan_cyrillic(path, &rel, &HashSet::new()) {
                panic!("{msg}");
            }
            rerun_line(&manifest_dir, &root, path);
        }
    }

    // --- First-party Markdown (same rules as CI script) ---
    for dir in ["docs", "architecture", "clara-bridge", "conformance"] {
        let base = root.join(dir);
        if !base.is_dir() {
            continue;
        }
        let mut md_files = Vec::new();
        collect_files(&base, "md", &mut md_files);
        for path in md_files {
            let rel = rel_from_root(&root, &path);
            if let Err(msg) = scan_cyrillic(&path, &rel, &allow) {
                // W689: this was `eprintln!`. Cargo parses `cargo:` directives
                // from a build script's STDOUT only, so every Markdown language
                // violation was written to a stream nobody reads -- the check
                // ran, found the files, and reported to no one. Lesson 384 even
                // asserts these "emit build warnings"; they never did.
                println!("cargo:warning={msg}");
            }
            rerun_line(&manifest_dir, &root, &path);
        }
    }
    // specs/**/*.md
    let specs_md = root.join("specs");
    if specs_md.is_dir() {
        let mut md_files = Vec::new();
        collect_files(&specs_md, "md", &mut md_files);
        for path in md_files {
            let rel = rel_from_root(&root, &path);
            if let Err(msg) = scan_cyrillic(&path, &rel, &allow) {
                // W689: this was `eprintln!`. Cargo parses `cargo:` directives
                // from a build script's STDOUT only, so every Markdown language
                // violation was written to a stream nobody reads -- the check
                // ran, found the files, and reported to no one. Lesson 384 even
                // asserts these "emit build warnings"; they never did.
                println!("cargo:warning={msg}");
            }
            rerun_line(&manifest_dir, &root, &path);
        }
    }
    for name in [
        "README.md",
        "AGENTS.md",
        "CLAUDE.md",
        "TASK.md",
        "SOUL.md",
        "OWNERS.md",
        "CONTRIBUTING.md",
        "SECURITY.md",
        "CODE_OF_CONDUCT.md",
    ] {
        let path = root.join(name);
        if path.is_file() {
            if let Err(msg) = scan_cyrillic(&path, name, &allow) {
                // W689: this was `eprintln!`. Cargo parses `cargo:` directives
                // from a build script's STDOUT only, so every Markdown language
                // violation was written to a stream nobody reads -- the check
                // ran, found the files, and reported to no one. Lesson 384 even
                // asserts these "emit build warnings"; they never did.
                println!("cargo:warning={msg}");
            }
            rerun_line(&manifest_dir, &root, &path);
        }
    }

    // --- FROZEN_HASH seal enforcement for the compiler core bootstrap/src/compiler/ ---
    // FROZEN.md section 4.1: every cargo build must verify the frozen compiler surface.
    check_frozen_seal(&manifest_dir, &root);

    println!("cargo:rerun-if-changed=../docs/.legacy-non-english-docs");
    println!("cargo:rerun-if-changed=build.rs");
}
