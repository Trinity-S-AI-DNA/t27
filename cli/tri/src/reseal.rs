//! Recompute `bootstrap/stage0/FROZEN_HASH` from the files it seals.
//!
//! The seal is a drift detector: `bootstrap/build.rs` refuses to build while
//! it disagrees with the compiler core. Moving it alongside a deliberate
//! compiler change is routine -- 178 of the 184 commits touching the core in
//! the thirty days before this command existed did exactly that -- and the
//! shell for it was retyped each time.
//!
//! Seal v2 (FROZEN.md section 4): the core is the module directory
//! `bootstrap/src/compiler/`, split from one 44,636-line file so that a release
//! build hands LLVM several codegen units instead of one. The seal holds one
//! `<64-hex-sha256> <repo-relative-path>` line per `*.rs` file there, sorted by
//! path. Seal v1 held one such line for `bootstrap/src/compiler.rs`; that file
//! is still part of the surface whenever it exists, so a v1 tree reseals too.
//!
//! The case worth a command, though, is the MERGE. When two branches both
//! changed the compiler, git leaves `FROZEN_HASH` conflicted with two candidate
//! hashes, and **neither one is correct**: each describes its own side's file,
//! not the merged one. Measured on a real conflict:
//!
//!   ours   8e62cacb81c6e84d
//!   theirs 4f003654a44a4348
//!   truth  6e2bad56817414a6
//!
//! Resolving that conflict the way conflicts are usually resolved -- pick a
//! side -- writes a seal for a file that does not exist. `build.rs` catches it,
//! so the cost is confusion rather than corruption, but the reflex is wrong and
//! the command exists to remove the temptation. With one line per module a
//! conflict is rarer (two branches must touch the same module), and the answer
//! is the same: recompute, never pick.
use anyhow::{Context, Result};
use clap::Subcommand;
use sha2::{Digest, Sha256};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

#[derive(Subcommand)]
pub enum ResealCmd {
    /// Rewrite FROZEN_HASH from the current bytes of the sealed files.
    Write,
    /// Report whether the seal matches, and exit non-zero if it does not.
    Check,
}

/// The frozen compiler core: every `*.rs` file under this directory. The same
/// constant lives in `bootstrap/build.rs` as `FROZEN_DIR`; a test below holds
/// the two together.
const SEALED_DIR: &str = "bootstrap/src/compiler";
/// The single file seal v1 covered. Part of the surface only if it exists.
const SEALED_V1: &str = "bootstrap/src/compiler.rs";
const SEAL: &str = "bootstrap/stage0/FROZEN_HASH";

fn repo_root() -> Result<PathBuf> {
    let out = std::process::Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .context("running `git rev-parse --show-toplevel`")?;
    if !out.status.success() {
        anyhow::bail!("not inside a git repository");
    }
    Ok(PathBuf::from(String::from_utf8(out.stdout)?.trim()))
}

/// The operational lines of a seal file, the way `bootstrap/build.rs` reads
/// them: every non-empty line that is not a `#` comment, trimmed.
///
/// An earlier version of this command compared the WHOLE trimmed line against
/// a bare digest, so on the real two-token file the comparison could never
/// hold: `reseal check` printed two identical hashes and exited 1 on every
/// clean checkout, and `reseal write` then wrote the digest alone, deleting the
/// path token that `3d3b5b858` (#3280) had just restored. Nothing caught it
/// because every fixture in this module was a bare hash; the fixtures below
/// carry the real shape.
fn seal_lines(raw: &str) -> Vec<&str> {
    raw.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect()
}

/// One operational line as `(digest, path)`. A bare digest has an empty path;
/// `build.rs` rejects such a line, and `check` reports it as a difference.
fn parse_line(line: &str) -> (&str, &str) {
    let mut it = line.split_whitespace();
    (it.next().unwrap_or(""), it.next().unwrap_or(""))
}

/// The leading block of `#` comment lines, which `write` keeps verbatim.
fn header(raw: &str) -> String {
    raw.lines()
        .take_while(|l| l.trim_start().starts_with('#'))
        .map(|l| format!("{l}\n"))
        .collect()
}

/// Every file of the frozen surface, repo-relative with `/`, sorted.
fn surface(root: &Path) -> Result<Vec<String>> {
    let mut out = Vec::new();
    let mut stack = vec![root.join(SEALED_DIR)];
    while let Some(dir) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&dir) else {
            continue;
        };
        for ent in rd.flatten() {
            let p = ent.path();
            if p.is_dir() {
                stack.push(p);
            } else if p.extension().and_then(|e| e.to_str()) == Some("rs") {
                out.push(p);
            }
        }
    }
    let v1 = root.join(SEALED_V1);
    if v1.is_file() {
        out.push(v1);
    }
    let mut rels = Vec::new();
    for p in out {
        let rel = p
            .strip_prefix(root)
            .with_context(|| format!("{} is outside {}", p.display(), root.display()))?;
        rels.push(rel.to_string_lossy().replace('\\', "/"));
    }
    rels.sort();
    Ok(rels)
}

fn sha_of(p: &Path) -> Result<String> {
    let bytes = std::fs::read(p).with_context(|| format!("reading {}", p.display()))?;
    let mut h = Sha256::new();
    h.update(&bytes);
    Ok(hex::encode(h.finalize()))
}

/// `(path, digest)` for every file of the surface, in path order.
fn expected(root: &Path) -> Result<Vec<(String, String)>> {
    let mut out = Vec::new();
    for rel in surface(root)? {
        let digest = sha_of(&root.join(&rel))?;
        out.push((rel, digest));
    }
    if out.is_empty() {
        anyhow::bail!("no *.rs file under {SEALED_DIR}/ (and no {SEALED_V1}): nothing to seal");
    }
    Ok(out)
}

/// The operational text of a seal: one `<digest> <path>` line per file.
///
/// Every line carries its path. `build.rs` matches lines to files BY that path,
/// so a digest written without it would be a line that seals nothing.
fn render(entries: &[(String, String)]) -> String {
    entries
        .iter()
        .map(|(path, digest)| format!("{digest} {path}\n"))
        .collect()
}

/// The operational lines of `raw`, normalised to single spaces, as text.
fn normalised(raw: &str) -> String {
    seal_lines(raw)
        .iter()
        .map(|l| format!("{}\n", l.split_whitespace().collect::<Vec<_>>().join(" ")))
        .collect()
}

/// What differs between a seal file and the live surface, one line per file.
fn differences(raw: &str, want: &[(String, String)]) -> Vec<String> {
    let mut have: BTreeMap<&str, &str> = BTreeMap::new();
    let mut out = Vec::new();
    for line in seal_lines(raw) {
        let (digest, path) = parse_line(line);
        if path.is_empty() {
            out.push(format!("  malformed  `{line}` (no path token)"));
        } else if have.insert(path, digest).is_some() {
            out.push(format!("  duplicate  {path}"));
        }
    }
    for (path, digest) in want {
        match have.remove(path.as_str()) {
            None => out.push(format!("  unsealed   {path}  (actual {})", short(digest))),
            Some(d) if d != digest => out.push(format!(
                "  changed    {path}  (seal {}, actual {})",
                short(d),
                short(digest)
            )),
            Some(_) => {}
        }
    }
    for path in have.keys() {
        out.push(format!("  stale      {path}  (sealed, but not part of the surface)"));
    }
    out
}

pub fn run(cmd: &ResealCmd) -> Result<()> {
    let root = repo_root()?;
    let seal = root.join(SEAL);

    let want = expected(&root)?;
    let want_text = render(&want);
    let raw =
        std::fs::read_to_string(&seal).with_context(|| format!("reading {}", seal.display()))?;
    // A conflicted seal is not a hash that happens to be wrong; it is two
    // hashes and some markers. Say so, rather than letting a trim() produce a
    // nonsense comparison against the first line.
    let conflicted = is_conflicted(&raw);

    match cmd {
        ResealCmd::Check => {
            if conflicted {
                println!("{SEAL} still holds conflict markers.");
                println!("Neither side is right after a merge: each hash describes its own");
                println!("side's bytes, not the merged ones. Run `tri reseal write`.");
                std::process::exit(1);
            }
            if normalised(&raw) == want_text {
                println!("seal matches: {} file(s) under {SEALED_DIR}/", want.len());
                return Ok(());
            }
            let diff = differences(&raw, &want);
            if diff.is_empty() {
                println!("every file is sealed with its live hash, but the lines are not");
                println!("sorted by path, which is the order `build.rs` requires.");
            } else {
                for d in &diff {
                    println!("{d}");
                }
            }
            println!();
            println!("`cargo build` in bootstrap/ checks every line and will refuse");
            println!("until the seal and the files agree.");
            println!("If the change to the compiler core is deliberate: tri reseal write");
            std::process::exit(1);
        }
        ResealCmd::Write => {
            let diff = if conflicted {
                println!("{SEAL} held conflict markers; every candidate discarded.");
                Vec::new()
            } else {
                differences(&raw, &want)
            };
            // Keep a leading comment block; a conflicted file has none worth
            // keeping, since the markers sit where the operational lines were.
            let text = format!("{}{want_text}", if conflicted { String::new() } else { header(&raw) });
            if !conflicted && text == raw {
                println!("seal already matches ({} file(s)); nothing written.", want.len());
                return Ok(());
            }
            // Write-then-rename: a seal truncated by an interrupted write is a
            // file that agrees with nothing, and the next reader cannot tell it
            // from a seal that was simply never updated.
            let tmp = seal.with_extension("tmp");
            std::fs::write(&tmp, &text).with_context(|| format!("writing {}", tmp.display()))?;
            std::fs::rename(&tmp, &seal)
                .with_context(|| format!("replacing {}", seal.display()))?;
            for d in &diff {
                println!("{d}");
            }
            println!("sealed {} file(s) under {SEALED_DIR}/", want.len());
        }
    }
    Ok(())
}

fn short(s: &str) -> String {
    let t: String = s.chars().take(16).collect();
    if t.is_empty() {
        "(empty)".into()
    } else {
        t
    }
}

/// Does this seal file hold a merge conflict rather than a hash?
///
/// Checked by line prefix, not by `contains`: a hash is 64 hex characters and
/// can never begin with `<`, `=` or `>`, but a `contains("=======")` would also
/// fire on a file that merely mentions one, and the point of this function is
/// to be trusted when it says the file is unusable.
fn is_conflicted(raw: &str) -> bool {
    raw.lines()
        .any(|l| l.starts_with("<<<<<<<") || l.starts_with("=======") || l.starts_with(">>>>>>>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The case this command exists for. A merged seal holds two hashes and
    /// neither is right, so the file has to be recognised as unusable rather
    /// than trimmed into a comparison against whichever line came first.
    #[test]
    fn a_conflicted_seal_is_not_a_hash() {
        let conflict =
            "<<<<<<< HEAD\n8e62cacb81c6e84d\n=======\n4f003654a44a4348\n>>>>>>> master\n";
        assert!(is_conflicted(conflict));

        // What `trim()` would have produced, had the marker gone unnoticed:
        // the first marker line, compared against a hash, reporting a plain
        // mismatch and sending the reader to fix the wrong thing.
        assert_eq!(conflict.trim().lines().next().unwrap(), "<<<<<<< HEAD");

        let clean = "4f003654a44a4348aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa\n";
        assert!(!is_conflicted(clean));
        assert!(!is_conflicted(""));
    }

    /// A hash is hex, so no legitimate seal can start with a marker character.
    #[test]
    fn a_real_seal_never_looks_conflicted() {
        for c in ["<", "=", ">"] {
            assert!(!"0123456789abcdef".starts_with(c));
        }
    }

    #[test]
    fn short_survives_an_empty_or_stubby_seal() {
        assert_eq!(short(""), "(empty)");
        assert_eq!(short("abc"), "abc");
        assert_eq!(short(&"a".repeat(64)), "a".repeat(16));
    }
}

#[cfg(test)]
mod seal_shape_tests {
    use super::*;

    /// The v1 shape, one line for the single sealed file.
    const REAL: &str =
        "23f03e8a97d5588d06cdb84d3e59baa03c5474d9a28ef361f9bc26bd9b72f6d1 bootstrap/src/compiler.rs\n";
    const DIGEST: &str = "23f03e8a97d5588d06cdb84d3e59baa03c5474d9a28ef361f9bc26bd9b72f6d1";

    fn tree(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("tri-reseal-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join(SEALED_DIR).join("sub")).unwrap();
        d
    }

    #[test]
    fn the_two_token_line_reads_as_digest_and_path() {
        assert_eq!(seal_lines(REAL), vec![REAL.trim()]);
        assert_eq!(parse_line(REAL.trim()), (DIGEST, "bootstrap/src/compiler.rs"));
    }

    /// This is the control. The old code compared `raw.trim()` against a bare
    /// digest; on the real shape that is never equal, so `check` reported a
    /// mismatch between two identical hashes on every clean checkout. If this
    /// assertion ever fails, the fixture has stopped reproducing the defect.
    #[test]
    fn the_whole_line_is_not_the_digest() {
        assert_ne!(
            REAL.trim(),
            DIGEST,
            "fixture no longer reproduces the defect: the seal must carry a path token"
        );
        assert_eq!(parse_line(REAL.trim()).0, REAL.trim().split(' ').next().unwrap());
    }

    #[test]
    fn a_bare_digest_has_no_path_and_is_reported() {
        assert_eq!(parse_line("abc"), ("abc", ""));
        let want = vec![("bootstrap/src/compiler/mod.rs".to_string(), DIGEST.to_string())];
        let diff = differences("abc\n", &want);
        assert!(diff[0].contains("malformed"), "{diff:?}");
        assert!(diff[1].contains("unsealed"), "{diff:?}");
    }

    #[test]
    fn comments_and_blank_lines_are_not_the_seal() {
        // Mirrors bootstrap/build.rs: blank lines and `#` lines are skipped.
        let raw = "\n# regenerated by tri reseal write\n\nabc def\nghi jkl\n";
        assert_eq!(seal_lines(raw), vec!["abc def", "ghi jkl"]);
        assert!(seal_lines("# only a comment\n").is_empty());
        assert!(seal_lines("").is_empty());
    }

    #[test]
    fn the_leading_comment_block_is_kept_and_nothing_else() {
        let raw = "# seal v2\n#   one line per module\nabc def\n# trailing\n";
        assert_eq!(header(raw), "# seal v2\n#   one line per module\n");
        assert_eq!(header(REAL), "");
    }

    /// The defect was in a write site, not in a predicate, so the guard goes
    /// there: every written line carries its path, and a written seal parses
    /// back to exactly the entries it was made from.
    #[test]
    fn the_rewrite_carries_every_path() {
        let entries = vec![
            ("bootstrap/src/compiler/a.rs".to_string(), "1".repeat(64)),
            ("bootstrap/src/compiler/b.rs".to_string(), "2".repeat(64)),
        ];
        let text = render(&entries);
        let back: Vec<(String, String)> = seal_lines(&text)
            .iter()
            .map(|l| {
                let (d, p) = parse_line(l);
                (p.to_string(), d.to_string())
            })
            .collect();
        assert_eq!(back, entries);
        assert_eq!(normalised(&text), text);

        let src = include_str!("reseal.rs");
        let bare = concat!("format!(\"{digest}", "\\n\")");
        assert_eq!(src.matches(bare).count(), 0, "a seal line is written without its path");
        let kept = concat!("format!(\"{digest} ", "{path}\\n\")");
        assert_eq!(src.matches(kept).count(), 1, "the write must carry the path");
    }

    #[test]
    fn the_surface_is_every_rs_file_under_the_directory_sorted() {
        let d = tree("surface");
        let dir = d.join(SEALED_DIR);
        std::fs::write(dir.join("mod.rs"), "x").unwrap();
        std::fs::write(dir.join("lexer.rs"), "x").unwrap();
        std::fs::write(dir.join("sub").join("deep.rs"), "x").unwrap();
        std::fs::write(dir.join("notes.txt"), "x").unwrap();
        assert_eq!(
            surface(&d).unwrap(),
            vec![
                "bootstrap/src/compiler/lexer.rs",
                "bootstrap/src/compiler/mod.rs",
                "bootstrap/src/compiler/sub/deep.rs",
            ]
        );
        // A v1 file beside the directory is part of the surface while it exists.
        std::fs::write(d.join(SEALED_V1), "x").unwrap();
        assert_eq!(surface(&d).unwrap()[0], SEALED_V1);
        std::fs::remove_dir_all(&d).ok();
    }

    /// The three ways a seal goes wrong, each named by its file.
    #[test]
    fn differences_name_the_changed_the_new_and_the_deleted_file() {
        let d = tree("diff");
        let dir = d.join(SEALED_DIR);
        std::fs::write(dir.join("a.rs"), "a").unwrap();
        std::fs::write(dir.join("b.rs"), "b").unwrap();
        let sealed = render(&expected(&d).unwrap());
        assert!(differences(&sealed, &expected(&d).unwrap()).is_empty());

        std::fs::write(dir.join("a.rs"), "a changed").unwrap();
        std::fs::write(dir.join("c.rs"), "c").unwrap();
        std::fs::remove_file(dir.join("b.rs")).unwrap();
        let diff = differences(&sealed, &expected(&d).unwrap());
        assert_eq!(diff.len(), 3, "{diff:?}");
        assert!(diff[0].contains("changed") && diff[0].contains("/a.rs"), "{diff:?}");
        assert!(diff[1].contains("unsealed") && diff[1].contains("/c.rs"), "{diff:?}");
        assert!(diff[2].contains("stale") && diff[2].contains("/b.rs"), "{diff:?}");
        std::fs::remove_dir_all(&d).ok();
    }

    /// A v1 seal against a split tree is not silently accepted: its one line
    /// names a file that is gone, and every module is unsealed.
    #[test]
    fn a_v1_seal_does_not_cover_a_split_tree() {
        let d = tree("v1");
        std::fs::write(d.join(SEALED_DIR).join("mod.rs"), "m").unwrap();
        let diff = differences(REAL, &expected(&d).unwrap());
        assert!(diff.iter().any(|l| l.contains("unsealed") && l.contains("mod.rs")));
        assert!(diff.iter().any(|l| l.contains("stale") && l.contains(SEALED_V1)));
        std::fs::remove_dir_all(&d).ok();
    }

    /// `tri reseal` and `bootstrap/build.rs` must agree on what is frozen; the
    /// directory is spelled in both, so this holds the two spellings together.
    #[test]
    fn build_rs_seals_the_same_directory() {
        let build = include_str!("../../../bootstrap/build.rs");
        assert!(
            build.contains(&format!("const FROZEN_DIR: &str = \"{SEALED_DIR}\";")),
            "bootstrap/build.rs no longer seals {SEALED_DIR}"
        );
        assert!(build.contains(&format!("const FROZEN_V1_FILE: &str = \"{SEALED_V1}\";")));
        assert!(build.contains(&format!("const FROZEN_SEAL: &str = \"{SEAL}\";")));
    }
}
