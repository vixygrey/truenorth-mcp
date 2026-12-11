# Skills: Sustain

The Sustain phase keeps the project and its own tooling healthy across sessions. The skills
group into session and context management, agent delegation, document authoring, and
catalog maintenance.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

---

## Session and context

### session-state

Track decisions and progress in `.agent/tasks/state.json` to prevent context rot.

- **What it does**: maintains a single source of truth for the session (the active flow,
  the git block, the handoff, the cycle counters), reads and writes it through the
  `truenorth://state` resource, and provides strategic compaction and a universal checkpoint
  pattern. It absorbs the reset-state and compact-state operations.
- **When to use it**: at the start of a session to load context, and whenever a significant
  decision or milestone is reached.
- **Hard gate**: the session state must stay synchronized with the git state. On a
  conflict, halt and ask.
- **Context strategies**: it implements isolation and state compaction. Compaction archives
  durable decisions and keeps only current handoff state. It does not change prose style.
  `survey-context` handles selection, and the conventions ensure token-efficient writing.

### reset-baseline

Restore the project to a known clean state between runs or experiments.

- **What it does**: lists uncommitted and untracked files, asks stash/discard/keep per
  category with a safe stash default, re-runs `setup-environment`, and re-runs the test
  baseline.
- **When to use it**: between benchmark runs, after a failed spike, or for a clean working
  tree.
- **Hard gate**: confirm with the user before any destructive git operation. Never
  `reset --hard` without explicit approval.

---

## Agent delegation

These two are a deliberate pair. The distinction is stated in both.

### delegate-task

Delegate one complex task to a single subagent, with a two-stage review before merging.

- **What it does**: writes a minimal self-contained brief (goal, in scope, out of bounds,
  constraints, verify, prior decisions), spawns the subagent with a fresh context
  (iterative, max three cycles), reviews the output report (stage 1) then the diff (stage
  2), and decides accept, revise, or reject.
- **When to use it**: when a single complex task needs careful oversight before the result
  is accepted. It is sequential, one agent at a time.
- **Hard gate**: delegated work must have clear success criteria and a verify command the
  delegate can run independently.
- **Related**: `dispatch-agents` for parallel, decoupled tasks with no inter-task review.

### dispatch-agents

Dispatch multiple subagents in parallel on independent tasks.

- **What it does**: confirms task independence, writes typed task briefs (an Orca message
  protocol with task_brief, checkpoint, result, circuit_open envelopes), dispatches all
  agents in one message, applies a circuit breaker (stop a task after three consecutive
  failures), and integrates the accepted results.
- **When to use it**: when the tasks are truly decoupled and speed matters.
- **When not to use it**: when one task depends on another, or the tasks share a file.
- **Hard gate**: agent work must be parallelizable with explicit synchronization points. Do
  not dispatch work with hidden dependencies.
- **Related**: `delegate-task` for sequential single-task oversight. On a silent stall,
  invoke `diagnose-stall`.

---

## Document authoring

## Catalog maintenance

These skills maintain the skill library itself. This is the runtime governing its own
tooling with the same discipline it applies to a target project.

### compose-workflow

Chain multiple skills into a custom workflow recipe.

- **What it does**: interviews for the goal and phases, writes a YAML workflow recipe (name,
  command, description, skills, verify), registers it in the state, and maps it to a stack
  command. It defines a terminal-state taxonomy (success, no-op, blocked, exhausted) and
  ships a Standard Recipe Library (for example `/ship` = audit-code, commit-message,
  release-branch).
- **When to use it**: when a project repeats a non-standard skill sequence, or wants a
  documented playbook beyond the `orchestrate-project` modes.
- **Hard gate**: a workflow is orchestration, not automation. Do not create one for a task
  that should be a single skill.

### migrate-spec

Detect a foreign spec artifact and transform it into the project YAML layout.

- **What it does**: auto-detects the source framework (GSD, spec-kit, or BMAD) by
  fingerprint, inventories the artifacts, transforms them one at a time with diffs and
  confirmation into `.agent/` and `specs/`, tracks source IDs as first-class YAML fields,
  and regenerates the state file. No code is written.
- **When to use it**: when migrating foreign spec docs.
- **Hard gate**: never overwrite an existing `specs/` file without explicit confirmation;
  merge, do not clobber. It also stops and asks on a partial artifact set, a wrong trigger,
  a stale source, or active divergence.
