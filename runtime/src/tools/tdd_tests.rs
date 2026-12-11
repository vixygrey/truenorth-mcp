//! Tests for the `truenorth_tdd_cycle` tool (issue #693).
//!
//! Included from `tools/tdd.rs` via `#[path]`, so `super` is the tools tdd module. The
//! public-cycle tests run against a real Git fixture whose committed
//! `.agent/config/gates.yml` sets `test: sh {file}` and `verify: sh verify.sh`. Each runs
//! in an isolated child process with a cleared environment, so no `TRUENORTH_*` override
//! from the developer or from a parallel test can change which command runs.
//!
//! Requirements: 2.6, 2.8, 2.9, 2.10. Issue #693.

use super::*;
use crate::engine::gates_config::CommandSource;
use crate::tools::receipt::GateStatus;
use std::ffi::OsString;
use std::path::Path;
use std::{fs, sync::Arc};
use tempfile::{TempDir, tempdir};

/// Build a server rooted at `root`.
fn server_at(root: &Path) -> TrueNorthServer {
    TrueNorthServer {
        ctx: Arc::new(crate::server::ServerContext::with_features(
            root.to_path_buf(),
            crate::engine::features::Features::default(),
        )),
        tool_router: rmcp::handler::server::router::tool::ToolRouter::new(),
    }
}

/// Run the calling test body in an isolated child with only hermetic Git settings.
fn isolated(name: &str) -> bool {
    crate::isolated_process_tests::in_child(
        name,
        &[
            ("GIT_CONFIG_GLOBAL", OsString::from("/dev/null")),
            ("GIT_CONFIG_NOSYSTEM", OsString::from("1")),
        ],
    )
}

/// The test script red runs. It passes only once `impl.txt` says `done`.
const TEST_SCRIPT: &str = "test \"$(cat impl.txt 2>/dev/null)\" = done\n";

/// The test file every fixture uses.
const TEST_FILE: &str = "tests/feature.sh";

/// A Git repository with committed gates for `sh {file}` and `sh verify.sh`.
struct Fixture {
    dir: TempDir,
}

impl Fixture {
    fn new() -> Self {
        Self::with_gates("version: 1\nverify: sh verify.sh\ntest: sh {file}\n")
    }

    fn with_gates(gates: &str) -> Self {
        let fixture = Self {
            dir: tempdir().expect("temp repo"),
        };
        fixture.write(".agent/config/gates.yml", gates);
        fixture.write(TEST_FILE, TEST_SCRIPT);
        fixture.write("verify.sh", "exit 0\n");
        fixture.git(&["init", "-q", "-b", "main"]);
        fixture.git(&["add", "-A"]);
        fixture.git(&["commit", "-q", "-m", "chore: fixture"]);
        fixture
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
        let output = std::process::Command::new("git")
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

    fn server(&self) -> TrueNorthServer {
        server_at(self.root())
    }

    fn state(&self) -> Option<serde_json::Value> {
        let text = fs::read_to_string(self.root().join(".agent/tasks/state.json")).ok()?;
        Some(serde_json::from_str(&text).expect("state JSON"))
    }

    fn state_bytes(&self) -> Option<Vec<u8>> {
        fs::read(self.root().join(".agent/tasks/state.json")).ok()
    }
}

fn args(step: &str, test_file: Option<&str>) -> TddCycleArgs {
    TddCycleArgs {
        step: step.to_string(),
        test_file: test_file.map(str::to_string),
        test_name: None,
        group_id: None,
        files_to_modify: vec!["src/lib.rs".to_string()],
    }
}

fn request() -> RequestId {
    rmcp::handler::server::tool::RequestId(rmcp::model::NumberOrString::Number(7))
}

async fn call(
    server: &TrueNorthServer,
    args: TddCycleArgs,
) -> Result<serde_json::Value, ErrorData> {
    let result = server
        .truenorth_tdd_cycle(Parameters(args), request())
        .await?;
    let text = &result.content[0].as_text().expect("text content").text;
    Ok(serde_json::from_str(text).expect("JSON response"))
}

#[test]
fn group_id_lengths_are_checked() {
    assert!(check_group_id(None).is_ok());
    assert!(check_group_id(Some("552")).is_ok());
    assert!(check_group_id(Some("")).is_err());
    let long_group = "x".repeat(MAX_GROUP_ID + 1);
    assert!(check_group_id(Some(&long_group)).is_err());
}

#[test]
fn files_to_modify_is_checked() {
    assert!(check_files_to_modify(&["src/lib.rs".to_string()]).is_ok());
    assert!(check_files_to_modify(&[]).is_err());
    assert!(check_files_to_modify(&["ok.rs".to_string(), "  ".to_string()]).is_err());
    let many: Vec<String> = (0..MAX_FILES_TO_MODIFY + 1)
        .map(|i| format!("f{i}.rs"))
        .collect();
    assert!(check_files_to_modify(&many).is_err());
}

#[test]
fn the_legacy_failing_test_cmd_field_is_rejected() {
    // Issue #693: an agent can no longer choose the red command.
    let legacy = serde_json::json!({
        "step": "red",
        "failing_test_cmd": "false",
        "files_to_modify": ["src/lib.rs"],
    });
    let error = serde_json::from_value::<TddCycleArgs>(legacy).expect_err("unknown field");
    assert!(error.to_string().contains("failing_test_cmd"), "{error}");
}

#[test]
fn expectations_need_an_observed_exit() {
    let outcome = |status, exit_code| GateOutcome {
        status,
        exit_code,
        duration_ms: 1,
        error: None,
        remediation_hints: Vec::new(),
        diagnostic: None,
    };
    let failed = outcome(GateOutcomeStatus::Failure, Some(1));
    let passed = outcome(GateOutcomeStatus::Pass, Some(0));
    let timed_out = outcome(GateOutcomeStatus::Timeout, None);
    let killed = outcome(GateOutcomeStatus::Failure, None);
    assert!(expectation_met(&failed, GateExpectation::Nonzero));
    assert!(!expectation_met(&passed, GateExpectation::Nonzero));
    assert!(!expectation_met(&timed_out, GateExpectation::Nonzero));
    assert!(!expectation_met(&killed, GateExpectation::Nonzero));
    assert!(expectation_met(&passed, GateExpectation::Zero));
    assert!(!expectation_met(&failed, GateExpectation::Zero));
    assert!(!expectation_met(&timed_out, GateExpectation::Zero));
}

#[tokio::test]
async fn red_runs_the_configured_test_and_records_the_selector() {
    if !isolated("tools::tdd::tests::red_runs_the_configured_test_and_records_the_selector") {
        return;
    }
    let fixture = Fixture::new();
    let head = fixture.git(&["rev-parse", "HEAD"]);
    let response = call(&fixture.server(), args("red", Some(TEST_FILE)))
        .await
        .expect("a failing test establishes red");
    assert_eq!(response["step"], "red");
    assert_eq!(response["test_file"], TEST_FILE);
    let gate = &response["receipt"]["gate"];
    assert_eq!(gate["status"], "failure");
    assert_eq!(gate["expectation"], "nonzero");
    assert_eq!(gate["command_source"], "repository");
    assert_eq!(gate["config_commit"], head);
    assert_eq!(
        gate["command_sha256"],
        crate::engine::digest::sha256(format!("sh '{TEST_FILE}'").as_bytes())
    );
    let state = fixture.state().expect("state written");
    assert_eq!(state["tdd"]["step"], "red");
    assert_eq!(state["tdd"]["red_test"]["selector"]["file"], TEST_FILE);
    assert_eq!(
        state["tdd"]["red_test"]["file_sha256"],
        crate::engine::digest::sha256(TEST_SCRIPT.as_bytes())
    );
}

#[tokio::test]
async fn red_rejects_a_test_that_already_passes() {
    if !isolated("tools::tdd::tests::red_rejects_a_test_that_already_passes") {
        return;
    }
    let fixture = Fixture::new();
    fixture.write("impl.txt", "done\n");
    let error = call(&fixture.server(), args("red", Some(TEST_FILE)))
        .await
        .expect_err("a passing test cannot be red");
    assert!(error.message.contains("passed"), "{}", error.message);
    let data = error.data.expect("error data");
    assert_eq!(data["receipt"]["gate"]["status"], "pass");
    assert!(fixture.state().is_none(), "no state is recorded");
}

#[tokio::test]
async fn red_cannot_run_anything_but_the_configured_template() {
    // Issue #693: a selector that tries to run its own command runs as a literal argument.
    if !isolated("tools::tdd::tests::red_cannot_run_anything_but_the_configured_template") {
        return;
    }
    let fixture = Fixture::with_gates("version: 1\nverify: sh verify.sh\ntest: sh {file} {name}\n");
    let mut red = args("red", Some(TEST_FILE));
    red.test_name = Some("x; touch pwned".to_string());
    call(&fixture.server(), red).await.expect("red");
    assert!(!fixture.root().join("pwned").exists());
}

#[tokio::test]
async fn green_runs_the_recorded_test_and_needs_it_to_pass() {
    if !isolated("tools::tdd::tests::green_runs_the_recorded_test_and_needs_it_to_pass") {
        return;
    }
    let fixture = Fixture::new();
    let server = fixture.server();
    call(&server, args("red", Some(TEST_FILE)))
        .await
        .expect("red");
    let red_state = fixture.state_bytes();

    let error = call(&server, args("green", None))
        .await
        .expect_err("green fails while the test still fails");
    assert!(error.message.contains("does not pass"), "{}", error.message);
    assert_eq!(fixture.state_bytes(), red_state, "state stays red");

    fixture.write("tests/other.sh", "exit 0\n");
    let error = call(&server, args("green", Some("tests/other.sh")))
        .await
        .expect_err("green must run red's test");
    assert!(error.message.contains(TEST_FILE), "{}", error.message);
    assert_eq!(fixture.state_bytes(), red_state);

    fixture.write("impl.txt", "done\n");
    let response = call(&server, args("green", None)).await.expect("green");
    assert_eq!(response["receipt"]["gate"]["status"], "pass");
    assert_eq!(response["receipt"]["gate"]["expectation"], "zero");
    let state = fixture.state().expect("state");
    assert_eq!(state["tdd"]["step"], "green");
    assert_eq!(
        state["tdd"]["red_test"]["selector"]["file"], TEST_FILE,
        "green keeps red's record"
    );
}

#[tokio::test]
async fn refactor_runs_the_full_verify_suite() {
    if !isolated("tools::tdd::tests::refactor_runs_the_full_verify_suite") {
        return;
    }
    let fixture = Fixture::new();
    let server = fixture.server();
    call(&server, args("red", Some(TEST_FILE)))
        .await
        .expect("red");
    fixture.write("impl.txt", "done\n");
    call(&server, args("green", None)).await.expect("green");

    fixture.write("verify.sh", "exit 3\n");
    let green_state = fixture.state_bytes();
    let error = call(&server, args("refactor", None))
        .await
        .expect_err("refactor fails when the suite fails");
    assert!(error.message.contains("verify suite"), "{}", error.message);
    assert_eq!(fixture.state_bytes(), green_state, "state stays green");

    fixture.write("verify.sh", "exit 0\n");
    let response = call(&server, args("refactor", None))
        .await
        .expect("refactor");
    assert_eq!(response["receipt"]["gate"]["status"], "pass");
    assert_eq!(
        response["receipt"]["gate"]["command_sha256"],
        crate::engine::digest::sha256(b"sh verify.sh")
    );
    assert_eq!(fixture.state().expect("state")["tdd"]["step"], "refactor");

    call(&server, args("red", Some(TEST_FILE)))
        .await
        .expect_err("the next red needs a failing test again");
}

#[tokio::test]
async fn green_without_a_recorded_red_test_asks_for_red_again() {
    // A state written before #693 has a step but no recorded test.
    if !isolated("tools::tdd::tests::green_without_a_recorded_red_test_asks_for_red_again") {
        return;
    }
    let fixture = Fixture::new();
    fixture.write(".agent/tasks/state.json", r#"{"tdd": {"step": "red"}}"#);
    let before = fixture.state_bytes();
    let error = call(&fixture.server(), args("green", None))
        .await
        .expect_err("no recorded test");
    assert!(
        error.message.contains("red step again"),
        "{}",
        error.message
    );
    assert_eq!(fixture.state_bytes(), before);
}

#[tokio::test]
async fn a_missing_test_template_names_the_setting() {
    if !isolated("tools::tdd::tests::a_missing_test_template_names_the_setting") {
        return;
    }
    let fixture = Fixture::with_gates("version: 1\nverify: sh verify.sh\n");
    let error = call(&fixture.server(), args("red", Some(TEST_FILE)))
        .await
        .expect_err("no test template");
    assert!(error.message.contains("`test`"), "{}", error.message);
    assert!(
        error.message.contains("TRUENORTH_TEST_CMD"),
        "{}",
        error.message
    );
    assert!(fixture.state().is_none());
}

#[tokio::test]
async fn invalid_requests_create_no_state() {
    if !isolated("tools::tdd::tests::invalid_requests_create_no_state") {
        return;
    }
    let mut empty_files = args("red", Some(TEST_FILE));
    empty_files.files_to_modify = vec![" ".to_string()];
    let mut empty_group = args("red", Some(TEST_FILE));
    empty_group.group_id = Some(String::new());
    let cases = [
        (args("blue", Some(TEST_FILE)), -32602),
        (empty_files, -32602),
        (empty_group, -32602),
        (args("red", None), -32602),
        (args("red", Some("tests/missing.sh")), -32602),
        (args("red", Some("../outside.sh")), -32602),
    ];
    for (case, code) in cases {
        let fixture = Fixture::new();
        let error = call(&fixture.server(), case)
            .await
            .expect_err("invalid request");
        assert_eq!(error.code.0, code, "{}", error.message);
        assert!(fixture.state().is_none());
    }
}

#[tokio::test]
async fn scoped_cycles_are_independent_and_reject_skipped_steps() {
    if !isolated("tools::tdd::tests::scoped_cycles_are_independent_and_reject_skipped_steps") {
        return;
    }
    let fixture = Fixture::new();
    fixture.write(".agent/tasks/state.json", r#"{"tdd": {"step": "green"}}"#);
    let server = fixture.server();
    let scoped = |step: &str, group: &str, file: Option<&str>| TddCycleArgs {
        group_id: Some(group.to_string()),
        ..args(step, file)
    };

    let response = call(&server, scoped("red", "552", Some(TEST_FILE)))
        .await
        .expect("a new group starts at red");
    assert_eq!(response["group_id"], "552");
    call(&server, scoped("red", "515", Some(TEST_FILE)))
        .await
        .expect("a different group starts independently");

    let before = fixture.state_bytes();
    let error = call(&server, scoped("refactor", "515", None))
        .await
        .expect_err("red cannot skip green");
    assert!(error.message.contains("transition"), "{}", error.message);
    assert_eq!(fixture.state_bytes(), before);

    fixture.write("impl.txt", "done\n");
    call(&server, scoped("green", "552", None))
        .await
        .expect("the selected group advances to green");
    let state = fixture.state().expect("state");
    assert_eq!(
        state["tdd"]["step"], "green",
        "the legacy scope is untouched"
    );
    assert_eq!(state["tdd"]["scopes"]["552"]["step"], "green");
    assert_eq!(state["tdd"]["scopes"]["515"]["step"], "red");
    assert_eq!(
        state["tdd"]["scopes"]["515"]["red_test"]["selector"]["file"],
        TEST_FILE
    );
}

#[test]
fn ordering_persists_and_invalid_transition_leaves_state_unchanged() {
    // Requirement 2.8: an invalid transition does not change the recorded step.
    use crate::engine::cockpit::{read_tdd_step, write_tdd_step};
    use crate::engine::tdd::{TddStep, next_step};

    let dir = tempdir().expect("temp dir");
    let root = dir.path();
    let step = next_step(read_tdd_step(root).unwrap(), TddStep::Red).unwrap();
    write_tdd_step(root, step).unwrap();
    assert_eq!(read_tdd_step(root).unwrap(), Some(TddStep::Red));
    let current = read_tdd_step(root).unwrap();
    assert!(next_step(current, TddStep::Refactor).is_err());
    assert_eq!(read_tdd_step(root).unwrap(), Some(TddStep::Red));
    let step = next_step(current, TddStep::Green).unwrap();
    write_tdd_step(root, step).unwrap();
    assert_eq!(read_tdd_step(root).unwrap(), Some(TddStep::Green));
}

#[test]
fn write_tdd_step_preserves_other_state_fields() {
    // Requirement 9.3: recording the step preserves other state fields.
    use crate::engine::cockpit::{state_path, write_tdd_step};
    use crate::engine::tdd::TddStep;

    let dir = tempdir().expect("temp dir");
    let root = dir.path();
    let state = state_path(root);
    fs::create_dir_all(state.parent().expect("state parent")).expect("tasks dir");
    fs::write(
        &state,
        r#"{"active_epic": "e01", "bigpowers_version": "2.88.2"}"#,
    )
    .expect("seed state");
    write_tdd_step(root, TddStep::Red).expect("write step");
    let value: serde_json::Value =
        serde_json::from_str(&fs::read_to_string(state_path(root)).expect("read")).expect("parse");
    assert_eq!(value["active_epic"], "e01");
    assert_eq!(value["bigpowers_version"], "2.88.2");
    assert_eq!(value["tdd"]["step"], "red");
}

#[test]
fn gate_receipt_maps_pass_failure_and_both_expectations() {
    let command = ResolvedCommand {
        command: "sh 'tests/feature.sh'".to_string(),
        source: CommandSource::Repository,
        config_commit: Some("0123abcd".to_string()),
    };
    let pass = GateOutcome {
        status: GateOutcomeStatus::Pass,
        exit_code: Some(0),
        duration_ms: 1,
        error: None,
        remediation_hints: Vec::new(),
        diagnostic: None,
    };
    let receipt = GateReceipt::observed(&pass, GateExpectation::Zero, &command);
    assert_eq!(receipt.status, GateStatus::Pass);
    assert_eq!(receipt.expectation, GateExpectation::Zero);
    assert_eq!(receipt.command_source, CommandSource::Repository);

    let failure = GateOutcome {
        status: GateOutcomeStatus::Failure,
        exit_code: Some(2),
        ..pass
    };
    let receipt = GateReceipt::observed(&failure, GateExpectation::Nonzero, &command);
    assert_eq!(receipt.status, GateStatus::Failure);
    assert_eq!(receipt.expectation, GateExpectation::Nonzero);
}

#[test]
fn cockpit_error_maps_transition_write_and_io_categories() {
    let transition = cockpit_error(CockpitError::Transition {
        current: "red",
        from: "red",
        to: "refactor",
        expected: "green",
    });
    assert_eq!(transition.code.0, -32600);

    let io = cockpit_error(CockpitError::Io {
        file: "state.yml".to_string(),
        source: std::io::Error::other("read failed"),
    });
    assert_eq!(io.code.0, -32603);
    let write = cockpit_error(CockpitError::Write(
        crate::engine::agent_ws::WriteGuardError::OutsideAgent {
            target: "state.yml".to_string(),
        },
    ));
    assert_eq!(write.code.0, -32603);
}

/// Reach green's precondition: red recorded, implementation written.
async fn red_then_implement(fixture: &Fixture, server: &TrueNorthServer) {
    call(server, args("red", Some(TEST_FILE)))
        .await
        .expect("red");
    fixture.write("impl.txt", "done\n");
}

#[tokio::test]
async fn green_fails_when_the_test_file_was_deleted() {
    // Issue #694: deleting the test cannot make green pass.
    if !isolated("tools::tdd::tests::green_fails_when_the_test_file_was_deleted") {
        return;
    }
    let fixture = Fixture::new();
    let server = fixture.server();
    red_then_implement(&fixture, &server).await;
    fs::remove_file(fixture.root().join(TEST_FILE)).expect("delete the test");
    let before = fixture.state_bytes();
    let error = call(&server, args("green", None))
        .await
        .expect_err("a deleted test cannot pass green");
    assert!(
        error.message.contains("no longer exists"),
        "{}",
        error.message
    );
    assert_eq!(error.data.expect("data")["test_file"]["exists"], false);
    assert_eq!(fixture.state_bytes(), before, "state stays red");
}

#[tokio::test]
async fn green_fails_when_a_skip_marker_was_added_since_red() {
    if !isolated("tools::tdd::tests::green_fails_when_a_skip_marker_was_added_since_red") {
        return;
    }
    let fixture = Fixture::new();
    let server = fixture.server();
    red_then_implement(&fixture, &server).await;
    fixture.write("src/lib.rs", "#[test]\n#[ignore]\nfn covered() {}\n");
    let before = fixture.state_bytes();
    let error = call(&server, args("green", None))
        .await
        .expect_err("an added skip marker blocks green");
    assert!(
        error.message.contains("`src/lib.rs` (0 to 1)"),
        "{}",
        error.message
    );
    let data = error.data.expect("data");
    assert_eq!(data["added_skip_markers"][0]["path"], "src/lib.rs");
    assert_eq!(fixture.state_bytes(), before, "state stays red");
}

#[tokio::test]
async fn a_skip_marker_present_at_red_is_not_reported() {
    if !isolated("tools::tdd::tests::a_skip_marker_present_at_red_is_not_reported") {
        return;
    }
    let fixture = Fixture::new();
    fixture.write("src/lib.rs", "#[test]\n#[ignore]\nfn slow() {}\n");
    let server = fixture.server();
    red_then_implement(&fixture, &server).await;
    call(&server, args("green", None))
        .await
        .expect("a marker that existed at red does not block green");
}

#[tokio::test]
async fn green_reports_a_test_file_that_changed_or_shrank() {
    // Shrinking a test can be legitimate, so it is flagged for a reviewer, not blocked.
    if !isolated("tools::tdd::tests::green_reports_a_test_file_that_changed_or_shrank") {
        return;
    }
    let fixture = Fixture::new();
    let server = fixture.server();
    call(&server, args("red", Some(TEST_FILE)))
        .await
        .expect("red");
    fixture.write(TEST_FILE, "exit 0\n");
    let response = call(&server, args("green", None)).await.expect("green");
    let evidence = &response["receipt"]["gate"]["test_file"];
    assert_eq!(evidence["path"], TEST_FILE);
    assert_eq!(evidence["changed"], true);
    assert_eq!(evidence["shrank"], true);
    assert_eq!(evidence["red_bytes"], TEST_SCRIPT.len());
    assert_eq!(evidence["current_bytes"], "exit 0\n".len());
}

#[tokio::test]
async fn an_unchanged_test_file_is_reported_as_unchanged() {
    if !isolated("tools::tdd::tests::an_unchanged_test_file_is_reported_as_unchanged") {
        return;
    }
    let fixture = Fixture::new();
    let server = fixture.server();
    red_then_implement(&fixture, &server).await;
    let response = call(&server, args("green", None)).await.expect("green");
    let evidence = &response["receipt"]["gate"]["test_file"];
    assert_eq!(evidence["changed"], false);
    assert_eq!(evidence["shrank"], false);
    assert!(
        response["receipt"]["gate"].get("test_file").is_some(),
        "green always reports the test file"
    );
}

#[tokio::test]
async fn refactor_fails_when_a_skip_marker_was_added() {
    if !isolated("tools::tdd::tests::refactor_fails_when_a_skip_marker_was_added") {
        return;
    }
    let fixture = Fixture::new();
    let server = fixture.server();
    red_then_implement(&fixture, &server).await;
    call(&server, args("green", None)).await.expect("green");
    fixture.write("tests/more.test.js", "it.skip('later', () => {});\n");
    let before = fixture.state_bytes();
    let error = call(&server, args("refactor", None))
        .await
        .expect_err("an added skip marker blocks refactor");
    assert!(
        error.message.contains("tests/more.test.js"),
        "{}",
        error.message
    );
    assert_eq!(fixture.state_bytes(), before, "state stays green");
}

#[tokio::test]
async fn green_and_refactor_record_commit_evidence_but_red_does_not() {
    // Issue #695: the commit check accepts implementation changes after a passing step.
    if !isolated("tools::tdd::tests::green_and_refactor_record_commit_evidence_but_red_does_not") {
        return;
    }
    let fixture = Fixture::new();
    let head = fixture.git(&["rev-parse", "HEAD"]);
    let server = fixture.server();
    red_then_implement(&fixture, &server).await;
    assert_eq!(
        crate::engine::evidence::read(fixture.root()),
        crate::engine::evidence::Evidence::default(),
        "red records nothing"
    );

    call(&server, args("green", None)).await.expect("green");
    let recorded = crate::engine::evidence::read(fixture.root());
    assert_eq!(recorded.tdd_head.as_deref(), Some(head.as_str()));
    assert_eq!(
        recorded.verify_head, None,
        "a TDD step is not a verify pass"
    );

    fs::remove_file(fixture.root().join(".agent/runtime/evidence.json")).expect("clear");
    call(&server, args("refactor", None))
        .await
        .expect("refactor");
    assert_eq!(
        crate::engine::evidence::read(fixture.root())
            .tdd_head
            .as_deref(),
        Some(head.as_str())
    );
}
