// The panels window the accessibility test plays (RB-100-60): `settle` waits on the answers the
// panel asked for, one after the other, and on its first drawing - not on the wall clock, so a
// long chain of calls under load is waited for as a short one is.

import { afterEach, describe, expect, it, vi } from 'vitest';
import { playPanelsWindow } from './panelA11y';

const removers: Array<() => void> = [];

afterEach(() => {
  for (const remove of removers.splice(0)) remove();
  vi.restoreAllMocks();
  document.body.replaceChildren();
});

/** A panel stand-in: calls `count` times, each call once the previous answer came (after a
 *  promise turn, as a panel's `then` would); `onAnswer` sees each answer first. */
function chain(count: number, onAnswer: (value: unknown) => void = () => undefined): unknown[] {
  const answers: unknown[] = [];
  let id = 0;
  const ask = (): void => {
    id += 1;
    window.postMessage({ type: 'call', id, tool: 'step' }, '*');
  };
  const listener = (event: MessageEvent): void => {
    const data = event.data as { type?: string; value?: unknown };
    if (data.type !== 'result') return;
    answers.push(data.value);
    onAnswer(data.value);
    if (answers.length < count) void Promise.resolve().then(ask);
  };
  window.addEventListener('message', listener);
  removers.push(() => window.removeEventListener('message', listener));
  ask();
  return answers;
}

describe('the played panels window', () => {
  it('waits for every answer of a chain of calls', async () => {
    document.body.innerHTML = '<div id="app"><p>drawn</p></div>';
    const played = playPanelsWindow({ answer: (call) => ({ step: call.id }) }, { type: 'settings' });
    const answers = chain(6);
    await played.settle();
    expect(answers).toEqual([1, 2, 3, 4, 5, 6].map((step) => ({ step })));
  });

  it('waits until the panel drew, which an answer set off', async () => {
    document.body.innerHTML = '<div id="app"></div>';
    const played = playPanelsWindow({}, { type: 'settings' });
    chain(2, () => {
      if (document.getElementById('app')?.childElementCount === 0) document.getElementById('app')?.append(document.createElement('p'));
    });
    await played.settle();
    expect(document.getElementById('app')?.childElementCount).toBe(1);
  });

  it('answers the settings the panel asks for, a timer turn later', async () => {
    document.body.innerHTML = '<div id="app"><p>drawn</p></div>';
    const settings = { type: 'settings', strings: {}, settings: { 'ui.theme': 'dark' } };
    const received: unknown[] = [];
    const listener = (event: MessageEvent): void => {
      received.push(event.data);
    };
    window.addEventListener('message', listener);
    removers.push(() => window.removeEventListener('message', listener));
    const played = playPanelsWindow({}, settings);
    window.postMessage({ type: 'settings' }, '*');
    expect(received).toEqual([]);
    await played.settle();
    expect(received).toEqual([settings]);
  });
});
