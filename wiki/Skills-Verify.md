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

### enforce-first

Apply the F.I.R.S.T test-quality rubric to a test suite.

- **What it does**: applies the canonical F.I.R.S.T rubric from CONVENTIONS.md (Fast,
  Independent, Repeatable, Self-Validating, Timely), identifies violating tests, and fixes
  them.
- **When to use it**: when `develop-tdd` is writing tests, or when test quality needs a
  check. It is typically invoked internally by `develop-tdd`, and can run standalone.
- **Modes**: default (all five criteria), or `--quick` (Fast, Independent, Self-Validating
  only, used by `execute-group` after the audit gate).
- **Hard gate**: all enforcement checks (lint, typecheck, tests, coverage) must pass. Do
  not disable a check to reach green.

## The review chain

### audit-code

A self-review checklist the coding agent runs on its own work before dispatching a
reviewer.

- **What it does**: reads active project conventions, ranks changed files by
  churn, and reports concrete defects across correctness, security, performance,
  clarity, scope, dependencies, and test evidence. A style or size preference
  cannot block without a convention violation or demonstrated consequence.
- **When to use it**: before `request-review`, before committing, or on a
  code-quality request.
- **Modes**: default risk-scaled audit, `--quick` for eligible P2/P3 changes,
  `--gate` for a blocker-only CI verdict, and `--parallel` for isolated checks.
- **Hard gate**: each failure names its location, consequence or violated
  convention, evidence, and remediation. Pass means no concrete blocker remains.
- **Handoff**: gate READY, next `commit-message`. When it passes, suggest
  `request-review`.

### request-review

Dispatch fresh reviewer agents with clean contexts. Reviewer count and focus
follow story risk.

- **What it does**: prepares a self-contained brief and dispatches two
  independent reviewers for P0, one reviewer for P1 through P3, and an additional
  security or domain specialist when the affected boundary requires it.
- **When to use it**: after `audit-code` passes, before committing, or for an
  independent audit.
- **Inputs**: diff, feature behavior, active conventions, risk, verify command,
  and behavior evidence.
- **Outputs**: independent reports whose findings are blocking, non-blocking, or
  advisory.
- **Hard gate**: every risk-required reviewer completes, required verification
  passes, and no blocking finding remains unresolved. No percentage score is
  used. Five unsuccessful rounds require a human decision.
- **Handoff**: `respond-review` for all findings.

### respond-review

Act on reviewer feedback systematically.

- **What it does**: reads every finding, preserves or assigns its blocking,
  non-blocking, or advisory class, resolves blockers first, records every
  disposition, and runs the required suite.
- **When to use it**: after `request-review` returns a report.
- **Hard gate**: every reviewer comment must be addressed and no blocker may
  remain open. Fix it, document evidence-backed disagreement, or ask for
  clarification.
- **Handoff**: `commit-message`.

---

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
  `Confirmed findings`, `Needs investigation`, and `Excluded`.
- **When to use it**: when reviewing pending changes, before `release-branch`,
  during `verify-work`, during `execute-group` threat modeling, or on request.
- **Hard gate**: requires git context. Confirmed unresolved HIGH/CRITICAL
  findings block. An uncertain potentially HIGH/CRITICAL path remains visible
  under `Needs investigation` and requires explicit disposition before release.
  Confidence alone never suppresses either class.
- **Integration**: it touches `execute-group`, `plan-work`, `plan-release`,
  `audit-code`, `request-review`, `fix-bug`,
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
- **Hard gates**: a missing, unreadable, unsupported, stale, or materially
  incomplete report fails. A failed receipt remains authoritative.
- **Waivers**: WAIVED requires an explicit approval with owner, rationale, scope,
  and timestamp. Missing evidence is not a waiver.
- **Handoff**: route evidence gaps to their planning, implementation, or
  verification owner. A passing or validly waived gate hands off to
  `release-branch`.
