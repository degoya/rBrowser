// The screenshot editor panel and large images (RB-099-24): an image of many chunks loads, one
// over what the panel takes says so, and an image too large for a canvas shows as its preview at
// 1:scale while every annotation stays in the image's own pixels.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { fetchImage, fetchRegion, MAX_BYTES, MAX_CHUNKS } from './panel/files';
import { answer, callsOf, canvas, el, fromHost, key, keyboardRect, lastCall, mountEditor, settle, strings, SHOT, type Sent } from './mounted';

/** The large image of these tests: 400 x 320 px, its preview 100 x 80 (mounted.ts) at 1:4. */
const LARGE = { image: SHOT, bytes: 3, offset: 0, next: null, hash: 'h1', data: btoa('png'), width: 400, height: 320, scale: 4, annotations: null };
const REGION_ANSWER = { image: SHOT, bytes: 3, offset: 0, next: null, hash: 'h1', data: btoa('png') };

const box = (width: number, height: number): DOMRect => ({ left: 0, top: 0, x: 0, y: 0, right: width, bottom: height, width, height, toJSON: () => ({}) }) as DOMRect;

/** The editor with the large image open, painted at once, the stage showing all of the canvas. */
async function openLarge(sent: Sent[], first: Record<string, unknown>): Promise<() => void> {
  const stop = mountEditor(sent);
  vi.stubGlobal('requestAnimationFrame', (next: FrameRequestCallback) => {
    next(0);
    return 0;
  });
  fromHost({ type: 'settings', strings: strings(), settings: {} });
  await settle();
  const shown = () => box(parseFloat(canvas().style.width) || 0, parseFloat(canvas().style.height) || 0);
  vi.spyOn(el('#stage'), 'getBoundingClientRect').mockReturnValue(box(800, 600));
  vi.spyOn(el('#frame'), 'getBoundingClientRect').mockImplementation(shown);
  vi.spyOn(canvas(), 'getBoundingClientRect').mockImplementation(shown);
  await answer(sent, 'list', { images: [SHOT], truncated: false });
  await answer(sent, 'load', first);
  return stop;
}

const regionCalls = (sent: Sent[]) => callsOf(sent).filter((call) => call.tool === 'load' && call.args?.region !== undefined);

function stubClipboard() {
  const write = vi.fn(async (_items: unknown[]) => undefined);
  vi.stubGlobal('navigator', { clipboard: { write } });
  vi.stubGlobal(
    'ClipboardItem',
    class {
      constructor(readonly items: Record<string, Blob>) {}
    },
  );
  vi.spyOn(HTMLCanvasElement.prototype, 'toBlob').mockImplementation(function (callback: BlobCallback) {
    callback(new Blob(['png'], { type: 'image/png' }));
  });
  return write;
}

/** A `load` that answers `count` chunks of one byte each, the version `hash` from `changeAt` on. */
function chunked(count: number, changeAt = Infinity) {
  const calls: Record<string, unknown>[] = [];
  const call = async (_name: string, args: Record<string, unknown>): Promise<unknown> => {
    calls.push(args);
    const offset = Number(args.offset ?? 0);
    const next = offset + 1 < count ? offset + 1 : null;
    return { image: SHOT, bytes: count, offset, next, hash: offset >= changeAt ? 'h2' : 'h1', data: btoa(String.fromCharCode(offset % 256)), width: 10, height: 10 };
  };
  return { calls, call };
}

describe('loading a large image', () => {
  it('takes more chunks than an 8 MiB image had, in order, each naming the first hash', async () => {
    const { calls, call } = chunked(300);
    const { first, blob } = await fetchImage(call, SHOT);
    expect(first.offset).toBe(0);
    expect(blob.size).toBe(300);
    expect(calls).toHaveLength(300);
    expect(calls[299]).toEqual({ image: SHOT, offset: 299, hash: 'h1' });
    expect(MAX_CHUNKS * 47 * 1024).toBeGreaterThan(MAX_BYTES);
  });

  it('refuses an image larger than the panel takes before a second chunk', async () => {
    const calls: unknown[] = [];
    const call = async (_name: string, args: Record<string, unknown>): Promise<unknown> => {
      calls.push(args);
      return { image: SHOT, bytes: MAX_BYTES + 1, offset: 0, next: 1, hash: 'h1', data: '' };
    };
    await expect(fetchImage(call, SHOT)).rejects.toThrow('plugin.screenshot-editor.panel.too_many_chunks');
    expect(calls).toHaveLength(1);
  });

  it('stops when the file changes under it', async () => {
    const { call } = chunked(10, 4);
    await expect(fetchImage(call, SHOT)).rejects.toThrow('plugin.screenshot-editor.panel.changed');
  });

  it('fetches one region at full resolution in chunks, each call naming the version and the region', async () => {
    const { calls, call } = chunked(3);
    const region = { left: 1024, top: 0, right: 2048, bottom: 1024 };
    const blob = await fetchRegion(call, SHOT, 'h1', region);
    expect(blob.size).toBe(3);
    expect(calls).toEqual([
      { image: SHOT, hash: 'h1', region },
      { image: SHOT, hash: 'h1', region, offset: 1 },
      { image: SHOT, hash: 'h1', region, offset: 2 },
    ]);
    await expect(fetchRegion(chunked(10, 4).call, SHOT, 'h1', region)).rejects.toThrow('plugin.screenshot-editor.panel.changed');
    await expect(fetchRegion(chunked(3).call, SHOT, 'h2', region)).rejects.toThrow('plugin.screenshot-editor.panel.changed');
  });
});

describe('an image too large for a canvas', () => {
  let stop: () => void = () => undefined;
  const sent: Sent[] = [];

  afterEach(() => {
    stop();
    sent.length = 0;
    vi.restoreAllMocks();
    vi.unstubAllGlobals();
  });

  it('shows its preview at 1:scale and keeps the annotations in image pixels', async () => {
    stop = mountEditor(sent);
    fromHost({ type: 'settings', strings: strings(), settings: { 'screenshot-editor.color': '#00ff00', 'screenshot-editor.strokeWidth': 6 } });
    await settle();
    await answer(sent, 'list', { images: [SHOT], truncated: false });
    // The preview decodes to 100 x 80 (mounted.ts); the image is four times that.
    await answer(sent, 'load', { image: SHOT, bytes: 3, offset: 0, next: null, hash: 'h1', data: btoa('png'), width: 400, height: 320, scale: 4, annotations: null });
    expect([canvas().width, canvas().height]).toEqual([100, 80]);
    expect([canvas().dataset.width, canvas().dataset.height]).toEqual(['400', '320']);
    expect(el('#status').textContent).toBe(`${SHOT}: 400 x 320 px, shown at 1:4; it is saved at its full size.`);
    // The keyboard cursor starts in the middle of the image, and moves in image pixels.
    await keyboardRect();
    key(document.body, 's', { ctrlKey: true });
    await settle();
    expect(lastCall(sent, 'annotate')?.args?.annotations).toEqual([{ type: 'rect', x: 200, y: 160, w: 30, h: 20, color: '#00ff00', width: 6, fill: false }]);
  });

  it('draws the visible part at full resolution once zoomed past the preview, and drops it zoomed out', async () => {
    stop = await openLarge(sent, { ...LARGE, regions: true });
    // At fit (25 %) one preview pixel is one CSS pixel: the preview is enough.
    expect(el('#zoom-value').textContent).toBe('25 %');
    expect(regionCalls(sent)).toHaveLength(0);
    key(document.body, '+');
    await settle();
    expect(regionCalls(sent).map((call) => call.args)).toEqual([{ image: SHOT, hash: 'h1', region: { left: 0, top: 0, right: 400, bottom: 320 } }]);
    await answer(sent, 'load', REGION_ANSWER);
    expect(el('#tiles').children).toHaveLength(1);
    key(document.body, '0');
    await settle();
    expect(el('#tiles').children).toHaveLength(0);
  });

  it('stays at the preview when the tool cuts no regions', async () => {
    stop = await openLarge(sent, LARGE);
    key(document.body, '+');
    key(document.body, '+');
    await settle();
    expect(regionCalls(sent)).toHaveLength(0);
    expect(el('#tiles').children).toHaveLength(0);
  });

  it('copies an image within a canvas limits at full resolution through a region', async () => {
    const write = stubClipboard();
    stop = await openLarge(sent, { ...LARGE, regions: true });
    fromHost({ type: 'event', message: { copy: true } });
    await settle();
    expect(regionCalls(sent).at(-1)?.args).toEqual({ image: SHOT, hash: 'h1', region: { left: 0, top: 0, right: 400, bottom: 320 } });
    await answer(sent, 'load', REGION_ANSWER);
    expect(write).toHaveBeenCalledTimes(1);
    expect(el('#status').textContent).toBe('The edited image is on the clipboard.');
  });

  it('copies at the preview resolution when the region does not come', async () => {
    const write = stubClipboard();
    stop = await openLarge(sent, { ...LARGE, regions: true });
    fromHost({ type: 'event', message: { copy: true } });
    await settle();
    await answer(sent, 'load', 'plugins.error.bad_args', false);
    expect(write).toHaveBeenCalledTimes(1);
    expect(el('#status').textContent).toBe('The edited image is on the clipboard at 1:4 of its size; the saved file has its full size.');
  });
});
