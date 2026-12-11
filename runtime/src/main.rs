//! TrueNorth-MCP: an active, protocol-first MCP execution runtime.
//!
//! This entrypoint resolves the governed repository root and the per-project feature
//! flags, builds the [`TrueNorthServer`], and serves it over the rmcp stdio transport. It
//! spawns the file watcher, which emits `resources/updated` on a cockpit change. The
//! tools, resources, and engine live in the `truenorth_mcp` library crate; the server
//! assembles the tool router and resource handlers in `server.rs`.
//!
//! A missing repository root or an unreadable feature config terminates with a non-zero
//! exit and a named cause.

// Dead code is a defect, not a warning (styleguide "No dead code"). This bin is a thin
// entrypoint over the `truenorth_mcp` library, so every item here has a caller.
#![deny(dead_code)]

mod cli;

use std::process::ExitCode;

use rmcp::model::ResourceUpdatedNotificationParam;
use rmcp::{ServiceExt, transport::stdio};

use truenorth_mcp::config;
use truenorth_mcp::engine::watcher::{ResourceUri, spawn_watcher};
use truenorth_mcp::server::TrueNorthServer;

fn main() -> ExitCode {
    match cli::parse_args(std::env::args().skip(1)) {
        Ok(cli::Mode::Serve) => {
            let runtime = match tokio::runtime::Runtime::new() {
                Ok(runtime) => runtime,
                Err(error) => {
                    eprintln!("truenorth-mcp: could not start the runtime: {error}");
                    return ExitCode::FAILURE;
                }
            };
            runtime.block_on(serve())
        }
        Ok(cli::Mode::Version) => {
            cli::print_version();
            ExitCode::SUCCESS
        }
        Ok(cli::Mode::CheckConfig { strict }) => cli::check_config(strict),
        Ok(cli::Mode::Init {
            profile,
            bundle_dir,
            skill_sets,
            harnesses,
        }) => cli::init(profile, skill_sets, harnesses, bundle_dir),
        Ok(cli::Mode::Upgrade {
            check,
            bundle_dir,
            add_skill_sets,
            remove_skill_sets,
        }) => cli::upgrade(check, bundle_dir, add_skill_sets, remove_skill_sets),
        Ok(cli::Mode::MigrateCockpitJsonCheck) => cli::migrate_cockpit_json_check(),
        Ok(cli::Mode::MigrateCockpitJsonResume) => cli::recover_cockpit_json_migration(false),
        Ok(cli::Mode::MigrateCockpitJsonRollback) => cli::recover_cockpit_json_migration(true),
        Ok(cli::Mode::SkillsList { bundle_dir }) => cli::list_skills(bundle_dir),
        Ok(cli::Mode::CheckCommit { message_file }) => cli::check_commit(message_file),
        Ok(cli::Mode::CheckEdit { input }) => cli::check_edit(input),
        Ok(cli::Mode::AdaptersPrint { harness }) => cli::print_adapter(harness),
        Ok(cli::Mode::AdaptersInstall { check, harnesses }) => {
            cli::install_adapters(check, harnesses)
        }
        Err(usage) => {
            eprintln!("truenorth-mcp: {usage}");
            ExitCode::FAILURE
        }
    }
}

async fn serve() -> ExitCode {
    // Diagnostics go to stderr. Stdout is the MCP channel and must carry only protocol
    // traffic.
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    // Resolve the governed repository root before serving. Termination here satisfies
    // Requirement 1.6: no valid root is a non-zero exit with an error indication.
    let repo_root = match config::get_repo_root() {
        Ok(root) => root,
        Err(error) => {
            tracing::error!(%error, "could not resolve the repository root");
            eprintln!("truenorth-mcp: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };
    tracing::info!(repo_root = %repo_root.display(), "resolved repository root");

    // Build the server, resolving the per-project feature flags from
    // `.agent/config/rules.yml`. A present-but-broken config is a non-zero exit with the
    // named path (Requirement 1.7, 1.8).
    let server = match TrueNorthServer::resolve(repo_root.clone()) {
        Ok(server) => server,
        Err(error) => {
            tracing::error!(%error, "could not resolve the feature config");
            eprintln!("truenorth-mcp: {error}");
            return std::process::ExitCode::FAILURE;
        }
    };

    // Serve over stdio. `serve` fails when the transport cannot initialize.
    let running = match server.serve(stdio()).await {
        Ok(running) => running,
        Err(error) => {
            tracing::error!(%error, "failed to start the stdio transport");
            eprintln!(
                "truenorth-mcp: could not start the MCP stdio transport: {error}. \
                 Check that stdin and stdout are connected to an MCP client."
            );
            return std::process::ExitCode::FAILURE;
        }
    };

    // Spawn the file watcher. A debounced disk change to a cockpit file emits
    // `resources/updated` for the affected resource (Requirements 5.3, 14.2). The watcher
    // callback runs on a worker thread, so it bridges to the async peer through the tokio
    // runtime handle. The `WatchHandle` lives until the server stops.
    let peer = running.peer().clone();
    let runtime = tokio::runtime::Handle::current();
    let watch_handle = match spawn_watcher(&repo_root, move |uris| {
        emit_resource_updates(&runtime, &peer, uris);
    }) {
        Ok(handle) => Some(handle),
        Err(error) => {
            // A watcher failure is not fatal: the server still serves tools and reads.
            // Notifications will not fire until the next start.
            tracing::warn!(%error, "the file watcher did not start; resource notifications are off");
            None
        }
    };

    // Run until the client disconnects or the transport closes.
    let outcome = running.waiting().await;
    drop(watch_handle);
    if let Err(error) = outcome {
        tracing::error!(%error, "server stopped with an error");
        eprintln!("truenorth-mcp: the server stopped with an error: {error}.");
        return std::process::ExitCode::FAILURE;
    }

    std::process::ExitCode::SUCCESS
}

/// Emit a `resources/updated` notification for each affected resource URI.
///
/// The watcher callback is synchronous and runs on a worker thread, so this spawns the
/// async notify onto the tokio runtime. A send failure is logged, not fatal, because the
/// notification is advisory.
fn emit_resource_updates(
    runtime: &tokio::runtime::Handle,
    peer: &rmcp::service::Peer<rmcp::RoleServer>,
    uris: Vec<ResourceUri>,
) {
    for uri in uris {
        let peer = peer.clone();
        runtime.spawn(async move {
            let param = ResourceUpdatedNotificationParam::new(uri.as_str());
            if let Err(error) = peer.notify_resource_updated(param).await {
                tracing::debug!(%error, uri = uri.as_str(), "resources/updated was not delivered");
            }
        });
    }
}
