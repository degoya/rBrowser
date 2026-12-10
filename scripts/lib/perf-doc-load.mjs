#!/usr/bin/env node
// The document loads of RB-090-37 (the plugins' page scripts only when needed): over rBrowser's
// CDP proxy it loads a fixture page in the measured view a number of times (navigation sync takes
// the others along) and reads, per view, each document's load time from its navigation timing -
// DOMContentLoaded and load, from the navigation's start - and after the last load its JS heap
// (`Performance.getMetrics` JSHeapUsedSize: the page's isolate, the plugins' isolated worlds
// included). Run it with every first-party plugin installed and nothing of theirs switched on,
// once on the build before the change and once after; the difference is the page scripts'.
//
//   node scripts/lib/perf-doc-load.mjs --loads 20 --view 0 --page /grid.html --out loads.json
//
// The endpoint comes from the environment as for scripts/lib/perf-measure.mjs, whose CDP
// helpers this uses. No message here carries the token.

import { writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { browserSocket, connect, endpoint, evaluate, gridIndexes, viewPosition } from './perf-measure.mjs';

// How long the views may take to load the page once.
const LOAD_TIMEOUT_MS = 20000;
const POLL_MS = 100;

function args(argv) {
  const options = { loads: 20, view: 0, page: '/grid.html', out: '' };
  for (let i = 0; i < argv.length; i += 1) {
    const name = argv[i];
    const value = argv[i + 1];
    if (name === '--loads') options.loads = Number(value);
    else if (name === '--view') options.view = Number(value);
    else if (name === '--page') options.page = value ?? '';
    else if (name === '--out') options.out = value ?? '';
    else throw new Error(`unknown argument ${name}`);
    i += 1;
  }
  if (!Number.isInteger(options.loads) || options.loads < 1 || options.loads > 500) {
    throw new Error('--loads is 1 to 500');
  }
  if (!Number.isInteger(options.view) || options.view < 0) {
    throw new Error('--view is a view index from 0');
  }
  if (!options.page.startsWith('/')) throw new Error('--page is a path on the fixture server');
  return options;
}

/** The nearest-rank percentile `p` (0 to 100) of the sorted numbers; 0 for none. */
function percentile(sorted, p) {
  if (sorted.length === 0) return 0;
  const rank = Math.ceil((p / 100) * sorted.length);
  return sorted[Math.min(Math.max(rank, 1), sorted.length) - 1];
}

/**
 * The load times `samples` of one view (`{ dcl, load }` in ms; a load that never finished is
 * null): p50 and p95 of each, and how many loads were missed.
 */
export function loadStats(samples) {
  const round = (value) => Math.round(value * 10) / 10;
  const done = samples.filter((sample) => sample && Number.isFinite(sample.dcl) && Number.isFinite(sample.load));
  const dcl = done.map((sample) => sample.dcl).sort((a, b) => a - b);
  const load = done.map((sample) => sample.load).sort((a, b) => a - b);
  return {
    loads: done.length,
    missed: samples.length - done.length,
    dclP50Ms: round(percentile(dcl, 50)),
    dclP95Ms: round(percentile(dcl, 95)),
    loadP50Ms: round(percentile(load, 50)),
    loadP95Ms: round(percentile(load, 95)),
  };
}

const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/** The document's timing once `search` is loaded completely; null before. */
const TIMING = (search) => `(() => {
  if (location.search !== ${JSON.stringify(search)} || document.readyState !== 'complete') return null;
  const entry = performance.getEntriesByType('navigation')[0];
  if (!entry || entry.loadEventEnd <= 0) return null;
  return { dcl: entry.domContentLoadedEventEnd, load: entry.loadEventEnd };
})()`;

async function heapBytes(cdp, session) {
  const answer = await cdp.call('Performance.getMetrics', {}, session);
  const metric = (answer.metrics ?? []).find((entry) => entry.name === 'JSHeapUsedSize');
  return typeof metric?.value === 'number' ? metric.value : 0;
}

async function measure(options) {
  const proxy = endpoint(process.env);
  const cdp = await connect(await browserSocket(proxy), proxy.headers);
  try {
    const { targetInfos } = await cdp.call('Target.getTargets');
    const pages = (targetInfos ?? []).filter((info) => info.type === 'page');
    if (options.view >= pages.length) {
      throw new Error(`--view ${options.view}: the proxy shows ${pages.length} view(s)`);
    }
    const sessions = [];
    for (const page of pages) {
      const { sessionId } = await cdp.call('Target.attachToTarget', { targetId: page.targetId, flatten: true });
      await cdp.call('Performance.enable', {}, sessionId);
      sessions.push(sessionId);
    }
    const indexes = await gridIndexes(cdp, sessions);
    const leader = sessions[viewPosition(indexes, options.view)];
    const origin = await evaluate(cdp, leader, 'location.origin');
    const samples = sessions.map(() => []);
    for (let n = 1; n <= options.loads; n += 1) {
      const search = `?rb-load=${n}`;
      await cdp.call('Page.navigate', { url: `${origin}${options.page}${search}` }, leader);
      const started = Date.now();
      let timings = sessions.map(() => null);
      while (Date.now() - started < LOAD_TIMEOUT_MS && !timings.every(Boolean)) {
        await sleep(POLL_MS);
        timings = await Promise.all(
          sessions.map((session, i) => timings[i] ?? evaluate(cdp, session, TIMING(search)).catch(() => null)),
        );
      }
      timings.forEach((timing, i) => samples[i].push(timing));
    }
    const heaps = await Promise.all(sessions.map((session) => heapBytes(cdp, session).catch(() => 0)));
    return {
      loads: options.loads,
      page: options.page,
      views: sessions.map((_, i) => ({
        index: indexes[i],
        ...loadStats(samples[i]),
        jsHeapUsedBytes: heaps[i],
      })),
    };
  } finally {
    cdp.close();
  }
}

// Run as a program: compared as URLs, so a Windows path or one with a space matches too.
if (process.argv[1] !== undefined && import.meta.url === pathToFileURL(process.argv[1]).href) {
  try {
    const options = args(process.argv.slice(2));
    const run = await measure(options);
    const json = `${JSON.stringify(run, null, 2)}\n`;
    if (options.out) writeFileSync(options.out, json);
    else process.stdout.write(json);
  } catch (error) {
    process.stderr.write(`perf-doc-load: ${error instanceof Error ? error.message : String(error)}\n`);
    process.exit(1);
  }
}
