//! The two emitted git hook templates: `commit-msg` and `post-merge`.
//!
//! The scaffold emits these shell scripts into `.githooks/`, templated per methodology
//! profile (Requirements 6, 7). Git invokes them outside the MCP session, so they are
//! plain POSIX shell, not runtime behavior. This module renders the script text from a
//! [`Profile`]; the scaffold (task 9) writes the text through the audited repo-seed path.
//!
//! The `commit-msg` hook validates Conventional Commits format and a profile-driven id
//! reference (Requirement 6). The `post-merge` hook sweeps only local topic branches that
//! are provably present on the trunk (Requirement 7).
//!
//! Requirements: 6.1 to 6.10, 7.1 to 7.8. Design: agent-workspace-profiles §6, §7.

use crate::engine::profile::{COMMIT_TYPES, Profile};

/// The trunk branch the post-merge sweep runs on and never deletes.
const TRUNK_BRANCH: &str = "main";

/// Render the `commit-msg` hook for a profile (Requirement 6).
///
/// The hook accepts a generated merge, revert, fixup, or squash message with exit 0
/// (Requirement 6.10). It accepts a subject that uses an approved type and matches the
/// `type(scope): description` format, and rejects otherwise with a non-zero exit
/// (Requirements 6.3, 6.4, 6.5). When the profile requires an id, the hook requires an
/// issue or ticket reference and rejects its absence (Requirements 6.6, 6.7). When the
/// profile does not, a message with no id passes (Requirement 6.8).
pub fn commit_msg_hook(profile: Profile) -> String {
    let require_issue_id = if profile.require_issue_id {
        "yes"
    } else {
        "no"
    };
    format!(
        r##"#!/bin/sh
# commit-msg hook, emitted by truenorth-mcp for the `{profile_name}` profile.
# git passes the commit-message file as $1 (Requirement 6.2).
set -eu

msg_file="$1"
subject=$(head -n1 "$msg_file")

# Commit evidence, judged by the staged files rather than the type (issue #695).
# Exit 2 is a block. Any other failure means an older truenorth-mcp without this check,
# so the check is skipped with a warning. `git commit --no-verify` skips every hook.
if command -v truenorth-mcp >/dev/null 2>&1; then
  status=0
  truenorth-mcp check-commit "$msg_file" || status=$?
  if [ "$status" -eq 2 ]; then
    exit 1
  elif [ "$status" -ne 0 ]; then
    echo "commit-msg: truenorth-mcp check-commit exited $status; update truenorth-mcp. The commit evidence check was skipped." >&2
  fi
else
  echo "commit-msg: truenorth-mcp is not on PATH, so the commit evidence check was skipped." >&2
fi

# Merge, revert, fixup, and squash messages pass the format check (Requirement 6.10).
case "$subject" in
  "Merge "*|"Revert "*|"fixup! "*|"squash! "*) exit 0 ;;
esac

# Conventional Commits type set and format (Requirements 6.3, 6.4, 6.5).
types='{commit_types}'
if ! printf '%s' "$subject" | grep -Eq "^($types)(\([a-z0-9._-]+\))?!?: .+"; then
  echo "commit-msg: subject must be 'type(scope): description'." >&2
  echo "  allowed types: $types" >&2
  exit 1
fi

# Profile-driven id reference (Requirements 6.6, 6.7, 6.8).
REQUIRE_ISSUE_ID="{require_issue_id}"
if [ "$REQUIRE_ISSUE_ID" = "yes" ]; then
  if ! grep -Eq '(#[0-9]+|[A-Z]+-[0-9]+)' "$msg_file"; then
    echo "commit-msg: an issue or ticket id reference is required (for example #12 or ABC-12)." >&2
    exit 1
  fi
fi

exit 0
"##,
        profile_name = profile.name,
        require_issue_id = require_issue_id,
        commit_types = COMMIT_TYPES,
    )
}

/// Render the `post-merge` hook for a profile (Requirement 7).
///
/// The hook sweeps only while on the trunk (Requirement 7.2). On a detached HEAD or an
/// undeterminable branch it exits 0 and deletes nothing (Requirement 7.3). It deletes a
/// local topic branch only when the branch matches the profile pattern and is provably
/// present on the trunk (Requirements 7.4, 7.5). Provably present means one of:
///
/// - the branch tip is an ancestor of the trunk tip;
/// - `git diff trunk..branch` reports no differences;
/// - merging the branch into the trunk would produce exactly the trunk's current tree,
///   so the branch adds nothing the trunk lacks. This proves a squash merge after the
///   trunk has moved on (issue #681). It needs `git merge-tree --write-tree` (Git 2.38
///   or later). Without it the check fails and the first two proofs still apply.
///
/// The profile pattern accepts every Conventional Commits type (issue #678). The hook
/// never deletes the current branch or the trunk (Requirement 7.6), and retains any
/// branch not provably present (Requirement 7.8).
pub fn post_merge_hook(profile: Profile) -> String {
    format!(
        r##"#!/bin/sh
# post-merge hook, emitted by truenorth-mcp for the `{profile_name}` profile.
# Deletes only local topic branches provably present on the trunk (Requirement 7).
set -eu

TRUNK="{trunk}"
BRANCH_PATTERN='{branch_pattern}'   # from the profile (Requirement 7.7)

current=$(git symbolic-ref --quiet --short HEAD 2>/dev/null || true)
# Detached HEAD or an undeterminable branch: exit 0, delete nothing (Requirement 7.3).
[ -z "$current" ] && exit 0
# Sweep only while on the trunk (Requirement 7.2).
[ "$current" != "$TRUNK" ] && exit 0

trunk_tree=$(git rev-parse "$TRUNK^{{tree}}")
# Merging the branch into the trunk yields the trunk's own tree, so the branch adds
# nothing (issue #681). A conflicted merge exits non-zero, and Git before 2.38 rejects
# --write-tree, so both cases fail this proof and the branch is retained.
merge_is_no_op() {{
  merged=$(git merge-tree --write-tree "$TRUNK" "$1" 2>/dev/null) || return 1
  [ "$(printf '%s\n' "$merged" | head -n1)" = "$trunk_tree" ]
}}

git for-each-ref --format='%(refname:short)' refs/heads | while read -r b; do
  # Never the current branch or the trunk (Requirement 7.6).
  [ "$b" = "$current" ] && continue
  [ "$b" = "$TRUNK" ] && continue
  # Match the profile branch pattern (Requirement 7.7).
  printf '%s' "$b" | grep -Eq "$BRANCH_PATTERN" || continue
  # Provably present: ancestor of trunk, empty diff trunk..branch, or a no-op merge
  # (Requirement 7.4, issue #681).
  if git merge-base --is-ancestor "$b" "$TRUNK" 2>/dev/null \
     || [ -z "$(git diff "$TRUNK".."$b")" ] \
     || merge_is_no_op "$b"; then
    git branch -D "$b"          # delete only the provably-merged branch (Requirement 7.5)
  fi
  # Otherwise retain the branch (Requirement 7.8).
done

exit 0
"##,
        profile_name = profile.name,
        trunk = TRUNK_BRANCH,
        branch_pattern = profile.branch_pattern,
    )
}

// Tests live in a sibling file to hold this module under the size guidance. The
// `#[path]` include keeps them a child module of `hooks`.
#[cfg(test)]
#[path = "hooks_tests.rs"]
mod tests;

// Property tests (Properties 11 and 12) run the emitted scripts against temp git repos.
// They live in a separate sibling so the content unit tests stay focused. The `#[path]`
// include keeps them a child module of `hooks`.
#[cfg(test)]
#[path = "hooks_prop_tests.rs"]
mod prop_tests;
