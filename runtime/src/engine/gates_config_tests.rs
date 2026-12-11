//! Unit tests for gate command resolution (issue #692).
//!
//! Included from `gates_config.rs` via `#[path]`, so `super` is the module. Every test runs
//! real `git` in a temp repository with global and system config disabled, and passes the
//! environment explicitly, so neither the developer's git config nor the test process
//! environment can change a result.

use std::fs;
use std::path::Path;
use std::process::Command;

use tempfile::TempDir;

use super::*;

fn hermetic_git() -> Command {
    let mut command = Command::new("git");
    command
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
    assert!(output.status.success(), "git {args:?} failed");
    String::from_utf8(output.stdout)
        .expect("utf-8")
        .trim()
        .to_string()
}

fn repo() -> TempDir {
    let repo = TempDir::new().expect("temp repo");
    git(repo.path(), &["init", "-q", "-b", "main"]);
    git(repo.path(), &["config", "user.email", "test@example.com"]);
    git(repo.path(), &["config", "user.name", "Test"]);
    repo
}

fn write_gates(root: &Path, body: &str) {
    let path = root.join(GATES_REL_PATH);
    fs::create_dir_all(path.parent().expect("config dir")).expect("config dir");
    fs::write(path, body).expect("gates file");
}

fn commit_all(root: &Path, message: &str) -> String {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-q", "-m", message]);
    git(root, &["rev-parse", "HEAD"])
}

fn no_env(_: &str) -> Option<String> {
    None
}

fn resolve_repo(root: &Path, kind: GateKind) -> Result<ResolvedCommand, GatesError> {
    resolve_with(root, kind, no_env, hermetic_git)
}

#[test]
fn a_committed_gates_file_supplies_the_verify_command_with_provenance() {
    let repo = repo();
    write_gates(repo.path(), "version: 1\nverify: cargo test --locked\n");
    let head = commit_all(repo.path(), "chore: gates");
    let resolved = resolve_repo(repo.path(), GateKind::Verify).expect("resolved");
    assert_eq!(resolved.command, "cargo test --locked");
    assert_eq!(resolved.source, CommandSource::Repository);
    assert_eq!(resolved.config_commit.as_deref(), Some(head.as_str()));
    assert_eq!(resolved.command_sha256().len(), 64);
}

#[test]
fn an_uncommitted_edit_does_not_change_the_command() {
    let repo = repo();
    write_gates(repo.path(), "version: 1\nverify: cargo test --locked\n");
    commit_all(repo.path(), "chore: gates");
    write_gates(repo.path(), "version: 1\nverify: \"true\"\n");
    let resolved = resolve_repo(repo.path(), GateKind::Verify).expect("resolved");
    assert_eq!(resolved.command, "cargo test --locked");
    assert!(working_tree_differs(repo.path(), hermetic_git));
}

#[test]
fn the_environment_override_wins_and_is_recorded() {
    let repo = repo();
    write_gates(repo.path(), "version: 1\nverify: cargo test --locked\n");
    commit_all(repo.path(), "chore: gates");
    let env = |name: &str| (name == VERIFY_CMD_ENV).then(|| "make check".to_string());
    let resolved =
        resolve_with(repo.path(), GateKind::Verify, env, hermetic_git).expect("resolved");
    assert_eq!(resolved.command, "make check");
    assert_eq!(resolved.source, CommandSource::Environment);
    assert_eq!(resolved.config_commit, None);
}

#[test]
fn the_test_template_has_its_own_entry_and_override() {
    let repo = repo();
    write_gates(
        repo.path(),
        "version: 1\nverify: cargo test --locked\ntest: cargo test --locked {name}\n",
    );
    commit_all(repo.path(), "chore: gates");
    let resolved = resolve_repo(repo.path(), GateKind::Test).expect("resolved");
    assert_eq!(resolved.command, "cargo test --locked {name}");
    let env = |name: &str| (name == TEST_CMD_ENV).then(|| "pytest {file}".to_string());
    let overridden =
        resolve_with(repo.path(), GateKind::Test, env, hermetic_git).expect("resolved");
    assert_eq!(overridden.command, "pytest {file}");
    assert_eq!(overridden.source, CommandSource::Environment);
}

#[test]
fn a_repository_without_commits_names_the_commit_step() {
    let repo = repo();
    write_gates(repo.path(), "version: 1\nverify: cargo test\n");
    let error = resolve_repo(repo.path(), GateKind::Verify).expect_err("no commits");
    assert_eq!(
        error,
        GatesError::NotConfigured(NotConfiguredReason::NoCommit)
    );
    assert!(error.to_string().contains("commit"), "{error}");
}

#[test]
fn a_file_absent_at_head_is_not_configured() {
    let repo = repo();
    fs::write(repo.path().join("README.md"), "x\n").expect("file");
    commit_all(repo.path(), "chore: init");
    write_gates(repo.path(), "version: 1\nverify: cargo test\n");
    let error = resolve_repo(repo.path(), GateKind::Verify).expect_err("not at HEAD");
    assert_eq!(
        error,
        GatesError::NotConfigured(NotConfiguredReason::FileNotCommitted)
    );
    assert!(error.to_string().contains(GATES_REL_PATH), "{error}");
}

#[test]
fn a_missing_entry_is_not_configured() {
    let repo = repo();
    write_gates(repo.path(), "version: 1\nverify: cargo test\n");
    commit_all(repo.path(), "chore: gates");
    let error = resolve_repo(repo.path(), GateKind::Test).expect_err("no test entry");
    assert_eq!(
        error,
        GatesError::NotConfigured(NotConfiguredReason::EntryMissing)
    );
    let described = error.describe(GateKind::Test);
    assert!(described.contains("`test`"), "{described}");
    assert!(described.contains(TEST_CMD_ENV), "{described}");
}

#[test]
fn an_invalid_file_is_an_error_not_a_missing_command() {
    for (body, needle) in [
        ("version: 2\nverify: cargo test\n", "version"),
        ("version: 1\nverify: cargo test\nextra: x\n", "extra"),
        ("version: 1\nverify: \"  \"\n", "empty"),
        ("[not, a, map]\n", "gates.yml"),
    ] {
        let repo = repo();
        write_gates(repo.path(), body);
        commit_all(repo.path(), "chore: gates");
        match resolve_repo(repo.path(), GateKind::Verify) {
            Err(GatesError::Invalid(message)) => {
                assert!(message.contains(needle), "{body:?}: {message}");
            }
            other => panic!("{body:?}: expected Invalid, got {other:?}"),
        }
    }
}

#[test]
fn an_empty_environment_override_does_not_count() {
    let repo = repo();
    write_gates(repo.path(), "version: 1\nverify: cargo test\n");
    commit_all(repo.path(), "chore: gates");
    let env = |name: &str| (name == VERIFY_CMD_ENV).then(|| "   ".to_string());
    let resolved =
        resolve_with(repo.path(), GateKind::Verify, env, hermetic_git).expect("resolved");
    assert_eq!(resolved.source, CommandSource::Repository);
}

#[test]
fn the_digest_is_the_sha256_of_the_exact_command() {
    let resolved = ResolvedCommand {
        command: "cargo test".to_string(),
        source: CommandSource::Agent,
        config_commit: None,
    };
    assert_eq!(
        resolved.command_sha256(),
        crate::engine::digest::sha256(b"cargo test")
    );
}

#[test]
fn the_policy_defaults_when_no_gates_file_is_committed() {
    let repo = repo();
    let policy = policy_with(repo.path(), hermetic_git).expect("default policy");
    assert_eq!(policy, GatesPolicy::default());
    assert!(!policy.inline_tests);
    assert_eq!(policy.test_paths, None);
}

#[test]
fn the_policy_reads_test_paths_and_inline_tests_from_head() {
    let repo = repo();
    write_gates(
        repo.path(),
        "version: 1\nverify: cargo test\ninline_tests: true\ntest_paths:\n  - \"src/**/*_tests.rs\"\n",
    );
    commit_all(repo.path(), "chore: gates");
    write_gates(repo.path(), "version: 1\nverify: cargo test\n");
    let policy = policy_with(repo.path(), hermetic_git).expect("policy");
    assert!(
        policy.inline_tests,
        "the committed value applies, not the edit"
    );
    assert_eq!(
        policy.test_paths,
        Some(vec!["src/**/*_tests.rs".to_string()])
    );
    let classifier = policy.classifier().expect("classifier");
    assert_eq!(
        classifier.classify("src/engine/cockpit_tests.rs"),
        crate::engine::file_class::FileClass::Test
    );
}

#[test]
fn invalid_test_paths_make_the_policy_invalid() {
    let repo = repo();
    write_gates(
        repo.path(),
        "version: 1\nverify: cargo test\ntest_paths:\n  - \"../outside/**\"\n",
    );
    commit_all(repo.path(), "chore: gates");
    match policy_with(repo.path(), hermetic_git) {
        Err(GatesError::Invalid(message)) => assert!(message.contains("test_paths"), "{message}"),
        other => panic!("expected Invalid, got {other:?}"),
    }
}
