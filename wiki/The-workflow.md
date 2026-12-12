# The workflow

Every TrueNorth project follows one workflow. Earlier releases offered five methodology
profiles. 3.0.0 kept the default, `issue-per-task`, and removed the rest, so there is
nothing to choose and no `profile.yml` to keep.

## Tasks and grouping

`truenorth_record_task` records a task with an optional `group_id`. When you give a
`group_kind`, it must be `ticket`. A legacy `epic_id` still maps to a group with
`group_kind` set to `epic`, so older calls keep working.

WSJF and BCP are optional prioritization policies. Apply one only when the project's
conventions, an existing artifact, or the user selects it. Otherwise keep the dependency or
declared order.

## Commits

The generated `commit-msg` hook checks that the subject follows Conventional Commits and
that the message references an issue or ticket, such as `#12` or `ABC-12`. Merge, revert,
fixup, and squash subjects skip the format and reference checks, but not the commit
evidence check.

## Branch cleanup after a merge

The generated `post-merge` hook runs only on `main`. It deletes a local branch whose name
starts with a Conventional Commits type and a slash, such as `docs/readme`, when that
branch is provably on `main`. The types are the ones the `commit-msg` hook accepts: `feat`,
`fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`, `chore`, and `revert`.

A branch is provably on `main` when one of these is true:

- The branch tip is an ancestor of `main`.
- `git diff main..<branch>` is empty.
- Merging the branch into `main` would produce the current `main` tree. This check finds a
  squash-merged or rebase-merged branch after `main` has moved on. It needs Git 2.38 or
  later. With an older Git, the hook uses only the first two checks.

The hook keeps every other branch, including a squash-merged branch whose change was later
reverted on `main`.

See [The lifecycle](The-lifecycle) for recording and advancing work.
