// A shell page without the core (RB-100-20): without CEF's message router (`window.cefQuery`) a
// production page falls back to a transport that fails every request (`bootstrap.ts`), and every
// button did nothing without a word. The page shows the state above its own content, and the
// console - which the app writes to its log (`cef_app/console.rs`) - gets one line, so a
// diagnostics ZIP shows it too.

import { h, type Component } from 'vue';
import CoreUnreachable from './CoreUnreachable.vue';

/** `page` with the state of a missing core above it. */
export function withCoreUnreachable(page: Component): Component {
  return {
    name: 'CoreUnreachableShell',
    render: () => [h(page), h(CoreUnreachable)],
  };
}

/** The line in the app's log. */
export function reportNoCore(log: Pick<Console, 'error'> = console): void {
  log.error(
    'rBrowser shell: the core is not reachable (window.cefQuery is missing); every request of this page fails',
  );
}
