// The acceptance runner's command line (tests/e2e/acceptance/run.ts), as
// scripts/agent-instance.sh hands it over.

import { DEFAULT_OUT } from './evidence.ts';

export interface AcceptanceOptions {
  /** Print the scenarios and start nothing. */
  list: boolean;
  /** The job ids, upper case, in the order given. */
  scenarios: string[];
  /** The agent instance's app folder (the dev copy), as this runner sees it. */
  app: string | null;
  /** The project the instance has open (tests/fixtures/agent-project). */
  project: string | null;
  /** Where each job's evidence folder goes. */
  out: string;
}

export function parseAcceptanceArgs(argv: readonly string[]): AcceptanceOptions {
  const options: AcceptanceOptions = { list: false, scenarios: [], app: null, project: null, out: DEFAULT_OUT };
  const args = argv.flatMap((arg) => (arg.startsWith('--') && arg.includes('=') ? arg.split(/=(.*)/s, 2) : [arg]));
  for (let i = 0; i < args.length; i += 1) {
    const name = args[i] ?? '';
    const value = (): string => {
      const next = args[i + 1];
      if (next === undefined || next.startsWith('--') || next.length === 0) throw new Error(`${name} needs a value`);
      i += 1;
      return next;
    };
    switch (name) {
      case '--list':
        options.list = true;
        break;
      case '--scenario':
        for (const id of value().split(',')) {
          const trimmed = id.trim().toUpperCase();
          if (trimmed.length > 0 && !options.scenarios.includes(trimmed)) options.scenarios.push(trimmed);
        }
        break;
      case '--app':
        options.app = value();
        break;
      case '--project':
        options.project = value();
        break;
      case '--out':
        options.out = value();
        break;
      default:
        throw new Error(`unknown argument ${name}`);
    }
  }
  if (!options.list) {
    if (options.scenarios.length === 0) throw new Error('--scenario names the jobs (RB-099-28,...); --list shows them');
    if (options.app === null) throw new Error('--app names the agent instance\'s folder (scripts/agent-instance.sh)');
    if (options.project === null) throw new Error('--project names the project the instance has open');
  }
  return options;
}
