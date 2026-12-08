// The structured data panel's test fixtures (RB-090-96): the English texts by full key and an
// answer of `inspect` with nested nodes, a reference and findings.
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
