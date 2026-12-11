//! Local verification evidence for the commit check (issue #695).
//!
//! When a TDD green or refactor step passes, or the verify gate passes, the runtime
//! records the `HEAD` commit it passed at in `.agent/runtime/evidence.json`. The commit
//! check compares that with the current `HEAD`: evidence recorded before the last commit
//! does not count.
//!
//! The file is runtime-local, like the writer lock, and is not committed. It is unsigned,
//! so a process with write access to the repository could forge it. Commit-bound signed
//! attestations replace it in a later phase.

use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};

/// The evidence file, relative to `.agent/`.
pub const EVIDENCE_AGENT_REL: &str = "runtime/evidence.json";

/// The evidence file schema version.
const EVIDENCE_VERSION: u32 = 1;

/// Which kind of passing result to record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EvidenceKind {
    /// A TDD green or refactor step.
    Tdd,
    /// A verify gate pass.
    Verify,
}

/// The recorded evidence.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Evidence {
    #[serde(default)]
    pub version: u32,
    /// The `HEAD` at the last TDD green or refactor pass.
    #[serde(default)]
    pub tdd_head: Option<String>,
    /// The `HEAD` at the last verify gate pass.
    #[serde(default)]
    pub verify_head: Option<String>,
}

/// Read the evidence. A missing or unreadable file is empty evidence.
pub fn read(repo_root: &Path) -> Evidence {
    std::fs::read_to_string(repo_root.join(".agent").join(EVIDENCE_AGENT_REL))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default()
}

/// Record that a result of `kind` passed at `head`, keeping the other kind's record.
///
/// # Errors
///
/// Returns a message when the file cannot be written.
pub fn record(repo_root: &Path, kind: EvidenceKind, head: &str) -> Result<(), String> {
    let mut evidence = read(repo_root);
    evidence.version = EVIDENCE_VERSION;
    match kind {
        EvidenceKind::Tdd => evidence.tdd_head = Some(head.to_string()),
        EvidenceKind::Verify => evidence.verify_head = Some(head.to_string()),
    }
    let text = serde_json::to_string_pretty(&evidence)
        .map_err(|error| format!("could not serialize evidence: {error}"))?;
    crate::engine::agent_ws::write_under_agent(repo_root, Path::new(EVIDENCE_AGENT_REL), &text)
        .map_err(|error| format!("could not write evidence: {error}"))
}

/// Record a passing result at the current `HEAD`, when the repository has one.
///
/// A repository with no commit has nothing to compare against, so nothing is recorded.
/// A write failure is logged and does not fail the passing tool call.
pub fn record_current(repo_root: &Path, kind: EvidenceKind) {
    let Some(head) = current_head(repo_root, || Command::new("git")) else {
        return;
    };
    if let Err(error) = record(repo_root, kind, &head) {
        tracing::warn!("{error}");
    }
}

/// The current `HEAD` commit, or `None` when there is no commit.
pub fn current_head(repo_root: &Path, git: impl Fn() -> Command) -> Option<String> {
    let output = git()
        .args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
        .current_dir(repo_root)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}
