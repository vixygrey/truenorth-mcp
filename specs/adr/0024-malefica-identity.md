# ADR-0024: Rename TrueNorth to Malefica and Adopt a Tribunal Identity

**Status:** Accepted
**Date:** 2026-12-11
**Amends:** ADR-0023 (the rule that new ADRs wait for outside users)
**Related:** ADR-0019, ADR-0022, ADR-0023
**Issue:** #722

## Context

ADR-0023 refocused the project on verification and provenance. The server runs the
command and observes the exit code itself, so the agent cannot fake a passed gate. The
name TrueNorth describes guidance. The product now refuses to trust the agent and demands
proof. The name does not describe that.

The maintainer's other projects share one identity style. [Hexward-MCP](https://github.com/vixygrey/hexward-mcp) (its ADR-0030)
renamed every identifier to the project name, kept model-facing text plain, and put the
theme everywhere a person reads. This project adopts the same rules.

The new name is Malefica, after the _Malleus Maleficarum_. The theme is an inquisitorial
tribunal. The agent's claim is the accused. Only the server's observed exit code acquits
it.

On 2026-12-11 the names `malefica-mcp` and `malefica` were free on npm and crates.io, and
`vixygrey/malefica-mcp` was free on GitHub. The GitHub account `malefica` belongs to an
unrelated user. The `@malefica-mcp` npm scope must be claimed before the rename.

ADR-0023 says new ADRs wait for outside users. A rename changes every public identifier
and the 3.0.0 contract, so it needs a record. This ADR is an exception to that rule.

## Decision

### The name

The project is Malefica. The repository is `vixygrey/malefica-mcp`. The rename ships in
3.0.0, the clean break that ADR-0023 already plans. It lands after the phase 2 removals,
so no removed feature is renamed.

### Identifiers follow the name and stay plain

Every identifier that contains the old name takes the new name. No identifier takes a
themed word.

| Surface                 | Before                           | After                          |
| ----------------------- | -------------------------------- | ------------------------------ |
| npm package             | `truenorth-mcp`                  | `malefica-mcp`                 |
| npm platform packages   | `@truenorth-mcp/<platform>`      | `@malefica-mcp/<platform>`     |
| Executable              | `truenorth-mcp`                  | `malefica-mcp`                 |
| Rust crate and library  | `truenorth-mcp`, `truenorth_mcp` | `malefica-mcp`, `malefica_mcp` |
| MCP tool prefix         | `truenorth_`                     | `malefica_`                    |
| Resource URI scheme     | `truenorth://`                   | `malefica://`                  |
| Environment prefix      | `TRUENORTH_`                     | `MALEFICA_`                    |
| Installed adapter files | `truenorth-check-edit.*`         | `malefica-check-edit.*`        |
| Server type             | `TrueNorthServer`                | `MaleficaServer`               |
| Workspace directory     | `.agent/`                        | `.malefica/`                   |

The part of each identifier after the prefix does not change. The tools are
`malefica_verify_gate`, `malefica_tdd_cycle`, `malefica_record_task`,
`malefica_record_bug`, and so on. The resources are `malefica://state`,
`malefica://cockpit`, and `malefica://conventions`. The variables are `MALEFICA_ROOT`,
`MALEFICA_VERIFY_CMD`, and `MALEFICA_GATE_ENV_ALLOWLIST`. The gate configuration is
`.malefica/config/gates.yml`.

The workspace takes the project name for two reasons. ADR-0023 says the product writes
only its own files, and `.agent/` is a generic name that another agent tool can claim.
A reviewer who sees `.malefica/` in a diff also knows which tool owns the file.

### Model-facing text stays plain

These surfaces use the agent register in `CONVENTIONS.md` and contain no themed word:

- MCP tool names, tool descriptions, input schemas, and tool results.
- Resource contents and MCP initialization instructions.
- Hook and adapter messages, including the `check-commit` and `check-edit` output.
- Error messages, error codes, and receipt fields.
- Skill files.

A themed word costs the model a guess at its meaning on every call. Smaller models pay
the most.

### The lexicon

The theme lives in the reader register: the README, the wiki, the site, and CLI help.
CLI errors and output and release notes stay in the strict register, as `CONVENTIONS.md`
sets, because a release note is a record of change. Each themed word has a plain alias,
and the documents show both the first time a page uses the themed word.

| Plain                             | Themed                                             |
| --------------------------------- | -------------------------------------------------- |
| verify gate                       | the Ordeal                                         |
| TDD cycle                         | the Inquisition                                    |
| red, green, and refactor steps    | Accusation, Vindication, Purification              |
| gate receipt                      | a Verdict                                          |
| signed receipts bound to a commit | the Dossier                                        |
| project cockpit                   | the Tribunal                                       |
| release plan                      | the Docket                                         |
| bug record                        | an Indictment                                      |
| commit check and edit check       | the commit Interdict and the edit Interdict        |
| writer lease                      | Custody                                            |
| lease conflict                    | the worktree is in Custody                         |
| skill library                     | the Malleus                                        |
| a skill                           | a treatise                                         |
| `CONVENTIONS.md`                  | the Canon                                          |
| this repository's ADRs            | Edicts (document titles only, paths do not change) |

The ontology and the `truenorth://adr` resource are removed by ADR-0023, so the lexicon
has no entry for them. The six-phase lifecycle and `truenorth_advance_phase` are removed
in phase 2 (#721), so the lexicon has no phase names.

"Attestation" is not used as a themed word. ADR-0018 uses it for build artifact signing.

Hexward is used beside Malefica in the same projects. A themed word has one meaning
across both lexicons, or appears in only one of them. Hexward uses "seal" for an undo
point and "oath" for an approval, so Malefica uses neither. "Petition" means a feature
request in both projects.

### CLI commands

Commands that other programs call keep only their plain names: `serve`, `check-commit`,
`check-edit`, and `adapters print`. Two commands that a person runs get a themed alias:

| Plain (primary) | Themed alias |
| --------------- | ------------ |
| `init`          | `convene`    |
| `check-config`  | `examine`    |

The plain name is primary in help text and in every install instruction. People copy
install commands from registry listings and client documentation, so those commands stay
plain.

### Community

- The Code of Conduct is titled The Covenant. It keeps the substance of the Contributor
  Covenant, with attribution, and includes the boundary rule below.
- The issue templates are Grievance (bug report) and Petition (feature request).
  Security reports go to private vulnerability reporting.
- Labels stay plain. Contributors filter on them, and GitHub surfaces `good first issue`
  and `help wanted` only under those exact names.

### Taglines

The README leads with "The Hammer of Hallucinations. Gates the model can't fake." The
other approved taglines are:

- "Protocol-enforced orthodoxy for coding agents. Exit 0 or heresy."
- "Trust nothing the model claims. Verify every gate by ordeal."

### Shared identity rules

`CONVENTIONS.md` gains an Identity section with the rules this project shares with
Hexward. A change to those rules is made in both repositories together.

### Boundaries of the theme

- The theme draws on the tribunal as an institution. The accused is always the agent's
  unverified claim.
- No text jokes about, or makes light of, the people who were persecuted, tortured, or
  executed in historical witch trials.
- Safety text, security advisories, and `SECURITY.md` stay in the strict register with no
  themed word.

## Consequences

- Every MCP client configuration, environment variable, and resource URI changes at
  3.0.0. The Compatibility page lists each change. There are no outside users, so no
  alias for the old names ships.
- `truenorth-mcp` is deprecated on npm with a message that points to `malefica-mcp`.
  The GitHub rename keeps redirects from the old URLs.
- The client certifications under `compatibility/` are rerun under the new name.
- Earlier ADRs, release notes, and historical bundle manifests keep the old name. They
  are records of what was true when they were written.
- Some readers, including some compliance reviewers, may dislike the theme. The plain
  model-facing surfaces and the strict register on safety text limit that cost. The
  maintainer accepts the rest.
