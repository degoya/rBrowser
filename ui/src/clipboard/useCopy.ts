// The shell's one way to the clipboard (RB-100-48). Only the document the person clicked may
// write it - the core has none - so every "Copy" of the shell and its pages goes through here:
// the text as plain text (design.md 5.8), and one feedback, `copied` (the key of the text that is
// there) or `failed`. A component says it its own way - a check on the button, a line beside it.
// A test hands its own clipboard in; the browser's is read at the click.

import { getCurrentScope, onScopeDispose, readonly, ref, type Ref } from 'vue';

/** What a copy needs of a clipboard. */
export type ClipboardWriter = Pick<Clipboard, 'writeText'>;

/** `given`, else the browser's clipboard. */
export function clipboardOr(given: ClipboardWriter | undefined): ClipboardWriter {
  return given ?? navigator.clipboard;
}

export interface CopyOptions {
  /** The clipboard written, asked at each copy; the browser's when it answers `undefined`. */
  clipboard?: () => ClipboardWriter | undefined;
  /** Milliseconds after the last copy when the feedback is cleared; kept until `reset` without. */
  clearAfter?: number;
}

export interface Copy {
  /** The key of the text the last copy put on the clipboard; `null` before, after a failure and
   * after `reset`. */
  copied: Readonly<Ref<string | null>>;
  /** The last copy was refused. */
  failed: Readonly<Ref<boolean>>;
  /** Puts `text` on the clipboard under `key` (the text itself when absent); `true` when it is there. */
  copy: (text: string, key?: string) => Promise<boolean>;
  /** Clears the feedback. */
  reset: () => void;
}

export function useCopy(options: CopyOptions = {}): Copy {
  const copied = ref<string | null>(null);
  const failed = ref(false);
  let timer: ReturnType<typeof setTimeout> | undefined;

  function reset(): void {
    clearTimeout(timer);
    timer = undefined;
    copied.value = null;
    failed.value = false;
  }

  async function copy(text: string, key: string = text): Promise<boolean> {
    try {
      await clipboardOr(options.clipboard?.()).writeText(text);
    } catch {
      reset();
      failed.value = true;
      return false;
    }
    reset();
    copied.value = key;
    if (options.clearAfter !== undefined) {
      timer = setTimeout(reset, options.clearAfter);
    }
    return true;
  }

  if (getCurrentScope() !== undefined) {
    onScopeDispose(() => clearTimeout(timer));
  }
  return { copied: readonly(copied), failed: readonly(failed), copy, reset };
}
