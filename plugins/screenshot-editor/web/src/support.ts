// The screenshot editor's unit tests: a canvas context that records its calls, and pixels.
import type { ShotPixels } from './panel/types';

export interface Call {
  name: string;
  args: unknown[];
}

/** A 2D context that records every call; `getImageData` answers white opaque pixels. */
export function fakeContext(calls: Call[] = []): CanvasRenderingContext2D {
  const record =
    (name: string) =>
    (...args: unknown[]) => {
      calls.push({ name, args });
    };
  const context: Record<string, unknown> = {
    calls,
    save: record('save'),
    restore: record('restore'),
    clearRect: record('clearRect'),
    drawImage: record('drawImage'),
    fillRect: record('fillRect'),
    strokeRect: record('strokeRect'),
    beginPath: record('beginPath'),
    moveTo: record('moveTo'),
    lineTo: record('lineTo'),
    arc: record('arc'),
    closePath: record('closePath'),
    fill: record('fill'),
    stroke: record('stroke'),
    fillText: record('fillText'),
    setLineDash: record('setLineDash'),
    setTransform: record('setTransform'),
    rect: record('rect'),
    clip: record('clip'),
    getImageData(x: number, y: number, width: number, height: number) {
      calls.push({ name: 'getImageData', args: [x, y, width, height] });
      return { data: new Uint8ClampedArray(width * height * 4).fill(255), width, height };
    },
    putImageData: record('putImageData'),
  };
  return context as unknown as CanvasRenderingContext2D;
}

/**
 * A canvas that holds real pixels (RB-099-24's tiles): `drawImage` copies another one 1:1 (three
 * or nine arguments), `getImageData` and `putImageData` read and write them, the shapes draw
 * nothing. Setting a side clears it, as a canvas does.
 */
export interface PixelCanvas {
  width: number;
  height: number;
  pixels: ShotPixels;
  getContext(kind: string): CanvasRenderingContext2D;
}

export function pixelCanvas(width = 0, height = 0, pixel?: (x: number, y: number) => number[]): PixelCanvas {
  let held: ShotPixels = pixel ? pixels(width, height, pixel) : { data: new Uint8ClampedArray(width * height * 4), width, height };
  const resize = (w: number, h: number) => {
    held = { data: new Uint8ClampedArray(w * h * 4), width: w, height: h };
  };
  const copy = (from: ShotPixels, sx: number, sy: number, w: number, h: number, dx: number, dy: number): void => {
    for (let y = 0; y < h; y += 1) {
      for (let x = 0; x < w; x += 1) {
        const [fx, fy, tx, ty] = [sx + x, sy + y, dx + x, dy + y];
        if (fx < 0 || fy < 0 || fx >= from.width || fy >= from.height || tx < 0 || ty < 0 || tx >= held.width || ty >= held.height) continue;
        const at = (fy * from.width + fx) * 4;
        held.data.set(from.data.subarray(at, at + 4), (ty * held.width + tx) * 4);
      }
    }
  };
  const noop = () => undefined;
  const context = {
    save: noop,
    restore: noop,
    setTransform: noop,
    fillRect: noop,
    strokeRect: noop,
    beginPath: noop,
    moveTo: noop,
    lineTo: noop,
    arc: noop,
    closePath: noop,
    fill: noop,
    stroke: noop,
    fillText: noop,
    setLineDash: noop,
    clearRect: () => held.data.fill(0),
    drawImage(source: PixelCanvas, ...args: number[]) {
      const from = source.pixels;
      if (args.length === 2) copy(from, 0, 0, from.width, from.height, args[0] ?? 0, args[1] ?? 0);
      else copy(from, args[0] ?? 0, args[1] ?? 0, args[2] ?? 0, args[3] ?? 0, args[4] ?? 0, args[5] ?? 0);
    },
    getImageData(x: number, y: number, w: number, h: number) {
      const out = { data: new Uint8ClampedArray(w * h * 4), width: w, height: h };
      for (let row = 0; row < h; row += 1) out.data.set(held.data.subarray(((y + row) * held.width + x) * 4, ((y + row) * held.width + x + w) * 4), row * w * 4);
      return out;
    },
    putImageData(image: ShotPixels, x: number, y: number) {
      for (let row = 0; row < image.height; row += 1) held.data.set(image.data.subarray(row * image.width * 4, (row + 1) * image.width * 4), ((y + row) * held.width + x) * 4);
    },
  };
  return {
    get width() {
      return held.width;
    },
    set width(value: number) {
      resize(value, held.height);
    },
    get height() {
      return held.height;
    },
    set height(value: number) {
      resize(held.width, value);
    },
    get pixels() {
      return held;
    },
    getContext: () => context as unknown as CanvasRenderingContext2D,
  };
}

/** The pixels of `region` of `image`, as a new canvas. */
export function cut(image: ShotPixels, left: number, top: number, right: number, bottom: number): PixelCanvas {
  return pixelCanvas(right - left, bottom - top, (x, y) => [...image.data.subarray(((top + y) * image.width + left + x) * 4, ((top + y) * image.width + left + x) * 4 + 4)]);
}

/** `width` x `height` straight RGBA pixels, each `pixel(x, y)`. */
export function pixels(width: number, height: number, pixel: (x: number, y: number) => number[]): ShotPixels {
  const data = new Uint8ClampedArray(width * height * 4);
  for (let y = 0; y < height; y += 1) {
    for (let x = 0; x < width; x += 1) data.set(pixel(x, y), (y * width + x) * 4);
  }
  return { data, width, height };
}
