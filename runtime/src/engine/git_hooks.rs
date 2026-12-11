//! Read-only inspection of the scaffolded git hooks (issue #657).
//!
//! The scaffold writes `.githooks/commit-msg` and `.githooks/post-merge`, but Git runs
//! them only after `core.hooksPath` points at `.githooks`, and only when each file is
//! executable. This module reports both conditions for `--check-config`. It reads the
//! effective Git configuration, the way Git resolves it, and never writes it. The hooks
//! are optional enforcement, so every finding is an advisory warning, not a failure.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::Serialize;

/// The scaffolded hook directory, relative to the repository root.
pub const HOOKS_DIR: &str = ".githooks";

/// The command that activates the scaffolded hooks.
const ACTIVATE_COMMAND: &str = "git config core.hooksPath .githooks";

/// The hook names Git runs. A file in `.githooks/` with another name is never run, so
/// it is not listed and its mode does not matter.
const GIT_HOOK_NAMES: [&str; 28] = [
    "applypatch-msg",
    "commit-msg",
    "fsmonitor-watchman",
    "p4-changelist",
    "p4-post-changelist",
    "p4-pre-submit",
    "p4-prepare-changelist",
    "post-applypatch",
    "post-checkout",
    "post-commit",
    "post-index-change",
    "post-merge",
    "post-receive",
    "post-rewrite",
    "post-update",
    "pre-applypatch",
    "pre-auto-gc",
    "pre-commit",
    "pre-merge-commit",
    "pre-push",
    "pre-rebase",
    "pre-receive",
    "prepare-commit-msg",
    "proc-receive",
    "push-to-checkout",
    "reference-transaction",
    "sendemail-validate",
    "update",
];

/// Whether the `.githooks/` hooks are installed and active, with advisory warnings.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct GitHooksInspection {
    /// Whether `.githooks/` exists as a directory.
    pub installed: bool,
    /// Whether the effective `core.hooksPath` resolves to `.githooks/`.
    pub active: bool,
    /// The effective `core.hooksPath` value, when one is set.
    pub hooks_path: Option<String>,
    /// The Git hooks found in `.githooks/`, sorted by name.
    pub hooks: Vec<HookFile>,
    /// Advisory findings. They never fail `--check-config`.
    pub warnings: Vec<HookWarning>,
}

/// One Git hook file in `.githooks/`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HookFile {
    pub name: String,
    /// Whether the file has an executable bit. `None` on platforms without Unix modes.
    pub executable: Option<bool>,
}

/// An advisory finding with a remediation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HookWarning {
    pub message: String,
    pub remediation: String,
}

impl HookWarning {
    fn new(message: String, remediation: String) -> Self {
        Self {
            message,
            remediation,
        }
    }
}

/// Inspect the hooks under `repo_root` with the system `git`.
pub fn inspect(repo_root: &Path) -> GitHooksInspection {
    inspect_with(repo_root, || Command::new("git"))
}

/// Inspect the hooks under `repo_root`, creating each `git` command with `git`.
///
/// Tests pass a factory that disables the global and system config, so a developer's
/// own `core.hooksPath` cannot change the result.
pub fn inspect_with(repo_root: &Path, git: impl Fn() -> Command) -> GitHooksInspection {
    let hooks_dir = repo_root.join(HOOKS_DIR);
    if !hooks_dir.is_dir() {
        return GitHooksInspection::default();
    }
    let mut inspection = GitHooksInspection {
        installed: true,
        hooks: hook_files(&hooks_dir),
        ..GitHooksInspection::default()
    };
    match read_hooks_path(repo_root, &git) {
        Ok(None) => inspection.warnings.push(HookWarning::new(
            "The hooks in .githooks/ are not active: core.hooksPath is not set.".to_string(),
            format!(
                "Run `{ACTIVATE_COMMAND}` to activate them. The hooks are optional; CI and the verify gate do not depend on them."
            ),
        )),
        Ok(Some(value)) => {
            inspection.active = resolves_to(repo_root, &value, &hooks_dir);
            if !inspection.active {
                inspection.warnings.push(HookWarning::new(
                    format!(
                        "The hooks in .githooks/ are not active: core.hooksPath is `{value}`."
                    ),
                    format!(
                        "Another hook path is configured, so it is left unchanged. To use the TrueNorth hooks, call them from your existing hooks, or run `{ACTIVATE_COMMAND}` if you want to replace that path."
                    ),
                ));
            }
            inspection.hooks_path = Some(value);
        }
        Err(error) => inspection.warnings.push(HookWarning::new(
            format!("Could not read core.hooksPath: {error}"),
            "Install Git, and run the check from inside the repository.".to_string(),
        )),
    }
    for hook in &inspection.hooks {
        if hook.executable == Some(false) {
            inspection.warnings.push(HookWarning::new(
                format!(
                    "`{HOOKS_DIR}/{}` is not executable, so Git ignores it.",
                    hook.name
                ),
                format!(
                    "Run `chmod +x {HOOKS_DIR}/{}`, or run `truenorth-mcp upgrade` to repair a managed hook.",
                    hook.name
                ),
            ));
        }
    }
    inspection
}

/// The Git hooks in `hooks_dir`, sorted by name.
fn hook_files(hooks_dir: &Path) -> Vec<HookFile> {
    let Ok(entries) = fs::read_dir(hooks_dir) else {
        return Vec::new();
    };
    let mut hooks: Vec<HookFile> = entries
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            if !GIT_HOOK_NAMES.contains(&name.as_str()) {
                return None;
            }
            let metadata = fs::metadata(entry.path()).ok()?;
            metadata.is_file().then(|| HookFile {
                name,
                executable: executable(&metadata),
            })
        })
        .collect();
    hooks.sort_by(|left, right| left.name.cmp(&right.name));
    hooks
}

#[cfg(unix)]
fn executable(metadata: &fs::Metadata) -> Option<bool> {
    use std::os::unix::fs::PermissionsExt;
    Some(metadata.permissions().mode() & 0o111 != 0)
}

#[cfg(not(unix))]
fn executable(_metadata: &fs::Metadata) -> Option<bool> {
    None
}

/// Read the effective `core.hooksPath`. `Ok(None)` means it is not set.
fn read_hooks_path(repo_root: &Path, git: &impl Fn() -> Command) -> Result<Option<String>, String> {
    let output = git()
        .args(["config", "--get", "core.hooksPath"])
        .current_dir(repo_root)
        .output()
        .map_err(|error| error.to_string())?;
    match output.status.code() {
        Some(0) => Ok(Some(
            String::from_utf8_lossy(&output.stdout).trim().to_string(),
        )),
        // `git config --get` exits 1 when the key is not set.
        Some(1) => Ok(None),
        _ => Err(String::from_utf8_lossy(&output.stderr).trim().to_string()),
    }
}

/// Whether a `core.hooksPath` value names `hooks_dir`. Git resolves a relative value
/// against the repository root and expands a leading `~/`.
fn resolves_to(repo_root: &Path, value: &str, hooks_dir: &Path) -> bool {
    let candidate = match value.strip_prefix("~/") {
        Some(rest) => match std::env::var_os("HOME") {
            Some(home) => PathBuf::from(home).join(rest),
            None => return false,
        },
        None => repo_root.join(value),
    };
    match (fs::canonicalize(candidate), fs::canonicalize(hooks_dir)) {
        (Ok(candidate), Ok(hooks_dir)) => candidate == hooks_dir,
        _ => false,
    }
}

#[cfg(test)]
#[path = "git_hooks_tests.rs"]
mod tests;
