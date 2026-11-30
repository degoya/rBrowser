// The bars over the toolbar strip under the pseudo-locale en-XA (RB-110-19): every text they show
// and every accessible name is pseudo-localized - none is hard-coded English - and each bar keeps
// its one row of the strip, a longer text scrolling inside it instead of pushing it wider
// (`overflow-x-auto`) or wrapping it (`flex-wrap`). happy-dom lays nothing out, so the 40 % longer
// texts are held to the classes that keep them inside the bar.
import { afterEach, describe, expect, it } from 'vitest';
import type { Component } from 'vue';
import type { VueWrapper } from '@vue/test-utils';
import type { CoreToShell } from '../ipc/protocol';
import { mountWithShell, settle } from '../test/mountShell';
import BookmarkBar from '../bookmarks/BookmarkBar.vue';
import SizeInputBar from '../breakpoint_keys/SizeInputBar.vue';
import SavePresetBar from '../layout/SavePresetBar.vue';
import SessionBar from '../sessions/SessionBar.vue';
import SitemapBar from '../sitemap/SitemapBar.vue';
import NewSizeBar from '../toolbar/NewSizeBar.vue';
import { PSEUDO_LOCALE } from './format';

let current: VueWrapper | null = null;
afterEach(() => {
  current?.unmount();
  current = null;
});

const BARS: [string, Component, string, string][] = [
  ['save preset', SavePresetBar, 'layout.save_preset', 'save-preset'],
  ['bookmarks', BookmarkBar, 'bookmarks.open', 'bookmark-bar'],
  ['session', SessionBar, 'session.assign', 'session-bar'],
  ['sitemap', SitemapBar, 'panels.sitemap', 'sitemap-bar'],
  ['new size', NewSizeBar, 'view.add_size.custom', 'new-size'],
  ['size input', SizeInputBar, 'view.set_size', 'size-input'],
];

/** A letter the pseudo-locale accents: text with one of these, none accented and no brackets is English. */
const PLAIN_VOWEL = /[aeiouAEIOU]/;
const ACCENTED = /[áçéíñóúýÁÇÉÍÑÓÚÝ]/;
const BRACKETED = /^\[[\s\S]*\]$/;
/** The project's own names the bars list (bookmarks, sessions): data, no text. */
const DATA = '[data-testid^="bookmark-match-"], [data-testid^="session-option-"], [data-testid^="session-clear-option-"]';

async function openBar(component: Component, command: string, testid: string) {
  let push: (message: CoreToShell) => void = () => undefined;
  const subscribe = (listener: (message: CoreToShell) => void) => {
    push = listener;
    return () => undefined;
  };
  const { wrapper } = await mountWithShell(component, { mount: { props: { subscribe } }, locale: PSEUDO_LOCALE });
  current = wrapper;
  push({ type: 'uiCommand', id: command });
  await settle();
  return wrapper.get(`[data-testid="${testid}"]`).element as HTMLElement;
}

/** The texts and accessible names in `root` a person reads, data from the state left out. */
function shownTexts(root: HTMLElement): string[] {
  const texts: string[] = [];
  const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
  for (let node = walker.nextNode(); node !== null; node = walker.nextNode()) {
    const text = node.textContent?.trim() ?? '';
    if (text !== '' && node.parentElement?.closest(DATA) === null) {
      texts.push(text);
    }
  }
  const named = [root, ...root.querySelectorAll<HTMLElement>('[aria-label], [placeholder], [title]')];
  for (const element of named.filter((candidate) => candidate.closest(DATA) === null)) {
    for (const name of ['aria-label', 'placeholder', 'title']) {
      const value = element.getAttribute(name)?.trim();
      if (value) {
        texts.push(value);
      }
    }
  }
  return texts;
}

describe('the bars under en-XA', () => {
  it.each(BARS)('the %s bar shows only pseudo-localized texts', async (_name, component, command, testid) => {
    const bar = await openBar(component, command, testid);
    const english = shownTexts(bar).filter(
      (text) => PLAIN_VOWEL.test(text) && !ACCENTED.test(text) && !BRACKETED.test(text),
    );
    expect(english).toEqual([]);
  });

  it.each(BARS)('the %s bar keeps the longer texts inside its row', async (_name, component, command, testid) => {
    const bar = await openBar(component, command, testid);
    const row = [bar, ...bar.querySelectorAll<HTMLElement>('*')].find(
      (element) => element.classList.contains('overflow-x-auto') || element.classList.contains('flex-wrap'),
    );
    expect(row, 'a row that scrolls or wraps').toBeDefined();
  });
});
