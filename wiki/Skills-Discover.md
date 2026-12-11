# Skills: Discover

The Discover phase answers "where am I, and what already exists?" before any design or
code. The skills here bootstrap context, find prior art, shape a rough idea into a spec,
and route you to the right next skill.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

---

## using-truenorth

Finds where the project stands and which skill to run next.

- **What it does**: reads the conventions and cockpit through the `truenorth://`
  resources, reads `AGENTS.md`, calls `get_git_context`, reports blockers, and recommends
  one next skill. It absorbs the former `survey-context`, `map-codebase`, and
  `session-state` skills.
- **Existing codebase**: when no tech-stack note exists, it maps the stack, architecture,
  and conventions into `.agent/product/tech-stack.md`.
- **State**: it never edits `state.json` by hand. The runtime tools own it.
- **When to use it**: at the start of a session or task, after a break, when joining an
  existing codebase, or when unsure what to do.

## elaborate-spec

Turns a rough idea into a bounded scope, or checks a plan someone hands you.

- **What it does**: clarifies the idea with the user one question at a time, writes
  `.agent/product/scope.yml`, records prior art with an adopt, extend, compose, or build
  verdict, measures the impact on existing callers, and gives a `READY` verdict.
- **Ready check**: the scope is bounded, the work splits into vertical slices, and the
  committed `.agent/config/gates.yml` has a `verify` command and a `test` template.
- **Absorbs**: the former `scope-work`, `research-first`, `assess-impact`, and
  `audit-plan` skills.
- **When to use it**: before planning a feature, or to check an incoming plan or PRD.
