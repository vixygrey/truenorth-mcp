//! The opt-in harness adapters for the edit check (issue #695).
//!
//! Each adapter runs `truenorth-mcp check-edit --payload <harness>` before the harness's
//! file edit tools. The files live in `runtime/adapters/` and are embedded here, so the
//! shipped binary and the tests use the same bytes.

use std::path::Path;

use serde_json::Value;

use crate::engine::edit_payload::Harness;

/// One harness adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Adapter {
    /// The harness the adapter is for.
    pub harness: Harness,
    /// Where the file goes, relative to the repository root.
    pub target: &'static str,
    /// The file contents.
    pub contents: &'static str,
}

/// The adapter for `harness`.
pub fn adapter(harness: Harness) -> Adapter {
    let (target, contents) = match harness {
        Harness::ClaudeCode => (
            ".claude/settings.json",
            include_str!("../../adapters/claude-code.settings.json"),
        ),
        Harness::Codex => (
            ".codex/hooks.json",
            include_str!("../../adapters/codex.hooks.json"),
        ),
        Harness::Copilot => (
            ".github/hooks/truenorth-check-edit.json",
            include_str!("../../adapters/copilot.hooks.json"),
        ),
        Harness::Pi => (
            ".pi/extensions/truenorth-check-edit.ts",
            include_str!("../../adapters/pi.ts"),
        ),
        Harness::OhMyPi => (
            ".omp/hooks/pre/truenorth-check-edit.ts",
            include_str!("../../adapters/oh-my-pi.ts"),
        ),
        Harness::OpenCode => (
            ".opencode/plugins/truenorth-check-edit.ts",
            include_str!("../../adapters/opencode.ts"),
        ),
    };
    Adapter {
        harness,
        target,
        contents,
    }
}

/// What installing an adapter does to its target.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallAction {
    /// The target is absent and is created.
    Create,
    /// The target is an existing settings file that gains the TrueNorth hook entry.
    Merge,
    /// The target already has the adapter, so nothing changes.
    Unchanged,
    /// The target exists with other content and is preserved. Nothing is installed.
    Conflict,
}

/// The planned install of one adapter.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct InstallPlan {
    /// The harness name.
    pub harness: &'static str,
    /// The target, relative to the repository root.
    pub target: &'static str,
    /// What the install does.
    pub action: InstallAction,
    /// Why the target is preserved, for a conflict.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The target bytes the plan was made against, `None` when absent.
    #[serde(skip)]
    preimage: Option<Vec<u8>>,
    /// The bytes to write, for a create or a merge.
    #[serde(skip)]
    contents: Option<String>,
}

/// The command every adapter runs, which identifies an installed TrueNorth hook entry.
const CHECK_EDIT_COMMAND: &str = "truenorth-mcp check-edit";

/// Plan installing the adapters for `harnesses` in `repo_root`, without writing.
///
/// A standalone adapter file is created when absent, unchanged when identical, and a
/// conflict otherwise. The Claude Code and Codex targets are shared settings files, so an
/// existing one gains the TrueNorth `hooks.PreToolUse` entry and keeps everything else. A
/// settings file that already runs `truenorth-mcp check-edit` is unchanged. One that is
/// not a JSON object with an object `hooks` and an array `PreToolUse` is a conflict.
///
/// # Errors
///
/// Returns a message when a target exists but cannot be read.
pub fn plan_install(repo_root: &Path, harnesses: &[Harness]) -> Result<Vec<InstallPlan>, String> {
    let mut seen = Vec::new();
    let mut plans = Vec::new();
    for &harness in harnesses {
        if seen.contains(&harness) {
            continue;
        }
        seen.push(harness);
        let adapter = adapter(harness);
        let path = repo_root.join(adapter.target);
        let preimage = match std::fs::read(&path) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => None,
            Err(error) => return Err(format!("could not read {}: {error}", adapter.target)),
        };
        let (action, reason, contents) = match &preimage {
            None => (
                InstallAction::Create,
                None,
                Some(adapter.contents.to_string()),
            ),
            Some(bytes) if bytes.as_slice() == adapter.contents.as_bytes() => {
                (InstallAction::Unchanged, None, None)
            }
            Some(bytes) if is_shared_settings(harness) => match merged(bytes, adapter.contents) {
                Ok(Some(text)) => (InstallAction::Merge, None, Some(text)),
                Ok(None) => (InstallAction::Unchanged, None, None),
                Err(reason) => (InstallAction::Conflict, Some(reason), None),
            },
            Some(_) => (
                InstallAction::Conflict,
                Some(format!(
                    "the file exists with other content; compare it with `truenorth-mcp adapters print {}`",
                    harness.name()
                )),
                None,
            ),
        };
        plans.push(InstallPlan {
            harness: harness.name(),
            target: adapter.target,
            action,
            reason,
            preimage,
            contents,
        });
    }
    Ok(plans)
}

/// Write the planned creates and merges through the repository-seed writer.
///
/// Each target is read again first, and a target that changed since planning stops the
/// install. Targets before it stay written.
///
/// # Errors
///
/// Returns a message naming the target that changed or could not be written.
pub fn apply_install(repo_root: &Path, plans: &[InstallPlan]) -> Result<(), String> {
    for plan in plans {
        let Some(contents) = &plan.contents else {
            continue;
        };
        let path = repo_root.join(plan.target);
        let current = std::fs::read(&path).ok();
        if current != plan.preimage {
            return Err(format!(
                "{} changed while the install was planned; run the install again",
                plan.target
            ));
        }
        crate::engine::agent_ws::write_repo_seed(repo_root, Path::new(plan.target), contents, true)
            .map_err(|error| format!("could not write {}: {error}", plan.target))?;
    }
    Ok(())
}

/// Whether the harness's target is a settings file that other hooks share.
fn is_shared_settings(harness: Harness) -> bool {
    matches!(harness, Harness::ClaudeCode | Harness::Codex)
}

/// `existing` with the adapter's `hooks.PreToolUse` entry appended, `None` when it already
/// runs the edit check, or the reason it cannot be merged.
fn merged(existing: &[u8], adapter: &str) -> Result<Option<String>, String> {
    let mut settings: Value = serde_json::from_slice(existing)
        .map_err(|error| format!("the file is not valid JSON ({error}), so it was not merged"))?;
    let entry = serde_json::from_str::<Value>(adapter)
        .ok()
        .map(|value| value["hooks"]["PreToolUse"][0].clone())
        .filter(Value::is_object)
        .ok_or("the embedded adapter has no PreToolUse entry")?;
    let root = settings
        .as_object_mut()
        .ok_or("the file is not a JSON object, so it was not merged")?;
    let hooks = root
        .entry("hooks")
        .or_insert_with(|| Value::Object(serde_json::Map::new()))
        .as_object_mut()
        .ok_or("`hooks` is not an object, so the file was not merged")?;
    let pre_tool_use = hooks
        .entry("PreToolUse")
        .or_insert_with(|| Value::Array(Vec::new()))
        .as_array_mut()
        .ok_or("`hooks.PreToolUse` is not an array, so the file was not merged")?;
    if pre_tool_use.iter().any(runs_check_edit) {
        return Ok(None);
    }
    pre_tool_use.push(entry);
    let mut text = serde_json::to_string_pretty(&settings)
        .map_err(|error| format!("could not serialize the merged file: {error}"))?;
    text.push('\n');
    Ok(Some(text))
}

/// Whether any string in `value` runs the edit check.
fn runs_check_edit(value: &Value) -> bool {
    match value {
        Value::String(text) => text.contains(CHECK_EDIT_COMMAND),
        Value::Array(items) => items.iter().any(runs_check_edit),
        Value::Object(map) => map.values().any(runs_check_edit),
        _ => false,
    }
}

#[cfg(test)]
#[path = "adapters_tests.rs"]
mod tests;
