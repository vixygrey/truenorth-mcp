//! TDD tool: `truenorth_tdd_cycle`.
//!
//! The tool enforces the Red-Green-Refactor step order (Requirement 2.7), and every step
//! passes only on a test result the server observed (issue #693):
//!
//! - Red runs the project's `test` template with the agent's selector and passes only on
//!   an observed nonzero exit. It records the selector and the test file's SHA-256.
//! - Green runs the same template with the selector red recorded and passes only on exit 0.
//! - Refactor runs the project's full `verify` command and passes only on exit 0.
//!
//! The commands come from the committed `.agent/config/gates.yml` or an explicit
//! environment override, never from the agent. The agent supplies only a test file and an
//! optional test name, which are validated and shell-quoted. A failing step leaves the
//! recorded step unchanged and returns its gate receipt in the error data.
//!
//! Requirements: 2.1, 2.6, 2.7, 2.8, 2.9, 2.10, 2.11. Design: Part II §2.

use rmcp::handler::server::{tool::RequestId, wrapper::Parameters};
use rmcp::model::{CallToolResult, ContentBlock};
use rmcp::{ErrorData, schemars, tool, tool_router};
use serde::Deserialize;

use crate::config::GateExecutionConfig;
use crate::config::gate_environment::{GATE_ENV_ALLOWLIST_ENV, GateEnvironmentPolicy};
use crate::engine::cockpit::{self, CockpitError, RedTest};
use crate::engine::evidence::{self, EvidenceKind};
use crate::engine::gate_runner::{GateOutcome, GateOutcomeStatus, SystemCommandRunner, run_gate};
use crate::engine::gates_config::{self, GATES_REL_PATH, GateKind, ResolvedCommand};
use crate::engine::tdd::{TddStep, next_step};
use crate::engine::test_integrity::{self, TestFileEvidence};
use crate::engine::test_selector::TestSelector;
use crate::server::TrueNorthServer;
use crate::tools::mutation_error::{mutation_error, write_error};
use crate::tools::receipt::{self, ChangedContent, GateExpectation, GateReceipt, OperationReceipt};
use crate::tools::result;

/// The maximum length of a selected TDD group (Requirement 2.6).
const MAX_GROUP_ID: usize = 200;
/// The maximum number of files to modify (Requirement 2.6).
const MAX_FILES_TO_MODIFY: usize = 100;

/// The `truenorth_tdd_cycle` input contract (design §2, issue #693).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct TddCycleArgs {
    /// The cycle step: `red`, `green`, or `refactor`.
    pub step: String,
    /// The repository-relative test file. Required for red. Green reuses red's selector,
    /// and a supplied value must match it.
    #[serde(default)]
    pub test_file: Option<String>,
    /// The optional test name. The project's `test` template decides whether it is used.
    #[serde(default)]
    pub test_name: Option<String>,
    /// The task-group ID whose TDD state this call owns (1 to 200 characters).
    #[serde(default)]
    pub group_id: Option<String>,
    /// The files to modify this step (1 to 100 non-empty entries).
    pub files_to_modify: Vec<String>,
}

/// What one step will run, and what result it needs.
struct StepPlan {
    command: ResolvedCommand,
    expectation: GateExpectation,
    red_test: Option<RedTest>,
    /// What this step observed about red's test file, for the receipt (issue #694).
    test_file: Option<TestFileEvidence>,
}

#[tool_router(router = tdd_router, vis = "pub")]
impl TrueNorthServer {
    /// Drive one Red, Green, or Refactor step of the TDD cycle.
    #[tool(
        description = "Run one Red, Green, or Refactor step. Red runs the selected test and needs it to fail; green runs it again and needs it to pass; refactor runs the full suite. The project configures the commands; the call supplies only the test selector."
    )]
    pub async fn truenorth_tdd_cycle(
        &self,
        params: Parameters<TddCycleArgs>,
        request_id: RequestId,
    ) -> Result<CallToolResult, ErrorData> {
        let args = params.0;

        // Validate every field before any state read or mutation (Requirement 2.11).
        let requested = TddStep::parse(&args.step).ok_or_else(|| {
            ErrorData::invalid_params(
                format!(
                    "`step` must be red, green, or refactor, but it was `{}`",
                    args.step
                ),
                None,
            )
        })?;
        check_group_id(args.group_id.as_deref())?;
        check_files_to_modify(&args.files_to_modify)?;
        let permit = self.ctx.mutations.begin().await.map_err(mutation_error)?;

        // Enforce ordering. An invalid transition leaves the recorded step unchanged,
        // because no write happens (Requirement 2.8).
        let mutation = cockpit::read_tdd_mutation(&self.ctx.repo_root, args.group_id.as_deref())
            .map_err(cockpit_error)?;
        let step = next_step(mutation.current(), requested)
            .map_err(|error| ErrorData::invalid_request(error.to_string(), None))?;

        let plan = self.plan_step(step, &args, mutation.red_test())?;
        let outcome = self.run_command(&plan.command)?;
        let mut gate = GateReceipt::observed(&outcome, plan.expectation, &plan.command);
        gate.test_file = plan.test_file.clone();
        if !expectation_met(&outcome, plan.expectation) {
            let receipt =
                OperationReceipt::new("truenorth_tdd_cycle", &request_id, Vec::new(), Some(gate))
                    .map_err(receipt_error)?;
            return Err(ErrorData::invalid_request(
                failure_message(step, &outcome),
                Some(serde_json::json!({
                    "receipt": receipt,
                    "remediation_hints": outcome.remediation_hints,
                })),
            ));
        }

        let prepared = cockpit::prepare_tdd_transition(mutation, step, plan.red_test.as_ref())
            .map_err(cockpit_error)?;
        let change = ChangedContent::new(prepared.repository_relative_path(), prepared.contents())
            .map_err(receipt_error)?;
        let receipt =
            OperationReceipt::new("truenorth_tdd_cycle", &request_id, vec![change], Some(gate))
                .map_err(receipt_error)?;
        let mut result = serde_json::json!({ "step": step.as_str(), "step_ok": true });
        if let Some(group_id) = args.group_id {
            result["group_id"] = serde_json::Value::String(group_id);
        }
        if let Some(red_test) = &plan.red_test {
            result["test_file"] = serde_json::Value::String(red_test.selector.file.clone());
        }
        let response = result::success(
            vec![ContentBlock::text(
                receipt::attach(result, receipt).to_string(),
            )],
            self.ctx.token_caps,
        )?;

        prepared
            .commit(&self.ctx.repo_root)
            .map_err(cockpit_error)?;
        if matches!(step, TddStep::Green | TddStep::Refactor) {
            // The commit check accepts an implementation change only after a passing
            // green or refactor step since the last commit (#695).
            evidence::record_current(&self.ctx.repo_root, EvidenceKind::Tdd);
        }
        drop(permit);
        Ok(response)
    }
}

impl TrueNorthServer {
    /// Decide the command and expectation for `step`.
    fn plan_step(
        &self,
        step: TddStep,
        args: &TddCycleArgs,
        recorded: Option<RedTest>,
    ) -> Result<StepPlan, ErrorData> {
        let root = &self.ctx.repo_root;
        match step {
            TddStep::Red => {
                let file = args.test_file.as_deref().ok_or_else(|| {
                    ErrorData::invalid_params(
                        "the red step needs `test_file`, the test that must fail".to_string(),
                        None,
                    )
                })?;
                let selector = TestSelector::validate(root, file, args.test_name.as_deref())
                    .map_err(|message| ErrorData::invalid_params(message, None))?;
                let command = rendered(resolve(root, GateKind::Test)?, &selector)?;
                let file_sha256 = selector
                    .file_sha256(root)
                    .map_err(|message| ErrorData::internal_error(message, None))?;
                let file_bytes = std::fs::metadata(root.join(&selector.file))
                    .map(|metadata| metadata.len())
                    .ok();
                let skip_markers =
                    test_integrity::snapshot(root, &watched_paths(args, &selector), git_command);
                Ok(StepPlan {
                    command,
                    expectation: GateExpectation::Nonzero,
                    red_test: Some(RedTest {
                        selector,
                        file_sha256,
                        file_bytes,
                        skip_markers,
                    }),
                    test_file: None,
                })
            }
            TddStep::Green => {
                let recorded = recorded.ok_or_else(|| {
                    ErrorData::invalid_request(
                        "no red test is recorded for this scope, so green has nothing to run. Run the red step again."
                            .to_string(),
                        None,
                    )
                })?;
                check_matches_recorded(args, &recorded.selector)?;
                let test_file = check_integrity(root, args, &recorded, TddStep::Green)?;
                let command = rendered(resolve(root, GateKind::Test)?, &recorded.selector)?;
                Ok(StepPlan {
                    command,
                    expectation: GateExpectation::Zero,
                    red_test: None,
                    test_file: Some(test_file),
                })
            }
            TddStep::Refactor => {
                // A cycle recorded before #694 has no red test; the suite still must pass.
                let test_file = recorded
                    .map(|recorded| check_integrity(root, args, &recorded, TddStep::Refactor))
                    .transpose()?;
                Ok(StepPlan {
                    command: resolve(root, GateKind::Verify)?,
                    expectation: GateExpectation::Zero,
                    red_test: None,
                    test_file,
                })
            }
        }
    }

    /// Run a resolved command through the same bounded executor as the verify gate.
    fn run_command(&self, command: &ResolvedCommand) -> Result<GateOutcome, ErrorData> {
        let binary = command
            .command
            .split_whitespace()
            .next()
            .map(str::to_string)
            .unwrap_or_default();
        let environment = GateEnvironmentPolicy::from_process().map_err(|error| {
            ErrorData::invalid_request(
                format!(
                    "invalid bounded gate environment configuration: {error}. Remove credential-like names or configure safe names in `{GATE_ENV_ALLOWLIST_ENV}`."
                ),
                None,
            )
        })?;
        let cfg = GateExecutionConfig::new(
            self.ctx.repo_root.clone(),
            vec![binary],
            environment.allowed_names().to_vec(),
        );
        Ok(run_gate(&command.command, &cfg, &SystemCommandRunner))
    }
}

/// Resolve a gate command, naming the gates entry and the override when it is missing.
fn resolve(root: &std::path::Path, kind: GateKind) -> Result<ResolvedCommand, ErrorData> {
    gates_config::resolve(root, kind).map_err(|error| {
        ErrorData::invalid_params(
            format!(
                "the TDD cycle cannot run: {} Add `{}: <command>` to {GATES_REL_PATH} and commit it, or set {}.",
                error.describe(kind),
                kind.entry(),
                kind.env_name()
            ),
            None,
        )
    })
}

/// Render the test template for `selector`, keeping the template's provenance.
fn rendered(
    template: ResolvedCommand,
    selector: &TestSelector,
) -> Result<ResolvedCommand, ErrorData> {
    let command = selector
        .render(&template.command)
        .map_err(|message| ErrorData::invalid_params(message, None))?;
    Ok(ResolvedCommand {
        command,
        ..template
    })
}

/// The `git` command the integrity checks run.
fn git_command() -> std::process::Command {
    std::process::Command::new("git")
}

/// The files whose skip markers a step checks beyond Git's changed files: red's test file
/// and the step's declared `files_to_modify`.
fn watched_paths(args: &TddCycleArgs, selector: &TestSelector) -> Vec<String> {
    let mut paths = vec![selector.file.clone()];
    paths.extend(
        args.files_to_modify
            .iter()
            .map(|path| path.trim().to_string()),
    );
    paths
}

/// Reject a deleted test file or newly added skip markers, then describe the test file.
///
/// The checks run before the step's command, so a tampered test never runs (issue #694).
fn check_integrity(
    root: &std::path::Path,
    args: &TddCycleArgs,
    recorded: &RedTest,
    step: TddStep,
) -> Result<TestFileEvidence, ErrorData> {
    let file = &recorded.selector.file;
    let current = std::fs::read(root.join(file)).ok().map(|bytes| {
        (
            crate::engine::digest::sha256(&bytes),
            u64::try_from(bytes.len()).unwrap_or(u64::MAX),
        )
    });
    let evidence = TestFileEvidence::compare(
        file,
        &recorded.file_sha256,
        recorded.file_bytes,
        current.as_ref().map(|(sha, bytes)| (sha.as_str(), *bytes)),
    );
    if !evidence.exists {
        return Err(ErrorData::invalid_request(
            format!(
                "{} step failed: the test red recorded, `{file}`, no longer exists. Restore it, or run red again with a new test.",
                step.as_str()
            ),
            Some(serde_json::json!({ "test_file": evidence })),
        ));
    }
    let added = test_integrity::added_markers(
        root,
        &recorded.skip_markers,
        &watched_paths(args, &recorded.selector),
        git_command,
    );
    if !added.is_empty() {
        let files: Vec<String> = added
            .iter()
            .map(|added| format!("`{}` ({} to {})", added.path, added.before, added.after))
            .collect();
        return Err(ErrorData::invalid_request(
            format!(
                "{} step failed: skip markers were added since red in {}. Remove them so the tests run.",
                step.as_str(),
                files.join(", ")
            ),
            Some(serde_json::json!({ "added_skip_markers": added, "test_file": evidence })),
        ));
    }
    Ok(evidence)
}

/// Reject a green call that names a different test from the one red recorded.
fn check_matches_recorded(args: &TddCycleArgs, recorded: &TestSelector) -> Result<(), ErrorData> {
    let file_differs = args
        .test_file
        .as_deref()
        .is_some_and(|file| file != recorded.file);
    let name_differs = args.test_name.is_some() && args.test_name != recorded.name;
    if file_differs || name_differs {
        return Err(ErrorData::invalid_params(
            format!(
                "green must run the test red recorded (`{}`). Omit the selector, or send the same one.",
                recorded.file
            ),
            None,
        ));
    }
    Ok(())
}

/// Whether an outcome satisfies the step's required result.
///
/// Red needs an observed nonzero exit. A timeout, signal, or spawn failure cannot satisfy
/// it. Green and refactor need an observed exit 0.
fn expectation_met(outcome: &GateOutcome, expectation: GateExpectation) -> bool {
    match expectation {
        GateExpectation::Nonzero => {
            outcome.status == GateOutcomeStatus::Failure && outcome.exit_code.is_some()
        }
        GateExpectation::Zero => outcome.passed(),
    }
}

/// The error message for a step whose command did not give the required result.
fn failure_message(step: TddStep, outcome: &GateOutcome) -> String {
    let detail = outcome
        .error
        .clone()
        .unwrap_or_else(|| "the gate failed".to_string());
    match (step, outcome.status) {
        (TddStep::Red, GateOutcomeStatus::Pass) => {
            "red step failed: the selected test passed (it exited 0). Write a test that fails before you write the code."
                .to_string()
        }
        (TddStep::Red, _) => format!("red step failed: {detail}"),
        (TddStep::Green, _) => {
            format!("green step failed: the selected test does not pass yet. {detail}")
        }
        (TddStep::Refactor, _) => {
            format!("refactor step failed: the full verify suite does not pass. {detail}")
        }
    }
}

fn receipt_error(error: String) -> ErrorData {
    ErrorData::internal_error(format!("could not build mutation receipt: {error}"), None)
}

/// Check an optional group ID before reading or mutating state.
fn check_group_id(value: Option<&str>) -> Result<(), ErrorData> {
    let Some(value) = value else {
        return Ok(());
    };
    let len = value.chars().count();
    if !(1..=MAX_GROUP_ID).contains(&len) {
        return Err(ErrorData::invalid_params(
            format!("`group_id` must be 1 to {MAX_GROUP_ID} characters"),
            None,
        ));
    }
    Ok(())
}

/// Check the files-to-modify array (Requirement 2.6).
fn check_files_to_modify(files: &[String]) -> Result<(), ErrorData> {
    if files.is_empty() || files.len() > MAX_FILES_TO_MODIFY {
        return Err(ErrorData::invalid_params(
            format!("`files_to_modify` must have 1 to {MAX_FILES_TO_MODIFY} entries"),
            None,
        ));
    }
    if files.iter().any(|f| f.trim().is_empty()) {
        return Err(ErrorData::invalid_params(
            "`files_to_modify` entries must not be empty".to_string(),
            None,
        ));
    }
    Ok(())
}

/// Map a cockpit error to an MCP error.
fn cockpit_error(error: CockpitError) -> ErrorData {
    match error {
        CockpitError::Validation(_) => ErrorData::invalid_params(error.to_string(), None),
        CockpitError::Transition { .. } | CockpitError::InvalidPhase { .. } => {
            ErrorData::invalid_request(error.to_string(), None)
        }
        CockpitError::Write(error) => write_error(error),
        CockpitError::Io { .. } => ErrorData::internal_error(error.to_string(), None),
    }
}

// Tests live in a sibling file to hold this module under the size guidance. The
// `#[path]` include keeps them a child module of `tdd`.
#[cfg(test)]
#[path = "tdd_tests.rs"]
mod tests;
