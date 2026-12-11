//! Process-level tests for the harness adapters and `check-edit` (issue #695).
//!
//! Every adapter is run the way its harness runs it, against the real binary and a real
//! Git repository, with a payload in the harness's documented shape:
//!
//! - The JSON adapters (Claude Code, Codex, Copilot CLI) run their configured command with
//!   `sh -c`, with the payload on stdin.
//! - The TypeScript adapters (Pi, Oh My Pi, OpenCode) are loaded by Node with type
//!   stripping and called with a stand-in event. They are skipped when Node cannot load
//!   TypeScript, except under CI, where that is a failure.
//!
//! Each adapter must block an implementation edit before red, allow it at red, and allow a
//! test-file edit at any time.
use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use serde_json::{Value, json};
use tempfile::TempDir;
use truenorth_mcp::engine::adapters::adapter;
use truenorth_mcp::engine::edit_payload::Harness;

/// A Git repository plus a `bin/` directory whose `truenorth-mcp` is the built binary.
struct Fixture {
    repo: TempDir,
    bin: TempDir,
}

impl Fixture {
    fn new() -> Self {
        let repo = tempfile::tempdir().expect("temp repo");
        fs::write(repo.path().join("README.md"), "fixture\n").expect("readme");
        for args in [
            &["init", "-q", "-b", "main"][..],
            &["add", "-A"],
            &["commit", "-q", "-m", "chore: fixture"],
        ] {
            let status = hermetic(Command::new("git"))
                .args(["-c", "user.email=t@e.st", "-c", "user.name=T"])
                .args(args)
                .current_dir(repo.path())
                .status()
                .expect("run git");
            assert!(status.success(), "git {args:?}");
        }
        let bin = tempfile::tempdir().expect("bin dir");
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            env!("CARGO_BIN_EXE_truenorth-mcp"),
            bin.path().join("truenorth-mcp"),
        )
        .expect("link the binary");
        Self { repo, bin }
    }

    fn root(&self) -> PathBuf {
        self.repo.path().canonicalize().expect("canonical root")
    }

    fn set_red(&self) {
        let state = self.repo.path().join(".agent/tasks/state.json");
        fs::create_dir_all(state.parent().expect("parent")).expect("dirs");
        fs::write(state, r#"{"tdd": {"step": "red"}}"#).expect("state");
    }

    fn path_var(&self, with_binary: bool) -> String {
        let system = std::env::var("PATH").unwrap_or_default();
        if with_binary {
            format!("{}:{system}", self.bin.path().display())
        } else {
            system
                .split(':')
                .filter(|dir| !Path::new(dir).join("truenorth-mcp").exists())
                .collect::<Vec<_>>()
                .join(":")
        }
    }
}

/// A command with a cleared environment and no user or system Git config.
fn hermetic(mut command: Command) -> Command {
    command
        .env_clear()
        .env("PATH", std::env::var("PATH").unwrap_or_default())
        .env("HOME", std::env::temp_dir())
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1");
    if let Some(profile_file) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile_file);
    }
    command
}

fn with_stdin(mut command: Command, stdin: &str) -> Output {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn");
    // A command that exits without reading stdin, such as a hook whose binary is missing,
    // closes the pipe first. That is the outcome under test, not a failure.
    if let Err(error) = child
        .stdin
        .take()
        .expect("stdin")
        .write_all(stdin.as_bytes())
    {
        assert_eq!(
            error.kind(),
            std::io::ErrorKind::BrokenPipe,
            "write stdin: {error}"
        );
    }
    child.wait_with_output().expect("wait")
}

/// The command a JSON adapter configures.
fn configured_command(harness: Harness) -> String {
    let config: Value = serde_json::from_str(adapter(harness).contents).expect("adapter JSON");
    let entry = match harness {
        Harness::Copilot => &config["hooks"]["preToolUse"][0],
        _ => &config["hooks"]["PreToolUse"][0]["hooks"][0],
    };
    entry
        .get("command")
        .or_else(|| entry.get("bash"))
        .and_then(Value::as_str)
        .expect("adapter command")
        .to_string()
}

/// Run a JSON adapter's command with `payload`.
fn run_command_adapter(
    fixture: &Fixture,
    harness: Harness,
    payload: &Value,
    with_binary: bool,
) -> Output {
    let mut command = hermetic(Command::new("sh"));
    command
        .args(["-c", &configured_command(harness)])
        .env("PATH", fixture.path_var(with_binary))
        .env("CLAUDE_PROJECT_DIR", fixture.root())
        .current_dir(fixture.root());
    with_stdin(command, &payload.to_string())
}

/// The payload a JSON adapter's harness sends for an edit of `relative`.
fn command_payload(fixture: &Fixture, harness: Harness, relative: &str) -> Value {
    let root = fixture.root();
    let absolute = root.join(relative);
    match harness {
        Harness::ClaudeCode => json!({
            "session_id": "s",
            "transcript_path": "/tmp/t.jsonl",
            "cwd": root,
            "permission_mode": "default",
            "hook_event_name": "PreToolUse",
            "tool_name": "Edit",
            "tool_input": {"file_path": absolute, "old_string": "a", "new_string": "b"},
            "tool_use_id": "toolu_1",
        }),
        Harness::Codex => json!({
            "session_id": "s",
            "turn_id": "t",
            "transcript_path": null,
            "cwd": root,
            "hook_event_name": "PreToolUse",
            "model": "gpt-5",
            "permission_mode": "default",
            "tool_name": "apply_patch",
            "tool_input": {
                "command": format!("*** Begin Patch\n*** Update File: {relative}\n@@\n-a\n+b\n*** End Patch\n"),
            },
            "tool_use_id": "call_1",
        }),
        Harness::Copilot => json!({
            "sessionId": "s",
            "timestamp": 1_704_614_600_000_u64,
            "cwd": root,
            "toolName": "edit",
            "toolArgs": json!({"path": relative, "old_str": "a", "new_str": "b"}).to_string(),
        }),
        _ => unreachable!("not a command adapter"),
    }
}

const COMMAND_ADAPTERS: [Harness; 3] = [Harness::ClaudeCode, Harness::Codex, Harness::Copilot];

#[cfg(unix)]
#[test]
fn command_adapters_block_implementation_edits_until_red() {
    for harness in COMMAND_ADAPTERS {
        let fixture = Fixture::new();
        let name = harness.name();

        let blocked = run_command_adapter(
            &fixture,
            harness,
            &command_payload(&fixture, harness, "src/lib.rs"),
            true,
        );
        assert_eq!(blocked.status.code(), Some(2), "{name}");
        let stderr = String::from_utf8_lossy(&blocked.stderr);
        assert!(stderr.contains("src/lib.rs"), "{name}: {stderr}");
        assert!(stderr.contains("step red"), "{name}: {stderr}");
        if harness == Harness::Copilot {
            let decision: Value = serde_json::from_slice(&blocked.stdout).expect("deny JSON");
            assert_eq!(decision["permissionDecision"], "deny");
            assert!(
                decision["permissionDecisionReason"]
                    .as_str()
                    .is_some_and(|reason| reason.contains("src/lib.rs"))
            );
        }

        let test_edit = run_command_adapter(
            &fixture,
            harness,
            &command_payload(&fixture, harness, "tests/feature.rs"),
            true,
        );
        assert!(test_edit.status.success(), "{name}: test edits are allowed");

        fixture.set_red();
        let allowed = run_command_adapter(
            &fixture,
            harness,
            &command_payload(&fixture, harness, "src/lib.rs"),
            true,
        );
        assert!(
            allowed.status.success(),
            "{name}: {}",
            String::from_utf8_lossy(&allowed.stderr)
        );
    }
}

#[cfg(unix)]
#[test]
fn command_adapters_never_block_when_the_binary_is_missing() {
    // Claude Code and Codex treat exit 127 as a hook error that lets the call run. Copilot
    // denies on any nonzero exit, so its adapter maps everything but 2 to 0.
    for harness in COMMAND_ADAPTERS {
        let fixture = Fixture::new();
        let output = run_command_adapter(
            &fixture,
            harness,
            &command_payload(&fixture, harness, "src/lib.rs"),
            false,
        );
        assert_ne!(output.status.code(), Some(2), "{}", harness.name());
        if harness == Harness::Copilot {
            assert!(output.status.success());
        }
    }
}

#[cfg(unix)]
#[test]
fn check_edit_takes_explicit_paths_from_a_subdirectory() {
    let fixture = Fixture::new();
    let sub = fixture.root().join("src");
    fs::create_dir_all(&sub).expect("src dir");
    let run = |paths: &[&str]| {
        hermetic(Command::new(env!("CARGO_BIN_EXE_truenorth-mcp")))
            .arg("check-edit")
            .args(paths)
            .current_dir(&sub)
            .output()
            .expect("run")
    };
    let blocked = run(&["lib.rs"]);
    assert_eq!(blocked.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&blocked.stderr).contains("src/lib.rs"));
    assert!(run(&["../tests/a.rs", "../README.md"]).status.success());
}

#[cfg(unix)]
#[test]
fn an_unreadable_payload_blocks() {
    let fixture = Fixture::new();
    let mut command = hermetic(Command::new(env!("CARGO_BIN_EXE_truenorth-mcp")));
    command
        .args(["check-edit", "--payload", "claude-code"])
        .current_dir(fixture.root());
    let output = with_stdin(command, "not json");
    assert_eq!(output.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&output.stderr).contains("not JSON"));
}

/// The Node driver that loads a TypeScript adapter and calls it once.
const DRIVER: &str = r#"
const [adapterPath, kind, tool, inputJson, cwd] = process.argv.slice(2);
const input = JSON.parse(inputJson);
const mod = await import(adapterPath);
let outcome;
if (kind === "opencode") {
  const hooks = await mod.TrueNorthCheckEdit({ directory: cwd });
  try {
    await hooks["tool.execute.before"]({ tool, sessionID: "s", callID: "c" }, { args: input });
    outcome = { blocked: false };
  } catch (error) {
    outcome = { blocked: true, reason: error.message };
  }
} else {
  let handler;
  mod.default({ on: (event, fn) => { if (event === "tool_call") handler = fn; } });
  const result = await handler({ toolName: tool, toolCallId: "c", input }, { cwd });
  outcome = result?.block ? { blocked: true, reason: result.reason } : { blocked: false };
}
process.stdout.write(JSON.stringify(outcome));
"#;

/// Whether `node` can load TypeScript by stripping types.
fn node_strips_types() -> bool {
    Command::new("node")
        .args(["-e", "process.exit(process.features.typescript ? 0 : 1)"])
        .output()
        .is_ok_and(|output| output.status.success())
}

/// Load a TypeScript adapter in Node and call it with one edit.
fn run_ts_adapter(
    fixture: &Fixture,
    harness: Harness,
    tool: &str,
    input: &Value,
    with_binary: bool,
) -> Value {
    let dir = tempfile::tempdir().expect("adapter dir");
    fs::write(dir.path().join("package.json"), r#"{"type": "module"}"#).expect("package.json");
    let adapter_path = dir.path().join("adapter.ts");
    fs::write(&adapter_path, adapter(harness).contents).expect("adapter");
    let driver = dir.path().join("driver.mjs");
    fs::write(&driver, DRIVER).expect("driver");
    let output = hermetic(Command::new("node"))
        .arg(&driver)
        .arg(&adapter_path)
        .arg(match harness {
            Harness::OpenCode => "opencode",
            _ => "pi",
        })
        .arg(tool)
        .arg(input.to_string())
        .arg(fixture.root())
        .env("PATH", fixture.path_var(with_binary))
        .current_dir(fixture.root())
        .output()
        .expect("run node");
    assert!(
        output.status.success(),
        "{}: {}",
        harness.name(),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).expect("driver JSON")
}

/// The tool name and input each TypeScript harness sends for an edit of `relative`.
fn ts_edit(harness: Harness, root: &Path, relative: &str) -> (&'static str, Value) {
    match harness {
        Harness::Pi => (
            "edit",
            json!({"path": relative, "edits": [{"oldText": "a", "newText": "b"}]}),
        ),
        Harness::OhMyPi => (
            "edit",
            json!({"path": relative, "old_string": "a", "new_string": "b"}),
        ),
        Harness::OpenCode => (
            "edit",
            json!({"filePath": root.join(relative), "oldString": "a", "newString": "b"}),
        ),
        _ => unreachable!("not a TypeScript adapter"),
    }
}

#[cfg(unix)]
#[test]
fn typescript_adapters_block_implementation_edits_until_red() {
    if !node_strips_types() {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI needs a Node that can strip TypeScript types"
        );
        eprintln!("skipped: this Node cannot load TypeScript adapters");
        return;
    }
    for harness in [Harness::Pi, Harness::OhMyPi, Harness::OpenCode] {
        let fixture = Fixture::new();
        let root = fixture.root();
        let name = harness.name();

        let (tool, input) = ts_edit(harness, &root, "src/lib.rs");
        let blocked = run_ts_adapter(&fixture, harness, tool, &input, true);
        assert_eq!(blocked["blocked"], true, "{name}");
        assert!(
            blocked["reason"]
                .as_str()
                .is_some_and(|reason| reason.contains("src/lib.rs")),
            "{name}: {blocked}"
        );

        let (tool, input) = ts_edit(harness, &root, "tests/feature.rs");
        let test_edit = run_ts_adapter(&fixture, harness, tool, &input, true);
        assert_eq!(
            test_edit["blocked"], false,
            "{name}: test edits are allowed"
        );

        let read = run_ts_adapter(
            &fixture,
            harness,
            "read",
            &json!({"path": "src/lib.rs"}),
            true,
        );
        assert_eq!(read["blocked"], false, "{name}: reads are not checked");

        let (tool, input) = ts_edit(harness, &root, "src/lib.rs");
        let missing = run_ts_adapter(&fixture, harness, tool, &input, false);
        assert_eq!(
            missing["blocked"], false,
            "{name}: a missing binary does not block"
        );

        fixture.set_red();
        let allowed = run_ts_adapter(&fixture, harness, tool, &input, true);
        assert_eq!(allowed["blocked"], false, "{name}: {allowed}");
    }
}

#[test]
fn every_adapter_names_its_harness_and_a_distinct_target() {
    let mut targets = std::collections::BTreeSet::new();
    for harness in Harness::ALL {
        let adapter = adapter(harness);
        assert!(
            adapter
                .contents
                .contains(&format!("--payload {}", harness.name()))
                || adapter
                    .contents
                    .contains(&format!("\"{}\"]", harness.name())),
            "{} adapter passes its harness name",
            harness.name()
        );
        assert!(targets.insert(adapter.target), "{}", adapter.target);
        if adapter.target.ends_with(".json") {
            serde_json::from_str::<Value>(adapter.contents).expect("valid JSON");
        }
    }
}

#[test]
fn adapters_print_writes_the_adapter_and_names_its_target() {
    for harness in Harness::ALL {
        let output = hermetic(Command::new(env!("CARGO_BIN_EXE_truenorth-mcp")))
            .args(["adapters", "print", harness.name()])
            .output()
            .expect("run truenorth-mcp");
        assert!(output.status.success(), "{}", harness.name());
        let adapter = adapter(harness);
        assert_eq!(String::from_utf8_lossy(&output.stdout), adapter.contents);
        assert!(String::from_utf8_lossy(&output.stderr).contains(adapter.target));
    }
}

fn install(root: &Path, args: &[&str]) -> Output {
    hermetic(Command::new(env!("CARGO_BIN_EXE_truenorth-mcp")))
        .args(["adapters", "install"])
        .args(args)
        .current_dir(root)
        .output()
        .expect("run truenorth-mcp")
}

#[cfg(unix)]
#[test]
fn an_installed_claude_code_adapter_blocks_through_merged_settings() {
    let fixture = Fixture::new();
    let root = fixture.root();
    let settings = root.join(".claude/settings.json");
    fs::create_dir_all(settings.parent().expect("parent")).expect("dirs");
    fs::write(&settings, r#"{"model": "opus"}"#).expect("existing settings");

    let check = install(&root, &["--check", "claude-code"]);
    assert!(check.status.success());
    let report: Value = serde_json::from_slice(&check.stdout).expect("report");
    assert_eq!(report["check"], true);
    assert_eq!(report["adapters"][0]["action"], "merge");
    assert_eq!(
        fs::read_to_string(&settings).expect("settings"),
        r#"{"model": "opus"}"#,
        "--check writes nothing"
    );

    assert!(install(&root, &["claude-code"]).status.success());
    let merged: Value =
        serde_json::from_str(&fs::read_to_string(&settings).expect("settings")).expect("JSON");
    assert_eq!(merged["model"], "opus");
    let command = merged["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
        .as_str()
        .expect("installed command")
        .to_string();
    let mut hook = hermetic(Command::new("sh"));
    hook.args(["-c", &command])
        .env("PATH", fixture.path_var(true))
        .env("CLAUDE_PROJECT_DIR", &root)
        .current_dir(&root);
    let payload = command_payload(&fixture, Harness::ClaudeCode, "src/lib.rs");
    assert_eq!(
        with_stdin(hook, &payload.to_string()).status.code(),
        Some(2),
        "the installed hook blocks"
    );
}

#[test]
fn an_install_with_a_conflict_writes_nothing() {
    let fixture = Fixture::new();
    let root = fixture.root();
    let codex = root.join(".codex/hooks.json");
    fs::create_dir_all(codex.parent().expect("parent")).expect("dirs");
    fs::write(&codex, "not json").expect("broken hooks file");
    let output = install(&root, &["pi", "codex"]);
    assert_eq!(output.status.code(), Some(1));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains(".codex/hooks.json"), "{stderr}");
    assert!(!root.join(".pi/extensions/truenorth-check-edit.ts").exists());
    assert_eq!(fs::read_to_string(&codex).expect("kept"), "not json");
}
