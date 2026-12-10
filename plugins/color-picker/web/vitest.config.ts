import { panelTestConfig } from '../../web-common/panel-ui/vitest.panel.ts';
import panel from './vite.config.ts';

// The panel's components compiled as its build compiles them; the page scripts and the
// collectors beside them in happy-dom. The fixture page and the plugin's files are read from
// outside this folder.
export default panelTestConfig(panel, { allow: ['..', '../..', '../../..'] });
