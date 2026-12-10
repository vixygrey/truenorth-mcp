'use strict';

const assert = require('node:assert');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { test } = require('node:test');

const {
  buildManifest,
  parseCatalog,
  serialized,
  validatePlanningArtifacts,
} = require('./build-bundle-manifest.js');

const root = path.resolve(__dirname, '..');

test('current bundle manifest is deterministic and matches tracked skills', () => {
  const manifest = buildManifest(root);
  const paths = manifest.files.map((entry) => entry.path);
  assert.deepStrictEqual(paths, [...paths].sort());
  assert.strictEqual(new Set(paths).size, paths.length);
  assert.ok(paths.includes('skills/senior-developer/SKILL.md'));
  assert.ok(paths.every((entry) => !entry.endsWith('.DS_Store')));
  assert.ok(manifest.files.every((entry) => /^[a-f0-9]{64}$/.test(entry.sha256)));
  assert.ok(manifest.files.every((entry) => entry.mode === '0644' || entry.mode === '0755'));
  assert.strictEqual(manifest.schema_version, 3);
  assert.strictEqual(manifest.workspace_schema_version, '3');
  assert.deepStrictEqual(
    manifest.skill_sets.map((set) => set.name),
    ['core', 'integrations', 'maintainer', 'visual'],
  );
  const coreSkills = manifest.skill_sets.find((set) => set.name === 'core').skills;
  assert.strictEqual(coreSkills.length, 64);
  assert.strictEqual(manifest.skill_sets.flatMap((set) => set.skills).length, 70);
  assert.ok(coreSkills.includes('senior-developer'));
  assert.ok(coreSkills.includes('execute-group'));
  assert.ok(!coreSkills.includes('build-group'));
  assert.ok(!coreSkills.includes('execute-plan'));
  assert.ok(!coreSkills.includes('run-planning'));
});

test('catalog is JSON build metadata and is not packaged', () => {
  const catalogPath = path.join(root, 'skills', 'catalog.json');
  assert.ok(fs.existsSync(catalogPath));
  assert.ok(!fs.existsSync(path.join(root, 'skills', 'catalog.yml')));
  assert.deepStrictEqual(JSON.parse(fs.readFileSync(catalogPath, 'utf8')), parseCatalog(root));
  assert.ok(!fs.existsSync(path.join(root, 'npm', 'skills', 'catalog.json')));
});

test('catalog JSON diagnostics name the canonical source', (t) => {
  const fixtureRoot = fs.mkdtempSync(path.join(os.tmpdir(), 'truenorth-catalog-'));
  t.after(() => fs.rmSync(fixtureRoot, { recursive: true, force: true }));
  fs.mkdirSync(path.join(fixtureRoot, 'skills'));
  fs.writeFileSync(path.join(fixtureRoot, 'skills', 'catalog.json'), '{');
  assert.throws(() => parseCatalog(fixtureRoot), /skills\/catalog\.json:/);
});

test('current bundle retains older supported origins and the preceding release', () => {
  const manifest = buildManifest(root);
  assert.deepStrictEqual(manifest.supported_from, ['1.0.2', '1.0.4', '1.0.5', '1.2.1', '2.0.0']);
  const previous = JSON.parse(fs.readFileSync(path.join(root, 'npm/bundle/history/2.0.0.json')));
  assert.strictEqual(previous.bundle_version, '2.0.0');
  assert.strictEqual(previous.workspace_schema_version, '3');
  assert.deepStrictEqual(previous.supported_from, ['1.0.2', '1.0.4', '1.0.5', '1.2.1']);
});

test('planning artifacts have one canonical writer and path', () => {
  const catalog = parseCatalog(root);
  const ownership = Object.fromEntries(
    Object.entries(catalog.planning_artifacts).map(([name, artifact]) => [
      name,
      { path: artifact.path, writer: artifact.writer },
    ]),
  );
  assert.deepStrictEqual(ownership, {
    'release-index': {
      path: '.agent/tasks/release-plan.json',
      writer: 'plan-release',
    },
    'group-manifest': {
      path: '.agent/tasks/<capsule>/group.yml',
      writer: 'slice-tasks',
    },
    'traceability-report': {
      path: '.agent/tasks/traceability.yml',
      writer: 'trace-requirement',
    },
    'group-test-plan': {
      path: '.agent/tasks/<capsule>/test-plan.md',
      writer: 'plan-tests',
    },
    'work-item-specification': {
      path: '.agent/tasks/<capsule>/<task-id>-spec.md',
      writer: 'plan-work',
    },
    'work-item-task-ledger': {
      path: '.agent/tasks/<capsule>/<task-id>-tasks.yml',
      writer: 'plan-work',
    },
  });
});

test('planning artifact validation rejects ownership conflicts', () => {
  const catalog = parseCatalog(root);
  const duplicatePath = structuredClone(catalog);
  duplicatePath.planning_artifacts['group-test-plan'].path =
    duplicatePath.planning_artifacts['group-manifest'].path;
  assert.throws(
    () => validatePlanningArtifacts(duplicatePath),
    /planning artifacts group-manifest and group-test-plan share path/,
  );

  const missingWriter = structuredClone(catalog);
  delete missingWriter.planning_artifacts['work-item-specification'].writer;
  assert.throws(
    () => validatePlanningArtifacts(missingWriter),
    /planning artifact work-item-specification is missing writer/,
  );

  const missingArtifact = structuredClone(catalog);
  delete missingArtifact.planning_artifacts['group-test-plan'];
  assert.throws(
    () => validatePlanningArtifacts(missingArtifact),
    /planning artifacts must declare exactly the required ownership contract/,
  );
});

test('planning artifact validation rejects unknown or duplicate readers', () => {
  const catalog = parseCatalog(root);
  const unknownReader = structuredClone(catalog);
  unknownReader.planning_artifacts['release-index'].readers.push('missing-skill');
  assert.throws(
    () => validatePlanningArtifacts(unknownReader),
    /planning artifact release-index names unknown reader missing-skill/,
  );

  const duplicateReader = structuredClone(catalog);
  duplicateReader.planning_artifacts['group-manifest'].readers.push('plan-work');
  assert.throws(
    () => validatePlanningArtifacts(duplicateReader),
    /planning artifact group-manifest repeats reader plan-work/,
  );

  const writerReader = structuredClone(catalog);
  writerReader.planning_artifacts['work-item-task-ledger'].readers.push('plan-work');
  assert.throws(
    () => validatePlanningArtifacts(writerReader),
    /planning artifact work-item-task-ledger lists its writer as a reader/,
  );
});

test('checked-in current bundle manifest is current', async () => {
  const expected = await serialized(buildManifest(root));
  const actual = fs.readFileSync(path.join(root, 'npm/bundle/current.json'), 'utf8');
  assert.strictEqual(actual, expected);
});
