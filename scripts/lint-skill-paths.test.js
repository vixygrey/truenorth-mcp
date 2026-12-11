'use strict';

const assert = require('node:assert');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { execFileSync, spawnSync } = require('node:child_process');
const { afterEach, test } = require('node:test');

const lint = path.resolve(__dirname, 'lint-skill-paths.sh');
const roots = [];

afterEach(() => {
  for (const root of roots.splice(0)) fs.rmSync(root, { recursive: true, force: true });
});

function fixture(relativePath, content) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'truenorth-skill-paths-'));
  roots.push(root);
  const target = path.join(root, relativePath);
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(target, content);
  execFileSync('git', ['init', '--quiet'], { cwd: root });
  execFileSync('git', ['add', relativePath], { cwd: root });
  return root;
}

function run(root) {
  return spawnSync('bash', [lint, '--root', root], {
    cwd: root,
    encoding: 'utf8',
  });
}

test('rejects a retired YAML cockpit filename in a source skill', () => {
  const root = fixture('skills/example/SKILL.md', 'Write the handoff to `state.yaml`.\n');
  const result = run(root);
  assert.notStrictEqual(result.status, 0);
  assert.match(result.stderr, /retired YAML cockpit path/);
  assert.match(result.stderr, /skills\/example\/SKILL\.md:1/);
});

test('accepts the canonical qualified cockpit path', () => {
  const root = fixture(
    'skills/example/SKILL.md',
    'Write the handoff to `.agent/tasks/state.json`.\n',
  );
  const result = run(root);
  assert.strictEqual(result.status, 0, result.stderr);
});

test('rejects a qualified retired YAML cockpit path', () => {
  const root = fixture(
    'skills/example/SKILL.md',
    'Write the handoff to `.agent/tasks/state.yml`.\n',
  );
  const result = run(root);
  assert.notStrictEqual(result.status, 0);
  assert.match(result.stderr, /retired YAML cockpit path/);
});

test('accepts an explicitly marked legacy migration source example', () => {
  const root = fixture(
    'skills/migrate-spec/SKILL.md',
    'Legacy source input: `state.yaml`. <!-- truenorth-lint: allow-legacy-cockpit-path -->\n',
  );
  const result = run(root);
  assert.strictEqual(result.status, 0, result.stderr);
});

test('rejects an unmarked stale output path inside migrate-spec', () => {
  const root = fixture(
    'skills/migrate-spec/SKILL.md',
    'Generate `state.yaml` as the TrueNorth output.\n',
  );
  const result = run(root);
  assert.notStrictEqual(result.status, 0);
  assert.match(result.stderr, /retired YAML cockpit path/);
});

test('checks in-repo wiki pages', () => {
  const root = fixture('wiki/Skills-Plan.md', 'Read `release-plan.yaml`.\n');
  const result = run(root);
  assert.notStrictEqual(result.status, 0);
  assert.match(result.stderr, /wiki\/Skills-Plan\.md:1/);
});

test('rejects an ADR directory outside specs/adr/ (#653)', () => {
  const root = fixture(
    'skills/model-domain/ADR-FORMAT.md',
    'ADRs live in `docs/adr/` and use sequential numbering.\n',
  );
  const result = run(root);
  assert.notStrictEqual(result.status, 0);
  assert.match(result.stderr, /ADR path outside specs\/adr\//);
  assert.match(result.stderr, /skills\/model-domain\/ADR-FORMAT\.md:1/);
});

test('rejects an ADR file example outside specs/adr/', () => {
  const root = fixture('skills/commit-message/REFERENCE.md', '- `See-also: docs/ADR-001.md`\n');
  const result = run(root);
  assert.notStrictEqual(result.status, 0);
  assert.match(result.stderr, /ADR path outside specs\/adr\//);
});

test('accepts specs/adr/ paths, including a per-context specs/adr/', () => {
  const root = fixture(
    'skills/model-domain/SKILL.md',
    'Write `specs/adr/0001-orders.md`. A context keeps `src/ordering/specs/adr/`.\n',
  );
  const result = run(root);
  assert.strictEqual(result.status, 0, result.stderr);
});

test('accepts the workspace manifest root file (ADR-0016)', () => {
  const root = fixture('wiki/Troubleshooting.md', 'Read `.agent/workspace-manifest.yml`.\n');
  const result = run(root);
  assert.strictEqual(result.status, 0, result.stderr);
});
