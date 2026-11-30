// The evidence of an acceptance run (RB-099-33): one folder per job under the session folder
// (`/var/tmp/rbrowser-session/acceptance/<job>/`, kept over a wiped /tmp): the PNGs, the answers
// and findings as JSON, the log excerpt of the agent instance, and report.json and report.md -
// what the agent reads before it writes its report into the job file. Every text passes
// lib/report.ts `redact` first: no MCP or CDP token leaves the run.

import { copyFileSync, mkdirSync, rmSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';

import type { Outcome } from '../lib/report.ts';
import { redact } from '../lib/report.ts';

/** Where the evidence goes when `--out` names nothing else. */
export const DEFAULT_OUT = '/var/tmp/rbrowser-session/acceptance';
/** The lines of the instance's log an excerpt keeps. */
export const LOG_LINES = 200;
const JOB = /^RB-\d{3}-\d{2}$/;

export interface AcceptanceResult {
  job: string;
  title: string;
  started: string;
  durationMs: number;
  covers: string[];
  ownerBoxes: string[];
  /** The evidence files, relative to the job's folder. */
  files: string[];
  outcome: Outcome;
}

/** The job's evidence folder under `out`, emptied; a name that is no job id is refused. */
export function prepareJobDir(out: string, job: string): string {
  if (!JOB.test(job)) throw new Error(`${job} is no job id (RB-MMM-NN)`);
  const dir = join(out, job);
  rmSync(dir, { recursive: true, force: true });
  mkdirSync(dir, { recursive: true });
  return dir;
}

/** Writes `value` as JSON (redacted) into `dir`; answers the file's name. */
export function writeJson(dir: string, name: string, value: unknown): string {
  writeFileSync(join(dir, name), `${redact(JSON.stringify(value, null, 2))}\n`);
  return name;
}

/** Copies `source` into `dir` as `name` (its own name when absent); answers the name. */
export function copyInto(dir: string, source: string, name = basename(source)): string {
  copyFileSync(source, join(dir, name));
  return name;
}

/** The last `lines` lines of a log, redacted. */
export function logExcerpt(text: string, lines = LOG_LINES): string {
  const all = text.split(/\r?\n/);
  if (all.at(-1) === '') all.pop();
  return `${all.slice(-lines).map(redact).join('\n')}\n`;
}

function cell(text: string): string {
  return redact(text).replaceAll('|', '\\|').replaceAll('\n', ' ');
}

/** report.md: the outcome, each measurement, the notes, the owner's boxes and the files. */
export function renderReport(result: AcceptanceResult): string {
  const { outcome } = result;
  const lines = [
    `# ${result.job} - ${result.title}`,
    '',
    `Agent acceptance over MCP (RB-099-33), started ${result.started}, ${Math.round(result.durationMs / 1000)} s: **${outcome.status}**${outcome.error === undefined ? '' : ` (${cell(outcome.error)})`}.`,
    '',
    'Covers:',
    '',
    ...result.covers.map((entry) => `- ${entry}`),
    '',
    '| Measured | Value | Threshold | OK |',
    '| --- | --- | --- | --- |',
    ...outcome.measurements.map(
      (entry) =>
        `| ${cell(entry.name)} | ${cell(String(entry.value))}${entry.unit === undefined ? '' : ` ${entry.unit}`} | ${cell(entry.threshold)} | ${entry.ok ? 'yes' : 'no'} |`,
    ),
    '',
  ];
  if (outcome.notes.length > 0) lines.push('Notes:', '', ...outcome.notes.map((note) => `- ${redact(note)}`), '');
  lines.push(
    'For the owner (not judged over MCP):',
    '',
    ...(result.ownerBoxes.length > 0 ? result.ownerBoxes.map((entry) => `- [ ] ${entry}`) : ['- nothing']),
    '',
    'Files:',
    '',
    ...result.files.map((file) => `- \`${file}\``),
    '',
  );
  return lines.join('\n');
}
