//! Unit tests for the read-only git hook inspection (issue #657).
//!
//! Included from `git_hooks.rs` via `#[path]`, so `super` is the module. Every test runs
//! real `git` against a temp repository with global and system config disabled, so a
//! developer's own `core.hooksPath` cannot change the result.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use super::*;

/// A `git` command that ignores the global and system config files.
fn hermetic_git() -> Command {
    let mut command = Command::new("git");
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    command
}

fn git(root: &Path, args: &[&str]) {
    let ok = hermetic_git()
        .args(args)
        .current_dir(root)
        .status()
        .expect("run git")
        .success();
    assert!(ok, "git {args:?} failed");
}

/// A git repository with both scaffolded hooks at `mode`.
fn repo_with_hooks(mode: u32) -> TempDir {
    let repo = TempDir::new().expect("temp repo");
    git(repo.path(), &["init", "-q", "-b", "main"]);
    let hooks = repo.path().join(".githooks");
    fs::create_dir_all(&hooks).expect("hooks dir");
    for name in ["commit-msg", "post-merge"] {
        let path = hooks.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").expect("hook");
        set_mode(&path, mode);
    }
    repo
}

#[cfg(unix)]
fn set_mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(mode)).expect("mode");
}

#[cfg(not(unix))]
fn set_mode(_path: &Path, _mode: u32) {}

fn inspect_repo(root: &Path) -> GitHooksInspection {
    inspect_with(root, hermetic_git)
}

fn messages(inspection: &GitHooksInspection) -> Vec<&str> {
    inspection
        .warnings
        .iter()
        .map(|warning| warning.message.as_str())
        .collect()
}

#[test]
fn a_workspace_without_githooks_reports_nothing_to_activate() {
    let repo = TempDir::new().expect("temp repo");
    git(repo.path(), &["init", "-q", "-b", "main"]);
    let inspection = inspect_repo(repo.path());
    assert!(!inspection.installed);
    assert!(!inspection.active);
    assert!(inspection.hooks.is_empty());
    assert!(inspection.warnings.is_empty());
}

#[test]
fn installed_hooks_are_inactive_until_core_hooks_path_is_set() {
    let repo = repo_with_hooks(0o755);
    let inspection = inspect_repo(repo.path());
    assert!(inspection.installed);
    assert!(!inspection.active);
    assert_eq!(inspection.hooks_path, None);
    let names: Vec<&str> = inspection.hooks.iter().map(|h| h.name.as_str()).collect();
    assert_eq!(names, ["commit-msg", "post-merge"]);
    assert_eq!(inspection.warnings.len(), 1);
    assert!(messages(&inspection)[0].contains("core.hooksPath is not set"));
    assert!(
        inspection.warnings[0]
            .remediation
            .contains("git config core.hooksPath .githooks")
    );
}

#[test]
fn hooks_are_active_when_core_hooks_path_names_githooks() {
    for value in [".githooks", "./.githooks/", ".githooks/"] {
        let repo = repo_with_hooks(0o755);
        git(repo.path(), &["config", "core.hooksPath", value]);
        let inspection = inspect_repo(repo.path());
        assert!(inspection.active, "core.hooksPath={value}");
        assert_eq!(inspection.hooks_path.as_deref(), Some(value));
        assert!(inspection.warnings.is_empty(), "core.hooksPath={value}");
    }
}

#[test]
fn an_absolute_core_hooks_path_to_githooks_is_active() {
    let repo = repo_with_hooks(0o755);
    let absolute = repo.path().join(".githooks");
    git(
        repo.path(),
        &[
            "config",
            "core.hooksPath",
            absolute.to_str().expect("utf-8 path"),
        ],
    );
    assert!(inspect_repo(repo.path()).active);
}

#[test]
fn another_hook_manager_path_is_reported_and_left_alone() {
    let repo = repo_with_hooks(0o755);
    git(repo.path(), &["config", "core.hooksPath", ".husky"]);
    let inspection = inspect_repo(repo.path());
    assert!(!inspection.active);
    assert_eq!(inspection.hooks_path.as_deref(), Some(".husky"));
    assert_eq!(inspection.warnings.len(), 1);
    assert!(messages(&inspection)[0].contains("`.husky`"));
    assert!(
        !inspection.warnings[0]
            .remediation
            .starts_with("Run `git config core.hooksPath"),
        "an existing hook path is never replaced by default"
    );
}

#[cfg(unix)]
#[test]
fn a_non_executable_hook_is_reported_by_name() {
    let repo = repo_with_hooks(0o755);
    set_mode(&repo.path().join(".githooks/commit-msg"), 0o644);
    git(repo.path(), &["config", "core.hooksPath", ".githooks"]);
    let inspection = inspect_repo(repo.path());
    let commit_msg = &inspection.hooks[0];
    assert_eq!(commit_msg.name, "commit-msg");
    assert_eq!(commit_msg.executable, Some(false));
    assert_eq!(inspection.hooks[1].executable, Some(true));
    assert_eq!(inspection.warnings.len(), 1);
    assert!(messages(&inspection)[0].contains("`.githooks/commit-msg` is not executable"));
    assert!(
        inspection.warnings[0]
            .remediation
            .contains("chmod +x .githooks/commit-msg")
    );
}

#[test]
fn inspection_reads_without_changing_git_config_or_files() {
    let repo = repo_with_hooks(0o644);
    let config_before = fs::read(repo.path().join(".git/config")).expect("config");
    let hook_before = fs::read(repo.path().join(".githooks/post-merge")).expect("hook");
    let _ = inspect_repo(repo.path());
    assert_eq!(
        fs::read(repo.path().join(".git/config")).expect("config"),
        config_before
    );
    assert_eq!(
        fs::read(repo.path().join(".githooks/post-merge")).expect("hook"),
        hook_before
    );
}
