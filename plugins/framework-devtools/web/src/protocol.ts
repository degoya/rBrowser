// What the page script, the panels and the core's main-world scripts agree on (RB-080-24): the
// DOM event names and the envelope of `agent/src/protocol.ts` (mirrored here: the plugin is a
// package of its own), and the relay over the plugin bridge, whose messages are at most 64 KiB
// of JSON - a React `operations` message for a large tree can be more, so a long text goes in
// numbered chunks the panel puts together again.

import { isObject } from '../../../web-common/src/is-object';

/** The frameworks whose DevTools rBrowser brings. */
export type Framework = 'vue' | 'react';
export const FRAMEWORKS: readonly Framework[] = ['vue', 'react'];

/** Main world -> page script: the probe's report, `detail` the JSON text of a `FrameworkReport`. */
export const FRAMEWORK_EVENT = '__rbrowser:framework';
/** Main world -> page script: a message of the framework's backend, `detail` JSON text. */
export const outEvent = (framework: Framework): string => `__rbrowser:${framework}-devtools-out`;
/** Page script -> main world: a message for the framework's backend, `detail` JSON text. */
export const inEvent = (framework: Framework): string => `__rbrowser:${framework}-devtools-in`;

/** What the probe found of a framework in a page. */
export interface FrameworkInfo {
  version?: string;
  /** rBrowser's hook is in the document. */
  hook: boolean;
  /** The framework registered with a hook. */
  devtools: boolean;
}

/** The probe's report. */
export interface FrameworkReport {
  vue?: FrameworkInfo;
  react?: FrameworkInfo;
}

/** A message between a backend and its panel. */
export type Envelope = { t: 'connect' } | { t: 'disconnect' } | { t: 'm'; d: unknown };

/** The longest text one relay message carries, in UTF-16 units: at most three UTF-8 bytes
 *  each, so a chunk stays well under the bridge's 64 KiB with its envelope. */
export const CHUNK_CHARS = 16_000;

// The limits of the relay (RB-100-35). The page under inspection is untrusted: it can dispatch
// the backends' events itself, as often and as long as it likes, so every stage has a fixed
// bound and drops what is over it.

/** The longest backend message the page script relays, in UTF-16 units (4 Mi): far above a
 *  React `operations` or Vue inspector-tree message of a large app, and it keeps what the panel
 *  puts together and parses at a few MiB. A longer one is dropped before it is chunked. */
export const MAX_RELAY_CHARS = 4 * 1024 * 1024;
/** The most chunks of one message: what `MAX_RELAY_CHARS` needs (263); `isRelay` refuses more,
 *  so a forged count cannot make the panel reserve a huge array. */
export const MAX_CHUNKS = Math.ceil(MAX_RELAY_CHARS / CHUNK_CHARS);
/** The longest probe report the page script relays: a valid one is two frameworks of two
 *  booleans and a version of at most 64 characters (`agent/src/framework/report.ts`), well
 *  under 300 characters. */
export const MAX_PROBE_CHARS = 1024;
/** The most messages the panel puts together at once (the bound before RB-100-35). */
export const MAX_WAITING = 32;
/** What the panel holds at most of messages still being put together, in bytes of their
 *  pieces (two per UTF-16 unit, as a JS string keeps them): two messages of the most chunks
 *  `isRelay` lets through, about 16 MB - so one message always completes while the next one
 *  starts. */
export const REASSEMBLY_BUDGET_BYTES = 2 * 2 * MAX_CHUNKS * CHUNK_CHARS;

/** A message over the plugin bridge, page script -> panel: a backend's envelope as JSON text
 *  (`text` alone, or chunk `i` of `n` of message `id`), or the probe's report (`probe`). */
export interface Relay {
  framework: Framework | 'probe';
  text: string;
  id?: number;
  i?: number;
  n?: number;
}

/** A message over the plugin bridge, panel -> page script (the component's post). */
export interface Post {
  framework: Framework;
  envelope: Envelope;
}

export function isFramework(value: unknown): value is Framework {
  return value === 'vue' || value === 'react';
}


/** Whether `value` is an envelope a backend or panel may send. */
export function isEnvelope(value: unknown): value is Envelope {
  if (!isObject(value)) return false;
  if (value.t === 'connect' || value.t === 'disconnect') return true;
  return value.t === 'm' && 'd' in value && value.d !== undefined;
}

/** Whether `value` is a relay message; a chunk within the limits: at most `MAX_CHUNKS` pieces
 *  of at most `CHUNK_CHARS` units each, as `relays` cuts them. */
export function isRelay(value: unknown): value is Relay {
  if (!isObject(value) || typeof value.text !== 'string') return false;
  if (!isFramework(value.framework) && value.framework !== 'probe') return false;
  if (value.id === undefined) return value.i === undefined && value.n === undefined;
  return (
    typeof value.id === 'number' &&
    typeof value.i === 'number' &&
    typeof value.n === 'number' &&
    Number.isInteger(value.i) &&
    Number.isInteger(value.n) &&
    value.n >= 1 &&
    value.n <= MAX_CHUNKS &&
    value.i >= 0 &&
    value.i < value.n &&
    value.text.length <= CHUNK_CHARS
  );
}

/** Whether `value` is a post of the component. */
export function isPost(value: unknown): value is Post {
  return isObject(value) && isFramework(value.framework) && isEnvelope(value.envelope);
}

/** `text` in pieces of at most `max` units; one piece for a short text, none for an empty one. */
export function chunks(text: string, max = CHUNK_CHARS): string[] {
  const pieces: string[] = [];
  for (let at = 0; at < text.length; at += max) pieces.push(text.slice(at, at + max));
  return pieces;
}

/** The relay messages for one backend message `text` of `framework`: whole, or chunked under
 *  `id`. */
export function relays(framework: Framework, text: string, id: number, max = CHUNK_CHARS): Relay[] {
  const pieces = chunks(text, max);
  if (pieces.length <= 1) return [{ framework, text }];
  return pieces.map((piece, i) => ({ framework, text: piece, id, i, n: pieces.length }));
}

/** The bytes a piece takes in memory: two per UTF-16 unit. */
const bytesOf = (piece: string | undefined): number => (piece === undefined ? 0 : piece.length * 2);

interface Waiting {
  pieces: (string | undefined)[];
  bytes: number;
}

/** Puts chunked relay messages together again, per message id. A whole message passes through;
 *  a chunk completes its message once every piece arrived, in any order. At most `limit`
 *  messages wait at once and their pieces take at most `budget` bytes; the oldest message is
 *  dropped for room, and a message that alone does not fit is dropped itself. */
export class Reassembler {
  private readonly waiting = new Map<number, Waiting>();
  private readonly limit: number;
  private readonly budget: number;
  private held = 0;

  constructor(limit = MAX_WAITING, budget = REASSEMBLY_BUDGET_BYTES) {
    this.limit = limit;
    this.budget = budget;
  }

  /** The bytes the waiting pieces take. */
  get heldBytes(): number {
    return this.held;
  }

  /** The complete text, or null while pieces are missing. */
  take(relay: Relay): string | null {
    if (relay.id === undefined || relay.i === undefined || relay.n === undefined) return relay.text;
    let entry = this.waiting.get(relay.id);
    if (!entry) {
      if (this.waiting.size >= this.limit) this.dropOldest(relay.id);
      entry = { pieces: new Array<string | undefined>(relay.n).fill(undefined), bytes: 0 };
      this.waiting.set(relay.id, entry);
    }
    if (entry.pieces.length !== relay.n) return null;
    const grows = bytesOf(relay.text) - bytesOf(entry.pieces[relay.i]);
    // Room for the piece: the oldest other messages go first, this one when it alone is too big.
    while (this.held + grows > this.budget) {
      if (!this.dropOldest(relay.id)) {
        this.drop(relay.id);
        return null;
      }
    }
    entry.pieces[relay.i] = relay.text;
    entry.bytes += grows;
    this.held += grows;
    if (entry.pieces.some((piece) => piece === undefined)) return null;
    this.drop(relay.id);
    return entry.pieces.join('');
  }

  /** Drops the oldest waiting message but `keep`; false when there is none. */
  private dropOldest(keep: number): boolean {
    for (const id of this.waiting.keys()) {
      if (id === keep) continue;
      this.drop(id);
      return true;
    }
    return false;
  }

  private drop(id: number): void {
    const entry = this.waiting.get(id);
    if (!entry) return;
    this.held -= entry.bytes;
    this.waiting.delete(id);
  }
}
