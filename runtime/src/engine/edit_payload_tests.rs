//! Unit tests for harness payload parsing (issue #695).
//!
//! Included from `edit_payload.rs` via `#[path]`, so `super` is the module. Each payload
//! follows the harness's documented shape.
use super::*;

fn paths(harness: Harness, payload: Value) -> Vec<String> {
    parse(harness, &payload.to_string())
        .expect("payload parses")
        .paths
}

const PATCH: &str = "*** Begin Patch\n*** Add File: src/new.rs\n+fn f() {}\n*** Update File: src/old.rs\n*** Move to: src/moved.rs\n@@\n-a\n+b\n*** Delete File: docs/gone.md\n*** End Patch\n";

fn patch_files() -> Vec<String> {
    let mut files = vec!["docs/gone.md", "src/moved.rs", "src/new.rs", "src/old.rs"];
    files.sort_unstable();
    files.into_iter().map(str::to_string).collect()
}

#[test]
fn harness_names_round_trip() {
    for harness in Harness::ALL {
        assert_eq!(Harness::parse(harness.name()), Some(harness));
    }
    assert_eq!(Harness::parse("cursor"), None);
}

#[test]
fn claude_code_edit_and_write_name_the_file_path() {
    let payload = serde_json::json!({
        "session_id": "s",
        "cwd": "/repo",
        "hook_event_name": "PreToolUse",
        "tool_name": "Edit",
        "tool_input": {"file_path": "/repo/src/lib.rs", "old_string": "a", "new_string": "b"},
        "tool_use_id": "t",
    });
    let request = parse(Harness::ClaudeCode, &payload.to_string()).expect("parses");
    assert_eq!(request.cwd, Some(PathBuf::from("/repo")));
    assert_eq!(request.paths, ["/repo/src/lib.rs"]);
    for tool in ["Write", "MultiEdit"] {
        let payload =
            serde_json::json!({"tool_name": tool, "tool_input": {"file_path": "/repo/a.rs"}});
        assert_eq!(
            paths(Harness::ClaudeCode, payload),
            ["/repo/a.rs"],
            "{tool}"
        );
    }
    let notebook = serde_json::json!({"tool_name": "NotebookEdit", "tool_input": {"notebook_path": "/repo/n.ipynb"}});
    assert_eq!(paths(Harness::ClaudeCode, notebook), ["/repo/n.ipynb"]);
}

#[test]
fn a_tool_that_does_not_edit_yields_no_paths() {
    let cases = [
        (
            Harness::ClaudeCode,
            serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "ls"}}),
        ),
        (
            Harness::Codex,
            serde_json::json!({"tool_name": "Bash", "tool_input": {"command": "*** Add File: x.rs"}}),
        ),
        (
            Harness::Copilot,
            serde_json::json!({"toolName": "bash", "toolArgs": "{\"command\":\"ls\"}"}),
        ),
        (
            Harness::Pi,
            serde_json::json!({"tool_name": "read", "tool_input": {"path": "a.rs"}}),
        ),
        (
            Harness::OhMyPi,
            serde_json::json!({"tool_name": "bash", "tool_input": {}}),
        ),
        (
            Harness::OpenCode,
            serde_json::json!({"tool_name": "read", "tool_input": {"filePath": "a.rs"}}),
        ),
    ];
    for (harness, payload) in cases {
        assert!(paths(harness, payload).is_empty(), "{}", harness.name());
    }
}

#[test]
fn an_edit_tool_without_a_path_is_an_error() {
    let payload = serde_json::json!({"tool_name": "Edit", "tool_input": {"old_string": "a"}});
    let error = parse(Harness::ClaudeCode, &payload.to_string()).expect_err("no path");
    assert!(error.contains("`Edit`"), "{error}");
    assert!(parse(Harness::ClaudeCode, "not json").is_err());
}

#[test]
fn codex_apply_patch_names_every_patched_file() {
    let payload = serde_json::json!({
        "session_id": "s",
        "turn_id": "t",
        "cwd": "/repo",
        "hook_event_name": "PreToolUse",
        "tool_name": "apply_patch",
        "tool_input": {"command": PATCH},
    });
    assert_eq!(paths(Harness::Codex, payload), patch_files());
}

#[test]
fn copilot_accepts_tool_args_as_a_string_or_an_object() {
    let string_args = serde_json::json!({
        "timestamp": 1,
        "cwd": "/repo",
        "toolName": "edit",
        "toolArgs": "{\"path\":\"src/lib.rs\",\"old_str\":\"a\"}",
    });
    assert_eq!(paths(Harness::Copilot, string_args), ["src/lib.rs"]);
    let object_args = serde_json::json!({"toolName": "create", "toolArgs": {"path": "src/new.rs"}});
    assert_eq!(paths(Harness::Copilot, object_args), ["src/new.rs"]);
    let patch = serde_json::json!({"toolName": "apply_patch", "toolArgs": {"input": PATCH}});
    assert_eq!(paths(Harness::Copilot, patch), patch_files());
    let pascal =
        serde_json::json!({"tool_name": "Edit", "tool_input": {"file_path": "/repo/a.rs"}});
    assert_eq!(paths(Harness::Copilot, pascal), ["/repo/a.rs"]);
}

#[test]
fn pi_strips_the_at_prefix() {
    let payload = serde_json::json!({"cwd": "/repo", "tool_name": "edit", "tool_input": {"path": "@src/lib.rs", "edits": []}});
    assert_eq!(paths(Harness::Pi, payload), ["src/lib.rs"]);
    let write = serde_json::json!({"tool_name": "write", "tool_input": {"path": "src/new.rs", "content": ""}});
    assert_eq!(paths(Harness::Pi, write), ["src/new.rs"]);
}

#[test]
fn oh_my_pi_reads_every_edit_mode_it_can() {
    let replace = serde_json::json!({"tool_name": "edit", "tool_input": {"path": "src/a.rs", "old_string": "x"}});
    assert_eq!(paths(Harness::OhMyPi, replace), ["src/a.rs"]);
    let rename = serde_json::json!({"tool_name": "edit", "tool_input": {"path": "src/a.rs", "edits": [{"op": "update", "rename": "src/b.rs"}]}});
    assert_eq!(paths(Harness::OhMyPi, rename), ["src/a.rs", "src/b.rs"]);
    let hashline = serde_json::json!({"tool_name": "edit", "tool_input": {"input": "[src/a.rs#1]", "paths": ["src/a.rs", "src/c.rs"]}});
    assert_eq!(paths(Harness::OhMyPi, hashline), ["src/a.rs", "src/c.rs"]);
    let patch = serde_json::json!({"tool_name": "edit", "tool_input": {"input": PATCH}});
    assert_eq!(paths(Harness::OhMyPi, patch), patch_files());
}

#[test]
fn opencode_reads_v1_and_v2_field_names() {
    let v1 = serde_json::json!({"tool_name": "edit", "tool_input": {"filePath": "/repo/src/a.rs"}});
    assert_eq!(paths(Harness::OpenCode, v1), ["/repo/src/a.rs"]);
    let v2 = serde_json::json!({"tool_name": "write", "tool_input": {"path": "src/a.rs", "content": ""}});
    assert_eq!(paths(Harness::OpenCode, v2), ["src/a.rs"]);
    for tool in ["apply_patch", "patch"] {
        let patch = serde_json::json!({"tool_name": tool, "tool_input": {"patchText": PATCH}});
        assert_eq!(paths(Harness::OpenCode, patch), patch_files(), "{tool}");
    }
}

#[test]
fn patch_headers_need_the_exact_prefix() {
    assert_eq!(patch_paths("*** Update File: a.rs\r\n"), ["a.rs"]);
    assert!(
        patch_paths("** Update File: a.rs\n*** Update File:\n+*** Add File: b.rs\n").is_empty()
    );
}
