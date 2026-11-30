// The screenshot editor's tiles (RB-099-24): a large image reaches the panel as a preview at
// 1:scale; zoomed in past it, the visible part is drawn at full resolution in tiles. This file
// holds their geometry - when they are needed, which cover the view, the margin a tile is fetched
// with so its redactions read what they read in the whole image -, one region drawn with the
// annotations, and the LRU that keeps them. The fetching is detail.ts's.
import { clip, draw } from './draw';
import type { ShotAnnotation, ShotRegion } from './types';

/** A tile's side in image pixels. */
export const TILE = 1024;
/** The tiles kept beside the visible ones. */
export const CAPACITY = 16;
/** The most rows and columns a tile is fetched with around it (many overlapping blurs read
 * further: a tile's edge may then differ from the saved file there). */
export const MAX_MARGIN = 2048;
/** The largest region the panel asks for: the preview's limits (src/preview.rs), well within a
 * canvas's (Chromium: 32767 px a side). */
export const REGION_SIDE = 16384;
export const REGION_PIXELS = 25_000_000;
/** The most image pixels in view drawn at full resolution; a view showing more stays at the
 * preview until zoomed further. */
export const VIEW_PIXELS = 16_000_000;
/** The most pixels the kept tiles hold, each counted at its real size: its fetched source (the
 * tile and its margin) and its canvas (some 256 MiB of RGBA). Beyond it the tiles out of view go
 * first, and a tile in view that does not fit stays at the preview. */
export const DETAIL_PIXELS = 64_000_000;

/** Whether the preview is magnified: one of its pixels spans more than one device pixel. */
export const detail = (zoom: number, scale: number, dpr: number): boolean => scale > 1 && zoom * scale * dpr > 1;

export const area = (r: ShotRegion): number => (r.right - r.left) * (r.bottom - r.top);
export const keyOf = (r: ShotRegion): string => `${r.left},${r.top}`;
const meets = (a: ShotRegion, b: ShotRegion): boolean => a.left < b.right && b.left < a.right && a.top < b.bottom && b.top < a.bottom;
export const holds = (outer: ShotRegion, inner: ShotRegion): boolean =>
  outer.left <= inner.left && outer.top <= inner.top && outer.right >= inner.right && outer.bottom >= inner.bottom;
/** Whether a region fits what the panel asks for. */
export const fitsRegion = (r: ShotRegion): boolean => r.right - r.left <= REGION_SIDE && r.bottom - r.top <= REGION_SIDE && area(r) <= REGION_PIXELS;

type Box = Pick<DOMRect, 'left' | 'top' | 'right' | 'bottom' | 'width' | 'height'>;

/** The image pixels in view: where the stage, the frame (the crop) and the canvas overlap. */
export function visibleRegion(stage: Box, frame: Box, canvas: Box, width: number, height: number): ShotRegion | null {
  const left = Math.max(stage.left, frame.left, canvas.left);
  const top = Math.max(stage.top, frame.top, canvas.top);
  const right = Math.min(stage.right, frame.right, canvas.right);
  const bottom = Math.min(stage.bottom, frame.bottom, canvas.bottom);
  if (right <= left || bottom <= top || canvas.width <= 0 || canvas.height <= 0) return null;
  const [sx, sy] = [width / canvas.width, height / canvas.height];
  return clip((left - canvas.left) * sx, (top - canvas.top) * sy, (right - left) * sx, (bottom - top) * sy, width, height);
}

/** The tiles of a `width` x `height` image that `visible` touches, the nearest its middle first. */
export function grid(visible: ShotRegion, width: number, height: number, side = TILE): ShotRegion[] {
  const out: ShotRegion[] = [];
  for (let row = Math.floor(visible.top / side); row * side < visible.bottom; row += 1) {
    for (let column = Math.floor(visible.left / side); column * side < visible.right; column += 1) {
      const tile = clip(column * side, row * side, side, side, width, height);
      if (tile) out.push(tile);
    }
  }
  const [mx, my] = [(visible.left + visible.right) / 2, (visible.top + visible.bottom) / 2];
  const distance = (r: ShotRegion): number => Math.hypot((r.left + r.right) / 2 - mx, (r.top + r.bottom) / 2 - my);
  return out.sort((a, b) => distance(a) - distance(b));
}

/** How far a redaction reads around a pixel: a mosaic its block less one, a blur its radius more. */
export function reach(a: ShotAnnotation): number {
  if (a.type !== 'redact' || a.mode === 'black') return 0;
  const block = Math.max(1, a.block ?? 12);
  return block - 1 + (a.mode === 'blur' ? Math.max(1, Math.floor(block / 2)) : 0);
}

/** `region` grown by `by` on every side, within the image. */
export const grow = (region: ShotRegion, by: number, width: number, height: number): ShotRegion => ({
  left: Math.max(region.left - by, 0),
  top: Math.max(region.top - by, 0),
  right: Math.min(region.right + by, width),
  bottom: Math.min(region.bottom + by, height),
});

/**
 * The rows and columns `tile` is fetched with around it so it shows what the whole image shows:
 * from the last redaction to the first, each that touches what the later ones read adds its
 * reach (src/band.rs does the same for the saved file's bands); at most `MAX_MARGIN`.
 */
export function margin(items: readonly ShotAnnotation[], tile: ShotRegion, width: number, height: number): number {
  let need = 0;
  for (let at = items.length - 1; at >= 0 && need < MAX_MARGIN; at -= 1) {
    const item = items[at];
    const far = item ? reach(item) : 0;
    if (!item || far === 0) continue;
    const box = clip(item.x ?? 0, item.y ?? 0, item.w ?? 0, item.h ?? 0, width, height);
    if (box && meets(box, grow(tile, need, width, height))) need += far;
  }
  return Math.min(need, MAX_MARGIN);
}

/**
 * `region` grown by as much of `need` as still fits what the tool cuts (`fitsRegion`): all of it
 * for a tile, less around a large region among many overlapping blurs - whose edge may then
 * differ from the saved file there. Null when `region` itself does not fit.
 */
export function fitted(region: ShotRegion, need: number, width: number, height: number): ShotRegion | null {
  if (!fitsRegion(region)) return null;
  let [low, high] = [0, Math.max(0, Math.floor(need))];
  while (low < high) {
    const middle = Math.ceil((low + high) / 2);
    if (fitsRegion(grow(region, middle, width, height))) low = middle;
    else high = middle - 1;
  }
  return grow(region, low, width, height);
}

/**
 * `region` of a `width` x `height` image with every annotation, at full resolution: `source`
 * holds the image's pixels of `fetched` (which holds `region`), the annotations are drawn there
 * in image pixels, and the region is cut out. Null without a 2D context.
 */
export function paintRegion(
  make: () => HTMLCanvasElement,
  source: CanvasImageSource,
  fetched: ShotRegion,
  region: ShotRegion,
  items: readonly ShotAnnotation[],
  width: number,
  height: number,
): HTMLCanvasElement | null {
  const work = make();
  [work.width, work.height] = [fetched.right - fetched.left, fetched.bottom - fetched.top];
  const ctx = work.getContext('2d');
  if (!ctx) return null;
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  ctx.clearRect(0, 0, work.width, work.height);
  ctx.drawImage(source, 0, 0);
  ctx.setTransform(1, 0, 0, 1, -fetched.left, -fetched.top);
  for (const item of items) draw(ctx, item, width, height, 1, fetched);
  ctx.setTransform(1, 0, 0, 1, 0, 0);
  if (holds(region, fetched)) return work;
  const out = make();
  const [w, h] = [region.right - region.left, region.bottom - region.top];
  [out.width, out.height] = [w, h];
  out.getContext('2d')?.drawImage(work, region.left - fetched.left, region.top - fetched.top, w, h, 0, 0, w, h);
  [work.width, work.height] = [0, 0];
  return out;
}

/** A least-recently-used map: beyond `capacity`, the oldest goes to `drop`. */
export class Lru<V> {
  readonly #map = new Map<string, V>();
  readonly #drop: (value: V) => void;
  capacity: number;

  constructor(capacity: number, drop: (value: V) => void) {
    this.capacity = capacity;
    this.#drop = drop;
  }

  private drop(value: V): void {
    this.#drop(value);
  }

  get size(): number {
    return this.#map.size;
  }

  has(key: string): boolean {
    return this.#map.has(key);
  }

  /** The value of `key`, now the most recently used. */
  get(key: string): V | undefined {
    const value = this.#map.get(key);
    if (value !== undefined) {
      this.#map.delete(key);
      this.#map.set(key, value);
    }
    return value;
  }

  set(key: string, value: V): void {
    const old = this.#map.get(key);
    this.#map.delete(key);
    if (old !== undefined && old !== value) this.drop(old);
    this.#map.set(key, value);
    for (const [oldest, kept] of this.#map) {
      if (this.#map.size <= this.capacity) break;
      this.#map.delete(oldest);
      this.drop(kept);
    }
  }

  /** Every key and value, the least recently used first. */
  entries(): [string, V][] {
    return [...this.#map.entries()];
  }

  delete(key: string): void {
    const value = this.#map.get(key);
    if (value === undefined) return;
    this.#map.delete(key);
    this.drop(value);
  }

  clear(): void {
    const values = [...this.#map.values()];
    this.#map.clear();
    values.forEach((value) => this.drop(value));
  }
}
