# TrueNorth-MCP

TrueNorth-MCP is an active MCP runtime for spec-driven engineering discipline. This
package is the npm launcher for the native `truenorth-mcp` server binary.

TrueNorth-MCP supports local development by individuals and small teams. It uses stdio,
allows one mutating server per Git worktree, and uses Git as the durable collaboration
boundary. Parallel mutating agents require separate worktrees. Shared network-filesystem
mutation and multi-user or centralized-policy operation are unsupported. See the
[canonical operating model](https://github.com/vixygrey/truenorth-mcp#operating-model).

## Bootstrap a project

From an empty project directory, run:

```bash
npx -y truenorth-mcp init --profile generic
```

`core` is always installed, including the explicitly retrievable
`senior-developer` skill. Its canonical baseline is also delivered automatically
in MCP initialization instructions unless the repository opts out. List the
catalog and select independent optional sets with:

```bash
npx -y truenorth-mcp skills list
npx -y truenorth-mcp init --profile generic --skill-set integrations --skill-set visual
```

`integrations` requires configured external services. `visual` may require Node.js, Python,
Chrome, or Puppeteer. `maintainer` is only for TrueNorth repository maintenance and requires
the versioned wiki sources.

The wrapper selects the matching native package, forwards the bundled skills to the runtime,
and creates a language-agnostic `.agent/`, `specs/`, and `skills/` workspace. It does not
create a language manifest, source tree, CI workflow, or verify command. `init` refuses to
overwrite an existing TrueNorth workspace.

## Upgrade a project

Preview the versioned workspace plan before applying it:

```bash
npx -y truenorth-mcp upgrade --check
npx -y truenorth-mcp upgrade
```

Add or remove optional sets through the transactional upgrade:

```bash
npx -y truenorth-mcp upgrade --add-skill-set visual
npx -y truenorth-mcp upgrade --remove-skill-set visual
```

Apply acquires the writer lease, validates repository-owned configuration, then requires a clean
Git worktree and index. TrueNorth updates unchanged managed files, removes only unchanged retired
files, and preserves local edits or unowned collisions. Configuration is validated again before
transaction cleanup; failure restores every preimage. The runtime does not mutate `specs/`. An
interrupted apply resumes from its local transaction journal.

For a 1.x workspace moving to 2.0.0, follow the
[guard-retirement migration](https://github.com/vixygrey/truenorth-mcp/wiki/Compatibility#upgrade-from-1x-to-200)
to resolve legacy hooks and obsolete configuration before connecting clients.

## Connect an MCP client

Register the wrapper as a stdio MCP server:

```json
{
  "mcpServers": {
    "truenorth": {
      "command": "truenorth-mcp"
    }
  }
}
```

The server reads and writes the governed project's `.agent/` workspace. Bootstrap before
connecting, then commit the project's verify command as `verify:` in
`.agent/config/gates.yml` before using lifecycle, task, and quality-gate tools.
`TRUENORTH_VERIFY_CMD` in the MCP client environment overrides it.

By default, initialization instructions include the Senior Developer baseline.
A conversation opt-out lasts only for that conversation. Persist a repository
opt-out only with explicit user authorization. Set `features.senior_developer: false`
in `.agent/config/rules.yml` and reconnect to disable automatic delivery.
Set the field to `true` and reconnect to enable delivery again.
Missing configuration defaults to enabled. Invalid typed configuration remains
an error. Catalog listing and explicit retrieval remain available.
Independent project requirements and runtime safeguards still apply. The server
cannot guarantee client exposure or model compliance.

## Supported environments

The wrapper supports Node.js 18 or newer on macOS ARM64/x64 and Linux ARM64/x64. Use a
Node.js release that still receives upstream security fixes for production. Native Windows
is unsupported; follow the
[WSL installation path](https://github.com/vixygrey/truenorth-mcp/wiki/Install-and-connect#windows).

## Documentation and support

- [Install and connect guide](https://github.com/vixygrey/truenorth-mcp/wiki/Install-and-connect)
- [Compatibility policy](https://github.com/vixygrey/truenorth-mcp/wiki/Compatibility)
- [GitHub Discussions](https://github.com/vixygrey/truenorth-mcp/discussions)
- [Security policy](https://github.com/vixygrey/truenorth-mcp/security/policy)

For source builds and contribution guidance, see the
[repository README](https://github.com/vixygrey/truenorth-mcp).
