# Install and connect

This page installs the runtime and connects an MCP client to it over stdio.

## Install the wrapper

Install the `truenorth-mcp` npm package. The wrapper resolves the platform binary and runs
it. There is no business logic in the wrapper.

The wrapper ships per-platform binary packages under `optionalDependencies`, so the
package manager fetches only the binary for your platform (darwin-arm64, darwin-x64,
linux-arm64, or linux-x64).

From an empty project directory, bootstrap the language-agnostic TrueNorth workspace:

```bash
npx -y truenorth-mcp init --profile generic
```

The default installation contains the always-selected `core` set. Inspect the catalog and
select optional sets independently of the methodology profile:

```bash
npx -y truenorth-mcp skills list
npx -y truenorth-mcp init --profile generic --skill-set integrations --skill-set visual
```

`integrations` requires configured external MCP or issue tracker services. `visual` may
require Node.js, Python, Chrome, or Puppeteer. `maintainer` is for TrueNorth repository
maintenance and requires the versioned wiki sources.

`init` creates `.agent/`, `specs/`, and `skills/` from the selected catalog. It refuses to
overwrite an existing TrueNorth workspace. It does not create a language manifest, source
tree, CI workflow, or verify command.

## Windows

Native Windows is unsupported. Use WSL 2 so the npm wrapper and native Linux
binary run in the same environment.

1. Install WSL 2 from an elevated PowerShell terminal with `wsl --install`.
2. Open the Linux distribution and install Node.js 18 or newer. Use a Node.js release
   that still receives upstream security fixes for production.
3. Clone or open the governed project inside WSL and run `npx -y truenorth-mcp init`
   there.
4. Run the MCP client inside WSL, or configure it to invoke the wrapper through WSL
   with a Linux `TRUENORTH_ROOT` path.

The wrapper does not publish or attempt to resolve a native Windows binary.

## Verify a native release download

Each GitHub Release includes platform-native archives and a `SHA256SUMS` file. Download both
files, then verify the archive before extracting it:

```bash
shasum -a 256 -c SHA256SUMS
tar -xzf truenorth-mcp-v<version>-<platform>.tar.gz
```

The release also links every npm package version. After installing from npm, verify registry
signatures and provenance attestations with `npm audit signatures`.

## Operating model

TrueNorth-MCP is a local stdio tool for individuals and small teams. One runtime governs
one Git worktree, and Git is the durable collaboration and history boundary. It is not a
multi-user service or centralized policy authority. See the canonical
[operating model](../README.md#operating-model).

## Connect an MCP client

Point your MCP client at the wrapper as a stdio server. The client runs the wrapper
command, and the two speak MCP over stdin and stdout. A typical client config names the
command and its arguments.

```json
{
  "mcpServers": {
    "truenorth": {
      "command": "npx",
      "args": ["truenorth-mcp"]
    }
  }
}
```

### One mutating server per worktree

The first TrueNorth server for a worktree owns its writer lease. Other servers can read
existing resources, but their mutating tools return `writer_lease_conflict`. Close the
original server to transfer mutation rights. For parallel agents that need to mutate,
create a separate Git worktree for each agent and point that client's `TRUENORTH_ROOT`
at its worktree.

The lease path is `.agent/runtime/writer.lock`. Do not delete it to force ownership. The
operating-system lock, not the file's presence, controls ownership. Do not place worktrees
on a shared network filesystem to coordinate writers; that mutation model is unsupported.

## Confirm the handshake

On `initialize`, the server reports its identity and capabilities. By default,
its instructions also contain the canonical Senior Developer baseline, even when
the target repository has no local copy of that skill.

To confirm by hand, send one `initialize` request over stdio:

```bash
printf '%s\n' '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2024-11-05","capabilities":{},"clientInfo":{"name":"probe","version":"0"}}}' | npx truenorth-mcp
```

The result names `truenorth-mcp` and lists the two capabilities.

### Senior Developer baseline

The baseline applies by default. A user can opt out for one conversation without
changing repository files. To persist a repository opt-out, the user must
explicitly authorize this change to `.agent/config/rules.yml`:

```yaml
features:
  senior_developer: false
```

Restart or reconnect the MCP client after changing the setting. Instructions
already delivered to a client are not replaced live. An absent file, `features`
block, or key means enabled, and `true` enables delivery again. Invalid typed
configuration is reported as an error. The setting controls only automatic
delivery. Catalog listing and explicit `get_skill` retrieval remain available.
Separate project requirements and runtime safeguards still apply. The server
delivers instructions but cannot guarantee client exposure or model compliance.

## Diagnose setup

Run these commands from the shell before adding the server to an MCP client:

```bash
npx -y truenorth-mcp --version
npx -y truenorth-mcp --check-config
```

The configuration check returns a JSON report with the repository root, workspace layout,
enabled features, verify-gate readiness, allowed gate environment names, git hook state,
package version, and platform. It does not start the MCP server or run the verify command.
The report does not include configured command or environment values.

## The repository root

The runtime governs one repository. It resolves the repository root by looking for a
directory that contains `.agent/`, `specs/`, and `skills/`. Run the client from the
repository root, or set the `TRUENORTH_ROOT` environment variable to the repository root.

A run from a subdirectory without `TRUENORTH_ROOT` fails to resolve the root. See
[Troubleshooting](Troubleshooting) for the exact error and the fix.

## Configure the verify gate

`truenorth_verify_gate` accepts only a lifecycle `phase` and runs the project's verify
command. It passes only when the server observes exit code `0`.

Commit the command in `.agent/config/gates.yml`:

```yaml
version: 1
verify: <your-project-verify-command>
test: <your-project-test-command-for-one-test>
```

- `verify` is the full-suite command the verify gate runs.
- `test` is a template that runs one selected test, with `{file}` and `{name}`
  placeholders. `truenorth_tdd_cycle` runs it at red and green. It must contain at least
  one placeholder, so it runs only the selected test.
- `test_paths` is optional. It replaces the default test-file patterns that the commit
  and edit checks use. See [The commit evidence check](#the-commit-evidence-check).
- `inline_tests` is optional. Set it to `true` to let the edit check allow implementation
  edits before red. See [Add the edit check to an agent harness](#add-the-edit-check-to-an-agent-harness).

The runtime reads the file from the committed tree at `HEAD`, not from the working tree, so
commit it before you run a gate. An uncommitted edit has no effect, and `--check-config`
reports it as `uncommitted_changes`. TrueNorth never chooses the command for you. `init` and
`truenorth_scaffold_project` report whether it is set in their `verify_gate` result.

Every gate receipt records where its command came from:

- `command_source` is `repository`, `environment`, or `agent`.
- `command_sha256` is the SHA-256 of the exact command. The command itself is never returned.
- `config_commit` is the `HEAD` commit the repository command was read from.

A reviewer can then check which committed command produced a passing gate.

To override the committed command for one client, set `TRUENORTH_VERIFY_CMD`, or
`TRUENORTH_TEST_CMD` for the test template. Receipts then report
`command_source: environment`. Set it in the MCP client environment and restart the client:

```json
{
  "mcpServers": {
    "truenorth": {
      "command": "npx",
      "args": ["-y", "truenorth-mcp"],
      "env": {
        "TRUENORTH_ROOT": "/absolute/path/to/repo",
        "TRUENORTH_VERIFY_CMD": "<your-project-verify-command>",
        "TRUENORTH_GATE_ENV_ALLOWLIST": "JAVA_HOME,CARGO_HOME"
      }
    }
  }
}
```

`TRUENORTH_ROOT` is optional when the client starts in the repository root.

### Set the same command in CI

A CI job reads the same committed `.agent/config/gates.yml`, so it needs no extra setting:

```yaml
- name: Check the TrueNorth configuration
  run: npx -y truenorth-mcp --check-config --strict
```

The check exits nonzero when no verify command is configured. The report lists the failing
sections in `failed_checks`, and stderr names each one with its error. Set
`TRUENORTH_VERIFY_CMD` in the job environment only to override the committed command.

The command's first executable is automatically allowlisted.
`TRUENORTH_GATE_ALLOWLIST` is an optional comma-separated extension to the command
allowlist. It checks only the first command token and is not a security boundary for shell
fragments such as `&&`, pipes, or redirects. The command is trusted project configuration,
committed in `.agent/config/gates.yml` or set as an override, and never comes from a
verify-tool argument.

The bounded executor clears the inherited environment, then restores `PATH`, `HOME`,
`TMPDIR`, `TMP`, and `TEMP` when present. Add other safe names with the optional
comma-separated `TRUENORTH_GATE_ENV_ALLOWLIST`. Credential-like names, SSH agent variables,
and `TRUENORTH_*` names are rejected. Run `--check-config` after changing the list, then
restart the client. The diagnostic report shows names only.

This is not an operating-system sandbox. The command retains normal filesystem and network
access. Environment values are not included in diagnostics, and exact inherited values are
redacted from returned stderr.

Call the tool with only the phase:

```json
{
  "phase": "review"
}
```

The successful result includes `"mode": "execute"` as output. `mode` and `test_evidence`
are not valid input fields.

## Confirm the layout contract

At startup the runtime validates the `.agent/` layout contract. A complete contract logs a
debug line that the layout validated. An incomplete contract logs a warning, and the
runtime keeps serving on the last valid state. See [The .agent workspace](The-agent-workspace)
for the required entries.

## Direct native binary verification

For direct standalone native binary downloads from GitHub Releases, verify archive integrity and build provenance before running:

```bash
# Checksum verification
sha256sum --check SHA256SUMS --ignore-missing

# Cryptographic GitHub build provenance attestation verification
gh attestation verify truenorth-mcp-vX.Y.Z-<platform>.tar.gz --owner vixygrey
```

## Scaffold an existing project

For an existing governed repository, call the `truenorth_scaffold_project` tool from your
client. It seeds missing `.agent/` files, root workflow docs, git hooks, and `.github/`
templates for a methodology profile without overwriting existing paths. For a fresh project,
use `npx -y truenorth-mcp init [--profile <name>]` before connecting an MCP client.

## Activate the git hooks

The scaffold writes two hooks to `.githooks/`. The `commit-msg` hook runs the commit
evidence check, then checks the Conventional Commits subject and, when the profile requires
one, an issue id. The `post-merge` hook deletes local topic branches that are already on
`main`. Git runs them only after `core.hooksPath` points at `.githooks`.

The hooks are optional. The verify gate, CI, and the MCP tools do not depend on them,
and the scaffold never changes your Git configuration. To check their state, run
`truenorth-mcp --check-config` and read the `git_hooks` section:

- `installed` is `true` when `.githooks/` exists.
- `active` is `true` when the effective `core.hooksPath` resolves to `.githooks/`.
- `hooks` lists each hook and whether it is executable.
- `warnings` names each problem and its fix.

The warnings are advisory. They never make `--check-config` exit nonzero, including
with `--strict`.

To activate the hooks, first check for an existing hook path:

```bash
git config --get core.hooksPath
```

If the command prints nothing, activate the hooks:

```bash
git config core.hooksPath .githooks
```

If it prints a path, another tool such as Husky already manages your hooks. Keep that
path, and call `.githooks/commit-msg` and `.githooks/post-merge` from those hooks.
Setting `core.hooksPath` to `.githooks` replaces the other path.

Git ignores a hook that is not executable. If a warning names one, run
`chmod +x .githooks/<name>`. For a managed hook, `truenorth-mcp upgrade` also restores
the mode.

### The commit evidence check

The `commit-msg` hook runs `truenorth-mcp check-commit` on the message file. The check
decides by the staged files, not by the commit type, because the agent writes the type:

| The commit changes          | It needs, since the last commit                                |
| --------------------------- | -------------------------------------------------------------- |
| Implementation files        | A passing `truenorth_tdd_cycle` green or refactor step         |
| Only test or build files    | A passing `truenorth_verify_gate`, or a green or refactor step |
| Anything else, such as docs | Nothing                                                        |

A test file matches a common test convention, such as `tests/`, `*_test.go`, or
`*.test.ts`. A build file is a manifest, lockfile, or build script, such as `Cargo.toml`,
`package-lock.json`, or a `Makefile`. An implementation file has a source-code extension,
such as `.rs`, `.py`, or `.ts`. The first match in that order wins. To replace the default
test patterns, list globs as `test_paths` in `.agent/config/gates.yml`:

```yaml
test_paths:
  - "checks/**"
  - "**/*.check.ts"
```

Merges, reverts, the first commit, commits on `main`, and commits on a detached `HEAD`
(as during a rebase) are not checked. A blocked commit exits with a message that names the
files and the missing step. A Rust unit test inside a `src/` file counts as
implementation, so drive it through the TDD cycle.

The server records each passing step in `.agent/runtime/evidence.json`, which is not
committed. The record is unsigned, and `git commit --no-verify` skips every hook, so the
check catches mistakes rather than a determined bypass. When `truenorth-mcp` is not on
`PATH`, or is a version without `check-commit`, the hook prints a warning and skips the
check. Install the package globally, for example with `npm install -g truenorth-mcp`, so
the hook can find it.

## Add the edit check to an agent harness

The commit check runs only at commit time. The edit check runs earlier: an agent harness
calls `truenorth-mcp check-edit` before each file edit. It blocks an edit to an
implementation file unless a `truenorth_tdd_cycle` cycle is at red or green, so code is
written to pass a test the server saw fail. Test, build, and other files, and paths outside
the repository, are always allowed. File classes are the same as for
[the commit evidence check](#the-commit-evidence-check).

The adapters are opt-in. Install them from the repository root, naming each harness you
use. `--check` reports the plan without writing:

```bash
truenorth-mcp adapters install --check claude-code pi
truenorth-mcp adapters install claude-code pi
```

For a fresh project, pass `--harness <name>` to `init` once per harness. The install
creates each absent target. An existing `.claude/settings.json` or `.codex/hooks.json`
gains the TrueNorth `hooks.PreToolUse` entry and keeps everything else, reformatted as
two-space JSON. Running the install again leaves a current adapter unchanged. A target the install cannot
create or merge is a conflict, and then nothing is installed. Examples are an adapter file
with other content, or a settings file that is not valid JSON. The install never manages
these files afterward, so upgrading `truenorth-mcp` does not update an installed adapter.
[ADR-0022](https://github.com/vixygrey/truenorth-mcp/blob/main/specs/adr/0022-harness-adapter-install-authority.md)
records this write authority.

To install by hand, print an adapter. `adapters print` writes the file to stdout and its
target path to stderr, and it never writes to the repository:

```bash
truenorth-mcp adapters print pi > .pi/extensions/truenorth-check-edit.ts
```

| Harness     | `adapters print` name | Target                                      |
| ----------- | --------------------- | ------------------------------------------- |
| Claude Code | `claude-code`         | `.claude/settings.json`                     |
| Codex       | `codex`               | `.codex/hooks.json`                         |
| Copilot CLI | `copilot`             | `.github/hooks/truenorth-check-edit.json`   |
| Pi          | `pi`                  | `.pi/extensions/truenorth-check-edit.ts`    |
| Oh My Pi    | `oh-my-pi`            | `.omp/hooks/pre/truenorth-check-edit.ts`    |
| OpenCode    | `opencode`            | `.opencode/plugins/truenorth-check-edit.ts` |

When you install by hand and `.claude/settings.json` or `.codex/hooks.json` already exists,
add the printed `hooks.PreToolUse` entry to its existing list instead of replacing the
file. Codex runs
project hooks only after you trust them in `/hooks`. Pi loads project extensions only in a
trusted project.

A blocked edit returns the reason to the agent, naming the files and the step to run. When
`truenorth-mcp` is not on `PATH`, or is a version without `check-edit`, the adapter lets
the edit run unchecked. An edit call whose file path the check cannot read is blocked.

Rust keeps unit tests in `#[cfg(test)]` blocks inside source files, so the edit check
blocks writing one before red. Put new tests in a separate file, such as `src/foo/tests.rs`
with `mod tests;`, or under `tests/`. To allow implementation edits before red instead, set
`inline_tests: true` in `.agent/config/gates.yml` and commit it. Red still rejects a test
that already passes, and the commit check still needs green.

The edit check has known limits:

- An agent can still change files through a shell command, which no adapter checks. The
  commit check still applies to those changes.
- Codex has reported `apply_patch` calls that skip hooks
  ([openai/codex#16732](https://github.com/openai/codex/issues/16732),
  [openai/codex#27833](https://github.com/openai/codex/issues/27833)), so treat that adapter
  as best effort.
- OpenCode subagent calls may skip plugin hooks
  ([anomalyco/opencode#5894](https://github.com/anomalyco/opencode/issues/5894)). The
  adapter uses the `tool.execute.before` plugin API.
- The Copilot CLI documentation does not name the path field of its edit tools. The check
  reads `path`, `file_path`, or `filePath`, and blocks an edit with none of them.
- Oh My Pi's `sloppy` edit mode names no path the check can read, so its edits are
  blocked. The other edit modes are supported.
