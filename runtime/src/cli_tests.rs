//! Unit tests for command-line parsing.

use super::*;

#[test]
fn no_arguments_starts_the_mcp_server() {
    assert_eq!(parse_args([]).expect("parse arguments"), Mode::Serve);
}

#[test]
fn version_argument_selects_version_mode() {
    assert_eq!(
        parse_args(["--version".to_string()]).expect("parse arguments"),
        Mode::Version
    );
}

#[test]
fn check_config_argument_selects_diagnostics_mode() {
    assert_eq!(
        parse_args(["--check-config".to_string()]).expect("parse arguments"),
        Mode::CheckConfig { strict: false }
    );
    assert_eq!(
        parse_args(["--check-config".to_string(), "--strict".to_string()])
            .expect("parse arguments"),
        Mode::CheckConfig { strict: true }
    );
}

#[test]
fn init_requires_a_package_bundle_and_accepts_profile_in_any_option_order() {
    assert_eq!(
        parse_args([
            "init".to_string(),
            "--profile".to_string(),
            "generic".to_string(),
            "--bundle-dir".to_string(),
            "/tmp/package".to_string(),
        ])
        .expect("parse init"),
        Mode::Init {
            profile: Some("generic".to_string()),
            bundle_dir: PathBuf::from("/tmp/package"),
            skill_sets: Vec::new(),
            harnesses: Vec::new(),
        }
    );
    assert_eq!(
        parse_args([
            "init".to_string(),
            "--bundle-dir".to_string(),
            "/tmp/package".to_string(),
        ])
        .expect("parse init"),
        Mode::Init {
            profile: None,
            bundle_dir: PathBuf::from("/tmp/package"),
            skill_sets: Vec::new(),
            harnesses: Vec::new(),
        }
    );
}

#[test]
fn init_rejects_missing_duplicate_and_unknown_options() {
    for args in [
        vec!["init".to_string()],
        vec!["init".to_string(), "--bundle-dir".to_string()],
        vec![
            "init".to_string(),
            "--bundle-dir".to_string(),
            "one".to_string(),
            "--bundle-dir".to_string(),
            "two".to_string(),
        ],
        vec![
            "init".to_string(),
            "--unknown".to_string(),
            "value".to_string(),
        ],
    ] {
        assert_eq!(
            parse_args(args).expect_err("must reject invalid init"),
            USAGE
        );
    }
}

#[test]
fn upgrade_accepts_check_and_requires_the_package_bundle() {
    assert_eq!(
        parse_args([
            "upgrade".to_string(),
            "--check".to_string(),
            "--bundle-dir".to_string(),
            "/tmp/package".to_string(),
        ])
        .expect("parse upgrade"),
        Mode::Upgrade {
            check: true,
            bundle_dir: PathBuf::from("/tmp/package"),
            add_skill_sets: Vec::new(),
            remove_skill_sets: Vec::new(),
        }
    );
    assert_eq!(
        parse_args([
            "upgrade".to_string(),
            "--bundle-dir".to_string(),
            "/tmp/package".to_string(),
        ])
        .expect("parse upgrade"),
        Mode::Upgrade {
            check: false,
            bundle_dir: PathBuf::from("/tmp/package"),
            add_skill_sets: Vec::new(),
            remove_skill_sets: Vec::new(),
        }
    );
    assert!(parse_args(["upgrade".to_string(), "--check".to_string()]).is_err());
}

#[test]
fn skill_set_options_are_repeatable_and_catalog_is_read_only() {
    assert_eq!(
        parse_args([
            "init".to_string(),
            "--bundle-dir".to_string(),
            "/tmp/package".to_string(),
            "--skill-set".to_string(),
            "visual".to_string(),
            "--skill-set".to_string(),
            "integrations".to_string(),
        ])
        .expect("parse init skill sets"),
        Mode::Init {
            profile: None,
            bundle_dir: PathBuf::from("/tmp/package"),
            skill_sets: vec!["visual".to_string(), "integrations".to_string()],
            harnesses: Vec::new(),
        }
    );
    assert_eq!(
        parse_args([
            "upgrade".to_string(),
            "--bundle-dir".to_string(),
            "/tmp/package".to_string(),
            "--add-skill-set".to_string(),
            "visual".to_string(),
            "--remove-skill-set".to_string(),
            "integrations".to_string(),
        ])
        .expect("parse upgrade skill sets"),
        Mode::Upgrade {
            check: false,
            bundle_dir: PathBuf::from("/tmp/package"),
            add_skill_sets: vec!["visual".to_string()],
            remove_skill_sets: vec!["integrations".to_string()],
        }
    );
    assert_eq!(
        parse_args([
            "skills".to_string(),
            "list".to_string(),
            "--bundle-dir".to_string(),
            "/tmp/package".to_string(),
        ])
        .expect("parse skills list"),
        Mode::SkillsList {
            bundle_dir: PathBuf::from("/tmp/package"),
        }
    );
}

#[test]
fn removed_guard_forms_return_normal_unknown_command_usage() {
    for args in [
        vec!["guard"],
        vec!["guard", "--staged"],
        vec!["guard", "--range", "base..head"],
    ] {
        assert_eq!(
            parse_args(args.into_iter().map(str::to_string)).expect_err("guard is retired"),
            USAGE
        );
    }
}

#[test]
fn unsupported_or_combined_arguments_return_usage() {
    let error = parse_args(["--version".to_string(), "--check-config".to_string()])
        .expect_err("must reject combined arguments");
    assert_eq!(error, USAGE);
}
#[test]
fn check_commit_takes_an_optional_message_file() {
    assert_eq!(
        parse_args(["check-commit".to_string()]).expect("parse check-commit"),
        Mode::CheckCommit { message_file: None }
    );
    assert_eq!(
        parse_args([
            "check-commit".to_string(),
            ".git/COMMIT_EDITMSG".to_string()
        ])
        .expect("parse check-commit"),
        Mode::CheckCommit {
            message_file: Some(PathBuf::from(".git/COMMIT_EDITMSG")),
        }
    );
    assert!(parse_args(["check-commit".to_string(), "--strict".to_string()]).is_err());
    assert!(parse_args(["check-commit".to_string(), "a".to_string(), "b".to_string()]).is_err());
}
#[test]
fn check_edit_takes_paths_or_a_harness_payload() {
    let args = |list: &[&str]| parse_args(list.iter().map(|arg| (*arg).to_string()));
    assert_eq!(
        args(&["check-edit", "src/a.rs", "tests/b.rs"]).expect("paths"),
        Mode::CheckEdit {
            input: EditInput::Paths(vec!["src/a.rs".to_string(), "tests/b.rs".to_string()]),
        }
    );
    assert_eq!(
        args(&["check-edit", "--payload", "claude-code"]).expect("payload"),
        Mode::CheckEdit {
            input: EditInput::Payload(edit_payload::Harness::ClaudeCode),
        }
    );
    let unknown = args(&["check-edit", "--payload", "cursor"]).expect_err("unknown harness");
    assert!(unknown.contains("oh-my-pi"), "{unknown}");
    assert!(args(&["check-edit"]).is_err(), "a path is required");
    assert!(args(&["check-edit", "--payload"]).is_err());
    assert!(args(&["check-edit", "a.rs", "--strict"]).is_err());
}
#[test]
fn adapters_print_names_one_harness() {
    let args = |list: &[&str]| parse_args(list.iter().map(|arg| (*arg).to_string()));
    assert_eq!(
        args(&["adapters", "print", "opencode"]).expect("print"),
        Mode::AdaptersPrint {
            harness: edit_payload::Harness::OpenCode,
        }
    );
    assert!(args(&["adapters", "print", "cursor"]).is_err());
    assert!(args(&["adapters", "print"]).is_err());
}
#[test]
fn adapters_install_takes_check_and_harnesses() {
    let args = |list: &[&str]| parse_args(list.iter().map(|arg| (*arg).to_string()));
    assert_eq!(
        args(&["adapters", "install", "--check", "pi", "codex"]).expect("install"),
        Mode::AdaptersInstall {
            check: true,
            harnesses: vec![edit_payload::Harness::Pi, edit_payload::Harness::Codex],
        }
    );
    assert_eq!(
        args(&["adapters", "install", "opencode"]).expect("install"),
        Mode::AdaptersInstall {
            check: false,
            harnesses: vec![edit_payload::Harness::OpenCode],
        }
    );
    assert!(args(&["adapters", "install"]).is_err());
    assert!(args(&["adapters", "install", "--check"]).is_err());
    assert!(args(&["adapters", "install", "cursor"]).is_err());
}
#[test]
fn init_accepts_repeated_harnesses() {
    let args = |list: &[&str]| parse_args(list.iter().map(|arg| (*arg).to_string()));
    assert_eq!(
        args(&[
            "init",
            "--bundle-dir",
            "/tmp/p",
            "--harness",
            "claude-code",
            "--harness",
            "pi"
        ])
        .expect("init"),
        Mode::Init {
            profile: None,
            bundle_dir: PathBuf::from("/tmp/p"),
            skill_sets: Vec::new(),
            harnesses: vec![edit_payload::Harness::ClaudeCode, edit_payload::Harness::Pi],
        }
    );
    assert!(args(&["init", "--bundle-dir", "/tmp/p", "--harness", "cursor"]).is_err());
}
