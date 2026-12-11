// RB-100-69 (docs/roadmap/jobs/archive/100-69-gespeicherte-skripte-in-der-shell.md): the saved
// scripts' list in Settings > Security & Privacy is the list `script_tools({ saved: true })`
// answers. The agent project carries three saved scripts (tests/fixtures/agent-project/.rbrowser/
// scripts): a valid one, one named like the core tool `navigate`, one with a broken head. With code
// mode on (`scripts/agent-instance.sh run RB-100-69 --code-mode`) and the workspace trusted in
// this form (the owner's one-time step - `.rbrowser/scripts` is part of what trust covers, so a
// changed folder needs it again) they are offered, a conflict and invalid with its reason. Then
// broken.js is deleted: the list must drop it within the catalogue's next look (REFRESH, 1 s);
// the file is put back byte for byte, which restores the trusted form.

import { readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

import { measure, outcome, skipped } from '../../lib/case.ts';
import { waitFor } from '../../lib/measure.ts';
import { writeJson } from '../evidence.ts';
import { needsTrust, workspaceTrusted } from '../steps.ts';
import type { AcceptanceContext, Scenario } from '../scenario.ts';

/** The fixture's saved scripts, relative to the project. */
export const SCRIPTS_DIR = join('.rbrowser', 'scripts');
export const NAMES = ['overflow_check', 'navigate', 'broken'] as const;
/** How long the list may take to drop a deleted file: the catalogue looks once a second. */
const DROP_TIMEOUT_MS = 10_000;

export interface Listed {
  name: string;
  state: string;
  reason?: string;
  tool?: string;
}

export interface SavedAnswer {
  enabled: boolean;
  trusted: boolean;
  scripts: Listed[];
}

/** The `saved` part of a `script_tools` answer, or undefined when there is none. */
export function savedOf(answer: unknown): SavedAnswer | undefined {
  const saved = (answer as { saved?: unknown } | null)?.saved as Partial<SavedAnswer> | undefined;
  if (saved === undefined || saved === null || !Array.isArray(saved.scripts)) return undefined;
  return { enabled: saved.enabled === true, trusted: saved.trusted === true, scripts: saved.scripts };
}

/** `name -> entry` of the fixture's scripts only. */
export function byName(saved: SavedAnswer): Map<string, Listed> {
  const names = new Set<string>(NAMES);
  return new Map(saved.scripts.filter((entry) => names.has(entry.name)).map((entry) => [entry.name, entry]));
}

async function list(ctx: AcceptanceContext): Promise<SavedAnswer | undefined> {
  return savedOf(await ctx.mcp.value('script_tools', { saved: true }));
}

export const rb10069: Scenario = {
  id: 'RB-100-69',
  title: 'Saved scripts in the shell',
  covers: [
    "the agent project's three saved scripts: overflow_check offered, navigate a conflict with the core tool, broken invalid with its reason",
    'after deleting broken.js the list drops it within the catalogue\'s next look',
    'the list is the one Settings > Security & Privacy shows (script_tools({ saved: true }), the same entries)',
  ],
  ownerBoxes: [
    'Settings > Security & Privacy shows the three entries with their state, and a deleted file leaves the list without a reload',
    'the workspace trust granted once for tests/fixtures/agent-project with its saved scripts; the run starts with --code-mode',
  ],
  async run(ctx) {
    const files: string[] = [];
    if (!(await workspaceTrusted(ctx))) return needsTrust(files);
    const before = await list(ctx);
    files.push(writeJson(ctx.out, 'saved-before.json', before ?? null));
    if (before === undefined) throw new Error('script_tools({ saved: true }) answered no saved list');
    if (!before.enabled) return { ...skipped('needs code mode: scripts/agent-instance.sh run RB-100-69 --code-mode'), files };
    if (!before.trusted) {
      return needsTrust(files, 'the trust does not cover the saved scripts as they are: trust the project again');
    }
    const entries = byName(before);
    const offered = entries.get('overflow_check');
    const conflict = entries.get('navigate');
    const broken = entries.get('broken');

    const path = join(ctx.project, SCRIPTS_DIR, 'broken.js');
    const kept = readFileSync(path);
    const started = Date.now();
    let after: SavedAnswer | undefined;
    try {
      rmSync(path);
      after = await waitFor(
        async () => {
          const saved = await list(ctx);
          return saved !== undefined && !byName(saved).has('broken') ? saved : undefined;
        },
        { timeoutMs: DROP_TIMEOUT_MS, stepMs: 250, what: 'broken.js leaving the list' },
      ).catch(() => undefined);
    } finally {
      writeFileSync(path, kept);
    }
    const tookMs = Date.now() - started;
    ctx.log(`broken.js ${after === undefined ? 'still listed' : 'dropped'} after ${tookMs} ms; put back`);
    files.push(writeJson(ctx.out, 'saved-after.json', after ?? null));

    return {
      ...outcome(
        [
          measure('overflow_check', offered?.state ?? 'missing', '= offered', offered?.state === 'offered'),
          measure(
            'navigate',
            `${conflict?.state ?? 'missing'} (${conflict?.tool ?? '-'})`,
            '= conflict (navigate)',
            conflict?.state === 'conflict' && conflict.tool === 'navigate',
          ),
          measure(
            'broken',
            `${broken?.state ?? 'missing'}: ${broken?.reason ?? '-'}`,
            '= invalid with a reason',
            broken?.state === 'invalid' && (broken.reason ?? '').length > 0,
          ),
          measure('broken.js after the delete', after === undefined ? 'listed' : 'dropped', '= dropped', after !== undefined),
        ],
        [
          'the delete changes the trusted form, so the list after it may show the other scripts as untrusted; the file is put back byte for byte',
        ],
      ),
      files,
    };
  },
};
