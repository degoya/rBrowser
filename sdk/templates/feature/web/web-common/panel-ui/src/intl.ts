// Numbers, dates and lists in a panel's UI language (RB-110-19), the panels' counterpart of the
// shell's ui/src/i18n/intl.ts and with the same output: through `Intl` with the language the
// panel's `settings` message carries as `ui.language` - never `toFixed`, `toLocaleString()`,
// `.join(', ')` or `Intl.*(undefined)`, which follow the system or English. A component takes
// `useLocaleFormat()` (mount.ts); code outside one passes the locale. The pseudo-locale `en-XA`
// and a tag `Intl` refuses or has no data for write English.

import { computed, type ComputedRef, type Ref } from 'vue';
import { languageOf } from './document';

/** The pseudo-locale for layout tests. */
export const PSEUDO_LOCALE = 'en-XA';

/** The locale `Intl` is given for `locale`: the pseudo-locale, a refused tag and a tag the
 * runtime has no data for (`zz`) are `en`. */
export function intlLocale(locale: string): string {
  if (locale === PSEUDO_LOCALE) return 'en';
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

/** The formatters above bound to one language. */
export interface LocaleFormat {
  /** The panel's UI language (`ui.language`, `en` without one). */
  locale: ComputedRef<string>;
  number: (value: number, options?: Intl.NumberFormatOptions) => string;
  decimal: (value: number, decimals: number) => string;
  date: (value: Date | number, options?: Intl.DateTimeFormatOptions) => string;
  list: (items: readonly string[], type?: ListType) => string;
}

/** The formatters bound to `ui.language` of `settings` (a panel's `settings` ref), following it
 * when the language changes. */
export function localeFormat(settings: Ref<Record<string, unknown>>): LocaleFormat {
  const locale = computed(() => languageOf(settings.value));
  return {
    locale,
    number: (value, options) => formatNumber(value, locale.value, options),
    decimal: (value, decimals) => formatDecimal(value, decimals, locale.value),
    date: (value, options) => formatDate(value, locale.value, options),
    list: (items, type) => formatList(items, locale.value, type),
  };
}
