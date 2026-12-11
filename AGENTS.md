# AGENTS.md

This is the agent guide for contributing to TrueNorth-MCP. TrueNorth-MCP is a
verification and provenance layer for agent-written code (ADR-0023). The runtime
crate is Rust, under `runtime/`. A thin Node.js wrapper under `npm/` distributes
the binary.

## This repository does not run TrueNorth on itself

Do not connect the TrueNorth MCP server to this repository, and do not create a
`.agent/` workspace here. `.agent/` is gitignored. To exercise the product, use the
methodology evals under `evals/methodology/`, which run against their own fixtures
in disposable workspaces, or a separate test project.

The product's workspace layout, write authority, and cockpit files are documented in
the "Output files" section of `CONVENTIONS.md`, in ADR-0019, ADR-0022, and ADR-0023,
and in the wiki.

## Working rules

- GitHub Issues is the backlog source of truth.
- Work on a short-lived branch off `main` and merge back through a rebase-merge pull
  request. Each commit lands on `main` as written, so each one must build and pass the
  gates on its own.
- Commits are atomic and follow Conventional Commits. A commit references its issue
  when it has one.
- Run the local gates before you open a pull request: `cargo fmt --check`,
  `cargo clippy --locked --all-targets -- -D warnings`, and `cargo test --locked` in
  `runtime/`, then `bash scripts/preflight.sh check wrapper format evals artifact-smoke`.
- Edit skills only under `skills/`. The build generates `npm/skills/` at pack time, so
  never commit it.

## Conventions

The engineering standards and the house writing rules live in `CONVENTIONS.md` at the
repository root. They apply to all code and prose this project produces.
