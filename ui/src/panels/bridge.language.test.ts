// RB-110-19: a panel's frame is a document of its own, so it learns the UI language from its
// settings (`ui.language`) - for its `<html lang>` - and gets them again when it changes.
import { describe, expect, it } from 'vitest';
import { LANGUAGE_KEY, PanelBridge, type PanelTarget } from './bridge';
import type { PanelMessage, PanelRequest } from './protocol';

function frame(): PanelTarget & { got: unknown[] } {
  const got: unknown[] = [];
  return { got, postMessage: (message: unknown) => got.push(message) };
}

const ask = async (_request: PanelRequest): Promise<PanelMessage> => ({ strings: {}, settings: { 'ui.theme': 'dark' } });

const languagesOf = (got: unknown[]): unknown[] =>
  got
    .filter((message) => (message as { type?: string }).type === 'settings')
    .map((message) => (message as { settings: Record<string, unknown> }).settings[LANGUAGE_KEY]);

describe('the UI language a panel gets', () => {
  it('is English until the shell names one, and a change sends every panel its settings again', async () => {
    const bridge = new PanelBridge(ask);
    const panel = frame();
    bridge.attach('seo', panel);
    await bridge.receive({ source: panel, origin: 'null', data: { type: 'settings' } });
    await bridge.setLanguage('de');
    await bridge.setLanguage('de');
    expect(languagesOf(panel.got)).toEqual(['en', 'de']);
  });
});
