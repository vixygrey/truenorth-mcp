# Release Branch Reference

## Message format

From [Conventional Commits 1.0.0](https://www.conventionalcommits.org/en/v1.0.0/#specification):

```text
<type>[optional scope][optional !]: <description>

[optional body]

[optional footer(s)]
```

- Types: `feat`, `fix`, `docs`, `style`, `refactor`, `perf`, `test`, `build`, `ci`,
  `chore`, and `revert`.
- A revert starts with `revert:` and the reverted header, and its body says
  `This reverts commit <hash>.`
- Footers use the Git trailer form `Token: value`, such as `Refs: #123`. Indent each
  continuation line of a multi-line footer.
- A rebase-merge lands every commit on the default branch as written, so each one follows
  the format and builds on its own. The PR title follows the same format.

| Commit                                             | Release with the default Angular preset |
| -------------------------------------------------- | --------------------------------------- |
| `fix:` or `perf:`                                  | Patch                                   |
| `feat:`                                            | Minor                                   |
| Any type with `!` or `BREAKING CHANGE:`            | Major                                   |
| `docs`, `chore`, `test`, `ci`, `refactor`, `style` | None                                    |

A project's release config, such as `release.config.js` or `.releaserc`, can map types
differently. Follow it when it does.

## PR body

```bash
gh pr create --title "<type>(<scope>): <description>" --body "$(cat <<'EOF'
## Summary

- What this PR does, and the key decisions

## Verification

- truenorth_verify_gate result and the receipt's command_sha256
- Coverage against the configured thresholds
EOF
)"
```

## Solo git

```bash
git fetch origin "$DEFAULT_BRANCH"
git merge-base --is-ancestor "origin/$DEFAULT_BRANCH" "$FEATURE_BRANCH"
# Continue only after explicit merge approval.
bash skills/release-branch/scripts/check-route.sh --mode solo-git --action merge --approved
git switch "$DEFAULT_BRANCH"
git merge --ff-only "$FEATURE_BRANCH"
git push origin "$DEFAULT_BRANCH"
```

## Cleanup

```bash
# Only after explicit cleanup approval.
bash skills/release-branch/scripts/check-route.sh --mode "$MODE" --action cleanup --approved
git worktree prune
git worktree remove ../<branch-name>
git branch -d <branch-name>
```

If cleanup finds uncommitted changes, stop. Force removal needs a new approval that names
the dirty worktree.
