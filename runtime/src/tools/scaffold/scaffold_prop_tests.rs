//! Property and golden tests for the greenfield scaffold.
//!
//! Included from `scaffold.rs` via `#[path]`, so `super` is the scaffold module.
//!
//! Feature: agent-workspace-profiles, Property 13: greenfield scaffold is non-destructive.
//! For any pre-existing subset of the scaffold's target paths, running the scaffold leaves
//! each pre-existing path's bytes unchanged and reports it as skipped.

use std::fs;

use proptest::prelude::*;
use rmcp::handler::server::wrapper::Parameters;
use tempfile::TempDir;

use super::*;
fn run_scaffold(repo: &TempDir) {
    let srv = TrueNorthServer::test_server(repo.path().to_path_buf());
    let fut = srv.truenorth_scaffold_project(
        Parameters(ScaffoldArgs { profile: None }),
        rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(1)),
    );
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(fut)
        .expect("scaffold");
}

/// A representative set of target paths the scaffold emits, used to pre-seed subsets.
const TARGET_PATHS: [&str; 8] = [
    ".agent/layout.yml",
    ".agent/tasks/state.json",
    ".agent/memories/lessons.md",
    "AGENTS.md",
    "CONVENTIONS.md",
    ".githooks/commit-msg",
    ".github/commit-template.md",
    ".github/ISSUE_TEMPLATE/config.yml",
];

proptest! {
    #![proptest_config(ProptestConfig::with_cases(120))]

    /// Property 13: for any pre-existing subset of targets, the scaffold leaves those
    /// bytes unchanged and writes the rest.
    #[test]
    fn scaffold_is_non_destructive_over_any_preexisting_subset(
        preexist in prop::collection::vec(any::<bool>(), TARGET_PATHS.len())
    ) {
        let repo = TempDir::new().expect("temp repo");

        // Pre-seed the chosen subset with sentinel content.
        let mut sentinels = Vec::new();
        for (i, &path) in TARGET_PATHS.iter().enumerate() {
            if preexist[i] {
                let full = repo.path().join(path);
                fs::create_dir_all(full.parent().unwrap()).expect("parent");
                let content = format!("SENTINEL {path}\n");
                fs::write(&full, &content).expect("seed sentinel");
                sentinels.push((full, content));
            }
        }

        run_scaffold(&repo);

        // Every pre-existing path keeps its sentinel bytes unchanged.
        for (full, content) in &sentinels {
            prop_assert_eq!(&fs::read_to_string(full).expect("read"), content);
        }
        // Every target now exists (either the sentinel or a freshly written file).
        for path in TARGET_PATHS {
            prop_assert!(repo.path().join(path).exists(), "{} should exist", path);
        }
    }

}

/// Golden: the scaffold emits a language-agnostic tree with no code manifests or source.
#[test]
fn scaffold_emits_no_code_manifests() {
    let repo = TempDir::new().expect("temp repo");
    run_scaffold(&repo);
    for forbidden in [
        "Cargo.toml",
        "package.json",
        "src",
        "go.mod",
        "pyproject.toml",
    ] {
        assert!(
            !repo.path().join(forbidden).exists(),
            "emitted `{forbidden}`"
        );
    }
    // The two hooks and the root docs are present.
    assert!(repo.path().join(".githooks/commit-msg").is_file());
    assert!(repo.path().join(".githooks/post-merge").is_file());
    assert!(repo.path().join("AGENTS.md").is_file());
}
