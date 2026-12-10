// Numbers, sizes, durations, dates, lists and plural categories in a UI language (RB-110-19),
// implemented once (RB-100-45): the panels take them through intl.ts, the shell through
// ui/src/i18n/intl.ts, each binding its own locale. Through `Intl` with the given language - never
// `toFixed`, `toLocaleString()`, `.join(', ')` or `Intl.*(undefined)`, which follow the system or
// English. The pseudo-locale `en-XA` and a tag `Intl` refuses or has no data for write English.
// The core writes numbers alike (`rb_i18n::format_number`); `locales/tests/format-cases.json`
// holds both. No Vue here: the shell builds this file with its own packages.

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

const BYTE_UNITS = ['kB', 'MB', 'GB'];

/** A size in bytes in `locale` (RB-100-45): `512 B`, `1.5 kB`, `1.5 MB`, `2.5 GB` - decimal units
 * (1 kB = 1000 B), as the DevTools' network panel writes them, one decimal from 1 kB on; a dash
 * without a value. Every panel and the shell write a size so. */
export function formatBytes(value: number | null | undefined, locale: string): string {
  if (typeof value !== 'number' || !Number.isFinite(value)) return '-';
  if (Math.round(Math.abs(value)) < 1000) return `${formatDecimal(value, 0, locale)} B`;
  let scaled = value;
  for (const [index, unit] of BYTE_UNITS.entries()) {
    scaled /= 1000;
    // The next unit once the shown value would round to 1000 ("1.0 MB", never "1,000.0 kB").
    if (Math.abs(Math.round(scaled * 10)) < 10000 || index === BYTE_UNITS.length - 1) {
      return `${formatDecimal(scaled, 1, locale)} ${unit}`;
    }
  }
  return '-';
}

/** A duration in milliseconds in `locale` (RB-100-45): `4.3 ms` under 10 ms, `12 ms`, `1.25 s`
 * from 1000 ms on; a dash without a value. */
export function formatMillis(value: number | null | undefined, locale: string): string {
  if (typeof value !== 'number' || !Number.isFinite(value)) return '-';
  if (Math.round(Math.abs(value)) >= 1000) return `${formatDecimal(value / 1000, 2, locale)} s`;
  // One decimal while the shown value stays under 10 ("9.9 ms"); 9.96 rounds to "10 ms".
  return `${formatDecimal(value, Math.round(Math.abs(value) * 10) < 100 ? 1 : 0, locale)} ms`;
}

/** The kinds of list: "a, b, and c" (conjunction), "a or b" (disjunction), "a, b, c" (unit -
 * in English what a comma join wrote; "a, b und c" in German). */
export type ListType = 'conjunction' | 'disjunction' | 'unit';

/** `items` as one list of `type` in `locale`. */
export function formatList(items: readonly string[], locale: string, type: ListType = 'conjunction'): string {
  return cached('list', locale, { type }, (tag) => new Intl.ListFormat(tag, { type })).format(items);
}
