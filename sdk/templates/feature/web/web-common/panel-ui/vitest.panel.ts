// The Vitest configuration of a Nuxt UI panel's web package (RB-100-55): the panel's components
// compiled as its build compiles them (its vite.config.ts), in happy-dom, with panel-ui's test
// setup; the tests may read the plugin's files and the repository's fixtures from outside the
// package.

import { fileURLToPath } from 'node:url';
import type { UserConfig } from 'vite';
import { defineConfig, mergeConfig } from 'vitest/config';

export interface PanelTestOptions {
  /** Folders outside the package the tests read, relative to it (default the plugin's folder
   *  and the repository's root). */
  allow?: string[];
  /** The document's address, where a test needs a page's origin. */
  url?: string;
}

const SETUP = fileURLToPath(new URL('./src/test-setup.ts', import.meta.url));

/** The Vitest configuration of the panel built by `panel` (the package's vite.config.ts). */
export function panelTestConfig(panel: UserConfig, options: PanelTestOptions = {}): UserConfig {
  return mergeConfig(
    panel,
    defineConfig({
      server: { fs: { allow: options.allow ?? ['..', '../../..'] } },
      test: {
        environment: 'happy-dom',
        ...(options.url ? { environmentOptions: { happyDOM: { url: options.url } } } : {}),
        include: ['src/**/*.test.ts'],
        setupFiles: [SETUP],
      },
    }),
  );
}
