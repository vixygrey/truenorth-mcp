'use strict';

const assert = require('node:assert');
const { execFileSync } = require('node:child_process');
const path = require('node:path');
const { test } = require('node:test');

const packageRoot = path.resolve(__dirname, '..');

test('the packed wrapper publishes its README', () => {
  const output = execFileSync('npm', ['pack', '--dry-run', '--json'], {
    cwd: packageRoot,
    encoding: 'utf8',
  });
  const [pack] = JSON.parse(output);

  assert.ok(pack.files.some((file) => file.path === 'README.md'));
  const paths = new Set(pack.files.map((file) => file.path));
  assert.ok(paths.has('skills/using-truenorth/SKILL.md'));
  assert.ok(paths.has('skills/senior-developer/SKILL.md'));
  assert.ok(paths.has('skills/guard-git/scripts/block-dangerous-git.sh'));
  assert.ok(paths.has('skills/develop-tdd/SKILL.md'));
  assert.ok(paths.has('bundle/current.json'));
  assert.ok(paths.has('bundle/history/1.0.2.json'));
  assert.ok(paths.has('bundle/history/1.0.5.json'));
  assert.ok(paths.has('bundle/history/2.0.0.json'));
});
