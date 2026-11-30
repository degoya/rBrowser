// Numbers, dates, lists and plural categories in the UI language (RB-110-19), through `Intl`
// with the locale vue-i18n holds - never `toFixed`, `toLocaleString()` or `Intl.*(undefined)`,
// which follow the system language. A component takes `useLocaleFormat()`; code outside one
// passes the locale. The pseudo-locale `en-XA` and a tag `Intl` refuses write English. The core
// writes numbers alike (`rb_i18n::format_number`); `locales/tests/format-cases.json` holds both.

import { useI18n } from 'vue-i18n';

/** The pseudo-locale for layout tests. */
export const PSEUDO_LOCALE = 'en-XA';

/** The locale `Intl` is given for `locale`: the pseudo-locale, a refused tag and a tag the
 * runtime supports no data for (`zz`, else the system language) are `en`. */
export function intlLocale(locale: string): string {
  if (locale === PSEUDO_LOCALE) {
    return 'en';
  }
  try {
    const tag = Intl.getCanonicalLocales(locale)[0];
    return tag !== undefined && Intl.NumberFormat.supportedLocalesOf(tag).length > 0 ? tag : 'en';
  } catch {
    return 'en';
  }
}

/** `Intl` formatters by locale and options: building one costs more than using it. */
const cache = new Map<string, unknown>();

function cached<T>(kind: string, locale: string, options: object, make: (locale: string) => T): T {
  const key = `${kind}|${locale}|${JSON.stringify(options)}`;
  let found = cache.get(key) as T | undefined;
  if (found === undefined) {
    found = make(intlLocale(locale));
    cache.set(key, found);
  }
  return found;
}

/** The plural rules of `locale` for a number shown with `fractionDigits` fraction digits. */
export function pluralRules(locale: string, fractionDigits: number): Intl.PluralRules {
  const digits = Math.min(Math.max(fractionDigits, 0), 100);
  const options = { minimumFractionDigits: digits, maximumFractionDigits: digits };
  return cached('plural', locale, options, (tag) => new Intl.PluralRules(tag, options));
}

/** `value` in `locale` with `options` (grouping on, as the language writes it). */
export function formatNumber(value: number, locale: string, options: Intl.NumberFormatOptions = {}): string {
  return cached('number', locale, options, (tag) => new Intl.NumberFormat(tag, options)).format(value);
}

/** `value` with exactly `decimals` fraction digits in `locale` - what `toFixed` was used for. */
export function formatDecimal(value: number, decimals: number, locale: string): string {
  const digits = Math.min(Math.max(decimals, 0), 100);
  return formatNumber(value, locale, { minimumFractionDigits: digits, maximumFractionDigits: digits });
}

/** A moment (a `Date` or ms since the epoch) in `locale` with `options`. */
export function formatDate(value: Date | number, locale: string, options: Intl.DateTimeFormatOptions = {}): string {
  return cached('date', locale, options, (tag) => new Intl.DateTimeFormat(tag, options)).format(value);
}

/** The kinds of list: "a, b, and c" (conjunction), "a or b" (disjunction), "a, b, c" (unit -
 * in English what a comma join wrote; "a, b und c" in German). */
export type ListType = 'conjunction' | 'disjunction' | 'unit';

/** `items` as one list of `type` in `locale`. */
export function formatList(items: readonly string[], locale: string, type: ListType = 'conjunction'): string {
  return cached('list', locale, { type }, (tag) => new Intl.ListFormat(tag, { type })).format(items);
}

/** The formatters above bound to the UI language of the component's vue-i18n. */
export function useLocaleFormat() {
  const { locale } = useI18n();
  return {
    locale,
    number: (value: number, options?: Intl.NumberFormatOptions) => formatNumber(value, locale.value, options),
    decimal: (value: number, decimals: number) => formatDecimal(value, decimals, locale.value),
    date: (value: Date | number, options?: Intl.DateTimeFormatOptions) => formatDate(value, locale.value, options),
    list: (items: readonly string[], type?: ListType) => formatList(items, locale.value, type),
  };
}
