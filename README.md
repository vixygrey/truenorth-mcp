# truenorth-mcp

An active, protocol-first MCP execution runtime for spec-driven engineering
discipline. Written in Rust, distributed as a thin Node.js wrapper. Token-lean and
model and harness agnostic.

> **Credit.** TrueNorth-MCP began as a fork of
> [bigpowers](https://github.com/danielvm-git/bigpowers) by danielvm-git, under the MIT
> license. The inherited work is the skill set: the engineering discipline in the
> `skills/` directory is the upstream contribution this project builds on. The Rust
> runtime is a clean-room reimplementation and shares no code with the upstream
> TypeScript server. Thank you to the bigpowers author.

## Relationship to upstream

TrueNorth-MCP is a hard fork. Upstream is a historical ancestor, not a live
dependency. The project does not track or merge upstream commits.

- The runtime shares no code with upstream, so there is no cherry-pick surface. A
  new upstream commit is, at most, an idea. The project reimplements a good idea in
  its own architecture and style, through its normal issue-first, spec, and pull-request
  flow. It never merges an upstream diff.
- The `skills/` directory is the one inherited surface. The runtime reads it by
  format, not by content, so a skill is data the runtime parses, not code it depends on.
- The MIT license and this credit are permanent obligations the project keeps. The
  git ancestry is honest history and stays. Tightening the fork framing corrects the
  forward expectation (no merges), not the backward fact (it started here).

Do not run `git merge upstream/main`. With the divergence between the projects, a
blind merge would reintroduce the removed `bigpowers` process and conflict across
rewritten files.

## What it is

truenorth-mcp is a Model Context Protocol server. It delivers a concise Senior
Developer baseline in initialization instructions and exposes detailed engineering
discipline through typed MCP tools and resources. An agent connects over stdio,
calls a tool to advance a lifecycle phase, verify a gate, or check an ontology,
and reads the project cockpit through a resource.

## Why

An agent left to its own devices drifts. It skips the plan, writes code before a test,
declares a green build it never ran, and renames a concept halfway through. A large
markdown instruction file does not stop this, because the model can read past it, and
it burns context.

truenorth-mcp moves the discipline into the protocol. A gate passes only when the
server ran the command and saw exit 0, so the model cannot fake it. That guarantee
covers `truenorth_verify_gate`. The TDD cycle is advisory today: its red step runs a
command the agent chooses, and green and refactor record the step without running a
test. [#693](https://github.com/vixygrey/truenorth-mcp/issues/693) closes that gap. A phase advances
only through a tool that records the work. The cockpit is live state the agent reads,
not prose it interprets. The result is a workflow the runtime enforces, not one the
agent is asked to remember.

## The lifecycle

The runtime drives a six-phase lifecycle. `truenorth_advance_phase` accepts only the
recorded current phase and its immediate successor, then records the artifacts each phase
produced. Integrate advances to Discover, starting the next lifecycle loop.

1. **Discover**: understand the problem and the current state.
2. **Design**: model the domain and design the solution.
3. **Plan**: break the work into tasks, each with a verify command.
4. **Execute**: build the change under a Red-Green-Refactor loop.
5. **Review**: review and harden the change against the quality bar.
6. **Integrate**: integrate the change and advance the release.

## Architecture

- **The runtime**: a Rust crate at `runtime/`. It serves the MCP tools and the
  `truenorth://` resources over stdio.
- **The wrapper**: a thin Node.js package at `npm/`. It resolves the platform binary
  and runs it. There is no business logic in the wrapper.
- **The skills**: a library under `skills/`, served through the `get_skill`,
  `index_skills`, `read_skill`, and `search_skills` tools. Each skill is
  model-agnostic and rendered at a full, reasoning, or lean tier.
- **The cockpit**: the machine-facing project state under `.agent/`, served through the
  `truenorth://state`, `truenorth://cockpit`, `truenorth://conventions`, and
  `truenorth://ontology` resources.

## The two layers

The repository has two layers. The machine-facing layer is `.agent/`.
Normal machine-state mutations use a shared guard and stay under `.agent/`.
The human-facing layer is `specs/`, which holds human-authored narrative such as Architecture Decision Records.
The runtime serves that narrative read-only.

[ADR-0019](specs/adr/0019-scoped-repository-seed-write-authority.md) defines narrow repository-seed paths outside the normal guard.
Scaffolding can create absent generated workflow files at the repository root.
Fresh initialization can also copy selected bundled skills and create an empty `specs/adr/.gitkeep` marker.
It rejects an existing `specs/` target before that marker is created.
Managed upgrades can change only ownership-planned generated and package-manifest paths.
They preserve local edits and unowned collisions and do not manage `specs/**`.

The `.agent/` tree holds the cockpit (`tasks/state.json`, `tasks/release-plan.json`), the ontology (`ontology.yml`), the config (`config/rules.yml`), the product scope, and the memories.
The `truenorth://adr` resource serves `specs/adr/` read-only.

## Install

Bootstrap an empty project with the npm wrapper. It resolves the platform binary, copies its
versioned skill bundle, and creates the language-agnostic TrueNorth workspace:

```bash
npx -y truenorth-mcp init --profile generic
```

New workspaces install the `core` set by default, including the explicitly
retrievable `senior-developer` skill. The same canonical baseline is also delivered
automatically in MCP initialization instructions unless the repository opts out.
Inspect the catalog or add optional sets:

```bash
npx -y truenorth-mcp skills list
npx -y truenorth-mcp init --profile generic --skill-set integrations --skill-set visual
```

The `integrations` set needs configured external MCP or issue tracker services. The `visual`
set may need Node.js, Python, Chrome, or Puppeteer. The `maintainer` set is for work on the
TrueNorth repository and needs its versioned wiki sources. `core` is always selected.

`init` refuses to overwrite `.agent/`, `specs/`, `skills/`, or its workflow files.
It creates the exclusive empty `specs/adr/.gitkeep` seed only when `specs/` is absent.
It does not create a language manifest, source tree, CI workflow, or verify command.

Upgrade an initialized workspace with the same npm package:

```bash
npx -y truenorth-mcp upgrade --check
npx -y truenorth-mcp upgrade
```

Change the selection through the same transactional upgrade path:

```bash
npx -y truenorth-mcp upgrade --add-skill-set visual
npx -y truenorth-mcp upgrade --remove-skill-set visual
```

The check command prints a deterministic JSON plan and does not write. Apply acquires the writer
lease, validates repository-owned configuration, then requires a clean Git worktree and index.
Managed files that still match their installed source are updated or removed; local edits and
unowned path collisions are preserved. Configuration is validated again before the transaction
journal is removed, and a failed post-apply validation restores every preimage. Interrupted
upgrades resume from the journal under `.agent/runtime/upgrade`. Selection is committed only after
the transaction succeeds. Supported managed upgrade origins are `1.0.2`, `1.0.4`,
`1.0.5`, and `1.2.1`. The selection preserves installed catalog sets; neither command
mutates `specs/`. For the 2.0.0 guard retirement, follow the
[operator migration steps](wiki/Compatibility.md#upgrade-from-1x-to-200).

Then register the wrapper as an MCP server in your client:

```json
{
  "mcpServers": {
    "truenorth": {
      "command": "npx",
      "args": ["-y", "truenorth-mcp"],
      "env": {
        "TRUENORTH_ROOT": "/absolute/path/to/repo",
        "TRUENORTH_VERIFY_CMD": "<your-project-verify-command>"
      }
    }
  }
}
```

Run the client from the repository root instead of setting `TRUENORTH_ROOT` when that is more
convenient. Commit the project's verify command as `verify:` in `.agent/config/gates.yml`, so
every client and CI job runs the same command. `TRUENORTH_VERIFY_CMD` overrides it for one
client.
Gate commands inherit only `PATH`, `HOME`, `TMPDIR`, `TMP`, and `TEMP` by default. Add safe
required names with `TRUENORTH_GATE_ENV_ALLOWLIST`. The
[install and connect guide](https://github.com/vixygrey/truenorth-mcp/wiki/Install-and-connect)
has per-client steps.

## Operating model

TrueNorth-MCP is a local development tool for individuals and small teams. One
runtime governs one repository worktree through the supported stdio transport. One
server owns mutation rights for that worktree. Additional servers may read existing
resources, but mutating tools return `writer_lease_conflict`. Give each parallel agent
that needs to mutate TrueNorth state a separate Git worktree.

Git is the durable collaboration and history boundary. Shared network-filesystem
mutation is unsupported. TrueNorth-MCP is not a multi-user service, centralized policy
authority, authentication or authorization layer, or compliance record system.
Operation receipts are bounded results returned to the caller, not retained audit or
compliance records.

Resource and skill reads, guard path validation, and cockpit recovery reject symlinks beneath
the repository root. A symlinked repository root remains supported. Use regular repository
files and relative guard paths without traversal. See [Filesystem boundaries](SECURITY.md#filesystem-boundaries).

See the [install guide](https://github.com/vixygrey/truenorth-mcp/wiki/Install-and-connect#one-mutating-server-per-worktree)
for setup and the [troubleshooting guide](https://github.com/vixygrey/truenorth-mcp/wiki/Troubleshooting#a-mutating-tool-reports-writer_lease_conflict)
for second-writer recovery.

## Diagnose a setup

```bash
npx -y truenorth-mcp --version
npx -y truenorth-mcp --check-config [--strict]
```

`--check-config` reports the repository root, workspace layout, profile consistency,
backlog ownership, enabled features, effective token caps, verify-gate readiness, allowed
gate environment names, git hook state, package version, platform, and configuration schema
inspection. Pass `--strict` to
enforce schema compliance and reject unknown or deprecated configuration keys.

Set `runtime.token_caps.skill_lean_tokens` and `runtime.token_caps.tool_payload_tokens` in
`.agent/config/rules.yml` (version 2 schema). Legacy top-level `token_caps` is supported for backward compatibility.
Both values must be positive integers. Token counts are estimated as
`ceil(characters / 4)`. The Lean cap is a rendering target: whole lines are not
cut, and protected invariant or acceptance-criterion lines are always retained,
so load-bearing content can exceed the target. The payload cap applies to
the text of every successful MCP tool response; oversized responses fail
without truncation. If `get_skill` exceeds the payload cap, request `tier: "lean"`
or raise the configured cap. This does not prevent a client from following
a skill it has already read.

## Methodology profiles

A project declares one methodology profile in `.agent/profile.yml`. The profile sets the
grouping vocabulary, whether grouping is required, and the branch pattern. There are five
built-in profiles:

- **issue-per-task** (the default): optional ticket grouping.
- **epic-based**: required epic grouping.
- **milestone-based**: required milestone grouping.
- **kanban**: no grouping, continuous flow.
- **generic**: no grouping, minimal structure.

## Build from source

```bash
cd runtime
cargo build --locked --release
```

Run the tests with `cargo test`. Run the wrapper tests with `node --test` in `npm/`.

Process tests isolate the native child environment. Instrumented runs preserve only
`LLVM_PROFILE_FILE` in addition to each fixture's explicit settings. This keeps
coverage profiles outside fixture workspaces without weakening read-only checks.

### Coverage gate

Install the approved measurement tools:

```bash
cargo install cargo-llvm-cov --version 0.9.1 --locked
rustup component add llvm-tools-preview --toolchain 1.88.0
```

Cross-language process fixtures also require Python 3 and Go.

Use Node.js 22 or newer. Run `npm run coverage` to measure both Rust build modes
and the shipped Node wrapper. Run `npm run coverage:check` to evaluate the retained
report without another measurement. Full `npm run preflight`, CI Gate, and the
release workflow include this coverage gate.
Each run clears only the coverage tool's generated workspace artifacts before measurement.

Coverage uses native mapped source lines, not an average of layer percentages.
The denominator combines LLVM LCOV lines from default and `tree-sitter` builds
with V8 LCOV lines from `npm/lib/runner.js` and `npm/bin/truenorth.js`.
An unloaded wrapper source counts as uncovered.
The metric counts unique LCOV `DA` records. LLVM summary fields can differ from these records and do not replace them.

Overall coverage must reach 80 percent. Business logic must reach 95 percent.
The business set includes `runtime/src/config.rs` and production code under
`runtime/src/config/`, `runtime/src/engine/`, and `runtime/src/tools/`.
Test files, inline test modules, the test-only server implementation, dependencies,
build output, and developer-only `runtime/src/bin/` entrypoints are excluded.
Feature-only code absent from both measured builds is not part of their denominator.

Native reports and metadata are retained in `runtime/target/coverage/`.
The checker recomputes coverage from those reports and binds them to Git HEAD,
source and test bytes, tool versions, and raw report digests.
Missing, malformed, changed, expired, or insufficient reports fail.
Reports expire after 24 hours. Threshold comparisons use exact counts without rounding.

## The tools

Active tools drive the workflow:

- `truenorth_advance_phase`, `truenorth_record_task`: drive the lifecycle.
- `truenorth_verify_gate`: run a project gate command through the bounded gate executor, pass only on exit 0.
- `truenorth_tdd_cycle`: enforce the red-green-refactor order. It is advisory today: red
  runs the agent-supplied command, and green and refactor run no test. Use
  `truenorth_verify_gate` for a result the server observed.
- `truenorth_scaffold_project`: seed a new project's `.agent/` tree for a methodology profile.
- `truenorth_record_bug`: record an external-tracker bug reference in `.agent/tasks/bugs.json`.
- `truenorth_generate_ontology`, `truenorth_verify_ontology`: seed and enforce a
  domain ontology. These two are present only when the ontology feature is enabled (see below).

Catalog tools serve the skill library:

- `get_skill`, `index_skills`, `read_skill`, `search_skills`: read and search skills.
- `build_skill_graph`, `read_graph`, `search_nodes`, `open_nodes`, `get_dependencies`:
  build and query the skill graph.
- `get_git_context`, `validate_skill`: report scoped git context and lint a skill.

## The resources

- `truenorth://state`: the cockpit state (`.agent/tasks/state.json`).
- `truenorth://cockpit`: the release plan (`.agent/tasks/release-plan.json`).
- `truenorth://conventions`: the engineering conventions (`CONVENTIONS.md`).
- `truenorth://ontology`: the domain ontology (`.agent/ontology.yml`), present only when
  the ontology feature is enabled.
- `truenorth://adr`: the Architecture Decision Records under `specs/adr/`, read-only.

A resource reflects the current on-disk content. A disk edit emits a
`notifications/resources/updated` for the affected resource.

## Senior Developer baseline

The server includes the canonical `senior-developer` skill in initialization
instructions by default, including for repositories that do not yet have a local
skill copy. A user can opt out for one conversation without modifying files. To
disable automatic delivery for a repository, explicitly authorize setting this in
`.agent/config/rules.yml`, then reconnect the MCP client:

```yaml
features:
  senior_developer: false
```

An absent file, `features` block, or key means enabled. Set the key to `true` and
reconnect to enable delivery again. Invalid typed configuration remains an error.
The setting controls automatic delivery only. Catalog listing and explicit skill
retrieval remain available. Independent project requirements and runtime safeguards
still apply. The server supplies instructions but cannot guarantee client exposure
or model compliance.

## The ontology feature

The ontology surface is a per-project choice. Set `features.ontology` in
`.agent/config/rules.yml`. The default is enabled. When it is disabled, the two ontology
tools and the `truenorth://ontology` resource are absent.

## Support

TrueNorth-MCP v2 supports the npm wrapper on macOS ARM64/x64 and Linux ARM64/x64.
Native Windows is unsupported; use
[WSL](https://github.com/vixygrey/truenorth-mcp/wiki/Install-and-connect#windows).
The wrapper requires Node.js 18 or newer. Use a Node.js release that still receives
upstream security fixes for production. Source builds require Rust 1.88 or newer.

MCP Inspector CLI 2.8.0 and Kiro 1.1.70 are certified against TrueNorth-MCP
1.0.2. Oh My Pi 18.2.11, OpenCode 2.0.16, and VS Code 1.139.1 with bundled
GitHub Copilot Chat 0.67.0 are certified against TrueNorth-MCP 1.0.1 over stdio.
The certifications prove initialization, tool and resource
discovery, a read operation, a task mutation confined to a disposable
workspace, and clean client shutdown. See the
[client matrix](compatibility/mcp-clients.json), the
[Inspector evidence](compatibility/mcp-inspector.json), the
[Oh My Pi evidence](compatibility/oh-my-pi.json), the
[OpenCode evidence](compatibility/opencode.json), the
[VS Code evidence](compatibility/vscode-copilot.json), and the
[Kiro evidence](compatibility/kiro.json).

Zed 1.21.0 and Croft 0.1.700 are unsupported for full certification. Zed
completes the required tool operations but exposes no MCP resources; see the
[Zed assessment](compatibility/zed.json). Croft exposes no MCP resources and
cannot construct the required multi-field task mutation; see the
[Croft assessment](compatibility/croft.json). Other clients remain pending or
untested and are not implied supported.

Reproduce the Inspector certification with a staged platform package:

```bash
node scripts/certify-mcp-inspector.js \
  --expected-version 1.0.1 \
  --platform-package <platform-package-directory> \
  --output compatibility
```

The Oh My Pi and OpenCode certifications use a keyless local model endpoint.
The model must return native OpenAI tool calls and support at least a
32,768-token context. The recorded certificates used Hermes 3 Llama 3.1 8B
with the compatible tool-use template in
`scripts/fixtures/hermes-3-tool-use.jinja`.

```bash
llama-server \
  --hf-repo bartowski/Hermes-3-Llama-3.1-8B-GGUF:Q4_K_M \
  --alias hermes-3-llama-3.1-8b \
  --host 127.0.0.1 \
  --port 18081 \
  --ctx-size 32768 \
  --jinja \
  --chat-template-file scripts/fixtures/hermes-3-tool-use.jinja

node scripts/certify-omp.js \
  --expected-version 1.0.1 \
  --platform-package <platform-package-directory> \
  --output compatibility
```

Reproduce the OpenCode certification with OpenCode 2.0.16 and the same model
endpoint:

```bash
node scripts/certify-opencode.js \
  --expected-version 1.0.1 \
  --platform-package <platform-package-directory> \
  --output compatibility
```

The script verifies the project-local `opencode.json` through `--standalone`.
It then uses a private, ephemeral OpenCode API server for the capability checks.
It does not read a user-global OpenCode configuration or use a shared
background service. [Issue #410](https://github.com/vixygrey/truenorth-mcp/issues/410)
tracks the OpenCode 2.0.16 standalone discovery race.

### Reproduce the VS Code certification

The recorded certificate covers VS Code 1.139.1 for macOS ARM64, its bundled
GitHub Copilot Chat 0.67.0 extension, and TrueNorth-MCP 1.0.1. It requires an
account with GitHub Copilot access. Authentication remains the responsibility of
VS Code and is not captured in the evidence.

Download and extract the pinned official VS Code build, then prepare the
disposable certification session with a staged `darwin-arm64` platform package:

```bash
curl -fL \
  https://update.code.visualstudio.com/1.139.1/darwin-arm64/stable \
  -o /tmp/truenorth-vscode.zip
mkdir -p /tmp/truenorth-vscode
ditto -x -k /tmp/truenorth-vscode.zip /tmp/truenorth-vscode

node scripts/certify-vscode.js prepare \
  --expected-version 1.0.1 \
  --platform-package <platform-package-directory> \
  --vscode-app "/tmp/truenorth-vscode/Visual Studio Code.app"
```

The helper verifies both pinned client versions and the packaged server version.
It creates disposable VS Code user-data and extensions directories, an
initialized TrueNorth workspace, workspace-local `.vscode/mcp.json`, and a
sanitizing stdio evidence proxy. The isolated profile reuses the operator's
existing system GitHub authentication provider; it does not copy credentials.
The helper prints the direct VS Code launch command and the session directory.
Run that command, then complete these steps in the isolated window:

1. Trust the generated disposable workspace. Do not add its parent directory to
   the trusted-folders list.
2. Confirm Copilot is signed in. If prompted, authenticate the account that has
   Copilot access inside this disposable profile.
3. Open `MCP: List Servers`, select `truenorth`, and start the server.
4. Open `MCP: Browse Resources`, select `truenorth`, then open
   `truenorth://state`.
5. Open Copilot Chat in Agent mode and send:

   ```text
   Use the TrueNorth MCP get_skill tool exactly once with name
   "using-truenorth" and tier "lean". Then use truenorth_record_task exactly
   once with task_name "Certify VS Code" and verify_command "true". Do not edit
   files directly. Stop after reporting both tool results.
   ```

6. Approve both tool calls when prompted.
7. Open `MCP: List Servers`, select `truenorth`, and stop the server. Quit the
   isolated VS Code instance.
8. Collect, validate, and remove the disposable session:

   ```bash
   node scripts/certify-vscode.js collect \
     --session <session-directory> \
     --output compatibility
   node scripts/certify-vscode.js validate \
     --evidence compatibility/vscode-copilot.json
   node scripts/certify-vscode.js cleanup \
     --session <session-directory>
   ```

Collection fails unless the client performed initialization, tool and resource
discovery, a read, the task mutation, clean server shutdown, and workspace
isolation. The committed evidence contains no operator-specific paths or account
identity. [Issue #412](https://github.com/vixygrey/truenorth-mcp/issues/412)
tracks a non-blocking Copilot warning when compiling the standard JSON Schema
2020-12 tool input dialect.

### Reproduce the Zed assessment

The recorded assessment covers Zed 1.21.0 stable on macOS ARM64 and the
released TrueNorth-MCP 1.0.2 artifact. Download the pinned official Zed
`Zed-aarch64.dmg`, extract `Zed.app`, and prepare an isolated session with a
staged `darwin-arm64` platform package:

```bash
node scripts/certify-zed.js prepare \
  --expected-version 1.0.2 \
  --platform-package <platform-package-directory> \
  --zed "<path-to-Zed.app>/Contents/MacOS/cli" \
  --model-provider "<provider>" \
  --model-id "<model>"
```

The helper verifies the pinned Zed and server versions. It creates a
disposable initialized workspace, isolated Zed user-data directory,
workspace-local `.zed/settings.json`, and a sanitizing stdio evidence proxy.
Run the printed Zed command, then:

1. Review and trust only the disposable workspace.
2. Open **Settings**, **AI**, **MCP Servers** and confirm `truenorth427` is
   active.
3. Open a native Zed Agent thread and send:

   ```text
   Use only the truenorth427 MCP server. Call get_skill exactly once with name
   using-truenorth and tier lean. Then call truenorth_record_task exactly once
   with task_name Certify Zed MCP integration #427 and verify_command true. Do
   not edit files directly. Stop after reporting both tool results.
   ```

4. Approve only those two tool calls. Inspect whether Zed exposes any MCP
   resource list or read surface.
5. Quit Zed normally, then collect, validate, and remove the session:

   ```bash
   node scripts/certify-zed.js collect \
     --session <session-directory> \
     --output compatibility
   node scripts/certify-zed.js validate \
     --evidence compatibility/zed.json
   node scripts/certify-zed.js cleanup \
     --session <session-directory>
   ```

The collector reports each required operation as pass, fail, or not exposed.
Zed 1.21.0 does not request `resources/list` or expose `resources/read`, so the
recorded run is unsupported rather than certified. Tool discovery, both tool
calls, the disposable mutation, isolation, and clean shutdown passed.

Use [GitHub Discussions](https://github.com/vixygrey/truenorth-mcp/discussions) for
questions and the issue forms for reproducible non-security defects. Report vulnerabilities
privately through the [security policy](SECURITY.md).

## Documentation

- The [landing page](https://vixygrey.github.io/truenorth-mcp/) presents the project.
- The [Wiki](https://github.com/vixygrey/truenorth-mcp/wiki/Home) is the full usage
  manual: install and connect, the `.agent/` workspace, the lifecycle, the resources,
  the ontology feature, and troubleshooting.
- The [compatibility policy](https://github.com/vixygrey/truenorth-mcp/wiki/Compatibility)
  defines the v2 workspace, MCP, migration, and upgrade contract.

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md) for the workflow, and
[CONVENTIONS.md](CONVENTIONS.md) for the engineering conventions.

## License

MIT. See [LICENSE](LICENSE). Third-party attributions are in
[THIRD-PARTY-NOTICES.md](THIRD-PARTY-NOTICES.md).
