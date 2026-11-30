import { afterEach, describe, expect, it, vi } from 'vitest';
import { defineComponent, h } from 'vue';
import { mountPanel } from './mount';
import { guardZoom } from './zoomGuard';

// The test DOM's WheelEvent drops the mouse fields: a mouse event of type `wheel` carries them.
function wheel(init: MouseEventInit): WheelEvent {
  return new MouseEvent('wheel', { bubbles: true, cancelable: true, ...init }) as WheelEvent;
}

function key(name: string, init: KeyboardEventInit = {}): KeyboardEvent {
  return new KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true, ...init });
}

afterEach(() => {
  vi.restoreAllMocks();
  document.body.innerHTML = '';
});

// RB-080-50: Chromium zooms a page on Ctrl+wheel and Ctrl+Plus/Minus/0 unless the page takes the
// event, and keeps the zoom per host - every page of the shell (toolbar, status bar, canvas
// board) grew together while the native views stayed. The shell's pages take these events.
describe('the zoom guard', () => {
  it('takes Ctrl+wheel and leaves a plain wheel alone', () => {
    const target = document.createElement('div');
    document.body.append(target);
    const stop = guardZoom(window);
    const zoom = wheel({ ctrlKey: true });
    target.dispatchEvent(zoom);
    expect(zoom.defaultPrevented).toBe(true);
    const scroll = wheel({});
    target.dispatchEvent(scroll);
    expect(scroll.defaultPrevented).toBe(false);
    stop();
    const after = wheel({ ctrlKey: true });
    target.dispatchEvent(after);
    expect(after.defaultPrevented).toBe(false);
    target.remove();
  });

  it('takes the zoom keys with Ctrl and no other key', () => {
    const stop = guardZoom(window);
    for (const name of ['+', '-', '=', '0', '_']) {
      const event = key(name, { ctrlKey: true });
      document.body.dispatchEvent(event);
      expect(event.defaultPrevented, name).toBe(true);
    }
    for (const event of [key('+'), key('a', { ctrlKey: true }), key('0', { ctrlKey: true, altKey: true })]) {
      document.body.dispatchEvent(event);
      expect(event.defaultPrevented).toBe(false);
    }
    stop();
  });

  it('leaves a surface of its own the Ctrl+wheel to zoom with', () => {
    const surface = document.createElement('div');
    document.body.append(surface);
    const stop = guardZoom(window);
    let seen = false;
    surface.addEventListener('wheel', (event) => {
      seen = event.ctrlKey;
    });
    surface.dispatchEvent(wheel({ ctrlKey: true }));
    expect(seen).toBe(true);
    stop();
  });
});

// RB-099-34: a plugin panel is a frame of `rbrowser://plugin` in the panels window; the shell
// page's guard never hears its events, and Ctrl+wheel in Color Picker, Console or Coverage
// zoomed the host `rbrowser://ui` - every window of the shell grew. Every mounted panel takes
// the gestures as the shell's pages do, until it is taken down.
describe('a mounted panel', () => {
  it('takes the zoom gestures until it is unmounted', () => {
    vi.spyOn(window, 'postMessage').mockImplementation(() => undefined);
    document.body.innerHTML = '<div id="app"></div>';
    const root = defineComponent({ render: () => h('p', { id: 'body' }, 'panel') });
    const { unmount } = mountPanel(root, { prefix: 'plugin.zoom-test.', name: 'zoom-test panel' });
    const inside = document.querySelector('#body');
    expect(inside).not.toBeNull();
    const zoom = wheel({ ctrlKey: true });
    inside?.dispatchEvent(zoom);
    expect(zoom.defaultPrevented).toBe(true);
    const plus = key('+', { ctrlKey: true });
    inside?.dispatchEvent(plus);
    expect(plus.defaultPrevented).toBe(true);
    unmount();
    const after = wheel({ ctrlKey: true });
    document.body.dispatchEvent(after);
    expect(after.defaultPrevented).toBe(false);
  });
});
