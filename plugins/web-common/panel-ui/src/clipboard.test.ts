import { afterEach, describe, expect, it, vi } from 'vitest';
import { copyText } from './clipboard';

function clipboard(writeText: (text: string) => Promise<void>, execCommand: () => boolean): void {
  Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
  Object.defineProperty(document, 'execCommand', { value: execCommand, configurable: true });
}

afterEach(() => {
  vi.restoreAllMocks();
});

describe('copying text in a panel (RB-100-45)', () => {
  it('writes with the async clipboard where the frame may', async () => {
    const writeText = vi.fn().mockResolvedValue(undefined);
    const execCommand = vi.fn(() => true);
    clipboard(writeText, execCommand);
    expect(await copyText('curl https://x/')).toBe(true);
    expect(writeText).toHaveBeenCalledWith('curl https://x/');
    expect(execCommand).not.toHaveBeenCalled();
  });

  it('falls back to the old way on a hidden field and leaves no field behind', async () => {
    let selected = '';
    const execCommand = vi.fn(() => {
      selected = (document.activeElement as HTMLTextAreaElement | null)?.value ?? document.querySelector('textarea')?.value ?? '';
      return true;
    });
    clipboard(vi.fn().mockRejectedValue(new Error('denied')), execCommand);
    expect(await copyText('a value')).toBe(true);
    expect(execCommand).toHaveBeenCalledWith('copy');
    expect(selected).toBe('a value');
    expect(document.querySelector('textarea')).toBeNull();
  });

  it('says false when neither way copies, also when the old way throws', async () => {
    clipboard(vi.fn().mockRejectedValue(new Error('denied')), () => false);
    expect(await copyText('x')).toBe(false);
    clipboard(vi.fn().mockRejectedValue(new Error('denied')), () => {
      throw new Error('not supported');
    });
    expect(await copyText('x')).toBe(false);
    expect(document.querySelector('textarea')).toBeNull();
  });
});
