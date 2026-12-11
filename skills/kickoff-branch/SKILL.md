---
name: kickoff-branch
description: "Prepare the environment, then start a feature branch or worktree from a green baseline, or restore a clean state. Use it on a fresh clone, before starting a task, or after a failed experiment."
kind: prose
---

# Kickoff Branch

Use this skill before you write code: on a fresh clone, at the start of a task, or to get
back to a clean state. Never work directly on `main`, `master`, or another default branch.

## Setup

Run this on a fresh clone, or when tools or dependencies are missing. It must be safe to
run again.

1. Read the project's `AGENTS.md` and conventions for the required runtimes and commands.
2. Check the runtime versions, such as `node -v` or `cargo --version`.
3. Install dependencies from the lockfile, such as `npm ci`.
4. Copy `.env.example` to `.env` when the project documents it. Never commit a secret.
5. When a step fails, report the error and how to fix it. Don't assume earlier state.

## Kickoff

1. Get the task name if you don't have it. Its kebab-case slug, at most 40 characters, is
   the branch name.
2. Start from the primary repository root, on an updated and clean default branch:

   ```bash
   DEFAULT=$(git symbolic-ref refs/remotes/origin/HEAD 2>/dev/null | sed 's@^refs/remotes/origin/@@' || echo main)
   git checkout "$DEFAULT"
   git pull --ff-only origin "$DEFAULT"   # skip without a remote
   git status --short
   ```

   If the tree isn't clean, ask the user whether to commit or stash first.

3. Check for a conflict before you create anything. If the directory exists, ask whether
   to use or delete it. If the branch exists without a worktree, ask whether to reuse it.
   For a worktree whose directory is gone, run `git worktree prune`.
4. Create the worktree and branch, or a plain branch if the user prefers:

   ```bash
   git worktree add ../<task-slug> -b <task-slug>
   ```

   A worktree gets its own writer lease, so each agent that changes files needs its own.

5. Run `truenorth_verify_gate` on the new branch. If it fails, stop and take the failure to
   `fix-bug` before any forward work.
6. Report the branch, the worktree, and the green gate.

## Reset

Use this between experiments or after a failed spike.

1. Run `git status` and list the uncommitted and untracked files.
2. Ask the user to stash, discard, or keep each group. The safe default is
   `git stash push -u -m "reset-baseline"`.
3. Never run `git reset --hard`, `git clean -f`, or a force push without explicit approval.
4. Run Setup again if dependencies changed, then run `truenorth_verify_gate`.

## Verify

The required tools report their versions, the work is on a non-default branch or
worktree, and `truenorth_verify_gate` passed there.

Next: develop-tdd
