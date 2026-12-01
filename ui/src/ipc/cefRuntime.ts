// A person's own CEF runtime (RB-100-11) on Windows x64, macOS and Linux x64, mirror of rb-ipc
// `cef_runtime.rs`; kept beside `protocol.ts`, which re-exports its types. Settings > Engines >
// Chromium asks `getCefRuntime` for the runtime that runs, the setting's folder, why it cannot
// start or the SHA-256 of its library, and whether that is confirmed (the confirmation itself
// binds every file of the runtime, by path and SHA-256); the person confirms with `confirmCefRuntime`, naming the folder
// and the SHA-256 the window showed. Both are answered with `cefRuntime`, from the pages window
// only - never MCP.

/** Which CEF runtime runs. */
export type CefRuntimeKind = 'bundled' | 'own';

/** Why the setting's folder cannot start: a text key and its arguments. */
export interface CefRuntimeProblem {
  key: string;
  args?: Record<string, string>;
}

/** What the settings show about the own CEF runtime. */
export interface CefRuntimeState {
  /** Whether this program can start an own runtime (Windows x64 from `rbrowser.exe`, macOS, Linux x64). */
  supported: boolean;
  /** The CEF version this rBrowser is built for. */
  expected: string;
  running: CefRuntimeKind;
  /** The distribution folder of the own runtime that runs. */
  runningPath?: string;
  /** The folder the setting names; absent when empty. */
  path?: string;
  problem?: CefRuntimeProblem;
  /** The SHA-256 of the folder's CEF library, lower-case hex. */
  sha256?: string;
  confirmed: boolean;
}

/** Both answered with `cefRuntime`. */
export type CefRuntimeShellMessage =
  | { type: 'getCefRuntime' }
  | { type: 'confirmCefRuntime'; path: string; sha256: string };

export type CefRuntimeCoreMessage = { type: 'cefRuntime' } & CefRuntimeState;

/** How long a change of the folder rests before the settings ask the core to check it. */
export const CEF_RUNTIME_RECHECK_MS = 300;
