// What the report notes for the criteria whose way depends on the mode (K6's watcher, K7's MCP
// way): from WSL, natively on Windows, or the Linux build on its own machine (RB-097-05), where
// no WSL part runs at all.

import type { Mode } from './args.ts';

const WATCHER: Record<Mode, string> = {
  wsl: 'the project lives in WSL (rbrowser-wsl watcher)',
  native: '--native: the project lives on Windows (local watcher)',
  linux: 'Linux: the project on the local disk (native inotify watcher, no rbrowser-wsl)',
};

const MCP: Record<Mode, string> = {
  wsl: 'MCP through rbrowser.com mcp from WSL (stdio over the interop)',
  native: '--native: rbrowser.com mcp on Windows directly',
  linux: 'Linux: rbrowser mcp on this machine (no WSL forwarding)',
};

/** K6: which file watcher the save went through. */
export function watcherNote(mode: Mode): string {
  return WATCHER[mode];
}

/** K7: which way the MCP client reached the app. */
export function mcpNote(mode: Mode): string {
  return MCP[mode];
}
