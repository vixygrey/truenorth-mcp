---
name: verify-work
description: "Prove that finished work does what it promised, through the verify gate and the real product surface. Use it when a task or a bug fix is implemented and you need to show it is done."
kind: prose
---

# Verify Work

Use this skill when a task or a bug fix is implemented. Passing tests aren't enough on
their own: the work is done only when `truenorth_verify_gate` passes and the changed
behavior works through the surface a user touches. Work on the feature branch from
`kickoff-branch`, never on the default branch.

## Task

1. Read the task ledger and the work-item spec. Note the risk, P0 to P3, and every
   promised outcome.
2. Check that each task's `verify:` command exercises the promised behavior. If one
   doesn't, send it back to `plan-work` rather than weakening the promise.
3. Run `truenorth_verify_gate`. It runs the committed verify command, which should
   include the typecheck and lint.
4. Exercise at least one changed behavior through the real surface. Run the CLI, use the
   running server or UI, or load the docs or config with their real consumer. Include a
   cold start when stale state is plausible. See [REFERENCE.md](./REFERENCE.md) for the
   cold-start and CLI checklists.
5. Run every P0 and P1 scenario from `test-plan.md`, and P2 and P3 per project policy.
6. A mismatch between expected and actual fails verification, even when tests pass.
7. Record the evidence in the task's capsule under `.agent/tasks/`, using the template in
   [REFERENCE.md](./REFERENCE.md). `trace-requirement` reads it.

Reading source text, non-empty output, mock echoes, and bare does-not-throw checks don't
count as behavior proof.

## Bug fix

Run the task steps that apply, then:

1. Re-run the regression test that captured the bug. It must pass.
2. Add at least one recurrence guard and test it: a type guard, schema validation, an
   invariant assertion, a lint rule, or a startup config check.
3. Name the defect class, not just this instance, and search the codebase for siblings.
   Fix every match in this change, or file one tracking issue that lists them. Record the
   sweep with the template in [REFERENCE.md](./REFERENCE.md).
4. Demonstrate the fixed behavior to the user and compare it with the expected behavior in
   the tracker issue.
5. Post the resolution to the same tracker issue: root cause, behavioral change, guard,
   evidence, and commit. `fix-bug` records the `resolved` status after the fix lands.

Never silence a bug with a type-ignore, `as any`, or a lint-disable. If any check fails,
fix it and run every check again from the top.

## Failure routing

- Implementation defect: `develop-tdd`, or `fix-bug` for a new bug.
- Planning mismatch: `plan-work`. Don't rewrite the promise here.
- Scope or architecture mismatch: the owning planning skill.
- Security finding: `security-review`, and block completion when policy requires it.

## Verify

`truenorth_verify_gate` passed after the last change, at least one real-surface check
matches its promise, every required risk scenario passed, and the evidence is recorded.

Next: orchestrate-work when tasks remain in the selected scope, otherwise release-branch.
