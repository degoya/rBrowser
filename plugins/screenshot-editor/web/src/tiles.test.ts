// The screenshot editor's tiles (RB-099-24): when a large image's preview is zoomed past its own
// resolution, the visible part is drawn at full resolution in tiles - each within a canvas's
// limits, fetched with the rows and columns its redactions read around it, so a tile shows the
// very pixels the whole image would, and kept in a small LRU.
import { describe, expect, it } from 'vitest';
import { render } from './panel/draw';
import * as tiles from './panel/tiles';
import type { ShotAnnotation, ShotPixels } from './panel/types';
import { cut, pixelCanvas, type PixelCanvas } from './support';

const secret = (x: number, y: number) => ((x + 2 * y) % 3 === 0 || (x * y) % 7 === 1 ? [0, 0, 0, 255] : [255, 255, 255, 255]);
const make = () => pixelCanvas() as unknown as HTMLCanvasElement;
const pixelsOf = (canvas: HTMLCanvasElement | null): ShotPixels => (canvas as unknown as PixelCanvas).pixels;

describe('when tiles are drawn', () => {
  it('only once a preview pixel spans more than one device pixel', () => {
    expect(tiles.detail(0.25, 4, 1)).toBe(false);
    expect(tiles.detail(0.33, 4, 1)).toBe(true);
    expect(tiles.detail(0.25, 4, 1.5)).toBe(true);
    // An image shown as it is never needs them.
    expect(tiles.detail(4, 1, 2)).toBe(false);
  });

  it('the visible image region: the stage, the frame and the canvas overlapped, in image pixels', () => {
    const box = (left: number, top: number, width: number, height: number) => ({ left, top, width, height, right: left + width, bottom: top + height });
    // A 4000 x 3000 image at zoom 0.5 (2000 x 1500 CSS px), scrolled 300 px right and 100 down.
    const canvas = box(-300, -100, 2000, 1500);
    expect(tiles.visibleRegion(box(0, 0, 800, 600), box(-300, -100, 2000, 1500), canvas, 4000, 3000)).toEqual({ left: 600, top: 200, right: 2200, bottom: 1400 });
    // Cropped: the frame shows less than the canvas.
    expect(tiles.visibleRegion(box(0, 0, 800, 600), box(0, 0, 100, 100), canvas, 4000, 3000)).toEqual({ left: 600, top: 200, right: 800, bottom: 400 });
    expect(tiles.visibleRegion(box(0, 0, 800, 600), box(900, 0, 10, 10), canvas, 4000, 3000)).toBeNull();
  });

  it('the tiles covering a region, within the image, the middle first', () => {
    const grid = tiles.grid({ left: 900, top: 100, right: 2100, bottom: 300 }, 2500, 2000, 1024);
    expect(grid).toEqual([
      { left: 1024, top: 0, right: 2048, bottom: 1024 },
      { left: 2048, top: 0, right: 2500, bottom: 1024 },
      { left: 0, top: 0, right: 1024, bottom: 1024 },
    ]);
    for (const tile of tiles.grid({ left: 0, top: 0, right: 2500, bottom: 2000 }, 2500, 2000)) {
      expect(tile.right - tile.left).toBeLessThanOrEqual(tiles.TILE);
      expect(tile.bottom - tile.top).toBeLessThanOrEqual(tiles.TILE);
    }
  });
});

describe('the rows and columns a tile reads around it', () => {
  const tile = { left: 100, top: 100, right: 200, bottom: 200 };

  it('are none without a redaction touching it, a mosaic block less one, a blur its radius more', () => {
    expect(tiles.margin([{ type: 'rect', x: 0, y: 0, w: 500, h: 500 }], tile, 1000, 1000)).toBe(0);
    expect(tiles.margin([{ type: 'redact', mode: 'pixelate', block: 12, x: 500, y: 500, w: 10, h: 10 }], tile, 1000, 1000)).toBe(0);
    expect(tiles.margin([{ type: 'redact', mode: 'black', x: 150, y: 150, w: 10, h: 10 }], tile, 1000, 1000)).toBe(0);
    expect(tiles.margin([{ type: 'redact', mode: 'pixelate', block: 12, x: 150, y: 150, w: 10, h: 10 }], tile, 1000, 1000)).toBe(11);
    expect(tiles.margin([{ type: 'redact', mode: 'blur', block: 12, x: 150, y: 150, w: 10, h: 10 }], tile, 1000, 1000)).toBe(17);
  });

  it('add up from the last redaction to the first, each one that reaches what the later read', () => {
    const items: ShotAnnotation[] = [
      // Outside the tile, but under the blur's reach (17 px).
      { type: 'redact', mode: 'pixelate', block: 8, x: 210, y: 150, w: 5, h: 5 },
      { type: 'redact', mode: 'blur', block: 12, x: 190, y: 150, w: 5, h: 5 },
    ];
    expect(tiles.margin(items, tile, 1000, 1000)).toBe(17 + 7);
    expect(tiles.margin([...items].reverse(), tile, 1000, 1000)).toBe(17);
  });

  it('stop at the most a tile reads', () => {
    const many: ShotAnnotation[] = Array.from({ length: 40 }, () => ({ type: 'redact', mode: 'blur', block: 128, x: 150, y: 150, w: 10, h: 10 }));
    expect(tiles.margin(many, tile, 100_000, 100_000)).toBe(tiles.MAX_MARGIN);
    expect(tiles.TILE + 2 * tiles.MAX_MARGIN).toBeLessThanOrEqual(tiles.REGION_SIDE);
  });

  it('grow a tile only as far as the tool still cuts it', () => {
    const tile = { left: 10_240, top: 10_240, right: 11_264, bottom: 11_264 };
    // 1024 + 2 x 2048 would be 26 megapixels: 1988 a side is the most that fits 25.
    const grown = tiles.fitted(tile, tiles.MAX_MARGIN, 100_000, 100_000);
    expect(grown).toEqual({ left: 8252, top: 8252, right: 13_252, bottom: 13_252 });
    expect(grown && tiles.fitsRegion(grown)).toBe(true);
    expect(tiles.fitted(tile, 11, 100_000, 100_000)).toEqual({ left: 10_229, top: 10_229, right: 11_275, bottom: 11_275 });
    expect(tiles.fitted({ left: 0, top: 0, right: 16_385, bottom: 10 }, 0, 100_000, 100_000)).toBeNull();
  });

  it('grow a region within the image', () => {
    expect(tiles.grow(tile, 150, 1000, 260)).toEqual({ left: 0, top: 0, right: 350, bottom: 260 });
  });
});

describe('a tile drawn', () => {
  it('holds the very pixels of the whole image drawn, redactions across its edges included', () => {
    const [width, height] = [150, 110];
    const items: ShotAnnotation[] = [
      { type: 'redact', mode: 'pixelate', block: 8, x: 13, y: 9, w: 90, h: 70 },
      { type: 'redact', mode: 'blur', block: 10, x: 30, y: 25, w: 100, h: 60 },
      { type: 'redact', mode: 'black', x: 60, y: 2, w: 5, h: 100 },
      { type: 'redact', mode: 'blur', block: 8, x: 0, y: 40, w: 150, h: 30 },
      { type: 'rect', x: 10, y: 10, w: 20, h: 20, color: '#ff0000', width: 2 },
    ];
    const original = pixelCanvas(width, height, secret);
    const whole = pixelCanvas(width, height);
    render(whole.getContext('2d'), original as unknown as CanvasImageSource, items, width, height);
    const side = 32;
    for (const region of tiles.grid({ left: 0, top: 0, right: width, bottom: height }, width, height, side)) {
      const fetched = tiles.grow(region, tiles.margin(items, region, width, height), width, height);
      const source = cut(original.pixels, fetched.left, fetched.top, fetched.right, fetched.bottom);
      const drawn = pixelsOf(tiles.paintRegion(make, source as unknown as CanvasImageSource, fetched, region, items, width, height));
      const expected = cut(whole.pixels, region.left, region.top, region.right, region.bottom).pixels;
      expect([drawn.width, drawn.height]).toEqual([region.right - region.left, region.bottom - region.top]);
      expect([...drawn.data], JSON.stringify(region)).toEqual([...expected.data]);
    }
  });

  it('draws its shapes in image pixels, moved to where the tile starts', () => {
    const transforms: number[][] = [];
    const work = pixelCanvas();
    const context = work.getContext('2d');
    context.setTransform = ((...args: number[]) => void transforms.push(args)) as never;
    const items: ShotAnnotation[] = [{ type: 'rect', x: 1100, y: 2100, w: 20, h: 20 }];
    const region = { left: 1024, top: 2048, right: 2048, bottom: 3072 };
    tiles.paintRegion(() => work as unknown as HTMLCanvasElement, pixelCanvas(1024, 1024) as unknown as CanvasImageSource, region, region, items, 4000, 4000);
    expect(transforms).toContainEqual([1, 0, 0, 1, -1024, -2048]);
  });
});

describe('the LRU', () => {
  it('keeps the most recently used, dropping the oldest beyond its capacity', () => {
    const dropped: string[] = [];
    const cache = new tiles.Lru<string>(2, (value) => dropped.push(value));
    cache.set('a', 'A');
    cache.set('b', 'B');
    expect(cache.get('a')).toBe('A');
    cache.set('c', 'C');
    expect(dropped).toEqual(['B']);
    expect([cache.has('a'), cache.has('b'), cache.has('c')]).toEqual([true, false, true]);
    cache.capacity = 1;
    cache.set('d', 'D');
    expect(dropped).toEqual(['B', 'A', 'C']);
    cache.clear();
    expect(dropped).toEqual(['B', 'A', 'C', 'D']);
    expect(cache.size).toBe(0);
  });
});
