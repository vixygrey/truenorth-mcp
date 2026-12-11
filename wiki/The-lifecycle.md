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
order, and every step passes only on a test result the server observed. It takes `step`
(`red`, `green`, or `refactor`), `files_to_modify`, an optional `group_id`, and a test
selector: `test_file` and an optional `test_name`.

The project commits the commands in `.agent/config/gates.yml`. The agent chooses only
which test to run:

| Step     | The server runs                                    | Passes only when       |
| -------- | -------------------------------------------------- | ---------------------- |
| red      | the `test` template with the selector              | the test exits nonzero |
| green    | the `test` template with the selector red recorded | the test exits 0       |
| refactor | the full `verify` command                          | the suite exits 0      |

The `test` template uses `{file}` and `{name}` placeholders, for example
`cargo test --locked {name}`, `pytest {file}::{name}`, or `npx vitest run {file}`. The
selector values are validated against the repository and shell-quoted, so they run as
literal arguments. Red records the selector and the test file's SHA-256. Green reruns that
test, and a different selector is rejected. A failing step leaves the recorded step
unchanged and returns its gate receipt in the error data.

Green and refactor also check that the test was not tampered with since red. The checks
run before the step's command:

- The step fails when red's test file no longer exists.
- The step fails when a file gained skip markers since red. That covers red's test file,
  the step's `files_to_modify`, and every file Git reports as modified or untracked. A file
  red did not record is compared with `HEAD`. The markers are `#[ignore]` in Rust;
  `.skip(`, `.only(`, `xit(`, `xdescribe(`, and `xtest(` in JavaScript and TypeScript;
  `@pytest.mark.skip`, `@unittest.skip`, `pytest.skip(`, and `.skipTest(` in Python; and
  `Skip(`, `Skipf(`, and `SkipNow(` on `t` or `b` in Go.
- The receipt's `test_file` reports whether the test file changed or shrank. Shortening a
  test can be legitimate, so it is flagged for a reviewer, not blocked.

Detecting weakened assertions in general is out of scope.

Use `group_id` for work recorded under a task group. Each group has an independent cycle.
Omit it only when continuing a legacy unscoped cycle.

```json
{
  "step": "red",
  "test_file": "runtime/src/tools/users.rs",
  "test_name": "users::pagination",
  "group_id": "552",
  "files_to_modify": ["runtime/src/tools/users.rs"]
}
```

Run the `red` step first. The runtime checks that the test fails before you write the code,
so a green result at the red step is itself a failure. Then run `green`, then `refactor`.

Green and refactor need no selector. Keep the RED test and its failure evidence in the
local working tree. Do not commit or push a deliberately failing tree. After GREEN and
optional refactoring, commit the behavior test and implementation together as one atomic
green slice.

When the git hooks are active, the `commit-msg` hook blocks a commit that changes
implementation files unless a green or refactor step passed since the last commit. A
commit that changes only test or build files also accepts a verify gate pass. See
[The commit evidence check](Install-and-connect#the-commit-evidence-check). With a harness
adapter, edits to implementation files are also blocked until the cycle reaches red. See
[Add the edit check to an agent harness](Install-and-connect#add-the-edit-check-to-an-agent-harness).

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
