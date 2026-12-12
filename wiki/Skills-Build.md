# Skills: Build

The Build phase turns a plan into working, tested code, then prepares it for release. It
is the largest phase. The skills group into the build loop, git safety, project setup, the
deploy and publish path, and a few specialized builders.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

---

## The build loop

### kickoff-branch

Prepares the environment, then starts a feature branch or worktree from a green baseline.

- **Setup mode**: checks runtime versions, installs dependencies from the lockfile, and
  copies `.env.example` when documented. It's safe to run again.
- **Kickoff mode**: starts from an updated, clean default branch, creates the worktree and
  branch, and runs `truenorth_verify_gate`. A red gate goes to `fix-bug` before any work.
- **Reset mode**: restores a clean state after asking about each group of changes, with a
  stash as the safe default. Destructive git commands need explicit approval.
- **When to use it**: on a fresh clone, at the start of a task, or after a failed
  experiment.

### develop-tdd

Test-driven development with a red-green-refactor loop over vertical slices.

- **What it does**: plans the behaviors, writes one failing test (RED), the minimal code to
  pass (GREEN), then an optional REFACTOR. It drives each transition through
  `truenorth_tdd_cycle` and each verify through `truenorth_verify_gate`. RED evidence
  stays local. Each verified test and implementation pair becomes one atomic green commit.
  Each `truenorth_tdd_cycle` step runs the project's committed test or verify command and
  passes only on the result the server observed (see [The lifecycle](The-lifecycle#execute)).
- **Test quality**: it carries the F.I.R.S.T rubric that the former `enforce-first` skill
  applied, as a reference loaded on demand.
- **When to use it**: for a feature from a group task or a bug planned in an external issue.
- **Inputs**: the active group story tasks or the external issue's TDD plan.
- **Outputs**: tested code, one atomic green commit per behavior, a passing verify.
- **Hard gates**: not on `main`. No code before a plan. RED must fail before GREEN. Never
  commit or push a deliberately failing tree. Never refactor while RED.
- **Handoff**: gate READY, next `verify-work`.

### orchestrate-work

Runs a planned scope from branch to release, coordinates subagents, and diagnoses a stalled
run. It absorbs the former `orchestrate-project`, `execute-group`, `compose-workflow`,
`dispatch-agents`, `delegate-task`, and `diagnose-stall`.

- **Run a scope**: `security-review`, `kickoff-branch`, `develop-tdd` for each task in
  dependency order, `verify-work`, `trace-requirement`, `review-change`, then `release-branch`.
  Progress goes to `.agent/tasks/execution-status.yml`.
- **Modes**: checkpoint, the default, pauses after each verified task. Autonomous continues
  without routine prompts and never approves a merge.
- **Parallel work**: only for pieces with no shared files, state, or order. Each subagent
  that changes files gets its own worktree, because each worktree has one writer lease.
- **Stalled run**: checks for a lease conflict, inspects background processes, classifies
  the stall, and recommends one recovery.
- **When to use it**: a scope with more than one task, or work that needs parallel agents.

## Git safety

### guard-git

Block a dangerous git command before an agent runs it, and enforce opt-in policy.

- **What it does**: installs a pre-command hook that always blocks the dangerous patterns
  (force push, `reset --hard`, `clean`, `branch -D`, `checkout` or `restore` of a path).
  Opt-in flags add branch protection (block a commit or push to `main`/`master`) and
  Conventional Commits enforcement. A separate pre-commit hook scans staged diffs for
  secrets.
- **When to use it**: when the user wants git-safety hooks, or to mirror the same policy
  across coding tools.
- **Inputs**: the harness hook config.
- **Outputs**: an installed hook, a blocked or allowed command.
- **Modes**: `GIT_GUARDRAILS_MODE` selects the harness contract (claude/cursor stderr and
  exit 2, or gemini JSON decision). Opt-in flags: `GIT_GUARDRAILS_PROTECT_BRANCH`,
  `GIT_GUARDRAILS_LAND`, `GIT_GUARDRAILS_CONVENTIONAL`.

## Project setup and production readiness

### senior-developer

The default engineering judgment and working baseline for repository work.

- **What it does**: supplies the engineering rules for all work, the rules for new logic and bug fixes, and how to verify and report.
  MCP initialization delivers the complete baseline automatically unless the user opts out.
- **When to use it**: throughout repository work, or explicitly through `get_skill` when
  automatic delivery is disabled.
- **Scope**: opt-out controls automatic delivery only. Independent project requirements
  and runtime safeguards remain active, and instruction delivery does not guarantee model
  compliance.

### wire-ci

Set up a GitHub Actions CI workflow with local validation.

- **What it does**: detects the project stack from its manifest and writes a
  test-build-release workflow under `.github/workflows/` from the project's own commands.
  No per-stack templates ship. It then runs a validate script that fails on bad YAML,
  missing permissions, or a broken deploy link, and dry-runs the workflow with `act` when
  it's installed.
- **When to use it**: before the first merge to main on GitHub.
- **Rule**: a project on GitHub should have CI before its first merge. On an unsupported
  forge (GitLab, Bitbucket, Codeberg, Gitea), it writes nothing and reports honestly rather
  than claiming a gate it cannot run.

## Deploy and publish

## Specialized builders
