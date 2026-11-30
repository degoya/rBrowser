import { afterEach, describe, expect, it } from 'vitest';
import { CODED_PARAM_SUFFIX, codedOf } from './coded';
import { codedText, errorText, localParams } from './format';

afterEach(() => {
  delete (globalThis as { PanelTexts?: unknown }).PanelTexts;
});

const strings = {
  'plugins.error.path_not_granted': 'The plugin may not read {path}.',
  'plugins.error.busy': 'The plugin is busy.',
  'plugin.x.errors.unreadable': 'The design {path} could not be read ({reason}).',
  'plugin.x.panel.failed': 'Not applied: {error}',
};

describe('coded failures in the panel language (RB-110-19)', () => {
  it('reads a coded form from an object or its JSON', () => {
    expect(CODED_PARAM_SUFFIX).toBe('@code');
    expect(codedOf({ code: 'plugins.error.busy' })).toEqual({ code: 'plugins.error.busy', params: {} });
    expect(codedOf('{"code":"plugins.error.busy","params":{"a":"1"}}')).toEqual({ code: 'plugins.error.busy', params: { a: '1' } });
    expect(codedOf({ code: 'plugins.error.busy', params: {}, message: 'Busy.' })?.message).toBe('Busy.');
    expect(codedOf('not json')).toBeNull();
    expect(codedOf({ code: 'Not a key' })).toBeNull();
    expect(codedOf({ code: 'plugins.error.busy', params: [] })).toBeNull();
    expect(codedOf(null)).toBeNull();
  });

  it('says a coded failure in the texts it has, the English text without them', () => {
    expect(codedText(strings, { code: 'plugins.error.path_not_granted', params: { path: 'a.png' }, message: 'English' })).toBe('The plugin may not read a.png.');
    expect(codedText(strings, { code: 'plugin.x.errors.gone', message: 'The file is gone.' })).toBe('The file is gone.');
    expect(codedText(strings, { code: 'plugin.x.errors.gone' })).toBe('The plugin could not do that.');
  });

  it('sets a `<name>@code` parameter to its sentence, the plain value without its text', () => {
    const coded = JSON.stringify({ code: 'plugins.error.path_not_granted', params: { path: 'designs/a.png' } });
    expect(localParams(strings, { path: 'a', reason: 'plugins.error.path_not_granted', [`reason${CODED_PARAM_SUFFIX}`]: coded })).toEqual({
      path: 'a',
      reason: 'The plugin may not read designs/a.png.',
    });
    const unknown = JSON.stringify({ code: 'plugins.error.new_one', params: {} });
    expect(localParams(strings, { reason: 'English reason', 'reason@code': unknown })).toEqual({ reason: 'English reason' });
    expect(localParams(strings, { reason: 'kept', 'reason@code': 'broken' })).toEqual({ reason: 'kept' });
    expect(localParams(strings, { 'orphan@code': coded })).toEqual({});
  });

  it('puts the coded reason into the sentence of the failure', () => {
    const params = { path: 'a.png', reason: 'plugins.error.busy', 'reason@code': { code: 'plugins.error.busy', params: {} } };
    expect(errorText(strings, 'plugin.x.errors.unreadable', params)).toBe('The design a.png could not be read (The plugin is busy.).');
  });

  it('localizes the parameters before texts.js says the sentence', () => {
    (globalThis as { PanelTexts?: unknown }).PanelTexts = {
      errorText: (texts: Record<string, string>, code: string, params: Record<string, unknown>) =>
        (texts[code] ?? '').replace('{error}', String(params.error ?? '')),
    };
    expect(errorText(strings, 'plugin.x.panel.failed', { error: 'x', 'error@code': '{"code":"plugins.error.busy"}' })).toBe('Not applied: The plugin is busy.');
  });

  it('says a reason its sentence holds once, not again behind it', () => {
    (globalThis as { PanelTexts?: unknown }).PanelTexts = {
      format: (template: string, params: Record<string, unknown>) => template.replace('{reason}', String(params.reason)).replace('{path}', String(params.path)),
      errorText: () => 'texts.js would append the reason',
    };
    expect(errorText(strings, 'plugin.x.errors.unreadable', { path: 'a.png', reason: 'disk is full' })).toBe('The design a.png could not be read (disk is full).');
  });
});
