import { describe, expect, it } from 'vitest';
import { ref } from 'vue';
import { formatBytes, formatDate, formatDecimal, formatList, formatMillis, formatNumber, intlLocale, localeFormat, pluralRules } from './intl';

describe('numbers and lists in the panel language (RB-110-19)', () => {
  it('writes a list as the shell does', () => {
    expect(formatList(['a', 'b', 'c'], 'en', 'unit')).toBe('a, b, c');
    expect(formatList(['a', 'b'], 'en', 'unit')).toBe('a, b');
    expect(formatList(['a', 'b', 'c'], 'en')).toBe('a, b, and c');
    expect(formatList(['a', 'b', 'c'], 'en', 'conjunction')).toBe('a, b, and c');
    expect(formatList(['a', 'b', 'c'], 'de', 'conjunction')).toBe('a, b und c');
    expect(formatList(['a', 'b'], 'en', 'disjunction')).toBe('a or b');
    expect(formatList(['only'], 'fr', 'unit')).toBe('only');
    expect(formatList([], 'en', 'unit')).toBe('');
  });

  it('writes numbers with the language, never the system', () => {
    expect(formatDecimal(1234.5, 2, 'en')).toBe('1,234.50');
    expect(formatDecimal(1234.5, 2, 'de')).toBe('1.234,50');
    expect(formatDecimal(1234.5, 2, 'fr')).toBe('1\u202f234,50');
    expect(formatDecimal(0.125, 2, 'en')).toBe('0.13');
    expect(formatDecimal(2, 1, 'de')).toBe('2,0');
    expect(formatNumber(1234567, 'en')).toBe('1,234,567');
    expect(formatNumber(0.5, 'de', { style: 'percent' })).toBe('50\u00a0%');
  });

  it('writes English for the pseudo-locale and a tag Intl refuses or lacks', () => {
    expect(intlLocale('en-XA')).toBe('en');
    expect(intlLocale('"><b>')).toBe('en');
    expect(intlLocale('zz')).toBe('en');
    expect(intlLocale('de')).toBe('de');
    expect(formatDecimal(1234.5, 1, 'en-XA')).toBe('1,234.5');
  });

  it('writes a date in the language', () => {
    const at = Date.UTC(2026, 10, 27, 12, 0, 0);
    expect(formatDate(at, 'en', { timeZone: 'UTC', month: 'long' })).toBe('November');
    expect(formatDate(at, 'de', { timeZone: 'UTC', month: 'long' })).toBe('November');
    expect(formatDate(at, 'fr', { timeZone: 'UTC', month: 'long' })).toBe('novembre');
  });

  it('binds the helpers to ui.language of the panel settings', () => {
    const settings = ref<Record<string, unknown>>({});
    const fmt = localeFormat(settings);
    expect(fmt.locale.value).toBe('en');
    expect(fmt.decimal(1.5, 1)).toBe('1.5');
    expect(fmt.list(['x', 'y'], 'unit')).toBe('x, y');
    settings.value = { 'ui.language': 'de' };
    expect(fmt.locale.value).toBe('de');
    expect(fmt.decimal(1.5, 1)).toBe('1,5');
    expect(fmt.number(1000)).toBe('1.000');
    expect(fmt.list(['x', 'y', 'z'])).toBe('x, y und z');
    expect(fmt.date(Date.UTC(2026, 0, 1), { timeZone: 'UTC', year: 'numeric' })).toBe('2026');
  });

  it('writes bytes in decimal units, kB and MB as DevTools do (RB-100-45)', () => {
    expect(formatBytes(0, 'en')).toBe('0 B');
    expect(formatBytes(999, 'en')).toBe('999 B');
    expect(formatBytes(1000, 'en')).toBe('1.0 kB');
    expect(formatBytes(1536, 'en')).toBe('1.5 kB');
    expect(formatBytes(1_500_000, 'en')).toBe('1.5 MB');
    expect(formatBytes(1_500_000, 'de')).toBe('1,5 MB');
    expect(formatBytes(2_500_000_000, 'en')).toBe('2.5 GB');
    // Rounded up into the next unit, never "1,000.0 kB".
    expect(formatBytes(999_960, 'en')).toBe('1.0 MB');
    expect(formatBytes(null, 'en')).toBe('-');
    expect(formatBytes(undefined, 'en')).toBe('-');
    expect(formatBytes(Number.NaN, 'en')).toBe('-');
  });

  it('writes milliseconds, seconds from 1000 ms on (RB-100-45)', () => {
    expect(formatMillis(4.25, 'en')).toBe('4.3 ms');
    expect(formatMillis(12, 'en')).toBe('12 ms');
    expect(formatMillis(9.94, 'en')).toBe('9.9 ms');
    expect(formatMillis(9.96, 'en')).toBe('10 ms');
    expect(formatMillis(999, 'en')).toBe('999 ms');
    expect(formatMillis(999.6, 'en')).toBe('1.00 s');
    expect(formatMillis(1250, 'en')).toBe('1.25 s');
    expect(formatMillis(1250, 'de')).toBe('1,25 s');
    expect(formatMillis(null, 'en')).toBe('-');
    expect(formatMillis(Number.POSITIVE_INFINITY, 'en')).toBe('-');
  });

  it('gives the plural rules of a language', () => {
    expect(pluralRules('en', 0).select(1)).toBe('one');
    expect(pluralRules('en', 1).select(1)).toBe('other');
    expect(pluralRules('fr', 0).select(0)).toBe('one');
  });
});
