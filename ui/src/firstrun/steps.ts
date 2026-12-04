// The setup wizard's steps (RB-091-05, the owner's decision): welcome, plugins, project, basics,
// done - every one skippable - and, before the end, the recommended AI agent step (RB-091-09: it
// can use the project the step before set up). The hint "Set up project" opens the project step
// (`#/setup/project`), `#/setup/agent` the agent step. `project.open` on a folder without a
// project opens the project step with that folder chosen (RB-100-21,
// `#/setup/project?folder=<percent-encoded path>`, `first_run::open_args` in the core).

import { parseRoute, routeHash } from '../settings/route';

export const STEPS = ['welcome', 'plugins', 'project', 'basics', 'agent', 'done'] as const;
export type StepId = (typeof STEPS)[number];

/** The step the route's key names (`project`, `agent`), else the welcome. */
export function startStep(routeKey: string | null): StepId {
  return routeKey === 'project' || routeKey === 'agent' ? routeKey : 'welcome';
}

/** Whether `hash` is the project step's route, with or without a folder (RB-100-21). */
export function isProjectRoute(hash: string): boolean {
  const route = parseRoute(hash);
  return route.page === 'setup' && route.key === 'project';
}

/** The folder `#/setup/project?folder=<path>` presets for the project step (RB-100-21), decoded;
 * `null` without one, on another route, or for one that is blank or carries a control character.
 * It is only preselected: the core checked it, the person still writes the config. */
export function folderOfHash(hash: string): string | null {
  const route = parseRoute(hash);
  const query = hash.indexOf('?');
  if (route.page !== 'setup' || route.key !== 'project' || query < 0) return null;
  const folder = new URLSearchParams(hash.slice(query + 1)).get('folder');
  if (folder === null || folder.trim() === '' || /[\u0000-\u001f\u007f]/.test(folder)) return null;
  return folder;
}

/** A step's footer button (RB-091-08): its label names what the click does - "Install 3 plugins &
 * continue", "Write config & continue" - and `busy` holds it while the step works. */
export interface NextAction {
  key: string;
  args?: Record<string, string | number>;
  busy?: boolean;
}

/** What the wizard asks of the step it shows: the button, and the click that carries it out -
 * `true` when the wizard goes on. */
export interface StepControl {
  next: NextAction;
  proceed(): Promise<boolean>;
}

export function nextStep(step: StepId): StepId {
  return STEPS[Math.min(STEPS.indexOf(step) + 1, STEPS.length - 1)] ?? step;
}

export function previousStep(step: StepId): StepId {
  return STEPS[Math.max(STEPS.indexOf(step) - 1, 0)] ?? step;
}

/** The pages window's address of a setting or category (`ui.theme`, `plugins` with a tab). */
export function settingsHash(key: string, tab: string | null = null): string {
  return routeHash({ page: 'settings', key, tab });
}
