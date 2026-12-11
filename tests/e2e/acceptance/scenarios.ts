// The acceptance scenarios a coding agent runs over MCP (RB-099-33), one per job; ids are the
// job ids. A new one is a file in scenarios/ and a line here.

import { rb09006 } from './scenarios/rb-090-06.ts';
import { rb09925 } from './scenarios/rb-099-25.ts';
import { rb09928 } from './scenarios/rb-099-28.ts';
import { rb09929 } from './scenarios/rb-099-29.ts';
import { rb09930 } from './scenarios/rb-099-30.ts';
import { rb09931 } from './scenarios/rb-099-31.ts';
import { rb10009 } from './scenarios/rb-100-09.ts';
import { rb10010 } from './scenarios/rb-100-10.ts';
import { rb10069 } from './scenarios/rb-100-69.ts';
import type { Scenario } from './scenario.ts';

export const SCENARIOS: readonly Scenario[] = [rb09006, rb09925, rb09928, rb09929, rb09930, rb09931, rb10009, rb10010, rb10069];

/** The scenarios `ids` names, in that order; an unknown id is an error naming the known ones. */
export function selectScenarios(ids: readonly string[], all: readonly Scenario[] = SCENARIOS): Scenario[] {
  return ids.map((id) => {
    const found = all.find((scenario) => scenario.id === id.trim().toUpperCase());
    if (found === undefined) throw new Error(`unknown scenario ${id} (known: ${all.map((scenario) => scenario.id).join(', ')})`);
    return found;
  });
}

/** `--list`: each scenario, what it covers and what stays the owner's. */
export function listText(all: readonly Scenario[] = SCENARIOS): string {
  return all
    .map((scenario) =>
      [
        `${scenario.id}  ${scenario.title}`,
        ...scenario.covers.map((entry) => `    covers: ${entry}`),
        ...scenario.ownerBoxes.map((entry) => `    owner:  ${entry}`),
      ].join('\n'),
    )
    .join('\n');
}
