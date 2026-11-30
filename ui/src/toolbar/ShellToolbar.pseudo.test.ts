// The toolbar under the pseudo-locale en-XA (RB-110-19): its texts 40 % longer, as German or
// French will make them. Nothing is cut off at any width, what leaves the row is in the menu by
// its pseudo-localized name, and no name in the row or the menu is hard-coded English. The widths
// are `test/toolbarLayout.ts`'s, each group with text grown by `PSEUDO_GROWTH`.
import { describe, expect, it } from 'vitest';
import { PSEUDO_LOCALE } from '../i18n/format';
import { sampleState } from '../ipc/mockState';
import { menuLabels, rowWidth, setup, states, useToolbarLayout } from '../test/toolbarLayout';

useToolbarLayout();

/** Pseudo-localized: accented, or a message in the pseudo-locale's brackets. */
const PSEUDO = /[áçéíñóúýÁÇÉÍÑÓÚÝ]|^\[[\s\S]*\]$/;
/** Text with a vowel the pseudo-locale would have accented. */
const PLAIN_VOWEL = /[aeiouAEIOU]/;

/** Every string of the mock core's state: the project's names (presets, environments, bookmarks). */
function stateStrings(value: unknown, into = new Set<string>()): Set<string> {
  if (typeof value === 'string') {
    into.add(value);
  } else if (Array.isArray(value)) {
    value.forEach((item) => stateStrings(item, into));
  } else if (value !== null && typeof value === 'object') {
    Object.values(value).forEach((item) => stateStrings(item, into));
  }
  return into;
}
const DATA = stateStrings(sampleState());

/** English a person reads: not pseudo-localized, and not made of the project's names alone. */
function english(text: string): boolean {
  return text.split(' / ').some((part) => PLAIN_VOWEL.test(part) && !PSEUDO.test(part) && !DATA.has(part));
}

describe('the toolbar under en-XA', () => {
  it.each([2400, 1800, 1400, 1100, 800, 420])(
    'at %i px: nothing is cut off and what left the row is in the menu',
    async (width) => {
      const { wrapper } = await setup(width, {}, undefined, PSEUDO_LOCALE);
      expect(rowWidth(wrapper)).toBeLessThanOrEqual(width);
      const form = wrapper.get('form');
      expect(form.classes()).toContain('min-w-60');
      expect(form.element.closest('[data-state="hidden"]')).toBeNull();
      const now = states(wrapper);
      expect(now.navigation).toBe('shown');
      const labels = await menuLabels(wrapper);
      for (const id of Object.keys(now).filter((group) => now[group] === 'hidden' && group !== 'logo')) {
        for (const button of wrapper.get(`[data-toolbar-group="${id}"]`).findAll('button')) {
          const name = button.attributes('aria-label') ?? '';
          expect(labels.some((label) => label.includes(name)), `${id}: ${name}`).toBe(true);
        }
      }
    },
  );

  it('sends more into the menu than in English at the same width', async () => {
    const english = states((await setup(1600)).wrapper);
    const pseudo = states((await setup(1600, {}, undefined, PSEUDO_LOCALE)).wrapper);
    const narrowed = (now: Record<string, string>) => Object.values(now).filter((state) => state !== 'shown').length;
    expect(narrowed(pseudo)).toBeGreaterThan(narrowed(english));
  });

  it('names every control and every menu row in the pseudo-locale', async () => {
    const { wrapper } = await setup(800, {}, undefined, PSEUDO_LOCALE);
    const names = wrapper
      .findAll('[role="toolbar"] button, [role="toolbar"] input')
      .flatMap((control) => [control.attributes('aria-label'), control.attributes('title'), control.attributes('placeholder')])
      .filter((name): name is string => name !== undefined && name.trim() !== '');
    expect(names.length).toBeGreaterThan(0);
    expect(names.filter(english)).toEqual([]);
    const labels = await menuLabels(wrapper);
    expect(labels.length).toBeGreaterThan(0);
    expect(labels.filter(english)).toEqual([]);
  });
});
