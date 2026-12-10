// The shell's one way to the clipboard (RB-100-48): the text goes as plain text, and the one
// feedback says which text is there or that the copy failed.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { effectScope } from 'vue';
import { clipboardOr, useCopy } from './useCopy';

afterEach(() => {
  vi.useRealTimers();
  vi.unstubAllGlobals();
});

function writer(fails = false) {
  return {
    writeText: vi.fn(async (_text: string) => {
      if (fails) {
        throw new Error('Document is not focused');
      }
    }),
  };
}

describe('useCopy', () => {
  it('writes the text and names what is on the clipboard by its key', async () => {
    const clipboard = writer();
    const { copy, copied, failed } = useCopy({ clipboard: () => clipboard });
    expect(copied.value).toBeNull();
    expect(await copy('npx rbrowser mcp', 'line-1')).toBe(true);
    expect(clipboard.writeText).toHaveBeenCalledWith('npx rbrowser mcp');
    expect(copied.value).toBe('line-1');
    expect(failed.value).toBe(false);
  });

  it('takes the text as its key when none is given', async () => {
    const { copy, copied } = useCopy({ clipboard: () => writer() });
    await copy('settings.key');
    expect(copied.value).toBe('settings.key');
  });

  it('says a refused copy failed and forgets the earlier one', async () => {
    let fails = false;
    const { copy, copied, failed } = useCopy({ clipboard: () => writer(fails) });
    await copy('first');
    fails = true;
    expect(await copy('second')).toBe(false);
    expect(copied.value).toBeNull();
    expect(failed.value).toBe(true);
  });

  it('starts over on reset', async () => {
    const { copy, copied, failed, reset } = useCopy({ clipboard: () => writer(true) });
    await copy('x');
    reset();
    expect(copied.value).toBeNull();
    expect(failed.value).toBe(false);
  });

  it('uses the browser clipboard when none is given, read at the click', async () => {
    const { copy } = useCopy();
    const clipboard = writer();
    vi.stubGlobal('navigator', { ...navigator, clipboard });
    await copy('late');
    expect(clipboard.writeText).toHaveBeenCalledWith('late');
  });

  it('falls back to the browser clipboard when the given one is absent', () => {
    const clipboard = writer();
    vi.stubGlobal('navigator', { ...navigator, clipboard });
    expect(clipboardOr(undefined)).toBe(clipboard);
    const own = writer();
    expect(clipboardOr(own)).toBe(own);
  });

  it('clears the feedback after `clearAfter`, counted from the last copy', async () => {
    vi.useFakeTimers();
    const scope = effectScope();
    const copy = scope.run(() => useCopy({ clipboard: () => writer(), clearAfter: 2000 }));
    await copy?.copy('a');
    await vi.advanceTimersByTimeAsync(1500);
    await copy?.copy('b');
    await vi.advanceTimersByTimeAsync(1500);
    expect(copy?.copied.value).toBe('b');
    await vi.advanceTimersByTimeAsync(500);
    expect(copy?.copied.value).toBeNull();
    scope.stop();
  });

  it('drops a pending clear when its scope ends', async () => {
    vi.useFakeTimers();
    const scope = effectScope();
    const copy = scope.run(() => useCopy({ clipboard: () => writer(), clearAfter: 2000 }));
    await copy?.copy('a');
    scope.stop();
    expect(vi.getTimerCount()).toBe(0);
  });
});
