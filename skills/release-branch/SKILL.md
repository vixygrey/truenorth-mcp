---
name: release-branch
description: "Write the commit messages and land a finished branch through the project's solo or pull-request route, after the verify, security, and traceability gates. Use it when work is ready to commit, merge, or open a PR."
kind: scripted
verify: bash skills/release-branch/scripts/tests/run.sh
---

# Release Branch

Use this skill when work is verified and ready to commit or land. Every merge, push, tag,
publish, and cleanup needs its own explicit approval, checked by
`scripts/check-route.sh` immediately before the action.

## Commit messages

1. Read `git status`, `git diff`, and `git diff --cached`. Use the conversation to spot a
   breaking change the diff doesn't show.
2. One logical change is one commit. Split a diff that mixes concerns, one type each.
3. Write `type(scope)!: description`: imperative, lowercase after the prefix, no trailing
   period. The body explains why. Mark a breaking change with `!` and a
   `BREAKING CHANGE:` footer. See [REFERENCE.md](REFERENCE.md#message-format).
4. State the release bump: `fix` and `perf` are a patch, `feat` is a minor, a breaking
   change is a major, and the other types release nothing.
5. Follow `CONVENTIONS.md` for attribution. A standard `Co-authored-by:` trailer is fine
   when the project allows it. Never invent an author.
6. Commit only when the user asks. Stage specific files, not `git add .`.

The `commit-msg` hook checks the format and, under the default profile, the issue
reference. It also blocks an implementation commit with no TDD green step since the last
commit. Don't bypass it with `--no-verify`.

## Route

Use the integration mode the project's `AGENTS.md` names. If it names none, ask the user.
Never infer or switch it.

| Mode       | Route                                   |
| ---------- | --------------------------------------- |
| `solo-git` | Fast-forward the default branch locally |
| `team-pr`  | Push, open a PR, then rebase-merge it   |

Check the route without side effects first:

```bash
bash skills/release-branch/scripts/check-route.sh --mode "$MODE" --action inspect
```

## Before landing

1. Run `truenorth_verify_gate`. Confirm the branch isn't the default branch, the tree is
   clean, the commit range isn't empty, and every commit follows Conventional Commits.
2. Run the project's coverage command. Compare it with
   `advisory.quality_gates.coverage` in `.agent/config/rules.yml`. Missing thresholds or a
   missing report block the release. Never lower a threshold.
3. Make sure a `security-review` exists for the current diff, with no unresolved `HIGH` or
   `CRITICAL` finding and a disposition for every high-impact open question.
4. Run `trace-requirement` in gate mode. `FAIL` blocks, `CONCERNS` needs the configured
   override, and `WAIVED` needs an owner, rationale, scope, and timestamp.
5. Read every commit in the range for intent and secrets.

## Land

- **`solo-git`:** fetch the default branch, confirm it can fast-forward, ask for approval,
  run `check-route.sh --mode solo-git --action merge --approved`, then fast-forward and
  push. See [REFERENCE.md](REFERENCE.md#solo-git).
- **`team-pr`:** push, open the PR with a Conventional Commits title, and wait for every
  required check. Ask for merge approval, run
  `check-route.sh --mode team-pr --action merge --approved`, then `gh pr merge --rebase`.
  Each commit lands unchanged, so each must build on its own. If the repository
  disallows rebase-merge, ask the user which method to use. Approval to open a PR
  doesn't approve its merge.
- **Tag or publish:** ask separately for each, then run the guard with `--action tag` or
  `--action publish`. A `v*` tag starts the release workflow, so confirm the exact tag.

After landing, confirm the commit is on the default branch and its workflows are green.
If one fails, take it to `fix-bug`. When every story in the group is done, archive its
capsule under `.agent/tasks/`.

## Clean up

List each branch and worktree you'll remove, ask for approval, run the guard with
`--action cleanup --approved`, then prune the worktree, delete the branch, and return to
the default branch. Force deletion needs its own approval. See
[REFERENCE.md](REFERENCE.md#cleanup).

## Verify

`bash skills/release-branch/scripts/tests/run.sh` passes, and `truenorth_verify_gate`
passed before landing.

Next: using-truenorth
