# Skills: Design

The Design phase turns a clear spec into a sound model and interface before code. The
skills here sharpen the domain language, stress-test the plan, find architectural
deepening opportunities, and explore interface options.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

`grill-me` holds the design work in one skill, with Design, Docs, Domain, and Glossary
modes.

---

## grill-me

Stress-tests a design with the user one question at a time, and finds facts itself from
the code and official docs. It absorbs the former `model-domain` and `define-language`.

- **Design mode** (the default): challenges each hard decision until it holds.
- **Docs mode**: checks every external API assumption against an official,
  version-matched source and records a confirmed, corrected, or unresolved verdict.
- **Domain mode**: captures invariants, legal state transitions, scenarios, and shared
  state races, and offers an ADR only for a hard-to-reverse trade-off.
- **Glossary mode**: picks one canonical term per concept and writes
  `.agent/memories/glossary.md`.
- **When to use it**: before building something with open design questions.
