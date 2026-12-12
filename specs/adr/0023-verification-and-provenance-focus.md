# ADR-0023: Refocus on Verification and Provenance

**Status:** Accepted
**Date:** 2026-12-11
**Supersedes:** ADR-0003, ADR-0005, ADR-0006, ADR-0008, ADR-0009, ADR-0012, and ADR-0013, each when the cleanup step that removes its subject lands
**Amends:** ADR-0019
**Amended:** 2026-12-11 (remove skill tiers, #743; remove `migrate-spec`, #724)
**Related:** ADR-0018, ADR-0022

## Context

TrueNorth began as a hard fork of bigpowers and grew into a general workflow framework: a
lifecycle, methodology profiles, an ontology, skill tiers, a cockpit, and 70 skills, 64 of
them in the default set. A strategic review on 2026-12-10, held outside this repository,
assessed that position.

The review found the engineering sound and the positioning weak:

- Free, widely adopted tools already cover planning, spec workflows, and skill libraries.
  The Agent Skills format is now a shared standard, so skills alone do not set a product
  apart. Much of TrueNorth's library repeats guidance those tools ship.
- The part no workflow framework offers is evidence. TrueNorth's server runs the command
  and observes the exit code itself. That is the raw material for proving what an agent
  did, which reviewers and regulated teams cannot do today.
- The guarantee had holes. The agent chose the red-step command, green and refactor ran
  nothing, a test could be deleted or skipped between steps, and an agent could edit and
  commit without calling TrueNorth at all.
- Most skills used "HARD GATE" for conditions nothing enforced, which undercut the claim
  that TrueNorth replaces prose with protocol.

Phase 1 of this decision closed the four holes before anything else changed: committed
gate commands (#692), TDD steps that run the tests (#693), tamper checks between red and
green (#694), and commit and edit checks with opt-in harness adapters (#695).

The repository left the bigpowers fork network on 2026-12-11 and kept its issues. The
bigpowers credit stays in `THIRD-PARTY-NOTICES.md` and the README.

## Decision

TrueNorth is a verification and provenance layer for agent-written code. It proves that a
change was test-verified. It does not prescribe how an agent plans or designs work, and it
sits underneath spec frameworks such as Spec Kit, OpenSpec, BMAD, and GSD instead of
competing with them.

The work runs in four ordered phases. Each phase ends at a gate that must pass before the
next starts:

| Phase            | Scope                                                                                                                                                                                 | Gate                                                                          |
| ---------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------------------------------------- |
| 1. Harden (done) | Configured test commands, TDD steps that run tests, tamper checks, and commit and edit checks                                                                                         | No TDD step passes unless the server observed the test result                 |
| 2. Focus         | Cut the skills, reserve "HARD GATE" for enforced checks, remove ticket IDs, rewrite descriptions, trim the baseline, clean up the repository, and detect the verify command in `init` | `run-benchmark` shows that each core skill improves outcomes or drives a tool |
| 3. Prove         | Signed receipts bound to commits, a schema contract gate, a pull-request check installed by `wire-ci` with an evidence view, and an outcome benchmark                                 | The benchmark shows a clear drop in faked or skipped verification             |
| 4. Launch        | Spec framework import through read-only input paths, marketplace and registry listings, a short demo, and an approach to one team in a regulated field                                | Judge external interest about two months after launch                         |

### Skills

- The core set drops from 64 skills to 16. Each kept skill drives an enforced tool or
  supports provenance. Overlapping skills merge into it as modes, sections, or reference
  files.
- Six skills that author, measure, and maintain TrueNorth's own skills and wiki stay in the
  repository as maintainer tooling and do not ship.
- `migrate-spec` is removed too. It converted GSD, Spec Kit, and BMAD documents into
  TrueNorth's own layout, including `specs/`. Read-only input paths make that conversion
  unnecessary: a project points TrueNorth at its existing spec and decision files instead.
- The remaining skills are removed. No optional skill packs ship, so the skill-set
  options can be simplified or removed.
- "HARD GATE" names only a condition a tool, git hook, or CI check enforces, and the skill
  names that mechanism. Every other condition is a rule.
- Skills that verify, execute, or advance work name the tool call that gates them.

### Features removed

- **Ontology.** Verification and provenance do not need it. The ontology tools and
  resource, `ontology_scan`, and the optional `tree-sitter` build are removed.
- **Skill tiers.** `get_skill` rendered a skill at a `full`, `reasoning`, or `lean` tier.
  Measured across the 17 kept skills with the runtime's characters-per-4 estimate,
  `reasoning` matched `full` and `lean` came to 92.9% of it, and no evaluation showed
  equal quality at `lean`. The tier module, the `tier` argument, `TRUENORTH_TIER`, and the
  `skill_lean_tokens` cap are removed, and the project no longer claims to be token-lean.
  Short skills come from the writing rules instead. The `tool_payload_tokens` response cap
  stays.
- **Methodology profiles.** One workflow remains: today's default, `issue-per-task`. The
  profile engine and `.agent/profile.yml` selection are removed.
- **The `specs/` narrative layer.** Spec Kit writes features under `specs/`, so TrueNorth
  must not claim that directory. The `truenorth://adr` resource, the `specs/adr/.gitkeep`
  seed, the rejection of an existing `specs/`, and the `specs/` upgrade exclusions are
  removed. Projects instead configure read-only input paths for their specs and decisions,
  and TrueNorth writes only its own files.

### Release

Phase 2 ships as 3.0.0, a clean break. With no external users, removed features are
deleted rather than deprecated, and the upgrade history before 3.0.0 is dropped.

### Write authority

ADR-0019 is narrowed to the TrueNorth workspace under `.agent/` and the enforcement files
TrueNorth installs: the git hooks under `.githooks/` and the opt-in harness adapters of
ADR-0022. The review proposed narrowing ADR-0019 to `.agent/` only. That would remove the
git hook seed that the commit check depends on, so the enforcement files are kept as an
exception. The generated root narrative files and `.github/` templates are no longer
seeded.

### This repository

- TrueNorth's own working state under `.agent/` is removed and ignored. Dogfooding moves to
  the evaluation scenarios, which run in disposable workspaces.
- The repository's ADRs stay as project documentation and move to `docs/adr/`.
- The process overhead shrinks to match a solo project: the wiki drops to about five
  pages, governance folds into `CONTRIBUTING.md`, and new ADRs and evidence folders wait
  for outside users, apart from this one.

## Consequences

- Each superseded ADR keeps its text and gains a superseded status when the cleanup step
  that removes its subject lands. Until then, the runtime still behaves as that ADR
  describes.
- Users of the ontology, a non-default profile, optional skill sets, skill tiers, or the
  `specs/` layout must change their setup at 3.0.0. The Compatibility page lists each change.
- The skill library becomes mostly original work, which reduces the inherited portion
  under the MIT notice. The credit stays regardless.
- If external interest is weak about two months after launch, the provenance direction is
  reconsidered. The hardened runtime keeps its value either way.
