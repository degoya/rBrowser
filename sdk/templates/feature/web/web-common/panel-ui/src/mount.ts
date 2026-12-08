// Mounts a Nuxt UI panel (RB-080-83): the prelude first (storage stand-in, texts.js), Nuxt UI as
// a Vue plugin, the bundled Lucide icons only - the frame has no network, so the Iconify API is
// never asked -, the app theme from `ui.theme` and the text size from `ui.textScale` (RB-090-39),
// `<html lang>` from `ui.language` and the title from the plugin's name (RB-110-19), and the
// panel's link to the panels window, provided to every component (`usePanel()`), with the
// formatters of its language (`useLocaleFormat()`). The panel never zooms the shell: it takes
// Chromium's page-zoom gestures as the shell's pages do (`zoomGuard.ts`, RB-099-34). What a modal
// layer hides is inert while it is hidden (`inertBehindModal.ts`, RB-090-08).
import './prelude';
import ui from '@nuxt/ui/vue-plugin';
import { _api as iconifyApi } from '@iconify/vue';
import { createApp, inject, type Component, type InjectionKey } from 'vue';
import { applyDocument } from './document';
import { inertBehindModals } from './inertBehindModal';
import { localeFormat, type LocaleFormat } from './intl';
import { createPanel, type Panel, type PanelOptions } from './panel';
import { themeFollower } from './theme';
import { guardZoom } from './zoomGuard';

export const PANEL_KEY: InjectionKey<Panel> = Symbol('panel');

/** The panel's link, inside a panel component. */
export function usePanel(): Panel {
  const panel = inject(PANEL_KEY);
  if (!panel) throw new Error('usePanel() outside a mounted panel');
  return panel;
}

/** Numbers, dates and lists in the panel's UI language (`ui.language`), inside a panel component. */
export function useLocaleFormat(): LocaleFormat {
  return localeFormat(usePanel().settings);
}

/** Mounts `root` on `#app`: the panel's link, already listening, and what takes it down. */
export function mountPanel(root: Component, options: Omit<PanelOptions, 'onTheme'>, selector = '#app'): { panel: Panel; unmount: () => void } {
  iconifyApi.setFetch(() => Promise.reject(new Error('icons are bundled')));
  const unguard = guardZoom(window);
  const uninert = inertBehindModals(document);
  const theme = themeFollower(document.documentElement, (query) => window.matchMedia(query));
  const panel = createPanel({
    ...options,
    onTheme: (settings) => {
      theme(settings);
      applyDocument(document, settings, panel.strings.value[`${options.prefix}name`]);
    },
  });
  const app = createApp(root).provide(PANEL_KEY, panel).use(ui);
  app.mount(selector);
  const stop = panel.start();
  return {
    panel,
    unmount: () => {
      stop();
      app.unmount();
      unguard();
      uninert();
    },
  };
}
