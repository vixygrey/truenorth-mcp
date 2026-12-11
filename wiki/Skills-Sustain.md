# Skills: Sustain

The Sustain phase keeps the project and its own tooling healthy across sessions. The skills
group into session and context management, agent delegation, document authoring, and
catalog maintenance.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

---

## Session and context

## Agent delegation

These two are a deliberate pair. The distinction is stated in both.

## Document authoring

## Catalog maintenance

These skills maintain the skill library itself. This is the runtime governing its own
tooling with the same discipline it applies to a target project.

### migrate-spec

Detect a foreign spec artifact and transform it into the project YAML layout.

- **What it does**: auto-detects the source framework (GSD, spec-kit, or BMAD) by
  fingerprint, inventories the artifacts, transforms them one at a time with diffs and
  confirmation into `.agent/` and `specs/`, tracks source IDs as first-class YAML fields,
  and regenerates the state file. No code is written.
- **When to use it**: when migrating foreign spec docs.
- **Hard gate**: never overwrite an existing `specs/` file without explicit confirmation;
  merge, do not clobber. It also stops and asks on a partial artifact set, a wrong trigger,
  a stale source, or active divergence.
