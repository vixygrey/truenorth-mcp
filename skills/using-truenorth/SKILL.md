---
name: using-truenorth
description: "Find out where the project stands and which skill to run next, from the cockpit, the git state, and the project guide. Use it at the start of a session or task, after a break, when joining an existing codebase, or when unsure what to do."
kind: prose
---

# Using TrueNorth

Use this skill to orient: at the start of a session or task, after a break, or when you
don't know the next step. TrueNorth proves that agent-written code was verified. Its
tools run the tests and gates themselves, so a step counts only when the server observed
it.

## Orient

1. Read the project's conventions through the `truenorth://conventions` resource, and its
   `AGENTS.md` for the stack, commands, and integration mode.
2. Read the cockpit through the `truenorth://state` and `truenorth://cockpit` resources:
   the phase, the active task, and the recorded TDD step.
3. Call `get_git_context` for the branch, status, recent commits, and diff.
4. Report blockers first: a failing `truenorth_verify_gate`, an open bug with no fix
   branch, a task with no verify command, or cockpit state that contradicts the working
   tree. When the state contradicts the code, ask before you assume either is right.
5. Name the phase and recommend one next skill, with why. List others in priority order.

| You find                                  | Next skill                             |
| ----------------------------------------- | -------------------------------------- |
| A rough idea, or no product scope         | `elaborate-spec`                       |
| Scope but no plan                         | `plan-work`                            |
| A plan, on the default branch             | `kickoff-branch`                       |
| A feature branch, the TDD cycle in motion | `develop-tdd` or `orchestrate-work`    |
| Implementation done                       | `verify-work`                          |
| A defect, or a red gate                   | `fix-bug`                              |
| Verified work, not yet landed             | `review-change`, then `release-branch` |

When no row fits, call `search_skills` with terms from the user's intent and pick the
best match by its description. Use `index_skills` only when you need the whole catalog.

## Existing codebase

When the project has no tech-stack note yet, build one before planning. Read the code, and
don't assume a pattern you haven't seen.

1. Read the manifests, such as `package.json` or `Cargo.toml`, for the framework, runtime,
   key libraries, and version constraints.
2. Map the entry points, the main data flow, and where business logic and I/O live.
3. Note how the code handles errors, API shapes, typing, logging, and tests.
4. Note signals for planning: inconsistencies, debt hotspots, missing integrations, and
   conventions the team follows.
5. Write the findings to `.agent/product/tech-stack.md`, and refresh it after a large
   change.

## State

The runtime owns `.agent/tasks/state.json`. Never edit it by hand. Change it through the
tools: `truenorth_advance_phase` for the phase, `truenorth_record_task` for tasks,
`truenorth_tdd_cycle` for the TDD step, and `truenorth_record_bug` for bugs. Keep open
decisions in the tracker issue or the PR, and record a lasting one as an ADR.

## Senior Developer baseline

The `senior-developer` baseline arrives with the MCP initialization instructions and
applies to all repository work. A user can opt out for one conversation without changing
files. A repository opt-out needs the user's explicit approval: set
`features.senior_developer: false` in `.agent/config/rules.yml`, then reconnect the client.
`get_skill` still returns the skill either way.

Next: elaborate-spec
