---
name: trace-requirement
description: "Build a versioned traceability report from task, change, test, and verification evidence, or gate a release by consuming that report. Use report mode after verification and gate mode before release."
kind: prose
---

# Trace Requirement

Use this skill to build the traceability report for planned work, or to gate a release on
it. Run `trace-requirement report` after `verify-work` and `trace-requirement gate` before
`release-branch`. Both modes own `.agent/tasks/traceability.yml`, and no other skill
writes it.

`.agent/tasks/release-plan.json` must exist. Missing, unreadable, unsupported, or stale
evidence is a failure, never a waiver.

## Report mode

Read the profile, the release plan, the work-item manifest, specification, and task
ledger, any test plan, the execution status, the verification evidence, and the Git
branch, changed paths, and commits. Resolve the manifest by the `plan-work` contract.
Write schema version 1:

```yaml
schema_version: 1
generated_at: "<ISO 8601>"
source:
  profile: issue-per-task
  git_head: "<commit>"
rows:
  - task_id: "444"
    title: "Unify traceability"
    status: in-progress
    priority: P1
    requirements: []
    implementation_evidence:
      changed_paths: []
      commits: []
    test_evidence:
      scenarios: []
      commands: []
    verification_evidence:
      receipts: []
      behavior_smoke: null
    disposition:
      state: active
      owner: null
      rationale: null
    gaps: []
summary:
  total: 1
  covered: 0
  missing_evidence: 1
  deferred: 0
  out_of_scope: 0
gate:
  verdict: NOT_EVALUATED
  evaluated_at: null
  rationale: null
  waiver: null
```

Include every release-plan task exactly once. Link implementation through Git changes and
commits, tests through scenarios and runnable commands, and verification through real
receipts and behavior-smoke evidence. Record missing evidence in `gaps`. Never infer it.

Source comments such as `task:` or `story:` are optional hints and never decide coverage.

## Gate mode

Read only the report and an explicit waiver record, if one exists. Reject the report when
its schema is unsupported or `source.git_head` differs from the branch head being
evaluated. Apply the first rule that matches:

| Condition                                                                   | Verdict  |
| --------------------------------------------------------------------------- | -------- |
| The report is missing, unreadable, unsupported, or stale                    | FAIL     |
| An active or done task lacks implementation, test, or verification evidence | FAIL     |
| A real verification receipt failed                                          | FAIL     |
| A deferred or out-of-scope row has no owner or rationale                    | FAIL     |
| The top-priority task has no test or acceptance coverage                    | FAIL     |
| A waiver with owner, rationale, scope, and timestamp covers every concern   | WAIVED   |
| Non-blocking drift or lower-priority gaps remain                            | CONCERNS |
| Every required record is present and passing                                | PASS     |

A failed grader or receipt is final, whatever model judgment says. A waiver never covers a
`FAIL`. Write the verdict, time, and rationale only under `gate`. Don't create evidence,
rerun tests, or rewrite planning records.

## Routing

- Send each report gap to the artifact's owner: planning gaps to `plan-work`,
  implementation gaps to `develop-tdd`, and verification gaps to `verify-work`.
- `FAIL` blocks the release. `CONCERNS` needs the configured explicit override.
- Next, after `PASS` or a valid `WAIVED`: `release-branch`.

## Verify

Every planned task appears once, every link cites durable evidence, the Git head is
current, and gate mode read the report that report mode wrote.
