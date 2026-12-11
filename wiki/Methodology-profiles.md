# Methodology profiles

A methodology profile declares the project workflow shape: the grouping vocabulary, whether
grouping is required, the branch pattern, and whether a commit needs an id reference. The
profiles are fixed data, so a custom profile cannot be defined (ADR-0009).

## The five profiles

| Profile           | Grouping  | Grouping rule | Requires an id |
| ----------------- | --------- | ------------- | -------------- |
| `issue-per-task`  | ticket    | optional      | yes            |
| `epic-based`      | epic      | required      | yes            |
| `milestone-based` | milestone | required      | yes            |
| `kanban`          | none      | optional      | no             |
| `generic`         | none      | optional      | no             |

`issue-per-task` is the default. An absent `.agent/profile.yml` resolves to it.

## Select the profile

`.agent/profile.yml` names the active profile:

```yaml
profile: issue-per-task
```

The runtime reads the name once at startup. An unknown name returns an error that names the
value and the five valid names, and makes no partial change.

The profile names remain the workspace profile contract. See [Compatibility](Compatibility) before
upgrading an existing workspace.

## The grouping key

A task carries a neutral grouping key, not a mandatory epic id. `truenorth_record_task`
takes an optional `group_id` with an optional `group_kind` (epic, sprint, milestone, or
ticket). A legacy `epic_id` still maps to a group with `group_kind` set to epic.

Whether the grouping key is required depends on the active profile. `epic-based` and
`milestone-based` require it. `issue-per-task`, `kanban`, and `generic` accept a task
without it.

## Priority and estimation policies

Profiles define workflow shape, not prioritization or estimation. WSJF and BCP are
optional policies. Apply either only when project conventions, an existing
artifact, or the user explicitly selects it. Otherwise preserve dependency or
declared order and omit WSJF and BCP fields.

Shared instructions use `task`, `work item`, and `group`. User-facing output may
use the active profile's grouping word. Do not invent an epic, milestone, ticket,
or story when the profile does not require one.

## Scaffold a profile

`truenorth_scaffold_project` takes a profile name and seeds the `.agent/` tree, the git
hooks, and the `.github/` issue templates for that profile. An absent name uses
`issue-per-task`. The issue templates carry a grouping field only when the profile groups
by epic or milestone, and omit the id field when the profile requires no id.

## Branch cleanup after a merge

The generated `post-merge` hook runs only on `main`. It deletes a local branch when the
name matches the profile pattern and the branch is provably on `main`. A branch name
starts with a Conventional Commits type, the same types that the `commit-msg` hook
accepts: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`,
`chore`, and `revert`.

| Profile                               | Branch pattern     | Example         |
| ------------------------------------- | ------------------ | --------------- |
| `issue-per-task`, `kanban`, `generic` | `<type>/`          | `docs/readme`   |
| `epic-based`                          | `<type>/e<number>` | `feat/e12-auth` |
| `milestone-based`                     | `<type>/m<number>` | `fix/m3-login`  |

A branch is provably on `main` when one of these is true:

- The branch tip is an ancestor of `main`.
- `git diff main..<branch>` is empty.
- Merging the branch into `main` would produce the current `main` tree. This check finds
  a squash-merged or rebase-merged branch after `main` has moved on. It needs Git 2.38 or later. With an
  older Git, the hook uses only the first two checks.

The hook keeps every other branch, including a squash-merged branch whose change was
later reverted on `main`.

See [The lifecycle](The-lifecycle) for recording and advancing work under a profile.
