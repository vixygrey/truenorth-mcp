# Review Reference

## Reviewer brief

```text
You are an independent code reviewer.
Behavior: <what the change does>
Conventions: <the project's rules>
Risk: <P0 | P1 | P2 | P3>
Diff: <the changed files>
Verify command: <a runnable command>
Behavior evidence: <the observed result>

Review correctness, edge cases, conventions, test quality, design, security, and the
evidence. For each finding, give its location, consequence, evidence, fix, and class:
blocking, non-blocking, or advisory. Run the verify command and report the result.
```

## Disposition report

```text
Resolved (blocking): #1, #2
Applied (non-blocking): #3
Deferred (non-blocking): #4, tracked in #123
Skipped (advisory): #5, agreed with the user
Open blockers: none
truenorth_verify_gate: passed
```

## Parallel checks

To run independent checks at the same time, give each its own git worktree, so they
can't change each other's working tree. Each worktree has its own writer lease.
