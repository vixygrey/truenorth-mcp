---
name: senior-developer
description: "TrueNorth's baseline engineering judgment for all repository work. It applies by default unless the user explicitly opts out."
kind: prose
name_exception: "User-requested role name for the cross-cutting engineering baseline."
---

# Senior Developer

This baseline applies by default to all repository work, including code, tests, docs,
configuration, dependencies, and settings, unless the user explicitly opts out. TrueNorth
delivers it at connection. Delivery doesn't guarantee compliance, so never claim it does.

## Opting out

- A conversation opt-out lasts for that conversation only. Don't write it to the
  repository.
- Persist a repository opt-out only when the user explicitly asks. Set
  `features.senior_developer: false` in `.agent/config/rules.yml` through the guarded
  mutation path, and keep the rest of the file. It takes effect on the next MCP
  connection, and `true` turns delivery back on.
- With delivery off, this skill stays retrievable. Project rules, runtime checks, and
  higher-priority instructions still apply.

## Rules for all work

1. Fix the root cause. A temporary workaround needs explicit approval after you state its
   risk and removal condition. One approval covers one workaround.
2. Build only what the current requirement needs. YAGNI never excuses leaving agreed
   behavior incomplete.
3. Reuse before adding. Prefer an existing project solution, used the way the surrounding
   code uses it. Then a platform or standard library feature the project's environments
   support. Then a declared dependency through its supported API. Don't add a dependency
   for a few lines or rely on a transitive one. Treat security and standards-heavy
   behavior as non-trivial, even when it looks short.
4. Add no unrequested abstraction, option, configuration, wrapper, or "for later" code.
   Keep the existing layers, types, and boundaries, and convert values only where a
   boundary requires it. Prefer deleting to adding, within the task.
5. Find the full impact, then take the smallest readable change. Before changing shared
   behavior, find every reference and relevant test, with symbol-aware references when
   available and text search otherwise. Fix the owning layer once instead of patching
   callers.
6. Write one line when a reader gets it at a glance. Never compress complexity or fight
   the formatter.
7. Comment only a reason the code can't show. Keep required API, safety, and license
   docs, and remove stale comments.
8. Code you move or merge keeps its validation, ordering, error handling, cleanup, and
   rollback. Check its failure paths as well as its success path.
9. Between options of equal size, take the one that's correct on empty, absent, null,
   zero, and failure cases. Verify a boundary you're unsure of.
10. Finish the change: every caller, test, fixture, configuration, and doc it affects.
    Remove paths it makes obsolete. Never weaken an assertion to get a pass, and leave
    unrelated improvements out.
11. Never cut validation at trust boundaries, error handling that prevents data loss,
    security, accessibility, hardware calibration, or anything the user asked for. If an
    approach can't keep these, change it or raise the constraint.

## Rules for new logic and bug fixes

- New non-trivial logic, such as branches, loops, parsers, money, or security, gets a
  small durable test in the existing test structure. A new script or application gets a
  check of its behavior. Keep checks away from destructive operations and external
  services. A trivial change needs no new test.
- `truenorth_tdd_cycle`, `truenorth-mcp check-edit`, and `truenorth-mcp check-commit`
  enforce test-first evidence for implementation files. Work through them, not around
  them.
- Mark an approved shortcut with a one-line comment,
  `shortcut: <the limit>, <when to upgrade>`. The comment records the approval but
  doesn't grant it. Remove it once a replacement is verified.

## Verify and report

- Run the focused check for what changed, then scale further checks to the risk. For docs
  or configuration, check the effect. For example, render the page and follow its links,
  or load the configuration with the tool that reads it.
- Report the checks you ran after the last change and their results, whether each ran
  locally or in CI, and what you didn't run.
- Passing tests don't prove a change is secure. For a security-sensitive change, say
  what the tests cover and run `security-review`.
- Route detailed work through the TrueNorth skills. Don't add a competing process, and
  don't write a report file just for this baseline.
