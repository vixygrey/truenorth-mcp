---
name: plan-work
description: "Turn a bounded scope into registered tasks, each with a spec, a task ledger, and a runnable verify command, plus a test plan for risky work. Also route a mid-release change. Use it after elaborate-spec, or when requirements or priorities change."
kind: prose
---

# Plan Work

Use this skill once `.agent/product/scope.yml` exists, or when a requirement or priority
changes mid-release. It writes the planning artifacts under `.agent/tasks/` and registers
each task through `truenorth_record_task`. Every task needs a verify command that proves
its behavior, because the gates run it.

Work through the modes in order for new work. Use Change for an update to existing work.

## Release index

1. Read the scope and `.agent/tasks/release-plan.json`.
2. Add release metadata and, only when the work needs grouping, a `groups[]` entry with a
   stable `group_id`, a `group_kind`, a title, and a `capsule_dir` under `.agent/tasks/`.
3. Keep every existing `tasks[]` entry exactly as it is. `truenorth_record_task` owns it.
4. Keep the user's or the dependencies' order. Apply WSJF or another priority policy
   only when the project or user selects it. See [REFERENCE.md](REFERENCE.md#wsjf).

## Slice

1. Cut the thinnest vertical work items that each deliver something a user can see. A
   horizontal layer, or an item that delivers value only after a later one, isn't a
   work item.
2. Register each item with `truenorth_record_task`, sending only `task_name`,
   `verify_command`, and, for grouped work, `group_id` and `group_kind`. Reuse one exact
   existing record. A duplicate or conflicting match blocks planning.
3. Write the manifest `group.yml` in the capsule: the group's capsule for grouped work, or
   `.agent/tasks/<task-id>/` for ungrouped work. Use the issue number as `task_id`. Copy
   the exact registered name and command, and reserve `<task-id>-spec.md` and
   `<task-id>-tasks.yml`. See [REFERENCE.md](REFERENCE.md#manifest).

## Test plan

For P0 or P1 work, write `.agent/tasks/<capsule>/test-plan.md` before the specs. Map each
observable behavior to a risk from P0 to P3, place each scenario at the lowest test level
that proves it, and give every P0 and P1 behavior an owner task and a runnable check.
Use only task ids from the manifest. See [REFERENCE.md](REFERENCE.md#test-plan).

## Work item

For each work item, write the two reserved files and nothing else.

1. Explore the affected modules, existing test patterns, and dependencies. Check an
   external API's signature in its official docs, or run `grill-me` in Docs mode.
2. Draft steps that each leave the code working, have one observable outcome, and end
   with one runnable `verify:` command. A check that only reads source text, sees
   non-empty output, or watches a mock echo its input doesn't count.
3. Write the spec and the task ledger. Every task starts `status: failing` with a risk.
   Keep the scenario ids and risks from `test-plan.md`. A task marked `security: medium`
   or higher verifies that affected paths have no new findings.
4. Tag each requirement `ADDED`, `MODIFIED`, `REMOVED`, or `RENAMED`. The last three state
   the behavior before and after.
5. Tag each new external package `[OK]`, `[SUS]`, or `[SLOP]`. The last two need the
   user's approval.
6. Check that the task id matches across the manifest, both files, and the spec, and that
   every scenario id resolves. Confirm the order and the verify commands with the user.

## Change

When a requirement or priority changes mid-release:

1. State the change and the problem it solves, and find the affected tasks and groups.
2. Classify it as `ADDED`, `MODIFIED`, `REMOVED`, or `RENAMED`, with the behavior before and
   after.
3. Update the artifacts in the order of the modes above, from the release index down to
   the work-item files. Show the user the proposed ordering change before you apply it.
4. Reopen an existing task or bug for a regression in shipped work. Don't create a
   duplicate.

## Verify

Each task resolves to one runtime record, one manifest entry, one spec, and one ledger with
matching ids. Every task has a runnable verify command, and every P0 and P1 behavior has a
scenario with an owner.

Next: kickoff-branch
