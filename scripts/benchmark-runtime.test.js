'use strict';

const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const test = require('node:test');

const {
  measureWatcher,
  parseArgs,
  parseLinuxRss,
  parseMacRss,
  renderMarkdown,
} = require('./benchmark-runtime.js');
const {
  characterCount,
  estimateTokens,
  roundMetrics,
  summarize,
  utf8Bytes,
} = require('./lib/benchmark-stats.js');

test('summarize reports spread and nearest-rank p95', () => {
  assert.deepEqual(summarize([5, 1, 2, 3, 4]), {
    min: 1,
    median: 3,
    mean: 3,
    stddev: Math.sqrt(2),
    p95: 5,
    max: 5,
  });
});

test('summarize rejects an empty sample set', () => {
  assert.throws(() => summarize([]), /at least one benchmark sample/);
});

test('payload accounting separates UTF-8 bytes from Unicode characters', () => {
  assert.equal(utf8Bytes('é🙂'), 6);
  assert.equal(characterCount('é🙂'), 2);
  assert.equal(estimateTokens('12345'), 2);
});

test('RSS parsers accept platform output and reject missing values', () => {
  assert.equal(parseLinuxRss('Name:\tfixture\nVmRSS:\t  12345 kB\n'), 12345);
  assert.equal(parseMacRss('  6789\n'), 6789);
  assert.throws(() => parseLinuxRss('Name:\tfixture\n'), /VmRSS is missing/);
  assert.throws(() => parseMacRss(''), /could not parse RSS/);
});

test('roundMetrics gives reports stable millisecond precision', () => {
  assert.deepEqual(roundMetrics({ value: 1.23456, raw: [2.34567] }), {
    value: 1.235,
    raw: [2.346],
  });
});

test('parseArgs accepts reduced smoke sample counts and rejects zero samples', () => {
  assert.deepEqual(
    parseArgs([
      '--startup-samples',
      '2',
      '--request-warmups',
      '0',
      '--request-samples',
      '3',
      '--watcher-samples',
      '2',
      '--skill',
      'verify-work',
    ]),
    {
      startupSamples: 2,
      requestWarmups: 0,
      requestSamples: 3,
      watcherSamples: 2,
      skill: 'verify-work',
    },
  );
  assert.throws(() => parseArgs(['--request-samples', '0']), /positive integer/);
});

test('watcher measurement preserves the JSON cockpit document', async (t) => {
  const workspace = fs.mkdtempSync(path.join(os.tmpdir(), 'truenorth-benchmark-'));
  t.after(() => fs.rmSync(workspace, { recursive: true, force: true }));
  const tasks = path.join(workspace, '.agent', 'tasks');
  fs.mkdirSync(tasks, { recursive: true });
  const statePath = path.join(tasks, 'state.json');
  fs.writeFileSync(statePath, '{"phase":"discover","custom":{"preserved":true}}\n');

  const samples = await measureWatcher(
    {
      waitForNotification(predicate) {
        assert.equal(
          predicate({
            method: 'notifications/resources/updated',
            params: { uri: 'truenorth://state' },
          }),
          true,
        );
        return Promise.resolve();
      },
    },
    workspace,
    1,
  );

  assert.equal(samples.length, 1);
  assert.deepEqual(JSON.parse(fs.readFileSync(statePath, 'utf8')), {
    phase: 'discover',
    custom: { preserved: true },
    benchmark_tick: 0,
  });
});

test('renderMarkdown publishes environment, spread, payload, and non-gating policy', () => {
  const metrics = { min: 1, median: 2, mean: 2, stddev: 1, p95: 3, max: 3 };
  const report = {
    source: { commit: 'abc123', runtime_version: 'truenorth-mcp 1.0.1' },
    environment: {
      os: 'linux',
      architecture: 'x64',
      os_version: 'test',
      cpu: 'Fixture CPU',
      logical_cpus: 4,
      memory_bytes: 1024,
      node_version: 'v22.0.0',
      rust_version: 'rustc test',
    },
    configuration: { skill: 'using-truenorth' },
    catalog: { skill_count: 2, skill_files: 2, input_bytes: 100 },
    payload: { content_bytes: 50, response_bytes: 60, estimated_tokens: 13 },
    summary: {
      startup_initialize_ms: metrics,
      idle_rss_kib: metrics,
      tools_list_ms: metrics,
      index_skills_ms: metrics,
      get_skill_ms: metrics,
      build_skill_graph_ms: metrics,
      verify_gate_round_trip_ms: metrics,
      watcher_response_ms: metrics,
      verify_gate_estimated_runtime_overhead_ms: 1,
    },
  };

  const markdown = renderMarkdown(report);
  assert.match(markdown, /Informational, non-gating/);
  assert.match(markdown, /Fixture CPU/);
  assert.match(markdown, /\| Operation \| Median \| Mean \| p95/);
  assert.match(markdown, /Estimated verify-gate runtime overhead/);
  assert.match(markdown, /\| 50 \| 60 \| 13 \|/);
  assert.doesNotMatch(markdown, /Tier|lean|Ratio to full/);
  assert.match(markdown, /defines no regression threshold/);
});
