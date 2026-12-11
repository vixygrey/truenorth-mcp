//! Gate command resolution from the committed `.agent/config/gates.yml` (issue #692).
//!
//! A gate result is evidence only when a reviewer can tell which command produced it. The
//! verify command and the TDD test template therefore come from a file that is
//! versioned with the code:
//!
//! ```yaml
//! version: 1
//! verify: cargo test --locked
//! test: cargo test --locked {name}
//! ```
//!
//! The runtime reads the file from the committed tree at `HEAD`, never from the working
//! tree, so an uncommitted edit cannot change what a gate runs. `TRUENORTH_VERIFY_CMD`
//! and `TRUENORTH_TEST_CMD` remain explicit overrides. Every resolution records where the
//! command came from, so a receipt can say so.

use std::path::Path;
use std::process::Command;

use serde::{Deserialize, Serialize};
use thiserror::Error;

/// The gates file, relative to the repository root.
pub const GATES_REL_PATH: &str = ".agent/config/gates.yml";

/// The environment override for the verify command.
pub const VERIFY_CMD_ENV: &str = crate::config::VERIFY_CMD_ENV;

/// The environment override for the TDD test template.
pub const TEST_CMD_ENV: &str = "TRUENORTH_TEST_CMD";

/// The supported gates file schema version.
const GATES_VERSION: u32 = 1;

/// Which gate command to resolve.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GateKind {
    /// The full-suite command `truenorth_verify_gate` runs.
    Verify,
    /// The template that runs one selected test.
    Test,
}

impl GateKind {
    /// The entry name in `gates.yml`.
    pub fn entry(self) -> &'static str {
        match self {
            GateKind::Verify => "verify",
            GateKind::Test => "test",
        }
    }

    /// The environment variable that overrides this command.
    pub fn env_name(self) -> &'static str {
        match self {
            GateKind::Verify => VERIFY_CMD_ENV,
            GateKind::Test => TEST_CMD_ENV,
        }
    }
}

/// Where an executed command came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum CommandSource {
    /// The committed `.agent/config/gates.yml` at `HEAD`.
    Repository,
    /// An environment override.
    Environment,
    /// A command the calling agent supplied. The TDD red step uses this until #693.
    Agent,
}

/// A resolved gate command and its provenance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedCommand {
    /// The exact command text. Callers must not return it to a client.
    pub command: String,
    pub source: CommandSource,
    /// The `HEAD` commit the repository command was read from.
    pub config_commit: Option<String>,
}

impl ResolvedCommand {
    /// The SHA-256 of the exact command text.
    pub fn command_sha256(&self) -> String {
        crate::engine::digest::sha256(self.command.as_bytes())
    }
}

/// Why no command is configured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotConfiguredReason {
    /// The repository has no commit, so there is no `HEAD` to read.
    NoCommit,
    /// `gates.yml` is not in the `HEAD` tree.
    FileNotCommitted,
    /// The committed file has no entry for this gate.
    EntryMissing,
}

/// A gate command resolution failure.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GatesError {
    #[error("{}", not_configured_message(.0))]
    NotConfigured(NotConfiguredReason),
    /// The committed file is present but invalid.
    #[error("{0}")]
    Invalid(String),
    /// Git could not be run or read the committed tree.
    #[error("could not read the committed {GATES_REL_PATH}: {0}")]
    Git(String),
}

fn not_configured_message(reason: &NotConfiguredReason) -> String {
    match reason {
        NotConfiguredReason::NoCommit => format!(
            "the repository has no commit, so {GATES_REL_PATH} cannot be read from HEAD. Commit {GATES_REL_PATH} first."
        ),
        NotConfiguredReason::FileNotCommitted => {
            format!("{GATES_REL_PATH} is not committed at HEAD. Commit it to configure gates.")
        }
        NotConfiguredReason::EntryMissing => {
            format!("the committed {GATES_REL_PATH} has no entry for this gate.")
        }
    }
}

impl GatesError {
    /// Add the gate kind to a not-configured message, naming the entry and the override.
    pub fn describe(&self, kind: GateKind) -> String {
        match self {
            GatesError::NotConfigured(NotConfiguredReason::EntryMissing) => format!(
                "the committed {GATES_REL_PATH} has no `{}` entry, and {} is not set.",
                kind.entry(),
                kind.env_name()
            ),
            GatesError::NotConfigured(_) => {
                format!("{self} {} is not set either.", kind.env_name())
            }
            other => other.to_string(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct GatesFile {
    version: u32,
    #[serde(default)]
    verify: Option<String>,
    #[serde(default)]
    test: Option<String>,
    /// Globs that replace the default test-file patterns (issue #695).
    #[serde(default)]
    test_paths: Option<Vec<String>>,
    /// Whether tests live inside source files, so implementation files may be edited
    /// before red (issue #695).
    #[serde(default)]
    inline_tests: Option<bool>,
}

/// The committed classification policy from `gates.yml` (issue #695).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GatesPolicy {
    /// Globs that replace the default test-file patterns, when set.
    pub test_paths: Option<Vec<String>>,
    /// Whether implementation files may be edited before red.
    pub inline_tests: bool,
}

impl GatesPolicy {
    /// The file classifier this policy selects.
    ///
    /// # Errors
    ///
    /// Returns a message when a `test_paths` glob is invalid.
    pub fn classifier(&self) -> Result<crate::engine::file_class::Classifier, String> {
        match &self.test_paths {
            Some(globs) => crate::engine::file_class::Classifier::with_test_paths(globs),
            None => Ok(crate::engine::file_class::Classifier::default()),
        }
    }
}

/// Read the committed classification policy with the system `git`.
///
/// # Errors
///
/// Returns [`GatesError::Invalid`] when the committed file is invalid, and
/// [`GatesError::Git`] when Git cannot read it.
pub fn policy(repo_root: &Path) -> Result<GatesPolicy, GatesError> {
    policy_with(repo_root, || Command::new("git"))
}

/// Read the committed classification policy with an explicit `git` factory.
///
/// No commit, or no gates file at `HEAD`, yields the default policy.
///
/// # Errors
///
/// Returns [`GatesError::Invalid`] when the committed file is invalid, and
/// [`GatesError::Git`] when Git cannot read it.
pub fn policy_with(repo_root: &Path, git: impl Fn() -> Command) -> Result<GatesPolicy, GatesError> {
    let text = match read_committed(repo_root, &git) {
        Ok((_, text)) => text,
        Err(GatesError::NotConfigured(_)) => return Ok(GatesPolicy::default()),
        Err(error) => return Err(error),
    };
    let file = parse(&text)?;
    let policy = GatesPolicy {
        test_paths: file.test_paths,
        inline_tests: file.inline_tests.unwrap_or(false),
    };
    policy
        .classifier()
        .map_err(|message| GatesError::Invalid(format!("{GATES_REL_PATH}: {message}")))?;
    Ok(policy)
}

/// Parse and version-check the gates file text.
fn parse(text: &str) -> Result<GatesFile, GatesError> {
    let file: GatesFile = crate::engine::yaml::from_str(text)
        .map_err(|error| GatesError::Invalid(format!("{GATES_REL_PATH}: {error}")))?;
    if file.version != GATES_VERSION {
        return Err(GatesError::Invalid(format!(
            "{GATES_REL_PATH}: unsupported version `{}`; expected `{GATES_VERSION}`",
            file.version
        )));
    }
    Ok(file)
}

/// Resolve a gate command from the process environment and the system `git`.
pub fn resolve(repo_root: &Path, kind: GateKind) -> Result<ResolvedCommand, GatesError> {
    resolve_with(
        repo_root,
        kind,
        |name| std::env::var(name).ok(),
        || Command::new("git"),
    )
}

/// Resolve a gate command with an explicit environment lookup and `git` factory.
///
/// A non-empty environment override wins. Otherwise the command comes from the `kind`
/// entry of the committed gates file at `HEAD`.
pub fn resolve_with(
    repo_root: &Path,
    kind: GateKind,
    env: impl Fn(&str) -> Option<String>,
    git: impl Fn() -> Command,
) -> Result<ResolvedCommand, GatesError> {
    if let Some(value) = env(kind.env_name()).filter(|value| !value.trim().is_empty()) {
        return Ok(ResolvedCommand {
            command: value,
            source: CommandSource::Environment,
            config_commit: None,
        });
    }
    let (commit, text) = read_committed(repo_root, &git)?;
    let file = parse(&text)?;
    let entry = match kind {
        GateKind::Verify => file.verify,
        GateKind::Test => file.test,
    };
    let Some(command) = entry else {
        return Err(GatesError::NotConfigured(NotConfiguredReason::EntryMissing));
    };
    if command.trim().is_empty() {
        return Err(GatesError::Invalid(format!(
            "{GATES_REL_PATH}: the `{}` entry is empty",
            kind.entry()
        )));
    }
    Ok(ResolvedCommand {
        command,
        source: CommandSource::Repository,
        config_commit: Some(commit),
    })
}

/// Whether the working-tree gates file differs from the committed one.
///
/// A difference means an edit has not taken effect yet. A file that is absent from both
/// trees does not differ.
pub fn working_tree_differs(repo_root: &Path, git: impl Fn() -> Command) -> bool {
    let working = std::fs::read(repo_root.join(GATES_REL_PATH)).ok();
    let committed = read_committed(repo_root, &git)
        .ok()
        .map(|(_, text)| text.into_bytes());
    working != committed
}

/// Read the gates file from `HEAD`, returning the commit and the file text.
fn read_committed(
    repo_root: &Path,
    git: &impl Fn() -> Command,
) -> Result<(String, String), GatesError> {
    let head = git()
        .args(["rev-parse", "--verify", "--quiet", "HEAD^{commit}"])
        .current_dir(repo_root)
        .output()
        .map_err(|error| GatesError::Git(error.to_string()))?;
    if !head.status.success() {
        return Err(GatesError::NotConfigured(NotConfiguredReason::NoCommit));
    }
    let commit = String::from_utf8_lossy(&head.stdout).trim().to_string();
    // `HEAD:./<path>` resolves the path from the current directory, so a TrueNorth root
    // inside a larger Git repository still reads its own gates file.
    let object = format!("{commit}:./{GATES_REL_PATH}");
    let exists = git()
        .args(["cat-file", "-e", &object])
        .current_dir(repo_root)
        .output()
        .map_err(|error| GatesError::Git(error.to_string()))?;
    if !exists.status.success() {
        return Err(GatesError::NotConfigured(
            NotConfiguredReason::FileNotCommitted,
        ));
    }
    let shown = git()
        .args(["show", &object])
        .current_dir(repo_root)
        .output()
        .map_err(|error| GatesError::Git(error.to_string()))?;
    if !shown.status.success() {
        return Err(GatesError::Git(
            String::from_utf8_lossy(&shown.stderr).trim().to_string(),
        ));
    }
    let text = String::from_utf8(shown.stdout)
        .map_err(|_| GatesError::Invalid(format!("{GATES_REL_PATH} is not UTF-8")))?;
    Ok((commit, text))
}

#[cfg(test)]
#[path = "gates_config_tests.rs"]
mod tests;
