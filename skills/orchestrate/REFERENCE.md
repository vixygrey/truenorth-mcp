# Orchestrate Reference

## Brief

```yaml
goal: "<one sentence: what success looks like>"
in_scope: ["<files or modules>"]
out_of_bounds: ["<what not to touch>"]
verify: "<runnable command>"
prior_decisions: ["<only the decisions this task depends on>"]
```

Scale the brief to the risk:

| Depth    | Use it for                                | Include                                                   |
| -------- | ----------------------------------------- | --------------------------------------------------------- |
| Full     | High-risk or security-sensitive work      | The brief, the relevant conventions, and the threat model |
| Standard | Most implementation tasks                 | The brief                                                 |
| Minimal  | Read-only exploration and low-risk probes | The goal, the verify command, and the file list           |

Leave out the full conversation, whole files, and decisions the task doesn't need. Each
subagent starts with an empty context, so the brief size drives its cost and its error
rate.

## Result

Ask each subagent to return its task, whether its verify command passed, a short summary,
and the verify output. A subagent that's slow or blocked reports one line of status.

## Common chains

| Goal               | Chain                                                 |
| ------------------ | ----------------------------------------------------- |
| Check the stack    | `using-truenorth`, `elaborate-spec`, `kickoff-branch` |
| Plan               | `using-truenorth`, `elaborate-spec`, `plan-work`      |
| Build one behavior | `develop-tdd`, `verify-work`                          |
| Fix a bug          | `fix-bug`, `develop-tdd`, `verify-work`               |
| Review and ship    | `review`, `release-branch`                            |
| Security pass      | `security-review`, `review`                           |
