# ADR-0022: Harness Adapter Install Authority

**Status:** Accepted
**Date:** 2026-12-11
**Extends:** [ADR-0019](0019-scoped-repository-seed-write-authority.md) with one more enumerated repository-seed operation
**Related:** ADR-0016

## Context

Issue [#695](https://github.com/vixygrey/truenorth-mcp/issues/695) adds an edit check,
`truenorth-mcp check-edit`, that agent harnesses call before a file edit. Each harness
reads its hooks from its own project file. Those files sit outside `.agent/` and outside
the targets that ADR-0019 enumerates.

`truenorth-mcp adapters print` already prints each adapter without writing. Installing an
adapter by hand is error-prone in the common case. Claude Code projects usually have a
`.claude/settings.json`, and Codex projects often have a `.codex/hooks.json`. A writer that
only creates absent files would skip both, so the hook entry has to be merged into the
existing file.

## Decision

CLI `truenorth-mcp adapters install [--check] <harness>...` and the `init --harness <name>`
option may write these targets through `write_repo_seed`, only for the harnesses named on
the command line:

| Harness     | Target                                      | Kind       |
| ----------- | ------------------------------------------- | ---------- |
| Claude Code | `.claude/settings.json`                     | Shared     |
| Codex       | `.codex/hooks.json`                         | Shared     |
| Copilot CLI | `.github/hooks/truenorth-check-edit.json`   | Standalone |
| Pi          | `.pi/extensions/truenorth-check-edit.ts`    | Standalone |
| Oh My Pi    | `.omp/hooks/pre/truenorth-check-edit.ts`    | Standalone |
| OpenCode    | `.opencode/plugins/truenorth-check-edit.ts` | Standalone |

The install follows these rules:

- An absent target is created with the adapter embedded in the binary.
- A standalone target that already holds those bytes is unchanged. One with other bytes is
  preserved as a conflict.
- A shared settings file is merged. The install appends the TrueNorth entry to
  `hooks.PreToolUse` and keeps every other key, entry, and the key order. A file that
  already runs `truenorth-mcp check-edit` is unchanged. A file that is not a JSON object
  with an object `hooks` and an array `PreToolUse` is preserved as a conflict.
- Every target is planned before any write. Any conflict fails the whole install, and
  nothing is written.
- Each target is read again immediately before its write. A target that changed since
  planning stops the install.
- `--check` reports the plan and writes nothing.
- `init --harness` plans the adapters before seeding. A conflict therefore fails
  initialization before any write.

The containment, symlink, and atomic replacement guarantees of `write_repo_seed` apply
unchanged.

## Consequences

The merge is the one place where the runtime rewrites a file it did not create. It is
limited to adding one array entry to two named settings files, and only on an explicit
command. A merged file is reformatted as two-space JSON with its key order kept.

The managed-upgrade manifest of ADR-0016 does not own adapter targets. Upgrading
`truenorth-mcp` does not update an installed adapter. Running the install again leaves a
current adapter unchanged and reports an outdated standalone adapter as a conflict.

The MCP scaffold tool, `truenorth_scaffold_project`, gains no adapter authority. ADR-0019's
other boundaries and its prohibition on mutating human narrative remain in force.
