import { describe, expect, it } from 'vitest';
import { IpcError } from '../ipc/transport';
import { errorText, localArgs, localParams, type Translator } from './errorText';

// A catalogue of two sentences; `t` fills `{name}` like the shell's format.
const TEXTS: Record<string, string> = {
  'errors.recorder.not_found': 'Keine Aufnahme "{name}".',
  'errors.ipc.window_closed': '[[ the window is closed, translated ]]',
  'plugins.error.busy': '[[ busy, translated ]]',
  'findings.title': 'Findings',
  'plugin.seo.panel.title': 'SEO',
};
const tr: Translator = {
  t: (key, params = {}) =>
    (TEXTS[key] ?? key).replace(/\{(\w+)\}/g, (_, name: string) => String(params[name] ?? `{${name}}`)),
  te: (key) => key in TEXTS,
};
const CODED = '{"code":"errors.recorder.not_found","params":{"name":"login"},"message":"no recording named login"}';

describe('a core error in the person\'s language (RB-110-19)', () => {
  it('says a coded failure with its key and parameters', () => {
    expect(errorText(new IpcError(404, CODED), tr)).toBe('Keine Aufnahme "login".');
  });

  it('falls back to the English text when the key is missing', () => {
    const unknown = '{"code":"errors.not.there","message":"something broke"}';
    expect(errorText(new IpcError(500, unknown), tr)).toBe('something broke');
  });

  it('keeps a plain failure, a plain error and any other value as they are', () => {
    expect(errorText(new IpcError(500, 'disk full'), tr)).toBe('disk full');
    expect(errorText(new Error('boom'), tr)).toBe('boom');
    expect(errorText(42, tr)).toBe('42');
  });

  it('reads a coded message in a string or a plain error, as a payload field carries it', () => {
    expect(errorText(CODED, tr)).toBe('Keine Aufnahme "login".');
    expect(errorText(new Error(CODED), tr)).toBe('Keine Aufnahme "login".');
    expect(errorText('the window is closed', tr)).toBe('the window is closed');
  });

  it('sets a notification argument with a coded form to its sentence and drops the form', () => {
    const args = {
      flow: 'login',
      error: 'the window is closed',
      'error@code': '{"code":"errors.ipc.window_closed"}',
    };
    expect(localArgs(args, tr)).toEqual({ flow: 'login', error: '[[ the window is closed, translated ]]' });
  });

  it('leaves the arguments without a coded form, or with an unknown key, as they are', () => {
    expect(localArgs({ error: 'disk full' }, tr)).toEqual({ error: 'disk full' });
    expect(localArgs({ error: 'x', 'error@code': '{"code":"errors.not.there"}' }, tr)).toEqual({ error: 'x' });
    expect(localArgs(undefined, tr)).toEqual({});
  });

  it('says a parameter that is itself a known code as its sentence, any other as it is', () => {
    expect(localParams({ target: '/en', detail: 'errors.ipc.window_closed' }, tr)).toEqual({
      target: '/en',
      detail: '[[ the window is closed, translated ]]',
    });
    expect(localParams({ detail: 'errors.not.there', host: 'example.com' }, tr)).toEqual({
      detail: 'errors.not.there',
      host: 'example.com',
    });
    expect(localParams({ error: 'x', 'error@code': '{"code":"errors.ipc.window_closed"}' }, tr)).toEqual({
      error: '[[ the window is closed, translated ]]',
    });
    expect(localParams(undefined, tr)).toEqual({});
  });

  it('says only a failure code so - a param that is any other key stays as it is', () => {
    expect(localParams({ a: 'plugins.error.busy', b: 'findings.title', c: 'plugin.seo.panel.title' }, tr)).toEqual({
      a: '[[ busy, translated ]]',
      b: 'findings.title',
      c: 'plugin.seo.panel.title',
    });
    expect(localParams({ x: 'plain', 'x@code': '{"code":"findings.title"}' }, tr)).toEqual({ x: 'plain' });
  });
});
