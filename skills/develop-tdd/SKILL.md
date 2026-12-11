---
name: develop-tdd
description: "Build a planned behavior one test at a time through truenorth_tdd_cycle, which runs the tests itself. Use it for a task from a group plan or a bug fix plan from fix-bug."
kind: prose
---

# Develop TDD

Use this skill to implement a planned task or a bug fix. The server runs every test
itself: a step passes only on a result `truenorth_tdd_cycle` observed, and the commands
come from the committed `.agent/config/gates.yml`. You choose only which test to run.

## Before you start

- Work on a feature branch from `kickoff-branch`, never on the default branch.
- Have a plan: the task ledger from `plan-work`, or the fix plan `fix-bug` posted to the
  tracker issue. Read the group's `test-plan.md` when there is one, and do P0 scenarios
  before P1.
- Confirm with the user which behaviors you'll test and in what order.
- Design the interface for testability. See [interface-design.md](interface-design.md)
  and [deep-modules.md](deep-modules.md).

## The cycle

One behavior per cycle. Never write all the tests first: see
[REFERENCE.md](REFERENCE.md#vertical-slices).

1. **Red.** Write one test for one behavior, in a test file. Call `truenorth_tdd_cycle`
   with step `red`, the `test_file`, and the `test_name` when the project's `test`
   template uses `{name}`. Red passes only when the test fails. If it passes, the test is
   wrong. Fix it before you write any code.
2. **Green.** Write the least code that makes the test pass. Call step `green` with no
   selector. The server reruns the test red recorded and needs exit 0.
3. **Refactor.** Optionally clean up while green. Call step `refactor`. The server runs
   the full verify suite and needs exit 0. Never refactor while red.
4. **Commit** the test and the implementation together as one Conventional Commit, when
   the user asked for commits or approved a plan that includes them. Never commit a
   failing tree.

For grouped work, send the same `group_id` on every call. Each group has its own cycle.

## What the server checks

- Green and refactor fail if red's test file was deleted, or if a skip marker such as
  `#[ignore]`, `.skip(`, or `@pytest.mark.skip` was added since red.
- The receipt flags a test file that changed or shrank since red, for the reviewer.
- With a harness adapter installed, an edit to an implementation file is blocked until a
  cycle is at red or green. Write the test in its own file first. In Rust, use a separate
  `tests.rs` module unless the project sets `inline_tests: true`.
- The `commit-msg` hook blocks an implementation commit without a green or refactor step
  since the last commit.

## Test quality

- Test behavior through the public interface, not private state. A good test survives an
  internal refactor. See [tests.md](tests.md).
- Mock only I/O boundaries, never internal classes. See [mocking.md](mocking.md).
- Cover the boundaries: empty, minimum, maximum, and off by one.
- Write no speculative code. Justify each new abstraction.
- Check the tests against the F.I.R.S.T rubric in [REFERENCE.md](REFERENCE.md#first).
- For UI, test the logic test-first and verify the view as a visual slice. See
  [REFERENCE.md](REFERENCE.md#visual-slices).
- When a gate fails for an unrelated reason, take it through `fix-bug`. Don't note it and
  move on.

## Verify

After the last cycle, run `truenorth_verify_gate` and show the result. Then walk the user
through the task's manual check and wait for their confirmation.

Next: verify-work
