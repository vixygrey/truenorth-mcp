//! Tests for the verify-gate tool (task 10.2).
//!
//! Included from `gates.rs` via `#[path]`, so `super` is the gates module. The tests
//! drive the command, allowlist, and result helpers. The env-backed command
//! test runs serially and owns its variables.
//!
//! Requirements: 3.1, 3.7, 3.8.

use super::*;
use crate::config::VERIFY_CMD_ENV;
use crate::engine::gate_runner::GateOutcomeStatus;

#[test]
fn legacy_evidence_fields_are_rejected() {
    for request in [
        r#"{"phase":"review","mode":"evidence","test_evidence":"tests passed"}"#,
        r#"{"phase":"review","test_evidence":"tests passed"}"#,
    ] {
        serde_json::from_str::<VerifyGateArgs>(request)
            .expect_err("legacy evidence fields must be rejected");
    }
}

#[test]
fn allowlist_includes_the_command_binary() {
    // The command's own binary is always allowed.
    let allow = allowlist("cargo test --workspace");
    assert!(allow.contains(&"cargo".to_string()));
}

#[test]
fn gate_result_pass_is_success() {
    let outcome = GateOutcome {
        status: GateOutcomeStatus::Pass,
        exit_code: Some(0),
        duration_ms: 12,
        error: None,
        remediation_hints: Vec::new(),
        diagnostic: None,
    };
    let result = gate_result(
        &outcome,
        &test_command(),
        "review",
        &rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(1)),
        crate::engine::features::TokenCaps::default(),
    )
    .expect("pass is a success result");
    assert!(!result.is_error.unwrap_or(false));
    let text = result.content[0].as_text().expect("text result");
    let json: serde_json::Value = serde_json::from_str(&text.text).expect("JSON result");
    assert_eq!(json["receipt"]["gate"]["status"], "pass");
    assert_eq!(json["receipt"]["gate"]["duration_ms"], 12);
    assert_eq!(json["receipt"]["gate"]["exit_code"], 0);
    assert!(json["receipt"].get("command").is_none());
    // Issue #692: the receipt names where the command came from, never the command.
    assert_eq!(json["receipt"]["gate"]["command_source"], "repository");
    assert_eq!(
        json["receipt"]["gate"]["command_sha256"],
        crate::engine::digest::sha256(b"cargo test --locked")
    );
    assert_eq!(json["receipt"]["gate"]["config_commit"], "0123abcd");
    assert!(!text.text.contains("cargo test --locked"));
}

#[test]
fn gate_result_failure_is_error_with_hints() {
    let outcome = GateOutcome {
        status: GateOutcomeStatus::Failure,
        exit_code: Some(1),
        duration_ms: 9,
        error: Some("the gate command exited with code 1".to_string()),
        remediation_hints: vec!["fix the failure".to_string()],
        diagnostic: None,
    };
    let error = gate_result(
        &outcome,
        &test_command(),
        "review",
        &rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(1)),
        crate::engine::features::TokenCaps::default(),
    )
    .expect_err("failure is an MCP error");
    assert!(error.message.contains("exited with code 1"));
    let data = error.data.expect("structured error data");
    assert_eq!(data["receipt"]["gate"]["status"], "failure");
    assert_eq!(data["receipt"]["gate"]["exit_code"], 1);
    assert!(data.to_string().contains("fix the failure"));
}

#[test]
fn gate_result_exposes_bounded_diagnostic_metadata() {
    let outcome = GateOutcome {
        status: GateOutcomeStatus::Failure,
        exit_code: Some(1),
        duration_ms: 9,
        error: Some("the gate command exited with code 1".to_string()),
        remediation_hints: vec!["re-run the configured gate locally".to_string()],
        diagnostic: Some(crate::engine::gate_diagnostics::DiagnosticExcerpt {
            text: "error[E0308]: mismatched types\n".to_string(),
            truncated: true,
            captured_bytes: 4096,
            returned_bytes: 31,
        }),
    };
    let error = gate_result(
        &outcome,
        &test_command(),
        "review",
        &rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(1)),
        crate::engine::features::TokenCaps::default(),
    )
    .expect_err("failure is an MCP error");
    let data = error.data.expect("structured error data");
    assert_eq!(
        data["diagnostic_excerpt"],
        "error[E0308]: mismatched types\n"
    );
    assert_eq!(data["stderr_truncated"], true);
    assert_eq!(data["stderr_bytes_captured"], 4096);
    assert_eq!(data["stderr_bytes_returned"], 31);
}

#[tokio::test]
async fn missing_verify_command_rejects_the_public_gate() {
    if !crate::isolated_process_tests::in_child(
        "tools::gates::tests::missing_verify_command_rejects_the_public_gate",
        &[],
    ) {
        return;
    }

    let repo = tempfile::tempdir().expect("temp repo");
    let server = TrueNorthServer::test_server(repo.path().to_path_buf());
    let error = server
        .truenorth_verify_gate(
            Parameters(VerifyGateArgs {
                phase: "review".to_string(),
            }),
            rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(3)),
        )
        .await
        .expect_err("missing verify command");
    assert!(error.message.contains(VERIFY_CMD_ENV), "{}", error.message);
    assert!(
        error
            .message
            .contains(crate::engine::gates_config::GATES_REL_PATH),
        "{}",
        error.message
    );
}

#[test]
fn gate_result_timeout_uses_fallback_message_and_structured_receipt() {
    let outcome = GateOutcome {
        status: GateOutcomeStatus::Timeout,
        exit_code: None,
        duration_ms: 250,
        error: None,
        remediation_hints: vec!["reduce the command scope".to_string()],
        diagnostic: None,
    };
    let error = gate_result(
        &outcome,
        &test_command(),
        "integrate",
        &rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(2)),
        crate::engine::features::TokenCaps::default(),
    )
    .expect_err("timeout is an MCP error");

    assert_eq!(error.message, "the gate failed");
    let data = error.data.expect("structured timeout data");
    assert_eq!(data["receipt"]["gate"]["status"], "timeout");
    assert_eq!(data["receipt"]["gate"]["duration_ms"], 250);
    assert!(data["receipt"]["gate"]["exit_code"].is_null());
    assert_eq!(data["remediation_hints"][0], "reduce the command scope");
}

#[test]
fn gate_receipt_error_mapping_is_internal() {
    let error = receipt_error("invalid receipt".to_string());
    assert_eq!(error.code.0, -32603);
    assert!(error.message.contains("gate receipt"));
}

/// A resolved repository command for `gate_result` tests.
fn test_command() -> crate::engine::gates_config::ResolvedCommand {
    crate::engine::gates_config::ResolvedCommand {
        command: "cargo test --locked".to_string(),
        source: crate::engine::gates_config::CommandSource::Repository,
        config_commit: Some("0123abcd".to_string()),
    }
}

#[tokio::test]
async fn a_committed_gates_file_runs_the_public_gate_without_an_override() {
    // Issue #692: the committed file is the source of truth; no environment is set.
    if !crate::isolated_process_tests::in_child(
        "tools::gates::tests::a_committed_gates_file_runs_the_public_gate_without_an_override",
        &[
            ("GIT_CONFIG_GLOBAL", std::ffi::OsString::from("/dev/null")),
            ("GIT_CONFIG_NOSYSTEM", std::ffi::OsString::from("1")),
        ],
    ) {
        return;
    }
    let repo = tempfile::tempdir().expect("temp repo");
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .args(["-c", "user.email=t@e.st", "-c", "user.name=T"])
            .args(args)
            .current_dir(repo.path())
            .output()
            .expect("run git");
        assert!(output.status.success(), "git {args:?}");
        String::from_utf8(output.stdout)
            .expect("utf-8")
            .trim()
            .to_string()
    };
    git(&["init", "-q", "-b", "main"]);
    let gates = repo
        .path()
        .join(crate::engine::gates_config::GATES_REL_PATH);
    std::fs::create_dir_all(gates.parent().expect("config dir")).expect("config dir");
    std::fs::write(&gates, "version: 1\nverify: \"true\"\n").expect("gates file");
    git(&["add", "-A"]);
    git(&["commit", "-q", "-m", "chore: gates"]);
    let head = git(&["rev-parse", "HEAD"]);
    let server = TrueNorthServer::test_server(repo.path().to_path_buf());
    let result = server
        .truenorth_verify_gate(
            Parameters(VerifyGateArgs {
                phase: "review".to_string(),
            }),
            rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(4)),
        )
        .await
        .expect("the committed verify command passes");
    let text = &result.content[0].as_text().expect("text result").text;
    let json: serde_json::Value = serde_json::from_str(text).expect("JSON result");
    assert_eq!(json["passed"], true);
    assert_eq!(json["receipt"]["gate"]["command_source"], "repository");
    assert_eq!(json["receipt"]["gate"]["config_commit"], head);
    assert_eq!(
        json["receipt"]["gate"]["command_sha256"],
        crate::engine::digest::sha256(b"true")
    );

    // Issue #695: a pass records verify evidence at HEAD for the commit check.
    let recorded = crate::engine::evidence::read(repo.path());
    assert_eq!(recorded.verify_head.as_deref(), Some(head.as_str()));
    assert_eq!(recorded.tdd_head, None);

    // A failing gate records nothing.
    std::fs::write(&gates, "version: 1\nverify: \"false\"\n").expect("gates file");
    git(&["commit", "-q", "-am", "chore: failing gate"]);
    server
        .truenorth_verify_gate(
            Parameters(VerifyGateArgs {
                phase: "review".to_string(),
            }),
            rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(5)),
        )
        .await
        .expect_err("the committed verify command fails");
    assert_eq!(
        crate::engine::evidence::read(repo.path())
            .verify_head
            .as_deref(),
        Some(head.as_str()),
        "the failing run leaves the earlier record"
    );
}
