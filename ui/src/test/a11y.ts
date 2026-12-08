// All accessibility checks of a mounted surface at once (RB-090-08): axe-core's WCAG 2.2 A and AA
// rules (`axe.ts`) and the keyboard checks (`keyboard.ts`) - every control reachable, every Tab
// stop named, no focus trap.

import { axeViolations, type Violation } from './axe';
import { trappedFocus, unnamedFocusables, unreachableControls } from './keyboard';

export interface A11yFindings {
  axe: Violation[];
  unreachable: string[];
  unnamed: string[];
  trapped: string[];
}

/** What a surface without a finding returns. */
export const NO_FINDINGS: A11yFindings = { axe: [], unreachable: [], unnamed: [], trapped: [] };

/** The findings in `root` (the document's body when left out); the focus check runs last. */
export async function a11yFindings(root: Element = document.body): Promise<A11yFindings> {
  const axe = await axeViolations(root);
  const unreachable = unreachableControls(root);
  const unnamed = unnamedFocusables(root);
  return { axe, unreachable, unnamed, trapped: trappedFocus(root) };
}

/** Whether `findings` holds any finding. */
export function anyFinding(findings: A11yFindings): boolean {
  return Object.values(findings).some((list: unknown[]) => list.length > 0);
}
