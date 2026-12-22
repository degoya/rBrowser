// What waits over unsaved edits for the person's word (RB-100-73): `replace` runs `go` at once
// when `edited` says there is nothing to lose, else keeps it in `waiting` for `ReplaceQuestion`,
// whose answer goes to `answer`. The latest choice wins: another one takes the place of the one
// waiting.
import { shallowRef } from 'vue';

export function createReplacing(edited: () => boolean) {
  /** What would take the edits' place - its name, `null` for something new - and how. */
  const waiting = shallowRef<{ name: string | null; go: () => void } | null>(null);

  function replace(name: string | null, go: () => void): void {
    waiting.value = null;
    if (edited()) waiting.value = { name, go };
    else go();
  }

  function answer(yes: boolean): void {
    const asked = waiting.value;
    waiting.value = null;
    if (yes) asked?.go();
  }

  return { waiting, replace, answer };
}
