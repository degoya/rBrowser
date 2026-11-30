// The screenshot editor's full resolution when zoomed in (RB-099-24), against a fake region
// source: the visible tiles fetched one at a time, the middle first, kept in an LRU while the
// view pans, drawn again when the annotations change, and all dropped when zoomed out.
import { describe, expect, it } from 'vitest';
import { createDetail, place, type DetailView } from './panel/detail';
import { fitsRegion } from './panel/tiles';
import type { ShotAnnotation, ShotRegion } from './panel/types';
import { pixelCanvas } from './support';

/** A region source whose answers the test gives: each fetch waits until `resolve` or `fail`. */
function fakeSource() {
  const asked: { region: ShotRegion; resolve: () => void; fail: () => void }[] = [];
  const closed: ShotRegion[] = [];
  const source = {
    fetch: (region: ShotRegion) =>
      new Promise<CanvasImageSource>((resolve, reject) => {
        const bitmap = Object.assign(pixelCanvas(region.right - region.left, region.bottom - region.top), { close: () => closed.push(region) });
        asked.push({ region, resolve: () => resolve(bitmap as unknown as CanvasImageSource), fail: () => reject(new Error('plugin.screenshot-editor.panel.changed')) });
      }),
  };
  return { asked, closed, source };
}

const flush = async () => {
  for (let i = 0; i < 5; i += 1) await Promise.resolve();
};

const make = () => pixelCanvas() as unknown as HTMLCanvasElement;

/** A 4096 x 4096 image previewed at 1:4, zoomed to 0.5 (one preview pixel: 2 CSS px). */
function open(capacity = 16, budget?: number) {
  const fake = fakeSource();
  let changes = 0;
  const detail = createDetail({ source: fake.source, width: 4096, height: 4096, scale: 4, make, changed: () => (changes += 1), capacity, budget });
  return { ...fake, detail, changes: () => changes };
}

const view = (left: number, top: number, right: number, bottom: number, zoom = 0.5): DetailView => ({ visible: { left, top, right, bottom }, zoom, dpr: 1 });

describe('full resolution when zoomed in', () => {
  it('fetches nothing while the preview is sharp enough', async () => {
    const { asked, detail } = open();
    expect(detail.update(view(0, 0, 4096, 4096, 0.25), [])).toBe(false);
    await flush();
    expect(asked).toHaveLength(0);
    expect(detail.shown()).toEqual([]);
  });

  it('fetches the visible tiles one at a time, the middle first, and shows each when it is there', async () => {
    const { asked, detail, changes } = open();
    detail.update(view(1000, 100, 2200, 900), []);
    await flush();
    expect(asked.map((one) => one.region)).toEqual([{ left: 1024, top: 0, right: 2048, bottom: 1024 }]);
    asked[0]?.resolve();
    await flush();
    expect(changes()).toBe(1);
    expect(detail.shown().map((tile) => tile.region)).toEqual([{ left: 1024, top: 0, right: 2048, bottom: 1024 }]);
    expect(asked.map((one) => one.region.left)).toEqual([1024, 2048]);
    asked[1]?.resolve();
    await flush();
    expect(asked.map((one) => one.region.left)).toEqual([1024, 2048, 0]);
    asked[2]?.resolve();
    await flush();
    expect(detail.shown()).toHaveLength(3);
    expect(asked).toHaveLength(3);
  });

  it('fetches a tile with the margin its redactions read, and shows only the tile', async () => {
    const { asked, detail } = open();
    const items: ShotAnnotation[] = [{ type: 'redact', mode: 'pixelate', block: 12, x: 1500, y: 500, w: 40, h: 40 }];
    detail.update(view(1100, 100, 1900, 900), items);
    await flush();
    expect(asked[0]?.region).toEqual({ left: 1013, top: 0, right: 2059, bottom: 1035 });
    asked[0]?.resolve();
    await flush();
    const [tile] = detail.shown();
    expect([tile?.canvas.width, tile?.canvas.height]).toEqual([1024, 1024]);
  });

  it('draws the tiles again when the annotations change, fetching again only for a wider margin', async () => {
    const { asked, detail } = open();
    detail.update(view(1100, 100, 1900, 900), []);
    await flush();
    asked[0]?.resolve();
    await flush();
    const before = detail.shown()[0]?.canvas;
    const rect: ShotAnnotation[] = [{ type: 'rect', x: 1200, y: 200, w: 10, h: 10 }];
    expect(detail.update(view(1100, 100, 1900, 900), rect)).toBe(true);
    expect(detail.shown()[0]?.canvas).not.toBe(before);
    expect(asked).toHaveLength(1);
    // Nothing changed: nothing drawn again.
    const same = detail.shown()[0]?.canvas;
    expect(detail.update(view(1100, 100, 1900, 900), rect)).toBe(false);
    expect(detail.shown()[0]?.canvas).toBe(same);
    // A blur in the tile reads around it: the tile is fetched again with that margin.
    detail.update(view(1100, 100, 1900, 900), [{ type: 'redact', mode: 'blur', block: 8, x: 1500, y: 500, w: 40, h: 40 }]);
    await flush();
    expect(detail.shown()).toEqual([]);
    expect(asked[1]?.region).toEqual({ left: 1013, top: 0, right: 2059, bottom: 1035 });
  });

  it('keeps tiles that left the view in the LRU while panning, dropping the oldest beyond it', async () => {
    const { asked, closed, detail } = open(2);
    for (const left of [0, 1024, 2048]) {
      detail.update(view(left + 100, 100, left + 900, 900), []);
      await flush();
      asked.at(-1)?.resolve();
      await flush();
    }
    expect(asked.map((one) => one.region.left)).toEqual([0, 1024, 2048]);
    expect(closed.map((region) => region.left)).toEqual([0]);
    // Back to the second: no fetch.
    detail.update(view(1124, 100, 1924, 900), []);
    await flush();
    expect(asked).toHaveLength(3);
    expect(detail.shown().map((tile) => tile.region.left)).toEqual([1024]);
  });

  it('drops every tile when zoomed out, and a fetch that ends after it', async () => {
    const { asked, closed, detail } = open();
    detail.update(view(100, 100, 900, 900), []);
    await flush();
    asked[0]?.resolve();
    await flush();
    detail.update(view(1124, 100, 1924, 900), []);
    await flush();
    expect(asked).toHaveLength(2);
    expect(detail.update(view(0, 0, 4096, 4096, 0.25), [])).toBe(true);
    expect(closed.map((region) => region.left)).toEqual([0]);
    asked[1]?.resolve();
    await flush();
    expect(closed.map((region) => region.left)).toEqual([0, 1024]);
    expect(detail.shown()).toEqual([]);
    // Zoomed in again: fetched anew.
    detail.update(view(100, 100, 900, 900), []);
    await flush();
    expect(asked).toHaveLength(3);
  });

  it('leaves a tile whose fetch failed at the preview, without asking again until zoomed out', async () => {
    const { asked, detail } = open();
    detail.update(view(100, 100, 900, 900), []);
    await flush();
    asked[0]?.fail();
    await flush();
    detail.update(view(100, 100, 900, 900), []);
    await flush();
    expect(asked).toHaveLength(1);
    expect(detail.shown()).toEqual([]);
  });

  it('asks for no region larger than the tool cuts, however far the redactions read', async () => {
    const fake = fakeSource();
    const big = createDetail({ source: fake.source, width: 40_000, height: 40_000, scale: 4, make, changed: () => undefined });
    const blurs: ShotAnnotation[] = Array.from({ length: 40 }, () => ({ type: 'redact', mode: 'blur', block: 128, x: 20_500, y: 20_500, w: 10, h: 10 }));
    big.update(view(20_480, 20_480, 21_000, 21_000), blurs);
    await flush();
    expect(fake.asked).toHaveLength(1);
    const asked = fake.asked[0]?.region;
    expect(asked && fitsRegion(asked)).toBe(true);
    expect(asked).toEqual({ left: 18_492, top: 18_492, right: 23_492, bottom: 23_492 });
    // Drawn with that margin, kept: no fetch again for want of a wider one.
    fake.asked[0]?.resolve();
    await flush();
    big.update(view(20_480, 20_480, 21_000, 21_000), [...blurs]);
    await flush();
    expect(fake.asked).toHaveLength(1);
    expect(big.shown()).toHaveLength(1);
    // Draws a 5000 px tile with 40 blurs: about 2 s here, longer on a shared CI runner, so a
    // give-up deadline of its own rather than the default 5 s.
  }, 30_000);

  it('keeps the tiles within a budget of pixels, each counted at its real size', async () => {
    // Room for two tiles of 1024 x 1024 without a margin: source and canvas each.
    const { asked, closed, detail } = open(16, 2 * 2 * 1024 * 1024);
    detail.update(view(100, 100, 3000, 900), []);
    for (let i = 0; i < 3; i += 1) {
      await flush();
      asked.at(-1)?.resolve();
    }
    await flush();
    expect(asked.map((one) => one.region.left)).toEqual([1024, 2048]);
    expect(detail.shown()).toHaveLength(2);
    // Elsewhere: the least recently used tile out of view makes room.
    detail.update(view(3172, 1124, 3972, 1924), []);
    await flush();
    expect(closed.map((region) => region.left)).toEqual([1024]);
    expect(asked.at(-1)?.region).toEqual({ left: 3072, top: 1024, right: 4096, bottom: 2048 });
  });

  it('fetches nothing when the visible part is larger than the most it draws at once', async () => {
    const fake = fakeSource();
    const huge = createDetail({ source: fake.source, width: 60_000, height: 60_000, scale: 4, make, changed: () => undefined });
    huge.update(view(0, 0, 8000, 8000, 0.5), []);
    await flush();
    expect(fake.asked).toHaveLength(0);
    expect(huge.shown()).toEqual([]);
  });
});

describe('the tile layer', () => {
  it('places each tile by its share of the image, so it follows the zoom', () => {
    const layer = document.createElement('div');
    const canvas = document.createElement('canvas');
    place(layer, [{ region: { left: 1024, top: 2048, right: 2048, bottom: 2500 }, canvas }], 4096, 2500);
    expect(layer.children).toHaveLength(1);
    expect([canvas.style.left, canvas.style.top, canvas.style.width, canvas.style.height]).toEqual(['25%', '81.92%', '25%', '18.08%']);
    place(layer, [], 4096, 2500);
    expect(layer.children).toHaveLength(0);
  });
});
