---
name: fix-bug
description: "Take a defect from report to merged fix: log it, find the verified root cause, fix it test-first, and prove the behavior. Use it when someone reports a bug, runs a QA session, or a gate turns red during other work."
kind: prose
---

# Fix Bug

Use this skill for a reported defect, a QA session, or a gate that fails during unrelated
work. The external tracker owns the bug detail. TrueNorth keeps only a lean reference,
written through `truenorth_record_bug`. Never edit `.agent/tasks/bugs.json` directly.

Pick the mode that fits, then follow it through:

| Mode        | Use it when                                                      |
| ----------- | ---------------------------------------------------------------- |
| Intake      | The user wants to report or triage several problems              |
| Investigate | One defect needs a root cause and a fix plan                     |
| Fast        | The cause is an obvious data gap and every fast-mode rule passes |

## Intake

Run this as a conversation, one issue at a time.

1. Let the user describe the problem. Ask at most three short questions: expected versus
   actual, how to reproduce it, and whether it happens every time.
2. Read the affected area for context and domain terms. Don't look for a fix yet.
3. Split the report into separate issues only when the failures are independent.
4. Create one tracker issue per bug with actual and expected behavior, reproduction steps,
   severity, and priority. For a recurrence, update the original issue instead.
5. Call `truenorth_record_bug` with the tracker's id and URL, status `open`, an existing
   task or group as `linked_ref`, and scope and priority tags.
6. Ask for the next issue until the user is done. Then investigate each one.

## Investigate

1. Read `.agent/tasks/bugs.json` for prior bugs in the same scope. If one matches, read its
   tracker issue and note whether this is a recurrence.
2. Rate the security impact from `NONE` to `CRITICAL`. For `HIGH` or `CRITICAL`, set the
   bug severity to high and record the exploit path in the issue.
3. Find the root cause in four phases and record the evidence of each in the issue:
   - **Reproduce:** minimal deterministic steps, expected and actual behavior, and logs.
   - **Isolate:** the smallest responsible module, function, or configuration. Check
     recent changes and existing tests, and bisect when it helps.
   - **Hypothesize:** rank the plausible causes, each with a test that could disprove it.
   - **Verify:** run those tests until one cause holds with reproducible evidence.
4. Don't propose a fix until one cause is verified. "It's probably X" isn't verified.
5. Post the fix approach to the issue: the minimal change, the affected interfaces, the
   risk, and an ordered list of red-green slices. Each slice names the public behavior its
   test exposes and the minimal change that passes it. Leave out file paths and line
   numbers, which go stale.
6. Call `truenorth_record_bug` again with the same fields and status `in-progress`.
7. Run `kickoff-branch`, then `develop-tdd` through the plan. Each slice passes only when
   `truenorth_tdd_cycle` observes the test fail at red and pass at green.
8. Run `verify-work` in its bug-fix mode. The fix is done only when `truenorth_verify_gate`
   passes.
9. Land it with `release-branch`, then record the bug again with status `resolved`.

## Fast

Fast mode skips the root-cause write-up, never the checks. Every rule must hold:

- The change is pure data: a missing key, a typo, a constant, or a config value.
- No signature, condition, loop, export, or interface changes.
- One file, at most five changed lines, provable with one assertion.

If any rule fails, switch to Investigate. Then:

1. Run `kickoff-branch`. Never commit on the default branch.
2. If the file is source code, run one `truenorth_tdd_cycle` slice. Red proves the data is
   missing, green proves the fix. The commit check blocks a source change without it.
3. For a data or config file, make the change and run `truenorth_verify_gate`.
4. Commit as `fix(<scope>): <description>` and say in the body why fast mode applied.
5. Land it with `release-branch`.

## Verify

The same tracker issue holds the report, the root cause, the plan, and the resolution.
`.agent/tasks/bugs.json` has one lean reference for its id. `truenorth_verify_gate` passed
after the last change.
