use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use super::scaffold_sources;
use crate::engine::git;
use crate::engine::mutation::acquire_worktree_lease;
use crate::engine::profile;
use crate::engine::workspace_upgrade::bundle::{DesiredFile, PackageBundle};
use crate::engine::workspace_upgrade::manifest::{ManagedFile, WorkspaceManifest, sha256};
use crate::engine::workspace_upgrade::plan::{
    RETIRED_GUARD_HOOK, UpgradePlan, build_plan, validate_upgrade_parent,
};
use crate::engine::workspace_upgrade::transaction;
use crate::engine::workspace_validation::validate_workspace;
// SHA-256 of supported retired hook seeds; no executable template is retained.
const RETIRED_GUARD_HOOK_SHA256: [&str; 2] = [
    "961deba14bc14be3ff69c5e730c2b192ee6d3b929744686377fa04650e64c18b",
    "70801cbf33a523a9d529fef20099dd7b87c26b08e63d27970536e02c6dcb1e9b",
];

pub fn plan_workspace_upgrade(
    repo_root: &Path,
    bundle_root: &Path,
    add_skill_sets: &[String],
    remove_skill_sets: &[String],
) -> Result<UpgradePlan, String> {
    let bundle = PackageBundle::load(bundle_root).map_err(|error| error.to_string())?;
    let profile = profile::resolve_active(repo_root).map_err(|error| error.to_string())?;
    let installed = match WorkspaceManifest::read_optional(repo_root).map_err(|e| e.to_string())? {
        Some(manifest) => {
            if manifest.bundle_version != bundle.manifest.bundle_version
                && !bundle
                    .manifest
                    .supported_from
                    .iter()
                    .any(|version| version == &manifest.bundle_version)
            {
                return Err(format!(
                    "installed bundle version `{}` is not supported by target bundle `{}`",
                    manifest.bundle_version, bundle.manifest.bundle_version
                ));
            }
            manifest
        }
        None => adopt_legacy(repo_root, &bundle, profile)?,
    };
    let skill_sets = target_skill_sets(&bundle, &installed, add_skill_sets, remove_skill_sets)?;
    let desired = desired_files(&bundle, profile, &skill_sets)?;
    build_plan(
        repo_root,
        &desired,
        Some(&installed),
        &bundle.manifest.bundle_version,
        &bundle.manifest.workspace_schema_version,
        profile.name,
        skill_sets,
    )
    .map_err(|error| error.to_string())
}

pub fn apply_workspace_upgrade(
    repo_root: &Path,
    bundle_root: &Path,
    add_skill_sets: &[String],
    remove_skill_sets: &[String],
) -> Result<UpgradePlan, String> {
    let _lease = acquire_worktree_lease(repo_root).map_err(|error| error.to_string())?;
    if transaction::transaction_exists(repo_root) {
        transaction::resume(repo_root).map_err(|error| error.to_string())?;
        if let Err(error) = validate_result(repo_root) {
            if let Err(rollback) = transaction::rollback(repo_root) {
                return Err(format!("{error}; rollback also failed: {rollback}"));
            }
            return Err(error);
        }
        transaction::cleanup(repo_root).map_err(|error| error.to_string())?;
        return plan_workspace_upgrade(repo_root, bundle_root, add_skill_sets, remove_skill_sets);
    }

    validate_workspace(repo_root).map_err(|error| error.to_string())?;
    let status = git::worktree_status(repo_root).map_err(|error| error.to_string())?;
    if !status.is_empty() {
        return Err("workspace upgrade requires a clean Git worktree and index".to_string());
    }

    let bundle = PackageBundle::load(bundle_root).map_err(|error| error.to_string())?;
    let profile = profile::resolve_active(repo_root).map_err(|error| error.to_string())?;
    let plan = plan_workspace_upgrade(repo_root, bundle_root, add_skill_sets, remove_skill_sets)?;
    let desired = desired_files(&bundle, profile, &plan.next_manifest.skill_sets)?;
    transaction::prepare(repo_root, &plan, &desired).map_err(|error| error.to_string())?;
    if let Err(error) = transaction::resume(repo_root).map_err(|error| error.to_string()) {
        if let Err(rollback) = transaction::rollback(repo_root) {
            return Err(format!("{error}; rollback also failed: {rollback}"));
        }
        return Err(error);
    }
    if let Err(error) = validate_result(repo_root) {
        if let Err(rollback) = transaction::rollback(repo_root) {
            return Err(format!("{error}; rollback also failed: {rollback}"));
        }
        return Err(error);
    }
    transaction::cleanup(repo_root).map_err(|error| error.to_string())?;
    Ok(plan)
}

fn validate_result(repo_root: &Path) -> Result<(), String> {
    validate_workspace(repo_root).map_err(|error| error.to_string())?;
    WorkspaceManifest::read_optional(repo_root)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| "upgrade completed without a workspace manifest".to_string())?;
    Ok(())
}

pub fn desired_files(
    bundle: &PackageBundle,
    profile: profile::Profile,
    skill_sets: &[String],
) -> Result<BTreeMap<String, DesiredFile>, String> {
    let mut desired = bundle
        .files_for_skill_sets(skill_sets)
        .map_err(|error| error.to_string())?;
    desired.extend(scaffold_sources(profile).into_iter().map(|source| {
        let path = source.path;
        (
            path.clone(),
            DesiredFile {
                path,
                bytes: source.body.into_bytes(),
                mode: source.mode.to_string(),
            },
        )
    }));
    Ok(desired)
}

fn target_skill_sets(
    bundle: &PackageBundle,
    installed: &WorkspaceManifest,
    add: &[String],
    remove: &[String],
) -> Result<Vec<String>, String> {
    for name in add.iter().chain(remove) {
        if bundle.manifest.skill_set(name).is_none() {
            return Err(format!("unknown skill set `{name}`"));
        }
    }
    if remove.iter().any(|name| name == "core") {
        return Err("the `core` skill set cannot be removed".to_string());
    }
    let mut selected = if installed.manifest_version == "1" || installed.skill_sets.is_empty() {
        bundle.manifest.all_skill_sets()
    } else {
        installed.skill_sets.clone()
    };
    // A set the new bundle no longer ships is retired. Drop it so the upgrade can proceed,
    // and its managed files go through the usual ownership-planned removal.
    selected.retain(|name| bundle.manifest.skill_set(name).is_some() && !remove.contains(name));
    selected.extend(add.iter().cloned());
    bundle
        .resolve_skill_sets(&selected)
        .map_err(|error| error.to_string())
}

fn adopt_legacy(
    repo_root: &Path,
    bundle: &PackageBundle,
    profile: profile::Profile,
) -> Result<WorkspaceManifest, String> {
    let Some(version) = bundle.manifest.supported_from.first() else {
        return Err(
            "workspace has no `.agent/workspace-manifest.yml` and this bundle has no supported migration baseline"
                .to_string(),
        );
    };
    let history = bundle
        .load_history(version)
        .map_err(|error| error.to_string())?
        .ok_or_else(|| format!("bundle has no historical manifest for `{version}`"))?;
    let mut managed = BTreeMap::new();
    for record in history.files {
        validate_upgrade_parent(repo_root, &record.path)
            .map_err(|error| format!("could not inspect `{}`: {error}", record.path))?;
        let path = repo_root.join(&record.path);
        let metadata = match fs::symlink_metadata(&path) {
            Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => metadata,
            Ok(_) => continue,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(format!("could not inspect `{}`: {error}", record.path)),
        };
        let bytes = fs::read(&path)
            .map_err(|error| format!("could not read `{}`: {error}", record.path))?;
        if sha256(&bytes) == record.sha256 && normalized_mode(&metadata) == record.mode {
            managed.insert(
                record.path,
                ManagedFile {
                    source_sha256: record.sha256,
                    mode: record.mode,
                },
            );
        }
    }
    for source in scaffold_sources(profile) {
        // Releases before the #679 fix emitted every generated file as 0644, hooks
        // included. Adoption records what those releases wrote, so the plan then updates
        // an adopted hook to the 0755 that `desired_files` requests.
        let record = ManagedFile {
            source_sha256: sha256(source.body.as_bytes()),
            mode: "0644".to_string(),
        };
        adopt_exact(repo_root, &source.path, record, &mut managed)?;
    }
    for digest in RETIRED_GUARD_HOOK_SHA256 {
        adopt_exact(
            repo_root,
            RETIRED_GUARD_HOOK,
            ManagedFile {
                source_sha256: digest.to_string(),
                mode: "0644".to_string(),
            },
            &mut managed,
        )?;
    }
    Ok(WorkspaceManifest {
        manifest_version: "1".to_string(),
        bundle_version: version.clone(),
        workspace_schema_version: history.workspace_schema_version,
        profile: profile.name.to_string(),
        skill_sets: Vec::new(),
        managed,
    })
}

fn adopt_exact(
    repo_root: &Path,
    relative: &str,
    record: ManagedFile,
    managed: &mut BTreeMap<String, ManagedFile>,
) -> Result<(), String> {
    validate_upgrade_parent(repo_root, relative)
        .map_err(|error| format!("could not inspect `{relative}`: {error}"))?;
    let path = repo_root.join(relative);
    let metadata = match fs::symlink_metadata(&path) {
        Ok(metadata) if metadata.is_file() && !metadata.file_type().is_symlink() => metadata,
        Ok(_) => return Ok(()),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(format!("could not inspect `{relative}`: {error}")),
    };
    let bytes = fs::read(&path).map_err(|error| format!("could not read `{relative}`: {error}"))?;
    if sha256(&bytes) == record.source_sha256 && normalized_mode(&metadata) == record.mode {
        managed.insert(relative.to_string(), record);
    }
    Ok(())
}

#[cfg(unix)]
fn normalized_mode(metadata: &fs::Metadata) -> String {
    use std::os::unix::fs::PermissionsExt;
    if metadata.permissions().mode() & 0o111 == 0 {
        "0644".to_string()
    } else {
        "0755".to_string()
    }
}

#[cfg(not(unix))]
fn normalized_mode(_metadata: &fs::Metadata) -> String {
    "0644".to_string()
}

#[cfg(test)]
#[path = "upgrade_tests.rs"]
mod tests;
