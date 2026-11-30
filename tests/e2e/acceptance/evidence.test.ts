import { existsSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

import { describe, expect, it } from 'vitest';

import { copyInto, logExcerpt, prepareJobDir, renderReport, writeJson } from './evidence.ts';
import type { AcceptanceResult } from './evidence.ts';

const TOKEN = 'ab'.repeat(32);

describe('the evidence folder', () => {
  it('is the job folder under out, emptied first', () => {
    const out = mkdtempSync(join(tmpdir(), 'acceptance-'));
    const first = prepareJobDir(out, 'RB-099-28');
    writeFileSync(join(first, 'old.png'), 'x');
    const again = prepareJobDir(out, 'RB-099-28');
    expect(again).toBe(join(out, 'RB-099-28'));
    expect(existsSync(join(again, 'old.png'))).toBe(false);
  });

  it('refuses a name that is no job id, so nothing outside is emptied', () => {
    const out = mkdtempSync(join(tmpdir(), 'acceptance-'));
    for (const job of ['..', 'RB-099-28/../..', '', 'rb-099-28', '/tmp']) {
      expect(() => prepareJobDir(out, job), job).toThrow(/no job id/);
    }
  });

  it('writes JSON and copies files without a token', () => {
    const dir = mkdtempSync(join(tmpdir(), 'acceptance-'));
    expect(writeJson(dir, 'answer.json', { token: TOKEN, ok: true })).toBe('answer.json');
    const text = readFileSync(join(dir, 'answer.json'), 'utf8');
    expect(text).toContain('"ok": true');
    expect(text).not.toContain(TOKEN);
    const source = join(mkdtempSync(join(tmpdir(), 'shot-')), 'a.png');
    writeFileSync(source, 'png');
    expect(copyInto(dir, source, 'view-1920.png')).toBe('view-1920.png');
    expect(readFileSync(join(dir, 'view-1920.png'), 'utf8')).toBe('png');
  });
});

describe('the log excerpt', () => {
  it('keeps the last lines, redacted', () => {
    const log = Array.from({ length: 300 }, (_, index) => `line ${index}`).join('\n');
    const excerpt = logExcerpt(`${log}\nAuthorization: Bearer ${TOKEN}\n`, 3);
    expect(excerpt).toBe(`line 298\nline 299\nAuthorization: Bearer ***\n`);
  });
});

describe('report.md', () => {
  it('lists the measurements, the notes, the owner boxes and the files', () => {
    const result: AcceptanceResult = {
      job: 'RB-099-28',
      title: 'Full page with lazy images',
      started: '2026-11-27T10:00:00.000Z',
      durationMs: 12_400,
      covers: ['20 lazy images in the full-page shot'],
      ownerBoxes: ['the PNG shows every image'],
      files: ['1920.png'],
      outcome: {
        status: 'passed',
        measurements: [{ name: '1920: imagesPending', value: false, threshold: '= false', ok: true }],
        notes: ['look at 1920.png'],
      },
    };
    const text = renderReport(result);
    expect(text).toContain('# RB-099-28 - Full page with lazy images');
    expect(text).toContain('**passed**');
    expect(text).toContain('| 1920: imagesPending | false | = false | yes |');
    expect(text).toContain('- look at 1920.png');
    expect(text).toContain('- [ ] the PNG shows every image');
    expect(text).toContain('- `1920.png`');
  });
});
