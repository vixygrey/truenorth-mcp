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

## research-first

Look before you build. Search for prior art before implementing.

- **What it does**: reads the scope and current task, then searches in order (this repo,
  the skill catalog, the package registries, the web docs), reads any locally cached
  source for API shapes, and appends a prior-art section to the scope or the active story.
- **When to use it**: after `using-truenorth` and before `elaborate-spec`, when adding a
  dependency, or when the task may already be solved.
- **Inputs**: the product scope, the release plan and task groups, the current task
  statement.
- **Outputs**: a prior-art section with a verdict per candidate.
- **The verdict matrix**: adopt (use as-is), extend (wrap or configure), compose (chain
  existing skills or modules), or build (new code, justified).
- **Hard gate**: do not implement until you search. The minimum outcome is one of adopt,
  extend, compose, or build, with evidence.
- **Handoff**: feeds the prior-art into `elaborate-spec`.

## elaborate-spec

Refine a rough idea into a clear specification through dialogue. No code is written.

- **What it does**: listens to the idea, asks clarifying questions one at a time (problem
  clarity, solution boundaries, success criteria, constraints), surfaces hidden
  assumptions, synthesizes a summary aligned with the countable-story format, and writes
  `.agent/tasks/planning-context.yml`.
- **When to use it**: when the user has a vague idea, wants to think through a feature
  before planning, or needs to turn "I want X" into a concrete spec.
- **Inputs**: the user's rough idea, and the prior-art from `research-first` when present.
- **Outputs**: `.agent/tasks/planning-context.yml`, consumed by `scope-work` and
  `slice-tasks`.
- **Hard gate**: do not proceed to planning or code until the problem space is clear.
  When the request admits two or more valid interpretations, list them and ask the user to
  choose rather than guess.
- **Handoff**: to `model-domain` when the domain needs work, `plan-release` then
  `plan-work` when ready to plan, or `grill-me` for architecture decisions.
