// The consent check panel's test fixtures (RB-094-05): the English texts by full key and an
// answer of `check` from the probe session of the acceptance page - a script of a second site
// and a cookie kept a year before consent, a pixel and a cookie more after "Reject all".
import en from '../../../locales/en.json';

function flatten(value: unknown, prefix = ''): Record<string, string> {
  if (typeof value === 'string') return { [prefix]: value };
  return Object.entries(value as Record<string, unknown>).reduce<Record<string, string>>(
    (all, [key, child]) => ({ ...all, ...flatten(child, prefix ? `${prefix}.${key}` : key) }),
    {},
  );
}
export const STRINGS = flatten(en);

export * from './answers';
