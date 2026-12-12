//! Unit tests for the greenfield scaffold core emission.
//!
//! Included from `scaffold.rs` via `#[path]`, so `super` is the scaffold module. The tool
//! method takes only `Parameters`, so a test drives it directly against a temp repo.
//!
//! Requirements: 5.1, 5.2, 5.3, 5.4, 5.5, 5.12.

use std::fs;

use rmcp::handler::server::wrapper::Parameters;
use tempfile::TempDir;

use super::*;

fn server(repo: &TempDir) -> TrueNorthServer {
    TrueNorthServer::test_server(repo.path().to_path_buf())
}

async fn scaffold(srv: &TrueNorthServer) -> Result<(), ErrorData> {
    scaffold_with(srv, None).await
}

async fn scaffold_with(
    srv: &TrueNorthServer,
    profile: Option<serde_json::Value>,
) -> Result<(), ErrorData> {
    srv.truenorth_scaffold_project(
        Parameters(ScaffoldArgs { profile }),
        rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(1)),
    )
    .await
    .map(|_| ())
}

#[tokio::test]
async fn scaffold_rejects_the_removed_profile_argument_and_writes_nothing() {
    // 3.0.0 has one workflow. A call that still names a profile fails with a clear error.
    for profile in [
        serde_json::json!("kanban"),
        serde_json::json!("issue-per-task"),
    ] {
        let repo = TempDir::new().expect("temp repo");
        let error = scaffold_with(&server(&repo), Some(profile))
            .await
            .expect_err("profile is rejected");
        assert!(
            error.message.contains("removed in TrueNorth-MCP 3.0.0"),
            "{}",
            error.message
        );
        assert!(!repo.path().join(".agent").exists());
        assert!(!repo.path().join("AGENTS.md").exists());
    }
}

#[tokio::test]
async fn scaffold_emits_the_agent_tree_and_root_docs() {
    let repo = TempDir::new().expect("temp repo");
    let srv = server(&repo);
    scaffold(&srv).await.expect("scaffold");

    let root = repo.path();
    // The .agent/ contract and required area files exist, and no profile file is seeded.
    assert!(root.join(".agent/layout.yml").is_file());
    assert!(!root.join(".agent/profile.yml").exists());
    assert!(root.join(".agent/tasks/state.json").is_file());
    assert!(root.join(".agent/memories/glossary.md").is_file());
    assert!(!root.join(".agent/telemetry/runs.yml").exists());
    // Backlog ownership is explicit.
    assert_eq!(
        fs::read_to_string(root.join(".agent/tasks/backlog.yml")).expect("read backlog"),
        "version: '1'\nownership:\n  mode: local\nbacklog: []\n"
    );
    assert_eq!(
        fs::read_to_string(root.join(".agent/tasks/execution-status.yml")).expect("read status"),
        "tasks: {}\ngroups: {}\ndevelopment_status: {}\n"
    );
    // Root docs carry the workspace and operating-model contracts.
    assert!(root.join("AGENTS.md").is_file());
    assert!(root.join("CONVENTIONS.md").is_file());
    let agents = fs::read_to_string(root.join("AGENTS.md")).expect("read agent guidance");
    assert!(agents.contains(".agent/"));
    assert!(agents.contains("local stdio tool for individuals and small teams"));
    assert!(agents.contains("one mutating server supported per worktree"));
    assert!(agents.contains("Parallel mutating agents use separate Git worktrees"));
    assert!(agents.contains("Git is the durable collaboration"));
    assert!(agents.contains("Shared network-filesystem mutation"));
    assert!(agents.contains("multi-user hosting"));
    assert!(agents.contains("centralized policy enforcement"));
    assert!(agents.contains("https://github.com/vixygrey/truenorth-mcp#operating-model"));
}

#[tokio::test]
async fn scaffold_is_language_agnostic() {
    // Requirement 5.4: no Cargo.toml, no package.json, no source tree.
    let repo = TempDir::new().expect("temp repo");
    let srv = server(&repo);
    scaffold(&srv).await.expect("scaffold");

    assert!(!repo.path().join("Cargo.toml").exists());
    assert!(!repo.path().join("package.json").exists());
    assert!(!repo.path().join("src").exists());
}

#[tokio::test]
async fn scaffold_is_non_destructive_on_a_second_run() {
    // Requirement 5.12: an existing path is left unchanged and reported as skipped.
    let repo = TempDir::new().expect("temp repo");
    let srv = server(&repo);
    scaffold(&srv).await.expect("first");

    // Tamper with one seeded file, then re-run.
    let state = repo.path().join(".agent/tasks/state.json");
    fs::write(&state, "phase: integrate\n").expect("tamper");
    scaffold(&srv).await.expect("second");

    // The tampered content survives, since the second run skipped the existing file.
    assert_eq!(
        fs::read_to_string(&state).expect("read state"),
        "phase: integrate\n"
    );
}

#[tokio::test]
async fn scaffold_emits_hooks_and_github_templates() {
    let repo = TempDir::new().expect("temp repo");
    let srv = server(&repo);
    scaffold(&srv).await.expect("scaffold");

    let root = repo.path();
    assert!(root.join(".githooks/commit-msg").is_file());
    assert!(root.join(".githooks/post-merge").is_file());
    assert!(root.join(".github/commit-template.md").is_file());
    assert!(root.join(".github/pull-request-template.md").is_file());
    assert!(root.join(".github/ISSUE_TEMPLATE/bug.md").is_file());
    assert!(root.join(".github/ISSUE_TEMPLATE/feature.md").is_file());
    assert!(root.join(".github/ISSUE_TEMPLATE/config.yml").is_file());

    // The emitted commit-msg hook is the generated one.
    let hook = fs::read_to_string(root.join(".githooks/commit-msg")).expect("read hook");
    assert!(hook.starts_with("#!/bin/sh\n"));
}

#[tokio::test]
async fn oversized_scaffold_receipt_writes_nothing() {
    let repo = TempDir::new().expect("temp repo");
    let srv = TrueNorthServer::from_context(crate::server::ServerContext::with_config(
        repo.path().to_path_buf(),
        crate::engine::features::Features::default(),
        crate::engine::features::TokenCaps {
            tool_payload_tokens: 1,
        },
    ));
    let error = srv
        .truenorth_scaffold_project(
            Parameters(ScaffoldArgs { profile: None }),
            rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(1)),
        )
        .await
        .expect_err("receipt exceeds cap");
    assert!(error.message.contains("token cap"));
    assert!(!repo.path().join(".agent").exists());
    assert!(!repo.path().join("AGENTS.md").exists());
}

#[tokio::test]
async fn scaffold_prints_the_hooks_path_command_without_running_it() {
    // Requirement 5.7: the command is reported, not run. So core.hooksPath is not set.
    let repo = TempDir::new().expect("temp repo");
    let srv = server(&repo);
    let result = srv
        .truenorth_scaffold_project(
            Parameters(ScaffoldArgs { profile: None }),
            rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(1)),
        )
        .await
        .expect("scaffold");

    // The result carries the command text.
    let text = result.content[0]
        .as_text()
        .expect("text content")
        .text
        .clone();
    assert!(text.contains("git config core.hooksPath .githooks"));
}

#[test]
fn issue_forms_carry_the_id_field_and_no_grouping_field() {
    // Requirement 5.11: every issue form asks for the issue or ticket id. Grouping is
    // optional, so no form asks for a grouping id.
    for form in [bug_form(), feature_form()] {
        assert!(form.contains("## Issue or ticket id"), "{form}");
        assert!(
            !form.contains("## epic id") && !form.contains("## milestone id"),
            "{form}"
        );
    }
}

#[test]
fn bug_form_does_not_request_its_own_external_link() {
    let form = bug_form();

    assert!(!form.contains("External tracker link"));
}

#[tokio::test]
async fn scaffold_github_templates_carry_no_hardcoded_project_urls() {
    // Requirement 5.10: generic structure only, no copied domain content. The only URL is
    // the placeholder contact link.
    let repo = TempDir::new().expect("temp repo");
    let srv = server(&repo);
    scaffold(&srv).await.expect("scaffold");

    let config = fs::read_to_string(repo.path().join(".github/ISSUE_TEMPLATE/config.yml"))
        .expect("read config");
    assert!(
        config.contains("example.invalid"),
        "uses a placeholder host"
    );
}

#[tokio::test]
async fn scaffold_does_not_emit_the_retired_guard_hook() {
    let repo = TempDir::new().expect("temp repo");
    scaffold(&server(&repo)).await.expect("scaffold");
    assert!(!repo.path().join(".kiro/hooks/jev-guard.json").exists());
}

#[test]
fn scaffold_plan_reports_and_preserves_mixed_existing_targets() {
    let repo = TempDir::new().expect("temp repo");
    let state = repo.path().join(".agent/tasks/state.json");
    fs::create_dir_all(state.parent().expect("state parent")).expect("tasks dir");
    fs::write(&state, "human state\n").expect("seed state");
    fs::write(repo.path().join("AGENTS.md"), "human agents\n").expect("seed agents");

    let emissions = scaffold_project(repo.path()).expect("scaffold project");
    assert!(emissions.contains(&Emission::Skipped(".agent/tasks/state.json".to_string())));
    assert!(emissions.contains(&Emission::Skipped("AGENTS.md".to_string())));
    assert!(emissions.contains(&Emission::Wrote(".agent/layout.yml".to_string())));
    assert_eq!(fs::read_to_string(state).expect("state"), "human state\n");
    assert_eq!(
        fs::read_to_string(repo.path().join("AGENTS.md")).expect("agents"),
        "human agents\n"
    );
    assert!(repo.path().join(".agent/layout.yml").is_file());
}

#[test]
fn result_json_separates_written_and_skipped_paths() {
    let value = result_json(
        &[
            Emission::Wrote(".agent/layout.yml".to_string()),
            Emission::Skipped("AGENTS.md".to_string()),
        ],
        true,
    );
    assert!(value.get("profile").is_none());
    assert_eq!(value["wrote"], serde_json::json!([".agent/layout.yml"]));
    assert_eq!(value["skipped"], serde_json::json!(["AGENTS.md"]));
    assert_eq!(value["next_step"], HOOKS_PATH_COMMAND);
}

#[test]
fn template_fallback_and_grouping_kind_are_rendered_deterministically() {
    assert_eq!(starter_seed("tasks/custom.yml"), "{}\n");
    let conventions = conventions_md();
    assert!(
        conventions.contains("grouping key is `ticket`"),
        "{conventions}"
    );
    assert!(!conventions.contains("profile"), "{conventions}");
}

#[test]
fn scaffold_sources_mark_only_the_git_hooks_executable() {
    // Issue #679: Git ignores a hook without the executable bit.
    for source in scaffold_sources() {
        let expected = if source.path.starts_with(".githooks/") {
            "0755"
        } else {
            "0644"
        };
        assert_eq!(source.mode, expected, "{}", source.path);
    }
}

#[cfg(unix)]
#[tokio::test]
async fn scaffold_tool_emits_executable_git_hooks() {
    use std::os::unix::fs::PermissionsExt;
    let repo = TempDir::new().expect("temp repo");
    scaffold(&server(&repo)).await.expect("scaffold");
    for hook in [".githooks/commit-msg", ".githooks/post-merge"] {
        let mode = fs::metadata(repo.path().join(hook))
            .expect("hook metadata")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o755, "{hook} must be executable");
    }
    let agents = fs::metadata(repo.path().join("AGENTS.md")).expect("agents metadata");
    assert_eq!(
        agents.permissions().mode() & 0o111,
        0,
        "AGENTS.md stays non-executable"
    );
}

#[test]
fn result_json_points_to_the_verify_setting_until_it_is_configured() {
    // Issue #652: a fresh workspace names the verify setting without inventing a command.
    let missing = result_json(&[], false);
    assert_eq!(missing["verify_gate"]["configured"], false);
    assert_eq!(missing["verify_gate"]["setting"], ".agent/config/gates.yml");
    assert_eq!(missing["verify_gate"]["override"], "TRUENORTH_VERIFY_CMD");
    let step = missing["verify_gate"]["next_step"]
        .as_str()
        .expect("next step");
    assert!(step.contains("TRUENORTH_VERIFY_CMD"), "{step}");
    assert!(step.contains(".agent/config/gates.yml"), "{step}");
    assert!(step.contains("CI"), "{step}");
    for invented in ["cargo", "npm", "pytest", "make"] {
        assert!(!step.contains(invented), "{step}");
    }
    let configured = result_json(&[], true);
    assert_eq!(configured["verify_gate"]["configured"], true);
    assert_eq!(
        configured["verify_gate"]["next_step"],
        serde_json::Value::Null
    );
    assert_eq!(configured["next_step"], HOOKS_PATH_COMMAND);
}
