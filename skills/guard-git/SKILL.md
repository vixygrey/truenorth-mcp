---
name: guard-git
description: Block a dangerous git command (force push, reset --hard, clean, branch -D, checkout or restore of a path) before an agent runs it. Install a pre-command hook for the agent harness in use. Use it when the user wants git-safety hooks, to block a destructive git command in an agent, or to mirror the same policy across coding tools.
kind: scripted
verify: bash skills/guard-git/scripts/tests/run.sh
---

# Guard Git

Use this skill to install a pre-command hook that blocks a destructive git command before
an agent runs it. The hook needs `jq` on the `PATH`. Run the test harness before relying
on it.

## What the hook blocks

It always blocks `git reset --hard`, `git clean -f` and `-fd`, `git branch -D`,
`git checkout .`, `git restore .`, and `git push --force`. It allows every other command
unless an opt-in policy blocks it.

Two policies are off by default, each enabled by one environment variable:

- **Branch protection** (`GIT_GUARDRAILS_PROTECT_BRANCH=1`) blocks a direct commit or push
  to `main` or `master`. `GIT_GUARDRAILS_LAND=1` bypasses it for a deliberate land. Outside
  a git repository the check allows the command.
- **Conventional Commits** (`GIT_GUARDRAILS_CONVENTIONAL=1`) rejects a `git commit -m`
  whose subject isn't `type(scope): description` with an approved type. It skips `-F`,
  `--file`, and heredoc messages, because the subject isn't on the command line. The
  `commit-msg` hook checks those.

The pre-command hook sees only the command, not the staged diff. Secret scanning is a
separate `pre-commit` hook, `scripts/pre-commit-secret-scan.sh`, which blocks a commit
when `git diff --cached` contains a common secret pattern. `review-change` covers deeper
supply-chain review.

## Install

1. Ask whether to install for this project only or globally. The paths differ per tool.
2. Copy `scripts/block-dangerous-git.sh` and `scripts/lib/git-guardrails-core.sh` into the
   harness hooks directory, keeping `lib/` next to the script, and `chmod +x` the script.
3. Merge the harness's hook snippet from [REFERENCE.md](REFERENCE.md) into its settings
   file. Keep every unrelated key.
4. Set `GIT_GUARDRAILS_MODE` to the harness contract: `claude`, the default, or `cursor`
   for a stderr message and exit `2`, or `gemini` for a JSON decision on stdout.
5. Add a policy variable to the hook command if the user wants it.
6. For staged-diff secret scanning, copy `scripts/pre-commit-secret-scan.sh` to the
   project's `pre-commit` hook.
7. Run `bash skills/guard-git/scripts/tests/run.sh`.

## Customize

`scripts/lib/git-guardrails-core.sh` holds the policy data: `GIT_GUARDRAILS_PATTERNS`,
`GIT_GUARDRAILS_PROTECTED_BRANCHES`, and `GIT_GUARDRAILS_CC_TYPES`. The secret patterns
are `SECRET_PATTERNS` and `SECRET_LABELS` in `scripts/pre-commit-secret-scan.sh`.
[REFERENCE.md](REFERENCE.md) has the full JSON examples, merge rules, and test commands.
