// The own CEF runtime's messages of the contract test's typed literals (`contract.test.ts`,
// RB-100-11), in a file of its own so the core list stays under the file-length limit.

import type { CoreToShell, ShellToCore } from './protocol';

export const cefRuntimeShellMessages = [
  { type: 'getCefRuntime' },
  { type: 'confirmCefRuntime', path: 'C:/cef/cef_binary_158.0.6_windows64', sha256: 'ab01' },
] satisfies ShellToCore[];

export const cefRuntimeCoreMessages = [
  {
    type: 'cefRuntime',
    supported: true,
    expected: '158.0.6+g23f1736+chromium-158.0.8127.89',
    running: 'bundled',
    path: 'C:/cef/cef_binary_158.0.6_windows64',
    problem: {
      key: 'cefruntime.problem.version',
      args: { expected: '158.0.6+g23f1736+chromium-158.0.8127.89', found: '157.0.1', path: 'C:/cef/cef_binary_158.0.6_windows64' },
    },
    confirmed: false,
  },
] satisfies CoreToShell[];
