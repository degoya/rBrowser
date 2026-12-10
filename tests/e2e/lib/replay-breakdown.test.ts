import { describe, expect, it } from 'vitest';

import { firefoxBreakdown } from './replay-breakdown.ts';

describe('firefoxBreakdown', () => {
  it('says nothing without a Firefox replay', () => {
    expect(firefoxBreakdown([{ name: 'sync.replay.firefox', count: 3, p95Ms: 40 }])).toEqual([]);
  });

  it('names each kind and step and the slowest kind', () => {
    const lines = firefoxBreakdown([
      { name: 'firefox.replay.click', count: 20, p50Ms: 30, p95Ms: 60, maxMs: 70 },
      { name: 'firefox.replay.wheel', count: 60, p50Ms: 90, p95Ms: 140.25, maxMs: 200 },
      { name: 'firefox.replay.step.prologue', count: 80, p50Ms: 10, p95Ms: 20, maxMs: 25 },
      { name: 'firefox.replay.step.actions', count: 100, p50Ms: 70, p95Ms: 120, maxMs: 180 },
      { name: 'sync.replay.firefox', count: 80, p95Ms: 150 },
    ]);
    expect(lines[0]).toBe('Firefox replay by kind (count, p50/p95/max ms): click 20x 30.0/60.0/70.0; wheel 60x 90.0/140.3/200.0');
    expect(lines[1]).toBe('Firefox replay by step (count, p50/p95/max ms): prologue 80x 10.0/20.0/25.0; actions 100x 70.0/120.0/180.0');
    expect(lines[2]).toBe('slowest Firefox event at p95: wheel (140.3 ms)');
    expect(lines[3]).toContain('no queue to speak of');
  });

  it('tells a grown queue from one slow event', () => {
    const lines = firefoxBreakdown([
      { name: 'firefox.replay.wheel', count: 60, p50Ms: 120, p95Ms: 140, maxMs: 160 },
      { name: 'sync.replay.firefox', count: 60, p95Ms: 2499.6 },
    ]);
    expect(lines.at(-1)).toBe(
      "sync.replay.firefox p95 2499.6 ms from the routing against 140.0 ms in the view: the view's queue grew (the events came faster than they replayed)",
    );
  });

  it('skips counters without a name', () => {
    expect(firefoxBreakdown([{ count: 1 }, { name: 'firefox.replay.key', count: 2, p95Ms: 5 }])).toHaveLength(2);
  });
});
