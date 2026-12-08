import { describe, expect, it } from 'vitest';

import { mcpNote, watcherNote } from './notes.ts';

describe('the notes of the mode-dependent criteria', () => {
  it('says which watcher K6 met', () => {
    expect(watcherNote('wsl')).toBe('the project lives in WSL (rbrowser-wsl watcher)');
    expect(watcherNote('native')).toBe('--native: the project lives on Windows (local watcher)');
    expect(watcherNote('linux')).toBe('Linux: the project on the local disk (native inotify watcher, no rbrowser-wsl)');
  });

  it('says which MCP way K7 took', () => {
    expect(mcpNote('wsl')).toBe('MCP through rbrowser.com mcp from WSL (stdio over the interop)');
    expect(mcpNote('native')).toBe('--native: rbrowser.com mcp on Windows directly');
    expect(mcpNote('linux')).toBe('Linux: rbrowser mcp on this machine (no WSL forwarding)');
  });
});
