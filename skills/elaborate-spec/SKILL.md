---
name: elaborate-spec
description: "Turn a rough idea into a bounded scope: clarify it with the user, check for prior art, measure the impact on existing code, and confirm the plan is ready to build. Use it before planning a feature, or to check an incoming plan or PRD."
kind: prose
---

# Elaborate Spec

Use this skill before planning: to shape a rough idea, or to check a plan someone hands
you. Write no code here. The output is `.agent/product/scope.yml` and a readiness verdict.

## Clarify

1. Let the user describe the idea in their own words. Note the problem, who it affects,
   what success looks like, and any constraints they name.
2. Ask one question at a time: the current behavior that prompted this, what's in and out
   of scope, the happy path and key failures, and constraints on performance,
   compatibility, or decisions already made.
3. When the request has two or more valid readings, list them with your recommendation
   and ask the user to choose. Don't guess.
4. Probe hidden assumptions, such as what happens when a dependency fails.
5. Summarize in three to five bullets: the problem, the main flow, the constraints, the
   success criteria, and what's out of scope. Ask the user to confirm.

## Scope

Write `.agent/product/scope.yml`. If it exists, refine it with the user's approval.

- `core_value`: one sentence.
- `in_scope`: each item maps to a future task or group.
- `out_of_scope`: each exclusion with its reason (deferred, low value, too risky, or
  blocked).
- `constraints`, `success_criteria`, and `key_decisions` with their rationale.

Scope says what and why, never how. "Store user profiles" is scope. "Use PostgreSQL" is
an implementation detail for the plan.

## Prior art

Before committing to new code or a new dependency, search this repository, the skills
(`search_skills`), the package registries, and the official docs. For a library you'll
integrate, read its source or docs for the real API shape. Record each candidate in a
`prior_art` list in the scope, with its source and a verdict: adopt, extend, compose, or
build. A build verdict says why the others don't fit. See [REFERENCE.md](REFERENCE.md).

## Impact

When the change touches existing code that has callers, measure its reach first.

1. Name the symbol, module, or file you'll change.
2. Find every reference, with your editor's symbol references when available and
   `git grep` otherwise. Search the whole tree, not a guessed source folder.
3. Map each caller to its task in `.agent/tasks/release-plan.json`, and find the tests
   that exercise the target.
4. Rate the risk: low for at most two callers, all tested. Medium for three to ten
   callers or partial coverage. High for more than ten callers, a shared interface, or no
   tests.
5. For a high risk, settle the design with `grill-me` before planning.

## Ready check

Before planning starts, confirm:

- The scope has in-scope items, exclusions, and observable success criteria.
- The work splits into vertical slices, not layers.
- `.agent/config/gates.yml` has a `verify` command and a `test` template, committed.
  Without them no TDD step or gate can run. See the install docs.
- The project's `AGENTS.md` names the integration mode, `solo-git` or `team-pr`.
- A plan in a foreign format goes through `migrate-spec` first.

Report each gap with the question that closes it, and ask them one at a time. The verdict
is `READY` when every item holds and `NOT READY` with the open gaps otherwise.

## Verify

`.agent/product/scope.yml` exists with `out_of_scope` and `success_criteria`, and the
verdict is `READY`.

Next: plan-work
