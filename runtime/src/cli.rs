//! Command-line diagnostics and bootstrap modes for the native runtime.
//!
//! The MCP server owns standard output when it runs normally. Explicit CLI modes return before
//! transport or watcher startup, so their output is safe for shell use. `init` is the one
//! intentional mutating mode: it seeds a fresh language-agnostic workspace from an explicit,
//! versioned skills bundle.

use std::path::PathBuf;
use std::process::ExitCode;

use serde::Serialize;

use truenorth_mcp::config;
use truenorth_mcp::engine::agent_ws::read_layout;
use truenorth_mcp::engine::backlog;
use truenorth_mcp::engine::cockpit_json_migration::analyze as analyze_cockpit_json_migration;
use truenorth_mcp::engine::cockpit_json_transaction;
use truenorth_mcp::engine::commit_check;
use truenorth_mcp::engine::features;
use truenorth_mcp::engine::gates_config::{
    self, CommandSource, GateKind, GatesError, ResolvedCommand,
};
use truenorth_mcp::engine::git_hooks;
use truenorth_mcp::engine::mutation::acquire_worktree_lease;
use truenorth_mcp::engine::profile;
use truenorth_mcp::engine::workspace_upgrade::bundle::PackageBundle;
use truenorth_mcp::engine::workspace_upgrade::manifest::WorkspaceManifest;
use truenorth_mcp::engine::{adapters, edit_check, edit_payload};
use truenorth_mcp::tools::scaffold::{
    apply_workspace_upgrade, bootstrap_project, plan_workspace_upgrade, profile_templated_paths,
};

const USAGE: &str = "usage: truenorth-mcp [--version | --check-config [--strict] | init --bundle-dir <path> [--profile <name>] [--skill-set <name>]... [--harness <name>]... | upgrade [--check] --bundle-dir <path> [--add-skill-set <name>]... [--remove-skill-set <name>]... | migrate-cockpit-json (--check | --resume | --rollback) | skills list --bundle-dir <path> | check-commit [<message-file>] | check-edit (--payload <harness> | <path>...) | adapters print <harness> | adapters install [--check] <harness>...]";

/// The operation requested by the process arguments.
#[derive(Debug, PartialEq, Eq)]
pub enum Mode {
    /// Start the stdio MCP server.
    Serve,
    /// Print the compiled package version.
    Version,
    /// Report the read-only configuration diagnostics.
    CheckConfig {
        /// Enforce strict configuration schema with no unknown or deprecated keys.
        strict: bool,
    },
    /// Seed a fresh project from an explicit package bundle before MCP startup.
    Init {
        /// Optional methodology profile.
        profile: Option<String>,
        /// Root of the installed package, containing `bundle/` and `skills/`.
        bundle_dir: PathBuf,
        /// Optional skill sets. Core is always selected.
        skill_sets: Vec<String>,
        /// Harnesses whose edit-check adapters to install after seeding.
        harnesses: Vec<edit_payload::Harness>,
    },
    /// Plan or apply a workspace upgrade from the installed package bundle.
    Upgrade {
        /// Report the plan without mutation.
        check: bool,
        /// Root of the installed package, containing `bundle/` and `skills/`.
        bundle_dir: PathBuf,
        /// Skill sets to select.
        add_skill_sets: Vec<String>,
        /// Skill sets to deselect.
        remove_skill_sets: Vec<String>,
    },
    /// Analyze the explicit cockpit JSON migration without changing disk.
    MigrateCockpitJsonCheck,
    /// Resume a previously staged cockpit JSON migration.
    MigrateCockpitJsonResume,
    /// Roll back a previously staged cockpit JSON migration.
    MigrateCockpitJsonRollback,
    /// Print the package skill-set catalog.
    SkillsList {
        /// Root of the installed package, containing `bundle/` and `skills/`.
        bundle_dir: PathBuf,
    },
    /// Check the staged commit against the commit evidence rule (issue #695).
    CheckCommit {
        /// The commit message file Git passes to the `commit-msg` hook.
        message_file: Option<PathBuf>,
    },
    /// Check a file edit against the edit rule (issue #695).
    CheckEdit {
        /// What to check: explicit paths, or a harness payload on stdin.
        input: EditInput,
    },
    /// Print a harness adapter for the edit check (issue #695).
    AdaptersPrint {
        /// The harness to print the adapter for.
        harness: edit_payload::Harness,
    },
    /// Install harness adapters for the edit check (issue #695, ADR-0022).
    AdaptersInstall {
        /// Report the plan without writing.
        check: bool,
        /// The harnesses to install adapters for.
        harnesses: Vec<edit_payload::Harness>,
    },
}

/// The input of `check-edit`.
#[derive(Debug, PartialEq, Eq)]
pub enum EditInput {
    /// Paths from the command line, relative to the current directory.
    Paths(Vec<String>),
    /// A harness's pre-edit hook payload on stdin.
    Payload(edit_payload::Harness),
}

/// Parse the supported command-line modes.
pub fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Mode, String> {
    let args: Vec<String> = args.into_iter().collect();
    match args.as_slice() {
        [] => Ok(Mode::Serve),
        [flag] if flag == "--version" => Ok(Mode::Version),
        [flag] if flag == "--check-config" => Ok(Mode::CheckConfig { strict: false }),
        [flag, opt] if flag == "--check-config" && opt == "--strict" => {
            Ok(Mode::CheckConfig { strict: true })
        }
        [command, rest @ ..] if command == "init" => parse_init(rest),
        [command, rest @ ..] if command == "upgrade" => parse_upgrade(rest),
        [command, option] if command == "migrate-cockpit-json" && option == "--check" => {
            Ok(Mode::MigrateCockpitJsonCheck)
        }
        [command, option] if command == "migrate-cockpit-json" && option == "--resume" => {
            Ok(Mode::MigrateCockpitJsonResume)
        }
        [command, option] if command == "migrate-cockpit-json" && option == "--rollback" => {
            Ok(Mode::MigrateCockpitJsonRollback)
        }
        [skills, list, rest @ ..] if skills == "skills" && list == "list" => {
            parse_skills_list(rest)
        }
        [command] if command == "check-commit" => Ok(Mode::CheckCommit { message_file: None }),
        [command, flag, harness] if command == "check-edit" && flag == "--payload" => {
            parse_harness(harness).map(|harness| Mode::CheckEdit {
                input: EditInput::Payload(harness),
            })
        }
        [command, print, harness] if command == "adapters" && print == "print" => {
            parse_harness(harness).map(|harness| Mode::AdaptersPrint { harness })
        }
        [command, install, rest @ ..] if command == "adapters" && install == "install" => {
            let (check, names) = match rest {
                [flag, names @ ..] if flag == "--check" => (true, names),
                names => (false, names),
            };
            if names.is_empty() {
                return Err(USAGE.to_string());
            }
            let harnesses = names
                .iter()
                .map(|name| parse_harness(name))
                .collect::<Result<_, _>>()?;
            Ok(Mode::AdaptersInstall { check, harnesses })
        }
        [command, paths @ ..]
            if command == "check-edit"
                && !paths.is_empty()
                && paths.iter().all(|path| !path.starts_with('-')) =>
        {
            Ok(Mode::CheckEdit {
                input: EditInput::Paths(paths.to_vec()),
            })
        }
        [command, file] if command == "check-commit" && !file.starts_with('-') => {
            Ok(Mode::CheckCommit {
                message_file: Some(PathBuf::from(file)),
            })
        }
        _ => Err(USAGE.to_string()),
    }
}

/// Print the package version without reading the workspace.
pub fn print_version() {
    println!("{}", env!("CARGO_PKG_VERSION"));
}

/// Seed the current directory from a versioned package bundle without starting MCP.
///
/// With `harnesses`, the adapters are planned before seeding, so a conflicting target fails
/// initialization before anything is written, and installed after seeding succeeds.
pub fn init(
    profile: Option<String>,
    skill_sets: Vec<String>,
    harnesses: Vec<edit_payload::Harness>,
    bundle_dir: PathBuf,
) -> ExitCode {
    let repo_root = match std::env::current_dir() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("truenorth-mcp: could not resolve the current directory: {error}");
            return ExitCode::FAILURE;
        }
    };
    let plans = match plan_adapters(&repo_root, &harnesses) {
        Ok(plans) => plans,
        Err(code) => return code,
    };
    match bootstrap_project(&repo_root, profile.as_deref(), &bundle_dir, &skill_sets) {
        Ok(mut result) => {
            if !plans.is_empty() {
                if let Err(error) = adapters::apply_install(&repo_root, &plans) {
                    eprintln!(
                        "truenorth-mcp: the project was initialized, but the adapters were not installed: {error}. Run `truenorth-mcp adapters install` to retry."
                    );
                    return ExitCode::FAILURE;
                }
                result["adapters"] = serde_json::json!(plans);
            }
            println!("{result}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("truenorth-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Parse the bootstrap command without accepting ambiguous or repeated options.
fn parse_init(args: &[String]) -> Result<Mode, String> {
    let mut profile = None;
    let mut bundle_dir = None;
    let mut skill_sets = Vec::new();
    let mut harnesses = Vec::new();
    let mut index = 0;
    while index < args.len() {
        let Some(value) = args.get(index + 1) else {
            return Err(USAGE.to_string());
        };
        match args[index].as_str() {
            "--profile" if profile.is_none() => profile = Some(value.clone()),
            "--bundle-dir" if bundle_dir.is_none() => bundle_dir = Some(PathBuf::from(value)),
            "--skill-set" => skill_sets.push(value.clone()),
            "--harness" => harnesses.push(parse_harness(value)?),
            _ => return Err(USAGE.to_string()),
        }
        index += 2;
    }
    let Some(bundle_dir) = bundle_dir else {
        return Err(USAGE.to_string());
    };
    Ok(Mode::Init {
        profile,
        bundle_dir,
        skill_sets,
        harnesses,
    })
}

fn parse_upgrade(args: &[String]) -> Result<Mode, String> {
    let mut check = false;
    let mut bundle_dir = None;
    let mut add_skill_sets = Vec::new();
    let mut remove_skill_sets = Vec::new();
    let mut index = 0;
    while index < args.len() {
        match args[index].as_str() {
            "--check" if !check => {
                check = true;
                index += 1;
            }
            "--bundle-dir" if bundle_dir.is_none() => {
                let Some(value) = args.get(index + 1) else {
                    return Err(USAGE.to_string());
                };
                bundle_dir = Some(PathBuf::from(value));
                index += 2;
            }
            "--add-skill-set" | "--remove-skill-set" => {
                let Some(value) = args.get(index + 1) else {
                    return Err(USAGE.to_string());
                };
                if args[index] == "--add-skill-set" {
                    add_skill_sets.push(value.clone());
                } else {
                    remove_skill_sets.push(value.clone());
                }
                index += 2;
            }
            _ => return Err(USAGE.to_string()),
        }
    }
    let Some(bundle_dir) = bundle_dir else {
        return Err(USAGE.to_string());
    };
    Ok(Mode::Upgrade {
        check,
        bundle_dir,
        add_skill_sets,
        remove_skill_sets,
    })
}

pub fn upgrade(
    check: bool,
    bundle_dir: PathBuf,
    add_skill_sets: Vec<String>,
    remove_skill_sets: Vec<String>,
) -> ExitCode {
    let repo_root = match std::env::current_dir() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("truenorth-mcp: could not resolve the current directory: {error}");
            return ExitCode::FAILURE;
        }
    };
    let result = if check {
        plan_workspace_upgrade(&repo_root, &bundle_dir, &add_skill_sets, &remove_skill_sets)
    } else {
        apply_workspace_upgrade(&repo_root, &bundle_dir, &add_skill_sets, &remove_skill_sets)
    };
    match result {
        Ok(plan) => match serde_json::to_string(&plan) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("truenorth-mcp: could not serialize the upgrade plan: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("truenorth-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Analyze the explicit cockpit JSON migration without changing disk.
pub fn migrate_cockpit_json_check() -> ExitCode {
    let repo_root = match std::env::current_dir() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("truenorth-mcp: could not resolve the current directory: {error}");
            return ExitCode::FAILURE;
        }
    };
    match analyze_cockpit_json_migration(&repo_root) {
        Ok(plan) => match serde_json::to_string(&plan) {
            Ok(plan) => {
                println!("{plan}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("truenorth-mcp: could not serialize the migration plan: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("truenorth-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

pub fn recover_cockpit_json_migration(rollback: bool) -> ExitCode {
    let root = match std::env::current_dir() {
        Ok(root) => root,
        Err(error) => {
            eprintln!("truenorth-mcp: could not resolve the current directory: {error}");
            return ExitCode::FAILURE;
        }
    };
    let _lease = match acquire_worktree_lease(&root) {
        Ok(lease) => lease,
        Err(error) => {
            eprintln!("truenorth-mcp: {error}");
            return ExitCode::FAILURE;
        }
    };
    let result = if rollback {
        cockpit_json_transaction::rollback(&root)
    } else {
        cockpit_json_transaction::resume(&root)
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("truenorth-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

fn parse_harness(name: &str) -> Result<edit_payload::Harness, String> {
    edit_payload::Harness::parse(name).ok_or_else(|| {
        let names: Vec<&str> = edit_payload::Harness::ALL
            .iter()
            .map(|harness| harness.name())
            .collect();
        format!("unknown harness `{name}`; use one of {}", names.join(", "))
    })
}

fn parse_skills_list(args: &[String]) -> Result<Mode, String> {
    match args {
        [flag, path] if flag == "--bundle-dir" => Ok(Mode::SkillsList {
            bundle_dir: PathBuf::from(path),
        }),
        _ => Err(USAGE.to_string()),
    }
}

pub fn list_skills(bundle_dir: PathBuf) -> ExitCode {
    match PackageBundle::load(&bundle_dir) {
        Ok(bundle) => match serde_json::to_string(&bundle.manifest.skill_sets) {
            Ok(json) => {
                println!("{json}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("truenorth-mcp: could not serialize the skill catalog: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("truenorth-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

/// The `check-commit` exit status for a blocked or uncheckable commit.
pub const CHECK_COMMIT_BLOCKED: u8 = 2;

/// Check the staged commit in the current directory against the commit evidence rule.
///
/// Exits 0 when the commit may proceed and [`CHECK_COMMIT_BLOCKED`] when it is blocked or
/// cannot be checked. The block message goes to stderr, so Git shows it when the
/// `commit-msg` hook fails. A usage error exits 1, which is how a binary older than this
/// mode answers, so the hook can tell a block from a version skew.
pub fn check_commit(message_file: Option<PathBuf>) -> ExitCode {
    let blocked = ExitCode::from(CHECK_COMMIT_BLOCKED);
    let repo_root = match std::env::current_dir() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("truenorth-mcp: could not resolve the current directory: {error}");
            return blocked;
        }
    };
    let message = match message_file.map(std::fs::read_to_string).transpose() {
        Ok(message) => message,
        Err(error) => {
            eprintln!("truenorth-mcp: could not read the commit message: {error}");
            return blocked;
        }
    };
    match commit_check::check(&repo_root, message.as_deref()) {
        Ok(commit_check::Verdict::Allowed(_)) => ExitCode::SUCCESS,
        Ok(commit_check::Verdict::Blocked(reason)) => {
            eprintln!("truenorth-mcp: commit blocked: {reason}");
            blocked
        }
        Err(error) => {
            eprintln!("truenorth-mcp: could not check the commit: {error}");
            blocked
        }
    }
}

/// The `check-edit` exit status for a blocked or uncheckable edit. Claude Code and Codex
/// treat exit 2 as a block and any other failure as a hook error that lets the call run.
pub const CHECK_EDIT_BLOCKED: u8 = 2;

/// Check a file edit against the edit rule.
///
/// The repository root is the Git top level of the current directory. Exits 0 to allow and
/// [`CHECK_EDIT_BLOCKED`] with the reason on stderr to block. A payload or state that
/// cannot be read also blocks, so an unknown payload shape is not let through unchecked.
/// For Copilot CLI, the block is also written to stdout as its deny decision, which is how
/// that harness passes a reason to the model.
pub fn check_edit(input: EditInput) -> ExitCode {
    let harness = match &input {
        EditInput::Payload(harness) => Some(*harness),
        EditInput::Paths(_) => None,
    };
    let block = |reason: String| {
        eprintln!("truenorth-mcp: edit blocked: {reason}");
        if harness == Some(edit_payload::Harness::Copilot) {
            println!(
                "{}",
                serde_json::json!({
                    "permissionDecision": "deny",
                    "permissionDecisionReason": format!("truenorth-mcp: {reason}"),
                })
            );
        }
        ExitCode::from(CHECK_EDIT_BLOCKED)
    };
    let current = match std::env::current_dir() {
        Ok(path) => path,
        Err(error) => return block(format!("could not resolve the current directory: {error}")),
    };
    let (base, paths) = match input {
        EditInput::Paths(paths) => (current.clone(), paths),
        EditInput::Payload(harness) => {
            let mut payload = String::new();
            if let Err(error) = std::io::Read::read_to_string(&mut std::io::stdin(), &mut payload) {
                return block(format!("could not read the hook payload: {error}"));
            }
            match edit_payload::parse(harness, &payload) {
                Ok(request) => (
                    request.cwd.unwrap_or_else(|| current.clone()),
                    request.paths,
                ),
                Err(error) => return block(error),
            }
        }
    };
    if paths.is_empty() {
        return ExitCode::SUCCESS;
    }
    let repo_root = git_top_level(&current).unwrap_or(current);
    match edit_check::check(&repo_root, &base, &paths) {
        Ok(edit_check::Verdict::Allowed(_)) => ExitCode::SUCCESS,
        Ok(edit_check::Verdict::Blocked(reason)) => block(reason),
        Err(error) => block(format!("could not check the edit: {error}")),
    }
}

/// Print a harness adapter to stdout and its target path to stderr, so the file can be
/// redirected into place. Nothing is written to the repository.
pub fn print_adapter(harness: edit_payload::Harness) -> ExitCode {
    let adapter = adapters::adapter(harness);
    eprintln!(
        "truenorth-mcp: save this as {} in the repository root{}.",
        adapter.target,
        if adapter.target.ends_with(".json") && harness != edit_payload::Harness::Copilot {
            ", or merge its `hooks` entry into the existing file"
        } else {
            ""
        }
    );
    print!("{}", adapter.contents);
    ExitCode::SUCCESS
}

/// Install harness adapters in the current directory (ADR-0022).
///
/// Prints the plan as JSON. With `check`, nothing is written. A conflicting target fails the
/// install before any write, so the adapters are installed together or not at all.
pub fn install_adapters(check: bool, harnesses: Vec<edit_payload::Harness>) -> ExitCode {
    let repo_root = match std::env::current_dir() {
        Ok(path) => path,
        Err(error) => {
            eprintln!("truenorth-mcp: could not resolve the current directory: {error}");
            return ExitCode::FAILURE;
        }
    };
    let plans = match plan_adapters(&repo_root, &harnesses) {
        Ok(plans) => plans,
        Err(code) => return code,
    };
    if !check {
        if let Err(error) = adapters::apply_install(&repo_root, &plans) {
            eprintln!("truenorth-mcp: {error}");
            return ExitCode::FAILURE;
        }
    }
    println!(
        "{}",
        serde_json::json!({ "check": check, "adapters": plans })
    );
    ExitCode::SUCCESS
}

/// Plan the adapters, or report each conflict on stderr and return the failure code.
fn plan_adapters(
    repo_root: &std::path::Path,
    harnesses: &[edit_payload::Harness],
) -> Result<Vec<adapters::InstallPlan>, ExitCode> {
    let plans = adapters::plan_install(repo_root, harnesses).map_err(|error| {
        eprintln!("truenorth-mcp: {error}");
        ExitCode::FAILURE
    })?;
    let conflicts: Vec<&adapters::InstallPlan> = plans
        .iter()
        .filter(|plan| plan.action == adapters::InstallAction::Conflict)
        .collect();
    if conflicts.is_empty() {
        return Ok(plans);
    }
    for plan in conflicts {
        eprintln!(
            "truenorth-mcp: {} adapter not installed: {} {}",
            plan.harness,
            plan.target,
            plan.reason.as_deref().unwrap_or("conflicts")
        );
    }
    eprintln!(
        "truenorth-mcp: no adapter was installed. Resolve the conflicts, then run the install again."
    );
    Err(ExitCode::FAILURE)
}

/// The Git top level of `dir`, or `None` outside a work tree.
fn git_top_level(dir: &std::path::Path) -> Option<PathBuf> {
    let output = std::process::Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .current_dir(dir)
        .output()
        .ok()?;
    let text = String::from_utf8(output.stdout).ok()?;
    (output.status.success() && !text.trim().is_empty()).then(|| PathBuf::from(text.trim()))
}

/// Inspect the configuration without starting the server or running a gate command.
pub fn check_config(strict: bool) -> ExitCode {
    let report = DiagnosticReport::collect(strict);
    println!(
        "{}",
        serde_json::to_string(&report).expect("diagnostic report serializes")
    );

    if report.ready() {
        ExitCode::SUCCESS
    } else {
        // Name the failed sections on stderr, so a CI log shows the cause without the JSON
        // being read (issue #652). Each named section carries its own remediation.
        eprintln!(
            "truenorth-mcp: --check-config failed: {}. Each named section in the report gives its fix.",
            report.failed_checks.join(", ")
        );
        for (name, message) in report.failure_messages() {
            eprintln!("truenorth-mcp: {name}: {message}");
        }
        ExitCode::FAILURE
    }
}

#[derive(Debug, Serialize)]
struct DiagnosticReport {
    package: PackageReport,
    platform: PlatformReport,
    repository_root: RepositoryRootReport,
    layout: CheckReport,
    profile: ProfileReport,
    backlog: CheckReport,
    features: FeaturesReport,
    token_caps: TokenCapsReport,
    verify_gate: VerifyGateReport,
    /// Advisory: the TDD test template. It never affects readiness.
    test_command: TestCommandReport,
    rules_config: Option<truenorth_mcp::config::rules_schema::RulesConfigInspection>,
    /// The names of the sections that fail the check, in report order (issue #652).
    failed_checks: Vec<&'static str>,
    /// Advisory only: hooks are optional enforcement, so this never affects readiness.
    git_hooks: Option<git_hooks::GitHooksInspection>,
}

impl DiagnosticReport {
    fn collect(strict: bool) -> Self {
        let root = config::get_repo_root();
        let verify_gate = VerifyGateReport::collect(root.as_deref().ok());
        let test_command = TestCommandReport::collect(root.as_deref().ok());

        match root {
            Ok(path) => {
                let rules_inspection = rules_config_report(&path, strict);
                Self {
                    package: PackageReport::current(),
                    platform: PlatformReport::current(),
                    repository_root: RepositoryRootReport::ok(path.clone()),
                    layout: layout_report(&path),
                    profile: profile_report(&path, strict),
                    backlog: backlog_report(&path),
                    features: features_report(&path),
                    token_caps: token_caps_report(&path),
                    verify_gate,
                    test_command,
                    rules_config: Some(rules_inspection),
                    failed_checks: Vec::new(),
                    git_hooks: Some(git_hooks::inspect(&path)),
                }
                .with_failed_checks()
            }
            Err(error) => Self {
                package: PackageReport::current(),
                platform: PlatformReport::current(),
                repository_root: RepositoryRootReport::error(error.to_string()),
                layout: CheckReport::skipped("repository root could not be resolved"),
                profile: ProfileReport::skipped("repository root could not be resolved"),
                backlog: CheckReport::skipped("repository root could not be resolved"),
                features: FeaturesReport::skipped("repository root could not be resolved"),
                token_caps: TokenCapsReport::skipped("repository root could not be resolved"),
                verify_gate,
                test_command,
                rules_config: None,
                failed_checks: Vec::new(),
                git_hooks: None,
            }
            .with_failed_checks(),
        }
    }

    fn ready(&self) -> bool {
        self.failed_checks.is_empty()
    }

    /// The error message of each failed section, in report order. Messages never contain
    /// configured command or environment values.
    fn failure_messages(&self) -> Vec<(&'static str, String)> {
        let error = |report: &Option<ErrorReport>| report.as_ref().map(|e| e.message.clone());
        let mut messages = Vec::new();
        for name in &self.failed_checks {
            let message = match *name {
                "repository_root" => error(&self.repository_root.error),
                "layout" => error(&self.layout.error),
                "profile" => error(&self.profile.error),
                "backlog" => error(&self.backlog.error),
                "features" => error(&self.features.error),
                "token_caps" => error(&self.token_caps.error),
                "verify_gate" => error(&self.verify_gate.error),
                "rules_config" => self
                    .rules_config
                    .as_ref()
                    .map(|inspection| inspection.errors.join("; ")),
                _ => None,
            };
            if let Some(message) = message {
                messages.push((*name, message));
            }
        }
        messages
    }

    /// Record the name of every section that fails the check.
    ///
    /// Readiness reads this list, so the exit code and the reported names cannot disagree.
    /// The profile section passes when it is skipped; every other section must be `ok`.
    fn with_failed_checks(mut self) -> Self {
        let rules_failed = self
            .rules_config
            .as_ref()
            .is_some_and(|inspection| !inspection.errors.is_empty());
        self.failed_checks = [
            ("repository_root", self.repository_root.status != Status::Ok),
            ("layout", self.layout.status != Status::Ok),
            ("profile", self.profile.status == Status::Error),
            ("backlog", self.backlog.status != Status::Ok),
            ("features", self.features.status != Status::Ok),
            ("token_caps", self.token_caps.status != Status::Ok),
            ("verify_gate", self.verify_gate.status != Status::Ok),
            ("rules_config", rules_failed),
        ]
        .into_iter()
        .filter_map(|(name, failed)| failed.then_some(name))
        .collect();
        self
    }
}

fn rules_config_report(
    root: &std::path::Path,
    strict: bool,
) -> truenorth_mcp::config::rules_schema::RulesConfigInspection {
    let rules_path = root.join(".agent").join("config").join("rules.yml");
    match std::fs::read_to_string(&rules_path) {
        Ok(text) => {
            truenorth_mcp::config::rules_schema::RulesConfigInspection::inspect_yaml(&text, strict)
        }
        Err(_) => truenorth_mcp::config::rules_schema::RulesConfigInspection {
            version: None,
            blocks: std::collections::BTreeMap::new(),
            warnings: Vec::new(),
            errors: Vec::new(),
        },
    }
}

#[derive(Debug, Serialize)]
struct PackageReport {
    name: &'static str,
    version: &'static str,
}

impl PackageReport {
    fn current() -> Self {
        Self {
            name: env!("CARGO_PKG_NAME"),
            version: env!("CARGO_PKG_VERSION"),
        }
    }
}

#[derive(Debug, Serialize)]
struct PlatformReport {
    os: &'static str,
    arch: &'static str,
    family: &'static str,
}

impl PlatformReport {
    fn current() -> Self {
        Self {
            os: std::env::consts::OS,
            arch: std::env::consts::ARCH,
            family: std::env::consts::FAMILY,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
enum Status {
    Ok,
    Error,
    Skipped,
}

#[derive(Debug, Serialize)]
struct RepositoryRootReport {
    status: Status,
    path: Option<String>,
    error: Option<ErrorReport>,
}

impl RepositoryRootReport {
    fn ok(path: PathBuf) -> Self {
        Self {
            status: Status::Ok,
            path: Some(path.display().to_string()),
            error: None,
        }
    }

    fn error(message: String) -> Self {
        Self {
            status: Status::Error,
            path: None,
            error: Some(ErrorReport::new(
                message,
                "Set TRUENORTH_ROOT to the repository root, or run the command from inside the repository.",
            )),
        }
    }
}

#[derive(Debug, Serialize)]
struct CheckReport {
    status: Status,
    error: Option<ErrorReport>,
    reason: Option<&'static str>,
}

impl CheckReport {
    fn ok() -> Self {
        Self {
            status: Status::Ok,
            error: None,
            reason: None,
        }
    }

    fn error(message: String, remediation: &'static str) -> Self {
        Self {
            status: Status::Error,
            error: Some(ErrorReport::new(message, remediation)),
            reason: None,
        }
    }

    fn skipped(reason: &'static str) -> Self {
        Self {
            status: Status::Skipped,
            error: None,
            reason: Some(reason),
        }
    }
}

fn layout_report(root: &std::path::Path) -> CheckReport {
    match read_layout(root) {
        Ok(_) => CheckReport::ok(),
        Err(error) => CheckReport::error(
            error.to_string(),
            "Restore the named .agent layout entry or scaffold the project with truenorth_scaffold_project.",
        ),
    }
}

/// Whether `.agent/profile.yml` and the workspace manifest name the same profile (#680).
///
/// The runtime follows `profile.yml`, while the generated hooks and docs follow the
/// profile the manifest records. A mismatch warns by default and fails under `--strict`.
#[derive(Debug, Serialize)]
struct ProfileReport {
    status: Status,
    /// The profile `.agent/profile.yml` resolves to.
    active: Option<&'static str>,
    /// The profile `.agent/workspace-manifest.yml` records, when a manifest exists.
    manifest: Option<String>,
    /// Generated files that may still follow the recorded profile.
    stale_files: Vec<String>,
    warning: Option<ErrorReport>,
    error: Option<ErrorReport>,
    reason: Option<&'static str>,
}

const PROFILE_MISMATCH_REMEDIATION: &str = "Run `truenorth-mcp upgrade --check`, then `truenorth-mcp upgrade`, to regenerate these files for the profile in .agent/profile.yml. To keep the recorded profile instead, set .agent/profile.yml back to it.";

impl ProfileReport {
    fn ok(active: &'static str, manifest: Option<String>) -> Self {
        Self {
            status: Status::Ok,
            active: Some(active),
            manifest,
            stale_files: Vec::new(),
            warning: None,
            error: None,
            reason: None,
        }
    }

    /// A consistency finding: a warning by default, an error under `--strict`.
    fn finding(
        strict: bool,
        active: &'static str,
        manifest: Option<String>,
        stale_files: Vec<String>,
        finding: ErrorReport,
    ) -> Self {
        let (status, warning, error) = if strict {
            (Status::Error, None, Some(finding))
        } else {
            (Status::Ok, Some(finding), None)
        };
        Self {
            status,
            active: Some(active),
            manifest,
            stale_files,
            warning,
            error,
            reason: None,
        }
    }

    fn unresolved(message: String) -> Self {
        Self {
            status: Status::Error,
            active: None,
            manifest: None,
            stale_files: Vec::new(),
            warning: None,
            error: Some(ErrorReport::new(
                message,
                "Set .agent/profile.yml to `profile: <name>` with a built-in profile name.",
            )),
            reason: None,
        }
    }

    fn skipped(reason: &'static str) -> Self {
        Self {
            status: Status::Skipped,
            active: None,
            manifest: None,
            stale_files: Vec::new(),
            warning: None,
            error: None,
            reason: Some(reason),
        }
    }
}

fn profile_report(root: &std::path::Path, strict: bool) -> ProfileReport {
    let active = match profile::resolve_active(root) {
        Ok(active) => active,
        Err(error) => return ProfileReport::unresolved(error.to_string()),
    };
    let recorded = match WorkspaceManifest::read_optional(root) {
        Ok(None) => return ProfileReport::ok(active.name, None),
        Ok(Some(manifest)) => manifest.profile,
        Err(error) => {
            return ProfileReport::finding(
                strict,
                active.name,
                None,
                Vec::new(),
                ErrorReport::new(
                    format!("could not read the workspace manifest to compare profiles: {error}"),
                    "Fix the named .agent/workspace-manifest.yml, or restore it from version control.",
                ),
            );
        }
    };
    if recorded == active.name {
        return ProfileReport::ok(active.name, Some(recorded));
    }
    let stale_files = profile::by_name(&recorded)
        .map(|recorded| profile_templated_paths(recorded, active))
        .unwrap_or_default();
    let detail = if profile::by_name(&recorded).is_none() {
        format!("`{recorded}` is not a built-in profile.")
    } else {
        format!(
            "These generated files may still follow `{recorded}`: {}.",
            stale_files.join(", ")
        )
    };
    ProfileReport::finding(
        strict,
        active.name,
        Some(recorded.clone()),
        stale_files,
        ErrorReport::new(
            format!(
                ".agent/profile.yml names `{}`, but .agent/workspace-manifest.yml records `{recorded}`. {detail}",
                active.name
            ),
            PROFILE_MISMATCH_REMEDIATION,
        ),
    )
}

fn backlog_report(root: &std::path::Path) -> CheckReport {
    match backlog::validate_optional(root) {
        Ok(()) => CheckReport::ok(),
        Err(error) => CheckReport::error(
            error.to_string(),
            "Declare local ownership with a backlog list, or external ownership with provider metadata and no cached backlog.",
        ),
    }
}

#[derive(Debug, Serialize)]
struct FeaturesReport {
    status: Status,
    ontology: Option<bool>,
    senior_developer: Option<bool>,
    error: Option<ErrorReport>,
    reason: Option<&'static str>,
}

impl FeaturesReport {
    fn ok(ontology: bool, senior_developer: bool) -> Self {
        Self {
            status: Status::Ok,
            ontology: Some(ontology),
            senior_developer: Some(senior_developer),
            error: None,
            reason: None,
        }
    }

    fn error(message: String) -> Self {
        Self {
            status: Status::Error,
            ontology: None,
            senior_developer: None,
            error: Some(ErrorReport::new(
                message,
                "Fix the named .agent/config/rules.yml file.",
            )),
            reason: None,
        }
    }

    fn skipped(reason: &'static str) -> Self {
        Self {
            status: Status::Skipped,
            ontology: None,
            senior_developer: None,
            error: None,
            reason: Some(reason),
        }
    }
}

fn features_report(root: &std::path::Path) -> FeaturesReport {
    match features::resolve(root) {
        Ok(features) => FeaturesReport::ok(features.ontology, features.senior_developer),
        Err(error) => FeaturesReport::error(error.to_string()),
    }
}

#[derive(Debug, Serialize)]
struct TokenCapsReport {
    status: Status,
    skill_lean_tokens: Option<usize>,
    tool_payload_tokens: Option<usize>,
    estimation: Option<&'static str>,
    error: Option<ErrorReport>,
    reason: Option<&'static str>,
}

impl TokenCapsReport {
    fn skipped(reason: &'static str) -> Self {
        Self {
            status: Status::Skipped,
            skill_lean_tokens: None,
            tool_payload_tokens: None,
            estimation: None,
            error: None,
            reason: Some(reason),
        }
    }
}

fn token_caps_report(root: &std::path::Path) -> TokenCapsReport {
    match features::resolve_token_caps(root) {
        Ok(caps) => TokenCapsReport {
            status: Status::Ok,
            skill_lean_tokens: Some(caps.skill_lean_tokens),
            tool_payload_tokens: Some(caps.tool_payload_tokens),
            estimation: Some("ceil(characters / 4)"),
            error: None,
            reason: None,
        },
        Err(error) => TokenCapsReport {
            status: Status::Error,
            skill_lean_tokens: None,
            tool_payload_tokens: None,
            estimation: None,
            error: Some(ErrorReport::new(
                error.to_string(),
                "Fix the named .agent/config/rules.yml token cap.",
            )),
            reason: None,
        },
    }
}

#[derive(Debug, Serialize)]
struct VerifyGateReport {
    status: Status,
    configured: bool,
    /// Where the verify command comes from: `repository`, `environment`, or `null`.
    source: Option<CommandSource>,
    /// The `HEAD` commit a repository command is read from.
    config_commit: Option<String>,
    /// Whether the working-tree gates file differs from the committed one (#692).
    uncommitted_changes: bool,
    environment: VerifyGateEnvironmentReport,
    warning: Option<ErrorReport>,
    error: Option<ErrorReport>,
}

#[derive(Debug, Serialize)]
struct VerifyGateEnvironmentReport {
    allowed_names: Vec<String>,
    configured_names: Vec<String>,
    rejected_names: Vec<String>,
    invalid_names: Vec<String>,
}

const VERIFY_MISSING_REMEDIATION: &str = "Add `verify: <command>` to .agent/config/gates.yml and commit it, so every client and CI job runs the same command. To override it for one client or CI job, set TRUENORTH_VERIFY_CMD.";

/// Resolve a gate command, reading only the environment when the root is unknown.
fn resolve_gate(
    root: Option<&std::path::Path>,
    kind: GateKind,
) -> Result<ResolvedCommand, GatesError> {
    match root {
        Some(root) => gates_config::resolve(root, kind),
        None => std::env::var(kind.env_name())
            .ok()
            .filter(|value| !value.trim().is_empty())
            .map(|command| ResolvedCommand {
                command,
                source: CommandSource::Environment,
                config_commit: None,
            })
            .ok_or(GatesError::NotConfigured(
                gates_config::NotConfiguredReason::NoCommit,
            )),
    }
}

impl VerifyGateReport {
    fn collect(root: Option<&std::path::Path>) -> Self {
        use truenorth_mcp::config::gate_environment::{
            DEFAULT_GATE_ENV_NAMES, GateEnvironmentPolicy,
        };

        let resolved = resolve_gate(root, GateKind::Verify);
        let uncommitted_changes = root.is_some_and(|root| {
            gates_config::working_tree_differs(root, || std::process::Command::new("git"))
        });
        let warning = uncommitted_changes.then(|| {
            ErrorReport::new(
                "The working-tree .agent/config/gates.yml is not committed, so the gates still run the command committed at HEAD.".to_string(),
                "Commit .agent/config/gates.yml to apply the edit.",
            )
        });
        let (source, config_commit) = match &resolved {
            Ok(command) => (Some(command.source), command.config_commit.clone()),
            Err(_) => (None, None),
        };
        match GateEnvironmentPolicy::from_process() {
            Ok(policy) => {
                let environment = VerifyGateEnvironmentReport {
                    allowed_names: policy.allowed_names().to_vec(),
                    configured_names: policy.configured_names().to_vec(),
                    rejected_names: Vec::new(),
                    invalid_names: Vec::new(),
                };
                let error = match &resolved {
                    Ok(_) => None,
                    Err(error @ GatesError::NotConfigured(_)) => Some(ErrorReport::new(
                        format!(
                            "No verify command is configured: {}",
                            error.describe(GateKind::Verify)
                        ),
                        VERIFY_MISSING_REMEDIATION,
                    )),
                    Err(error) => Some(ErrorReport::new(
                        error.to_string(),
                        "Fix .agent/config/gates.yml and commit it.",
                    )),
                };
                Self {
                    status: if error.is_none() {
                        Status::Ok
                    } else {
                        Status::Error
                    },
                    configured: resolved.is_ok(),
                    source,
                    config_commit,
                    uncommitted_changes,
                    environment,
                    warning,
                    error,
                }
            }
            Err(error) => Self {
                status: Status::Error,
                configured: resolved.is_ok(),
                source,
                config_commit,
                uncommitted_changes,
                environment: VerifyGateEnvironmentReport {
                    allowed_names: DEFAULT_GATE_ENV_NAMES
                        .into_iter()
                        .map(str::to_string)
                        .collect(),
                    configured_names: Vec::new(),
                    rejected_names: error.credential_names().to_vec(),
                    invalid_names: error.invalid_names().to_vec(),
                },
                warning,
                error: Some(ErrorReport::new(
                    error.to_string(),
                    "Remove rejected names from TRUENORTH_GATE_ENV_ALLOWLIST, then restart the MCP client.",
                )),
            },
        }
    }
}

/// The TDD test template. Advisory, because a project may not use the TDD tool.
#[derive(Debug, Serialize)]
struct TestCommandReport {
    configured: bool,
    source: Option<CommandSource>,
}

impl TestCommandReport {
    fn collect(root: Option<&std::path::Path>) -> Self {
        let resolved = resolve_gate(root, GateKind::Test).ok();
        Self {
            configured: resolved.is_some(),
            source: resolved.map(|command| command.source),
        }
    }
}

#[derive(Debug, Serialize)]
struct ErrorReport {
    message: String,
    remediation: &'static str,
}

impl ErrorReport {
    fn new(message: String, remediation: &'static str) -> Self {
        Self {
            message,
            remediation,
        }
    }
}

#[cfg(test)]
#[path = "cli_tests.rs"]
mod tests;
