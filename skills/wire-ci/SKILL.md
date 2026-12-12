---
name: wire-ci
description: "Set up a GitHub Actions CI pipeline with local validation. Builds the workflow from the project's own commands, marks other forges as unsupported, and validates the workflow before push."
kind: prose
---

# Wire CI

Use this skill to create or check a GitHub Actions workflow for a project, and validate it
before anything is pushed. A project on a supported forge should have CI before its first
merge to `main`.

## Forge

Resolve the forge from an explicit setting, `forge:` in `.agent/config/forge.yml`, or the
`origin` remote URL. Only GitHub is supported. On GitLab, Bitbucket, Codeberg, Gitea, or
any other forge, write nothing, say the forge is unsupported, and never claim a CI gate
passed. Offer the options: pin `forge: github` if the remote was misdetected, or write the
CI configuration by hand.

## Create the workflow

1. Find the stack from its manifest: `Cargo.toml` for Rust, `package.json` for Node,
   `pyproject.toml` or `setup.py` for Python, `go.mod` for Go. With none of them, stop and
   report the manifests you looked for.
2. Write `.github/workflows/test-build-release.yml` with lint, test, build, and release
   jobs in one `needs:` chain. Use the project's own commands and version files. No
   per-stack templates ship, so model it on the excerpts in [REFERENCE.md](REFERENCE.md).
3. Keep `name: Test Build Release`. A deploy workflow listens for that name. Deploy is
   platform-specific and isn't generated. The reference has an example to adapt.
4. Give the workflow least-privilege `permissions`, and pin each third-party action to a
   full commit SHA.

## Validate

1. Run the validate script from the reference. It checks YAML syntax, the permissions,
   and the deploy name link, and exits non-zero on any failure.
2. Dry-run with `act` if it's installed. Otherwise report that no local dry run was
   possible. Don't start a remote run without asking.
3. Run `truenorth_verify_gate` to confirm the project's own verify command still passes.
4. After the push, check the branch's run with
   `gh run list --branch <branch> --limit 1 --json status,conclusion`.

The reference lists common CI failures and their fixes.

## Verify

The validate script exits 0, the dry run passed or was reported as unavailable, and
`truenorth_verify_gate` passed.
