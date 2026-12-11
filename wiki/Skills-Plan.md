# Skills: Plan

Planning turns a bounded scope into registered tasks, each with a spec, a task ledger, and a
runnable verify command.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

## plan-work

Turns `.agent/product/scope.yml` into planned work, and routes a mid-release change. It
absorbs the former `plan-release`, `slice-tasks`, `plan-tests`, and `change-request`.

- **Release index**: release metadata and optional `groups[]` in
  `.agent/tasks/release-plan.json`. It keeps the `tasks[]` entries that
  `truenorth_record_task` owns.
- **Slice**: thin vertical work items, each registered through `truenorth_record_task`,
  with a `group.yml` manifest that reserves the spec and ledger filenames. The `task_id`
  is the issue number.
- **Test plan**: for P0 or P1 work, `test-plan.md` maps each behavior to a risk, a test
  level, an owner task, and a runnable check.
- **Work item**: the spec and the task ledger. Every step ends with a `verify:` command
  that proves its behavior.
- **Change**: classifies a change as `ADDED`, `MODIFIED`, `REMOVED`, or `RENAMED`, and
  updates the artifacts from the release index down.
- **When to use it**: after `elaborate-spec`, or when a requirement or priority changes.

### seed-conventions

Generate the agent guide and conventions for a greenfield project, and confirm the
`.agent/` workspace.

- **What it does**: interviews for the project name, stack, commands, architecture,
  conventions, never-do list, and defensive-code categories, then generates `AGENTS.md` and
  `CONVENTIONS.md` and confirms the `.agent/` layout. It uses fenced HTML-comment markers so
  handwritten content is never clobbered.
- **When to use it**: the entry point for a greenfield project, or when there is no agent
  guide yet.
- **Inputs**: the interview answers.
- **Outputs**: `AGENTS.md`, `CONVENTIONS.md`, and the confirmed `.agent/` tree.
- **Hard gate**: before any new code lands, confirm the conventions are understood.
- **Related**: the `truenorth_scaffold_project` tool seeds the full `.agent/` tree; this
  skill confirms the workspace and authors the guide.
