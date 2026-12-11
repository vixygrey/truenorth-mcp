# truenorth-mcp Conventions

The engineering conventions for this project. The MCP server serves this file as the
`truenorth://conventions` resource, so an agent working in the repo can read it live.

This project is a hard fork of `bigpowers`. It does not track or merge upstream commits.
See the "Relationship to upstream" section in `README.md`.

## First principles

1. **Do it right the first time.** Follow the best practice for the language, the
   framework, and the protocol. No hack, no workaround, no shortcut that trades
   correctness for speed. Fix the root cause, not the symptom.
2. **Protocol over prose.** Deliver behavior through a typed MCP tool or a resource,
   not a longer instruction file. A new capability is a schema-backed tool, not more
   markdown.
3. **Correctness is executable.** Pin load-bearing behavior with the
   [current design's correctness properties](ARCHITECTURE.md#correctness-properties)
   (P1 to P21) and a test. Prefer a property or golden test.
4. **Deep modules, narrow interfaces.** Hide complexity behind a small public
   surface.
5. **Token economy.** Every emitted payload costs context. Be terse in output, in an
   error, and in generated content.
6. **Model and harness agnostic.** No vendor-specific scaffolding, no vendor-directed
   meta-instruction, no assumption about the calling client. Identical content across
   clients.
7. **Disk is the source of truth.** The server is a syncing peer. Read live, write
   through, notify.

## Language and tooling

- The runtime is a Rust crate (`runtime/`), MCP over stdio.
- The distribution is a thin Node.js wrapper (`npm/`) that resolves the platform
  binary and runs it.
- Each wrapper release regenerates `npm/bundle/current.json`, retains every supported historical
  manifest under `npm/bundle/history/`, and keeps the bundle, wrapper, native package, Cargo
  manifest, and lockfile versions aligned. `node scripts/build-bundle-manifest.js --check` is a
  release gate.
- `cargo fmt` and `cargo clippy` settle Rust style. CI denies warnings. Run both
  before every commit.

## Rust standards

- Follow the official Rust Style Guide and the Rust API Guidelines. `cargo fmt` with
  default settings enforces the layout. Do not hand-format against it or add a custom
  `rustfmt` option.
- Types are explicit at a public boundary. Model states and enums. Avoid a
  stringly-typed API.
- `unwrap`, `expect`, and `panic!` are banned in library code. Return a typed
  `Result` and propagate with `?`.
- An error message must include the offending value, the expected shape, and an
  actionable remediation hint. Cite the constraint id where one applies (for example
  `[Ontology Gate C-02]`).
- A function name describes its side effect. A function that writes disk or emits a
  notification says so (`write_state`, `emit_resource_updated`), not `handle` or
  `process`.
- One responsibility per function. Early returns over nesting. No magic literal, no
  dead code. An `#[allow(dead_code)]` or other suppression must carry an inline reason.
- Files under about 300 lines, split by concern, not arbitrarily. A single cohesive
  concern may sit modestly over the guideline rather than be fragmented across files.
  A few modules do (for example `tools/catalog.rs`, `engine/ontology_scan.rs`,
  `engine/graph.rs`): each is one concern whose logic reads better whole.
- Use dependency injection over a global. Wrap a third-party crate behind a thin
  project-owned trait so a test can fake it.

## MCP tools and resources

- Every tool input is a `schemars`-derived struct with bounded constraints (length
  caps, enums, regex patterns). Reject schema-violating input and identify the
  offending field. Never perform a partial mutation on invalid input.
- Active runtime tools carry the `truenorth_` prefix (`truenorth_advance_phase`,
  `truenorth_verify_gate`). Ported legacy catalog tools keep their bare names for
  compatibility (`index_skills`, `get_skill`).
- Resource URIs use the `truenorth://` scheme (`truenorth://state`, `://cockpit`,
  `://conventions`, `://ontology`). A resource read reflects the current on-disk
  content.
- A write is transactional in spirit: on a write failure, leave the target file in
  its pre-invocation state, then emit a resource-updated notification after a
  successful write.
- A parse or validation failure is not a crash. Return a resource read error, retain
  the last good content, and keep serving the other resources.
- Preserve an unknown field on read and write, for backward compatibility. Map a
  legacy phase name (Build to Execute, Verify to Review, Release or Sustain to
  Integrate).
- The verify gate command is trusted operator configuration (`TRUENORTH_VERIFY_CMD`), never
  a verify-tool argument. It runs through `/bin/sh -c`, and the command allowlist gates the
  leading binary only. The bounded gate executor is not a filesystem, network, or hostile
  command containment boundary.
- A gate subprocess inherits only exact environment names from the built-in allowlist and
  `TRUENORTH_GATE_ENV_ALLOWLIST`. Reject credential-like and `TRUENORTH_*` additions. Never
  persist or return inherited values, and redact exact inherited values from stderr.
- The secret denylist is load-bearing for paths and produced content. Never read, echo, or
  write a value matching it (`.env`, `*.pem`, `secret`, `credentials`).

## Tests

- Tests are Fast, Independent, Repeatable, Self-validating, and Timely.
- Every new function gets a test. Every bug fix gets a regression test.
- A property or golden test is required for anything a correctness property covers.
- Test through the public interface, not private state.

## Git and commits

- Use atomic, Conventional Commits. One commit is one logical change that leaves the
  tree working. One commit is one type. When a change needs two types, it needs two
  commits.
- `main` is the trunk and is always releasable. Work on a short-lived branch off
  `main` and merge it back fast. Do not run a long-lived divergent branch.
- No direct commit to `main`. Only commit when the user asks. Stage specific files,
  not `git add .`.
- Rebase-merge every PR, so each of its atomic commits lands on `main` unchanged. Do not
  use a merge commit or a squash-merge.
- Every commit on the branch must stand on its own: it builds, passes the local gates,
  and reads as a permanent history entry. Fold a fixup into the commit it fixes before
  merging, and rebase the branch onto `main` when it falls behind.
- A commit body references its issue with `Refs #NN` or `Closes #NN`, because a
  rebase-merge does not add the PR number to the subject.
- Every unit of work starts as an issue. Open the issue before you branch. Name the
  branch and PR after the issue. Put `Closes #NN` in the PR body, or `Refs #NN` when
  the PR resolves part of the issue.
- A destructive git operation (force push, `reset --hard`, `clean -f`, `branch -D`)
  needs explicit user confirmation. Preserve the hooks.
- An AI co-author footer is allowed. Use a standard `Co-authored-by:` trailer when an
  AI agent helped. The human author still owns the commit and is accountable for it.
- See `.github/COMMIT_TEMPLATE.md` for the full format.

## Writing

This section is the single authoritative house writing policy. It sets three registers,
each matched to its reader. The policy no longer follows ASD-STE100. The earlier
STE-based rules stay in Git history and apply now only to the strict register.

### Registers

| Register | Reader     | Applies to                                                                             |
| -------- | ---------- | -------------------------------------------------------------------------------------- |
| Agent    | An agent   | Skill files, MCP initialization instructions, tool descriptions, and `AGENTS.md`       |
| Reader   | A person   | The wiki, `README.md`, `npm/README.md`, `CONTRIBUTING.md`, and the site                |
| Strict   | A reviewer | Commits, pull requests, ADRs, release notes, error messages, CLI text, and safety text |

Issues, code comments, and conversation follow the shared rules only.

Preserve literal code, identifiers, paths, flags, protocol keywords, quotations, and
proper names exactly. Do not change a contract to satisfy a prose rule. Safety text
always uses the strict register.

### Shared rules

- Use calm, technical, direct language in American English with inclusive terms.
- State facts, decisions, risks, and uncertainty plainly. Keep confidence in line with the
  evidence.
- Remove praise, sales language, filler, canned encouragement, and unsupported certainty.
- Do not use an em dash or a semicolon in prose. Expand `e.g.` and `i.e.`.
- Use one word for one meaning and one name for one concept. Define an unusual term
  before you use it.
- Prefer the precise function or feature name to a marketing term.
- Markdown tables use space-padded cells and matching delimiter widths (`| --- |`, not
  `|---|`). Tables inside fenced code blocks stay verbatim.

### Agent register

Agents load this text into their context, so every word costs tokens in every session
that uses it. Write the least text that changes the agent's behavior.

- Open each skill with one sentence that says when to use it. The `description` does the
  same, because an agent reads it to decide whether to load the skill.
- Write procedures as imperative steps. Put the condition before the action.
- Name the tool call that gates a step, such as `truenorth_verify_gate`.
- Use `HARD GATE` only for a condition that a tool, git hook, or CI check enforces, and
  name that mechanism beside it. Call every other condition a rule.
- Contractions, ordinary verbs, and normal modals are fine. Keep sentences as short as
  the meaning allows.
- Leave out warmth, rationale the agent does not need, ticket IDs, time estimates, and
  sequence labels such as "step 2 of 3".
- A rewrite or merge does not grow the text. A merged skill is shorter than the skills it
  replaces combined, and the pull request reports the word counts before and after.

### Reader register

This is the house Dracula-Sakura voice: calm, technically sharp, and warm. Keep it
polished, composed, and lightly elegant, with tasteful softness used sparingly. Avoid
roleplay, emoji, cuteness, and chirpy filler. Lead with what the reader can do, then
explain.

### Strict register

- Use an imperative for a procedure. Give one instruction per sentence, with at most
  20 words.
- Use simple present, past, or future for a description. Keep a sentence to at most
  25 words and a paragraph to one topic and six sentences.
- Prefer active voice. A descriptive passive is acceptable when the actor is unknown. Do
  not hide responsibility.
- Do not use contractions. Use `can`, `will`, and `must` as the modals, and preserve
  literal normative keywords from an external standard or protocol.
- Avoid perfect and progressive verb forms. Use an `-ing` form only as an established
  technical noun.
- Put a command or condition before its explanation. Separate actions that have
  different conditions.

### Safety and review

State the required action or condition before the risk.
Use `WARNING` for a risk of injury and `CAUTION` for a risk of damage.
Name the consequence and the prevention. Do not rely on color or tone alone.

The human writer reviews technical accuracy, terminology, and any justified
exception. Formatting and automated lint are not content approval.

## Output files

This section describes what the runtime writes in a project that uses TrueNorth. This
repository does not run TrueNorth on itself, so it has no `.agent/` workspace (ADR-0023).

The product has two layers. `.agent/` is the machine workspace.
Its guarded mutation paths stay under `.agent/`.
Human-authored narrative lives under `specs/` and remains separate from machine state.

[ADR-0019](specs/adr/0019-scoped-repository-seed-write-authority.md) defines the narrow repository-seed authority.
The MCP scaffold can create absent generated workflow files under its mutation permit.
Fresh initialization rejects its enumerated top-level set and preserves other generated path collisions.
Its empty `specs/adr/.gitkeep` marker is the only authorized `specs/` seed.
Managed upgrades can change ownership-planned generated and package-manifest paths.
They preserve local edits and unowned collisions and do not manage `specs/**`.
[ADR-0022](specs/adr/0022-harness-adapter-install-authority.md) adds the opt-in harness adapter install.
It creates absent adapter files and adds one hook entry to an existing `.claude/settings.json` or `.codex/hooks.json`.
These paths do not authorize mutation of existing human narrative or prove blanket runtime write confinement.

The cockpit lives under `.agent/tasks/`: `state.json` carries the phase and the TDD
loop, `release-plan.json` carries the recorded tasks, `execution-status.yml` carries
story status, and `bugs.json` carries external-tracker bug references. The three are
JSON, not YAML; see [ADR-0021](specs/adr/0021-cockpit-json-migration.md). `backlog.yml`
declares backlog ownership independently from the methodology profile. In `local`
mode its `backlog` list is authoritative. In `external` mode it contains only the
provider pointer, and consumers must read current work from that tracker. The
runtime never calls an external tracker in its default request path. The empty
`execution-status.yml` seed has `stories` and `development_status` maps. The domain
ontology is `.agent/ontology.yml`.

## Accessibility

Most of the runtime is a stdio MCP server with no human interface. Accessibility
applies to the CLI, the terminal output, an error message, and any docs. Do not
encode meaning in color alone. State the problem and the fix in words. Respect the
`NO_COLOR` variable and disable color when the output is not a TTY.

## Document precedence

This file is the authoritative project engineering convention and writing policy.
It applies to every contributor and agent.

1. Accepted ADRs under `specs/adr/` determine the product contract. A later accepted
   decision supersedes an earlier one.
2. `CONVENTIONS.md` determines engineering and writing policy.
3. Formatter and linter defaults determine unspecified layout.

A draft awaiting human review is not an accepted override.
Live execution status for this repository belongs to GitHub Issues and pull requests,
not a narrative or an archived checkbox.

Contributor guides and client adapters point here. They do not define competing
writing rules or another precedence order. Kiro inclusion is an adapter, not a
required source of policy. Do not import a `bigpowers` convention by default.
