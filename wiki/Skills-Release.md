# Skills: Release

The Release phase integrates a finished branch: draft the commit message, verify the
gates, and land the change. Two skills run in order.

For the full arc across phases, see [The skill workflow](The-skill-workflow). For the
alphabetical list, see [Skill index](Skill-index).

---

## release-branch

Writes the commit messages and lands a finished branch through the project's route,
`solo-git` or `team-pr`.

- **Commit messages**: Conventional Commits with the SemVer bump each implies, one logical
  change per commit. It absorbs the former `commit-message` skill.
- **Before landing**: `truenorth_verify_gate`, the configured coverage thresholds, a
  current `security-review`, and `trace-requirement` in gate mode.
- **Approval**: every merge, push, tag, publish, and cleanup asks first, and
  `scripts/check-route.sh` checks that approval immediately before the action.
- **Route**: the mode comes from the project's `AGENTS.md`, or from the user. It's never
  inferred. `team-pr` rebase-merges the PR, so each atomic commit lands on `main`
  unchanged.
