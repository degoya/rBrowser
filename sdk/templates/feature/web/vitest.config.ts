import { panelTestConfig } from './web-common/panel-ui/vitest.panel.ts';
import panel from './vite.config.ts';

// The panel's components compiled as its build compiles them, in a stand-in DOM.
export default panelTestConfig(panel, { allow: ['.'] });
