//! Process-level regression tests for the read-only diagnostic commands.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;
use tempfile::TempDir;

fn command(root: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_truenorth-mcp"));
    command.env_clear().current_dir(root);
    // Keep instrumentation output outside the fixture without inheriting runtime config.
    if let Some(profile_file) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile_file);
    }
    command
}

fn run(root: &Path, args: &[&str], verify_command: Option<&str>) -> Output {
    let environment = verify_command
        .map(|value| vec![("TRUENORTH_VERIFY_CMD", value)])
        .unwrap_or_default();
    run_with_environment(root, args, &environment)
}

fn run_with_environment(root: &Path, args: &[&str], environment: &[(&str, &str)]) -> Output {
    let mut command = command(root);
    command.args(args).envs(environment.iter().copied());
    command.output().expect("run truenorth-mcp")
}

fn parse_report(output: &Output) -> Value {
    serde_json::from_slice(&output.stdout).expect("diagnostic output is JSON")
}

fn seed_complete_repo() -> TempDir {
    let repo = tempfile::tempdir().expect("create repository");
    fs::create_dir_all(repo.path().join("specs")).expect("create specs");
    fs::create_dir_all(repo.path().join("skills")).expect("create skills");

    let agent = repo.path().join(".agent");
    for directory in ["config", "spec", "tasks", "memories"] {
        fs::create_dir_all(agent.join(directory)).expect("create layout directory");
    }
    fs::write(agent.join("layout.yml"), "version: \"1\"\n").expect("write layout");
    fs::write(agent.join("profile.yml"), "profile: issue-per-task\n").expect("write profile");
    fs::write(
        agent.join("config/rules.yml"),
        "features:\n  ontology: false\n",
    )
    .expect("write rules");
    fs::write(agent.join("spec/requirements.md"), "# Requirements\n").expect("write requirements");
    fs::write(agent.join("tasks/state.json"), "phase: discover\n").expect("write state");
    fs::write(agent.join("memories/lessons.md"), "# Lessons\n").expect("write lessons");
    fs::write(agent.join("memories/glossary.md"), "# Glossary\n").expect("write glossary");

    repo
}

fn snapshot(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut entries = BTreeMap::new();
    snapshot_directory(root, root, &mut entries);
    entries
}

fn snapshot_directory(root: &Path, directory: &Path, entries: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for entry in fs::read_dir(directory).expect("read workspace") {
        let entry = entry.expect("read workspace entry");
        let path = entry.path();
        let relative = path
            .strip_prefix(root)
            .expect("relative workspace path")
            .to_path_buf();
        if path.is_dir() {
            entries.insert(relative.clone(), b"directory".to_vec());
            snapshot_directory(root, &path, entries);
        } else {
            entries.insert(relative, fs::read(path).expect("read workspace file"));
        }
    }
}

#[test]
fn version_needs_no_repository() {
    let directory = tempfile::tempdir().expect("create working directory");
    let output = run(directory.path(), &["--version"], None);

    assert!(output.status.success(), "version command succeeds");
    assert_eq!(
        String::from_utf8(output.stdout).expect("version output is text"),
        format!("{}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(
        output.stderr.is_empty(),
        "version command emits no diagnostics"
    );
}

#[test]
fn retired_guard_forms_fail_as_unknown_commands_without_mutating_workspace() {
    let repo = seed_complete_repo();
    let before = snapshot(repo.path());
    for args in [
        vec!["guard"],
        vec!["guard", "--staged"],
        vec!["guard", "--range", "HEAD..HEAD"],
    ] {
        let output = run(repo.path(), &args, Some("true"));
        assert!(!output.status.success(), "{args:?} must fail");
        assert!(output.stdout.is_empty(), "unknown command has no stdout");
        let error = String::from_utf8(output.stderr).expect("usage is UTF-8");
        assert!(error.contains("usage: truenorth-mcp"), "{error}");
        assert!(
            !error.contains("guard ["),
            "retired command is absent from usage"
        );
    }
    assert_eq!(snapshot(repo.path()), before);
}

#[test]
fn complete_configuration_reports_ready_without_mutation() {
    let repo = seed_complete_repo();
    let before = snapshot(repo.path());

    let output = run(repo.path(), &["--check-config"], Some("cargo test"));
    let report = parse_report(&output);

    assert!(output.status.success(), "valid configuration succeeds");
    assert_eq!(report["repository_root"]["status"], "ok");
    assert_eq!(report["layout"]["status"], "ok");
    assert_eq!(report["backlog"]["status"], "ok");
    assert_eq!(report["features"]["status"], "ok");
    assert_eq!(report["features"]["ontology"], false);
    assert_eq!(report["features"]["senior_developer"], true);
    assert!(report["features"].get("jev").is_none());
    assert_eq!(report["token_caps"]["status"], "ok");
    assert_eq!(report["token_caps"]["skill_lean_tokens"], 1500);
    assert_eq!(report["token_caps"]["tool_payload_tokens"], 4000);
    assert_eq!(report["token_caps"]["estimation"], "ceil(characters / 4)");
    assert_eq!(report["verify_gate"]["status"], "ok");
    assert_eq!(report["verify_gate"]["configured"], true);
    assert_eq!(
        report["verify_gate"]["environment"]["allowed_names"],
        serde_json::json!(["PATH", "HOME", "TMPDIR", "TMP", "TEMP"])
    );
    assert_eq!(
        report["verify_gate"]["environment"]["configured_names"],
        serde_json::json!([])
    );
    assert_eq!(
        snapshot(repo.path()),
        before,
        "diagnostics leave the workspace unchanged"
    );
}

#[test]
fn safe_gate_environment_names_are_reported_without_values() {
    let repo = seed_complete_repo();
    let marker = "diagnostic-value-must-stay-private";
    let output = run_with_environment(
        repo.path(),
        &["--check-config"],
        &[
            ("TRUENORTH_VERIFY_CMD", "true"),
            ("TRUENORTH_GATE_ENV_ALLOWLIST", "JAVA_HOME"),
            ("JAVA_HOME", marker),
        ],
    );
    let report = parse_report(&output);
    let text = String::from_utf8(output.stdout).expect("diagnostic output is text");

    assert!(output.status.success());
    assert_eq!(
        report["verify_gate"]["environment"]["configured_names"],
        serde_json::json!(["JAVA_HOME"])
    );
    assert!(!text.contains(marker));
}

#[test]
fn credential_gate_environment_name_fails_without_echoing_its_value() {
    let repo = seed_complete_repo();
    let marker = "credential-value-must-stay-private";
    let output = run_with_environment(
        repo.path(),
        &["--check-config"],
        &[
            ("TRUENORTH_VERIFY_CMD", "true"),
            ("TRUENORTH_GATE_ENV_ALLOWLIST", "GITHUB_TOKEN"),
            ("GITHUB_TOKEN", marker),
        ],
    );
    let report = parse_report(&output);
    let text = String::from_utf8(output.stdout).expect("diagnostic output is text");

    assert!(!output.status.success());
    assert_eq!(report["verify_gate"]["status"], "error");
    assert_eq!(
        report["verify_gate"]["environment"]["rejected_names"],
        serde_json::json!(["GITHUB_TOKEN"])
    );
    assert!(text.contains("GITHUB_TOKEN"));
    assert!(!text.contains(marker));
    let stderr = String::from_utf8(output.stderr).expect("stderr is UTF-8");
    assert!(stderr.contains("verify_gate"), "{stderr}");
    assert!(!stderr.contains(marker), "stderr must not echo the value");
}

#[test]
fn failure_stderr_never_echoes_the_configured_verify_command() {
    // Issue #652: the stderr summary repeats section errors, never configured values.
    let repo = seed_complete_repo();
    fs::remove_file(repo.path().join(".agent/layout.yml")).expect("remove layout");
    let marker = "verify-command-value-must-stay-private";
    let output = run(repo.path(), &["--check-config"], Some(marker));
    assert!(!output.status.success());
    let stderr = String::from_utf8(output.stderr).expect("stderr is UTF-8");
    assert!(stderr.contains("layout"), "{stderr}");
    assert!(!stderr.contains(marker), "{stderr}");
    assert!(
        !String::from_utf8(output.stdout)
            .expect("stdout is UTF-8")
            .contains(marker)
    );
}

#[test]
fn missing_root_reports_actionable_remediation() {
    let directory = tempfile::tempdir().expect("create working directory");
    let output = run(directory.path(), &["--check-config"], Some("cargo test"));
    let report = parse_report(&output);

    assert!(!output.status.success(), "missing root fails");
    assert_eq!(report["repository_root"]["status"], "error");
    assert!(
        report["repository_root"]["error"]["remediation"]
            .as_str()
            .expect("root remediation")
            .contains("TRUENORTH_ROOT")
    );
    assert_eq!(report["layout"]["status"], "skipped");
    assert!(report["features"].get("jev").is_none());
}

#[test]
fn incomplete_layout_names_the_missing_entry() {
    let repo = seed_complete_repo();
    fs::remove_file(repo.path().join(".agent/tasks/state.json")).expect("remove state");

    let output = run(repo.path(), &["--check-config"], Some("cargo test"));
    let report = parse_report(&output);

    assert!(!output.status.success(), "incomplete layout fails");
    assert_eq!(report["layout"]["status"], "error");
    assert!(
        report["layout"]["error"]["message"]
            .as_str()
            .expect("layout message")
            .contains(".agent/tasks/state.json")
    );
}

#[test]
fn missing_verify_command_names_its_fix_without_echoing_values() {
    let repo = seed_complete_repo();
    let output = run(repo.path(), &["--check-config"], None);
    let report = parse_report(&output);

    assert!(!output.status.success(), "missing gate command fails");
    assert_eq!(report["verify_gate"]["status"], "error");
    assert_eq!(report["verify_gate"]["configured"], false);
    assert!(
        report["verify_gate"]["error"]["remediation"]
            .as_str()
            .expect("gate remediation")
            .contains("TRUENORTH_VERIFY_CMD")
    );
    assert!(
        !String::from_utf8(output.stdout)
            .expect("diagnostic output is text")
            .contains("cargo test")
    );
}

#[test]
fn external_backlog_rejects_cached_issue_entries() {
    let repo = seed_complete_repo();
    fs::write(
        repo.path().join(".agent/tasks/backlog.yml"),
        "version: '1'\nownership:\n  mode: external\n  provider: github\n  url: https://example.invalid/issues\nbacklog: []\n",
    )
    .expect("write invalid external backlog");

    let output = run(repo.path(), &["--check-config"], Some("true"));
    let report = parse_report(&output);

    assert!(!output.status.success(), "stale external cache must fail");
    assert_eq!(report["backlog"]["status"], "error");
    assert!(
        report["backlog"]["error"]["message"]
            .as_str()
            .expect("backlog error")
            .contains("must not contain a cached `backlog`")
    );
}

#[test]
fn token_cap_overrides_are_reported_and_invalid_values_fail() {
    let repo = seed_complete_repo();
    let rules = repo.path().join(".agent/config/rules.yml");
    fs::write(
        &rules,
        "version: 2\nfeatures:\n  ontology: false\nruntime:\n  token_caps:\n    skill_lean_tokens: 1200\n    tool_payload_tokens: 3000\nadvisory:\n  custom: true\n",
    )
    .expect("override rules");
    let output = run(repo.path(), &["--check-config"], Some("true"));
    assert!(output.status.success());
    let report = parse_report(&output);
    assert_eq!(report["features"]["ontology"], false);
    assert_eq!(report["features"]["senior_developer"], true);
    assert_eq!(report["token_caps"]["skill_lean_tokens"], 1200);
    assert_eq!(report["token_caps"]["tool_payload_tokens"], 3000);
    assert_eq!(report["rules_config"]["version"], 2);
    assert_eq!(report["rules_config"]["blocks"]["runtime"], "enforced");
    assert_eq!(report["rules_config"]["blocks"]["advisory"], "advisory");

    fs::write(
        &rules,
        "version: 2\nruntime:\n  token_caps:\n    tool_payload_tokens: 0\n",
    )
    .expect("write invalid rules");
    let output = run(repo.path(), &["--check-config"], Some("true"));
    assert!(!output.status.success());
    let report = parse_report(&output);
    assert_eq!(report["token_caps"]["status"], "error");
    assert!(
        report["token_caps"]["error"]["message"]
            .as_str()
            .expect("token cap error")
            .contains("runtime.token_caps.tool_payload_tokens")
    );
}

#[test]
fn senior_developer_flag_is_reported_and_invalid_values_fail() {
    let repo = seed_complete_repo();
    let rules = repo.path().join(".agent/config/rules.yml");

    fs::write(&rules, "features:\n  senior_developer: false\n").expect("write opt-out");
    let output = run(repo.path(), &["--check-config"], Some("true"));
    let report = parse_report(&output);
    assert!(output.status.success());
    assert_eq!(report["features"]["senior_developer"], false);

    fs::write(&rules, "features:\n  senior_developer: disabled\n").expect("write invalid flag");
    let output = run(repo.path(), &["--check-config", "--strict"], Some("true"));
    let report = parse_report(&output);
    assert!(!output.status.success());
    assert_eq!(report["features"]["status"], "error");
    assert!(
        report["rules_config"]["errors"]
            .as_array()
            .expect("rules errors")
            .iter()
            .any(|error| error
                .as_str()
                .is_some_and(|message| message.contains("features.senior_developer")))
    );
}

#[test]
fn strict_mode_rejects_unknown_keys_and_legacy_unnamespaced_blocks() {
    let repo = seed_complete_repo();
    let rules = repo.path().join(".agent/config/rules.yml");

    // Strict check passes on clean v2 rules
    fs::write(
        &rules,
        "version: 2\nfeatures:\n  ontology: true\nruntime:\n  token_caps:\n    skill_lean_tokens: 1500\n    tool_payload_tokens: 4000\nadvisory:\n  quality_gates:\n    coverage: 80\n",
    )
    .expect("write clean v2 rules");
    let output = run(repo.path(), &["--check-config", "--strict"], Some("true"));
    assert!(output.status.success(), "clean v2 passes strict check");

    // Strict check fails on unknown keys
    fs::write(
        &rules,
        "version: 2\nfeatures:\n  ontology: true\nunknown_section:\n  bar: 1\n",
    )
    .expect("write unknown section");
    let output = run(repo.path(), &["--check-config", "--strict"], Some("true"));
    assert!(
        !output.status.success(),
        "strict check fails on unknown key"
    );
    let report = parse_report(&output);
    assert!(
        report["rules_config"]["errors"][0]
            .as_str()
            .unwrap()
            .contains("unknown configuration key `unknown_section`")
    );
}

#[test]
fn retired_rules_warn_in_lenient_inspection_and_fail_strict_inspection() {
    let repo = seed_complete_repo();
    let rules = repo.path().join(".agent/config/rules.yml");
    fs::write(
        &rules,
        "version: 2\nfeatures:\n  ontology: false\n  jev: true\njev:\n  endpoint: https://example.invalid\nprotected_paths:\n  - .agent\n",
    )
    .expect("write stale rules");
    let before = snapshot(repo.path());
    let expected = [
        "unknown key `features.jev`",
        "unknown configuration key `jev`",
        "unknown configuration key `protected_paths`",
    ];
    let lenient = run(repo.path(), &["--check-config"], Some("true"));
    assert!(
        lenient.status.success(),
        "unknown keys only warn in non-strict mode"
    );
    let report = parse_report(&lenient);
    assert_eq!(report["features"]["status"], "ok");
    assert!(report["features"].get("jev").is_none());
    assert_eq!(
        report["rules_config"]["warnings"],
        serde_json::json!(expected)
    );
    assert_eq!(report["rules_config"]["errors"], serde_json::json!([]));

    let strict = run(repo.path(), &["--check-config", "--strict"], Some("true"));
    assert!(!strict.status.success(), "strict mode rejects retired keys");
    let report = parse_report(&strict);
    assert_eq!(report["features"]["status"], "ok");
    assert!(report["features"].get("jev").is_none());
    assert_eq!(
        report["rules_config"]["errors"],
        serde_json::json!(expected)
    );
    assert_eq!(snapshot(repo.path()), before);
}

#[test]
fn upgrade_rejects_specs_package_path() {
    let repo = seed_complete_repo();
    let bundle_dir = tempfile::tempdir().expect("create bundle dir");
    fs::create_dir_all(bundle_dir.path().join("bundle")).expect("create bundle");
    let manifest = serde_json::json!({
        "schema_version": 2,
        "bundle_version": env!("CARGO_PKG_VERSION"),
        "workspace_schema_version": "2",
        "supported_from": [],
        "skill_sets": [{
            "name": "core",
            "support": "supported",
            "description": "core",
            "prerequisites": "none",
            "skills": []
        }],
        "files": [{
            "path": "specs/prohibited.md",
            "sha256": "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855",
            "mode": "0644"
        }]
    });
    fs::write(
        bundle_dir.path().join("bundle/current.json"),
        manifest.to_string(),
    )
    .expect("write manifest");
    let output = run(
        repo.path(),
        &[
            "upgrade",
            "--check",
            "--bundle-dir",
            bundle_dir.path().to_str().unwrap(),
        ],
        Some("true"),
    );
    assert!(
        !output.status.success(),
        "upgrade must reject bundle declaring specs files"
    );
    assert!(String::from_utf8_lossy(&output.stderr).contains("specs"));
}

/// Initialize `root` as a git repository and add both scaffolded hooks at `mode`.
fn seed_git_hooks(root: &Path, mode: u32) {
    let ok = Command::new("git")
        .args(["init", "-q", "-b", "main"])
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .status()
        .expect("git init")
        .success();
    assert!(ok, "git init");
    let hooks = root.join(".githooks");
    fs::create_dir_all(&hooks).expect("hooks dir");
    for name in ["commit-msg", "post-merge"] {
        let path = hooks.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").expect("hook");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("hook mode");
        }
        #[cfg(not(unix))]
        let _ = mode;
    }
}

#[test]
fn inactive_hooks_are_reported_without_failing_strict_diagnostics() {
    // Issue #657: hooks are optional, so their state is advisory under --strict too.
    let repo = seed_complete_repo();
    seed_git_hooks(repo.path(), 0o755);
    let before = snapshot(repo.path());
    for args in [vec!["--check-config"], vec!["--check-config", "--strict"]] {
        let output = run(repo.path(), &args, Some("cargo test"));
        let report = parse_report(&output);
        assert!(output.status.success(), "{args:?}: {report}");
        let hooks = &report["git_hooks"];
        assert_eq!(hooks["installed"], true);
        assert_eq!(hooks["active"], false);
        assert_eq!(hooks["hooks_path"], Value::Null);
        let message = hooks["warnings"][0]["message"].as_str().expect("warning");
        assert!(message.contains("core.hooksPath is not set"), "{message}");
    }
    assert_eq!(snapshot(repo.path()), before, "diagnostics change nothing");
}

#[cfg(unix)]
#[test]
fn active_hooks_report_a_non_executable_file() {
    let repo = seed_complete_repo();
    seed_git_hooks(repo.path(), 0o755);
    let ok = Command::new("git")
        .args(["config", "core.hooksPath", ".githooks"])
        .current_dir(repo.path())
        .status()
        .expect("git config")
        .success();
    assert!(ok, "git config");
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(
            repo.path().join(".githooks/post-merge"),
            fs::Permissions::from_mode(0o644),
        )
        .expect("hook mode");
    }
    let output = run(repo.path(), &["--check-config"], Some("cargo test"));
    let report = parse_report(&output);
    assert!(output.status.success(), "{report}");
    let hooks = &report["git_hooks"];
    assert_eq!(hooks["active"], true);
    assert_eq!(hooks["hooks_path"], ".githooks");
    assert_eq!(hooks["hooks"][1]["name"], "post-merge");
    assert_eq!(hooks["hooks"][1]["executable"], false);
    assert_eq!(hooks["warnings"].as_array().expect("warnings").len(), 1);
    let warning = &hooks["warnings"][0];
    assert!(
        warning["remediation"]
            .as_str()
            .expect("remediation")
            .contains("chmod +x .githooks/post-merge")
    );
}

#[test]
fn a_workspace_without_githooks_reports_no_hook_warnings() {
    let repo = seed_complete_repo();
    let output = run(repo.path(), &["--check-config"], Some("cargo test"));
    let report = parse_report(&output);
    assert!(output.status.success(), "{report}");
    assert_eq!(report["git_hooks"]["installed"], false);
    assert_eq!(report["git_hooks"]["warnings"], serde_json::json!([]));
}

/// Write a minimal workspace manifest that records `profile`.
fn write_manifest_profile(root: &Path, profile: &str) {
    fs::write(
        root.join(".agent/workspace-manifest.yml"),
        format!(
            "manifest_version: \"3\"\nbundle_version: \"2.0.1\"\nworkspace_schema_version: \"3\"\nprofile: {profile}\nskill_sets:\n- core\nmanaged: {{}}\n"
        ),
    )
    .expect("write workspace manifest");
}

#[test]
fn matching_profiles_report_no_mismatch() {
    let repo = seed_complete_repo();
    write_manifest_profile(repo.path(), "issue-per-task");
    let output = run(
        repo.path(),
        &["--check-config", "--strict"],
        Some("cargo test"),
    );
    let report = parse_report(&output);
    assert!(output.status.success(), "{report}");
    let profile = &report["profile"];
    assert_eq!(profile["status"], "ok");
    assert_eq!(profile["active"], "issue-per-task");
    assert_eq!(profile["manifest"], "issue-per-task");
    assert_eq!(profile["stale_files"], serde_json::json!([]));
    assert_eq!(profile["warning"], Value::Null);
}

#[test]
fn a_workspace_without_a_manifest_has_nothing_to_compare() {
    let repo = seed_complete_repo();
    let output = run(
        repo.path(),
        &["--check-config", "--strict"],
        Some("cargo test"),
    );
    let report = parse_report(&output);
    assert!(output.status.success(), "{report}");
    assert_eq!(report["profile"]["status"], "ok");
    assert_eq!(report["profile"]["active"], "issue-per-task");
    assert_eq!(report["profile"]["manifest"], Value::Null);
}

#[test]
fn a_profile_mismatch_warns_by_default_and_fails_under_strict() {
    // Issue #680: profile.yml says issue-per-task, the manifest records generic.
    let repo = seed_complete_repo();
    write_manifest_profile(repo.path(), "generic");
    let before = snapshot(repo.path());

    let output = run(repo.path(), &["--check-config"], Some("cargo test"));
    let report = parse_report(&output);
    assert!(output.status.success(), "a mismatch only warns: {report}");
    let profile = &report["profile"];
    assert_eq!(profile["status"], "ok");
    assert_eq!(profile["active"], "issue-per-task");
    assert_eq!(profile["manifest"], "generic");
    let stale: Vec<&str> = profile["stale_files"]
        .as_array()
        .expect("stale files")
        .iter()
        .map(|path| path.as_str().expect("path"))
        .collect();
    assert!(stale.contains(&".githooks/commit-msg"), "{stale:?}");
    assert!(stale.contains(&"AGENTS.md"), "{stale:?}");
    let message = profile["warning"]["message"].as_str().expect("warning");
    assert!(message.contains("`issue-per-task`"), "{message}");
    assert!(message.contains("`generic`"), "{message}");
    assert!(
        profile["warning"]["remediation"]
            .as_str()
            .expect("remediation")
            .contains("truenorth-mcp upgrade --check")
    );

    let output = run(
        repo.path(),
        &["--check-config", "--strict"],
        Some("cargo test"),
    );
    let report = parse_report(&output);
    assert!(
        !output.status.success(),
        "--strict fails a mismatch: {report}"
    );
    assert_eq!(report["profile"]["status"], "error");
    assert_eq!(report["profile"]["warning"], Value::Null);
    assert!(
        report["profile"]["error"]["message"]
            .as_str()
            .expect("error")
            .contains("`generic`")
    );
    assert_eq!(snapshot(repo.path()), before, "diagnostics change nothing");
}

#[test]
fn an_unknown_profile_name_fails_the_check() {
    let repo = seed_complete_repo();
    fs::write(repo.path().join(".agent/profile.yml"), "profile: sprint\n").expect("profile");
    let output = run(repo.path(), &["--check-config"], Some("cargo test"));
    let report = parse_report(&output);
    assert!(!output.status.success(), "{report}");
    assert_eq!(report["profile"]["status"], "error");
    assert_eq!(report["profile"]["active"], Value::Null);
    assert!(
        report["profile"]["error"]["message"]
            .as_str()
            .expect("error")
            .contains("sprint")
    );
}

#[test]
fn a_failed_check_is_named_in_failed_checks_and_on_stderr() {
    // Issue #652: in CI, a missing verify command must not look like a layout failure.
    let repo = seed_complete_repo();
    let output = run(repo.path(), &["--check-config", "--strict"], None);
    let report = parse_report(&output);
    assert!(!output.status.success());
    assert_eq!(report["failed_checks"], serde_json::json!(["verify_gate"]));
    let message = report["verify_gate"]["error"]["message"]
        .as_str()
        .expect("gate message");
    assert!(
        message.contains("TRUENORTH_VERIFY_CMD is not set"),
        "{message}"
    );
    let remediation = report["verify_gate"]["error"]["remediation"]
        .as_str()
        .expect("gate remediation");
    assert!(remediation.contains("CI"), "{remediation}");
    let stderr = String::from_utf8(output.stderr).expect("stderr is UTF-8");
    assert!(stderr.contains("verify_gate"), "{stderr}");
    assert!(stderr.contains("TRUENORTH_VERIFY_CMD"), "{stderr}");
}

#[test]
fn a_ready_report_has_no_failed_checks_and_no_stderr() {
    let repo = seed_complete_repo();
    let output = run(repo.path(), &["--check-config"], Some("cargo test"));
    let report = parse_report(&output);
    assert!(output.status.success(), "{report}");
    assert_eq!(report["failed_checks"], serde_json::json!([]));
    assert!(
        output.stderr.is_empty(),
        "a ready report prints nothing on stderr"
    );
}

/// Run `git` in `root` with no global or system config and a fixed identity.
fn fixture_git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "user.email=t@e.st", "-c", "user.name=T"])
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .expect("run git");
    assert!(output.status.success(), "git {args:?}");
    String::from_utf8(output.stdout)
        .expect("utf-8")
        .trim()
        .to_string()
}

/// Write `.agent/config/gates.yml`, then commit the whole fixture. Returns `HEAD`.
fn commit_gates(root: &Path, body: &str) -> String {
    fs::write(root.join(".agent/config/gates.yml"), body).expect("gates file");
    fixture_git(root, &["init", "-q", "-b", "main"]);
    fixture_git(root, &["add", "-A"]);
    fixture_git(root, &["commit", "-q", "-m", "chore: gates"]);
    fixture_git(root, &["rev-parse", "HEAD"])
}

#[test]
fn a_committed_gates_file_configures_the_verify_gate_without_an_override() {
    // Issue #692: the committed file is enough; CI and clients need no variable.
    let repo = seed_complete_repo();
    let head = commit_gates(repo.path(), "version: 1\nverify: cargo test --locked\n");
    let output = run(repo.path(), &["--check-config", "--strict"], None);
    let report = parse_report(&output);
    assert!(output.status.success(), "{report}");
    let gate = &report["verify_gate"];
    assert_eq!(gate["status"], "ok");
    assert_eq!(gate["configured"], true);
    assert_eq!(gate["source"], "repository");
    assert_eq!(gate["config_commit"], head);
    assert_eq!(gate["uncommitted_changes"], false);
    assert_eq!(report["test_command"]["configured"], false);
    assert!(
        !String::from_utf8(output.stdout)
            .expect("stdout")
            .contains("cargo test --locked"),
        "the command is never printed"
    );
}

#[test]
fn an_environment_override_is_reported_as_the_source() {
    let repo = seed_complete_repo();
    commit_gates(
        repo.path(),
        "version: 1\nverify: cargo test --locked\ntest: cargo test --locked {name}\n",
    );
    let output = run(repo.path(), &["--check-config"], Some("make check"));
    let report = parse_report(&output);
    assert!(output.status.success(), "{report}");
    assert_eq!(report["verify_gate"]["source"], "environment");
    assert_eq!(report["verify_gate"]["config_commit"], Value::Null);
    assert_eq!(report["test_command"]["configured"], true);
    assert_eq!(report["test_command"]["source"], "repository");
}

#[test]
fn an_uncommitted_gates_edit_is_flagged_and_does_not_apply() {
    let repo = seed_complete_repo();
    commit_gates(repo.path(), "version: 1\nverify: cargo test --locked\n");
    fs::write(
        repo.path().join(".agent/config/gates.yml"),
        "version: 1\nverify: \"true\"\n",
    )
    .expect("edit gates file");
    let output = run(repo.path(), &["--check-config"], None);
    let report = parse_report(&output);
    assert!(output.status.success(), "{report}");
    assert_eq!(report["verify_gate"]["uncommitted_changes"], true);
    let warning = report["verify_gate"]["warning"]["message"]
        .as_str()
        .expect("warning");
    assert!(warning.contains("not committed"), "{warning}");
}

#[test]
fn an_invalid_committed_gates_file_fails_the_verify_gate() {
    let repo = seed_complete_repo();
    commit_gates(repo.path(), "version: 9\nverify: cargo test\n");
    let output = run(repo.path(), &["--check-config"], None);
    let report = parse_report(&output);
    assert!(!output.status.success(), "{report}");
    assert_eq!(report["failed_checks"], serde_json::json!(["verify_gate"]));
    let message = report["verify_gate"]["error"]["message"]
        .as_str()
        .expect("message");
    assert!(message.contains(".agent/config/gates.yml"), "{message}");
    assert!(message.contains("version"), "{message}");
}

#[test]
fn a_missing_verify_command_names_the_gates_file_first() {
    let repo = seed_complete_repo();
    let output = run(repo.path(), &["--check-config"], None);
    let report = parse_report(&output);
    let remediation = report["verify_gate"]["error"]["remediation"]
        .as_str()
        .expect("remediation");
    let file = remediation
        .find(".agent/config/gates.yml")
        .expect("names the file");
    let variable = remediation
        .find("TRUENORTH_VERIFY_CMD")
        .expect("names the override");
    assert!(file < variable, "{remediation}");
}
