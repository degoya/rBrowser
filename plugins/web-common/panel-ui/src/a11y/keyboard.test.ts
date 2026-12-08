// The keyboard checks themselves (RB-090-08): what they report on a small DOM of known faults.

import { afterEach, describe, expect, it } from 'vitest';
import { escapeLeaves, trappedFocus, unnamedFocusables, unreachableControls } from './keyboard';

afterEach(() => {
  document.body.innerHTML = '';
});

/** Holds Tab on `el`, as a script that keeps the focus does. */
function holdTab(el: Element): void {
  el.addEventListener('keydown', (event) => {
    if ((event as KeyboardEvent).key === 'Tab') event.preventDefault();
  });
}

describe('trappedFocus', () => {
  it('finds nothing where Tab moves on', () => {
    document.body.innerHTML = '<button>One</button><input aria-label="Two"><a href="#x">Three</a>';
    expect(trappedFocus()).toEqual([]);
  });

  it('names a control that holds Tab outside a modal dialog', () => {
    document.body.innerHTML = '<button>One</button><button data-testid="keeper">Two</button>';
    holdTab(document.querySelector('[data-testid="keeper"]') as Element);
    expect(trappedFocus()).toEqual(['button "keeper"']);
  });

  it('names a control that holds Shift+Tab', () => {
    document.body.innerHTML = '<button data-testid="back">Back</button>';
    const button = document.querySelector('button') as HTMLButtonElement;
    button.addEventListener('keydown', (event) => {
      if (event.key === 'Tab' && event.shiftKey) event.preventDefault();
    });
    expect(trappedFocus()).toEqual(['button "back"']);
  });

  it('lets a modal dialog cycle the focus inside it', () => {
    document.body.innerHTML = '<div role="dialog" aria-modal="true" aria-label="D"><button>Close</button></div>';
    holdTab(document.querySelector('button') as Element);
    expect(trappedFocus()).toEqual([]);
  });

  it("lets Reka's modal dialog cycle the focus while the rest is hidden", () => {
    document.body.innerHTML = '<main aria-hidden="true" data-aria-hidden="true"></main><div role="dialog" aria-label="D"><button>Close</button></div>';
    holdTab(document.querySelector('button') as Element);
    expect(trappedFocus()).toEqual([]);
  });

  it('holds a dialog that hides nothing to the rule', () => {
    document.body.innerHTML = '<div role="dialog" aria-label="D"><button data-testid="keeper">Close</button></div>';
    holdTab(document.querySelector('button') as Element);
    expect(trappedFocus()).toEqual(['button "keeper"']);
  });

  it('leaves out what is hidden or disabled', () => {
    document.body.innerHTML = '<div hidden><button>Gone</button></div><button disabled>Off</button>';
    for (const button of document.querySelectorAll('button')) holdTab(button);
    expect(trappedFocus()).toEqual([]);
  });

  it('leaves the focus on the body when done', () => {
    document.body.innerHTML = '<button>One</button>';
    trappedFocus();
    expect(document.activeElement).toBe(document.body);
  });
});

describe('escapeLeaves', () => {
  it('is true when Esc removes the dialog', async () => {
    document.body.innerHTML = '<div role="dialog" aria-label="D"><button>Ok</button></div>';
    const dialog = document.querySelector('[role="dialog"]') as HTMLElement;
    dialog.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') dialog.remove();
    });
    expect(await escapeLeaves(dialog)).toBe(true);
  });

  it('is false when Esc changes nothing', async () => {
    document.body.innerHTML = '<div role="dialog" aria-label="D"><button>Ok</button></div>';
    expect(await escapeLeaves(document.querySelector('[role="dialog"]') as HTMLElement)).toBe(false);
  });

  it('is true when Esc hides the dialog', async () => {
    document.body.innerHTML = '<div role="dialog" aria-label="D"><button>Ok</button></div>';
    const dialog = document.querySelector('[role="dialog"]') as HTMLElement;
    document.addEventListener('keydown', (event) => {
      if (event.key === 'Escape') dialog.hidden = true;
    });
    expect(await escapeLeaves(dialog)).toBe(true);
  });
});

describe('unreachableControls and unnamedFocusables', () => {
  it('name a control out of the Tab order and a nameless focusable', () => {
    document.body.innerHTML = '<span role="button" data-testid="lost">X</span><div tabindex="0" role="region"></div>';
    expect(unreachableControls()).toEqual(['span[role=button] "lost"']);
    expect(unnamedFocusables()).toEqual(['div[role=region] ""']);
  });
});
