// The steps the scenarios share (RB-099-33): load a page of the agent project in every view, take
// full-page shots and keep their PNGs, run a check and keep its findings. Each MCP call is the
// one an agent makes by hand; `evaluate` is never used - the agent instance leaves
// mcp.allowEvaluate off, as a person's install does.

import { existsSync } from 'node:fs';

import { measure, skipped } from '../lib/case.ts';
import type { Measurement } from '../lib/report.ts';
import { copyInto, writeJson } from './evidence.ts';
import { fileLabel, shotsOf } from './scenario.ts';
import type { AcceptanceContext, ScenarioResult, Shot } from './scenario.ts';

/** A full page may take a while: the pre-pass, the sections, three views. */
export const SHOT_TIMEOUT_MS = 180_000;
const NAVIGATE_TIMEOUT_MS = 60_000;

/** `navigate` with `target: all`; throws when a view failed to load it. */
export async function loadEverywhere(ctx: AcceptanceContext, url: string): Promise<void> {
  ctx.log(`navigate ${url}`);
  const answer = await ctx.mcp.value<{ settled?: boolean; failed?: unknown[] }>(
    'navigate',
    { url, target: 'all' },
    NAVIGATE_TIMEOUT_MS,
  );
  if (Array.isArray(answer.failed) && answer.failed.length > 0) {
    throw new Error(`navigate ${url}: ${answer.failed.length} view(s) failed`);
  }
}

/** The shots and the files they were copied to (relative to the evidence folder). */
export interface Kept {
  shots: Shot[];
  files: string[];
}

/** Full-page shots of every view, saved by rBrowser and copied into the evidence folder. */
export async function fullPageShots(ctx: AcceptanceContext, prefix: string): Promise<Kept> {
  const answer = await ctx.mcp.call('screenshot', { target: 'all', mode: 'fullPage', save: true }, SHOT_TIMEOUT_MS);
  if (answer.isError) throw new Error(`screenshot: ${answer.text.slice(0, 300)}`);
  const shots = shotsOf(answer.value);
  const files = [writeJson(ctx.out, `${prefix}-screenshot.json`, answer.value)];
  for (const shot of shots) {
    if (shot.path === undefined) continue;
    const source = ctx.local(shot.path);
    if (!existsSync(source)) {
      ctx.log(`${shot.label}: ${shot.path} is not readable here`);
      continue;
    }
    files.push(copyInto(ctx.out, source, `${prefix}-${fileLabel(shot.label)}.png`));
  }
  return { shots, files };
}

/** Per shot: an image came, and its pre-pass did not run out of its deadline. */
export function shotMeasurements(shots: readonly Shot[]): Measurement[] {
  const measurements = [measure('shots', shots.length, '>= 1 (one per view)', shots.length > 0)];
  for (const shot of shots) {
    const image = shot.error === undefined && shot.width > 0 && shot.height > 0;
    measurements.push(measure(`${shot.label}: image`, image ? `${shot.width}x${shot.height}` : (shot.error ?? 'none'), 'a PNG', image));
    const pending = shot.imagesPending === true;
    measurements.push(measure(`${shot.label}: imagesPending`, pending, '= false', !pending));
  }
  return measurements;
}

/** How far a full page's CSS height may lie from the page's height (RB-099-41). */
export const PAGE_END_TOLERANCE = 0.02;

/** The CSS width of each view by id (`views_list`), to read a shot's height in CSS px. */
export async function viewWidths(ctx: AcceptanceContext): Promise<Map<number, number>> {
  const views = await ctx.mcp.value<unknown>('views_list');
  const list = Array.isArray(views) ? (views as { id?: unknown; width?: unknown }[]) : [];
  const widths = new Map<number, number>();
  for (const view of list) {
    if (typeof view.id === 'number' && typeof view.width === 'number' && view.width > 0) widths.set(view.id, view.width);
  }
  return widths;
}

/**
 * Per shot: the image reaches the page's end (RB-099-41). Its CSS height is its height over its
 * pixel ratio (its width over the view's CSS width), held within {@link PAGE_END_TOLERANCE} of
 * `pageHeight`, the page's height rBrowser measured at the breakpoint's height before the shot -
 * an image of a viewport stretched to the page, or cut short, fails it.
 */
export function pageEndMeasurements(shots: readonly Shot[], widths: ReadonlyMap<number, number>): Measurement[] {
  const threshold = `within ${PAGE_END_TOLERANCE * 100} % of pageHeight, not cut`;
  return shots.map((shot) => {
    const name = `${shot.label}: reaches the page end`;
    if (shot.error !== undefined || shot.width <= 0 || shot.height <= 0) return measure(name, shot.error ?? 'no image', threshold, false);
    const page = shot.pageHeight;
    if (page === undefined || page <= 0) return measure(name, 'no pageHeight', threshold, false);
    if (shot.truncated === true) return measure(name, `cut at ${shot.height} of ${page} CSS px`, threshold, false);
    const cssWidth = shot.view === undefined ? undefined : widths.get(shot.view);
    if (cssWidth === undefined) return measure(name, 'no view width', threshold, false);
    const css = Math.round((shot.height * cssWidth) / shot.width);
    const ok = Math.abs(css - page) <= page * PAGE_END_TOLERANCE;
    return measure(name, `${css} of ${page} CSS px`, threshold, ok);
  });
}

/**
 * The plugins' http refusal of a non-public address (crates/rbrowser/src/plugins/services/http.rs
 * `AddressRefused`): the project's own local origins are reachable only once its workspace is
 * trusted (`local_origins`), and --dev-mcp grants no trust.
 */
export const ADDRESS_REFUSED = /the address is not public/i;

/** The one-time owner step a plugin scenario needs. */
export const TRUST_STEP =
  'needs workspace trust (owner step): trust tests/fixtures/agent-project once in the agent instance; scripts/agent-instance.sh keeps it';

/** Whether the open project's workspace is trusted (`project_info`). */
export async function workspaceTrusted(ctx: AcceptanceContext): Promise<boolean> {
  const info = await ctx.mcp.value<{ trusted?: unknown }>('project_info');
  return info.trusted === true;
}

/** A scenario that cannot run before the owner's step: skipped with that step, not failed. */
export function needsTrust(files: string[], detail?: string): ScenarioResult {
  return { ...skipped(detail === undefined ? TRUST_STEP : `${TRUST_STEP} (${detail})`), files };
}
