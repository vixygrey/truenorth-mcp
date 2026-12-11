<!--
Title: use a Conventional Commit subject under 70 characters, for example
"feat(tools): add truenorth_verify_gate receipts". The PR merges with rebase, so
each commit on the branch becomes a permanent commit on main. Follow the house writing rules: active voice, short
sentences, approved modals (can, will, must), American English, no em dashes.
-->

# Pull Request

## Summary

State what this PR changes, in one or two sentences. Write plain past facts.

## Linked issues

<!-- One PR closes or references at least one issue. This repo is issue-first. -->

Closes #

## Type

<!-- Mark the main type of the change. Each commit still carries its own type. -->

- [ ] `feat` — a new capability (minor)
- [ ] `fix` — a bug fix (patch)
- [ ] `refactor` — no behavior change (none)
- [ ] `docs` — documentation only (none)
- [ ] `chore` / `ci` / `test` — maintenance or tests (none)
- [ ] Breaking change (major). Describe the migration below.

## Changes

<!-- List the concrete changes. One change per line. -->

-

## Testing

<!-- State what you ran and what you observed. A green gate that hides a real
problem is worse than a red one. -->

- [ ] `cargo fmt --check` clean
- [ ] `cargo clippy --all-targets -- -D warnings` clean
- [ ] `cargo test` passes
- [ ] `npm` `node --test` passes (when the wrapper changed)
- [ ] Added or updated a test for each new function and each bug fix

## Correctness properties

<!-- State the design property this change touches, or "none". -->

- [ ] P1 ontology gate
- [ ] P2 verify gate exit-0 semantics
- [ ] P3 state preservation
- [ ] P4 tier-transform invariant
- [ ] P5 no dangling references (required for any file removal)
- [ ] none

## Backward compatibility

<!-- State "none", or name every affected workspace path, tool, resource, or wire field.
For a breaking change, include the removal version, replacement, and command-first migration
steps. Release notes must repeat those migration steps. -->

## Accessibility

<!-- For CLI output, error messages, or docs. Write "not applicable" for
protocol internals and wire formats. -->

## Checklist

- [ ] The commits are atomic. Each one compiles and passes tests on its own.
- [ ] The subject and body follow the Conventional Commits format and the house
      writing rules. See `.github/COMMIT_TEMPLATE.md`.
- [ ] The branch is a feature branch. It is not a direct commit to `main`.
- [ ] Any AI co-author is credited with a standard `Co-authored-by:` trailer. The human author still owns the commits.
- [ ] Every commit is atomic, builds, and passes the gates on its own. No fixup commits remain.
