// One acceptance scenario of a job (RB-099-33): the steps of its Windows acceptance a coding agent
// can run over MCP against its own rBrowser instance (scripts/agent-instance.sh), each measured
// value held to its threshold (lib/case.ts `measure`, `outcome`), the files it leaves as evidence
// under the job's folder, and what only a person can judge - the boxes that stay the owner's.
// The agent reads the evidence (the PNGs, the findings) and writes the report into the job file;
// the owner countersigns or rejects it (.claude/skills/mcp-acceptance/SKILL.md).

import type { Seen } from '../lib/server.ts';
import type { McpClient } from '../lib/mcp.ts';
import type { Outcome } from '../lib/report.ts';

/** The agent project's two origins (tests/fixtures/agent-project/README.md). */
export const OPEN_PORT = 18770;
export const GUARDED_PORT = 18771;
/** The credential of the guarded origin: a fixture's, stored once in the agent instance. */
export const FIXTURE_CREDENTIAL = { user: 'agent', password: 'fixture-only', realm: 'rbrowser agent fixture' } as const;

export interface AcceptanceContext {
  mcp: McpClient;
  /** `http://127.0.0.1:18770`: the project's environment `local`. */
  origin: string;
  /** `http://127.0.0.1:18771`: the environment `protected`, behind Basic auth. */
  guardedOrigin: string;
  /** The requests the guarded origin saw (whether each carried the credential, never it). */
  guardedRequests(): Seen[];
  /** The requests the open origin saw. */
  openRequests(): Seen[];
  /** The repository root. */
  root: string;
  /** The open project, as this runner reads it (tests/fixtures/agent-project). */
  project: string;
  /** This scenario's evidence folder (emptied before it runs). */
  out: string;
  /** A Windows path the app answered, as this runner reads it (`wslpath -u`). */
  local(windowsPath: string): string;
  log(line: string): void;
}

export interface Scenario {
  /** The job id: `RB-099-28`; also the evidence folder's name. */
  id: string;
  title: string;
  /** The acceptance criteria of the job file this scenario carries, in a few words each. */
  covers: string[];
  /** What a person still judges (look, feel, a step MCP cannot take): the owner's boxes. */
  ownerBoxes: string[];
  run(ctx: AcceptanceContext): Promise<ScenarioResult>;
}

/** A scenario's outcome and its evidence files (relative to its folder). */
export type ScenarioResult = Outcome & { files: string[] };

/** One image of a `screenshot` answer (crates/rbrowser/src/capture/tool.rs `ShotAnswer`). */
export interface Shot {
  view?: number;
  label: string;
  width: number;
  height: number;
  path?: string;
  error?: string;
  truncated?: boolean;
  /** A full page's height in CSS px at the breakpoint's height (RB-099-41). */
  pageHeight?: number;
  imagesPending?: boolean;
}

function isShot(value: unknown): value is Shot {
  if (typeof value !== 'object' || value === null) return false;
  const fields = value as Record<string, unknown>;
  return typeof fields.label === 'string' && typeof fields.width === 'number' && typeof fields.height === 'number';
}

/** The images of a `screenshot` answer: a list, or `{shots: [...]}` (the tool's answer), or `{views: [...]}`. */
export function shotsOf(value: unknown): Shot[] {
  const fields = typeof value === 'object' && value !== null ? (value as { shots?: unknown; views?: unknown }) : {};
  const list = Array.isArray(value)
    ? value
    : Array.isArray(fields.shots)
      ? fields.shots
      : Array.isArray(fields.views)
        ? fields.views
        : [];
  return list.filter(isShot);
}

/** One finding as the check tools answer it (the fields a report reads). */
export interface Finding {
  id?: string;
  rule?: string;
  severity?: string;
  message?: string;
  page?: string;
  plugin?: string;
}

/** The findings of a check answer: `{findings: [...]}` or a list. */
export function findingsOf(value: unknown): Finding[] {
  const list = Array.isArray(value)
    ? value
    : typeof value === 'object' && value !== null && Array.isArray((value as { findings?: unknown }).findings)
      ? ((value as { findings: unknown[] }).findings)
      : [];
  return list.filter((entry): entry is Finding => typeof entry === 'object' && entry !== null);
}

/** A file name for a view's label: letters, digits, `-` and `_` only. */
export function fileLabel(label: string): string {
  const plain = label.toLowerCase().replace(/[^a-z0-9_-]+/g, '-').replace(/^-+|-+$/g, '');
  return plain.length > 0 ? plain : 'view';
}
