---
name: review
description: "Review a verified change before it lands: audit it yourself, send it to independent reviewers scaled to its risk, and resolve every finding. Use it after verify-work and before release-branch."
kind: prose
name_exception: "The strategy review (ADR-0023) names this skill. A verb-noun name such as review-change is the alternative."
---

# Review

Use this skill after `verify-work` and before `release-branch`. Audit the change yourself
first, so independent reviewers can spend their attention on correctness and design. A
review passes only when no blocking finding is open. Reviewer counts and scores never
decide it.

## Findings

| Class        | Meaning                                                                                    | Effect                     |
| ------------ | ------------------------------------------------------------------------------------------ | -------------------------- |
| Blocking     | A correctness defect, a security hole, a failing required check, or a convention violation | Resolve before passing     |
| Non-blocking | A concrete improvement whose current impact doesn't block delivery                         | Apply it or record why not |
| Advisory     | A preference, an alternative, or a question with no demonstrated defect                    | Record it                  |

Every finding names its location, consequence, evidence, and fix. A preference with no
defect or convention behind it can't block.

## Self-audit

1. Read the project's conventions. Review the files with the most recent churn first, but
   review every changed file.
2. Check the diff:
   - **Security:** no secret in the diff (see `guard-git`), no new `[SUS]` or `[SLOP]`
     package without approval, and a spot check for injection, broken authentication,
     data exposure, and misconfiguration. Run `security-review` when the change touches
     user data, authentication, or an external API.
   - **Scope:** only what was asked, no speculative feature, and no file outside the
     stated scope. A reproducible gate failure still goes to `fix-bug`.
   - **Tests:** the changed behavior has the tests or checks its risk requires, every
     bug fix has a regression test, and the tests meet the F.I.R.S.T rubric in
     `develop-tdd`'s reference.
   - **Design:** dependency direction and public boundaries follow the conventions, no
     method chains through unrelated objects, and no smell from
     [HEURISTICS.md](HEURISTICS.md) that causes a concrete defect.
   - **Cleanliness:** no dead code or commented-out blocks, and each touched file is
     cleaner than before.
3. Report each section as pass or fail. Name any check you skipped and why.

For P2 or P3 work that crosses no security, persistence, compatibility, or public API
boundary, a quick audit of correctness, conventions, and test evidence is enough. In a
non-interactive gate, print one line per section and fail only while a blocker is open.

## Independent review

Send the change to reviewers with fresh contexts, scaled to its risk. Use P1 when the
task names no risk.

| Risk | Reviewers                                                               |
| ---- | ----------------------------------------------------------------------- |
| P0   | Two, plus a security or domain specialist when the boundary needs one   |
| P1   | One, plus a specialist for security-sensitive or cross-boundary changes |
| P2   | One, focused on the changed behavior and its evidence                   |
| P3   | One light review, when the project asks for review at this risk         |

Give each reviewer the same self-contained brief: the behavior, the diff, the conventions,
the risk, the verify command, and the behavior evidence. Include the relevant threat-model
categories when there is one. Each reviewer runs the verify command and classifies each
finding. Send them in parallel and keep their contexts separate. See
[REFERENCE.md](REFERENCE.md#reviewer-brief).

## Respond

1. Read every finding before you act. Merge duplicates and keep each reviewer's evidence.
2. Resolve each blocking finding: fix it, or record evidence-backed disagreement. An
   undocumented disagreement leaves it open.
3. Apply each non-blocking finding, or record why it's deferred and link the follow-up.
4. For an advisory finding that needs a product or architecture choice, describe the
   trade-off and ask the user to apply, skip, or discuss.
5. Run `truenorth_verify_gate`, then send only the affected areas back to the reviewers.
   Stop after five rounds with an open blocker, and ask the user to decide.
6. Report each disposition: resolved, applied, deferred with its link, or skipped.

## Verify

Every required reviewer finished, every finding has a disposition, no blocker is open, and
`truenorth_verify_gate` passed after the last change.

Next: release-branch
