// The one stand-in core of the shell tests (RB-100-53): a transport that records every request,
// answers it through the test's `answer` (`ack` when that gives nothing) and pushes events to its
// listeners. The helpers of the single areas (`settings/test/fakeCore.ts`, `trust/testCore.ts`,
// `analyzer/testing.ts`, `firstrun/testing.ts`, `recorder/testing.ts`) build on it, so a change to
// the IPC protocol meets one transport. Test-only; nothing of the app imports it.

import { nextTick } from 'vue';
import { IpcClient } from '../ipc/client';
import type { CoreToShell, ShellToCore } from '../ipc/protocol';
import type { Transport } from '../ipc/transport';

/** How the fake answers one request: the reply, a promise of it, or `undefined` for `ack`. A
 * throw (or a rejected promise) is the request's failure. */
export type FakeAnswer = (message: ShellToCore) => CoreToShell | Promise<CoreToShell> | undefined;

/** A listener of the core's events. */
export type CoreListener = (message: CoreToShell) => void;

export interface FakeCore {
  /** A client over the transport, as the pages take it. */
  client: IpcClient;
  transport: Transport;
  /** Every request in the order it was sent. */
  sent: ShellToCore[];
  /** Whoever listens to the core's events right now. */
  listeners: Set<CoreListener>;
  /** Pushes an event to every listener. */
  emit(message: CoreToShell): void;
  /** Listens to the core's events, for a page that takes `subscribe` as a prop. */
  subscribe(listener: CoreListener): () => void;
}

export const ACK: CoreToShell = { type: 'ack' };

/** A core that records requests, answers each with `answer` (`ack` when it gives nothing) and
 * pushes events with `emit`. */
export function fakeCore(answer: FakeAnswer = () => undefined): FakeCore {
  const listeners = new Set<CoreListener>();
  const sent: ShellToCore[] = [];
  const subscribe = (listener: CoreListener): (() => void) => {
    listeners.add(listener);
    return () => listeners.delete(listener);
  };
  const transport: Transport = {
    async send(message) {
      sent.push(message);
      return (await answer(message)) ?? ACK;
    },
    subscribe,
  };
  const emit = (message: CoreToShell): void => listeners.forEach((listener) => listener(message));
  return { client: new IpcClient(transport), transport, sent, listeners, emit, subscribe };
}

/** Answers a request by its type; `ack` for any other. */
export function answersByType(answers: Partial<Record<ShellToCore['type'], CoreToShell>>): FakeAnswer {
  return (message) => answers[message.type];
}

/** Lets the fake core's promises, its `setTimeout(.., 0)` pushes and Vue's re-render settle. */
export async function settle(): Promise<void> {
  for (let i = 0; i < 10; i += 1) {
    await Promise.resolve();
  }
  await new Promise((resolve) => setTimeout(resolve, 0));
  for (let i = 0; i < 10; i += 1) {
    await Promise.resolve();
  }
  await nextTick();
}
