// No page of the shell and no plugin panel zooms (RB-080-50, RB-099-34). Chromium zooms a page on
// Ctrl+wheel (a pinch on a touchpad arrives as one) and on Ctrl+Plus/Minus/0 unless the page
// takes the event, and keeps the zoom per host: one turn of the wheel over the canvas board made
// the toolbar, the status bar and the board's frames grow together, while the native views kept
// their place. A plugin panel is a frame of `rbrowser://plugin` in the panels window, whose
// events the shell page never hears; its turn zoomed the host `rbrowser://ui`, every window of the
// shell with it. Every page of the shell (`ui/src/bootstrap.ts`, `mountShell`) and every mounted
// panel (`mountPanel`) takes these events with this one guard; the core puts a level back besides
// (`cef_app/zoom.rs`), for a panel without this runtime. A surface that zooms itself (the canvas
// board, the screenshot editor) still hears Ctrl+wheel and turns it into its own zoom.

/** The keys Chromium zooms with while Ctrl is held. */
const ZOOM_KEYS: ReadonlySet<string> = new Set(['+', '-', '=', '_', '0']);

/** Takes the page-zoom gestures of `win` away from Chromium; returns how to stop. */
export function guardZoom(win: Window): () => void {
  const onWheel = (event: WheelEvent): void => {
    if (event.ctrlKey) {
      event.preventDefault();
    }
  };
  const onKey = (event: KeyboardEvent): void => {
    if (event.ctrlKey && !event.altKey && !event.metaKey && ZOOM_KEYS.has(event.key)) {
      event.preventDefault();
    }
  };
  // Not passive: a passive listener cannot take the wheel.
  win.addEventListener('wheel', onWheel, { passive: false, capture: true });
  win.addEventListener('keydown', onKey, { capture: true });
  return () => {
    win.removeEventListener('wheel', onWheel, { capture: true });
    win.removeEventListener('keydown', onKey, { capture: true });
  };
}
