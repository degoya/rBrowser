// The screenshot editor session's full resolution for a large image (RB-099-24): when the tool
// `load` cuts regions (`regions` in its first answer), the tiles of detail.ts follow the view
// under the canvas - which draws the preview everywhere but where a tile lies -, and a copy whose
// region fits a canvas is made at full resolution. Without regions the preview is all there is.
import { createDetail, place, type Detail, type RegionSource, type Tile } from './detail';
import { clip, cropOf } from './draw';
import { fetchRegion, toClipboard, type LoadAnswer } from './files';
import { fitsRegion, grow, margin, paintRegion, visibleRegion } from './tiles';
import type { ShotAnnotation, ShotImage, ShotRegion } from './types';

type Call = (name: string, args: Record<string, unknown>) => Promise<unknown>;

export interface ZoomedParts {
  canvas: HTMLCanvasElement;
  frame: HTMLElement;
  stage: HTMLElement;
  tiles: HTMLElement;
}

const make = (): HTMLCanvasElement => document.createElement('canvas');
const close = (source: CanvasImageSource): void => (source as Partial<ImageBitmap>).close?.();

/** The tool's regions of `image` at the version `hash`, decoded. */
export function regionSource(call: Call, image: string, hash: string): RegionSource {
  return { fetch: async (region: ShotRegion) => createImageBitmap(await fetchRegion(call, image, hash, region)) };
}

export function createZoomed(call: Call, repaint: () => void) {
  let source: RegionSource | null = null;
  let detail: Detail | null = null;
  let image: ShotImage | null = null;
  let shown: Tile[] = [];

  /** A newly opened image: its tiles when the tool cuts regions of it and it is previewed. */
  function open(opened: ShotImage, first: LoadAnswer, parts: ZoomedParts | null): void {
    detail?.clear();
    image = opened;
    shown = [];
    parts?.tiles.replaceChildren();
    const cuts = opened.scale > 1 && first.regions === true && typeof first.hash === 'string';
    source = cuts ? regionSource(call, opened.path, String(first.hash)) : null;
    detail = source ? createDetail({ source, width: opened.width, height: opened.height, scale: opened.scale, make, changed: repaint }) : null;
  }

  /** The tile layer laid over the canvas as the canvas lies in its frame. */
  function layout(parts: ZoomedParts): void {
    const { style } = parts.canvas;
    Object.assign(parts.tiles.style, { left: style.marginLeft || '0px', top: style.marginTop || '0px', width: style.width, height: style.height });
  }

  /** Follows the view at `zoom` with `items`; whether the tiles shown changed. */
  function follow(parts: ZoomedParts, zoom: number, items: readonly ShotAnnotation[]): boolean {
    if (!detail || !image) return false;
    const rect = (el: Element) => el.getBoundingClientRect();
    const visible = visibleRegion(rect(parts.stage), rect(parts.frame), rect(parts.canvas), image.width, image.height);
    detail.update({ visible, zoom, dpr: window.devicePixelRatio || 1 }, items);
    const now = detail.shown();
    if (now.length === shown.length && now.every((tile, at) => tile.canvas === shown[at]?.canvas)) return false;
    shown = now;
    place(parts.tiles, shown, image.width, image.height);
    return true;
  }

  /** The preview (`base`) on `ctx`, but where a tile lies. */
  function drawBase(ctx: CanvasRenderingContext2D, base: CanvasImageSource): void {
    if (shown.length === 0 || !image) {
      ctx.drawImage(base, 0, 0);
      return;
    }
    ctx.save();
    ctx.setTransform(1 / image.scale, 0, 0, 1 / image.scale, 0, 0);
    ctx.beginPath();
    ctx.rect(0, 0, image.width, image.height);
    for (const { region } of shown) ctx.rect(region.left, region.top, region.right - region.left, region.bottom - region.top);
    ctx.clip('evenodd');
    ctx.setTransform(1, 0, 0, 1, 0, 0);
    ctx.drawImage(base, 0, 0);
    ctx.restore();
  }

  /**
   * The edited image on the clipboard at full resolution, when its region (the crop, else all of
   * it) with the margin its redactions read fits a canvas and the tool cuts it; false otherwise,
   * and the caller copies the preview.
   */
  async function copyFull(items: readonly ShotAnnotation[]): Promise<boolean> {
    if (!source || !image) return false;
    const { width, height } = image;
    const crop = cropOf(items);
    const region = (crop && clip(crop.x ?? 0, crop.y ?? 0, crop.w ?? 0, crop.h ?? 0, width, height)) ?? { left: 0, top: 0, right: width, bottom: height };
    const fetched = grow(region, margin(items, region, width, height), width, height);
    if (!fitsRegion(fetched)) return false;
    let bitmap: CanvasImageSource;
    try {
      bitmap = await source.fetch(fetched);
    } catch {
      return false;
    }
    try {
      await toClipboard(paintRegion(make, bitmap, fetched, region, items, width, height));
    } finally {
      close(bitmap);
    }
    return true;
  }

  return { open, layout, follow, drawBase, copyFull };
}
