# Contributing to truenorth-mcp

Thank you for contributing. This guide covers the workflow. The engineering
conventions are in [CONVENTIONS.md](CONVENTIONS.md), and the commit format is in
[.github/COMMIT_TEMPLATE.md](.github/COMMIT_TEMPLATE.md).

## Workflow

This project uses an issue-first, trunk-based workflow.

GitHub Issues is the backlog source of truth for this repository.
`.agent/tasks/backlog.yml` declares that external ownership but does not cache
issue data. Read issue status from GitHub before selecting or updating work.

1. Open or claim an issue. One PR references at least one issue.
2. Create a feature branch. Do NOT commit to `main`.
3. Make atomic commits, each one a single logical change that leaves the tree
   working.
4. Open a PR. The template guides the summary, the testing, and the correctness
   properties.
5. Rebase-merge, so each atomic commit lands on `main` unchanged. Fold any fixup into
   the commit it fixes first.

External pull requests must also pass the required `External contribution review` check.
See [GOVERNANCE.md](GOVERNANCE.md) for merge, emergency, and release authority.

## Before you push

Install the root development dependencies once, then run the full local
verification:

```bash
npm ci --ignore-scripts --no-audit --no-fund
npm run preflight
```

`npm run preflight` runs the same six ownership groups as the required CI gate:
`check`, `wrapper`, `artifact-smoke`, `format`, `shell`, and `evals`. Run one or
more groups directly for a focused rerun:

```bash
bash scripts/preflight.sh check
bash scripts/preflight.sh wrapper artifact-smoke
bash scripts/preflight.sh evals
```

The command checks the default and `tree-sitter` Rust builds, wrapper tests,
native and packed artifacts, formatting, documentation, shell scripts, skill
paths, handoffs, script-bearing skills, and deterministic methodology scenarios.
It reports missing prerequisites and unsupported artifact platforms with
remediation. A scripted skill whose prerequisite is missing reports `UNAVAILABLE` and
fails the gate.

The methodology suite and baseline workflow are documented in
[`evals/methodology/README.md`](evals/methodology/README.md). Model scenarios are
opt-in and are not part of preflight.

The preflight never publishes, tags, or uses production credentials. Release
rehearsal and cross-platform publication remain CI release responsibilities.

## Maintainer skills

Six skills maintain TrueNorth's own skills and wiki, and they live in `tools/skills/`
instead of `skills/`, so the package does not ship them: `craft-skill`, `evolve-skill`,
`maintain-wiki`, `run-benchmark`, `run-evals`, and `stocktake-skills`. Load one by path
when you work on the skill library. `run-benchmark` is also the phase 2 test for keeping a
core skill (ADR-0023). The scripted-skill verifier and the skill lints cover
`tools/skills/` as well.

## Commits

- Use atomic, Conventional Commits: `type(scope): description`.
- The scope is a runtime domain: `engine`, `tools`, `resources`, `server`, `cli`,
  `wrapper`, `distribution`, `ci`, or `spec`.
- Follow `CONVENTIONS.md` for attribution. A standard AI co-author trailer is
  permitted. The human author owns the commit.

## Tests

- Every new function gets a test. Every bug fix gets a regression test.
- A property or golden test is required for anything covered by the
  [current design's correctness properties](ARCHITECTURE.md#correctness-properties)
  (P1 to P21).

## Writing

The single house writing policy is [Writing in CONVENTIONS.md](CONVENTIONS.md#writing).
It defines the agent, reader, and strict registers, terminology, safety text, and
Markdown tables.
Apply its [document precedence](CONVENTIONS.md#document-precedence).
This guide does not define another policy.

## Releases

A release is tag-driven. `runtime/Cargo.toml` is the release version source of truth. The
root npm wrapper, its optional dependencies, the four platform packages, and `Cargo.lock`
must mirror that version in the same release-preparation commit.

Before pushing `v<version>`, update those files and add
`release-notes/v<version>.md`. The note needs non-empty `## Highlights` and
`## Migration` sections. A breaking release must state command-first migration and
rollback steps.

Run:

```bash
node --test npm/test/release-version.test.js
node --test scripts/release-record.test.js
node scripts/check-release-version.js <version>
```

The release workflow verifies committed metadata and release notes, builds each native target
with pinned toolchains under Cargo `--locked`, and smoke tests both the staged executable and a
clean installation of the packed wrapper. It stages the npm packages after `release-publication`
Environment approval, captures builder evidence, and creates a draft GitHub Release with native
archives, `SHA256SUMS`, and schema version 2 `RELEASE-VERIFICATION.json`.

Staged npm packages become public only after a maintainer's 2FA approval. Run the protected
`Finalize release record` workflow after that approval. It verifies every package's registry
integrity metadata, attaches `NPM-VERIFICATION.json` to the draft release, publishes the release
to make it immutable, and confirms GitHub reports `isImmutable: true`. A protected `v*` tag must
name the current `main` commit.
