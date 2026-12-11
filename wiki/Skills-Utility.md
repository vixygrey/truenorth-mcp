# Skills: Utility and cross-phase

These skills do not belong to one lifecycle phase. They run before engagement, across
phases, or as standalone specialized operations: plan intake, large-effort mapping, stall
diagnosis, documentation and writing aids, reporting and dashboards, benchmarking, design
extraction, and server hardening.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

---

## Intake and orientation

### audit-plan

Evaluate an incoming project plan against the principles and conventions, and produce a
READY or NOT READY verdict.

- **What it does**: scores the plan through three lenses (principles alignment, conventions
  completeness, and a pre-flight of the build commands), closes gaps conversationally, and
  writes a plan audit report with a verdict.
- **When to use it**: when a new project arrives, when adapting a foreign plan, or before
  `seed-conventions` on an unfamiliar codebase.
- **Hard gate**: do not start build skills until the verdict is READY. A plan missing test
  commands, scope boundaries, or success criteria produces drift.
- **Handoff**: `survey-context` (READY), `seed-conventions` (needs bootstrapping),
  `elaborate-spec` (needs elaboration), `migrate-spec` (foreign format), or `grill-me`.

### diagnose-stall

Diagnose why agent orchestration stopped producing progress.

- **What it does**: reads the state, checks for contention, inspects the background
  terminals, classifies the stall type (waiting_approval, blocked_dependency,
  agent_exhausted, misconfigured_loop, external_io, unknown), and recommends one recovery
  action.
- **When to use it**: when work appears hung, there is no output for several minutes, or a
  subagent never returned. It is invoked by `/loop`, `dispatch-agents`, and `execute-group`.
- **Hard gate**: do not restart work blindly. Run the diagnostic first.
- **Handoff**: `survey-context` if the state is unclear, or resume the prior skill.

---

## Documentation and writing aids

### maintain-wiki

Keep the concept-wiki bundle consistent with its source docs.

- **What it does**: three operations. Ingest (regenerate concept pages from a source doc, a
  SKILL.md, or the conventions), lint (stale, orphan, missing cross-reference,
  contradiction, broken link), and query (search across the concept pages).
- **When to use it**: to keep the wiki current with the skills, the conventions, and the
  agent guide.
- **Hard gate**: none stated. The verify confirms no concept page is older than its source.

## Reporting and visualization

### run-benchmark

Run deterministic skill benchmarks with isolated with-skill and without-skill contexts.

- **What it does**: executes a versioned JSON definition in fresh disposable workspaces,
  runs direct code graders, and emits one stable JSON schema with per-run evidence and
  weighted train and validation deltas.
- **Command**: `node skills/run-benchmark/scripts/run.js --definition <path> --skill
skills/<name>/SKILL.md --output .agent/tasks/<capsule>/benchmark-<name>.json`.
- **Baseline**: use `--update-baseline <path>` before a change and
  `--check-baseline <path>` after it. A lower validation delta fails.
- **Hard gate**: missing definitions, skills, or baselines are unavailable and
  non-passing. Failed or timed-out graders remain failed evidence. Scores measure change;
  they do not certify correctness.

---

## Specialized operations
