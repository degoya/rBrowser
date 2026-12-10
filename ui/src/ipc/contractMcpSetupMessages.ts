// The MCP setup's messages of the contract test's typed literals (`contract.test.ts`,
// RB-091-09) and the saved scripts' list (RB-100-69), in a file of their own so the core list
// stays under the file-length limit.

import type { CoreToShell, ShellToCore } from './protocol';

export const mcpSetupShellMessages = [
  {
    type: 'mcpSetup',
    request: { op: 'write', requestId: 4, client: 'cursor', root: 'C:/work/shop', project: true, user: false },
  },
  { type: 'savedScripts', request: { op: 'watch', requestId: 5 } }, // RB-100-69
] satisfies ShellToCore[];

export const mcpSetupCoreMessages = [
  {
    type: 'mcpSetup',
    answer: {
      op: 'plan',
      requestId: 1,
      enabled: false,
      root: 'C:/work/shop',
      clients: [
        {
          client: 'cursor',
          project: {
            path: '.cursor/mcp.json',
            status: 'create',
            entry: '{\n  "type": "stdio",\n  "command": "C:\\\\Tools\\\\rBrowser\\\\rbrowser.exe",\n  "args": [\n    "mcp"\n  ]\n}',
            kept: 0,
          },
          userFile: {
            path: 'C:\\Users\\me\\.cursor\\mcp.json',
            status: 'add',
            entry: '{}',
            kept: 2,
          },
          note: 'mcp.setup.note.cursor',
        },
      ],
    },
  },
  {
    type: 'savedScripts', // RB-100-69
    answer: {
      requestId: 5,
      enabled: true,
      trusted: true,
      dir: '.rbrowser/scripts',
      scripts: [
        { name: 'broken', path: '.rbrowser/scripts/broken.js', state: 'invalid', reason: 'script.syntax: unexpected token (line 2)' },
        { name: 'navigate', path: '.rbrowser/scripts/navigate.js', state: 'conflict', tool: 'navigate' },
        { name: 'overflow_check', path: '.rbrowser/scripts/overflow_check.js', state: 'offered' },
      ],
    },
  },
] satisfies CoreToShell[];
