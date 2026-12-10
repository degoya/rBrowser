import { afterEach, describe, expect, it, vi } from 'vitest';
import type { SavedScriptsList, ShellToCore } from '../ipc/protocol';
import { fakeCore, settle } from '../test/fakeCore';
import { RENEW_MS, watchSavedScripts } from './scriptsWatch';

const list = (requestId: number, names: string[]): SavedScriptsList => ({
  requestId,
  enabled: true,
  trusted: true,
  dir: '.rbrowser/scripts',
  scripts: names.map((name) => ({ name, path: `.rbrowser/scripts/${name}.js`, state: 'offered' })),
});

const requests = (sent: ShellToCore[]) =>
  sent.flatMap((message) => (message.type === 'savedScripts' ? [message.request] : []));

let stops: (() => void)[] = [];
afterEach(() => {
  stops.forEach((stop) => stop());
  stops = [];
  vi.useRealTimers();
});

describe('the saved scripts watch', () => {
  it('watches with a number, takes only its own lists and unwatches when stopped', async () => {
    const fake = fakeCore();
    const seen: string[][] = [];
    const watch = watchSavedScripts(fake.client, (answer) => seen.push(answer.scripts.map((entry) => entry.name)));
    await watch.started;
    const [first] = requests(fake.sent);
    expect(first?.op).toBe('watch');
    const id = first?.requestId ?? -1;
    fake.emit({ type: 'savedScripts', answer: list(id, ['a']) });
    fake.emit({ type: 'savedScripts', answer: list(id + 1000, ['other']) });
    fake.emit({ type: 'savedScripts', answer: list(id, ['a', 'b']) });
    expect(seen).toEqual([['a'], ['a', 'b']]);
    watch.stop();
    await settle();
    expect(requests(fake.sent).at(-1)).toEqual({ op: 'unwatch', requestId: id });
    fake.emit({ type: 'savedScripts', answer: list(id, ['late']) });
    expect(seen).toHaveLength(2);
  });

  it('gives two watches two numbers', async () => {
    const fake = fakeCore();
    const one = watchSavedScripts(fake.client, () => undefined);
    const two = watchSavedScripts(fake.client, () => undefined);
    stops.push(one.stop, two.stop);
    await Promise.all([one.started, two.started]);
    const ids = requests(fake.sent).map((request) => request.requestId);
    expect(new Set(ids).size).toBe(2);
  });

  it('fails its start when the core refuses the watch', async () => {
    const fake = fakeCore(() => {
      throw new Error('refused');
    });
    const watch = watchSavedScripts(fake.client, () => undefined);
    stops.push(watch.stop);
    await expect(watch.started).rejects.toThrow('refused');
  });

  it('renews its watch well inside the core lease and stops renewing when stopped', async () => {
    vi.useFakeTimers();
    const fake = fakeCore();
    const watch = watchSavedScripts(fake.client, () => undefined);
    await vi.advanceTimersByTimeAsync(0);
    const id = requests(fake.sent)[0]?.requestId ?? -1;
    // The core ends a watch after 15 minutes without a new one: a renewal comes in a third of it.
    expect(RENEW_MS).toBeLessThanOrEqual(5 * 60 * 1000);
    await vi.advanceTimersByTimeAsync(RENEW_MS * 3);
    expect(requests(fake.sent)).toEqual([
      { op: 'watch', requestId: id },
      { op: 'watch', requestId: id },
      { op: 'watch', requestId: id },
      { op: 'watch', requestId: id },
    ]);
    watch.stop();
    await vi.advanceTimersByTimeAsync(RENEW_MS * 3);
    expect(requests(fake.sent).filter((request) => request.op === 'watch')).toHaveLength(4);
    expect(requests(fake.sent).at(-1)).toEqual({ op: 'unwatch', requestId: id });
  });
});
