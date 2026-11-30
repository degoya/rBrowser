// The screenshot editor's Ctrl+wheel (RB-099-34): it zooms the image as the canvas of rBrowser
// does, never the page - the panel runtime takes the page zoom away from Chromium. A notch of a
// mouse wheel is one step of + and -, the small turns of a touchpad pinch are summed to one, and
// the image point under the pointer stays under it: the stage scrolls by what the zoom moved it.
import { stepped } from './controls';

/** Client pixels, or image pixels for a point of the image. */
export interface Point {
  x: number;
  y: number;
}

/** The pixels of a turn summed to one step: Chromium's notch is 100 px, a pinch sends a few. */
export const NOTCH = 50;

/**
 * The steps of the turns of one stage: each turn's `deltaY` (in `deltaMode` units, 0 pixels)
 * gives +1 (in: turned away), -1 (out) or 0 (not a step yet). A turn in lines or pages is one
 * notch; a turn the other way drops what was summed.
 */
export function wheelSteps(): (deltaY: number, deltaMode: number) => number {
  let summed = 0;
  return (deltaY, deltaMode) => {
    if (!Number.isFinite(deltaY) || deltaY === 0) return 0;
    if (deltaMode !== 0) {
      summed = 0;
      return deltaY < 0 ? 1 : -1;
    }
    if (Math.sign(summed) !== Math.sign(deltaY)) summed = 0;
    summed += deltaY;
    if (Math.abs(summed) < NOTCH) return 0;
    const step = summed < 0 ? 1 : -1;
    summed = 0;
    return step;
  };
}

/** The image point under `pointer` on a canvas whose box starts at `origin`, shown at `zoom`. */
export function imageAt(pointer: Point, origin: Point, zoom: number): Point {
  return { x: (pointer.x - origin.x) / zoom, y: (pointer.y - origin.y) / zoom };
}

/**
 * How far the stage scrolls so that `point` of the image lies under `pointer` again, the canvas's
 * box now starting at `origin` and shown at `zoom`.
 */
export function scrollShift(pointer: Point, point: Point, origin: Point, zoom: number): Point {
  return { x: origin.x + point.x * zoom - pointer.x, y: origin.y + point.y * zoom - pointer.y };
}

export interface WheelHooks {
  /** The zoom now; null without an image. */
  zoom(): number | null;
  /** Sets the person's zoom and lays the canvas out at it. */
  set(zoom: number): void;
}

/** Wires Ctrl+wheel over `stage`: `canvas` zooms around the pointer; a plain wheel scrolls. */
export function attachWheel(stage: HTMLElement, canvas: HTMLElement, hooks: WheelHooks): void {
  const steps = wheelSteps();
  const onWheel = (event: WheelEvent): void => {
    if (!event.ctrlKey) return;
    event.preventDefault();
    const step = steps(event.deltaY, event.deltaMode);
    const from = hooks.zoom();
    if (from === null || step === 0) return;
    const to = stepped(from, step);
    if (to === from) return;
    const pointer = { x: event.clientX, y: event.clientY };
    const before = canvas.getBoundingClientRect();
    const point = imageAt(pointer, { x: before.left, y: before.top }, from);
    hooks.set(to);
    const after = canvas.getBoundingClientRect();
    const shift = scrollShift(pointer, point, { x: after.left, y: after.top }, to);
    stage.scrollLeft += shift.x;
    stage.scrollTop += shift.y;
  };
  // Not passive: a passive listener cannot take the wheel.
  stage.addEventListener('wheel', onWheel, { passive: false });
}
