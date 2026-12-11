//! The commit evidence rule (issue #695).
//!
//! The rule is based on what a commit changes, not on its type. The type is a label the
//! agent writes, so exempting by type would let a relabeled code change skip the check.
//!
//! | The commit changes | Needs, since the current `HEAD` |
//! | --- | --- |
//! | Implementation files | A TDD green or refactor step |
//! | Only test or build files | A verify gate pass, or a green or refactor step |
//! | Nothing above | Nothing |
//!
//! Merges, reverts, the first commit, commits on `main`, and commits on a detached `HEAD`
//! (as during a rebase) are not checked.

use std::path::Path;
use std::process::Command;

use crate::engine::evidence;
use crate::engine::file_class::FileClass;
use crate::engine::gates_config;

/// The trunk branch, which the check does not apply to.
const TRUNK_BRANCH: &str = "main";

/// The most file names a block message lists.
const MAX_LISTED_FILES: usize = 5;

/// The commit check's decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Verdict {
    /// The commit may proceed, with the reason.
    Allowed(&'static str),
    /// The commit is rejected, with a message that names the missing step.
    Blocked(String),
}

/// Check the staged commit with the system `git`.
///
/// # Errors
///
/// Returns a message when Git or the committed gates policy cannot be read.
pub fn check(repo_root: &Path, message: Option<&str>) -> Result<Verdict, String> {
    check_with(repo_root, message, || Command::new("git"))
}

/// Check the staged commit with an explicit `git` factory.
///
/// `message` is the commit message, when known. A message whose subject starts with
/// `Revert ` is a revert.
///
/// # Errors
///
/// Returns a message when Git or the committed gates policy cannot be read.
pub fn check_with(
    repo_root: &Path,
    message: Option<&str>,
    git: impl Fn() -> Command,
) -> Result<Verdict, String> {
    let Some(head) = evidence::current_head(repo_root, &git) else {
        return Ok(Verdict::Allowed("first commit"));
    };
    let Some(branch) = git_text(
        repo_root,
        &git,
        &["symbolic-ref", "--quiet", "--short", "HEAD"],
    ) else {
        return Ok(Verdict::Allowed("detached HEAD"));
    };
    if branch == TRUNK_BRANCH {
        return Ok(Verdict::Allowed("trunk branch"));
    }
    if git_succeeds(
        repo_root,
        &git,
        &["rev-parse", "--verify", "--quiet", "MERGE_HEAD"],
    ) {
        return Ok(Verdict::Allowed("merge"));
    }
    let subject_is_revert = message
        .and_then(|text| text.lines().next())
        .is_some_and(|subject| subject.starts_with("Revert "));
    if subject_is_revert
        || git_succeeds(
            repo_root,
            &git,
            &["rev-parse", "--verify", "--quiet", "REVERT_HEAD"],
        )
    {
        return Ok(Verdict::Allowed("revert"));
    }

    let staged = staged_files(repo_root, &git)?;
    let classifier = gates_config::policy_with(repo_root, &git)
        .and_then(|policy| {
            policy
                .classifier()
                .map_err(gates_config::GatesError::Invalid)
        })
        .map_err(|error| error.to_string())?;
    let implementation: Vec<&String> = staged
        .iter()
        .filter(|path| classifier.classify(path) == FileClass::Implementation)
        .collect();
    let test_or_build: Vec<&String> = staged
        .iter()
        .filter(|path| {
            matches!(
                classifier.classify(path),
                FileClass::Test | FileClass::Build
            )
        })
        .collect();

    let recorded = evidence::read(repo_root);
    let green = recorded.tdd_head.as_deref() == Some(head.as_str());
    let verified = recorded.verify_head.as_deref() == Some(head.as_str());
    let short = &head[..head.len().min(12)];

    if !implementation.is_empty() {
        if green {
            return Ok(Verdict::Allowed("TDD green or refactor step since HEAD"));
        }
        return Ok(Verdict::Blocked(format!(
            "this commit changes implementation files ({}) but no TDD green or refactor step passed since the last commit ({short}). Run truenorth_tdd_cycle through green, then commit.",
            listed(&implementation)
        )));
    }
    if !test_or_build.is_empty() {
        if green || verified {
            return Ok(Verdict::Allowed("verify gate or TDD step since HEAD"));
        }
        return Ok(Verdict::Blocked(format!(
            "this commit changes test or build files ({}) but neither a verify gate pass nor a TDD green or refactor step happened since the last commit ({short}). Run truenorth_verify_gate, then commit.",
            listed(&test_or_build)
        )));
    }
    Ok(Verdict::Allowed("no implementation, test, or build files"))
}

/// The staged paths, relative to `repo_root`, including deletions.
fn staged_files(repo_root: &Path, git: &impl Fn() -> Command) -> Result<Vec<String>, String> {
    let output = git()
        .args(["diff", "--cached", "--name-only", "--relative", "-z"])
        .current_dir(repo_root)
        .output()
        .map_err(|error| format!("could not run git: {error}"))?;
    if !output.status.success() {
        return Err(format!(
            "could not list staged files: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    Ok(String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect())
}

/// Up to [`MAX_LISTED_FILES`] names, then a count of the rest.
fn listed(paths: &[&String]) -> String {
    let shown: Vec<&str> = paths
        .iter()
        .take(MAX_LISTED_FILES)
        .map(|path| path.as_str())
        .collect();
    let rest = paths.len().saturating_sub(MAX_LISTED_FILES);
    if rest == 0 {
        shown.join(", ")
    } else {
        format!("{}, and {rest} more", shown.join(", "))
    }
}

fn git_text(repo_root: &Path, git: &impl Fn() -> Command, args: &[&str]) -> Option<String> {
    let output = git().args(args).current_dir(repo_root).output().ok()?;
    output
        .status
        .success()
        .then(|| String::from_utf8_lossy(&output.stdout).trim().to_string())
}

fn git_succeeds(repo_root: &Path, git: &impl Fn() -> Command, args: &[&str]) -> bool {
    git()
        .args(args)
        .current_dir(repo_root)
        .output()
        .is_ok_and(|output| output.status.success())
}

#[cfg(test)]
#[path = "commit_check_tests.rs"]
mod tests;
