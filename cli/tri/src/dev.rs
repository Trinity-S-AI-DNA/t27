//! `tri dev` — the agent-fleet dashboard front door.
//!
//! The decision law lives in specs/tools/tri/dev.t27 and the collector lives
//! in scripts/tri (the bash arm), exactly like every other local command.
//! This Rust arm exists because the machine's PATH `tri` is THIS binary (the
//! owner symlink), not scripts/tri — a reader who typed `tri dev` after
//! reading the spec got "unrecognized subcommand", which is the failure this
//! file repairs. It delegates; it does not reimplement the collector, so
//! there is exactly one collector to keep correct.
//!
//! Read-only by construction: the child inherits stdio and this process
//! passes flags through, never a session id, a path to write, or a kill.

use anyhow::Result;
use std::process::Command;

pub fn run(running: bool, watch: Option<u32>, json: bool, sid: Option<String>) -> Result<()> {
    // Candidate collectors, first match wins: the repo the caller stands in,
    // the main clone, and the lane worktree that carries the collector until
    // it lands in master. `tri dev` must work from anywhere -- /tmp has no
    // repo, and a bare "no scripts/tri under <empty>" is not an answer.
    const LANE: &str =
        "/Users/playra/t27/.agents/worktrees/dsh-6e875f65-d7e3/scripts/tri";
    let mut candidates: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(out) = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
    {
        let root = String::from_utf8_lossy(&out.stdout).trim().to_string();
        if !root.is_empty() {
            candidates.push(std::path::PathBuf::from(&root).join("scripts").join("tri"));
        }
    }
    candidates.push(std::path::PathBuf::from("/Users/playra/t27/scripts/tri"));
    candidates.push(std::path::PathBuf::from(LANE));
    let mut script: Option<std::path::PathBuf> = None;
    for cand in &candidates {
        if let Ok(text) = std::fs::read_to_string(cand) {
            // The collector was added on a lane; an older scripts/tri answers
            // every case with its own usage and exits 0, which would read as
            // an empty dashboard. Only a script that owns the arm may serve.
            if text.contains("\n  dev)") {
                script = Some(cand.clone());
                break;
            }
        }
    }
    let script = script.ok_or_else(|| {
        anyhow::anyhow!("tri dev: no dev collector in any scripts/tri (repo, ~/t27, lane worktree)")
    })?;
    let mut cmd = Command::new("bash");
    cmd.arg(&script).arg("dev");
    if running {
        cmd.arg("--running");
    }
    if let Some(sec) = watch {
        cmd.arg("--watch").arg(sec.to_string());
    }
    if json {
        cmd.arg("--json");
    }
    if let Some(sid) = sid {
        cmd.arg(sid);
    }
    let status = cmd.status().map_err(anyhow::Error::from)?;
    std::process::exit(status.code().unwrap_or(1));
}
