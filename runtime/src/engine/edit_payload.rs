//! Read the edited paths from a harness's pre-edit hook payload (issue #695).
//!
//! Each adapter passes its harness's payload to `truenorth-mcp check-edit --payload
//! <harness>` on stdin, so the payload parsing lives here and is tested in one place. The
//! command hooks of Claude Code, Codex, and Copilot CLI send their documented JSON. The
//! TypeScript adapters for Pi, Oh My Pi, and OpenCode send
//! `{"cwd": ..., "tool_name": ..., "tool_input": ...}` built from the event.
//!
//! A tool that does not edit files yields no edit. An edit tool whose payload names no
//! path is an error, so a payload shape this module does not know blocks the edit rather
//! than letting it through unchecked.

use std::path::PathBuf;

use serde_json::Value;

/// The harnesses with an adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Harness {
    ClaudeCode,
    Codex,
    Copilot,
    Pi,
    OhMyPi,
    OpenCode,
}

impl Harness {
    /// Every harness, in documentation order.
    pub const ALL: [Self; 6] = [
        Self::ClaudeCode,
        Self::Codex,
        Self::Copilot,
        Self::Pi,
        Self::OhMyPi,
        Self::OpenCode,
    ];

    /// The name used on the command line.
    pub fn name(self) -> &'static str {
        match self {
            Self::ClaudeCode => "claude-code",
            Self::Codex => "codex",
            Self::Copilot => "copilot",
            Self::Pi => "pi",
            Self::OhMyPi => "oh-my-pi",
            Self::OpenCode => "opencode",
        }
    }

    /// Parse a command-line name.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|harness| harness.name() == name)
    }
}

/// What a payload asks to edit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EditRequest {
    /// The directory relative paths are resolved against, when the payload names one.
    pub cwd: Option<PathBuf>,
    /// The edited paths, as the payload wrote them. Empty for a tool that does not edit.
    pub paths: Vec<String>,
}

/// The patch-header prefixes that name a file, in the Codex `apply_patch` grammar that
/// Codex, Oh My Pi, and OpenCode share.
const PATCH_HEADERS: [&str; 4] = [
    "*** Add File: ",
    "*** Update File: ",
    "*** Delete File: ",
    "*** Move to: ",
];

/// Read the edit request from `payload`.
///
/// # Errors
///
/// Returns a message when the payload is not JSON, or when an edit tool names no path.
pub fn parse(harness: Harness, payload: &str) -> Result<EditRequest, String> {
    let value: Value = serde_json::from_str(payload)
        .map_err(|error| format!("the {} hook payload is not JSON: {error}", harness.name()))?;
    let cwd = text(&value, "cwd").map(PathBuf::from);
    let (tool, input) = match harness {
        Harness::Copilot => copilot_tool(&value),
        _ => (
            text(&value, "tool_name").unwrap_or_default().to_string(),
            value.get("tool_input").cloned().unwrap_or(Value::Null),
        ),
    };
    let paths = match edited_paths(harness, &tool, &input) {
        None => Vec::new(),
        Some(paths) if paths.is_empty() => {
            return Err(format!(
                "the {} `{tool}` call names no file path that truenorth-mcp can read, so the edit cannot be checked",
                harness.name()
            ));
        }
        Some(paths) => paths,
    };
    Ok(EditRequest { cwd, paths })
}

/// The tool name and input from a Copilot CLI payload.
///
/// The camelCase `preToolUse` event sends `toolName` and `toolArgs`, which may be an
/// object or a JSON string. The PascalCase event sends Claude-style fields.
fn copilot_tool(value: &Value) -> (String, Value) {
    if let Some(name) = text(value, "toolName") {
        let args = match value.get("toolArgs") {
            Some(Value::String(raw)) => serde_json::from_str(raw).unwrap_or(Value::Null),
            Some(other) => other.clone(),
            None => Value::Null,
        };
        return (name.to_string(), args);
    }
    (
        text(value, "tool_name").unwrap_or_default().to_string(),
        value.get("tool_input").cloned().unwrap_or(Value::Null),
    )
}

/// The paths an edit tool names, or `None` when `tool` does not edit files.
fn edited_paths(harness: Harness, tool: &str, input: &Value) -> Option<Vec<String>> {
    let mut paths = Vec::new();
    match harness {
        Harness::ClaudeCode => match tool {
            "Edit" | "Write" | "MultiEdit" => push(&mut paths, input, &["file_path"]),
            "NotebookEdit" => push(&mut paths, input, &["notebook_path", "file_path"]),
            _ => return None,
        },
        Harness::Codex => match tool {
            "apply_patch" | "Edit" | "Write" => {
                push_patch(&mut paths, input, &["command", "input", "patch"]);
            }
            _ => return None,
        },
        Harness::Copilot => match tool {
            "edit" | "create" | "write" | "str_replace_editor" | "Edit" | "Write" => {
                push(&mut paths, input, &["path", "file_path", "filePath"]);
            }
            "apply_patch" => push_patch(&mut paths, input, &["input", "patch", "command"]),
            _ => return None,
        },
        Harness::Pi => match tool {
            "edit" | "write" => {
                if let Some(path) = text(input, "path") {
                    paths.push(pi_path(path));
                }
            }
            _ => return None,
        },
        Harness::OhMyPi => match tool {
            "edit" | "write" => {
                push(&mut paths, input, &["path"]);
                push_list(&mut paths, input.get("paths"));
                if let Some(Value::Array(edits)) = input.get("edits") {
                    for edit in edits {
                        push(&mut paths, edit, &["rename"]);
                    }
                }
                push_patch(&mut paths, input, &["input"]);
            }
            _ => return None,
        },
        Harness::OpenCode => match tool {
            "edit" | "write" | "multiedit" => push(&mut paths, input, &["filePath", "path"]),
            "apply_patch" | "patch" => push_patch(&mut paths, input, &["patchText"]),
            _ => return None,
        },
    }
    paths.sort();
    paths.dedup();
    Some(paths)
}

/// Pi strips a leading `@` and expands `~` before it resolves a path.
fn pi_path(path: &str) -> String {
    let path = path.strip_prefix('@').unwrap_or(path);
    match (path.strip_prefix("~/"), std::env::var("HOME")) {
        (Some(rest), Ok(home)) => format!("{home}/{rest}"),
        _ if path == "~" => std::env::var("HOME").unwrap_or_else(|_| path.to_string()),
        _ => path.to_string(),
    }
}

fn text<'a>(value: &'a Value, key: &str) -> Option<&'a str> {
    value
        .get(key)
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
}

/// Push the first non-empty string field among `keys`.
fn push(paths: &mut Vec<String>, input: &Value, keys: &[&str]) {
    if let Some(path) = keys.iter().find_map(|key| text(input, key)) {
        paths.push(path.to_string());
    }
}

fn push_list(paths: &mut Vec<String>, list: Option<&Value>) {
    if let Some(Value::Array(items)) = list {
        paths.extend(
            items
                .iter()
                .filter_map(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string),
        );
    }
}

/// Push every file a patch names, from the first string field among `keys`.
fn push_patch(paths: &mut Vec<String>, input: &Value, keys: &[&str]) {
    if let Some(patch) = keys.iter().find_map(|key| text(input, key)) {
        paths.extend(patch_paths(patch));
    }
}

/// The files an `apply_patch` patch adds, updates, deletes, or moves to.
pub fn patch_paths(patch: &str) -> Vec<String> {
    patch
        .lines()
        .filter_map(|line| {
            let line = line.trim_end();
            PATCH_HEADERS
                .iter()
                .find_map(|header| line.strip_prefix(header))
                .map(str::trim)
                .filter(|path| !path.is_empty())
                .map(str::to_string)
        })
        .collect()
}

#[cfg(test)]
#[path = "edit_payload_tests.rs"]
mod tests;
