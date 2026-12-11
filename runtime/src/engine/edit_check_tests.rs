//! Unit tests for the edit check (issue #695).
//!
//! Included from `edit_check.rs` via `#[path]`, so `super` is the module. Every test runs
//! real `git` in a temp repository with global and system config disabled.
use super::*;
use std::fs;
use std::path::Path;
use std::process::Command;
use tempfile::TempDir;

fn hermetic_git() -> Command {
    let mut command = Command::new("git");
    command
        .args(["-c", "user.email=t@e.st", "-c", "user.name=T"])
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    command
}

fn git(root: &Path, args: &[&str]) {
    let status = hermetic_git()
        .args(args)
        .current_dir(root)
        .status()
        .expect("run git");
    assert!(status.success(), "git {args:?}");
}

fn write(root: &Path, relative: &str, body: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    fs::write(path, body).expect("write");
}

/// A repository with one commit, and `gates` committed as the gates file when given.
fn repo(gates: Option<&str>) -> TempDir {
    let dir = tempfile::tempdir().expect("temp repo");
    write(dir.path(), "README.md", "fixture\n");
    if let Some(gates) = gates {
        write(dir.path(), ".agent/config/gates.yml", gates);
    }
    git(dir.path(), &["init", "-q", "-b", "main"]);
    git(dir.path(), &["add", "-A"]);
    git(dir.path(), &["commit", "-q", "-m", "chore: fixture"]);
    dir
}

fn set_state(root: &Path, state: &str) {
    write(root, ".agent/tasks/state.json", state);
}

fn run(root: &Path, paths: &[&str]) -> Verdict {
    let paths: Vec<String> = paths.iter().map(|path| (*path).to_string()).collect();
    check_with(root, root, &paths, hermetic_git).expect("check runs")
}

fn blocked(verdict: &Verdict) -> &str {
    match verdict {
        Verdict::Blocked(message) => message,
        Verdict::Allowed(reason) => panic!("expected a block, allowed: {reason}"),
    }
}

#[test]
fn an_implementation_edit_needs_red_or_green() {
    let repo = repo(None);
    let root = repo.path();
    let message = run(root, &["src/lib.rs"]).clone();
    let message = blocked(&message);
    assert!(message.contains("src/lib.rs"), "{message}");
    assert!(message.contains("no TDD cycle has started"), "{message}");
    assert!(message.contains("step red"), "{message}");

    set_state(root, r#"{"tdd": {"step": "red"}}"#);
    assert!(matches!(run(root, &["src/lib.rs"]), Verdict::Allowed(_)));
    set_state(root, r#"{"tdd": {"step": "green"}}"#);
    assert!(matches!(run(root, &["src/lib.rs"]), Verdict::Allowed(_)));
    set_state(root, r#"{"tdd": {"step": "refactor"}}"#);
    let verdict = run(root, &["src/lib.rs"]);
    assert!(blocked(&verdict).contains("at refactor"));
}

#[test]
fn a_scoped_cycle_at_red_allows_the_edit() {
    let repo = repo(None);
    let root = repo.path();
    set_state(
        root,
        r#"{"tdd": {"step": "refactor", "scopes": {"552": {"step": "red"}}}}"#,
    );
    assert!(matches!(run(root, &["src/lib.rs"]), Verdict::Allowed(_)));
}

#[test]
fn tests_builds_docs_and_outside_paths_are_always_allowed() {
    let repo = repo(None);
    let root = repo.path();
    let outside = tempfile::tempdir().expect("outside");
    let outside_file = outside.path().join("lib.rs");
    for path in [
        "tests/feature.rs",
        "src/lib.test.ts",
        "Cargo.toml",
        "docs/guide.md",
        ".agent/memories/lessons.md",
        outside_file.to_str().expect("utf-8"),
        "../escape.rs",
    ] {
        assert!(matches!(run(root, &[path]), Verdict::Allowed(_)), "{path}");
    }
}

#[test]
fn one_implementation_file_among_many_blocks() {
    let repo = repo(None);
    let verdict = run(repo.path(), &["tests/a.rs", "src/b.py", "README.md"]);
    let message = blocked(&verdict);
    assert!(message.contains("src/b.py"), "{message}");
    assert!(!message.contains("tests/a.rs"), "{message}");
}

#[test]
fn inline_tests_allow_implementation_edits_before_red() {
    let repo = repo(Some("version: 1\ninline_tests: true\n"));
    assert!(matches!(
        run(repo.path(), &["src/lib.rs"]),
        Verdict::Allowed(_)
    ));
}

#[test]
fn committed_test_paths_replace_the_defaults() {
    let repo = repo(Some("version: 1\ntest_paths:\n  - \"checks/**\"\n"));
    let root = repo.path();
    assert!(matches!(run(root, &["checks/lib.rs"]), Verdict::Allowed(_)));
    assert!(matches!(run(root, &["tests/lib.rs"]), Verdict::Blocked(_)));
}

#[test]
fn absolute_paths_inside_the_repository_are_made_relative() {
    let repo = repo(None);
    let root = repo.path();
    let absolute = root.join("src/new/deep.rs");
    assert_eq!(
        repository_relative(root, root, absolute.to_str().expect("utf-8")).as_deref(),
        Some("src/new/deep.rs")
    );
    assert_eq!(
        repository_relative(root, &root.join("src"), "./a/../b.rs").as_deref(),
        Some("src/b.rs")
    );
    assert_eq!(
        repository_relative(root, root, "."),
        None,
        "the root is not a file"
    );
}

#[cfg(unix)]
#[test]
fn a_symlink_out_of_the_repository_is_outside() {
    let repo = repo(None);
    let root = repo.path();
    let outside = tempfile::tempdir().expect("outside");
    std::os::unix::fs::symlink(outside.path(), root.join("linked")).expect("symlink");
    assert_eq!(repository_relative(root, root, "linked/lib.rs"), None);
}
