import { describe, expect, it } from 'vitest';

import { listText, SCENARIOS, selectScenarios } from './scenarios.ts';
import { isMediaNotice, messagesOf } from './scenarios/rb-099-29.ts';
import { AUTH_RULE } from './scenarios/rb-099-30.ts';

describe('the scenarios', () => {
  it('are the first jobs of RB-099-33, each id a job id once', () => {
    const ids = SCENARIOS.map((scenario) => scenario.id);
    expect(ids).toEqual(['RB-099-25', 'RB-099-28', 'RB-099-29', 'RB-099-30', 'RB-099-31']);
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
    expect(() => selectScenarios(['RB-099-99'])).toThrow(/unknown scenario RB-099-99 \(known: RB-099-25/);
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
