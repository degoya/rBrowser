# Changes

## 0.3.0

- Changed (RB-090-37): the page script's start request answers `$pages`, so rBrowser keeps the
  page script out of every view while no view simulates anything (neither its own choice nor the
  `default` setting); switching it on posts to the views, which brings the script back.
  Behaviour after the switch is unchanged.

## 0.2.0

- Changed (RB-100-47): the panel loads Vue, Nuxt UI and its styles from the app's shared
  panel runtime (`/_runtime/1/`) instead of bundling its own copy; it needs rBrowser 0.9.23
  (`min_app_version`).
- Text size (RB-090-39): the panel follows the shell's text size - Windows' *Accessibility >
  Text size* while `ui.followWindowsTextSize` is on -, live; its bundle is rebuilt with
  panel-ui's root font size from `ui.textScale`.
- Changed (RB-090-64): the page bundle is rebuilt with web-common's `layers.ts`, which marks
  each layer `aria-hidden` instead of the shared `<rbrowser-layers>` host.
- Changed (RB-080-86): the picker is built on Nuxt UI - Off and the simulations as radio groups
  under their group names with each one's description, the strength as a slider with its value,
  "Apply to every view" as a switch that still acts at once (RB-080-75), the views with the
  active one marked, one status line; nothing shows before its texts. Added: a header action
  that reads every view's simulation again.

## 0.1.0

The first version (RB-070-08): fifteen simulations chosen per view - protanopia, protanomaly,
deuteranopia, deuteranomaly, tritanopia, tritanomaly, achromatopsia, achromatomaly, blurred
vision (myopia), cataract, glaucoma (tunnel vision), macular degeneration, low contrast, direct
sunlight and a dimmed screen - so two views can show the same page as two people see it. Chromium
views render protanopia, deuteranopia, tritanopia, achromatopsia, blurred vision and low contrast
themselves (CDP `Emulation.setEmulatedVisionDeficiency`) while no strength is chosen; the page
script draws everything else as a CSS filter on the root element (a `position: fixed` header
stays put) and a layer clicks pass through. A view keeps its simulation across reloads; without
the setting `persist` a new start begins with the `default` simulation. The picker
(`Ctrl+Shift+Space O I`) chooses for the active view, Shift+click for every view, with a strength
slider; MCP `simulator_set`. Settings > DevTools & Debugging > Simulators: `default`, `blurPx`,
`preferNative`, `persist`.
