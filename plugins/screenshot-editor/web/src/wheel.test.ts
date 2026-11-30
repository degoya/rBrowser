import { describe, expect, it } from 'vitest';
import { imageAt, NOTCH, scrollShift, wheelSteps } from './panel/wheel';

// RB-099-34: Ctrl+wheel over the image zooms it - the steps of + and -, one a notch, a pinch's
// small turns summed to one - around the pointer: the image point under it stays there.
describe('the wheel zoom', () => {
  it('steps in when turned away, out when turned back, once a notch', () => {
    const steps = wheelSteps();
    expect(steps(-100, 0)).toBe(1);
    expect(steps(100, 0)).toBe(-1);
    expect(steps(-120, 0)).toBe(1);
    expect(steps(0, 0)).toBe(0);
    expect(steps(Number.NaN, 0)).toBe(0);
  });

  it('sums the small turns of a pinch to one step', () => {
    const steps = wheelSteps();
    const turns = [-10, -10, -10, -10].map((delta) => steps(delta, 0));
    expect(turns).toEqual([0, 0, 0, 0]);
    expect(steps(-NOTCH + 40, 0)).toBe(1);
    expect(steps(-10, 0)).toBe(0);
    // A turn back drops what was summed the other way.
    expect(steps(20, 0)).toBe(0);
    expect(steps(NOTCH - 20, 0)).toBe(-1);
  });

  it('counts a turn in lines or pages as a notch', () => {
    const steps = wheelSteps();
    expect(steps(-3, 1)).toBe(1);
    expect(steps(1, 2)).toBe(-1);
  });

  it('keeps the image point under the pointer', () => {
    const pointer = { x: 240, y: 130 };
    // The canvas at 100 % with its box at (40, 30): the pointer is over image point (200, 100).
    const point = imageAt(pointer, { x: 40, y: 30 }, 1);
    expect(point).toEqual({ x: 200, y: 100 });
    // At 150 % the box is laid out anew; the stage scrolls so (200, 100) is under the pointer.
    const shift = scrollShift(pointer, point, { x: 40, y: 30 }, 1.5);
    expect(shift).toEqual({ x: 100, y: 50 });
    const moved = { x: 40 - shift.x, y: 30 - shift.y };
    expect(imageAt(pointer, moved, 1.5)).toEqual(point);
  });

  it('keeps the point when the box moved with the zoom, as a centred or cropped canvas does', () => {
    const pointer = { x: 100, y: 100 };
    const point = imageAt(pointer, { x: -200, y: 20 }, 0.5);
    expect(point).toEqual({ x: 600, y: 160 });
    const shift = scrollShift(pointer, point, { x: -150, y: 0 }, 0.25);
    const moved = { x: -150 - shift.x, y: 0 - shift.y };
    expect(imageAt(pointer, moved, 0.25)).toEqual(point);
  });
});
