import { describe, expect, it } from 'vitest';

import { fileLabel, findingsOf, shotsOf } from './scenario.ts';

describe('the answers a scenario reads', () => {
  it('takes the images of a screenshot answer as a list or under shots or views', () => {
    const shot = { view: 1, label: '1920', width: 1920, height: 4000, path: 'C:\\a.png', imagesPending: false };
    expect(shotsOf([shot])).toEqual([shot]);
    expect(shotsOf({ views: [shot] })).toEqual([shot]);
    expect(shotsOf({ shots: [shot], folder: 'C:\\out' })).toEqual([shot]);
    expect(shotsOf({ views: [{ label: 'no size' }, shot] })).toEqual([shot]);
    expect(shotsOf('a text answer')).toEqual([]);
    expect(shotsOf(null)).toEqual([]);
  });

  it('takes the findings of a check answer as a list or under findings', () => {
    const finding = { rule: 'no-dup-id', severity: 'error', message: 'duplicate id' };
    expect(findingsOf({ findings: [finding, 3, null] })).toEqual([finding]);
    expect(findingsOf([finding])).toEqual([finding]);
    expect(findingsOf({ summary: {} })).toEqual([]);
  });

  it('makes a file name of a view label', () => {
    expect(fileLabel('1920')).toBe('1920');
    expect(fileLabel('Mobile (DPR 3)')).toBe('mobile-dpr-3');
    expect(fileLabel('../..')).toBe('view');
  });
});
