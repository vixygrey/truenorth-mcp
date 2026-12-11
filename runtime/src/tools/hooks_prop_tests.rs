//! Property tests for the emitted git hooks.
//!
//! Included from `hooks.rs` via `#[path]`, so `super` is the hooks module. These write
//! the rendered scripts to disk and run them with `/bin/sh`, so they exercise the real
//! emitted behavior, not a reimplementation.
//!
//! Feature: agent-workspace-profiles, Property 12: commit-msg hook decision. The hook
//! exits 0 if and only if the subject uses an approved type and matches the
//! `type(scope): description` format, and either an id reference is present or the profile
//! does not require one. A merge or revert subject always exits 0.
//!
//! Feature: agent-workspace-profiles, Property 11: post-merge sweep safety. The hook never
//! deletes the current or trunk branch, deletes a topic branch only when it matches the
//! profile pattern and is provably present on the trunk, and deletes nothing on a detached
//! HEAD.

use std::fs;
use std::path::Path;
use std::process::Command;

use proptest::prelude::*;
use tempfile::TempDir;

use super::*;
use crate::engine::profile::{EPIC_BASED, GENERIC, ISSUE_PER_TASK, KANBAN, MILESTONE_BASED};

/// Write a script to `path` and mark it executable.
fn write_script(path: &Path, body: &str) {
    fs::write(path, body).expect("write script");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mut perms = fs::metadata(path).expect("metadata").permissions();
        perms.set_mode(0o755);
        fs::set_permissions(path, perms).expect("chmod");
    }
}

/// Run the commit-msg hook against a message, returning true when it exits 0.
///
/// A `truenorth-mcp` stub that allows every commit stands in for the evidence check, so
/// the result reflects only the message format rules.
fn run_commit_msg(profile: crate::engine::profile::Profile, message: &str) -> bool {
    run_commit_msg_with(profile, message, Some(0))
        .status
        .success()
}

/// Run the commit-msg hook with a `truenorth-mcp` stub that exits `stub_exit`, or with no
/// `truenorth-mcp` on `PATH` when it is `None`.
fn run_commit_msg_with(
    profile: crate::engine::profile::Profile,
    message: &str,
    stub_exit: Option<i32>,
) -> std::process::Output {
    let dir = TempDir::new().expect("temp dir");
    let hook = dir.path().join("commit-msg");
    write_script(&hook, &commit_msg_hook(profile));
    let msg_file = dir.path().join("COMMIT_EDITMSG");
    fs::write(&msg_file, message).expect("write message");
    let bin = dir.path().join("bin");
    fs::create_dir(&bin).expect("stub dir");
    if let Some(code) = stub_exit {
        write_script(
            &bin.join("truenorth-mcp"),
            &format!(
                "#!/bin/sh\n[ \"$1\" = check-commit ] || exit 9\n[ -f \"$2\" ] || exit 9\nexit {code}\n"
            ),
        );
    }

    Command::new("/bin/sh")
        .arg(&hook)
        .arg(&msg_file)
        .env("PATH", format!("{}:/usr/bin:/bin", bin.display()))
        .output()
        .expect("run commit-msg")
}

/// The five profiles, indexed for generation.
const PROFILES: [crate::engine::profile::Profile; 5] =
    [EPIC_BASED, ISSUE_PER_TASK, KANBAN, MILESTONE_BASED, GENERIC];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(120))]

    /// Property 12: the commit-msg hook exits 0 iff the type and format are valid and the
    /// id requirement is met.
    #[test]
    fn commit_msg_decision_matches_the_rule(
        profile_idx in 0usize..5,
        type_idx in 0usize..12,
        with_scope in any::<bool>(),
        with_id in any::<bool>(),
    ) {
        let profile = PROFILES[profile_idx];
        // Index 0..11 are approved types; index 11 is a bogus type.
        let types = [
            "feat", "fix", "docs", "style", "refactor", "perf", "test", "build", "ci",
            "chore", "revert",
        ];
        let (ty, type_ok) = if type_idx < types.len() {
            (types[type_idx], true)
        } else {
            ("wip", false)
        };
        let scope = if with_scope { "(core)" } else { "" };
        let id = if with_id { " (#12)" } else { "" };
        let subject = format!("{ty}{scope}: do the thing{id}");

        let accepted = run_commit_msg(profile, &subject);

        // Oracle: valid type and format, and the id requirement is met.
        let id_ok = with_id || !profile.require_issue_id;
        let expected = type_ok && id_ok;
        prop_assert_eq!(accepted, expected,
            "profile={} subject={:?} require_id={}", profile.name, subject, profile.require_issue_id);
    }

    /// Property 12: a generated merge or revert subject always exits 0.
    #[test]
    fn commit_msg_accepts_merge_and_revert(profile_idx in 0usize..5, revert in any::<bool>()) {
        let profile = PROFILES[profile_idx];
        let subject = if revert { "Revert \"feat: x\"" } else { "Merge branch 'topic'" };
        prop_assert!(run_commit_msg(profile, subject));
    }
}

/// Run a git command in `repo`, asserting success.
fn git(repo: &Path, args: &[&str]) {
    let ok = Command::new("git")
        .args(args)
        .current_dir(repo)
        .status()
        .expect("run git")
        .success();
    assert!(ok, "git {args:?} failed");
}

/// Whether a local branch exists in `repo`.
fn branch_exists(repo: &Path, name: &str) -> bool {
    Command::new("git")
        .args(["rev-parse", "--verify", &format!("refs/heads/{name}")])
        .current_dir(repo)
        .status()
        .expect("run git rev-parse")
        .success()
}

/// Initialize a git repo on `main` with one commit and a configured identity.
fn init_repo() -> TempDir {
    let dir = TempDir::new().expect("temp repo");
    let p = dir.path();
    git(p, &["init", "-q", "-b", "main"]);
    git(p, &["config", "user.email", "test@example.com"]);
    git(p, &["config", "user.name", "Test"]);
    fs::write(p.join("README.md"), "root\n").expect("seed file");
    git(p, &["add", "-A"]);
    git(p, &["commit", "-q", "-m", "chore: init"]);
    dir
}

/// Install and run the post-merge hook in `repo` for `profile`.
fn run_post_merge(repo: &Path, profile: crate::engine::profile::Profile) {
    let hooks_dir = repo.join(".githooks");
    fs::create_dir_all(&hooks_dir).expect("hooks dir");
    let hook = hooks_dir.join("post-merge");
    write_script(&hook, &post_merge_hook(profile));
    let ok = Command::new("/bin/sh")
        .arg(&hook)
        .current_dir(repo)
        .status()
        .expect("run post-merge")
        .success();
    assert!(ok, "post-merge hook exited non-zero");
}

#[test]
fn post_merge_deletes_a_merged_topic_branch_only() {
    // Property 11: a merged topic branch that matches the pattern is deleted, an unmerged
    // one is retained, and the trunk survives.
    let repo = init_repo();
    let p = repo.path();

    // A merged feature branch: create, commit, merge into main.
    git(p, &["checkout", "-q", "-b", "feat/e1-done"]);
    fs::write(p.join("a.txt"), "a\n").expect("write");
    git(p, &["add", "-A"]);
    git(p, &["commit", "-q", "-m", "feat: a (#1)"]);
    git(p, &["checkout", "-q", "main"]);
    git(
        p,
        &["merge", "-q", "--no-ff", "feat/e1-done", "-m", "merge"],
    );

    // An unmerged feature branch with a divergent commit.
    git(p, &["checkout", "-q", "-b", "feat/e2-open"]);
    fs::write(p.join("b.txt"), "b\n").expect("write");
    git(p, &["add", "-A"]);
    git(p, &["commit", "-q", "-m", "feat: b (#2)"]);
    git(p, &["checkout", "-q", "main"]);

    run_post_merge(p, EPIC_BASED);

    assert!(
        !branch_exists(p, "feat/e1-done"),
        "the merged branch is swept"
    );
    assert!(
        branch_exists(p, "feat/e2-open"),
        "the unmerged branch is retained"
    );
    assert!(branch_exists(p, "main"), "the trunk survives");
}

#[test]
fn post_merge_does_nothing_off_the_trunk() {
    // Property 11: the sweep runs only on the trunk.
    let repo = init_repo();
    let p = repo.path();

    // A merged branch that would be swept if the hook ran on the trunk.
    git(p, &["checkout", "-q", "-b", "feat/e1-done"]);
    fs::write(p.join("a.txt"), "a\n").expect("write");
    git(p, &["add", "-A"]);
    git(p, &["commit", "-q", "-m", "feat: a (#1)"]);
    git(p, &["checkout", "-q", "main"]);
    git(
        p,
        &["merge", "-q", "--no-ff", "feat/e1-done", "-m", "merge"],
    );

    // Move onto a topic branch, then run the hook. It must delete nothing.
    git(p, &["checkout", "-q", "-b", "feat/e9-working"]);
    run_post_merge(p, EPIC_BASED);

    assert!(
        branch_exists(p, "feat/e1-done"),
        "no sweep happens off the trunk"
    );
    assert!(branch_exists(p, "feat/e9-working"));
}

#[test]
fn post_merge_retains_a_branch_off_the_profile_pattern() {
    // Property 11: a merged branch whose name does not match the profile pattern is kept.
    let repo = init_repo();
    let p = repo.path();

    // The epic-based pattern requires an `e<number>` suffix, so `chore/cleanup` does not
    // match even though `chore` is a commit type.
    git(p, &["checkout", "-q", "-b", "chore/cleanup"]);
    fs::write(p.join("c.txt"), "c\n").expect("write");
    git(p, &["add", "-A"]);
    git(p, &["commit", "-q", "-m", "chore: c"]);
    git(p, &["checkout", "-q", "main"]);
    git(
        p,
        &["merge", "-q", "--no-ff", "chore/cleanup", "-m", "merge"],
    );

    run_post_merge(p, EPIC_BASED);

    assert!(
        branch_exists(p, "chore/cleanup"),
        "a merged branch off the profile pattern is retained"
    );
}

/// Commit `name` with `body` on the current branch.
fn commit_file(repo: &Path, name: &str, body: &str, message: &str) {
    fs::write(repo.join(name), body).expect("write");
    git(repo, &["add", "-A"]);
    git(repo, &["commit", "-q", "-m", message]);
}

/// Create `branch` off `main`, commit one file on it, and return to `main`.
fn topic_branch(repo: &Path, branch: &str, file: &str) {
    git(repo, &["checkout", "-q", "-b", branch, "main"]);
    commit_file(repo, file, &format!("{branch}\n"), "feat: topic work");
    git(repo, &["checkout", "-q", "main"]);
}

/// Squash-merge `branch` into `main` as one commit, the way a squash-merge PR lands.
fn squash_merge(repo: &Path, branch: &str) {
    git(repo, &["merge", "-q", "--squash", branch]);
    git(repo, &["commit", "-q", "-m", "feat: squashed topic"]);
}

/// A branch name that every profile pattern should accept for the commit `kind`.
fn branch_for(profile: crate::engine::profile::Profile, kind: &str) -> String {
    match profile.name {
        "epic-based" => format!("{kind}/e1-work"),
        "milestone-based" => format!("{kind}/m1-work"),
        _ => format!("{kind}/work"),
    }
}

#[test]
fn post_merge_branch_pattern_covers_every_commit_type() {
    // Issue #678: every type the commit-msg hook accepts names a sweepable branch.
    for profile in crate::engine::profile::ALL_PROFILES {
        let pattern = regex::Regex::new(profile.branch_pattern).expect("pattern");
        for kind in COMMIT_TYPES.split('|') {
            let branch = branch_for(profile, kind);
            assert!(
                pattern.is_match(&branch),
                "{} rejects {branch}",
                profile.name
            );
        }
    }
}

#[test]
fn commit_msg_and_post_merge_share_one_type_list() {
    // Issue #678: the two hooks render the same Conventional Commits type list.
    for profile in crate::engine::profile::ALL_PROFILES {
        assert!(commit_msg_hook(profile).contains(&format!("types='{COMMIT_TYPES}'")));
        assert!(post_merge_hook(profile).contains(COMMIT_TYPES));
    }
}

#[test]
fn post_merge_sweeps_a_merged_branch_for_any_commit_type() {
    // Issue #678: `docs/` and `ci/` branches are topic branches too.
    let repo = init_repo();
    let p = repo.path();
    for branch in ["docs/revise-specs-30", "ci/add-deny"] {
        topic_branch(p, branch, &format!("{}.txt", branch.replace('/', "-")));
        git(p, &["merge", "-q", "--no-ff", branch, "-m", "merge"]);
    }
    run_post_merge(p, GENERIC);
    assert!(!branch_exists(p, "docs/revise-specs-30"));
    assert!(!branch_exists(p, "ci/add-deny"));
}

#[test]
fn post_merge_sweeps_squash_merged_branches_after_the_trunk_moves_on() {
    // Issue #681: a squash merge leaves the branch a non-ancestor, and a later trunk
    // commit makes the trunk..branch diff non-empty. The merge-tree proof still holds.
    let repo = init_repo();
    let p = repo.path();
    topic_branch(p, "feat/a", "a.txt");
    topic_branch(p, "feat/b", "b.txt");
    topic_branch(p, "feat/unmerged", "c.txt");
    squash_merge(p, "feat/a");
    squash_merge(p, "feat/b");
    commit_file(p, "later.txt", "later\n", "chore: later trunk work");
    run_post_merge(p, GENERIC);
    assert!(!branch_exists(p, "feat/a"), "squash-merged feat/a is swept");
    assert!(!branch_exists(p, "feat/b"), "squash-merged feat/b is swept");
    assert!(
        branch_exists(p, "feat/unmerged"),
        "the unmerged branch is retained"
    );
    assert!(branch_exists(p, "main"));
}

#[test]
fn post_merge_retains_a_squash_merged_branch_whose_change_was_reverted() {
    // Issue #681: merging the branch again would re-add its change, so it is not a no-op.
    let repo = init_repo();
    let p = repo.path();
    topic_branch(p, "feat/a", "a.txt");
    squash_merge(p, "feat/a");
    git(p, &["rm", "-q", "a.txt"]);
    git(p, &["commit", "-q", "-m", "revert: drop a"]);
    run_post_merge(p, GENERIC);
    assert!(
        branch_exists(p, "feat/a"),
        "a reverted squash merge is retained"
    );
}

#[cfg(unix)]
#[test]
fn post_merge_falls_back_when_merge_tree_write_tree_is_unavailable() {
    // Issue #681: Git before 2.38 has no `merge-tree --write-tree`. A wrapper rejects it
    // the way old Git does, so the hook keeps only the ancestor and empty-diff proofs.
    let repo = init_repo();
    let p = repo.path();
    topic_branch(p, "feat/a", "a.txt");
    squash_merge(p, "feat/a");
    commit_file(p, "later.txt", "later\n", "chore: later trunk work");
    let shim = TempDir::new().expect("shim dir");
    let real_git = String::from_utf8(
        Command::new("sh")
            .args(["-c", "command -v git"])
            .output()
            .expect("locate git")
            .stdout,
    )
    .expect("git path");
    write_script(
        &shim.path().join("git"),
        &format!(
            "#!/bin/sh\nif [ \"$1\" = merge-tree ] && [ \"$2\" = --write-tree ]; then\n  echo 'error: unknown option' >&2\n  exit 129\nfi\nexec {} \"$@\"\n",
            real_git.trim()
        ),
    );
    let hook = p.join(".githooks/post-merge");
    fs::create_dir_all(hook.parent().expect("hooks dir")).expect("hooks dir");
    write_script(&hook, &post_merge_hook(GENERIC));
    let path = format!(
        "{}:{}",
        shim.path().display(),
        std::env::var("PATH").unwrap_or_default()
    );
    let ok = Command::new("/bin/sh")
        .arg(&hook)
        .current_dir(p)
        .env("PATH", path)
        .status()
        .expect("run post-merge")
        .success();
    assert!(ok, "the hook still exits 0 without merge-tree --write-tree");
    assert!(
        branch_exists(p, "feat/a"),
        "without the proof the branch is retained"
    );
}

#[test]
fn commit_msg_blocks_when_the_evidence_check_blocks() {
    // Issue #695: exit 2 from `check-commit` is a block, even for a valid message.
    let output = run_commit_msg_with(GENERIC, "feat: add f\n", Some(2));
    assert!(!output.status.success());
}

#[test]
fn commit_msg_runs_the_evidence_check_for_fixup_and_revert_subjects() {
    // A fixup label must not skip the evidence check; `check-commit` judges reverts itself.
    for subject in [
        "fixup! feat: add f\n",
        "Revert \"feat: add f\"\n",
        "Merge branch x\n",
    ] {
        let output = run_commit_msg_with(GENERIC, subject, Some(2));
        assert!(!output.status.success(), "{subject}");
    }
}

#[test]
fn commit_msg_skips_the_evidence_check_with_a_warning_for_an_older_binary() {
    // A binary without `check-commit` answers with a usage error, exit 1.
    let output = run_commit_msg_with(GENERIC, "feat: add f\n", Some(1));
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("check-commit exited 1"), "{stderr}");
}

#[test]
fn commit_msg_skips_the_evidence_check_with_a_warning_without_the_binary() {
    let output = run_commit_msg_with(GENERIC, "feat: add f\n", None);
    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("not on PATH"), "{stderr}");
}

#[test]
fn commit_msg_still_checks_the_format_after_the_evidence_check_allows() {
    let output = run_commit_msg_with(GENERIC, "not conventional\n", Some(0));
    assert!(!output.status.success());
}
