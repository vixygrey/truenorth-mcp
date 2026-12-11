---
name: security-review
description: 'Security analysis of code changes. Traces data flow and detects injection, auth bypass, secrets exposure, and unsafe deserialization across files. Use it when reviewing pending changes, before release-branch, during verify-work, during orchestrate-work threat modeling, or when the user says "security review".'
kind: prose
---

# Security Review

Use this skill to scan a change for vulnerabilities and write an evidence-backed report.
It needs git context: a branch with a merge-base, or a diff. It writes only the report.

When it runs alongside `review-change`, give each scan its own detached git worktree so
they don't race on the same index.

## Scan

1. **Scope:** get the diff from `get_git_context` and record the commit range. Find the
   languages and frameworks from the dependency files.
2. **Context:** find the project's existing security patterns, sanitization, trust
   boundaries, and auth model.
3. **Assess:** trace attacker-controlled input to each sink. Check auth boundaries,
   crypto, deserialization, and path operations. The categories are SQL injection, XSS,
   SSRF, command injection, auth bypass, unsafe deserialization, path traversal, IDOR,
   weak crypto, secrets exposure, template injection, NoSQL injection, and fail-open
   verify commands. See
   [REFERENCE-vuln-categories.md](REFERENCE-vuln-categories.md) for each pattern.
4. **Classify:** score each candidate with
   [REFERENCE-confidence-rubric.md](REFERENCE-confidence-rubric.md). Exclude a candidate
   only when a hard rule in [REFERENCE-false-positives.md](REFERENCE-false-positives.md)
   proves it safe. A path that could be `HIGH` or `CRITICAL` and isn't proven either way
   goes under `Needs investigation`, never into silence.
5. **Report:** write the three sections below.

For SQL, treat a query as vulnerable unless you can prove the developer wrote all of it,
with no attacker-reachable interpolation. The SQL section of the categories reference has
the verdict for each kind of query source.

## Report

Start with the commit range the report covers, so later gates can tell whether it matches
the current diff.

1. **Confirmed findings:** `File:Line - Severity - Category - Confidence`, then the exploit
   scenario, the evidence, and the fix.
2. **Needs investigation:** file and line, potential impact, category, and confidence,
   then the suspected path, what's uncertain, and the evidence that would confirm or
   exclude it.
3. **Excluded:** each candidate and the hard rule that proves it isn't a finding.

Severity is the impact if the path is real. Confidence is how strong the evidence is.
Don't lower severity because confidence is low.

`verify-work` and `release-branch` block on an unresolved confirmed `HIGH` or `CRITICAL`
finding, or on a `Needs investigation` item at that impact with no disposition.

## Verify

The report exists and names its commit range. Every potential `HIGH` or `CRITICAL` path is
under exactly one section, and each exclusion cites a hard rule. A new detection rule maps
to a CWE and has a positive and a negative fixture, as the categories reference describes.
