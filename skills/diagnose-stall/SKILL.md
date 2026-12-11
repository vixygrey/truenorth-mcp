---
name: diagnose-stall
description: "Diagnose why agent orchestration stopped producing progress. A silent stall in a loop, dispatch-agents, or execute-group. Use it when work appears hung, there is no output for several minutes, or a subagent never returned."
kind: prose
---

# Diagnose Stall

> **HARD GATE** — Do NOT restart work blindly. Run this diagnostic first when orchestration goes quiet without an explicit terminal state.

Explicit handler for silent stalls in long-running agent workflows (`/loop`, `dispatch-agents`, or `execute-group`).

## Stall signals

| Signal                                        | Likely cause                                         |
| --------------------------------------------- | ---------------------------------------------------- |
| No stdout for >5 min on a monitored loop tick | Sleep/watcher misconfigured or prompt never re-armed |
| Subagent dispatched but no completion message | Agent hung, blocked on approval, or scope too large  |
| `dispatch-agents` cycle 3 reached with gaps   | Circuit exhausted — needs human escalation           |
| Verify command running >15 min                | Missing timeout or waiting on external service       |
| `handoff.next_skill` unchanged across turns   | Prior skill never wrote handoff                      |

## Process

1. **Read state** — `.agent/tasks/state.json`: `handoff.next_skill`, `active_flow`, `metrics.story_start`, open decisions.
2. **Check for contention**: inspect a `writer_lease_conflict` and the writer lock metadata named in the error. Do not delete the file. Close the owning server, or configure another MCP server connection with `TRUENORTH_ROOT` set to the parallel worktree and use that connection.
3. **Inspect terminals** — list background shells; note PIDs, last output timestamp, exit codes.
4. **Classify stall type:**
   - **waiting_approval** — tool blocked on user consent
   - **blocked_dependency** — prior task incomplete or red gate
   - **agent_exhausted** — max iterations/cycles reached
   - **misconfigured_loop** — duplicate sentinel, wrong regex, or sleeper not re-armed
   - **external_io** — network, CI, or deploy wait without timeout
   - **unknown** — escalate with evidence bundle
5. **Recommend recovery** — one action only (resume, kill PID, re-dispatch with smaller brief, escalate to user).
6. **Write the verification note** with classification, evidence, and recommended next skill.

## Integration

| Caller            | When to invoke                                          |
| ----------------- | ------------------------------------------------------- |
| `/loop` (Cursor)  | After two consecutive ticks with no observable progress |
| `dispatch-agents` | When a wave exceeds expected duration with zero returns |
| `execute-group`   | When a step checkpoint is overdue                       |
| User              | "Why did this stop?" / "Nothing is happening"           |

## Verify

→ verify: `test -f .agent/tasks/state.json`

## Handoff

Gate: READY → next: using-truenorth (if state unclear) or resume the prior skill from `.agent/tasks/state.json`
Writes: the verification note
