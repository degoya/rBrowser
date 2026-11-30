import { describe, expect, it } from 'vitest';

import { parseAcceptanceArgs } from './args.ts';
import { DEFAULT_OUT } from './evidence.ts';

const RUN = ['--app', '/mnt/c/Users/a/AppData/Local/rbrowser-dev', '--project', 'tests/fixtures/agent-project'];

describe('the acceptance runner\'s command line', () => {
  it('takes the scenarios, the app, the project and the evidence folder', () => {
    const options = parseAcceptanceArgs(['--scenario', 'rb-099-28, RB-099-30,RB-099-28', ...RUN, '--out=/tmp/x']);
    expect(options).toEqual({
      list: false,
      scenarios: ['RB-099-28', 'RB-099-30'],
      app: '/mnt/c/Users/a/AppData/Local/rbrowser-dev',
      project: 'tests/fixtures/agent-project',
      out: '/tmp/x',
    });
  });

  it('keeps the evidence in the session folder by default', () => {
    expect(parseAcceptanceArgs(['--scenario', 'RB-099-28', ...RUN]).out).toBe(DEFAULT_OUT);
    expect(DEFAULT_OUT).toBe('/var/tmp/rbrowser-session/acceptance');
  });

  it('lists without anything else', () => {
    expect(parseAcceptanceArgs(['--list']).list).toBe(true);
  });

  it('names what is missing or unknown', () => {
    expect(() => parseAcceptanceArgs(RUN)).toThrow(/--scenario names the jobs/);
    expect(() => parseAcceptanceArgs(['--scenario', 'RB-099-28', '--project', 'p'])).toThrow(/--app/);
    expect(() => parseAcceptanceArgs(['--scenario', 'RB-099-28', '--app', 'a'])).toThrow(/--project/);
    expect(() => parseAcceptanceArgs(['--scenario'])).toThrow(/--scenario needs a value/);
    expect(() => parseAcceptanceArgs(['--fast'])).toThrow(/unknown argument --fast/);
  });
});
