//! The edit check behind the harness adapters (issue #695).
//!
//! An agent harness calls `truenorth-mcp check-edit` before a file edit runs. The check
//! blocks an edit to an implementation file unless a TDD cycle is at red or green, so code
//! is written only to pass a test that was observed failing. Test, build, and other files,
//! and paths outside the repository, are always allowed.
//!
//! Rust keeps unit tests inside source files, so a project that writes tests that way can
//! set `inline_tests: true` in the committed `.agent/config/gates.yml`. The check then
//! allows implementation edits before red. Red still rejects a test that already passes,
//! and the commit check still needs green.

use std::path::{Component, Path, PathBuf};
use std::process::Command;

use crate::engine::cockpit;
use crate::engine::file_class::FileClass;
use crate::engine::gates_config;
use crate::engine::tdd::TddStep;

/// The most file names a block message lists.
const MAX_LISTED_FILES: usize = 5;

/// The edit check's decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The edit may proceed, with the reason.
    Allowed(&'static str),
    /// The edit is rejected, with a message that names the missing step.
    Blocked(String),
}

/// Check an edit of `paths` with the system `git`.
///
/// A relative path is resolved against `base`, the directory the harness reported.
///
/// # Errors
///
/// Returns a message when the committed gates policy or the TDD state cannot be read.
pub fn check(repo_root: &Path, base: &Path, paths: &[String]) -> Result<Verdict, String> {
    check_with(repo_root, base, paths, || Command::new("git"))
}

/// Check an edit of `paths` with an explicit `git` factory.
///
/// # Errors
///
/// Returns a message when the committed gates policy or the TDD state cannot be read.
pub fn check_with(
    repo_root: &Path,
    base: &Path,
    paths: &[String],
    git: impl Fn() -> Command,
) -> Result<Verdict, String> {
    let policy = gates_config::policy_with(repo_root, &git).map_err(|error| error.to_string())?;
    let classifier = policy.classifier()?;
    let implementation: Vec<String> = paths
        .iter()
        .filter_map(|path| repository_relative(repo_root, base, path))
        .filter(|path| classifier.classify(path) == FileClass::Implementation)
        .collect();
    if implementation.is_empty() {
        return Ok(Verdict::Allowed("no implementation files"));
    }
    if policy.inline_tests {
        return Ok(Verdict::Allowed("inline tests are enabled"));
    }
    let steps = cockpit::read_tdd_steps(repo_root).map_err(|error| error.to_string())?;
    if steps
        .iter()
        .any(|step| matches!(step, TddStep::Red | TddStep::Green))
    {
        return Ok(Verdict::Allowed("a TDD cycle is at red or green"));
    }
    let state = if steps.is_empty() {
        "no TDD cycle has started"
    } else {
        "every TDD cycle is at refactor"
    };
    Ok(Verdict::Blocked(format!(
        "editing implementation files ({}) needs a TDD cycle at red or green, but {state}. Write a failing test in a test file, run truenorth_tdd_cycle with step red, then edit the implementation.",
        listed(&implementation)
    )))
}

/// `path` relative to `repo_root` with `/` separators, or `None` when it is outside.
///
/// A relative `path` is joined to `base`. The path need not exist: the deepest existing
/// ancestor is resolved through symlinks, so a new file under a symlinked directory is
/// placed where it will be written.
pub fn repository_relative(repo_root: &Path, base: &Path, path: &str) -> Option<String> {
    let joined = if Path::new(path).is_absolute() {
        PathBuf::from(path)
    } else {
        base.join(path)
    };
    let resolved = resolve(&lexical(&joined)?);
    let root = repo_root.canonicalize().ok()?;
    let relative = resolved.strip_prefix(&root).ok()?;
    let parts: Vec<&str> = relative
        .components()
        .map(|component| component.as_os_str().to_str())
        .collect::<Option<_>>()?;
    (!parts.is_empty()).then(|| parts.join("/"))
}

/// Remove `.` and resolve `..` without touching the file system. `None` when `..` would
/// climb above the root.
fn lexical(path: &Path) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    return None;
                }
            }
            other => out.push(other),
        }
    }
    Some(out)
}

/// Canonicalize the deepest existing ancestor of an absolute path and append the rest.
fn resolve(path: &Path) -> PathBuf {
    let mut existing = path;
    let mut rest = Vec::new();
    loop {
        if let Ok(real) = existing.canonicalize() {
            return rest.iter().rev().fold(real, |acc, part| acc.join(part));
        }
        match (existing.parent(), existing.file_name()) {
            (Some(parent), Some(name)) => {
                rest.push(name.to_os_string());
                existing = parent;
            }
            _ => return path.to_path_buf(),
        }
    }
}

/// Up to [`MAX_LISTED_FILES`] names, then a count of the rest.
fn listed(paths: &[String]) -> String {
    let shown = paths
        .iter()
        .take(MAX_LISTED_FILES)
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(", ");
    match paths.len().saturating_sub(MAX_LISTED_FILES) {
        0 => shown,
        rest => format!("{shown}, and {rest} more"),
    }
}

#[cfg(test)]
#[path = "edit_check_tests.rs"]
mod tests;
