// The harness's own helpers only (lib/, and the acceptance runner's in acceptance/): the K cases
// and the acceptance scenarios need the Windows app (scripts/e2e-windows.sh,
// scripts/agent-instance.sh), and recorder/ is K12's Playwright project with tests of its own.
import { defineConfig } from 'vitest/config';

export default defineConfig({
  test: {
    include: ['lib/**/*.test.ts', 'acceptance/**/*.test.ts', '*.test.ts'],
    exclude: ['recorder/**', 'node_modules/**'],
  },
});
