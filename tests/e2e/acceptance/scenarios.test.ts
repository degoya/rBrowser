import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { describe, expect, it } from 'vitest';

import { listText, SCENARIOS, selectScenarios } from './scenarios.ts';
import { isMediaNotice, messagesOf } from './scenarios/rb-099-29.ts';
import { AUTH_RULE } from './scenarios/rb-099-30.ts';
import { runMeasurements } from './scenarios/rb-100-10.ts';
import { byName, NAMES, savedOf, SCRIPTS_DIR } from './scenarios/rb-100-69.ts';

describe('the scenarios', () => {
  it('are the first jobs of RB-099-33, each id a job id once', () => {
    const ids = SCENARIOS.map((scenario) => scenario.id);
    expect(ids).toEqual(['RB-090-06', 'RB-099-25', 'RB-099-28', 'RB-099-29', 'RB-099-30', 'RB-099-31', 'RB-100-09', 'RB-100-10', 'RB-100-69']);
    for (const id of ids) expect(id).toMatch(/^RB-\d{3}-\d{2}$/);
  });

  it('each covers a criterion and names what stays the owner\'s', () => {
    for (const scenario of SCENARIOS) {
      expect(scenario.covers.length, scenario.id).toBeGreaterThan(0);
      expect(scenario.ownerBoxes.length, scenario.id).toBeGreaterThan(0);
    }
  });

  it('are picked by id in the order asked, in any case', () => {
    expect(selectScenarios(['rb-099-30', 'RB-099-28']).map((scenario) => scenario.id)).toEqual(['RB-099-30', 'RB-099-28']);
    expect(() => selectScenarios(['RB-099-99'])).toThrow(/unknown scenario RB-099-99 \(known: RB-090-06, RB-099-25/);
  });

  it('are listed with what they cover and what the owner judges', () => {
    const text = listText();
    expect(text).toContain('RB-099-28  Full page with lazy images');
    expect(text).toContain('    owner:  ');
  });
});

describe('the MP4 notice of RB-099-29', () => {
  it('is told apart from the other status messages', () => {
    const messages = messagesOf([
      { id: 1, level: 'info', messageKey: 'media.notice.unsupported', text: 'clip.mp4: H.264 does not play here' },
      { id: 2, level: 'info', messageKey: 'mcp.notice.started', text: 'MCP server on port 1' },
      { id: 3, level: 'info', text: 'barrier.mp4 is MP4 (H.264); WebM plays' },
    ]);
    expect(messages.filter(isMediaNotice).map((message) => message.id)).toEqual([1, 3]);
    expect(messagesOf({ messages: [{ id: 4 }] })).toEqual([{ id: 4 }]);
    expect(messagesOf('none')).toEqual([]);
  });
});

describe('the sign-in of RB-099-30', () => {
  it('is a reported sign-in, never the 401 the bug reads as the page', () => {
    for (const text of ['Sign-in required', 'auth-required', 'authentication required', 'login is required']) {
      expect(AUTH_RULE.test(text), text).toBe(true);
    }
    for (const text of ['"status": 401', 'www-authenticate: Basic realm="x"', 'missing content-security-policy']) {
      expect(AUTH_RULE.test(text), text).toBe(false);
    }
  });
});

describe('the Lighthouse check runs of RB-100-10', () => {
  const answer = { isError: false, text: '', value: {} };
  const scored = (runId: string) => ({ runId, breakpoints: [{ breakpoint: 'xl', scores: { performance: 0.9 } }] });

  it('pass with one scored run per view, named after it', () => {
    const check = { answer, views: [1, 2], added: [scored('20261201-150000-v1'), scored('20261201-150000-v2')], files: [] };
    expect(runMeasurements(check).every((measurement) => measurement.ok)).toBe(true);
  });

  it('fail for a view without its run or with a command run in its place', () => {
    const check = { answer, views: [1, 2], added: [scored('20261201-150000-v1'), scored('20261201-150000')], files: [] };
    const failing = runMeasurements(check).filter((measurement) => !measurement.ok).map((measurement) => measurement.name);
    expect(failing).toEqual(['view 2: run with scores']);
  });
});

describe('RB-090-06 shortcut probe', () => {
  it('names the views whose breakpoint changed', async () => {
    const { breakpointsOf, changed } = await import('./scenarios/rb-090-06.ts');
    const before = breakpointsOf([{ id: 1, breakpoint: 'xl' }, { id: 2, breakpoint: 'tablet' }]);
    expect(changed(before, breakpointsOf([{ id: 1, breakpoint: 'xl' }, { id: 2, breakpoint: 'tablet' }]))).toEqual([]);
    expect(changed(before, breakpointsOf([{ id: 1, breakpoint: 'mobile' }, { id: 2, breakpoint: 'tablet' }]))).toEqual(['1']);
  });
});

describe('the saved scripts of RB-100-69', () => {
  it('reads the saved part of a script_tools answer', () => {
    const answer = {
      tools: [],
      saved: {
        enabled: true,
        trusted: true,
        scripts: [
          { name: 'overflow_check', path: '.rbrowser/scripts/overflow_check.js', state: 'offered' },
          { name: 'navigate', path: '.rbrowser/scripts/navigate.js', state: 'conflict', tool: 'navigate' },
          { name: 'broken', path: '.rbrowser/scripts/broken.js', state: 'invalid', reason: 'expected value' },
          { name: 'other', path: '.rbrowser/scripts/other.js', state: 'offered' },
        ],
      },
    };
    const saved = savedOf(answer);
    expect(saved?.enabled).toBe(true);
    const entries = byName(saved!);
    expect([...entries.keys()]).toEqual(['overflow_check', 'navigate', 'broken']);
    expect(entries.get('navigate')?.tool).toBe('navigate');
    expect(savedOf({ tools: [] })).toBeUndefined();
    expect(savedOf(null)).toBeUndefined();
  });

  it('has in the agent project a valid head, one named like a core tool and a broken one', () => {
    const dir = join(fileURLToPath(new URL('../../fixtures/agent-project/', import.meta.url)), SCRIPTS_DIR);
    expect([...NAMES].sort()).toEqual(readdirSync(dir).map((file) => file.replace(/\.js$/, '')).sort());
    const head = (name: string) => {
      const text = readFileSync(join(dir, `${name}.js`), 'utf8');
      return JSON.parse(text.slice(2, text.indexOf('*/')));
    };
    expect(head('overflow_check').params).toEqual({ type: 'object', properties: {} });
    expect(head('navigate').description).toMatch(/navigate/);
    expect(() => head('broken')).toThrow();
  });
});
