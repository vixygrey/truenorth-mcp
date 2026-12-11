# Runtime performance baseline

Informational, non-gating measurements for TrueNorth-MCP. Fresh-process startup does not clear operating-system filesystem caches. Raw samples and full environment metadata are in [runtime-baseline.json](runtime-baseline.json).

## Environment

- Commit: `9cc740863bf4e3f99b431262a5c486de59489327`
- Runtime: `2.0.1`
- Platform: `darwin arm64 25.6.0`
- CPU: Apple M4
- Logical CPUs: 10
- Memory: 25769803776 bytes
- Node: `v26.15.0`
- Rust: `rustc 1.88.0 (6b00bc388 2025-06-23)`
- Build profile: release

## Timing summary

| Operation | Median | Mean | p95 | Min | Max | Unit |
| --- | ---: | ---: | ---: | ---: | ---: | --- |
| Fresh-process initialize | 14.604 | 15.007 | 18.827 | 9.508 | 19.161 | ms |
| Idle resident memory | 12992 | 12998.4 | 13056 | 12912 | 13088 | KiB |
| tools/list | 0.111 | 0.123 | 0.208 | 0.089 | 0.255 | ms |
| index_skills | 1.643 | 1.699 | 2.108 | 1.458 | 2.264 | ms |
| get_skill | 0.095 | 0.098 | 0.109 | 0.09 | 0.113 | ms |
| build_skill_graph | 12.11 | 12.43 | 13.079 | 11.789 | 13.115 | ms |
| verify gate round trip | 10.296 | 10.308 | 10.721 | 9.832 | 10.85 | ms |
| Watcher response | 221.342 | 220.75 | 222.284 | 217.891 | 222.489 | ms |

Estimated verify-gate runtime overhead, excluding the calibrated `/bin/sh -c true` command: **8.18 ms**.

## Skill payload

Canonical skill: `using-truenorth`. Token estimates use `ceil(Unicode characters / 4)`.

| Content bytes | MCP result bytes | Estimated tokens |
| ---: | ---: | ---: |
| 3726 | 4000 | 932 |

## Catalog input

- Skills: 17
- Skill files: 17
- Input bytes: 77187

## Reproduce

```bash
node scripts/benchmark-runtime.js --output benchmarks
```

The suite records raw samples and spread. It defines no regression threshold. Run measurements on an otherwise idle machine and compare only equivalent environments.
