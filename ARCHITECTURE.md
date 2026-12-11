# Architecture

## Components

- `runtime/` is the Rust crate. It owns the MCP transport, typed tool inputs,
  resources, workspace validation, state mutations, and the bounded gate executor.
- `npm/` is a thin Node.js wrapper. It resolves the platform executable and
  distributes the skills. It is not a second runtime implementation.
- `skills/` holds the skills the package ships.
- `evals/methodology/` runs end-to-end scenarios in disposable workspaces.

The decisions that shape these components are the ADRs in `specs/adr/`. ADR-0023
records the current direction.

## Correctness properties

Tests and code comments cite these identities, for example "Property 12". Each one
names behavior that a property or golden test pins. The historical sources are the
designs that first defined each property, kept in Git history. Accepted ADRs decide
whether a property still applies. ADR-0023 retires the ontology and methodology
profiles, so P1, P10, P12, and P16 to P21 go when those features are removed.

| Property | Identity and current interpretation                                                                                   | Historical source                                                                                                                                    |
| -------- | --------------------------------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------- |
| P1       | Ontology alias rejection applies when the ontology surface is enabled.                                                | [Refactor](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/truenorth-mcp-refactor/design.md)   |
| P2       | A verification gate passes only on the observed zero exit result.                                                     | [Refactor](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/truenorth-mcp-refactor/design.md)   |
| P3       | Mutations leave schema-valid state and preserve unowned fields.                                                       | [Refactor](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/truenorth-mcp-refactor/design.md)   |
| P4       | Tier transforms preserve the declared invariants.                                                                     | [Refactor](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/truenorth-mcp-refactor/design.md)   |
| P5       | Active references do not point to absent or retired targets.                                                          | [Refactor](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/truenorth-mcp-refactor/design.md)   |
| P6       | Guarded machine-workspace writes stay under `.agent/`. ADR-0019 separately governs enumerated repository-seed writes. | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P7       | Cockpit relocation preserves unknown fields and version.                                                              | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P8       | Neutral grouping preserves the documented legacy mapping and fields.                                                  | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P9       | Invalid grouping input does not mutate state.                                                                         | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P10      | Profile default and unknown-name resolution follow the profile contract.                                              | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P11      | Post-merge sweep applies its safety conditions.                                                                       | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P12      | Commit issue decisions follow the selected profile.                                                                   | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P13      | Greenfield scaffolding does not overwrite user content.                                                               | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P14      | Bug references validate input and preserve tags.                                                                      | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P15      | Active skill references resolve after cleanup.                                                                        | [Profiles](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/agent-workspace-profiles/design.md) |
| P16      | Missing ontology feature settings preserve the enabled default.                                                       | [Ontology](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/optional-ontology/design.md)        |
| P17      | Disabled ontology tools and resource are absent.                                                                      | [Ontology](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/optional-ontology/design.md)        |
| P18      | Disabled ontology does not seed its backing file.                                                                     | [Ontology](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/optional-ontology/design.md)        |
| P19      | Enabled ontology has one guarded writable backing path.                                                               | [Ontology](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/optional-ontology/design.md)        |
| P20      | Generation replaces the shared empty stub only.                                                                       | [Ontology](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/optional-ontology/design.md)        |
| P21      | Ontology verification identifies the empty stub.                                                                      | [Ontology](https://github.com/vixygrey/truenorth-mcp/blob/66dd79ec09089ef01d328eb7938576a9cfac507b/specs/archive/optional-ontology/design.md)        |
