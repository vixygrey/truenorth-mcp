# Elaborate Spec Reference

## Prior-art search

```bash
rg -l "<keyword>" --glob '!node_modules' .
jq '.dependencies, .devDependencies' package.json 2>/dev/null
```

Check, in order:

- This repository, including its ADRs
- The skill catalog, through `search_skills`
- The package registries that apply: npm, PyPI, or crates.io
- The library's official documentation. Quote one API detail you relied on.

## Scope entry

```yaml
prior_art:
  - candidate: "<name>"
    source: "<URL or path>"
    verdict: adopt # adopt | extend | compose | build
    notes: "<why it fits or doesn't>"
```
