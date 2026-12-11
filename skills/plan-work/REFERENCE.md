# Plan Work Reference

## Release index

```json
{
  "release": { "version": "2.29.0", "status": "planning" },
  "groups": [
    {
      "group_id": "m01",
      "group_kind": "milestone",
      "title": "Authentication",
      "capsule_dir": ".agent/tasks/m01-authentication"
    }
  ],
  "tasks": [
    {
      "group_id": "m01",
      "group_kind": "milestone",
      "task_name": "Add login behavior",
      "verify_command": "npm test -- login"
    }
  ]
}
```

For ungrouped work, leave out `groups[]`, `group_id`, and `group_kind`.

## Manifest

`group.yml` in the capsule. For ungrouped work, store one entry in
`.agent/tasks/<task-id>/group.yml` without the group fields.

```yaml
group_id: m01
group_kind: milestone
title: Authentication
status: todo
work_items:
  - task_id: "42"
    title: Login
    status: todo
    task_name: Add login behavior
    verify_command: npm test -- login
    delta: ADDED
    spec: 42-spec.md
    tasks: 42-tasks.yml
```

## Test plan

```markdown
# Test design: <scope id and title>

## Scenarios

### SC-<task-id>-P0-01: <observable behavior>

- Risk: P0
- Owner: <task id>
- Level: unit | integration | end-to-end
- Setup, action, and expected result
- Verify: `<runnable command>`

## Coverage

| Behavior   | Task id   | Scenario ids       | Risk |
| ---------- | --------- | ------------------ | ---- |
| <behavior> | <task-id> | SC-<task-id>-P0-01 | P0   |

## Deferred

- <P2 or P3 scenario, owner, and reason>
```

## Task ledger

```yaml
task_id: "42"
title: Login
status: failing
tasks:
  - id: 1
    description: "Add login form behavior"
    verify: "npm test -- login-form.test.tsx"
    risk: P1
    status: failing
```

## Spec

```markdown
# Work item <id>: <title>

**type:** feat | fix | refactor · **risk:** P0 | P1 | P2 | P3

## Context

## Requirements

#### ADDED: <requirement>

## Steps

1. <Step> verify: `<runnable command>`

## Manual check

## Out of scope

## Risks
```

A `MODIFIED`, `REMOVED`, or `RENAMED` requirement states the behavior before and after:

```markdown
#### MODIFIED: User can reset a password through an email link

**Before:** Reset needed administrator approval.
**After:** A signed email link resets the password and expires after one hour.
```

## Risk

Rate by behavior and impact, not effort. Keep the risk from `test-plan.md` when it exists.

- **P0:** critical path, data loss, an authentication or security boundary, or an
  external integration.
- **P1:** core behavior, state changes, or standard business value.
- **P2:** utility behavior, layout, or display-only data.
- **P3:** docs, cosmetic changes, or no behavior change.

## WSJF

Use it only when the project or user selects it. WSJF is business value plus time
criticality plus risk reduction, divided by job size. Score each from 1 to 10 on the scale
1, 2, 3, 5, 8, 10, where job size 1 is hours and 10 is a month or more. An item below 1.5
is a candidate to cut.
