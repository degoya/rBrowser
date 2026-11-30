import { describe, expect, it } from 'vitest';
import { defineComponent, h } from 'vue';
import { mount } from '@vue/test-utils';
import formatCases from '@locales/tests/format-cases.json';
import { createShellI18n, setShellLocale } from './index';
import { formatDate, formatDecimal, formatList, intlLocale, useLocaleFormat } from './intl';

type NumberCase = { locale: string; value: number; decimals: number; expected: string };
type ListCase = { locale: string; type: string; items: string[]; expected: string };

const numbers: NumberCase[] = formatCases.numbers;
const lists: ListCase[] = formatCases.lists;

/** 2026-11-26 14:05 UTC: a day and an hour that read differently in every language. */
const MOMENT = Date.UTC(2026, 10, 26, 14, 5);
const UTC = { dateStyle: 'medium', timeStyle: 'short', timeZone: 'UTC' } as const;

describe('numbers in a locale (locales/tests/format-cases.json, as rb_i18n::format_number)', () => {
  it.each(numbers.map((c) => [`${c.locale} ${c.value}`, c] as const))('%s', (_name, c) => {
    expect(formatDecimal(c.value, c.decimals, c.locale)).toBe(c.expected);
  });
});

describe('lists in a locale (locales/tests/format-cases.json, as rb_i18n::format_list)', () => {
  it.each(lists.map((c) => [`${c.locale} ${c.type} ${c.items.join('|')}`, c] as const))('%s', (_name, c) => {
    expect(c.type === 'conjunction' || c.type === 'unit').toBe(true);
    expect(formatList(c.items, c.locale, c.type as 'conjunction' | 'unit')).toBe(c.expected);
  });
});

describe('the Intl locale', () => {
  it('writes the pseudo-locale and a tag Intl refuses as English', () => {
    expect(intlLocale('en-XA')).toBe('en');
    expect(intlLocale('not a tag')).toBe('en');
    expect(intlLocale('')).toBe('en');
    expect(intlLocale('de')).toBe('de');
    expect(intlLocale('fr-CA')).toBe('fr-CA');
    // A well-formed tag no runtime supports writes English, not the system language (RB-110-19).
    expect(intlLocale('zz')).toBe('en');
    expect(formatDecimal(1234.5, 2, 'zz')).toBe('1,234.50');
  });
});

describe('dates and lists in a locale', () => {
  it('writes a date in the locale given, not the system language', () => {
    expect(formatDate(MOMENT, 'de', UTC)).toBe(new Intl.DateTimeFormat('de', UTC).format(MOMENT));
    expect(formatDate(MOMENT, 'de', UTC)).toContain('26.11.2026');
    expect(formatDate(MOMENT, 'en', UTC)).toContain('Nov 26, 2026');
    expect(formatDate(new Date(MOMENT), 'fr', UTC)).toContain('26 nov. 2026');
    expect(formatDate(MOMENT, 'en-XA', UTC)).toBe(formatDate(MOMENT, 'en', UTC));
  });

  it('joins a list with the conjunction of the locale', () => {
    expect(formatList(['a', 'b', 'c'], 'en')).toBe('a, b, and c');
    expect(formatList(['a', 'b', 'c'], 'de')).toBe('a, b und c');
    expect(formatList(['a', 'b'], 'fr', 'disjunction')).toBe('a ou b');
    // `unit` (RB-110-19, part B): in English the comma list a join wrote, in German with "und".
    expect(formatList(['a', 'b', 'c'], 'en', 'unit')).toBe('a, b, c');
    expect(formatList(['a', 'b'], 'en-XA', 'unit')).toBe('a, b');
    expect(formatList(['a', 'b', 'c'], 'de', 'unit')).toBe('a, b und c');
  });
});

describe('useLocaleFormat', () => {
  function probe(locale: string): string {
    const i18n = createShellI18n();
    setShellLocale(i18n.global, locale);
    const Probe = defineComponent({
      setup() {
        const format = useLocaleFormat();
        return () => h('p', `${format.decimal(1234.5, 1)} | ${format.date(MOMENT, UTC)} | ${format.list(['a', 'b'])}`);
      },
    });
    return mount(Probe, { global: { plugins: [i18n] } }).text();
  }

  it('follows the UI language of vue-i18n', () => {
    expect(probe('de')).toBe(`1.234,5 | ${new Intl.DateTimeFormat('de', UTC).format(MOMENT)} | a und b`);
    expect(probe('en')).toBe(`1,234.5 | ${new Intl.DateTimeFormat('en', UTC).format(MOMENT)} | a and b`);
  });
});
