// What every bar over the toolbar strip does besides its own fields (RB-100-48): it hears the
// core's messages while it is mounted (a `uiCommand`, a question of the core), takes the focus
// when it opens and gives it back to its opener when it is closed on purpose - Escape, Cancel or
// done (`returnFocus.ts`, RB-090-23, design.md section 7). A bar closed because the focus left it
// leaves the focus where the reader put it. The frame itself is `CommandBar.vue`.

import { nextTick, onScopeDispose } from 'vue';
import type { CoreToShell } from '../ipc/protocol';
import { returnFocus } from '../focus/returnFocus';
import { windowEvents, type Subscribe } from '../whichkey/whichkey';

export interface CommandBarFocus {
  /** The bar opens: notes the opener (the first, while one is noted) and runs `focus` once the
   * bar is rendered. */
  capture: (focus: () => void) => void;
  /** The bar was closed on purpose: the focus goes back to the opener if it still stands. */
  release: () => void;
  /** The bar closed because the focus left it: the opener is dropped, the focus stays. */
  forget: () => void;
}

/** Subscribes `listener` to the core's messages for the current scope; the window's events
 * when `subscribe` is absent. */
export function useCommandBar(
  subscribe: Subscribe | undefined,
  listener: (message: CoreToShell) => void,
  doc: Document = document,
): CommandBarFocus {
  const opener = returnFocus(doc);
  onScopeDispose((subscribe ?? windowEvents)(listener));
  return {
    capture(focus) {
      opener.remember();
      void nextTick(focus);
    },
    release: () => opener.restore(),
    forget: () => opener.forget(),
  };
}
