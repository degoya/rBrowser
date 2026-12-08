// The keyboard checks of the shell's accessibility tests (RB-090-08) are the panel runtime's, so
// the shell and the plugin panels hold one rule set; their own tests are there.
export { escapeLeaves, trappedFocus, unnamedFocusables, unreachableControls } from '../../../plugins/web-common/panel-ui/src/a11y/keyboard';
