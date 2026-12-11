//! Unit tests for the commit evidence rule (issue #695).
//!
//! Included from `commit_check.rs` via `#[path]`, so `super` is the module. Every test runs
//! real `git` in a temp repository with global and system config disabled.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use super::*;
use crate::engine::evidence::{self, EvidenceKind};

fn hermetic_git() -> Command {
    let mut command = Command::new("git");
    command
        .args(["-c", "user.email=t@e.st", "-c", "user.name=T"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    command
}

fn git(root: &Path, args: &[&str]) -> String {
    let output = hermetic_git()
        .args(args)
        .current_dir(root)
        .output()
        .expect("run git");
    assert!(
        output.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("utf-8")
        .trim()
        .to_string()
}

fn write(root: &Path, relative: &str, body: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    fs::write(path, body).expect("write");
}

/// A repository with one commit on `main` and the topic branch `feat/work` checked out.
fn topic_repo() -> TempDir {
    let repo = TempDir::new().expect("repo");
    let root = repo.path();
    write(root, "src/lib.rs", "pub fn a() {}\n");
    write(root, "README.md", "readme\n");
    git(root, &["init", "-q", "-b", "main"]);
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", "chore: init"]);
    git(root, &["checkout", "-q", "-b", "feat/work"]);
    repo
}

fn stage(root: &Path, relative: &str, body: &str) {
    write(root, relative, body);
    git(root, &["add", "--", relative]);
}

fn run(root: &Path, message: &str) -> Verdict {
    check_with(root, Some(message), hermetic_git).expect("check runs")
}

fn record(root: &Path, kind: EvidenceKind) {
    let head = git(root, &["rev-parse", "HEAD"]);
    evidence::record(root, kind, &head).expect("record evidence");
}

#[test]
fn an_implementation_change_needs_a_green_step_since_head() {
    let repo = topic_repo();
    let root = repo.path();
    stage(root, "src/lib.rs", "pub fn a() { todo!() }\n");
    match run(root, "feat: change a") {
        Verdict::Blocked(message) => {
            assert!(message.contains("src/lib.rs"), "{message}");
            assert!(message.contains("green"), "{message}");
        }
        other => panic!("expected a block, got {other:?}"),
    }
    record(root, EvidenceKind::Tdd);
    assert!(matches!(run(root, "feat: change a"), Verdict::Allowed(_)));
}

#[test]
fn a_verify_pass_does_not_cover_an_implementation_change() {
    let repo = topic_repo();
    let root = repo.path();
    stage(root, "src/lib.rs", "pub fn a() { todo!() }\n");
    record(root, EvidenceKind::Verify);
    assert!(matches!(run(root, "feat: change a"), Verdict::Blocked(_)));
}

#[test]
fn a_test_or_build_change_needs_a_verify_pass_or_a_green_step() {
    for path in ["tests/api.rs", "Cargo.toml"] {
        let repo = topic_repo();
        let root = repo.path();
        stage(root, path, "changed\n");
        match run(root, "test: more coverage") {
            Verdict::Blocked(message) => assert!(message.contains("verify gate"), "{message}"),
            other => panic!("{path}: expected a block, got {other:?}"),
        }
        record(root, EvidenceKind::Verify);
        assert!(
            matches!(run(root, "test: more coverage"), Verdict::Allowed(_)),
            "{path}"
        );
    }
    let repo = topic_repo();
    stage(repo.path(), "tests/api.rs", "changed\n");
    record(repo.path(), EvidenceKind::Tdd);
    assert!(matches!(
        run(repo.path(), "test: more"),
        Verdict::Allowed(_)
    ));
}

#[test]
fn docs_and_ci_only_commits_need_nothing() {
    let repo = topic_repo();
    let root = repo.path();
    stage(root, "README.md", "new readme\n");
    stage(root, ".github/workflows/ci.yml", "on: push\n");
    assert!(matches!(run(root, "docs: update"), Verdict::Allowed(_)));
}

#[test]
fn the_commit_type_label_cannot_skip_the_check() {
    let repo = topic_repo();
    let root = repo.path();
    stage(root, "src/lib.rs", "pub fn a() { 1; }\n");
    for message in [
        "docs: harmless",
        "chore: tidy",
        "ci: tweak",
        "style: format",
    ] {
        assert!(
            matches!(run(root, message), Verdict::Blocked(_)),
            "`{message}` must not bypass the check"
        );
    }
}

#[test]
fn evidence_from_before_the_last_commit_is_stale() {
    let repo = topic_repo();
    let root = repo.path();
    record(root, EvidenceKind::Tdd);
    stage(root, "src/lib.rs", "pub fn a() { 1; }\n");
    git(root, &["commit", "-q", "--no-verify", "-m", "feat: first"]);
    stage(root, "src/lib.rs", "pub fn a() { 2; }\n");
    assert!(
        matches!(run(root, "feat: second"), Verdict::Blocked(_)),
        "evidence recorded before the last commit does not count"
    );
}

#[test]
fn main_merges_reverts_detached_heads_and_first_commits_are_allowed() {
    let repo = topic_repo();
    let root = repo.path();
    stage(root, "src/lib.rs", "pub fn a() { 3; }\n");
    assert!(matches!(
        run(root, "Revert \"feat: x\""),
        Verdict::Allowed(_)
    ));

    git(root, &["stash", "-q"]);
    git(root, &["checkout", "-q", "main"]);
    git(root, &["stash", "pop", "-q"]);
    git(root, &["add", "-A"]);
    assert!(matches!(run(root, "feat: on main"), Verdict::Allowed(_)));

    let head = git(root, &["rev-parse", "HEAD"]);
    git(root, &["checkout", "-q", "--detach", &head]);
    assert!(matches!(run(root, "feat: rebased"), Verdict::Allowed(_)));

    let fresh = TempDir::new().expect("fresh");
    git(fresh.path(), &["init", "-q", "-b", "feat/new"]);
    stage(fresh.path(), "src/lib.rs", "pub fn a() {}\n");
    assert!(matches!(
        run(fresh.path(), "feat: initial"),
        Verdict::Allowed(_)
    ));
}

#[test]
fn an_in_progress_merge_is_allowed() {
    let repo = topic_repo();
    let root = repo.path();
    stage(root, "src/lib.rs", "pub fn a() { 4; }\n");
    git(root, &["commit", "-q", "--no-verify", "-m", "feat: topic"]);
    git(root, &["checkout", "-q", "main"]);
    stage(root, "README.md", "main readme\n");
    git(root, &["commit", "-q", "-m", "docs: main"]);
    git(root, &["checkout", "-q", "feat/work"]);
    git(root, &["merge", "--no-commit", "--no-ff", "main"]);
    assert!(matches!(
        run(root, "Merge branch 'main'"),
        Verdict::Allowed(_)
    ));
}

#[test]
fn committed_test_paths_change_what_counts_as_a_test() {
    let repo = topic_repo();
    let root = repo.path();
    write(
        root,
        ".agent/config/gates.yml",
        "version: 1\nverify: cargo test\ntest_paths:\n  - \"src/**/*_tests.rs\"\n",
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "--no-verify", "-m", "chore: gates"]);
    stage(root, "src/lib_tests.rs", "#[test] fn t() {}\n");
    record(root, EvidenceKind::Verify);
    assert!(
        matches!(run(root, "test: add"), Verdict::Allowed(_)),
        "a test_paths match is a test file, so a verify pass covers it"
    );
}

#[test]
fn deleting_an_implementation_file_needs_a_green_step() {
    let repo = topic_repo();
    let root = repo.path();
    git(root, &["rm", "-q", "src/lib.rs"]);
    assert!(matches!(run(root, "refactor: drop a"), Verdict::Blocked(_)));
}
