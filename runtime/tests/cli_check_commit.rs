//! Process-level tests for `truenorth-mcp check-commit` (issue #695).
//!
//! Each test builds a real Git repository on a feature branch, stages a change, and runs the
//! binary the way the `commit-msg` hook does: in the worktree root, with the message file as
//! the only argument.
use std::fs;
use std::path::Path;
use std::process::{Command, Output};

use tempfile::TempDir;
use truenorth_mcp::engine::evidence::{self, EvidenceKind};

/// A repository with one commit on `main` and a checked-out `feature` branch.
struct Repo {
    dir: TempDir,
}

impl Repo {
    fn new() -> Self {
        let repo = Self {
            dir: tempfile::tempdir().expect("temp repo"),
        };
        repo.write("README.md", "fixture\n");
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["add", "-A"]);
        repo.git(&["commit", "-q", "-m", "chore: fixture"]);
        repo.git(&["checkout", "-q", "-b", "feature"]);
        repo
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn write(&self, relative: &str, body: &str) {
        let path = self.root().join(relative);
        fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
        fs::write(path, body).expect("write fixture file");
    }

    fn git(&self, args: &[&str]) -> String {
        let output = hermetic(Command::new("git"))
            .args(["-c", "user.email=t@e.st", "-c", "user.name=T"])
            .args(args)
            .current_dir(self.root())
            .output()
            .expect("run git");
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8(output.stdout)
            .expect("utf-8")
            .trim()
            .to_string()
    }

    fn stage(&self, relative: &str, body: &str) {
        self.write(relative, body);
        self.git(&["add", relative]);
    }

    fn check(&self, message: &str) -> Output {
        self.write(".git/COMMIT_EDITMSG", message);
        let mut command = hermetic(Command::new(env!("CARGO_BIN_EXE_truenorth-mcp")));
        if let Some(profile_file) = std::env::var_os("LLVM_PROFILE_FILE") {
            command.env("LLVM_PROFILE_FILE", profile_file);
        }
        command
            .args(["check-commit", ".git/COMMIT_EDITMSG"])
            .current_dir(self.root())
            .output()
            .expect("run truenorth-mcp")
    }

    fn head(&self) -> String {
        self.git(&["rev-parse", "HEAD"])
    }
}

/// A command with a cleared environment, `PATH`, and no user or system Git config.
fn hermetic(mut command: Command) -> Command {
    command.env_clear();
    if let Some(path) = std::env::var_os("PATH") {
        command.env("PATH", path);
    }
    command
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    command
}

fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn an_implementation_change_needs_a_tdd_step_since_head() {
    let repo = Repo::new();
    repo.stage("src/lib.rs", "pub fn f() {}\n");

    let blocked = repo.check("feat: add f\n");
    assert_eq!(blocked.status.code(), Some(2));
    let message = stderr(&blocked);
    assert!(message.contains("commit blocked"), "{message}");
    assert!(message.contains("src/lib.rs"), "{message}");
    assert!(message.contains("truenorth_tdd_cycle"), "{message}");

    evidence::record(repo.root(), EvidenceKind::Verify, &repo.head()).expect("record");
    assert_eq!(
        repo.check("feat: add f\n").status.code(),
        Some(2),
        "a verify pass does not cover an implementation change"
    );

    evidence::record(repo.root(), EvidenceKind::Tdd, &repo.head()).expect("record");
    let allowed = repo.check("feat: add f\n");
    assert!(allowed.status.success(), "{}", stderr(&allowed));
}

#[test]
fn evidence_from_before_the_last_commit_does_not_count() {
    let repo = Repo::new();
    evidence::record(repo.root(), EvidenceKind::Tdd, &repo.head()).expect("record");
    repo.stage("docs/guide.md", "notes\n");
    repo.git(&["commit", "-q", "-m", "docs: guide"]);

    repo.stage("src/lib.rs", "pub fn f() {}\n");
    assert_eq!(repo.check("feat: add f\n").status.code(), Some(2));
}

#[test]
fn a_test_only_change_accepts_a_verify_pass() {
    let repo = Repo::new();
    repo.stage("tests/feature.rs", "#[test]\nfn t() {}\n");
    let blocked = repo.check("test: cover f\n");
    assert_eq!(blocked.status.code(), Some(2));
    assert!(
        stderr(&blocked).contains("truenorth_verify_gate"),
        "{}",
        stderr(&blocked)
    );

    evidence::record(repo.root(), EvidenceKind::Verify, &repo.head()).expect("record");
    assert!(repo.check("test: cover f\n").status.success());
}

#[test]
fn a_relabeled_type_does_not_exempt_code() {
    let repo = Repo::new();
    repo.stage("src/lib.rs", "pub fn f() {}\n");
    assert_eq!(repo.check("docs: not really docs\n").status.code(), Some(2));
}

#[test]
fn docs_reverts_and_trunk_commits_need_nothing() {
    let repo = Repo::new();
    repo.stage("docs/guide.md", "notes\n");
    assert!(repo.check("docs: guide\n").status.success());

    repo.stage("src/lib.rs", "pub fn f() {}\n");
    assert!(
        repo.check("Revert \"feat: add f\"\n").status.success(),
        "a revert is allowed"
    );

    repo.git(&["stash", "-q"]);
    repo.git(&["checkout", "-q", "main"]);
    repo.git(&["stash", "pop", "-q"]);
    repo.git(&["add", "-A"]);
    assert!(
        repo.check("feat: add f\n").status.success(),
        "main is not checked"
    );
}

#[test]
fn an_unreadable_message_file_fails_closed() {
    let repo = Repo::new();
    let output = hermetic(Command::new(env!("CARGO_BIN_EXE_truenorth-mcp")))
        .args(["check-commit", "missing-message"])
        .current_dir(repo.root())
        .output()
        .expect("run truenorth-mcp");
    assert_eq!(output.status.code(), Some(2));
    assert!(stderr(&output).contains("could not read the commit message"));
}
