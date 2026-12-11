# Skills: Verify

The Verify phase proves the built thing works before it ships. The skills group into the
review chain (self-review, then independent review, then response), the UAT and evals
gates, the bug-fix chain, security, and traceability.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

A note on order: "review answers is the code good, verify answers does the built thing do
what was promised". `verify-work` runs first, then the review chain.

---

## The verification gate

### verify-work

Proves that finished work does what it promised, through `truenorth_verify_gate` and the
real product surface.

- **Task mode**: checks each `verify:` command, runs the gate, exercises at least one
  changed behavior through the real surface, runs the required risk scenarios, and
  records the evidence for `trace-requirement`.
- **Bug-fix mode**: re-runs the regression test, adds a tested recurrence guard, sweeps
  the codebase for the same defect class, and posts the resolution to the tracker issue.
- **When to use it**: a task or a bug fix is implemented and you need to show it is done.

## The review chain

### review-change

Reviews a verified change before it lands. It absorbs the former `audit-code`,
`request-review`, and `respond-review`.

- **Self-audit**: security, scope, tests, design, and cleanliness, with each failure
  naming its location, consequence, evidence, and fix. A quick audit covers low-risk
  work, and a non-interactive gate mode serves automation.
- **Independent review**: fresh-context reviewers scaled to the risk, from two plus a
  specialist at P0 to one light review at P3.
- **Respond**: resolves every blocking finding, records a disposition for the rest, and
  reruns `truenorth_verify_gate`. It stops after five rounds with an open blocker.
- **Pass rule**: no open blocking finding. Reviewer counts and scores never decide it.
- **When to use it**: after `verify-work` and before `release-branch`.

## The bug-fix chain

### fix-bug

The one path for a defect, from report to merged fix. It brings intake, root-cause
analysis, and the data-only fast path together in a single skill.

- **Intake mode**: a QA conversation that logs each bug in the external tracker and
  records a lean reference through `truenorth_record_bug`.
- **Investigate mode**: a four-phase root-cause analysis (reproduce, isolate,
  hypothesize, verify), a red-green fix plan posted to the issue, then `kickoff-branch`,
  `develop-tdd`, `verify-work`, and `release-branch`.
- **Fast mode**: a guarded one-file, five-line data fix. A change in source code still
  runs one `truenorth_tdd_cycle` slice, because the commit check requires it.
- **When to use it**: someone reports a defect, wants a QA session, or a gate turns red
  during other work.

## Security and quality

### security-review

Security analysis of code changes, tracing data flow across files.

- **What it does**: resolves scope, researches trust boundaries, assesses
  vulnerabilities, applies proven exclusions, and reports three sections:
  `Confirmed findings`, `Needs investigation`, and `Excluded`. The report names the
  commit range it covers.
- **When to use it**: when reviewing pending changes, before `release-branch`,
  during `verify-work`, during `orchestrate-work` threat modeling, or on request.
- **Blocking rule**: requires git context. Confirmed unresolved HIGH/CRITICAL
  findings block. An uncertain potentially HIGH/CRITICAL path remains visible
  under `Needs investigation` and requires explicit disposition before release.
  Confidence alone never suppresses either class.
- **Integration**: it touches `orchestrate-work`, `plan-work`,
  `review-change`, `fix-bug`,
  `verify-work`, and `release-branch`.

### trace-requirement

Build and gate one versioned traceability report from durable project evidence.

- **Modes**: `report` writes `.agent/tasks/traceability.yml`; `gate` consumes that
  exact artifact and records PASS, CONCERNS, FAIL, or WAIVED.
- **Evidence**: release tasks, work-item ledgers, Git changes and commits, test
  scenarios and commands, and real verification receipts. Source planning-ID
  comments are optional legacy hints, never required proof.
- **When to use it**: report mode after `verify-work`; gate mode before
  `release-branch`.
- **Blocking rules**: a missing, unreadable, unsupported, stale, or materially
  incomplete report fails. A failed receipt remains authoritative.
- **Waivers**: WAIVED requires an explicit approval with owner, rationale, scope,
  and timestamp. A waiver covers only non-blocking concerns, never a FAIL, and missing
  evidence is not a waiver.
- **Handoff**: route evidence gaps to their planning, implementation, or
  verification owner. A passing or validly waived gate hands off to
  `release-branch`.
