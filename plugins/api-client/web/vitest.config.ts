import { panelTestConfig } from '../../web-common/panel-ui/vitest.panel.ts';
import panel from './vite.config.ts';

// The panel's components compiled as its build compiles them; the tests read the plugin's
// files from outside this folder.
export default panelTestConfig(panel);
