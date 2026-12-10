// The PWA panel's build (RB-080-85): Vue and Nuxt UI into ../panel/dist, see
// plugins/web-common/panel-ui/vite.panel.ts.
import { dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import { panelConfig } from '../../web-common/panel-ui/vite.panel.ts';

export const PANEL = { id: 'pwa-check', root: dirname(fileURLToPath(import.meta.url)), runtime: true };

export default panelConfig(PANEL);
