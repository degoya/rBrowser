// The shell's pages never zoom (RB-080-50): the guard every page of the shell takes the
// page-zoom gestures with (`mountShell`) is the panel runtime's, so a plugin panel and the shell
// hold one list of keys (RB-099-34). The canvas board turns Ctrl+wheel into the canvas's own zoom.
// The shell still grows with Windows' text size (RB-090-26): through its root font size
// (`theme/textScale.ts`), never the page zoom, so a CSS px stays a DIP.
export { guardZoom } from '../../plugins/web-common/panel-ui/src/zoomGuard';
