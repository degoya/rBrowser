// The saved scripts' list (RB-100-69), part of the shell UI <-> core protocol (`mcpSetup.ts`
// re-exports it for `protocol.ts`; rb-ipc `saved_scripts.rs`). From the pages window only:
// Settings > Security & Privacy, under `mcp.scripts.dir`. `watch` is answered with `ack`; the
// list follows as a `savedScripts` event with the request's `requestId`, and again whenever it
// changes, until `unwatch`. Never a script's description or schema; in a workspace nobody trusted
// not the reason a file is invalid.

/** Whether MCP offers a saved script as `script_<name>`, and why not. */
export type SavedScriptState = 'offered' | 'disabled' | 'untrusted' | 'invalid' | 'conflict';

export interface SavedScriptEntry {
  /** The file name without `.js`. */
  name: string;
  /** The file, relative to the project. */
  path: string;
  state: SavedScriptState;
  /** Why an invalid file is invalid (the parser's English); absent while untrusted. */
  reason?: string;
  /** The tool whose name a conflicting script has. */
  tool?: string;
}

export interface SavedScriptsList {
  requestId: number;
  /** `mcp.scripts.enabled`. */
  enabled: boolean;
  /** The workspace is trusted. */
  trusted: boolean;
  /** `mcp.scripts.dir`. */
  dir: string;
  /** `mcp.scripts.dir` is no folder inside `.rbrowser/scripts`: no script is read. */
  badDir?: boolean;
  scripts: SavedScriptEntry[];
}

export type SavedScriptsRequest = { op: 'watch'; requestId: number } | { op: 'unwatch'; requestId: number };

/** The shell's message. */
export type SavedScriptsShellMessage = { type: 'savedScripts'; request: SavedScriptsRequest };
/** The core's event. */
export type SavedScriptsCoreMessage = { type: 'savedScripts'; answer: SavedScriptsList };
