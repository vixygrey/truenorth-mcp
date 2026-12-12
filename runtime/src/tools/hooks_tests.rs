//! Unit tests for the git hook templates.
//!
//! Included from `hooks.rs` via `#[path]`, so `super` is the hooks module. These assert
//! the rendered template content. The behavior of the emitted scripts is covered by the
//! Property 11 tests, which run the scripts against temp git repos.
//!
//! Requirements: 6.1, 6.6, 7.1, 7.7.

use super::*;

#[test]
fn commit_msg_hook_starts_with_a_shebang() {
    assert!(commit_msg_hook().starts_with("#!/bin/sh\n"));
}

#[test]
fn commit_msg_hook_always_requires_an_id() {
    // One workflow: every commit references an issue or ticket id (Requirement 6.6).
    let hook = commit_msg_hook();
    assert!(hook.contains("an issue or ticket id reference is required"));
    assert!(!hook.contains("REQUIRE_ISSUE_ID"));
    assert!(!hook.contains("profile"));
}

#[test]
fn commit_msg_hook_accepts_merge_and_revert_lines() {
    // The template short-circuits generated merge and revert subjects (Requirement 6.10).
    let hook = commit_msg_hook();
    assert!(hook.contains(r#""Merge "*|"Revert "*"#));
}

#[test]
fn post_merge_hook_starts_with_a_shebang_and_pins_the_trunk() {
    let hook = post_merge_hook();
    assert!(hook.starts_with("#!/bin/sh\n"));
    assert!(hook.contains(r#"TRUNK="main""#));
}

#[test]
fn post_merge_hook_embeds_the_branch_pattern() {
    // Requirement 7.7: the sweep matches `<type>/...` topic branches.
    assert!(post_merge_hook().contains(BRANCH_PATTERN));
}

#[test]
fn post_merge_hook_guards_the_current_and_trunk_branches() {
    let hook = post_merge_hook();
    // The sweep skips the current branch and the trunk (Requirement 7.6).
    assert!(hook.contains(r#"[ "$b" = "$current" ] && continue"#));
    assert!(hook.contains(r#"[ "$b" = "$TRUNK" ] && continue"#));
}
