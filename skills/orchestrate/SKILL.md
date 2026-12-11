---
name: orchestrate
description: "Run a planned scope of tasks from branch to release: execute them in order, hand independent work to subagents, and recover a stalled run. Use it when a scope has more than one task, or when work needs parallel agents."
kind: prose
name_exception: "The strategy review (ADR-0023) names this skill. A verb-noun name such as orchestrate-work is the alternative."
---

# Orchestrate

Use this skill to carry a planned scope through to release, or to split work across
subagents. A single task needs only the skill for that step, such as `develop-tdd`.

## Modes

- **Checkpoint** (the default): confirm the scope and order first, and pause after each
  verified task and before any skip, reorder, or change.
- **Autonomous**: continue after each verified task without routine prompts.

Both modes stop for a failed verify or behavior check, an open security, traceability, or
review blocker, inconsistent planning files, an external dependency, a scope change, or a
destructive action. Autonomous mode never approves a merge on its own.

## Run a scope

1. Read `.agent/tasks/release-plan.json`, the scope's `group.yml`, each task ledger, and
   `.agent/tasks/execution-status.yml`. Every task needs a runnable verify command. Send
   missing planning back to `plan-work`.
2. Run `security-review` on the scope. For a change to a shared module, run
   `elaborate-spec` for its impact, and settle high-risk design with `grill-me`.
3. Run `kickoff-branch` unless the branch and its green gate already exist.
4. For each task, in dependency order:
   1. Run `develop-tdd` for each behavior, so `truenorth_tdd_cycle` observes red, green,
      and refactor.
   2. Run the task's verify command. Don't advance on a failure or wrong behavior.
   3. Record the task's status, `started_at`, and `completed_at` in
      `.agent/tasks/execution-status.yml`.
5. Run `verify-work` on the finished scope, then run `trace-requirement` in report mode.
   Missing or stale evidence blocks the release.
6. Run `review` on the whole diff, at the depth the risk requires.
7. Run `release-branch` to commit and land the scope once it's complete.

Record a blocker with the task, the failed gate, the evidence, the next action, and the
skill that owns the fix. Send a plan change to `plan-work`.

## Parallel work

Hand work to subagents only when the pieces share no files, no state such as migrations
or config, and no ordering. Otherwise run them in sequence. You keep the order, the status
file, and the final verification.

- Give each subagent that changes files its own git worktree from `kickoff-branch`. Each
  worktree has its own writer lease, so two agents in one worktree conflict.
- Brief each subagent cold, with only what it needs: the goal, the files in scope, what to
  leave alone, the verify command, and any prior decisions it depends on. Scale the brief
  to the risk. See [REFERENCE.md](REFERENCE.md#brief).
- Send independent briefs in one parallel batch. For a single task where oversight matters
  more than speed, send one subagent and review its result in two passes.
- Check each result: read its report, confirm it ran the verify command, then read the
  diff for scope, suppressed types or lints, missing tests, and conventions.
- Accept, revise with specific feedback, or reject each result. Stop retrying a task after
  three failed attempts and ask the user. Run at most three rounds in total.

## Stalled run

When a run goes quiet without finishing, diagnose before you restart anything.

1. Check for a `writer_lease_conflict`. Don't delete the lock file. Close the owning
   server, or give the second agent its own worktree.
2. List background processes with their last output and exit codes.
3. Classify the stall: waiting for approval, a blocked dependency, retries exhausted, a
   misconfigured loop, external I/O with no timeout, or unknown.
4. Recommend one recovery, such as resume, stop a process, re-send a smaller brief, or
   ask the user, with the evidence.

## Verify

Every task in the scope passed its verify command and is recorded as done, `verify-work`
and `review` passed, and `release-branch` has landed it or is waiting for approval.

Next: release-branch
