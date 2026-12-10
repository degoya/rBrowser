// The saved scripts' list of MCP code mode (RB-100-69), as Settings > Security & Privacy watches
// it under `mcp.scripts.dir`: `watch` with a number of its own (acknowledged), then every list
// the core sends for that number - at once and again whenever it changes - until `stop`, which
// sends `unwatch`. The page never asks for a list by itself; the core looks at the folder. The
// core ends a watch nobody renewed after its lease, so the page sends `watch` again every
// `RENEW_MS` while it stays open.

import type { IpcClient } from '../ipc/client';
import type { SavedScriptsList } from '../ipc/protocol';

/**
 * How often an open watch is sent again: a third of the core's lease (`WATCH_LEASE`, 15 minutes,
 * `crates/rbrowser/src/mcp/saved_list.rs`), so one lost renewal still leaves the watch running.
 */
export const RENEW_MS = 5 * 60 * 1000;

export interface SavedScriptsWatch {
  /** Settles when the core took the watch; rejects when it refused it. */
  started: Promise<void>;
  /** Ends the watch: no more lists, no more renewals, and the core stops looking. */
  stop(): void;
}

/** The numbers of every watch, so two pages never take each other's lists. */
let nextId = 0;

export function watchSavedScripts(client: IpcClient, onList: (list: SavedScriptsList) => void): SavedScriptsWatch {
  nextId += 1;
  const requestId = nextId;
  let stopped = false;
  const off = client.on((message) => {
    if (stopped || message.type !== 'savedScripts' || message.answer.requestId !== requestId) return;
    onList(message.answer);
  });
  const watch = () => client.request({ type: 'savedScripts', request: { op: 'watch', requestId } });
  const started = watch().then(() => undefined);
  // A renewal the core refuses is not fatal: the next one tries again within the lease.
  const renewal = setInterval(() => {
    watch().catch(() => undefined);
  }, RENEW_MS);
  return {
    started,
    stop() {
      if (stopped) return;
      stopped = true;
      clearInterval(renewal);
      off();
      client.request({ type: 'savedScripts', request: { op: 'unwatch', requestId } }).catch(() => undefined);
    },
  };
}
