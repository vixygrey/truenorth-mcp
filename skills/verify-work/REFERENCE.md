# Verify Work Reference

## Cold-start check

Adapt this to the project's agent guide.

```bash
pkill -f "<dev-server>" 2>/dev/null || true
rm -rf .next/cache node_modules/.cache 2>/dev/null || true
<run command> &
sleep 3 && curl -sf http://localhost:<port>/health || echo "BOOT FAIL"
```

## CLI checklist

Use this instead of the cold-start check for a CLI tool.

1. `<binary> --help` prints usage.
2. `<binary> --version` matches the manifest.
3. A README example command prints non-empty output.
4. `<binary> --invalid-flag` exits nonzero with an error message.

## Evidence template

```yaml
task_id: task-17
verified_at: "2026-06-11T14:30:00Z"
risk: P1
verifier: verify-work
verify_gate:
  passed: true
  command_sha256: "<from the gate receipt>"
  config_commit: "<from the gate receipt>"
behavior:
  action: "npm run smoke -- login"
  expected: "Login form renders"
  actual: "Login form rendered"
  passed: true
manual:
  required: false
gaps: []
```

Record each gap as a row with the step, expected, actual, and status. Send gaps to
`plan-work` as new steps with verify commands, then verify again.

## Defect-class sweep

```json
{
  "defect_class": "fail-open-verify",
  "search_pattern": "\\|\\| echo",
  "match_count": 0,
  "sweep_scope": "src/**",
  "patched_in_change": [],
  "tracking_issues": []
}
```

For a security-relevant class, also add a row to the CWE fixture table in
`security-review`. At `MEDIUM` impact or above, add a regression test and a
false-positive exclusion rule. At `HIGH` or above, update the threat model.
