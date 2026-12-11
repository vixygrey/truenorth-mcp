# The lifecycle

The runtime drives a six-phase lifecycle: Discover, Design, Plan, Execute, Review, and
Integrate. This page walks one feature through it with the active tools. Each tool writes
cockpit state under `.agent/` and returns a typed result.

## Discover

Read the current state before you act. Read the `truenorth://state` resource. It reports
the active flow, the active group, the active task, the phase, and the handoff. See
[Resources](Resources) for the resource surface.

## Design

Design the change against the feature narrative in `.agent/spec/` and the ADRs under
`specs/adr/`. Design is human and agent narrative work, not a tool call.

## Plan

Record a task with `truenorth_record_task`. It takes `task_name` and `verify_command`, and
an optional grouping key.

```json
{
  "task_name": "add pagination to the users endpoint",
  "verify_command": "cargo test users::pagination"
}
```

The `verify_command` is the command that proves the task done. Record a real command, so
the verify gate can run it later. The tool appends the task to
`.agent/tasks/release-plan.json`.

## Execute

Drive the change with the Red-Green-Refactor loop. `truenorth_tdd_cycle` enforces the step
order. It takes `step` (`red`, `green`, or `refactor`), a `failing_test_cmd`,
`files_to_modify`, and an optional `group_id`.

The cycle is advisory today:

- Red runs the `failing_test_cmd` the agent sends and passes when it exits nonzero. The
  server does not check that the command runs a real test.
- Green and refactor record the step. They run no test.

Run `truenorth_verify_gate` after green for a result the server observed.
[#693](https://github.com/vixygrey/truenorth-mcp/issues/693) moves the test command into
configuration and runs it at every step.

Use `group_id` for work recorded under a task group. Each group has an independent cycle.
Omit it only when continuing a legacy unscoped cycle.

```json
{
  "step": "red",
  "failing_test_cmd": "cargo test users::pagination",
  "group_id": "552",
  "files_to_modify": ["runtime/src/tools/users.rs"]
}
```

Run the `red` step first. The runtime checks that the test fails before you write the code,
so a green result at the red step is itself a failure. Then run `green`, then `refactor`.

Keep the RED test and its failure evidence in the local working tree. Do not commit or
push a deliberately failing tree. After GREEN and optional refactoring, run the scoped
verification and commit the behavior test and implementation together as one atomic green
slice.

## Review

Run the quality gate with `truenorth_verify_gate`. It takes only the `phase` and runs the
configured project verify command through the bounded gate executor. It passes only on a
real exit code of `0` that the server observed. A timeout or non-zero exit returns an error
with a remediation hint.

```json
{
  "phase": "review"
}
```

The successful result includes `"mode": "execute"` as output. Do not send `mode` or
`test_evidence`; both fields are rejected. The gate is trustworthy because the server, not
the model, observed the exit code. The executor bounds the run with a wall-clock timeout,
a process-group kill, a working directory pinned under the repository root, a first-token
command allowlist, and exact-name environment inheritance. It retains normal filesystem
and network access and is not a hostile-command containment boundary.

## Integrate

Advance the phase with `truenorth_advance_phase`. It takes `from_phase`, `to_phase`, and an
`artifacts_summary`. The source must match the recorded phase, and the target must be its
immediate successor. An absent or `null` recorded phase bootstraps as Discover. Integrate
advances to Discover to begin the next loop.

```json
{
  "from_phase": "review",
  "to_phase": "integrate",
  "artifacts_summary": "Pagination added to the users endpoint, tests green."
}
```

The tool writes `.agent/tasks/state.json` and records the git context, then the watcher
emits a resource update for `truenorth://state`.

## Record a bug

Record an external-tracker bug reference with `truenorth_record_bug`. The external tracker
owns the bug detail. The runtime stores the reference in `.agent/tasks/bugs.json` (ADR-0010, ADR-0021).
