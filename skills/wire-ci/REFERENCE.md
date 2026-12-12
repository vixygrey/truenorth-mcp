# Wire CI reference

There are no bundled per-stack templates. Build the workflow from the project's own lint,
test, build, and release commands, using the excerpts below as the model.

## Test Build Release workflow (Go excerpt)

```yaml
name: Test Build Release
on:
  push:
    branches: [main]
  pull_request:
    branches: [main]

permissions:
  contents: read

concurrency:
  group: pipeline-${{ github.workflow }}-${{ github.ref }}
  cancel-in-progress: true

jobs:
  lint:
    runs-on: ubuntu-22.04
    timeout-minutes: 10
    steps:
      - uses: actions/checkout@9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0  # v7.0.0
      - uses: actions/setup-go@924ae3a1cded613372ab5595356fb5720e22ba16  # v6.5.0
        with:
          go-version: '1.22'
          cache: true
      - uses: golangci/golangci-lint-action@55c2c1448f86e01eaae002a5a3a9624417608d84  # v6.5.2
        with:
          version: v1.64.8

  test:
    needs: [lint]
    runs-on: ubuntu-22.04
    steps:
      - uses: actions/checkout@9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0  # v7.0.0
      - uses: actions/setup-go@924ae3a1cded613372ab5595356fb5720e22ba16  # v6.5.0
        with:
          go-version: '1.22'
          cache: true
      - run: go vet ./...
      - run: go test ./... -count=1

  build:
    needs: [test]
    runs-on: ubuntu-22.04
    steps:
      - uses: actions/checkout@9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0  # v7.0.0
      - uses: actions/setup-go@924ae3a1cded613372ab5595356fb5720e22ba16  # v6.5.0
        with:
          go-version: '1.22'
          cache: true
      - run: go build ./...
      - run: jq -n --arg sha "${{ github.sha }}" '{sha: $sha}' > deploy-meta.json
      - uses: actions/upload-artifact@043fb46d1a93c77aae656e7c1c64a875d1fc6a0a  # v7.0.1
        with:
          name: deploy-meta
          path: deploy-meta.json

  release:
    if: github.ref == 'refs/heads/main' && github.event_name == 'push'
    needs: [build]
    permissions:
      contents: write
    steps:
      - uses: actions/checkout@9c091bb21b7c1c1d1991bb908d89e4e9dddfe3e0  # v7.0.0
        with:
          fetch-depth: 0
      # Tag-driven release: a `v*` tag triggers the release workflow.
      - run: echo "Run your tag-driven release command here."
        env:
          GITHUB_TOKEN: ${{ secrets.GITHUB_TOKEN }}
```

---

## Deploy workflow (web app excerpt)

```yaml
name: Deploy
on:
  workflow_run:
    workflows: ["Test Build Release"]
    types: [completed]

permissions:
  contents: read
  actions: read

concurrency:
  group: deploy-production
  cancel-in-progress: false

env:
  SITE_URL: "https://CHANGE-ME.example.com"

jobs:
  deploy:
    if: >
      github.event.workflow_run.conclusion == 'success' &&
      github.event.workflow_run.head_branch == 'main'
    runs-on: ubuntu-22.04
    environment: production
    steps:
      - uses: actions/download-artifact@3e5f45b2cfb9172054b4087a40e8e0b5a5461e7c # v8.0.1
        with:
          name: deploy-meta
          github-token: ${{ secrets.GITHUB_TOKEN }}
          run-id: ${{ github.event.workflow_run.id }}
          path: deploy-meta
      # Placeholder deploy step — the project ships no deploy templates and pins
      # no third-party action. Substitute your platform's own step here, or drop
      # the deploy job entirely for CLI and library repos. Pin whatever action
      # you choose to a full commit SHA rather than a tag. (GH #104)
      - name: Deploy
        run: |
          echo "Replace this step with your platform's deploy command."
          echo "commit=$(jq -r .sha deploy-meta/deploy-meta.json)"
          exit 1
      - name: Health check
        run: |
          curl -sf "${{ env.SITE_URL }}" || exit 1
```

---

## Self-releasing CLI (excerpt)

```yaml
build:
  needs: [test]
  steps:
    - run: make build
    - uses: actions/upload-artifact@043fb46d1a93c77aae656e7c1c64a875d1fc6a0a # v7.0.1
      with:
        name: myapp-cli-${{ github.sha }}
        path: dist/myapp-cli

release:
  needs: [build]
  if: github.ref == 'refs/heads/main' && github.event_name == 'push'
  steps:
    - uses: actions/download-artifact@3e5f45b2cfb9172054b4087a40e8e0b5a5461e7c # v8.0.1
      with:
        name: myapp-cli-${{ github.sha }}
        path: bin
    - run: make release # cross-compile assets only; host binary from artifact
    - run: myapp-cli release --verbose
```

A CLI or library has no `deploy.yml`. Its release job is the last step.

## Validate script

It needs `python3` with PyYAML. It exits non-zero on any failure, so a gate can run it.

```bash
set -euo pipefail
status=0
for f in .github/workflows/*.yml .github/workflows/*.yaml; do
  [ -f "$f" ] || continue
  if ! python3 -c 'import sys, yaml; yaml.safe_load(open(sys.argv[1]))' "$f"; then
    echo "FAIL: $f is not valid YAML" >&2
    status=1
  fi
  if ! grep -q 'permissions:' "$f"; then
    echo "FAIL: $f declares no permissions" >&2
    status=1
  fi
done
deploy=.github/workflows/deploy.yml
tbr=.github/workflows/test-build-release.yml
if [ -f "$deploy" ] && grep -q 'workflows: \["Test Build Release"\]' "$deploy"; then
  if ! grep -q '^name: Test Build Release$' "$tbr" 2>/dev/null; then
    echo "FAIL: $deploy listens for Test Build Release, but $tbr has another name" >&2
    status=1
  fi
fi
exit "$status"
```

## Local dry run

```bash
act push --dry-run -W .github/workflows/test-build-release.yml
```

`act` runs the workflow in a container and needs Docker. Without it, report that no local
dry run was possible. `gh workflow run` starts a real remote run, so it isn't a dry run.
Ask before using it.

## Common failures

| Failure                         | Cause                                       | Fix                                            |
| ------------------------------- | ------------------------------------------- | ---------------------------------------------- |
| `npm publish` fails             | The npm token isn't a repository secret     | Add the token to the repository secrets        |
| A release job can't write       | `permissions: contents: write` is missing   | Add it to the release job                      |
| `cargo publish` auth fails      | The registry token isn't set                | Add it to the job env or the cargo config      |
| `go vet` fails                  | The Go version doesn't match                | Use `go-version-file: go.mod`                  |
| `cargo clippy` errors           | New lints in an unpinned toolchain          | Pin the toolchain, then fix the lints          |
| `act` isn't found               | It isn't installed, or Docker isn't running | Install `act` and start Docker                 |
| A hardcoded Node version        | The workflow ignores `.nvmrc`               | Use `node-version-file: .nvmrc`                |
| Deploy never runs               | The workflow was renamed                    | Keep `name: Test Build Release`                |
| The release rebuilds the binary | The build artifact wasn't downloaded        | Download the build artifact in the release job |
