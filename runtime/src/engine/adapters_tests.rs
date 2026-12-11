//! Unit tests for installing the harness adapters (issue #695).
//!
//! Included from `adapters.rs` via `#[path]`, so `super` is the module.
use std::fs;
use std::path::Path;

use super::*;

fn write(root: &Path, relative: &str, body: &str) {
    let path = root.join(relative);
    fs::create_dir_all(path.parent().expect("parent")).expect("dirs");
    fs::write(path, body).expect("write");
}

fn read(root: &Path, relative: &str) -> String {
    fs::read_to_string(root.join(relative)).expect("read")
}

fn install(root: &Path, harnesses: &[Harness]) -> Vec<InstallPlan> {
    let plans = plan_install(root, harnesses).expect("plan");
    apply_install(root, &plans).expect("apply");
    plans
}

#[test]
fn absent_targets_are_created_with_the_embedded_adapter() {
    let dir = tempfile::tempdir().expect("repo");
    let plans = install(dir.path(), &Harness::ALL);
    assert_eq!(plans.len(), Harness::ALL.len());
    for (plan, harness) in plans.iter().zip(Harness::ALL) {
        assert_eq!(plan.action, InstallAction::Create, "{}", plan.harness);
        assert_eq!(read(dir.path(), plan.target), adapter(harness).contents);
    }
    let again = install(dir.path(), &Harness::ALL);
    assert!(
        again
            .iter()
            .all(|plan| plan.action == InstallAction::Unchanged),
        "a second install changes nothing"
    );
}

#[test]
fn an_existing_claude_settings_file_gains_the_hook_and_keeps_the_rest() {
    let dir = tempfile::tempdir().expect("repo");
    write(
        dir.path(),
        ".claude/settings.json",
        r#"{"permissions": {"allow": ["Bash(ls)"]}, "hooks": {"PreToolUse": [{"matcher": "Bash", "hooks": [{"type": "command", "command": "lint.sh"}]}], "Stop": []}}"#,
    );
    let plans = install(dir.path(), &[Harness::ClaudeCode]);
    assert_eq!(plans[0].action, InstallAction::Merge);
    let settings: Value =
        serde_json::from_str(&read(dir.path(), ".claude/settings.json")).expect("JSON");
    assert_eq!(settings["permissions"]["allow"][0], "Bash(ls)");
    assert!(settings["hooks"]["Stop"].is_array());
    let entries = settings["hooks"]["PreToolUse"].as_array().expect("array");
    assert_eq!(entries.len(), 2);
    assert_eq!(
        entries[0]["matcher"], "Bash",
        "the existing entry comes first"
    );
    assert!(runs_check_edit(&entries[1]));
    let keys: Vec<&String> = settings.as_object().expect("object").keys().collect();
    assert_eq!(keys, ["permissions", "hooks"], "key order is kept");

    let again = install(dir.path(), &[Harness::ClaudeCode]);
    assert_eq!(again[0].action, InstallAction::Unchanged);
}

#[test]
fn a_codex_hooks_file_without_pre_tool_use_gains_one() {
    let dir = tempfile::tempdir().expect("repo");
    write(
        dir.path(),
        ".codex/hooks.json",
        r#"{"hooks": {"Stop": []}}"#,
    );
    let plans = install(dir.path(), &[Harness::Codex]);
    assert_eq!(plans[0].action, InstallAction::Merge);
    let hooks: Value = serde_json::from_str(&read(dir.path(), ".codex/hooks.json")).expect("JSON");
    assert_eq!(hooks["hooks"]["PreToolUse"][0]["matcher"], "apply_patch");
}

#[test]
fn a_settings_file_that_cannot_be_merged_is_a_conflict_and_nothing_is_written() {
    for body in [
        "not json",
        "[]",
        r#"{"hooks": []}"#,
        r#"{"hooks": {"PreToolUse": {}}}"#,
    ] {
        let dir = tempfile::tempdir().expect("repo");
        write(dir.path(), ".claude/settings.json", body);
        let plans = plan_install(dir.path(), &[Harness::ClaudeCode, Harness::Pi]).expect("plan");
        assert_eq!(plans[0].action, InstallAction::Conflict, "{body}");
        assert!(plans[0].reason.is_some());
        assert_eq!(read(dir.path(), ".claude/settings.json"), body);
    }
}

#[test]
fn a_changed_standalone_file_is_a_conflict() {
    let dir = tempfile::tempdir().expect("repo");
    write(
        dir.path(),
        ".pi/extensions/truenorth-check-edit.ts",
        "// mine\n",
    );
    let plans = plan_install(dir.path(), &[Harness::Pi]).expect("plan");
    assert_eq!(plans[0].action, InstallAction::Conflict);
    assert!(
        plans[0]
            .reason
            .as_deref()
            .is_some_and(|reason| reason.contains("adapters print pi"))
    );
}

#[test]
fn a_target_changed_after_planning_stops_the_install() {
    let dir = tempfile::tempdir().expect("repo");
    let plans = plan_install(dir.path(), &[Harness::Codex]).expect("plan");
    write(dir.path(), ".codex/hooks.json", "{}");
    let error = apply_install(dir.path(), &plans).expect_err("changed");
    assert!(error.contains(".codex/hooks.json"), "{error}");
    assert_eq!(read(dir.path(), ".codex/hooks.json"), "{}");
}

#[test]
fn a_repeated_harness_is_planned_once() {
    let dir = tempfile::tempdir().expect("repo");
    let plans = plan_install(dir.path(), &[Harness::Pi, Harness::Pi]).expect("plan");
    assert_eq!(plans.len(), 1);
}
