// The screenshot editor's full resolution when zoomed in (RB-099-24): while a large image's
// preview is magnified, the tiles in view are fetched from a region source one at a time, the
// middle first, drawn with the annotations in image pixels and kept in a small LRU while the view
// pans; a change of the annotations draws the kept ones again, and zooming out drops them all.
// The session lays them under the canvas (`place`), which then leaves their place clear.
import { area, CAPACITY, DETAIL_PIXELS, detail as magnified, fitted, grid, holds, keyOf, Lru, margin, paintRegion, TILE, VIEW_PIXELS } from './tiles';
import type { ShotAnnotation, ShotRegion } from './types';

/** The image's pixels of one region at full resolution. */
export interface RegionSource {
  fetch(region: ShotRegion): Promise<CanvasImageSource>;
}

/** What shows: the image region in view (null: none), the zoom and the device pixel ratio. */
export interface DetailView {
  visible: ShotRegion | null;
  zoom: number;
  dpr: number;
}

export interface DetailOptions {
  source: RegionSource;
  width: number;
  height: number;
  scale: number;
  make: () => HTMLCanvasElement;
  /** A tile arrived: the session paints again. */
  changed: () => void;
  capacity?: number;
  side?: number;
  /** The most pixels the kept tiles hold (`DETAIL_PIXELS`). */
  budget?: number;
}

/** A drawn tile: its region of the image and its canvas, at the region's size. */
export interface Tile {
  region: ShotRegion;
  canvas: HTMLCanvasElement;
}

interface Entry {
  region: ShotRegion;
  fetched: ShotRegion;
  source: CanvasImageSource;
  canvas: HTMLCanvasElement | null;
  items: readonly ShotAnnotation[] | null;
}

/** What a kept tile holds, in pixels: its source and its canvas. */
const cost = (entry: { region: ShotRegion; fetched: ShotRegion }): number => area(entry.fetched) + area(entry.region);

const close = (source: CanvasImageSource): void => (source as Partial<ImageBitmap>).close?.();
const release = (canvas: HTMLCanvasElement | null): void => {
  if (canvas) [canvas.width, canvas.height] = [0, 0];
};

export function createDetail(options: DetailOptions) {
  const { source, width, height, scale, make } = options;
  const capacity = options.capacity ?? CAPACITY;
  const side = options.side ?? TILE;
  const budget = options.budget ?? DETAIL_PIXELS;
  const cache = new Lru<Entry>(capacity, (entry) => {
    release(entry.canvas);
    close(entry.source);
  });
  const failed = new Set<string>();
  let wanted: ShotRegion[] = [];
  let items: readonly ShotAnnotation[] = [];
  let generation = 0;
  let fetching = false;

  /** Every tile dropped, a fetch under way left to fall away; whether any was there. */
  function clear(): boolean {
    const had = cache.size > 0 || wanted.length > 0;
    generation += 1;
    wanted = [];
    failed.clear();
    cache.clear();
    return had;
  }

  /** What `region` is fetched as: with its margin, as far as the tool cuts it; null: never. */
  const fetchFor = (region: ShotRegion): ShotRegion | null => fitted(region, margin(items, region, width, height), width, height);

  /** The pixels the kept tiles hold. */
  const held = (): number => cache.entries().reduce((sum, [, entry]) => sum + cost(entry), 0);

  /** Whether `more` pixels fit the budget, the tiles out of view dropped as far as needed, the
   * least recently used first. */
  function room(more: number): boolean {
    const inView = new Set(wanted.map(keyOf));
    for (const [key] of cache.entries()) {
      if (held() + more <= budget) break;
      if (!inView.has(key)) cache.delete(key);
    }
    return held() + more <= budget;
  }

  /** Draws `entry` with the annotations; false when it needs a wider margin and is dropped. */
  function paint(key: string, entry: Entry): boolean {
    const need = fetchFor(entry.region);
    if (!need || !holds(entry.fetched, need)) {
      cache.delete(key);
      return false;
    }
    release(entry.canvas);
    entry.canvas = paintRegion(make, entry.source, entry.fetched, entry.region, items, width, height);
    entry.items = items;
    return true;
  }

  /** The next wanted tile not kept, fetched; then the one after. */
  async function pump(): Promise<void> {
    if (fetching) return;
    const next = wanted.find((region) => !cache.has(keyOf(region)) && !failed.has(keyOf(region)));
    if (!next) return;
    const key = keyOf(next);
    const fetched = fetchFor(next);
    if (!fetched) {
      failed.add(key);
      void pump();
      return;
    }
    // Over the budget even with the tiles out of view gone: the rest stay at the preview.
    if (!room(cost({ region: next, fetched }))) return;
    fetching = true;
    const at = generation;
    try {
      const bitmap = await source.fetch(fetched);
      if (at !== generation) {
        close(bitmap);
        return;
      }
      const entry: Entry = { region: next, fetched, source: bitmap, canvas: null, items: null };
      cache.capacity = Math.max(capacity, wanted.length);
      cache.set(key, entry);
      paint(key, entry);
      options.changed();
    } catch {
      // The tile stays at the preview's resolution; asked again only after a zoom out.
      if (at === generation) failed.add(key);
    } finally {
      fetching = false;
      void pump();
    }
  }

  /**
   * Follows `view` with the annotations `now`: zoomed out, every tile goes; zoomed in, the kept
   * tiles in view are drawn again when the annotations changed and the missing ones fetched.
   * Answers whether the tiles shown changed at once.
   */
  function update(view: DetailView, now: readonly ShotAnnotation[]): boolean {
    items = now;
    const visible = view.visible;
    if (!visible || !magnified(view.zoom, scale, view.dpr) || area(visible) > VIEW_PIXELS) return clear();
    wanted = grid(visible, width, height, side);
    cache.capacity = Math.max(capacity, wanted.length);
    let changed = false;
    for (const region of wanted) {
      const key = keyOf(region);
      const entry = cache.get(key);
      if (entry && entry.items !== items) {
        paint(key, entry);
        changed = true;
      }
    }
    void pump();
    return changed;
  }

  /** The tiles in view that are drawn for the current annotations. */
  function shown(): Tile[] {
    const out: Tile[] = [];
    for (const region of wanted) {
      const entry = cache.get(keyOf(region));
      if (entry?.canvas && entry.items === items) out.push({ region: entry.region, canvas: entry.canvas });
    }
    return out;
  }

  return { update, shown, clear };
}

export type Detail = ReturnType<typeof createDetail>;

const share = (value: number, total: number): string => `${(100 * value) / total}%`;

/** Lays `tiles` into `layer`, each at its share of the `width` x `height` image. */
export function place(layer: HTMLElement, tiles: readonly Tile[], width: number, height: number): void {
  for (const { region, canvas } of tiles) {
    Object.assign(canvas.style, {
      position: 'absolute',
      left: share(region.left, width),
      top: share(region.top, height),
      width: share(region.right - region.left, width),
      height: share(region.bottom - region.top, height),
    });
  }
  layer.replaceChildren(...tiles.map((tile) => tile.canvas));
}
