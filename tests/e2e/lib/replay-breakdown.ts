// K11's breakdown of the Firefox replay (RB-100-32): the app's timing counters (MCP `app_perf`)
// per event kind (`firefox.replay.<kind>`) and step (`firefox.replay.step.<step>`), so one run
// names the expensive event. `sync.replay.firefox` runs from the hub's routing and holds the
// wait in the view's queue too: far above every kind's own time, the queue grew - the events
// came faster than one replay took - rather than one event being slow.

export interface CounterSummary {
  name?: string;
  count?: number;
  p50Ms?: number;
  p95Ms?: number;
  maxMs?: number;
}

const KIND_PREFIX = 'firefox.replay.';
const STEP_PREFIX = 'firefox.replay.step.';
const ROUTED = 'sync.replay.firefox';

const figure = (value: number | undefined): string => (typeof value === 'number' ? value.toFixed(1) : '?');

const line = (label: string, counter: CounterSummary): string =>
  `${label} ${counter.count ?? 0}x ${figure(counter.p50Ms)}/${figure(counter.p95Ms)}/${figure(counter.maxMs)}`;

/** The report's lines for the Firefox counters in `counters`; none without a Firefox replay. */
export function firefoxBreakdown(counters: readonly CounterSummary[]): string[] {
  const named = counters.filter((counter): counter is CounterSummary & { name: string } => typeof counter.name === 'string');
  const kinds = named.filter((counter) => counter.name.startsWith(KIND_PREFIX) && !counter.name.startsWith(STEP_PREFIX));
  const steps = named.filter((counter) => counter.name.startsWith(STEP_PREFIX));
  if (kinds.length === 0) return [];
  const lines = [
    `Firefox replay by kind (count, p50/p95/max ms): ${kinds.map((counter) => line(counter.name.slice(KIND_PREFIX.length), counter)).join('; ')}`,
  ];
  if (steps.length > 0) {
    lines.push(`Firefox replay by step (count, p50/p95/max ms): ${steps.map((counter) => line(counter.name.slice(STEP_PREFIX.length), counter)).join('; ')}`);
  }
  const slowest = kinds.reduce((worst, counter) => ((counter.p95Ms ?? 0) > (worst.p95Ms ?? 0) ? counter : worst));
  const slowestP95 = slowest.p95Ms ?? 0;
  lines.push(`slowest Firefox event at p95: ${slowest.name.slice(KIND_PREFIX.length)} (${figure(slowest.p95Ms)} ms)`);
  const routed = named.find((counter) => counter.name === ROUTED)?.p95Ms;
  if (typeof routed === 'number') {
    const queued = routed > 2 * slowestP95;
    lines.push(
      `${ROUTED} p95 ${figure(routed)} ms from the routing against ${figure(slowestP95)} ms in the view: ${
        queued ? "the view's queue grew (the events came faster than they replayed)" : 'no queue to speak of'
      }`,
    );
  }
  return lines;
}
