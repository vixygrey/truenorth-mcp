//! The one project workflow, as fixed data.
//!
//! ADR-0023 removed the methodology profiles. Every project now follows what was the
//! `issue-per-task` profile: grouping is optional and uses the `ticket` kind, a topic
//! branch is named `<type>/...`, and every commit message references an issue or ticket
//! id. These constants are that workflow.

/// The Conventional Commits types, as one `|`-separated literal (issue #678).
///
/// A macro, not a `const`, so `concat!` can build [`BRANCH_PATTERN`] and the `commit-msg`
/// hook's type list from the same text at compile time.
macro_rules! commit_types {
    () => {
        "feat|fix|docs|style|refactor|perf|test|build|ci|chore|revert"
    };
}

/// The Conventional Commits types the `commit-msg` hook accepts.
pub const COMMIT_TYPES: &str = commit_types!();

/// The branch-name pattern the post-merge sweep matches. Every commit type names a
/// sweepable branch.
pub const BRANCH_PATTERN: &str = concat!("^(", commit_types!(), ")/");

/// The only `group_kind` a caller can supply to `truenorth_record_task`.
pub const GROUP_KIND: &str = "ticket";

/// The workflow name the workspace manifest records in its `profile` field. The field
/// stays for manifest compatibility until the upgrade history is reworked (#729).
pub const WORKFLOW_NAME: &str = "issue-per-task";
