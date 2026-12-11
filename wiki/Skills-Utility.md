# Skills: Utility and cross-phase

These skills do not belong to one lifecycle phase. They run before engagement, across
phases, or as standalone specialized operations: plan intake, large-effort mapping, stall
diagnosis, documentation and writing aids, reporting and dashboards, benchmarking, design
extraction, and server hardening.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

---

## Intake and orientation

### diagnose-stall

Diagnose why agent orchestration stopped producing progress.

- **What it does**: reads the state, checks for contention, inspects the background
  terminals, classifies the stall type (waiting_approval, blocked_dependency,
  agent_exhausted, misconfigured_loop, external_io, unknown), and recommends one recovery
  action.
- **When to use it**: when work appears hung, there is no output for several minutes, or a
  subagent never returned. It is invoked by `/loop`, `dispatch-agents`, and `execute-group`.
- **Hard gate**: do not restart work blindly. Run the diagnostic first.
- **Handoff**: `using-truenorth` if the state is unclear, or resume the prior skill.

---

## Documentation and writing aids

## Reporting and visualization

## Specialized operations
