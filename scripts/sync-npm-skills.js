'use strict';
const { execFileSync } = require('node:child_process');
const fs = require('node:fs');
const path = require('node:path');
// The wrapper package ships a copy of skills/. The copy is generated, never tracked, so
// skills/ stays the only source of truth. catalog.json feeds the bundle manifest and is
// not shipped.
const EXCLUDED = new Set(['skills/catalog.json', 'skills/catalog.yml']);
function trackedSkillFiles(repoRoot) {
  const output = execFileSync('git', ['ls-files', '-z', 'skills'], {
    cwd: repoRoot,
    encoding: 'buffer',
  });
  return output
    .toString('utf8')
    .split('\0')
    .filter((entry) => entry && !EXCLUDED.has(entry))
    .sort();
}
function syncNpmSkills(repoRoot) {
  const target = path.join(repoRoot, 'npm', 'skills');
  fs.rmSync(target, { recursive: true, force: true });
  const files = trackedSkillFiles(repoRoot);
  for (const relative of files) {
    const destination = path.join(repoRoot, 'npm', relative);
    fs.mkdirSync(path.dirname(destination), { recursive: true });
    fs.copyFileSync(path.join(repoRoot, relative), destination);
    fs.chmodSync(destination, fs.statSync(path.join(repoRoot, relative)).mode & 0o777);
  }
  return files;
}
if (require.main === module) {
  syncNpmSkills(path.resolve(__dirname, '..'));
}
module.exports = { syncNpmSkills, trackedSkillFiles };
