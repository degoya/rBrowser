import { describe, expect, it } from 'vitest';
import { sortedFindings, worstSeverity } from './findings';

const LIST = [
  { severity: 'info' as const, id: 1 },
  { severity: 'warning' as const, id: 2 },
  { severity: 'error' as const, id: 3 },
  { severity: 'warning' as const, id: 4 },
  { severity: 'error' as const, id: 5 },
];

describe('findings by severity (RB-100-45)', () => {
  it('puts errors first, then warnings, then notes, each in the given order', () => {
    expect(sortedFindings(LIST).map((finding) => finding.id)).toEqual([3, 5, 2, 4, 1]);
    expect(LIST.map((finding) => finding.id)).toEqual([1, 2, 3, 4, 5]);
    expect(sortedFindings([])).toEqual([]);
  });

  it('names the worst severity, none for no findings', () => {
    expect(worstSeverity(LIST)).toBe('error');
    expect(worstSeverity(LIST.filter((finding) => finding.severity !== 'error'))).toBe('warning');
    expect(worstSeverity([{ severity: 'info' }])).toBe('info');
    expect(worstSeverity([])).toBeUndefined();
  });
});
