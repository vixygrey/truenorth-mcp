//! Cockpit read and write orchestration for the lifecycle tools.
//!
//! These helpers read a cockpit file, apply a mutation, validate the result, and write it
//! back atomically. A write goes to a temp file in the same directory and then renames
//! over the target, so a failure leaves the target in its pre-invocation state
//! (Requirement 2.12). A mutation preserves every other field (Requirement 9.3), since
//! the models are map-backed.
//!
//! Requirements: 2.3, 2.5, 2.12, 9.3. Design: Part II §2, §8.

use std::path::{Path, PathBuf};

use serde_json::{Map, Value};
use thiserror::Error;

use crate::engine::agent_ws::{ObservedFile, WritePrecondition, write_under_agent_if_unchanged};
use crate::engine::spec::{Phase, ReleasePlanFile, StateFile};
use crate::engine::tdd::TddStep;
use crate::engine::validate::{
    ValidationError, map_legacy_phase, validate_release_plan, validate_release_plan_for_write,
    validate_state, validate_state_for_write,
};

/// An error advancing a phase or recording a task.
#[derive(Debug, Error)]
pub enum CockpitError {
    /// The existing file failed validation on read (Requirement 9.2).
    #[error(transparent)]
    Validation(#[from] ValidationError),

    /// The requested transition disagrees with the recorded lifecycle state.
    #[error(
        "cannot advance lifecycle from `{from}` to `{to}`: state records `{current}` and \
         the next phase must be `{expected}`. The state file was left unchanged."
    )]
    Transition {
        /// The recorded current phase.
        current: &'static str,
        /// The phase claimed by the caller.
        from: &'static str,
        /// The requested target phase.
        to: &'static str,
        /// The only valid successor of the recorded phase.
        expected: &'static str,
    },

    /// The recorded phase has no supported lifecycle representation.
    #[error(
        "cannot advance lifecycle: `phase` must be a string or null, but was `{actual}`. \
         The state file was left unchanged."
    )]
    InvalidPhase {
        /// The unsupported JSON value.
        actual: String,
    },

    /// A write through the single guard failed. The target is unchanged (ADR-6, #187).
    #[error(transparent)]
    Write(#[from] crate::engine::agent_ws::WriteGuardError),

    /// The file could not be read. The target is unchanged (Requirement 2.12).
    #[error("could not access {file}: {source}. The file was left unchanged.")]
    Io {
        /// The cockpit file path.
        file: String,
        /// The underlying I/O error.
        source: std::io::Error,
    },
}

/// The path to the relocated state file under a repository root (Requirement 2.1).
pub fn state_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".agent").join(STATE_REL)
}

/// The path to the relocated release-plan file under a repository root (Requirement 2.2).
pub fn release_plan_path(repo_root: &Path) -> PathBuf {
    repo_root.join(".agent").join(RELEASE_PLAN_REL)
}

/// The state file path relative to `.agent/`, for the write guard.
const STATE_REL: &str = "tasks/state.json";
const STATE_REPO_REL: &str = ".agent/tasks/state.json";

/// The release-plan file path relative to `.agent/`, for the write guard.
const RELEASE_PLAN_REL: &str = "tasks/release-plan.json";
const RELEASE_PLAN_REPO_REL: &str = ".agent/tasks/release-plan.json";

/// A validated cockpit mutation whose exact bytes are ready for a guarded commit.
pub struct PreparedCockpitWrite {
    guard_relative_path: &'static str,
    repository_relative_path: &'static str,
    contents: String,
    precondition: WritePrecondition,
}

impl PreparedCockpitWrite {
    pub fn repository_relative_path(&self) -> &'static str {
        self.repository_relative_path
    }

    pub fn contents(&self) -> &[u8] {
        self.contents.as_bytes()
    }

    pub fn commit(self, repo_root: &Path) -> Result<(), CockpitError> {
        write_under_agent_if_unchanged(
            repo_root,
            Path::new(self.guard_relative_path),
            &self.contents,
            &self.precondition,
        )?;
        Ok(())
    }
}

/// Advance the lifecycle phase in `state.json` and record the git context
/// (Requirement 2.3).
///
/// The requested source must match the recorded phase, and the target must be its immediate
/// successor. An absent or null recorded phase bootstraps as Discover for legacy compatibility.
/// The write records the target phase, the artifacts summary, and the git-scoped context while
/// preserving every other field. On any failure the file is left unchanged.
///
/// # Errors
///
/// Returns [`CockpitError`] on a read, transition, validation, or write failure.
pub fn advance_phase(
    repo_root: &Path,
    from_phase: Phase,
    to_phase: Phase,
    artifacts_summary: &str,
    git_context: &str,
) -> Result<(), CockpitError> {
    prepare_advance_phase(
        repo_root,
        from_phase,
        to_phase,
        artifacts_summary,
        git_context,
    )?
    .commit(repo_root)
}

/// Prepare a validated lifecycle phase write without changing disk.
pub fn prepare_advance_phase(
    repo_root: &Path,
    from_phase: Phase,
    to_phase: Phase,
    artifacts_summary: &str,
    git_context: &str,
) -> Result<PreparedCockpitWrite, CockpitError> {
    let mut versioned = read_state_versioned(repo_root)?;
    let current = current_phase(&versioned.value)?;
    let expected = current.successor();
    if current != from_phase || expected != to_phase {
        return Err(CockpitError::Transition {
            current: current.as_str(),
            from: from_phase.as_str(),
            to: to_phase.as_str(),
            expected: expected.as_str(),
        });
    }

    apply_phase(
        &mut versioned.value,
        to_phase,
        artifacts_summary,
        git_context,
    );
    let contents = validate_state_for_write(&versioned.value)?;
    Ok(PreparedCockpitWrite {
        guard_relative_path: STATE_REL,
        repository_relative_path: STATE_REPO_REL,
        contents,
        precondition: versioned.precondition,
    })
}

/// Append a task to the release plan with its neutral grouping key (Requirement 2.5, 4.9).
///
/// The task is appended to a `tasks` sequence under the release plan, carrying the
/// optional `group_id` and `group_kind` in place of the legacy `epic_id`, and preserving
/// every other field. On any failure the file is left unchanged.
///
/// # Errors
///
/// Returns [`CockpitError`] on a read, validation, or write failure.
pub fn record_task(
    repo_root: &Path,
    group_id: Option<&str>,
    group_kind: Option<&str>,
    task_name: &str,
    verify_command: &str,
) -> Result<(), CockpitError> {
    prepare_record_task(repo_root, group_id, group_kind, task_name, verify_command)?
        .commit(repo_root)
}

/// Prepare a validated release-plan write without changing disk.
pub fn prepare_record_task(
    repo_root: &Path,
    group_id: Option<&str>,
    group_kind: Option<&str>,
    task_name: &str,
    verify_command: &str,
) -> Result<PreparedCockpitWrite, CockpitError> {
    let mut versioned = read_release_plan_versioned(repo_root)?;
    apply_task(
        &mut versioned.value,
        group_id,
        group_kind,
        task_name,
        verify_command,
    );
    let contents = validate_release_plan_for_write(&versioned.value)?;
    Ok(PreparedCockpitWrite {
        guard_relative_path: RELEASE_PLAN_REL,
        repository_relative_path: RELEASE_PLAN_REPO_REL,
        contents,
        precondition: versioned.precondition,
    })
}

/// Read the unscoped TDD step from `state.json`, or `None` when unset.
///
/// # Errors
///
/// Returns [`CockpitError`] when the file exists but fails validation.
pub fn read_tdd_step(repo_root: &Path) -> Result<Option<TddStep>, CockpitError> {
    Ok(read_tdd_mutation(repo_root, None)?.current())
}

/// Read the recorded step of every TDD scope: the unscoped cycle and each group's cycle.
///
/// The edit check (issue #695) allows an implementation edit while any cycle is at red or
/// green. A scope with no step, or an unknown step, is omitted.
///
/// # Errors
///
/// Returns [`CockpitError`] when the file exists but fails validation.
pub fn read_tdd_steps(repo_root: &Path) -> Result<Vec<TddStep>, CockpitError> {
    let state = read_state(repo_root)?;
    let Some(tdd) = state.get("tdd") else {
        return Ok(Vec::new());
    };
    let step = |scope: &Value| {
        scope
            .get("step")
            .and_then(Value::as_str)
            .and_then(TddStep::parse)
    };
    let scoped = tdd
        .get("scopes")
        .and_then(Value::as_object)
        .into_iter()
        .flat_map(|scopes| scopes.values());
    Ok(std::iter::once(tdd)
        .chain(scoped)
        .filter_map(step)
        .collect())
}

/// A TDD state read retained until the requested transition commits.
pub struct TddMutation {
    state: StateFile,
    group_id: Option<String>,
    precondition: WritePrecondition,
}

/// The test that the red step recorded for a TDD scope (issue #693).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedTest {
    /// The selector red ran.
    pub selector: crate::engine::test_selector::TestSelector,
    /// The SHA-256 of the test file when red observed it failing.
    pub file_sha256: String,
    /// The test file's size at red, when recorded (issue #694).
    pub file_bytes: Option<u64>,
    /// The skip-marker count of each file red could see change (issue #694).
    pub skip_markers: std::collections::BTreeMap<String, usize>,
}

/// The state key that holds a scope's recorded red test.
const RED_TEST_KEY: &str = "red_test";

impl TddMutation {
    /// The selected scope's object: `tdd` itself, or `tdd.scopes.<group_id>`.
    fn scope(&self) -> Option<&Value> {
        let tdd = self.state.get("tdd")?;
        match self.group_id.as_deref() {
            Some(group_id) => tdd.get("scopes").and_then(|value| value.get(group_id)),
            None => Some(tdd),
        }
    }

    /// The currently recorded TDD step for this mutation's selected scope.
    pub fn current(&self) -> Option<TddStep> {
        self.scope()?
            .get("step")
            .and_then(Value::as_str)
            .and_then(TddStep::parse)
    }

    /// The test the last red step recorded for this scope, when one is recorded.
    pub fn red_test(&self) -> Option<RedTest> {
        let record = self.scope()?.get(RED_TEST_KEY)?;
        Some(RedTest {
            selector: serde_json::from_value(record.get("selector")?.clone()).ok()?,
            file_sha256: record.get("file_sha256")?.as_str()?.to_string(),
            file_bytes: record.get("file_bytes").and_then(Value::as_u64),
            skip_markers: record
                .get("skip_markers")
                .and_then(|value| serde_json::from_value(value.clone()).ok())
                .unwrap_or_default(),
        })
    }
}

/// Read the selected TDD scope and retain its revision for a later conditional commit.
pub fn read_tdd_mutation(
    repo_root: &Path,
    group_id: Option<&str>,
) -> Result<TddMutation, CockpitError> {
    let versioned = read_state_versioned(repo_root)?;
    Ok(TddMutation {
        state: versioned.value,
        group_id: group_id.map(str::to_string),
        precondition: versioned.precondition,
    })
}

/// Read the active task from the state cockpit, or `None` when it is absent or empty (#331).
///
/// The drift guard uses this as a fallback scope definition when the caller supplies no task
/// on the change. An absent state file, an absent `active_task` field, a null value, or an
/// empty string all resolve to `None`, so the caller treats a missing task the same way in
/// every case.
///
/// # Errors
///
/// Returns [`CockpitError`] when the state file exists but fails validation.
pub fn read_active_task(repo_root: &Path) -> Result<Option<String>, CockpitError> {
    let state = read_state(repo_root)?;
    let task = state
        .get("active_task")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    Ok(task)
}

/// Write the recorded TDD step into `state.json`, preserving every other field
/// (Requirements 2.8, 9.3).
///
/// On any failure the file is left unchanged (Requirement 2.12).
///
/// # Errors
///
/// Returns [`CockpitError`] on a read, validation, or write failure.
pub fn write_tdd_step(repo_root: &Path, step: TddStep) -> Result<(), CockpitError> {
    let mutation = read_tdd_mutation(repo_root, None)?;
    commit_tdd_step(repo_root, mutation, step)
}

/// Commit a TDD transition against the state revision used to validate it.
pub fn commit_tdd_step(
    repo_root: &Path,
    mutation: TddMutation,
    step: TddStep,
) -> Result<(), CockpitError> {
    prepare_tdd_step(mutation, step)?.commit(repo_root)
}

/// Prepare a validated TDD-state write without changing disk.
pub fn prepare_tdd_step(
    mutation: TddMutation,
    step: TddStep,
) -> Result<PreparedCockpitWrite, CockpitError> {
    prepare_tdd_transition(mutation, step, None)
}

/// Prepare a TDD-state write that also records `red_test` when it is supplied.
///
/// A transition without a red test keeps the scope's recorded red test, so green and
/// refactor still name the test that red observed.
pub fn prepare_tdd_transition(
    mut mutation: TddMutation,
    step: TddStep,
    red_test: Option<&RedTest>,
) -> Result<PreparedCockpitWrite, CockpitError> {
    let set_fields = |scope: &mut serde_json::Map<String, Value>| {
        scope.insert("step".to_string(), Value::String(step.as_str().to_string()));
        if let Some(red_test) = red_test {
            scope.insert(
                RED_TEST_KEY.to_string(),
                serde_json::json!({
                    "selector": red_test.selector,
                    "file_sha256": red_test.file_sha256,
                    "file_bytes": red_test.file_bytes,
                    "skip_markers": red_test.skip_markers,
                }),
            );
        }
    };
    let mut tdd = mutation
        .state
        .get("tdd")
        .and_then(|value| value.as_object().cloned())
        .unwrap_or_default();
    if let Some(group_id) = mutation.group_id {
        let mut scopes = tdd
            .get("scopes")
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();
        let mut scope = scopes
            .get(&group_id)
            .and_then(|value| value.as_object().cloned())
            .unwrap_or_default();
        set_fields(&mut scope);
        scopes.insert(group_id, Value::Object(scope));
        tdd.insert("scopes".to_string(), Value::Object(scopes));
    } else {
        set_fields(&mut tdd);
    }
    mutation.state.set("tdd", Value::Object(tdd));

    let contents = validate_state_for_write(&mutation.state)?;
    Ok(PreparedCockpitWrite {
        guard_relative_path: STATE_REL,
        repository_relative_path: STATE_REPO_REL,
        contents,
        precondition: mutation.precondition,
    })
}

struct VersionedState {
    value: StateFile,
    precondition: WritePrecondition,
}

struct VersionedPlan {
    value: ReleasePlanFile,
    precondition: WritePrecondition,
}

/// Read and validate the state cockpit, or start from an empty state when it is absent.
fn read_state(repo_root: &Path) -> Result<StateFile, CockpitError> {
    Ok(read_state_versioned(repo_root)?.value)
}

fn read_state_versioned(repo_root: &Path) -> Result<VersionedState, CockpitError> {
    let path = state_path(repo_root);
    let (text, observed) = ObservedFile::read_string(&path).map_err(|source| CockpitError::Io {
        file: STATE_REPO_REL.to_string(),
        source,
    })?;
    Ok(VersionedState {
        value: text
            .as_deref()
            .map(validate_state)
            .transpose()?
            .unwrap_or_default(),
        precondition: WritePrecondition::new(observed),
    })
}

/// Resolve the recorded phase, treating an absent or null value as Discover.
fn current_phase(state: &StateFile) -> Result<Phase, CockpitError> {
    match state.get("phase") {
        None | Some(Value::Null) => Ok(Phase::Discover),
        Some(value) => {
            let Some(phase) = value.as_str() else {
                return Err(CockpitError::InvalidPhase {
                    actual: serde_json::to_string(value)
                        .unwrap_or_else(|_| "<unserializable JSON value>".to_string()),
                });
            };
            map_legacy_phase(phase).map_err(CockpitError::Validation)
        }
    }
}

fn read_release_plan_versioned(repo_root: &Path) -> Result<VersionedPlan, CockpitError> {
    let path = release_plan_path(repo_root);
    let (text, observed) = ObservedFile::read_string(&path).map_err(|source| CockpitError::Io {
        file: RELEASE_PLAN_REPO_REL.to_string(),
        source,
    })?;
    Ok(VersionedPlan {
        value: text
            .as_deref()
            .map(validate_release_plan)
            .transpose()?
            .unwrap_or_default(),
        precondition: WritePrecondition::new(observed),
    })
}

/// Record the phase transition into the state map, preserving every other field.
fn apply_phase(state: &mut StateFile, to_phase: Phase, artifacts_summary: &str, git_context: &str) {
    state.set("phase", phase_value(to_phase));

    // Record the artifacts summary and git context under the handoff block, preserving any
    // existing handoff fields.
    let mut handoff = state
        .get("handoff")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    handoff.insert(
        "artifacts_summary".to_string(),
        Value::String(artifacts_summary.to_string()),
    );
    handoff.insert(
        "git_context".to_string(),
        Value::String(git_context.to_string()),
    );
    state.set("handoff", Value::Object(handoff));
}

/// Append a task entry to the release plan's `tasks` sequence, preserving other fields.
///
/// The task carries the neutral grouping key: `group_id` and `group_kind` are written
/// only when present (Requirement 4.9). An absent grouping key writes no grouping field.
fn apply_task(
    plan: &mut ReleasePlanFile,
    group_id: Option<&str>,
    group_kind: Option<&str>,
    task_name: &str,
    verify_command: &str,
) {
    let mut task = Map::new();
    if let Some(id) = group_id {
        task.insert("group_id".to_string(), Value::String(id.to_string()));
    }
    if let Some(kind) = group_kind {
        task.insert("group_kind".to_string(), Value::String(kind.to_string()));
    }
    task.insert(
        "task_name".to_string(),
        Value::String(task_name.to_string()),
    );
    task.insert(
        "verify_command".to_string(),
        Value::String(verify_command.to_string()),
    );

    match plan.root.get_mut("tasks").and_then(Value::as_array_mut) {
        Some(tasks) => tasks.push(Value::Object(task)),
        None => {
            plan.root
                .insert("tasks".to_string(), Value::Array(vec![Value::Object(task)]));
        }
    }
}

/// The kebab-case string value for a phase.
fn phase_value(phase: Phase) -> Value {
    Value::String(phase.as_str().to_string())
}

// Tests live in a sibling file to hold this module under the size guidance. The
// `#[path]` include keeps them a child module of `cockpit`.
#[cfg(test)]
#[path = "cockpit_tests.rs"]
mod tests;
