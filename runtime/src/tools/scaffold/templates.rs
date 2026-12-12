//! The content templates the scaffold emits.
//!
//! These are pure functions and constants that produce the seed bytes for the `.agent/`
//! tree, the root docs, and the `.github/` templates. They hold no orchestration or file
//! I/O; the parent module wires them to the write guard. Keeping them here holds the
//! scaffold orchestration under the size guidance and keeps the generated content in one
//! place (Requirement 5.5, 5.8, 5.9, 5.10, 5.11).
use crate::engine::workflow::GROUP_KIND;

/// The language-agnostic layout contract seeded at `.agent/layout.yml`.
pub(super) fn layout_contract() -> String {
    // A data description of the required areas, parseable by any language (Requirement
    // 1.11). It lists the areas the runtime validates on read (Requirement 1.12).
    "\
version: '1'
areas:
  config: [rules.yml]
  spec: [requirements.md]
  tasks: [state.json]
  memories: [lessons.md, glossary.md]
"
    .to_string()
}

/// The seeded state cockpit.
pub(super) const STATE_SEED: &str = "{\n  \"phase\": \"discover\",\n  \"active_flow\": null,\n  \"active_task\": null,\n  \"active_group\": null,\n  \"handoff\": {\n    \"next_skill\": null,\n    \"last_step_completed\": null,\n    \"context\": null,\n    \"open_decisions\": [],\n    \"required_reading\": [],\n    \"group_id\": null,\n    \"artifacts_summary\": null,\n    \"git_context\": null\n  }\n}\n";

/// The empty methodology-neutral execution-status cockpit.
pub(super) const EXECUTION_STATUS_SEED: &str = "tasks: {}\ngroups: {}\ndevelopment_status: {}\n";

/// The seed body for a starter file.
pub(super) fn starter_seed(rel: &str) -> String {
    match rel {
        "tasks/release-plan.json" => "{\n  \"tasks\": []\n}\n".to_string(),
        "tasks/backlog.yml" => "version: '1'\nownership:\n  mode: local\nbacklog: []\n".to_string(),
        _ => "{}\n".to_string(),
    }
}

/// The root `AGENTS.md`, wired to `.agent/` (Requirement 5.5).
pub(super) fn agents_md() -> String {
    String::from(
        "# Agent workspace\n\n\
         The machine-facing workspace is `.agent/`. The runtime reads, watches, and writes\n\
         only under `.agent/`. Human-authored narrative lives under `specs/`.\n\n\
         - Cockpit state: `.agent/tasks/`\n\
         - Backlog ownership: `.agent/tasks/backlog.yml`\n\
         - Product scope and vision: `.agent/product/`\n\n\
         ## Operating model\n\n\
         TrueNorth-MCP is a local stdio tool for individuals and small teams. One runtime\n\
         governs one repository worktree, with one mutating server supported per worktree.\n\
         Parallel mutating agents use separate Git worktrees. Git is the durable collaboration\n\
         and history boundary. Shared network-filesystem mutation, multi-user hosting, and\n\
         centralized policy enforcement are unsupported.\n\n\
         See the canonical operating model:\n\
         https://github.com/vixygrey/truenorth-mcp#operating-model\n",
    )
}

/// The root `CONVENTIONS.md`, wired to `.agent/`.
pub(super) fn conventions_md() -> String {
    format!(
        "# Conventions\n\n\
         Commits are atomic, follow Conventional Commits, and reference an issue or ticket\n\
         id. A task's optional grouping key is `{GROUP_KIND}`.\n\n\
         `.agent/tasks/backlog.yml` declares local or external backlog ownership. The\n\
         runtime does not contact external trackers by default.\n",
    )
}

/// The commit-message template (Requirement 5.8).
pub(super) const COMMIT_TEMPLATE: &str = "\
# type(scope): description
#
# Commits are atomic and follow Conventional Commits.
# type is one of: feat, fix, docs, style, refactor, perf, test, build, ci, chore, revert.
";

/// The pull-request template (Requirement 5.8).
pub(super) const PULL_REQUEST_TEMPLATE: &str = "\
## Summary

## Changes

## Tested

<!-- Commits are atomic and follow Conventional Commits. Link the issue this PR resolves. -->
";

/// The issue-template config with placeholder contact links (Requirement 5.9, 5.10).
pub(super) const ISSUE_TEMPLATE_CONFIG: &str = "\
blank_issues_enabled: false
contact_links:
  - name: Question
    url: https://example.invalid/discussions
    about: Ask a question here.
";

/// The bug issue form (Requirements 5.9, 5.10, 5.11).
pub(super) fn bug_form() -> String {
    let mut form = String::from(
        "---\nname: Bug report\nabout: Report a bug\nlabels: bug\n---\n\n\
         ## What happened\n\n## Steps to reproduce\n\n## Expected behavior\n\n",
    );
    form.push_str("## Issue or ticket id\n\n");
    form
}

/// The feature issue form (Requirements 5.9, 5.10, 5.11).
pub(super) fn feature_form() -> String {
    let mut form = String::from(
        "---\nname: Feature request\nabout: Request a feature\nlabels: enhancement\n---\n\n\
         ## Problem\n\n## Proposed solution\n\n",
    );
    form.push_str("## Issue or ticket id\n\n");
    form
}
