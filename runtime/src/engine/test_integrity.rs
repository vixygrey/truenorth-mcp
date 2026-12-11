//! Detect tests deleted, skipped, or changed between TDD steps (issue #694).
//!
//! Between red and green, an agent could make the selected test pass without fixing
//! anything: delete it, skip it, or weaken it. Red records the test file's digest, its
//! size, and the skip-marker count of every file it can see change. Green and refactor
//! then:
//!
//! - fail when the recorded test file no longer exists;
//! - fail when a file now has more skip markers than red saw, or than `HEAD` has for a
//!   file red did not record;
//! - report in the receipt whether the test file changed or shrank. Shrinking a test can
//!   be legitimate, so it is flagged for a reviewer, not blocked.
//!
//! Detecting weakened assertions in general is out of scope.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::process::Command;
use std::sync::OnceLock;

use regex::Regex;
use serde::Serialize;

/// A file whose skip-marker count rose since red.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AddedMarkers {
    pub path: String,
    pub before: usize,
    pub after: usize,
}

/// What a TDD step observed about the test file red recorded.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TestFileEvidence {
    pub path: String,
    pub exists: bool,
    pub changed: bool,
    pub shrank: bool,
    pub red_bytes: Option<u64>,
    pub current_bytes: Option<u64>,
}

impl TestFileEvidence {
    /// Compare red's record of a test file with its current digest and size.
    pub fn compare(
        path: &str,
        red_sha256: &str,
        red_bytes: Option<u64>,
        current: Option<(&str, u64)>,
    ) -> Self {
        match current {
            Some((sha256, bytes)) => Self {
                path: path.to_string(),
                exists: true,
                changed: sha256 != red_sha256,
                shrank: red_bytes.is_some_and(|red| bytes < red),
                red_bytes,
                current_bytes: Some(bytes),
            },
            None => Self {
                path: path.to_string(),
                exists: false,
                changed: true,
                shrank: true,
                red_bytes,
                current_bytes: None,
            },
        }
    }
}

/// The skip-marker patterns for a path's language, or none for other files.
fn patterns(path: &str) -> &'static [Regex] {
    static RUST: OnceLock<Vec<Regex>> = OnceLock::new();
    static SCRIPT: OnceLock<Vec<Regex>> = OnceLock::new();
    static PYTHON: OnceLock<Vec<Regex>> = OnceLock::new();
    static GO: OnceLock<Vec<Regex>> = OnceLock::new();
    let compile = |sources: &[&'static str]| -> Vec<Regex> {
        sources
            .iter()
            .map(|source| crate::engine::regex_util::compile_static(source))
            .collect()
    };
    let extension = Path::new(path)
        .extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default();
    match extension {
        "rs" => RUST.get_or_init(|| compile(&[r"#\[\s*ignore\b"])),
        "js" | "jsx" | "mjs" | "cjs" | "ts" | "tsx" | "mts" | "cts" => SCRIPT.get_or_init(|| {
            // `.only` is listed because focusing one test silently skips the rest.
            compile(&[
                r"\b(?:it|test|describe|context|suite)\.(?:skip|only)\s*\(",
                r"\bx(?:it|test|describe)\s*\(",
            ])
        }),
        "py" => PYTHON.get_or_init(|| {
            compile(&[
                r"@pytest\.mark\.skip",
                r"@unittest\.skip",
                r"\bpytest\.skip\s*\(",
                r"\.skipTest\s*\(",
            ])
        }),
        "go" => GO.get_or_init(|| compile(&[r"\b[tb]\.Skip(?:f|Now)?\s*\("])),
        _ => &[],
    }
}

/// Count the skip markers in `text`, using the table for `path`'s language.
pub fn count_markers(path: &str, text: &str) -> usize {
    patterns(path)
        .iter()
        .map(|pattern| pattern.find_iter(text).count())
        .sum()
}

/// Count the skip markers in every changed file and every `extra` path.
///
/// Changed files are the modified and untracked files Git reports under `repo_root`. A
/// path that cannot be read is left out.
pub fn snapshot(
    repo_root: &Path,
    extra: &[String],
    git: impl Fn() -> Command,
) -> BTreeMap<String, usize> {
    scan_set(repo_root, extra, &git)
        .into_iter()
        .filter_map(|path| current_count(repo_root, &path).map(|count| (path, count)))
        .collect()
}

/// The files whose skip-marker count rose since `red` recorded it.
///
/// A file red did not record is compared with its `HEAD` content, or with zero when it is
/// new.
pub fn added_markers(
    repo_root: &Path,
    red: &BTreeMap<String, usize>,
    extra: &[String],
    git: impl Fn() -> Command,
) -> Vec<AddedMarkers> {
    scan_set(repo_root, extra, &git)
        .into_iter()
        .filter_map(|path| {
            let after = current_count(repo_root, &path)?;
            let before = red
                .get(&path)
                .copied()
                .or_else(|| head_count(repo_root, &path, &git))
                .unwrap_or(0);
            (after > before).then_some(AddedMarkers {
                path,
                before,
                after,
            })
        })
        .collect()
}

/// The changed files under `repo_root` plus `extra`, sorted and deduplicated.
fn scan_set(repo_root: &Path, extra: &[String], git: &impl Fn() -> Command) -> BTreeSet<String> {
    let mut paths: BTreeSet<String> = extra.iter().cloned().collect();
    paths.extend(changed_files(repo_root, git));
    paths
}

/// The modified and untracked files Git reports, relative to `repo_root`.
///
/// Outside a Git repository this is empty, so only the explicit paths are checked.
fn changed_files(repo_root: &Path, git: &impl Fn() -> Command) -> Vec<String> {
    let Ok(output) = git()
        .args([
            "ls-files",
            "-z",
            "--modified",
            "--others",
            "--exclude-standard",
        ])
        .current_dir(repo_root)
        .output()
    else {
        return Vec::new();
    };
    if !output.status.success() {
        return Vec::new();
    }
    String::from_utf8_lossy(&output.stdout)
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(str::to_string)
        .collect()
}

/// The skip-marker count of a working-tree file, or `None` when it cannot be read.
fn current_count(repo_root: &Path, path: &str) -> Option<usize> {
    let text = std::fs::read_to_string(repo_root.join(path)).ok()?;
    Some(count_markers(path, &text))
}

/// The skip-marker count of a file at `HEAD`, or `None` when it is not committed.
fn head_count(repo_root: &Path, path: &str, git: &impl Fn() -> Command) -> Option<usize> {
    let output = git()
        .args(["show", &format!("HEAD:./{path}")])
        .current_dir(repo_root)
        .output()
        .ok()?;
    output
        .status
        .success()
        .then(|| count_markers(path, &String::from_utf8_lossy(&output.stdout)))
}

#[cfg(test)]
#[path = "test_integrity_tests.rs"]
mod tests;
