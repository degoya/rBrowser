// RB-090-08: what a modal layer hides from assistive technology is out of the keyboard's reach as
// well - inert while it is hidden, as it was once the layer closes.
import { afterEach, describe, expect, it } from 'vitest';
import { inertBehindModals } from './inertBehindModal';

let stop: () => void = () => undefined;
afterEach(() => {
  stop();
  document.body.replaceChildren();
  document.body.style.pointerEvents = '';
});

/** What Reka's layers do through `aria-hidden`'s `hideOthers`: every element beside the layer
 * hidden and marked; a modal one also sets the body's `pointer-events: none`, a combobox does not.
 * The returned function undoes it. */
function hideOthers(layer: HTMLElement, modal = true): () => void {
  if (modal) document.body.style.pointerEvents = 'none';
  const hidden = [...document.body.children].filter((el) => el !== layer && !el.hasAttribute('aria-hidden'));
  for (const el of hidden) {
    el.setAttribute('aria-hidden', 'true');
    el.setAttribute('data-aria-hidden', 'true');
  }
  return () => {
    for (const el of hidden) {
      el.removeAttribute('aria-hidden');
      el.removeAttribute('data-aria-hidden');
    }
    if (modal) document.body.style.pointerEvents = '';
  };
}

/** Lets the observer's records arrive. */
const records = (): Promise<void> => new Promise((resolve) => setTimeout(resolve, 0));

function page(): { app: HTMLElement; dialog: HTMLElement; own: HTMLElement } {
  document.body.innerHTML = '<div id="app"><button>Behind</button></div><div id="own" inert></div><div id="layer" role="dialog"><button>In</button></div>';
  return {
    app: document.getElementById('app') as HTMLElement,
    dialog: document.getElementById('layer') as HTMLElement,
    own: document.getElementById('own') as HTMLElement,
  };
}

describe('inertBehindModals', () => {
  it('makes what a modal layer hides inert, and gives it back when the layer closes', async () => {
    const { app, dialog } = page();
    stop = inertBehindModals(document);
    const undo = hideOthers(dialog);
    await records();
    expect(app.getAttribute('aria-hidden')).toBe('true');
    expect(app.hasAttribute('inert')).toBe(true);
    expect(dialog.hasAttribute('inert')).toBe(false);
    undo();
    await records();
    expect(app.hasAttribute('inert')).toBe(false);
  });

  it('takes a layer that was open before it started', async () => {
    const { app, dialog } = page();
    const undo = hideOthers(dialog);
    stop = inertBehindModals(document);
    expect(app.hasAttribute('inert')).toBe(true);
    undo();
    await records();
    expect(app.hasAttribute('inert')).toBe(false);
  });

  it('leaves what a combobox hides reachable: Tab and a click still leave the list', async () => {
    const { app, dialog } = page();
    stop = inertBehindModals(document);
    hideOthers(dialog, false);
    await records();
    expect(app.getAttribute('aria-hidden')).toBe('true');
    expect(app.hasAttribute('inert')).toBe(false);
  });

  it('follows a pointer lock that comes after the marks', async () => {
    const { app, dialog } = page();
    stop = inertBehindModals(document);
    hideOthers(dialog, false);
    await records();
    document.body.style.pointerEvents = 'none';
    await records();
    expect(app.hasAttribute('inert')).toBe(true);
  });

  it('never lifts an inert the page set itself', async () => {
    const { own, dialog } = page();
    stop = inertBehindModals(document);
    const undo = hideOthers(dialog);
    await records();
    undo();
    await records();
    expect(own.hasAttribute('inert')).toBe(true);
  });

  it('leaves the page alone once stopped', async () => {
    const { app, dialog } = page();
    stop = inertBehindModals(document);
    stop();
    hideOthers(dialog);
    await records();
    expect(app.hasAttribute('inert')).toBe(false);
  });
});
