# Compatibility

This page defines the TrueNorth-MCP v2 compatibility contract. It applies to the
runtime, the npm wrapper, the `.agent/` workspace, MCP tools, and MCP resources.

## Compatibility scope

Within v2, a patch or minor release preserves existing supported workspace inputs,
advertised MCP tool names, resource URIs, required request fields, and documented
success and error semantics. A minor release can add an optional field, tool, or
resource. Clients must use MCP discovery and ignore additive fields they do not
need.

A tool or resource can be conditional on a feature flag. It is supported only when
it appears in `tools/list` or `resources/list` for that workspace. The
`features.senior_developer` setting controls automatic baseline delivery; explicit
skill retrieval remains available.

Version 2.0.0 removes the `truenorth_guard_change` MCP tool and every
`truenorth-mcp guard` command form (stdin, `--staged`, and `--range`). It does not
replace either with a guard service or filename-policy system. The independent
`guard-git` credential scanner remains available.

Build support on `main` does not establish compatibility for an older published artifact.

A rename, removal, incompatible field-type change, altered required field, changed
success or error semantics, or removed resource URI is a breaking change. Breaking
changes require a new major version, release notes, a replacement when one exists,
and command-first migration steps.

## Operating and concurrency boundary

TrueNorth-MCP supports local development by individuals and small teams. The supported
deployment is one local stdio runtime governing one Git worktree, with one server holding
mutation rights. Additional servers may read, but their mutations return
`writer_lease_conflict`. Parallel mutating agents require separate Git worktrees, and Git
is the durable collaboration and history boundary.

Shared network-filesystem mutation, multi-user hosting, centralized policy enforcement,
authentication or authorization, and compliance-record guarantees are outside the v2
compatibility contract. Operation receipts are bounded call results, not retained audit
records. See the canonical [operating model](../README.md#operating-model).

## Supported runtimes

The npm wrapper supports macOS ARM64/x64 and Linux ARM64/x64. Native Windows is
unsupported; Windows users must run the wrapper and native binary in WSL.

The wrapper requires Node.js 18 or newer. CI exercises Node.js 18, 20, 22, 24, and 26. Compatibility with an end-of-life Node.js release does not extend that release's
upstream security support. Production installations should use a Node.js release that
still receives upstream security fixes.

## Supported workspaces

A current `.agent/` workspace has this layout contract:

```yaml
version: "1"
areas:
  config: [rules.yml]
  spec: [requirements.md]
  tasks: [state.json] # truenorth-lint: allow-relative-layout-path
  memories: [lessons.md, glossary.md]
```

The runtime accepts layout version `"1"`. It requires these paths:

- `.agent/config/rules.yml`
- `.agent/spec/requirements.md`
- `.agent/tasks/state.json`
- `.agent/memories/lessons.md`
- `.agent/memories/glossary.md`
- `.agent/layout.yml`
  The runtime logs an invalid layout as a warning and preserves its last valid layout
  cache. A missing layout remains valid for an unscaffolded workspace.

`.agent/telemetry/runs.yml` is no longer required or scaffolded. Existing telemetry
directories and files remain accepted as extra workspace content, but the runtime does not
write them. Before downgrading to a runtime that requires the placeholder, recreate it
if absent:

```sh
mkdir -p .agent/telemetry
test -e .agent/telemetry/runs.yml || printf 'runs: []\n' >.agent/telemetry/runs.yml
```

3.0.0 removes the methodology profiles. A `profile.yml` left under `.agent/` by an earlier
release is ignored and no longer required, and you can delete it. 2.x workspaces used these
profile names:

| Profile           | Grouping requirement        |
| ----------------- | --------------------------- |
| `issue-per-task`  | Optional ticket grouping    |
| `epic-based`      | Required epic grouping      |
| `milestone-based` | Required milestone grouping |
| `kanban`          | No grouping requirement     |
| `generic`         | No grouping requirement     |

Every 3.0.0 workspace follows `issue-per-task`. If a project used another profile, two
things change when the hooks are regenerated: every commit message must reference an issue
or ticket id, and `truenorth_record_task` accepts only `ticket` as a `group_kind`. A legacy
`epic_id` still works. `init --profile` and the `profile` argument of
`truenorth_scaffold_project` are rejected, and `--check-config` no longer reports a profile
section ([#726](https://github.com/vixygrey/truenorth-mcp/issues/726)).

## Backlog ownership

Backlog ownership is declared separately. The optional
`.agent/tasks/backlog.yml` can hold an authoritative local list or point to an
external provider.

An explicit local backlog uses contract version `"1"` and a `backlog` list:

```yaml
version: "1"
ownership:
  mode: local
backlog: []
```

The list can contain project-defined issue or work-item records. A backlog file
without `ownership` retains the legacy local behavior.

An external backlog contains provider metadata only:

```yaml
version: "1"
ownership:
  mode: external
  provider: github
  url: https://github.com/example/project/issues
```

External ownership requires nonempty `provider` and `url` values and must not
contain a `backlog` field, including an empty list. Consumers obtain current work
from the declared provider. The runtime validates the ownership metadata but makes
no external tracker request.

## Cockpit documents

ADR-0021 defines the runtime-owned cockpit documents:

| Document       | Path                             | Resource MIME type                          |
| -------------- | -------------------------------- | ------------------------------------------- |
| State          | `.agent/tasks/state.json`        | `application/json` at `truenorth://state`   |
| Release plan   | `.agent/tasks/release-plan.json` | `application/json` at `truenorth://cockpit` |
| Bug references | `.agent/tasks/bugs.json`         | not served as an MCP resource               |

Each document root is a JSON object. Runtime mutations preserve unknown fields,
explicit `null`, arrays, and key insertion order. A malformed or non-object
document is rejected without a partial mutation.

The resource URIs remain stable. There is no YAML fallback for these three
documents. A workspace that still has legacy cockpit YAML must use
`truenorth-mcp migrate-cockpit-json --check` to identify its source and migration
constraints. That command is read-only; the runtime does not silently read or
convert legacy files.

The lifecycle tool continues to accept legacy phase names where the runtime maps
them to a current lifecycle phase. `truenorth_record_task` continues to accept
`epic_id`; it maps to `group_id` with `group_kind: epic`.

## MCP tools and resources

The following resource URIs are stable throughout v2:

- `truenorth://state`
- `truenorth://cockpit`
- `truenorth://conventions`
- `truenorth://adr`
- `truenorth://ontology`, when the ontology feature is enabled

These active tool names are stable throughout v2:

- `truenorth_advance_phase`
- `truenorth_record_task`
- `truenorth_verify_gate`
- `truenorth_tdd_cycle`
- `truenorth_scaffold_project`
- `truenorth_record_bug`
- `truenorth_generate_ontology` and `truenorth_verify_ontology`, when the ontology
  feature is enabled

The catalog tools `index_skills`, `get_skill`, `read_skill`, `search_skills`,
`build_skill_graph`, `read_graph`, `search_nodes`, `open_nodes`,
`get_dependencies`, `get_git_context`, and `validate_skill` remain available for
the skill library. Use `tools/list` as the authoritative surface for a running
workspace, especially when feature flags are set.

`truenorth_tdd_cycle` changed its input in the next major release
([#693](https://github.com/vixygrey/truenorth-mcp/issues/693)). `failing_test_cmd` is
removed, and a call that still sends it is rejected as an unknown field. Send `test_file`
and an optional `test_name` instead, and commit a `test` template in
`.agent/config/gates.yml`. Green and refactor now run commands, so a step can fail where it
used to only record. A cycle recorded before the change has no recorded test, so its next
green asks for red again.

The generated `commit-msg` hook gained the commit evidence check in the same release
([#695](https://github.com/vixygrey/truenorth-mcp/issues/695)). Run `truenorth-mcp upgrade`
to regenerate it. The hook calls the new `truenorth-mcp check-commit` command, which exits
`2` for a blocked commit. Fixup and squash subjects still skip the format check, but they
no longer skip the evidence check. With an older `truenorth-mcp` on `PATH`, the hook warns
and skips the evidence check.

The same release adds `truenorth-mcp check-edit`, `truenorth-mcp adapters print
<harness>`, `truenorth-mcp adapters install [--check] <harness>...`, and the
`init --harness <name>` option for the opt-in harness adapters. Nothing changes until you
install an adapter.
`check-edit` exits `2` for a blocked edit.

The same release removes skill tiers
([#743](https://github.com/vixygrey/truenorth-mcp/issues/743)). `get_skill` returns the
skill as written. A call that still sends `tier` is rejected with an error that names the
removal, and `TRUENORTH_TIER` has no effect. The `skill_lean_tokens` cap is gone too: the
runtime ignores it, and `--check-config` warns when it is set, so `--strict` rejects it.
Delete it from `.agent/config/rules.yml`. The `--check-config` report no longer includes
it.

The same release removes the `init --skill-set` and `upgrade --add-skill-set` and
`--remove-skill-set` options ([#724](https://github.com/vixygrey/truenorth-mcp/issues/724)),
because `core` is the only skill set. A command that still passes one fails with the usage
message. When a workspace records an optional set that the new bundle no longer ships,
`upgrade` drops that set. Its unchanged skill files are removed, and locally changed ones
are kept and reported as conflicts.

The same release removes the ontology
([#725](https://github.com/vixygrey/truenorth-mcp/issues/725)): the
`truenorth_generate_ontology` and `truenorth_verify_ontology` tools, the
`truenorth://ontology` resource, and the optional `tree-sitter` build. A read of the
ontology URI is an unknown resource. The runtime ignores `features.ontology`, and
`--check-config` reports it as having no effect, so `--strict` rejects it. An existing
`ontology.yml` under `.agent/` is left in place, and you can delete it.

### Operation receipts

Successful repository mutations retain their existing result fields and add a
`receipt` object:

```json
{
  "receipt": {
    "schema_version": 1,
    "operation": "truenorth_record_task",
    "runtime_version": "1.0.3",
    "correlation_id": "mcp-sha256:<digest>",
    "changes": [
      {
        "path": ".agent/tasks/release-plan.json",
        "sha256": "<digest of the exact resulting bytes>"
      }
    ]
  }
}
```

`changes` is sorted by repository-relative path and contains only files written by
that call. It never contains absolute paths, commands, environment values, or file
content. `correlation_id` is a one-way digest of the MCP request identifier, not the
identifier itself. Consumers must ignore unknown receipt fields so minor releases can
extend the schema.

`correlation_id` depends only on the request identifier. A client that knows its own
request id can match a receipt to that request. JSON-RPC request ids are unique only
within one connection, and most clients restart their numbering in each session. Two
receipts from different sessions, or from a restarted server, can therefore share a
`correlation_id`. Do not use it as a unique receipt id. To tell receipts apart across
sessions, compare `operation` and the `changes` digests, and record the session or the
Git commit beside the receipt.

Gate operations add `receipt.gate` with `status` (`pass`, `failure`, or `timeout`),
`expectation` (`zero` or `nonzero`), `duration_ms`, and nullable `exit_code`. It also records
the command's provenance:

- `command_source`: `repository`, `environment`, or `agent`
- `command_sha256`: the SHA-256 of the exact command
- `config_commit`: the `HEAD` commit of the repository command, or `null`

TDD green and refactor receipts also carry `receipt.gate.test_file`, which describes the
test that red recorded:

- `path`: the test file
- `exists`: whether it still exists
- `changed`: whether its content differs from red
- `shrank`: whether it is smaller than at red
- `red_bytes` and `current_bytes`: its size at red and now

Gate failures carry the same receipt in MCP error data beside `remediation_hints`.
The configured command is never returned. Mutation failures remain MCP errors and do
not return a success receipt.

A deprecation must identify its replacement, removal version, and migration action.
A release that contains a breaking change must include the migration notes in its
release material and pull request.

## MCP client certifications

Certification covers only the exact client and extension versions recorded
below. Each pass requires lifecycle negotiation, tool and resource discovery, one
read, one `truenorth_record_task` mutation confined to a disposable workspace, and
clean shutdown against the packaged TrueNorth-MCP version in its evidence file.

| Client                           | Pinned version      | Date       | Result      | Evidence                                                      |
| -------------------------------- | ------------------- | ---------- | ----------- | ------------------------------------------------------------- |
| MCP Inspector CLI                | 2.8.0               | 2026-09-27 | Certified   | [`mcp-inspector.json`](../compatibility/mcp-inspector.json)   |
| Oh My Pi                         | 18.2.11             | 2026-09-25 | Certified   | [`oh-my-pi.json`](../compatibility/oh-my-pi.json)             |
| OpenCode                         | 2.0.16              | 2026-09-25 | Certified   | [`opencode.json`](../compatibility/opencode.json)             |
| VS Code with GitHub Copilot Chat | 1.139.1 with 0.67.0 | 2026-09-25 | Certified   | [`vscode-copilot.json`](../compatibility/vscode-copilot.json) |
| Kiro                             | 1.1.70              | 2026-09-26 | Certified   | [`kiro.json`](../compatibility/kiro.json)                     |
| Zed                              | 1.21.0              | 2026-09-26 | Unsupported | Not retained                                                  |
| Croft IDE                        | 0.1.700             | 2026-09-25 | Unsupported | Not retained                                                  |

The machine-readable [client matrix](../compatibility/mcp-clients.json) is the
authoritative status index. The repository [README](../README.md#reproduce-the-vs-code-certification)
contains the repeatable VS Code disposable-profile procedure. The VS Code
certificate records one non-blocking Copilot JSON Schema warning tracked in
[issue #412](https://github.com/vixygrey/truenorth-mcp/issues/412).

Zed 1.21.0 and Croft 0.1.700 are unsupported. Zed completes the tool operations but does
not request `resources/list` or expose `resources/read`. Croft exposes no MCP resources, and
its command model can supply at most one string argument, while `truenorth_record_task`
needs two. The assessments are tracked in
[issue #427](https://github.com/vixygrey/truenorth-mcp/issues/427) and
[issue #406](https://github.com/vixygrey/truenorth-mcp/issues/406). Their evidence files
are not retained in the repository.

## Upgrade from 1.x to 2.0.0

The 2.0.0 bundle supports managed upgrades from bundle versions `1.0.2`,
`1.0.4`, `1.0.5`, and `1.2.1`; their historical bundle manifests remain
available. A workspace without verifiable managed ownership may report collisions
instead of removing files. Do not infer upgrade support for another origin from a
similar version number.

Install the 2.0.0 runtime and package bundle, commit or back up the project, then
run from the governed Git worktree:

```sh
truenorth-mcp upgrade --check --bundle-dir <new-package-bundle>
truenorth-mcp upgrade --bundle-dir <new-package-bundle>
truenorth-mcp --check-config --strict
```

The check previews changes without writing. Before apply, ensure the Git worktree
and index are clean and no other server holds the worktree writer lease. Apply
uses the existing managed-file transaction: an unchanged, owned retired
`.kiro/hooks/jev-guard.json` is removed; a modified hook is preserved as a
conflict. A manifestless copy matching verified historical seed bytes and mode can
be adopted and retired. Unowned, unverifiable, or locally changed hooks are
preserved and reported; their owners must disable or remove them before running
the new runtime. Other hook files and unrelated settings are not removed.

Remove obsolete `features.jev`, top-level `jev`, and guard-only
`protected_paths` from the project's `.agent/config/rules.yml` without
overwriting unrelated settings. Non-strict configuration inspection warns on
these now-unknown keys; strict inspection rejects them. Remove client
registrations and hooks invoking `truenorth_guard_change` or
`truenorth-mcp guard`, then reconnect MCP clients. Jev endpoint and API-key
environment settings have no runtime consumer. No automatic Jev-report
transformation or telemetry deletion is part of this upgrade.

## JSON cockpit migration

1. Commit or back up the existing workspace.
2. Check `.agent/layout.yml` has `version: "1"` and requires `tasks/state.json`.
3. Run `truenorth-mcp migrate-cockpit-json --check` for a workspace that has
   legacy cockpit YAML. It reports the selected source, unsupported YAML constructs,
   and potential comment loss without writing.
4. Do not expect the runtime to read, rename, or convert legacy cockpit YAML during
   normal operations. Preserve the original workspace until the explicit migration
   workflow is complete and reviewed.
5. Start the runtime and inspect `resources/list`, then read
   `truenorth://state` and `truenorth://cockpit` before mutation. They serve JSON
   with their stable URIs.

Use the [compatibility issue form](https://github.com/vixygrey/truenorth-mcp/issues/new?template=compat.yml)
for a dropped field, failed JSON migration analysis, invalid phase mapping, or
unexpected resource result.

## Contract evidence

The runtime tests enforce this policy:

- `engine::agent_ws::layout::tests` validates layout version and required paths.
- `engine::backlog::tests` validates missing, legacy, local, external, and invalid
  backlog ownership declarations.
- `cli_diagnostics::external_backlog_rejects_cached_issue_entries` validates that
  `--check-config` rejects cached entries under external ownership.
- `tools::scaffold::tests::scaffold_emits_the_agent_tree_and_root_docs` validates
  that a fresh project receives explicit local backlog ownership.
- `engine::cockpit::tests` validates JSON cockpit mutations, source preservation,
  and state and release-plan field preservation.
- `resources::tests` and `resources::prop_tests` validate resource URI stability,
  JSON MIME types, `.agent/` backing paths, and arbitrary unknown state fields.
- `integration_tests` exercises the MCP client surface end to end.
