// Findings by severity (RB-100-45): the order the check panels (consent-check, security-headers,
// structured-data) list their findings in - errors first, then warnings, then notes, each kept in
// the order the check gave them.

/** A finding's severity, as the checks' components name it. */
export type Severity = 'error' | 'warning' | 'info';

const RANK: Record<Severity, number> = { error: 0, warning: 1, info: 2 };

/** `findings` errors first, otherwise in their order; a new array. */
export function sortedFindings<T extends { severity: Severity }>(findings: readonly T[]): T[] {
  // Array.prototype.sort is stable: equal severities keep their order.
  return [...findings].sort((a, b) => RANK[a.severity] - RANK[b.severity]);
}

/** The worst severity among `findings`; undefined for none. */
export function worstSeverity(findings: readonly { severity: Severity }[]): Severity | undefined {
  return findings.reduce<Severity | undefined>((found, finding) => (found === undefined || RANK[finding.severity] < RANK[found] ? finding.severity : found), undefined);
}
