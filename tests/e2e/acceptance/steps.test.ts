import { describe, expect, it } from 'vitest';

import { ADDRESS_REFUSED, needsTrust, pageEndMeasurements, shotMeasurements } from './steps.ts';

describe('the shared steps', () => {
  it('tell the plugins\' address refusal from other answers', () => {
    expect(ADDRESS_REFUSED.test('http: the address is not public')).toBe(true);
    expect(ADDRESS_REFUSED.test('missing content-security-policy')).toBe(false);
  });

  it('report a missing trust as the owner\'s step, skipped rather than failed', () => {
    const result = needsTrust(['headers-open.json'], 'refused');
    expect(result.status).toBe('skipped');
    expect(result.notes[0]).toMatch(/^needs workspace trust \(owner step\)/);
    expect(result.notes[0]).toContain('(refused)');
    expect(result.files).toEqual(['headers-open.json']);
  });

  it('hold every shot to an image and imagesPending false', () => {
    const measurements = shotMeasurements([
      { label: '1920', width: 1920, height: 5000, imagesPending: false },
      { label: 'mobile', width: 0, height: 0, error: 'capture failed', imagesPending: true },
    ]);
    expect(measurements.map((entry) => [entry.name, entry.ok])).toEqual([
      ['shots', true],
      ['1920: image', true],
      ['1920: imagesPending', true],
      ['mobile: image', false],
      ['mobile: imagesPending', false],
    ]);
  });

  it('hold every full page to the page\'s end: its CSS height within 2 % of pageHeight', () => {
    // RB-099-41: a 1920 view at a ratio of 1.5 (2880 px wide), a mobile view at 3, a tablet cut
    // short, one cut at the image's limits, one without the page's height, one failed.
    const widths = new Map([
      [1, 1920],
      [2, 393],
      [3, 768],
      [4, 1280],
      [5, 1280],
    ]);
    const measurements = pageEndMeasurements(
      [
        { view: 1, label: '1920', width: 2880, height: 7500, pageHeight: 5000 },
        { view: 2, label: 'mobile', width: 1179, height: 15_300, pageHeight: 5150 },
        { view: 3, label: 'tablet', width: 768, height: 3000, pageHeight: 5000 },
        { view: 4, label: 'long', width: 1280, height: 65_535, pageHeight: 90_000, truncated: true },
        { view: 5, label: 'none', width: 1280, height: 5000 },
        { view: 6, label: 'failed', width: 0, height: 0, error: 'capture failed' },
      ],
      widths,
    );
    expect(measurements.map((entry) => [entry.name, entry.value, entry.ok])).toEqual([
      ['1920: reaches the page end', '5000 of 5000 CSS px', true],
      ['mobile: reaches the page end', '5100 of 5150 CSS px', true],
      ['tablet: reaches the page end', '3000 of 5000 CSS px', false],
      ['long: reaches the page end', 'cut at 65535 of 90000 CSS px', false],
      ['none: reaches the page end', 'no pageHeight', false],
      ['failed: reaches the page end', 'capture failed', false],
    ]);
  });
});
