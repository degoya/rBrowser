// The shared behaviour of the bars over the toolbar strip (RB-100-48): the core's messages while
// the bar is mounted, the focus taken on opening and handed back on closing.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { effectScope, nextTick } from 'vue';
import type { CoreToShell } from '../ipc/protocol';
import { useCommandBar } from './useCommandBar';

afterEach(() => {
  document.body.replaceChildren();
});

function button(text: string): HTMLButtonElement {
  const element = document.createElement('button');
  element.textContent = text;
  document.body.append(element);
  return element;
}

function fakeEvents() {
  let listener: ((message: CoreToShell) => void) | null = null;
  const stop = vi.fn(() => {
    listener = null;
  });
  const subscribe = (next: (message: CoreToShell) => void) => {
    listener = next;
    return stop;
  };
  return { subscribe, stop, push: (message: CoreToShell) => listener?.(message) };
}

describe('useCommandBar', () => {
  it('hears the core while its scope lives and stops with it', () => {
    const events = fakeEvents();
    const heard: CoreToShell[] = [];
    const scope = effectScope();
    scope.run(() => useCommandBar(events.subscribe, (message) => heard.push(message)));
    events.push({ type: 'uiCommand', id: 'layout.save_preset' });
    expect(heard).toEqual([{ type: 'uiCommand', id: 'layout.save_preset' }]);
    scope.stop();
    expect(events.stop).toHaveBeenCalledTimes(1);
  });

  it('notes the opener, focuses the bar after the render and hands the focus back on release', async () => {
    const opener = button('opener');
    const inside = button('inside');
    opener.focus();
    const scope = effectScope();
    const bar = scope.run(() => useCommandBar(fakeEvents().subscribe, () => undefined));
    bar?.capture(() => inside.focus());
    expect(document.activeElement).toBe(opener);
    await nextTick();
    expect(document.activeElement).toBe(inside);
    bar?.release();
    expect(document.activeElement).toBe(opener);
    scope.stop();
  });

  it('keeps the first opener when it opens again while open', async () => {
    const opener = button('opener');
    const inside = button('inside');
    opener.focus();
    const scope = effectScope();
    const bar = scope.run(() => useCommandBar(fakeEvents().subscribe, () => undefined));
    bar?.capture(() => inside.focus());
    await nextTick();
    bar?.capture(() => inside.focus());
    await nextTick();
    bar?.release();
    expect(document.activeElement).toBe(opener);
    scope.stop();
  });

  it('leaves the focus where it went when the bar closes because the focus left it', async () => {
    const opener = button('opener');
    const elsewhere = button('elsewhere');
    opener.focus();
    const scope = effectScope();
    const bar = scope.run(() => useCommandBar(fakeEvents().subscribe, () => undefined));
    bar?.capture(() => undefined);
    elsewhere.focus();
    bar?.forget();
    bar?.release();
    expect(document.activeElement).toBe(elsewhere);
    scope.stop();
  });
});
