//! End-to-end integration test for the wired server (task 15.2).
//!
//! An in-process MCP client drives `resources/list`, `resources/read`, and a Discover to
//! Integrate tool sequence against a temp repo over an in-memory duplex transport. The
//! test asserts the tools write through to the cockpit files and that a `resources/read`
//! reflects the current on-disk content, including a change made after the first read.
//!
//! The watcher-detected `resources/updated` notification is exercised in the unit tests
//! for the debouncer; here the focus is the wired request path, which is deterministic.
//!
//! Requirements: 1.1, 2.1, 2.3, 5.1, 5.4, 5.5.

use std::fs;

use rmcp::ServiceExt;
use rmcp::model::{CallToolRequestParams, CallToolResult, ContentBlock, ReadResourceRequestParams};
use tempfile::tempdir;

use crate::config::VERIFY_CMD_ENV;
use crate::server::TrueNorthServer;

/// Seed a minimal repo so root resolution and the tools have something to work with.
fn seed_repo(root: &std::path::Path) {
    fs::create_dir_all(root.join("skills/develop-tdd")).expect("skills dir");
    fs::write(root.join("skills/develop-tdd/SKILL.md"), "# TDD\n").expect("skill");
    // The cockpit files live under .agent/tasks/ after the relocation (Requirement 2).
    fs::create_dir_all(root.join(".agent/tasks")).expect("tasks dir");
    fs::write(
        root.join(".agent/tasks/state.json"),
        "{\"active_epic\":\"e01\"}\n",
    )
    .expect("state");
    fs::write(
        root.join(".agent/tasks/release-plan.json"),
        "{\"build_order\":[\"e01\"]}\n",
    )
    .expect("plan");
}

/// Commit `.agent/config/gates.yml` with `test: sh {file}` and a failing test file.
fn commit_tdd_fixture(root: &std::path::Path) {
    fs::create_dir_all(root.join(".agent/config")).expect("config dir");
    fs::write(
        root.join(".agent/config/gates.yml"),
        "version: 1\nverify: \"true\"\ntest: sh {file}\n",
    )
    .expect("gates file");
    fs::create_dir_all(root.join("tests")).expect("tests dir");
    fs::write(root.join("tests/feature.sh"), "exit 1\n").expect("failing test");
    for args in [
        &["init", "-q", "-b", "main"][..],
        &["add", "-A"][..],
        &["commit", "-q", "-m", "chore: tdd fixture"][..],
    ] {
        let status = std::process::Command::new("git")
            .args(["-c", "user.email=t@e.st", "-c", "user.name=T"])
            .args(args)
            .current_dir(root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .status()
            .expect("run git");
        assert!(status.success(), "git {args:?}");
    }
}

#[tokio::test]
async fn full_lifecycle_over_in_process_client() -> anyhow::Result<()> {
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();
    seed_repo(&root);

    // Wire the server and a client over an in-memory duplex transport.
    let (server_transport, client_transport) = tokio::io::duplex(8192);
    let server = TrueNorthServer::test_server(root.clone());
    let server_handle = tokio::spawn(async move {
        server.serve(server_transport).await?.waiting().await?;
        anyhow::Ok(())
    });
    let client = ().serve(client_transport).await?;

    // resources/list returns the five served resources (Requirements 5.1, 9.2).
    let resources = client.list_all_resources().await?;
    let uris: Vec<&str> = resources.iter().map(|r| r.uri.as_str()).collect();
    assert!(uris.contains(&"truenorth://state"));
    assert!(uris.contains(&"truenorth://cockpit"));
    assert!(uris.contains(&"truenorth://ontology"));
    assert!(uris.contains(&"truenorth://conventions"));
    assert!(uris.contains(&"truenorth://adr"));

    // resources/read returns the current on-disk state (Requirement 5.5).
    let state = read_text(&client, "truenorth://state").await?;
    assert!(state.contains("\"active_epic\":\"e01\""));

    // Drive a phase advance. The tool writes state.json (Requirements 2.1, 2.3).
    let advance_result = call_tool(
        &client,
        "truenorth_advance_phase",
        serde_json::json!({
            "from_phase": "discover",
            "to_phase": "design",
            "artifacts_summary": "Modeled the domain."
        }),
    )
    .await?;
    let advance_receipt = result_json(&advance_result)?;
    assert_receipt_change(
        &advance_receipt,
        "truenorth_advance_phase",
        ".agent/tasks/state.json",
        &root.join(".agent/tasks/state.json"),
    )?;

    // The state resource now reflects the written phase (Requirement 5.4/5.5).
    let after_advance = read_text(&client, "truenorth://state").await?;
    assert!(
        after_advance.contains("\"phase\": \"design\""),
        "state reflects the advance"
    );

    // Record a task. The tool appends to release-plan.json (Requirements 2.1, 2.5).
    let task_result = call_tool(
        &client,
        "truenorth_record_task",
        serde_json::json!({
            "epic_id": "e80",
            "task_name": "Wire the server",
            "verify_command": "cargo test"
        }),
    )
    .await?;
    let task_receipt = result_json(&task_result)?;
    assert_receipt_change(
        &task_receipt,
        "truenorth_record_task",
        ".agent/tasks/release-plan.json",
        &root.join(".agent/tasks/release-plan.json"),
    )?;
    assert_ne!(
        advance_receipt["receipt"]["correlation_id"],
        task_receipt["receipt"]["correlation_id"]
    );

    // The cockpit resource reflects the appended task.
    let cockpit = read_text(&client, "truenorth://cockpit").await?;
    assert!(
        cockpit.contains("Wire the server"),
        "cockpit reflects the task"
    );

    // A direct disk edit is reflected on the next read (disk is the source of truth).
    fs::write(
        root.join(".agent/tasks/state.json"),
        "{\"active_epic\":\"e99\",\"phase\":\"integrate\"}\n",
    )?;
    let after_edit = read_text(&client, "truenorth://state").await?;
    assert!(after_edit.contains("e99"), "read reflects the on-disk edit");

    // Tear down.
    client.cancel().await?;
    server_handle.abort();
    Ok(())
}

#[tokio::test]
async fn legacy_evidence_gate_requests_error_over_the_client() -> anyhow::Result<()> {
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();
    seed_repo(&root);
    let (client, handle) = connect(root).await?;

    for args in [
        serde_json::json!({
            "phase": "review",
            "mode": "evidence",
            "test_evidence": "tests passed",
        }),
        serde_json::json!({
            "phase": "review",
            "test_evidence": "tests passed",
        }),
    ] {
        let arguments = args.as_object().cloned().unwrap_or_default();
        let result = client
            .call_tool(
                CallToolRequestParams::new("truenorth_verify_gate").with_arguments(arguments),
            )
            .await?;
        assert!(
            result.is_error.unwrap_or(false),
            "legacy evidence request unexpectedly passed: {result:?}"
        );
        assert!(
            format!("{result:?}").contains("unknown field"),
            "legacy evidence request must identify its rejected field: {result:?}"
        );
    }

    client.cancel().await?;
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn configured_review_gate_passes_over_the_client() -> anyhow::Result<()> {
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();
    seed_repo(&root);
    unsafe {
        std::env::set_var(VERIFY_CMD_ENV, "true");
    }

    let (client, handle) = connect(root).await?;
    let result = client
        .call_tool(
            CallToolRequestParams::new("truenorth_verify_gate").with_arguments(
                serde_json::json!({ "phase": "review" })
                    .as_object()
                    .cloned()
                    .expect("object"),
            ),
        )
        .await?;
    unsafe {
        std::env::remove_var(VERIFY_CMD_ENV);
    }

    assert!(
        !result.is_error.unwrap_or(false),
        "configured review gate unexpectedly failed: {result:?}"
    );
    let text = match result.content.first() {
        Some(rmcp::model::ContentBlock::Text(text)) => &text.text,
        other => panic!("configured review gate returned no text result: {other:?}"),
    };
    let report: serde_json::Value = serde_json::from_str(text)?;
    assert_eq!(
        report["passed"], true,
        "configured review gate result: {report}"
    );

    client.cancel().await?;
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn advance_phase_rejects_invalid_transition_over_the_client() -> anyhow::Result<()> {
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();
    seed_repo(&root);
    let original = "{\"active_epic\":\"e01\",\"phase\":\"design\"}\n";
    fs::write(root.join(".agent/tasks/state.json"), original)?;
    let (client, handle) = connect(root.clone()).await?;

    let error = client
        .call_tool(
            CallToolRequestParams::new("truenorth_advance_phase").with_arguments(
                serde_json::json!({
                    "from_phase": "design",
                    "to_phase": "execute",
                    "artifacts_summary": "Skipped plan."
                })
                .as_object()
                .cloned()
                .expect("object"),
            ),
        )
        .await
        .expect_err("invalid transition must fail");
    assert!(
        format!("{error:?}").contains("next phase must be `plan`"),
        "transition error identifies the expected phase: {error:?}"
    );
    assert_eq!(
        fs::read_to_string(root.join(".agent/tasks/state.json"))?,
        original,
        "rejected request leaves the state file unchanged"
    );

    client.cancel().await?;
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn build_skill_graph_writes_the_cache_under_agent() -> anyhow::Result<()> {
    // #162: the persisted skill graph is a regenerable cache under .agent/, written
    // through the write guard (ADR-0008). It must not land in the crate source tree.
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();
    seed_repo(&root);

    let (client, handle) = connect(root.clone()).await?;

    let graph_result = call_tool(&client, "build_skill_graph", serde_json::json!({})).await?;
    assert_receipt_change(
        &result_json(&graph_result)?,
        "build_skill_graph",
        ".agent/tasks/skill-graph.jsonl",
        &root.join(".agent/tasks/skill-graph.jsonl"),
    )?;

    // The cache is written under .agent/tasks/, not in the crate source tree.
    assert!(
        root.join(".agent/tasks/skill-graph.jsonl").is_file(),
        "the graph cache is written under .agent/tasks/"
    );
    assert!(
        !root.join("truenorth-mcp/graph.jsonl").exists(),
        "the graph is not written into the crate source tree"
    );

    // The graph is readable back through read_graph, so the round-trip holds.
    let result = client
        .call_tool(CallToolRequestParams::new("read_graph").with_arguments(serde_json::Map::new()))
        .await?;
    assert!(
        !result.is_error.unwrap_or(false),
        "read_graph resolves the cache written under .agent/"
    );

    client.cancel().await?;
    handle.abort();
    Ok(())
}

/// Read a resource's first text content block.
async fn read_text(
    client: &rmcp::service::RunningService<rmcp::RoleClient, ()>,
    uri: &str,
) -> anyhow::Result<String> {
    let result = client
        .read_resource(ReadResourceRequestParams::new(uri))
        .await?;
    let text = result
        .contents
        .first()
        .and_then(|c| match c {
            rmcp::model::ResourceContents::TextResourceContents { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    Ok(text)
}

/// Call a tool with JSON arguments and assert it did not error.
async fn call_tool(
    client: &rmcp::service::RunningService<rmcp::RoleClient, ()>,
    name: &'static str,
    args: serde_json::Value,
) -> anyhow::Result<CallToolResult> {
    let arguments = args.as_object().cloned().unwrap_or_default();
    let result = client
        .call_tool(CallToolRequestParams::new(name).with_arguments(arguments))
        .await?;
    assert!(
        !result.is_error.unwrap_or(false),
        "tool `{name}` returned an error: {result:?}"
    );
    Ok(result)
}

fn result_json(result: &CallToolResult) -> anyhow::Result<serde_json::Value> {
    let text = result
        .content
        .first()
        .and_then(ContentBlock::as_text)
        .ok_or_else(|| anyhow::anyhow!("tool result has no text content"))?;
    Ok(serde_json::from_str(&text.text)?)
}

fn assert_receipt_change(
    result: &serde_json::Value,
    operation: &str,
    relative_path: &str,
    disk_path: &std::path::Path,
) -> anyhow::Result<()> {
    assert_eq!(result["receipt"]["schema_version"], 1);
    assert_eq!(result["receipt"]["operation"], operation);
    let change = result["receipt"]["changes"]
        .as_array()
        .and_then(|changes| {
            changes
                .iter()
                .find(|change| change["path"] == relative_path)
        })
        .unwrap_or_else(|| panic!("receipt does not contain `{relative_path}`"));
    let bytes = fs::read(disk_path)?;
    assert_eq!(change["sha256"], crate::engine::digest::sha256(&bytes));
    Ok(())
}

async fn concurrent_tool_calls(
    client: std::sync::Arc<Client>,
    name: &'static str,
    arguments: Vec<serde_json::Value>,
) -> Vec<bool> {
    let mut calls = tokio::task::JoinSet::new();
    for arguments in arguments {
        let client = std::sync::Arc::clone(&client);
        calls.spawn(async move {
            let arguments = arguments.as_object().cloned().expect("tool arguments");
            client
                .call_tool(CallToolRequestParams::new(name).with_arguments(arguments))
                .await
                .is_ok()
        });
    }
    let mut outcomes = Vec::new();
    while let Some(outcome) = calls.join_next().await {
        outcomes.push(outcome.expect("concurrent tool task"));
    }
    outcomes
}

/// A connected in-process client and its server task, for a repo at `root`.
type Client = rmcp::service::RunningService<rmcp::RoleClient, ()>;

async fn connect(
    root: std::path::PathBuf,
) -> anyhow::Result<(Client, tokio::task::JoinHandle<anyhow::Result<()>>)> {
    let (server_transport, client_transport) = tokio::io::duplex(8192);
    let server = TrueNorthServer::test_server(root);
    let handle = tokio::spawn(async move {
        server.serve(server_transport).await?.waiting().await?;
        anyhow::Ok(())
    });
    let client = ().serve(client_transport).await?;
    Ok((client, handle))
}

/// Connect a client to a server built with explicit feature flags.
async fn connect_with(
    root: std::path::PathBuf,
    features: crate::engine::features::Features,
) -> anyhow::Result<(Client, tokio::task::JoinHandle<anyhow::Result<()>>)> {
    let (server_transport, client_transport) = tokio::io::duplex(8192);
    let ctx = crate::server::ServerContext::with_features(root, features);
    let server = TrueNorthServer::from_context(ctx);
    let handle = tokio::spawn(async move {
        server.serve(server_transport).await?.waiting().await?;
        anyhow::Ok(())
    });
    let client = ().serve(client_transport).await?;
    Ok((client, handle))
}

#[tokio::test]
async fn retired_guard_is_never_advertised_or_callable_with_stale_rules() -> anyhow::Result<()> {
    for stale_rules in [false, true] {
        let dir = tempdir().expect("temp dir");
        let root = dir.path().to_path_buf();
        seed_repo(&root);
        if stale_rules {
            fs::create_dir_all(root.join(".agent/config"))?;
            fs::write(
                root.join(".agent/config/rules.yml"),
                "features:\n  jev: true\njev:\n  endpoint: https://example.invalid\nprotected_paths:\n  - .agent\n",
            )?;
        }

        let (server_transport, client_transport) = tokio::io::duplex(8192);
        let server = TrueNorthServer::resolve(root)?;
        let handle = tokio::spawn(async move {
            server.serve(server_transport).await?.waiting().await?;
            anyhow::Ok(())
        });
        let client = ().serve(client_transport).await?;
        let tools = client.list_all_tools().await?;
        assert!(
            !tools
                .iter()
                .any(|tool| tool.name == "truenorth_guard_change"),
            "retired tool must not be advertised"
        );
        assert!(
            tools
                .iter()
                .any(|tool| tool.name == "truenorth_record_task")
        );
        assert!(
            client
                .call_tool(CallToolRequestParams::new("truenorth_guard_change"))
                .await
                .is_err(),
            "retired tool uses normal unknown-tool error"
        );
        assert!(
            read_text(&client, "truenorth://state")
                .await?
                .contains("active_epic")
        );
        client.cancel().await?;
        handle.abort();
    }
    Ok(())
}

#[tokio::test]
async fn reads_the_adr_resource_over_the_client() -> anyhow::Result<()> {
    // Requirement 9.2: the read-only ADR resource serves specs/adr/ content.
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();
    fs::create_dir_all(root.join("skills")).expect("skills");
    fs::create_dir_all(root.join(".agent")).expect("agent");
    fs::create_dir_all(root.join("specs/adr")).expect("adr dir");
    fs::write(
        root.join("specs/adr/0001-verb-noun-naming.md"),
        "# ADR 0001: verb-noun naming\n",
    )?;

    let (client, handle) = connect(root).await?;

    let adr = read_text(&client, "truenorth://adr").await?;
    assert!(adr.contains("verb-noun naming"), "serves the ADR content");

    client.cancel().await?;
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn records_and_updates_a_bug_over_the_client() -> anyhow::Result<()> {
    // Requirement 8.1: the bug tool stores one lifecycle-aware reference.
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();
    seed_repo(&root);
    // Seed a release-plan task so the linked_ref resolves.
    fs::write(
        root.join(".agent/tasks/release-plan.json"),
        "{\"tasks\":[{\"group_id\":\"e01\",\"task_name\":\"A task\",\"verify_command\":\"cargo test\"}]}\n",
    )?;

    let (client, handle) = connect(root.clone()).await?;

    call_tool(
        &client,
        "truenorth_record_bug",
        serde_json::json!({
            "id": "BUG-1",
            "external_link": "https://tracker.example/issues/1",
            "status": "open",
            "linked_ref": "e01",
            "tags": ["regression"]
        }),
    )
    .await?;

    let bug_result = call_tool(
        &client,
        "truenorth_record_bug",
        serde_json::json!({
            "id": "BUG-1",
            "external_link": "https://tracker.example/issues/1",
            "status": "resolved",
            "linked_ref": "e01",
            "tags": ["regression", "fixed"]
        }),
    )
    .await?;
    assert_receipt_change(
        &result_json(&bug_result)?,
        "truenorth_record_bug",
        ".agent/tasks/bugs.json",
        &root.join(".agent/tasks/bugs.json"),
    )?;

    let bugs: saneyaml::Value =
        crate::engine::yaml::from_str(&fs::read_to_string(root.join(".agent/tasks/bugs.json"))?)?;
    let entries = bugs
        .get("bugs")
        .and_then(saneyaml::Value::as_sequence)
        .expect("bug references");
    assert_eq!(entries.len(), 1, "the update does not duplicate the issue");
    assert_eq!(
        entries[0].get("status").and_then(saneyaml::Value::as_str),
        Some("resolved")
    );

    client.cancel().await?;
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn scaffolds_a_project_over_the_client() -> anyhow::Result<()> {
    // Requirement 5.3: the scaffold seeds the .agent/ tree and root docs.
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();

    let (client, handle) = connect(root.clone()).await?;

    let scaffold_result = call_tool(
        &client,
        "truenorth_scaffold_project",
        serde_json::json!({ "profile": "kanban" }),
    )
    .await?;
    assert_receipt_change(
        &result_json(&scaffold_result)?,
        "truenorth_scaffold_project",
        ".agent/layout.yml",
        &root.join(".agent/layout.yml"),
    )?;

    assert!(root.join(".agent/layout.yml").is_file());
    assert!(root.join(".agent/profile.yml").is_file());
    assert!(root.join("AGENTS.md").is_file());
    assert!(root.join(".githooks/commit-msg").is_file());
    // Language-agnostic: no code manifests.
    assert!(!root.join("Cargo.toml").exists());
    assert!(!root.join("package.json").exists());

    client.cancel().await?;
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn disabled_ontology_is_absent_over_the_client() -> anyhow::Result<()> {
    // Requirement 3.2, 3.3, 3.4: with the ontology feature disabled, the resource is not
    // listed, a read of its URI errors as unknown, and no ontology file is seeded.
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();

    let (client, handle) = connect_with(
        root.clone(),
        crate::engine::features::Features {
            ontology: false,
            ..Default::default()
        },
    )
    .await?;

    // The ontology resource is not listed; the others still are (Requirement 3.2, 3.6).
    let resources = client.list_all_resources().await?;
    let uris: Vec<&str> = resources.iter().map(|r| r.uri.as_str()).collect();
    assert!(
        !uris.contains(&"truenorth://ontology"),
        "ontology is not listed"
    );
    assert!(uris.contains(&"truenorth://state"), "state is still listed");
    assert!(
        uris.contains(&"truenorth://conventions"),
        "conventions is still listed"
    );

    // A read of the ontology URI errors as an unknown resource (Requirement 3.3).
    let read = client
        .read_resource(ReadResourceRequestParams::new("truenorth://ontology"))
        .await;
    assert!(read.is_err(), "reading a disabled ontology URI errors");

    // No ontology file was seeded (Requirement 3.4).
    assert!(
        !root.join(".agent/ontology.yml").exists(),
        "no ontology file is seeded when the feature is disabled"
    );

    client.cancel().await?;
    handle.abort();
    Ok(())
}

#[tokio::test]
async fn enabled_ontology_is_listed_and_seeds_on_read() -> anyhow::Result<()> {
    // Requirement 3.1, 3.5: the enabled default lists the ontology resource and seeds the
    // backing file on first read.
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();

    let (client, handle) = connect_with(
        root.clone(),
        crate::engine::features::Features {
            ontology: true,
            ..Default::default()
        },
    )
    .await?;

    let resources = client.list_all_resources().await?;
    let uris: Vec<&str> = resources.iter().map(|r| r.uri.as_str()).collect();
    assert!(uris.contains(&"truenorth://ontology"), "ontology is listed");

    // First read seeds the backing file under .agent/ (Requirement 3.5).
    let ontology = read_text(&client, "truenorth://ontology").await?;
    assert!(ontology.contains("entities"), "the seeded ontology parses");
    assert!(
        root.join(".agent/ontology.yml").is_file(),
        "seeded under .agent/"
    );

    client.cancel().await?;
    handle.abort();
    Ok(())
}

#[path = "profile_workflow_tests.rs"]
mod profile_workflow_tests;

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_task_mutations_retain_every_accepted_update() -> anyhow::Result<()> {
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();
    seed_repo(&root);
    let (client, handle) = connect(root.clone()).await?;
    let client = std::sync::Arc::new(client);
    let mut calls = tokio::task::JoinSet::new();

    for index in 0..64 {
        let client = std::sync::Arc::clone(&client);
        calls.spawn(async move {
            let arguments = serde_json::json!({
                "task_name": format!("Concurrent task {index}"),
                "verify_command": "true"
            })
            .as_object()
            .cloned()
            .expect("task arguments");
            client
                .call_tool(
                    CallToolRequestParams::new("truenorth_record_task").with_arguments(arguments),
                )
                .await
        });
    }

    while let Some(outcome) = calls.join_next().await {
        let result = outcome??;
        assert!(
            !result.is_error.unwrap_or(false),
            "concurrent task call failed: {result:?}"
        );
    }

    let text = fs::read_to_string(root.join(".agent/tasks/release-plan.json"))?;
    let plan: saneyaml::Value = crate::engine::yaml::from_str(&text)?;
    let tasks = plan
        .get("tasks")
        .and_then(saneyaml::Value::as_sequence)
        .expect("recorded tasks");
    for index in 0..64 {
        let name = format!("Concurrent task {index}");
        assert_eq!(
            tasks
                .iter()
                .filter(
                    |task| task.get("task_name").and_then(saneyaml::Value::as_str)
                        == Some(name.as_str())
                )
                .count(),
            1,
            "{name} must be retained exactly once"
        );
    }

    let client = match std::sync::Arc::try_unwrap(client) {
        Ok(client) => client,
        Err(_) => panic!("all concurrent client handles must be dropped"),
    };
    client.cancel().await?;
    handle.abort();
    Ok(())
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn concurrent_mutation_matrix_remains_serializable() -> anyhow::Result<()> {
    let dir = tempdir().expect("temp dir");
    let root = dir.path().to_path_buf();
    seed_repo(&root);
    let (client, handle) = connect(root.clone()).await?;
    let client = std::sync::Arc::new(client);

    call_tool(
        &client,
        "truenorth_record_task",
        serde_json::json!({
            "task_name": "Bug anchor",
            "verify_command": "true"
        }),
    )
    .await?;

    let bug_calls = (0..32)
        .map(|index| {
            serde_json::json!({
                "id": format!("concurrent-{index}"),
                "external_link": format!("https://example.test/bugs/{index}"),
                "status": "open",
                "linked_ref": "Bug anchor",
                "tags": []
            })
        })
        .collect();
    assert!(
        concurrent_tool_calls(
            std::sync::Arc::clone(&client),
            "truenorth_record_bug",
            bug_calls,
        )
        .await
        .into_iter()
        .all(|success| success)
    );
    let bugs: saneyaml::Value =
        crate::engine::yaml::from_str(&fs::read_to_string(root.join(".agent/tasks/bugs.json"))?)?;
    assert_eq!(
        bugs.get("bugs")
            .and_then(saneyaml::Value::as_sequence)
            .map(Vec::len),
        Some(32)
    );

    let phase_args = serde_json::json!({
        "from_phase": "discover",
        "to_phase": "design",
        "artifacts_summary": "concurrent transition"
    });
    let phase_outcomes = concurrent_tool_calls(
        std::sync::Arc::clone(&client),
        "truenorth_advance_phase",
        vec![phase_args; 16],
    )
    .await;
    assert_eq!(
        phase_outcomes
            .into_iter()
            .filter(|success| *success)
            .count(),
        1
    );

    // Issue #693: red runs the committed test template, so the fixture commits one and a
    // failing test. The first red call succeeds; every later one is an invalid transition.
    commit_tdd_fixture(&root);
    let tdd_args = serde_json::json!({
        "step": "red",
        "test_file": "tests/feature.sh",
        "group_id": "concurrency",
        "files_to_modify": ["src/lib.rs"]
    });
    let tdd_outcomes = concurrent_tool_calls(
        std::sync::Arc::clone(&client),
        "truenorth_tdd_cycle",
        vec![tdd_args; 16],
    )
    .await;
    assert_eq!(
        tdd_outcomes.into_iter().filter(|success| *success).count(),
        1
    );

    let ontology_args = serde_json::json!({
        "domain": "concurrency",
        "source_paths": ["src"]
    });
    let ontology_outcomes = concurrent_tool_calls(
        std::sync::Arc::clone(&client),
        "truenorth_generate_ontology",
        vec![ontology_args; 16],
    )
    .await;
    assert_eq!(
        ontology_outcomes
            .into_iter()
            .filter(|success| *success)
            .count(),
        1
    );
    let _: crate::engine::spec::Ontology =
        crate::engine::yaml::from_str(&fs::read_to_string(root.join(".agent/ontology.yml"))?)?;

    let graph_outcomes = concurrent_tool_calls(
        std::sync::Arc::clone(&client),
        "build_skill_graph",
        vec![serde_json::json!({}); 16],
    )
    .await;
    assert!(graph_outcomes.into_iter().all(|success| success));
    let graph = fs::read_to_string(root.join(".agent/tasks/skill-graph.jsonl"))?;
    assert!(!graph.is_empty());
    for line in graph.lines() {
        let _: serde_json::Value = serde_json::from_str(line)?;
    }

    let client = match std::sync::Arc::try_unwrap(client) {
        Ok(client) => client,
        Err(_) => panic!("all concurrent client handles must be dropped"),
    };
    client.cancel().await?;
    handle.abort();
    Ok(())
}
