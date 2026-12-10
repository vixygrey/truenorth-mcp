'use strict';

const crypto = require('node:crypto');
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');

const { trackedSkillFiles } = require('./sync-npm-skills.js');
const REQUIRED_PLANNING_ARTIFACTS = [
  'group-manifest',
  'group-test-plan',
  'release-index',
  'traceability-report',
  'work-item-specification',
  'work-item-task-ledger',
];

function trackedPaths(repoRoot, prefix) {
  const output = execFileSync('git', ['ls-files', '-z', prefix], {
    cwd: repoRoot,
    encoding: 'buffer',
  });
  return output.toString('utf8').split('\0').filter(Boolean).sort();
}

function parseCatalog(repoRoot) {
  const catalogPath = path.join(repoRoot, 'skills', 'catalog.json');
  let catalog;
  try {
    catalog = JSON.parse(fs.readFileSync(catalogPath, 'utf8'));
  } catch (error) {
    throw new Error(`skills/catalog.json: ${error.message}`);
  }
  validateCatalog(repoRoot, catalog);
  return catalog;
}

function validateCatalog(repoRoot, catalog) {
  if (catalog.schema_version !== 2)
    throw new Error('skills/catalog.json: unsupported schema version');
  if (!catalog.sets.core) throw new Error('skills/catalog.json: missing core set');
  for (const [name, metadata] of Object.entries(catalog.sets)) {
    for (const field of ['support', 'description', 'prerequisites']) {
      if (!metadata[field]) throw new Error(`skills/catalog.json: set ${name} is missing ${field}`);
    }
  }
  const rootSkills = trackedPaths(repoRoot, 'skills')
    .filter((entry) => /^skills\/[^/]+\/SKILL\.md$/.test(entry))
    .map((entry) => entry.split('/')[1]);
  const declared = Object.keys(catalog.skills).sort();
  if (JSON.stringify(rootSkills) !== JSON.stringify(declared)) {
    throw new Error(
      'skills/catalog.json: declared skills do not exactly match tracked skill directories',
    );
  }
  for (const [skill, set] of Object.entries(catalog.skills)) {
    if (!catalog.sets[set])
      throw new Error(`skills/catalog.json: ${skill} names unknown set ${set}`);
  }
  validatePlanningArtifacts(catalog);
}

function validatePlanningArtifacts(catalog) {
  const names = Object.keys(catalog.planning_artifacts).sort();
  if (JSON.stringify(names) !== JSON.stringify(REQUIRED_PLANNING_ARTIFACTS)) {
    throw new Error(
      'skills/catalog.json: planning artifacts must declare exactly the required ownership contract',
    );
  }
  const paths = new Map();
  for (const [name, artifact] of Object.entries(catalog.planning_artifacts)) {
    if (!artifact.path) {
      throw new Error(`skills/catalog.json: planning artifact ${name} is missing path`);
    }
    if (!artifact.writer) {
      throw new Error(`skills/catalog.json: planning artifact ${name} is missing writer`);
    }
    if (!catalog.skills[artifact.writer]) {
      throw new Error(
        `skills/catalog.json: planning artifact ${name} names unknown writer ${artifact.writer}`,
      );
    }
    if (paths.has(artifact.path)) {
      throw new Error(
        `skills/catalog.json: planning artifacts ${paths.get(artifact.path)} and ${name} share path ${artifact.path}`,
      );
    }
    paths.set(artifact.path, name);
    if (!Array.isArray(artifact.readers) || artifact.readers.length === 0) {
      throw new Error(`skills/catalog.json: planning artifact ${name} must name readers`);
    }
    const readers = new Set();
    for (const reader of artifact.readers) {
      if (!catalog.skills[reader]) {
        throw new Error(
          `skills/catalog.json: planning artifact ${name} names unknown reader ${reader}`,
        );
      }
      if (reader === artifact.writer) {
        throw new Error(
          `skills/catalog.json: planning artifact ${name} lists its writer as a reader`,
        );
      }
      if (readers.has(reader)) {
        throw new Error(`skills/catalog.json: planning artifact ${name} repeats reader ${reader}`);
      }
      readers.add(reader);
    }
  }
}

function fileRecord(repoRoot, relative) {
  const absolute = path.join(repoRoot, relative);
  const bytes = fs.readFileSync(absolute);
  const executable = (fs.statSync(absolute).mode & 0o111) !== 0;
  return {
    path: relative.split(path.sep).join('/'),
    sha256: crypto.createHash('sha256').update(bytes).digest('hex'),
    mode: executable ? '0755' : '0644',
  };
}

function buildManifest(repoRoot) {
  const packageRoot = path.join(repoRoot, 'npm');
  const packageJson = JSON.parse(fs.readFileSync(path.join(packageRoot, 'package.json'), 'utf8'));
  const catalog = parseCatalog(repoRoot);
  const skillSets = Object.entries(catalog.sets)
    .sort(([left], [right]) => left.localeCompare(right))
    .map(([name, metadata]) => ({
      name,
      ...metadata,
      skills: Object.entries(catalog.skills)
        .filter(([, set]) => set === name)
        .map(([skill]) => skill),
    }));
  return {
    schema_version: 3,
    bundle_version: packageJson.version,
    workspace_schema_version: '3',
    supported_from: ['1.0.2', '1.0.4', '1.0.5', '1.2.1', '2.0.0'],
    skill_sets: skillSets,
    files: trackedSkillFiles(repoRoot).map((relative) => fileRecord(repoRoot, relative)),
  };
}

function serialized(manifest) {
  const json = JSON.stringify(manifest, null, 2).replace(
    /^(\s*)"([^"]+)": \[\n((?:\s+"[^"]+"(?:,)?\n)+)\s+\](,?)$/gm,
    (block, indent, key, body, comma) => {
      const items = body
        .trim()
        .split('\n')
        .map((line) => line.trim().replace(/,$/, ''));
      const compact = `${indent}"${key}": [${items.join(', ')}]${comma}`;
      return compact.length <= 100 ? compact : block;
    },
  );
  return `${json}\n`;
}

function main(argv) {
  const repoRoot = path.resolve(__dirname, '..');
  const target = path.join(repoRoot, 'npm', 'bundle', 'current.json');
  const expected = serialized(buildManifest(repoRoot));
  if (argv.includes('--check')) {
    const actual = fs.readFileSync(target, 'utf8');
    if (actual !== expected) {
      throw new Error(
        'npm/bundle/current.json is stale; run node scripts/build-bundle-manifest.js',
      );
    }
    return;
  }
  fs.mkdirSync(path.dirname(target), { recursive: true });
  fs.writeFileSync(target, expected);
}

if (require.main === module) {
  try {
    main(process.argv.slice(2));
  } catch (error) {
    process.stderr.write(`bundle manifest: ${error.message}\n`);
    process.exitCode = 1;
  }
}

module.exports = {
  buildManifest,
  fileRecord,
  parseCatalog,
  serialized,
  validateCatalog,
  validatePlanningArtifacts,
};
